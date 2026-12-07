// ── Field pass (engine-scenery-field.v1) — all null when no spans are declared ──────────────
// A second program + its own VBO + a texture registry (texture_id → POT tile). Set up at construction
// IFF the engine declares field spans (max_field_draw_bytes > 0); otherwise the field pass is skipped
// wholesale and the road stays byte-identical to today (guarantee §6.1).

/// <reference path="../glsl.d.ts" />
import type { Engine } from "@repo/wasm-engine";
import { MovebyError } from "../errors";

// ── GLSL shader sources ───────────────────────────────────────────────────────
//
// The GLSL lives in ./shaders/*.glsl, raw-imported as strings (bun's `text` loader — bunfig.toml; the
// app runtime loads them the same way). attribute = per-vertex input · uniform = per-draw-call
// constant · varying = vertex→fragment interpolated value. All of them share the SAME depthNdc (one
// Rust depth_bounds source) ⇒ per-pixel depth-test with no drift.
import FIELD_VERTEX_SHADER_SRC from "../shaders/field.vert.glsl";
import FIELD_FRAGMENT_SHADER_SRC from "../shaders/field.frag.glsl";
// v1.1 (scenery-atlas-cells) → v1.2 (field-owned atlas): the fract-tile fragment — SAME vertex shader,
// samples the field's OWN sprite atlas (a dedicated sheet, distinct from the scenery atlas).
import FIELD_ATLAS_FRAGMENT_SHADER_SRC from "../shaders/field-atlas.frag.glsl";

import {
  assertMipmapable,
  buildQuadIndices,
  createProgram,
  disableAttributes,
  drawQuadRange,
  uploadGridAtlas,
  UINT16_INDEX_QUAD_CAP,
  VERTS_PER_QUAD_INDEXED,
  type CameraViews,
  type LightUniforms,
  type Lighting,
  lightLocations,
  litSources,
  uploadLights,
} from "../utils";

// Field stride [cornerX, cornerY, cornerZ, u, v] — matches base/consts.rs FIELD_FLOATS_PER_VERTEX.
// project-in-shader: WORLD-SPACE corner + RAW UV; the shader projects and applies its own scale.
// Module-level: both draw()'s per-attribute STRIDE and the constructor's index-buffer sizing need it.
const FIELD_FLOATS_PER_VERTEX = 5;
const FLOAT = 4; // bytes per f32
const STRIDE = FIELD_FLOATS_PER_VERTEX * FLOAT; // 20 bytes per vertex

/// Point one attribute at its float of the interleaved vertex, and turn it on. A module function, not a
/// closure of `draw`: a closure is a new object on every frame (frame-static-memory).
function bindFloat(gl: WebGLRenderingContext, loc: number, fieldIndex: number): void {
  if (loc < 0) return; // attribute optimised away — skip
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(loc, 1, gl.FLOAT, false, STRIDE, fieldIndex * FLOAT);
}

/// Draw one bucket of the field store. It is checked against the Uint16 index cap first: a frame that would
/// wrap is an error, never a hole.
function drawBucket(gl: WebGLRenderingContext, startVertex: number, countVertex: number): void {
  if (startVertex + countVertex > UINT16_INDEX_QUAD_CAP * VERTS_PER_QUAD_INDEXED) {
    throw new MovebyError(
      "FIELD_CAPACITY",
      `${FIELD_ERRORS.FIELD_CAPACITY} (${startVertex + countVertex} vertices)`,
    );
  }
  drawQuadRange(gl, startVertex, countVertex);
}

// Per-frame camera uniform locations — the road twin. Both field programs share ONE vertex shader
// (field.vert.glsl), so this shape is looked up + set identically for each (separate programs ⇒
// separate uniform locations, same as u_scaleNear/u_scaleFar below).
interface CameraUni {
  u_camPos: WebGLUniformLocation | null;
  u_camForward: WebGLUniformLocation | null;
  u_aspect: WebGLUniformLocation | null;
}

/// The field's codes: its spans, its atlas grid and its images.
export const FIELD_ERRORS = {
  FIELD_RANGE: "A field span has a bad range: 0 ≤ start < end.",
  FIELD_END: "A field span ends past the end of the track.",
  FIELD_OVERLAP: "Two field spans overlap on the same side.",
  FIELD_ATLAS_CELL:
    "A field span uses an atlas cell, but the track has no field atlas, or the cell block does not fit its grid.",
  FIELD_ATLAS_DIMS:
    "The field atlas grid is bad: cols and rows are at least 1, each pixel size is a whole number of cells, and the grid has at most 65,536 cells.",
  FIELD_IMAGE_MISSING: "The field layer has no image to draw from.",
  FIELD_IMAGE_SIZE: "A field tile image must be loaded, with power-of-two sides such as 256 × 256.",
  FIELD_CAPACITY: "The track has more field quads in one frame than one draw can index.",
} as const;

function noImage(detail: string): MovebyError {
  return new MovebyError("FIELD_IMAGE_MISSING", `${FIELD_ERRORS.FIELD_IMAGE_MISSING} (${detail})`);
}

export class FieldPass {
  private gl: WebGLRenderingContext;
  private engine: Engine;
  private fieldProgram: WebGLProgram | null = null;
  private fieldBuffer: WebGLBuffer | null = null;
  // quad-index-buffer RFC: the static index pattern for BOTH field programs — they share one VBO
  // (fieldBuffer), so one index buffer covers file-tile AND atlas-cell draws alike.
  private fieldIndexBuffer: WebGLBuffer | null = null;
  private fieldLoc: {
    a_cornerX: number;
    a_cornerY: number;
    a_cornerZ: number;
    a_u: number;
    a_v: number;
  } | null = null;
  /// The attribute locations of `fieldLoc`, built once (see `disableAttributes`).
  private fieldLocList: readonly number[] = [];
  private fieldUni: CameraUni | null = null;
  // texture_id → its POT REPEAT tile. The field pass buckets draws by id (field_draw_ranges) and binds
  // registry[id] per bucket; a bucket whose id is absent (async load in flight) is skipped, never bound null.
  private fieldTextures: Map<number, WebGLTexture> = new Map();
  // v1.1 (scenery-atlas-cells) → v1.2 (field-owned atlas): the SECOND field program — same vertex shader, a
  // fract-tile fragment that samples the field's OWN sprite atlas into a per-draw u_cellRect sub-rect. Built
  // alongside the file program iff spans are declared; the atlas-cell draw loop runs only once the atlas is
  // wired (setFieldAtlas).
  private fieldAtlasProgram: WebGLProgram | null = null;
  private fieldAtlasLoc: {
    a_cornerX: number;
    a_cornerY: number;
    a_cornerZ: number;
    a_u: number;
    a_v: number;
  } | null = null;
  /// The attribute locations of `fieldAtlasLoc`, built once (see `disableAttributes`).
  private fieldAtlasLocList: readonly number[] = [];
  private fieldAtlasUni: CameraUni | null = null;
  private fieldAtlasCellRectLoc: WebGLUniformLocation | null = null;
  private fieldAtlas: WebGLTexture | null = null;
  /// The light uniforms of the two programs, for programs compiled lit; `null` for an unlit scene.
  private fieldLight: LightUniforms | null = null;
  private fieldAtlasLight: LightUniforms | null = null;

  /// `lights` is how many lights the programs loop over. `null` — left out — is an unlit scene: the
  /// shader files compile as they are.
  constructor(gl: WebGLRenderingContext, engine: Engine, lights: number | null = null) {
    this.gl = gl;
    this.engine = engine;
    const bounds = engine.depth_bounds(); // exactly [SCALE_NEAR, SCALE_FAR] from Rust; static, persists on the program

    // ── Field program — ONLY if the engine declares field spans (else the field pass never runs) ──
    // Mirrors the road's one-time setup: compile/link the 2nd program, look up its attributes, set its
    // OWN depth uniforms (separate program ⇒ separate uniform locations) + the sampler, and size its GL
    // store once. The reused field_vbuf is sized Rust-side; here we size the matching GL store.
    if (engine.max_field_draw_bytes() > 0) {
      this.fieldProgram = lights === null
        ? createProgram(gl, FIELD_VERTEX_SHADER_SRC, FIELD_FRAGMENT_SHADER_SRC)
        : createProgram(gl, ...litSources(FIELD_VERTEX_SHADER_SRC, FIELD_FRAGMENT_SHADER_SRC, lights));
      this.fieldLoc = {
        a_cornerX: gl.getAttribLocation(this.fieldProgram, "a_cornerX"),
        a_cornerY: gl.getAttribLocation(this.fieldProgram, "a_cornerY"),
        a_cornerZ: gl.getAttribLocation(this.fieldProgram, "a_cornerZ"),
        a_u: gl.getAttribLocation(this.fieldProgram, "a_u"),
        a_v: gl.getAttribLocation(this.fieldProgram, "a_v"),
      };
      this.fieldLocList = Object.values(this.fieldLoc);
      this.fieldUni = {
        u_camPos: gl.getUniformLocation(this.fieldProgram, "u_camPos"),
        u_camForward: gl.getUniformLocation(this.fieldProgram, "u_camForward"),
        u_aspect: gl.getUniformLocation(this.fieldProgram, "u_aspect"),
      };
      gl.useProgram(this.fieldProgram); // the uniforms below bind to the active program
      // Same depth bounds as the road (the field shares its depth space) — and the sampler on unit 0.
      gl.uniform1f(
        gl.getUniformLocation(this.fieldProgram, "u_scaleNear"),
        bounds[0]!,
      );
      gl.uniform1f(
        gl.getUniformLocation(this.fieldProgram, "u_scaleFar"),
        bounds[1]!,
      );
      gl.uniform1i(gl.getUniformLocation(this.fieldProgram, "u_field"), 0); // u_field samples texture unit 0
      // u_cameraDepth is a Rust CONST — static like the depth bounds, read ONCE (OQ4, project-in-shader.md).
      gl.uniform1f(
        gl.getUniformLocation(this.fieldProgram, "u_cameraDepth"),
        engine.camera_depth(),
      );
      // v1.1 — the atlas-cell program: SAME vertex shader (identical stride/attributes), the fract-tile
      // fragment. Its OWN depth + camera uniforms (separate program ⇒ separate locations — the depth-test
      // MUST match the road, the advisor trap) + the u_atlas sampler on unit 0; u_cellRect is set per
      // bucket in draw().
      this.fieldAtlasProgram = lights === null
        ? createProgram(gl, FIELD_VERTEX_SHADER_SRC, FIELD_ATLAS_FRAGMENT_SHADER_SRC)
        : createProgram(gl, ...litSources(FIELD_VERTEX_SHADER_SRC, FIELD_ATLAS_FRAGMENT_SHADER_SRC, lights));
      // The light uniforms of each program, for a lit scene.
      this.fieldLight = lights === null ? null : lightLocations(gl, this.fieldProgram);
      this.fieldAtlasLight = lights === null ? null : lightLocations(gl, this.fieldAtlasProgram);
      this.fieldAtlasLoc = {
        a_cornerX: gl.getAttribLocation(this.fieldAtlasProgram, "a_cornerX"),
        a_cornerY: gl.getAttribLocation(this.fieldAtlasProgram, "a_cornerY"),
        a_cornerZ: gl.getAttribLocation(this.fieldAtlasProgram, "a_cornerZ"),
        a_u: gl.getAttribLocation(this.fieldAtlasProgram, "a_u"),
        a_v: gl.getAttribLocation(this.fieldAtlasProgram, "a_v"),
      };
      this.fieldAtlasLocList = Object.values(this.fieldAtlasLoc);
      this.fieldAtlasUni = {
        u_camPos: gl.getUniformLocation(this.fieldAtlasProgram, "u_camPos"),
        u_camForward: gl.getUniformLocation(this.fieldAtlasProgram, "u_camForward"),
        u_aspect: gl.getUniformLocation(this.fieldAtlasProgram, "u_aspect"),
      };
      this.fieldAtlasCellRectLoc = gl.getUniformLocation(this.fieldAtlasProgram, "u_cellRect");
      gl.useProgram(this.fieldAtlasProgram); // the uniforms below bind to the active program
      gl.uniform1f(gl.getUniformLocation(this.fieldAtlasProgram, "u_scaleNear"), bounds[0]!);
      gl.uniform1f(gl.getUniformLocation(this.fieldAtlasProgram, "u_scaleFar"), bounds[1]!);
      gl.uniform1i(gl.getUniformLocation(this.fieldAtlasProgram, "u_atlas"), 0); // shared atlas on unit 0
      gl.uniform1f(
        gl.getUniformLocation(this.fieldAtlasProgram, "u_cameraDepth"),
        engine.camera_depth(),
      );
      // Size the field GL store ONCE to the worst case (road-store parity), null data; per-frame
      // bufferSubData fills a sized sub-range — no realloc, no overflow (max_field_draw_bytes is exact).
      this.fieldBuffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, this.fieldBuffer);
      gl.bufferData(
        gl.ARRAY_BUFFER,
        engine.max_field_draw_bytes(),
        gl.DYNAMIC_DRAW,
      );

      // quad-index-buffer Phase 4: the index buffer, sized to the field's WORST-CASE quad count and
      // uploaded once (STATIC_DRAW). The worst case is NOT window-bounded — `max_field_floats` has a
      // `2·n_spans` term (a strip straddling a span boundary is shared by two abutting spans) — so the
      // road's premise does not hold here. The buffer is still built for the worst case (the Rust
      // store's twin), but the GUARD is per bucket at draw time (below): a construction-time cap check
      // on this worst case would reject tracks whose frames never come near the cap (a worst case over
      // the cap needs ~3,900 spans; a frame draws only the spans inside its window). A wrapped index
      // draws garbage, not an error — so a frame that would wrap is an error, never a hole.
      const maxQuads =
        engine.max_field_draw_bytes() /
        4 /
        FIELD_FLOATS_PER_VERTEX /
        VERTS_PER_QUAD_INDEXED;
      this.fieldIndexBuffer = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.fieldIndexBuffer);
      gl.bufferData(
        gl.ELEMENT_ARRAY_BUFFER,
        buildQuadIndices(maxQuads),
        gl.STATIC_DRAW,
      );
    }
  }

  /// Register one ground texture for a `texture_id` (contract §7 — JS owns the pixels). One POT REPEAT
  /// tile per id; the field pass binds registry[id] per bucket. The image MUST be power-of-two — WebGL 1
  /// makes any other size texture-incomplete and samples solid BLACK with no error (REPEAT + mips need
  /// POT, §4) — so that obligation is checked here, not left to the page (assertMipmapable).
  /// `createScene` calls it once for each tile of `field({ textures })`.
  setFieldTexture(id: number, bitmap: TexImageSource): void {
    assertMipmapable(
      "FIELD_IMAGE_SIZE",
      FIELD_ERRORS.FIELD_IMAGE_SIZE,
      `field({ textures }) tile for texture_id ${id}`,
      bitmap,
    );
    const gl = this.gl;
    if (!this.fieldProgram) return; // no field spans declared ⇒ nothing will ever bind this tile
    const tex = gl.createTexture();
    if (!tex) throw new Error("createTexture failed");
    gl.bindTexture(gl.TEXTURE_2D, tex);
    // Opaque RGB upload — WASM never touches pixels (the H1 JS-only path).
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, bitmap);
    gl.generateMipmap(gl.TEXTURE_2D); // legal: POT (the §4 obligation) — mip-smooths the foreshortened far
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT); // world tiling — REQUIRES POT (else black)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
    gl.texParameteri(
      gl.TEXTURE_2D,
      gl.TEXTURE_MIN_FILTER,
      gl.LINEAR_MIPMAP_LINEAR,
    ); // no shimmer far
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST); // retro-crisp up close
    this.fieldTextures.set(id, tex);
  }

  /// Register the field's OWN sprite atlas — a dedicated sheet, distinct from the scenery atlas (different
  /// image, different resolution). Same upload recipe as SceneryPass.setSceneryAtlas: straight (non-premult)
  /// RGBA + CLAMP_TO_EDGE + NEAREST + no mipmaps (grid cells, NPOT-legal, no black-fringe/mip-coverage
  /// hazard). `createScene` calls it with `field({ atlas })`.
  setFieldAtlas(bitmap: TexImageSource): void {
    if (!this.fieldAtlasProgram) return; // no field spans declared ⇒ nothing will ever bind this atlas
    this.fieldAtlas = uploadGridAtlas(this.gl, bitmap);
  }

  // The textured-ground pass. Switches to the field program, uploads the zero-copy field view, then
  // loops field_draw_ranges()'s [id, start, count] buckets — binding each id's POT tile on unit 0 and
  // drawing its contiguous range. A bucket whose image the page did not give is an error, never a hole.
  // `lights` is the frame's light, for a lit scene: the scene filled it for this frame.
  draw(camera: CameraViews, lights: Lighting | null = null): void {
    const gl = this.gl;
    if (!this.fieldProgram || !this.fieldLoc) return;

    gl.useProgram(this.fieldProgram);
    if (this.fieldLight && lights) uploadLights(gl, this.fieldLight, lights);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.fieldBuffer);
    // Zero-copy field upload: fill_field_and_view() refills the reused field_vbuf and returns a VIEW
    // over WASM memory — consume it (bufferSubData) before any further WASM call. field_draw_ranges()
    // below reads THIS fill's cached buckets (no second emit).
    const view = this.engine.fill_field_and_view();
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, view);

    // Field stride [cornerX, cornerY, cornerZ, u, v] (FIELD_FLOATS_PER_VERTEX, module-level above) —
    // the WORLD-SPACE corner + RAW UV; the vertex shader projects and scales.
    bindFloat(gl, this.fieldLoc.a_cornerX, 0);
    bindFloat(gl, this.fieldLoc.a_cornerY, 1);
    bindFloat(gl, this.fieldLoc.a_cornerZ, 2);
    bindFloat(gl, this.fieldLoc.a_u, 3);
    bindFloat(gl, this.fieldLoc.a_v, 4);

    // Per-frame camera uniforms — Rust builds ONE camera (Engine::fill_camera), the scene filled it for this
    // frame, and JS forwards it opaquely; it is [pos.x,y,z, forward.x,y,z] (6 floats — right/up are DERIVED in
    // the shader from forward, never sent, camera.rs Camera::right()). aspect is applied EXACTLY ONCE here, and
    // read before the draw-range views below: a view is valid until the next call into WebAssembly.
    const aspect = this.engine.aspect();
    if (this.fieldUni) {
      const cam = camera.current();
      gl.uniform3fv(this.fieldUni.u_camPos, cam.position);
      gl.uniform3fv(this.fieldUni.u_camForward, cam.forward);
      gl.uniform1f(this.fieldUni.u_aspect, aspect);
    }

    // quad-index-buffer Phase 4: re-bind every frame — WebGL1 has no VAO, so ELEMENT_ARRAY_BUFFER is
    // global GL state and road/scenery/text each bind their OWN index buffer too.
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.fieldIndexBuffer);

    // Buckets: flat [texture_id, start_vertex, count, …] triples, ascending id. Bind that id's tile on
    // unit 0 (u_field reads it) and draw its contiguous range. Each bucket is checked against the Uint16
    // index cap before it draws (`drawBucket`).
    const ranges = this.engine.field_draw_ranges();
    gl.activeTexture(gl.TEXTURE0);
    for (let i = 0; i + 2 < ranges.length; i += 3) {
      const id = ranges[i]!;
      const start = ranges[i + 1]!;
      const count = ranges[i + 2]!;
      const tex = this.fieldTextures.get(id);
      if (!tex) throw noImage(`no texture for texture_id ${id}`);
      gl.bindTexture(gl.TEXTURE_2D, tex);
      drawBucket(gl, start, count);
    }
    disableAttributes(gl, this.fieldLocList); // the file program is done

    // ── ATLAS-CELL buckets: the fract-tile program on the field's OWN atlas. Same VBO (the verts were
    // uploaded above), so switch programs, re-bind THIS program's attributes, bind the atlas once (unit 0 is
    // still active), then per bucket set u_cellRect + draw its contiguous range. One draw per atlas-cell span (Foundations §10: primitives, not draws, are the
    // cost — a handful of ground blocks is a handful of draws + uniform sets).
    const atlasRanges = this.engine.field_atlas_draw_ranges();
    if (this.fieldAtlasProgram && this.fieldAtlasLoc && atlasRanges.length > 0) {
      if (!this.fieldAtlas) throw noImage("the track has atlas-cell ground and field() has no atlas");
      gl.useProgram(this.fieldAtlasProgram);
      if (this.fieldAtlasLight && lights) uploadLights(gl, this.fieldAtlasLight, lights);
      bindFloat(gl, this.fieldAtlasLoc.a_cornerX, 0);
      bindFloat(gl, this.fieldAtlasLoc.a_cornerY, 1);
      bindFloat(gl, this.fieldAtlasLoc.a_cornerZ, 2);
      bindFloat(gl, this.fieldAtlasLoc.a_u, 3);
      bindFloat(gl, this.fieldAtlasLoc.a_v, 4);
      // Same per-frame camera uniforms as the file-tile program above — a separate program needs its own
      // uniform locations even though the value is identical this frame.
      if (this.fieldAtlasUni) {
        const cam = camera.current();
        gl.uniform3fv(this.fieldAtlasUni.u_camPos, cam.position);
        gl.uniform3fv(this.fieldAtlasUni.u_camForward, cam.forward);
        gl.uniform1f(this.fieldAtlasUni.u_aspect, aspect);
      }
      gl.bindTexture(gl.TEXTURE_2D, this.fieldAtlas); // the field's own sheet — every atlas-cell bucket samples it
      // ELEMENT_ARRAY_BUFFER is still fieldIndexBuffer (bound above, before the file-tile loop) — the
      // same VBO's index pattern applies here too (both programs share fieldBuffer's vertex layout);
      // a program switch (useProgram) does not disturb the ELEMENT_ARRAY_BUFFER binding.
      // Buckets: flat [u0, v0, u1, v1, start_vertex, count, …] (field_atlas_draw_ranges). Set the ½-texel-inset
      // sub-rect uniform, draw the range; the fragment fract-tiles the perspective world UV into it.
      for (let i = 0; i + 5 < atlasRanges.length; i += 6) {
        gl.uniform4f(
          this.fieldAtlasCellRectLoc,
          atlasRanges[i]!,
          atlasRanges[i + 1]!,
          atlasRanges[i + 2]!,
          atlasRanges[i + 3]!,
        );
        drawBucket(gl, atlasRanges[i + 4]!, atlasRanges[i + 5]!);
      }
      disableAttributes(gl, this.fieldAtlasLocList);
    }
  }
}
