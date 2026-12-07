// ── Scenery pass (engine-scenery-objects.v1, roadside-objects ST0) ───────────────────────────
// A third program + its own VBO + the sprite atlas. Compiled at construction (the ST0 spike always
// emits one billboard); the pass RUNS only once an atlas is registered (setSceneryAtlas), so with no
// atlas the road + field stay byte-identical. Drawn after the sky overpaint and BEFORE the text, with
// BLEND on + depthMask(false), then both restored.

/// <reference path="../glsl.d.ts" />
import type { Engine } from "@repo/wasm-engine";

// ── GLSL shader sources ───────────────────────────────────────────────────────
//
// The GLSL lives in ./shaders/*.glsl, raw-imported as strings (bun's `text` loader — bunfig.toml; the
// app runtime loads them the same way). attribute = per-vertex input · uniform = per-draw-call
// constant · varying = vertex→fragment interpolated value. All of them share the SAME depthNdc (one
// Rust depth_bounds source) ⇒ per-pixel depth-test with no drift.
import SCENERY_VERTEX_SHADER_SRC from "../shaders/scenery.vert.glsl";
import SCENERY_FRAGMENT_SHADER_SRC from "../shaders/scenery.frag.glsl";

import {
  assertQuadCapacity,
  buildQuadIndices,
  createProgram,
  disableAttributes,
  pixelSize,
  scaleToSize,
  uploadGridAtlas,
  VERTS_PER_QUAD_INDEXED,
  type CameraViews,
  type LightUniforms,
  type Lighting,
  lightLocations,
  litSources,
  uploadLights,
} from "../utils";
import { MovebyError } from "../errors";

// Scenery stride [cornerX, cornerY, cornerZ, u, v] — matches base/consts.rs SCENERY_FLOATS_PER_VERTEX.
// project-in-shader: WORLD-SPACE corner + RAW UV; the shader projects and applies its own scale.
const SCENERY_FLOATS_PER_VERTEX = 5;
const FLOAT = 4; // bytes per f32
const STRIDE = SCENERY_FLOATS_PER_VERTEX * FLOAT; // 20 bytes per vertex

/// Point one attribute at its float of the interleaved vertex, and turn it on. A module function, not a
/// closure of `draw`: a closure is a new object on every frame (frame-static-memory).
function bindFloat(gl: WebGLRenderingContext, loc: number, fieldIndex: number): void {
  if (loc < 0) return; // attribute optimised away — skip
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(loc, 1, gl.FLOAT, false, STRIDE, fieldIndex * FLOAT);
}

/// The scenery's codes: its atlas grid, sprites, objects and its image.
/// `SCENE_VALUE`, for a value a scene module hands the engine, is in `SCENE_MODULE_ERRORS`.
export const SCENERY_ERRORS = {
  SCENERY_ATLAS:
    "The scenery atlas grid is bad: cols and rows are at least 1, each pixel size is a whole number of cells, and the grid has at most 65,536 cells.",
  SCENERY_SPRITE:
    "A sprite is bad: its cell is outside the grid or declared twice, its cell block does not fit, or its size is not a positive finite number.",
  SCENERY_ASSET:
    "A scenery asset is bad: its cell is outside the grid, or its cell block does not fit the grid.",
  SCENERY_PLACED: "A placed object names an asset the track does not declare.",
  SCENERY_OBJECT_SPRITE: "An object uses a sprite that the track does not declare.",
  SCENERY_OBJECT_S: "An object is outside the track, or one of its positions is not a finite number.",
  SCENERY_SCALE: "An object's scale must be a finite number, 0 or more. 0 hides the object.",
  SCENERY_ROTATION: "An object's rotation must be a finite number.",
  SCENERY_ORIGIN: "An object's rotation origin must be on the card: each part from 0 to 1.",
  SCENERY_ANIM: "An object has an animate, oscillate or shape key. Animation moved to the scene module.",
  SCENERY_CAPACITY: "The track has more scenery quads than one draw can index.",
  SCENERY_IMAGE_MISSING: "The scenery layer has no image to draw from.",
} as const;

export class SceneryPass {
  private gl: WebGLRenderingContext;
  private engine: Engine;
  private sceneryProgram: WebGLProgram | null = null;
  private sceneryBuffer: WebGLBuffer | null = null;
  // quad-index-buffer RFC: the static [0,1,2,0,2,3]-per-quad index pattern, uploaded ONCE.
  private sceneryIndexBuffer: WebGLBuffer | null = null;
  private sceneryLoc: {
    a_cornerX: number;
    a_cornerY: number;
    a_cornerZ: number;
    a_u: number;
    a_v: number;
  } | null = null;
  /// The attribute locations of `sceneryLoc`, built once (see `disableAttributes`).
  private sceneryLocList: readonly number[] = [];
  // Per-frame camera uniforms (project-in-shader, scenery slice): Rust builds ONE camera per frame
  // (Engine::fill_camera), JS forwards it opaquely, no camera math runs here.
  private sceneryUni: {
    u_camPos: WebGLUniformLocation | null;
    u_camForward: WebGLUniformLocation | null;
    u_aspect: WebGLUniformLocation | null;
  } | null = null;
  private sceneryTexture: WebGLTexture | null = null;
  /// The light uniforms, for a program compiled lit; `null` for an unlit scene, which makes no light call.
  private sceneryLight: LightUniforms | null = null;
  /// The sheet's pixel size, kept at its upload (asset-image.md): the write of a page image
  /// compares it with the pixel size the track's atlas grid describes, and refuses a sheet of
  /// another size than its grid.
  private sheetPixels: { width: number; height: number } | null = null;

  /// `lights` is how many lights the program loops over. `null` — left out — is an unlit scene: the
  /// shader files compile as they are.
  constructor(gl: WebGLRenderingContext, engine: Engine, lights: number | null = null) {
    this.gl = gl;
    this.engine = engine;
    const bounds = engine.depth_bounds(); // exactly [SCALE_NEAR, SCALE_FAR] from Rust; static, persists on the program

    // ── Scenery program (roadside-objects ST3) — compiled ONLY when scenery is declared
    // (max_scenery_draw_bytes > 0), the field's gate. With no scenery the program is never built and the
    // pass is never reached ⇒ the road + field are byte-identical to today (contract 6.1). When scenery IS
    // declared, the pass still waits for an atlas (setSceneryAtlas) before drawing — the async image lag.
    if (engine.max_scenery_draw_bytes() > 0) {
      this.sceneryProgram = lights === null
        ? createProgram(gl, SCENERY_VERTEX_SHADER_SRC, SCENERY_FRAGMENT_SHADER_SRC)
        : createProgram(gl, ...litSources(SCENERY_VERTEX_SHADER_SRC, SCENERY_FRAGMENT_SHADER_SRC, lights));
      this.sceneryLight = lights === null ? null : lightLocations(gl, this.sceneryProgram);
      this.sceneryLoc = {
        a_cornerX: gl.getAttribLocation(this.sceneryProgram, "a_cornerX"),
        a_cornerY: gl.getAttribLocation(this.sceneryProgram, "a_cornerY"),
        a_cornerZ: gl.getAttribLocation(this.sceneryProgram, "a_cornerZ"),
        a_u: gl.getAttribLocation(this.sceneryProgram, "a_u"),
        a_v: gl.getAttribLocation(this.sceneryProgram, "a_v"),
      };
      this.sceneryLocList = Object.values(this.sceneryLoc);
      this.sceneryUni = {
        u_camPos: gl.getUniformLocation(this.sceneryProgram, "u_camPos"),
        u_camForward: gl.getUniformLocation(this.sceneryProgram, "u_camForward"),
        u_aspect: gl.getUniformLocation(this.sceneryProgram, "u_aspect"),
      };
      gl.useProgram(this.sceneryProgram); // the uniforms below bind to the active program
      // Same depth bounds as the road (the sprite pass shares its depth space — ST4 occlusion) + the
      // atlas sampler on unit 0.
      gl.uniform1f(
        gl.getUniformLocation(this.sceneryProgram, "u_scaleNear"),
        bounds[0]!,
      );
      gl.uniform1f(
        gl.getUniformLocation(this.sceneryProgram, "u_scaleFar"),
        bounds[1]!,
      );
      gl.uniform1i(gl.getUniformLocation(this.sceneryProgram, "u_atlas"), 0); // u_atlas samples texture unit 0
      // u_cameraDepth is a Rust CONST — static like the depth bounds, read ONCE (OQ4, project-in-shader.md).
      gl.uniform1f(
        gl.getUniformLocation(this.sceneryProgram, "u_cameraDepth"),
        engine.camera_depth(),
      );
      // u_nearPlane: same treatment — NEAR_PLANE is a Rust CONST, read ONCE. Feeds the shader's per-vertex
      // near-clip safety net (feedback_near_clip_cull_needs_per_corner.md) — the authoritative all-4-corners
      // gate lives in Rust's `SceneryLayer::emit`; this is defense-in-depth for a single unsafe vertex.
      gl.uniform1f(
        gl.getUniformLocation(this.sceneryProgram, "u_nearPlane"),
        engine.near_plane(),
      );
      // Size the scenery GL store ONCE to the worst case (road/field-store parity), null data; per-frame
      // bufferSubData fills a sized sub-range from the zero-copy view — no realloc, no overflow.
      this.sceneryBuffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, this.sceneryBuffer);
      gl.bufferData(
        gl.ARRAY_BUFFER,
        engine.max_scenery_draw_bytes(),
        gl.DYNAMIC_DRAW,
      );

      // quad-index-buffer Phase 6: scenery's quad count is the CONFIGURED object count (unbounded — it
      // does not shrink with VIEW_DISTANCE the way the road's per-frame window does), so it needs the
      // fail-loud Uint16-capacity guard — a config that would corrupt rendering never gets the chance to.
      // (The field's worst case has the same unbounded term but is guarded per bucket at draw time, and
      // the road's window bound is guarded exactly at construction.)
      const maxQuads =
        engine.max_scenery_draw_bytes() /
        4 /
        SCENERY_FLOATS_PER_VERTEX /
        VERTS_PER_QUAD_INDEXED;
      assertQuadCapacity("scenery", maxQuads, "SCENERY_CAPACITY", SCENERY_ERRORS.SCENERY_CAPACITY);
      this.sceneryIndexBuffer = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.sceneryIndexBuffer);
      gl.bufferData(
        gl.ELEMENT_ARRAY_BUFFER,
        buildQuadIndices(maxQuads),
        gl.STATIC_DRAW,
      );
    }
  }

  /// Register the JS-owned sprite atlas for the scenery pass (contract §7). Straight (non-premult)
  /// RGBA + CLAMP_TO_EDGE + NEAREST + NO mipmaps ⇒ NPOT-legal (no power-of-two requirement, unlike the
  /// field's REPEAT/mipmapped tile) and hazard-free (the §12/§13 black-fringe / mip-coverage traps are
  /// LINEAR/mip artifacts). `createScene` calls it with `scenery({ atlas })`. The sheet's pixel size is
  /// kept here: `setCellImage` refuses a write into a sheet of another size than its grid describes.
  setSceneryAtlas(bitmap: TexImageSource): void {
    if (!this.sceneryProgram) return; // no scenery program ⇒ nothing will ever bind this atlas
    // Straight RGBA — alpha IS the blend source (the field uploads RGB, opaque). The H1 JS-only path.
    this.sheetPixels = pixelSize(bitmap);
    this.sceneryTexture = uploadGridAtlas(this.gl, bitmap);
  }

  /// Write a page image into one asset's cell block, on the sheet the GPU already holds
  /// (`Scene.setAssetImage`, asset-image.md). Every check runs before the first GL call
  /// (PRINCIPLES §7): the sheet must be uploaded, the block's rectangle comes from the engine
  /// (the engine owns the grid), the sheet must be the pixel size the grid describes, the image
  /// must have pixels, and an `ImageData` must be the block's own size (`drawImage` takes none).
  /// Then exactly three calls: unit 0 active, the sheet bound there, `texSubImage2D` into the
  /// block. The format and type match the sheet's own upload (`RGBA`, `UNSIGNED_BYTE`,
  /// `uploadGridAtlas`) — the type must match what defined the texture (WebGL 1.0, "Texture
  /// Type in TexSubImage2D Calls"); no pixel-store parameter is set (its initial values hold).
  /// The scene gives `code` and `message`: the pass cannot import `SCENE_ERRORS` without a
  /// cycle, as the sky image cannot (`BackdropPass.setSkyImage`).
  setCellImage(asset: number, image: TexImageSource, code: string, message: string): void {
    const gl = this.gl;
    if (!this.sceneryTexture || !this.sheetPixels) {
      throw new MovebyError(code, `${message} (the sheet has not arrived yet)`);
    }
    const rect = this.engine.asset_cell_rect(asset);
    if (rect.length === 0) {
      throw new MovebyError(code, `${message} (asset ${asset}: the engine names no block)`);
    }
    // Six parts, named one by one: the guard above proved each is there (`noUncheckedIndexedAccess`).
    const x = rect[0]!;
    const y = rect[1]!;
    const width = rect[2]!;
    const height = rect[3]!;
    const gridPxWidth = rect[4]!;
    const gridPxHeight = rect[5]!;
    if (this.sheetPixels.width !== gridPxWidth || this.sheetPixels.height !== gridPxHeight) {
      throw new MovebyError(
        code,
        `${message} (the sheet is ${this.sheetPixels.width} × ${this.sheetPixels.height} texels, the grid describes ${gridPxWidth} × ${gridPxHeight})`,
      );
    }
    const { width: imageWidth, height: imageHeight } = pixelSize(image);
    if (imageWidth === 0 || imageHeight === 0) {
      throw new MovebyError(code, `${message} (the image is ${imageWidth} × ${imageHeight})`);
    }
    if ("data" in image && (imageWidth !== width || imageHeight !== height)) {
      throw new MovebyError(
        code,
        `${message} (ImageData ${imageWidth} × ${imageHeight}, the block is ${width} × ${height})`,
      );
    }
    const source = scaleToSize(image, width, height);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.sceneryTexture);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, gl.RGBA, gl.UNSIGNED_BYTE, source);
  }

  // The textured-billboard pass (roadside-objects ST3). Runs after the road, the field, and the sky — so
  // above-horizon sprite pixels draw onto the FRESH sky (the sky fill is colour-only; depth survives it,
  // so behind-crest sprites still depth-reject against the road/ground).
  // `lights` is the frame's light, for a lit scene: the scene filled it for this frame.
  draw(camera: CameraViews, lights: Lighting | null = null): void {
    const gl = this.gl;
    if (!this.sceneryProgram || !this.sceneryLoc || !this.sceneryTexture)
      return;

    gl.useProgram(this.sceneryProgram);
    if (this.sceneryLight && lights) uploadLights(gl, this.sceneryLight, lights);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.sceneryBuffer);
    // Zero-copy scenery upload (the field seam): fill_scenery_and_view() refills the reused scenery_vbuf
    // and returns a VIEW over WASM memory — consume it (bufferSubData into the sized-once store) before
    // any further WASM call. One atlas ⇒ ONE draw, so the vert count is view.length / stride (no buckets).
    const view = this.engine.fill_scenery_and_view();
    if (view.length === 0) return; // nothing in view this frame ⇒ nothing to upload or draw
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, view);

    // The field twin's stride, but scenery's own: [cornerX, cornerY, cornerZ, u, v] — world-space
    // corners + RAW UV, 5 floats × 4 bytes (SCENERY_FLOATS_PER_VERTEX, module-level above).
    bindFloat(gl, this.sceneryLoc.a_cornerX, 0);
    bindFloat(gl, this.sceneryLoc.a_cornerY, 1);
    bindFloat(gl, this.sceneryLoc.a_cornerZ, 2);
    bindFloat(gl, this.sceneryLoc.a_u, 3);
    bindFloat(gl, this.sceneryLoc.a_v, 4);

    // Per-frame camera uniforms — Rust builds ONE camera (Engine::fill_camera), the scene filled it for this
    // frame, and JS forwards it opaquely; it is [pos.x,y,z, forward.x,y,z] (6 floats — right/up are DERIVED in
    // the shader from forward, never sent, camera.rs Camera::right()).
    if (this.sceneryUni) {
      const cam = camera.current();
      gl.uniform3fv(this.sceneryUni.u_camPos, cam.position);
      gl.uniform3fv(this.sceneryUni.u_camForward, cam.forward);
      // aspect is applied EXACTLY ONCE, here — never baked into the camera (project-in-shader.md).
      gl.uniform1f(this.sceneryUni.u_aspect, this.engine.aspect());
    }

    // Alpha-blend pass: the depth TEST stays on (occlusion against the opaque road + field), but the
    // depth WRITE is suppressed so a sprite's transparent margins don't punch holes in the depth buffer.
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); // straight-alpha OVER (matches the non-premult upload)
    gl.depthMask(false);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.sceneryTexture);
    // quad-index-buffer Phase 6: view.length / SCENERY_FLOATS_PER_VERTEX is a post-dedupe VERTEX count
    // (4 unique corners/quad) — one more division by VERTS_PER_QUAD_INDEXED gets the quad count.
    const quadCount =
      view.length / SCENERY_FLOATS_PER_VERTEX / VERTS_PER_QUAD_INDEXED;
    // Re-bind every frame: WebGL1 has no VAO, so ELEMENT_ARRAY_BUFFER is global GL state.
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.sceneryIndexBuffer);
    gl.drawElements(gl.TRIANGLES, quadCount * 6, gl.UNSIGNED_SHORT, 0);
    disableAttributes(gl, this.sceneryLocList);

    // RESTORE. depthMask(true) is LOAD-BEARING: the write-mask also gates gl.clear(DEPTH_BUFFER_BIT), so
    // leaving it false would no-op the NEXT frame's depth clear → stale depth accumulates → frame 2
    // corrupts. (A leftover BLEND-enable is harmless — opaque fragments output alpha 1 — but restore both.)
    gl.depthMask(true);
    gl.disable(gl.BLEND);
  }
}
