// ── Text pass (engine-text.v1, 1.1.0 road-only) — null when no text is declared ───────────────────
// A textured glyph-billboard pass, parallel to scenery: its own program + VBO + the gl.ALPHA glyph atlas.
// Built only when the engine declares text (max_text_draw_bytes > 0); otherwise null and never drawn, so
// the road + field + scenery stay byte-identical (contract 6.1). Drawn LAST (after scenery): road-anchored
// glyphs, depth-TESTED, blended, back-to-front with scenery. One drawElements PER
// LABEL, so each gets its own `u_color`; the stride is text's own (text is the one pass still projected
// in Rust).

/// <reference path="../glsl.d.ts" />
import type { Engine } from "@repo/wasm-engine";

// ── GLSL shader sources ───────────────────────────────────────────────────────
//
// The GLSL lives in ./shaders/*.glsl, raw-imported as strings (bun's `text` loader — bunfig.toml; the
// app runtime loads them the same way). text.vert.glsl is a PASS-THROUGH (text is still projected in
// Rust — scenery/road/field project in GLSL); text.frag.glsl reads the gl.ALPHA coverage and shares the
// `u_scaleFar` uniform with the vertex stage, so the two stages' precision must match (see
// text.vert.glsl).
import TEXT_VERTEX_SHADER_SRC from "../shaders/text.vert.glsl";
import TEXT_FRAGMENT_SHADER_SRC from "../shaders/text.frag.glsl";

import {
  assertMipmapable,
  assertQuadCapacity,
  buildQuadIndices,
  createProgram,
  disableAttributes,
  drawQuadRange,
  VERTS_PER_QUAD_INDEXED,
  type LightUniforms,
  type Lighting,
  lightLocations,
  litSources,
  uploadLights,
} from "../utils";

// Text stride [ndc_x, ndc_y, scale, uScaled, vScaled] — matches base/consts.rs TEXT_FLOATS_PER_VERTEX.
const TEXT_FLOATS_PER_VERTEX = 5;
const FLOAT = 4; // bytes per f32
const STRIDE = TEXT_FLOATS_PER_VERTEX * FLOAT; // 20 bytes per vertex

/// Point one attribute at its float of the interleaved vertex, and turn it on. A module function, not a
/// closure of `draw`: a closure is a new object on every frame (frame-static-memory).
function bindFloat(gl: WebGLRenderingContext, loc: number, fieldIndex: number): void {
  if (loc < 0) return; // attribute optimised away — skip
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(loc, 1, gl.FLOAT, false, STRIDE, fieldIndex * FLOAT);
}

/// The text layer's codes: its font, its labels and its image.
export const TEXT_ERRORS = {
  TEXT_FONT: "The font is bad: scaleW, scaleH and lineHeight are finite and above 0, and base is finite and 0 or more.",
  TEXT_GLYPH: "A glyph has a bad rectangle, a negative size, or an offset or advance that is not a finite number.",
  TEXT_GLYPH_DUP: "The font declares one glyph twice.",
  TEXT_LABEL:
    "A label is bad: its height is a finite number, 0 or more (0 hides it), and each part of its colour is from 0 to 1.",
  TEXT_ROAD_S: "A label is outside the track, or one of its positions is not a finite number.",
  TEXT_CODEPOINT: "A label has a character with no glyph in the font.",
  TEXT_ANIM: "A label has an animate or shape key. Animation moved to the scene module.",
  TEXT_CAPACITY: "The track has more glyph quads than one draw can index.",
  TEXT_IMAGE_MISSING: "The text layer has no image to draw from.",
  TEXT_IMAGE_SIZE: "The text atlas image must be loaded, with power-of-two sides such as 256 × 256.",
} as const;

export class TextPass {
  private gl: WebGLRenderingContext;
  private engine: Engine;
  private textProgram: WebGLProgram | null = null;
  private textBuffer: WebGLBuffer | null = null;
  // quad-index-buffer RFC: the static [0,1,2,0,2,3]-per-quad index pattern, uploaded ONCE.
  private textIndexBuffer: WebGLBuffer | null = null;
  private textLoc: {
    a_ndcX: number;
    a_ndcY: number;
    a_scale: number;
    a_uScaled: number;
    a_vScaled: number;
  } | null = null;
  /// The attribute locations of `textLoc`, built once (see `disableAttributes`).
  private textLocList: readonly number[] = [];
  // u_color is set PER LABEL in draw() (each label has one colour but the buffer is one contiguous emit).
  private uColor: WebGLUniformLocation | null = null;
  private textTexture: WebGLTexture | null = null;
  /// The light uniforms, for a program compiled lit; `null` for an unlit scene, which makes no light call.
  private textLight: LightUniforms | null = null;
  /// The aspect a lit program's VERTEX stage reads to send each corner's place to the fragment stage
  /// (light-sources.md); `null` for an unlit scene.
  private textAspect: WebGLUniformLocation | null = null;

  /// `lights` is how many lights the program loops over. `null` — left out — is an unlit scene: the
  /// shader files compile as they are.
  constructor(gl: WebGLRenderingContext, engine: Engine, lights: number | null = null) {
    this.gl = gl;
    this.engine = engine;
    const bounds = engine.depth_bounds(); // exactly [SCALE_NEAR, SCALE_FAR] from Rust; static, persists

    // Compiled ONLY when text is declared (max_text_draw_bytes > 0). With no text the program is never built
    // and the pass is never reached ⇒ road + field + scenery are byte-identical to today (contract 6.1).
    if (engine.max_text_draw_bytes() > 0) {
      this.textProgram = lights === null
        ? createProgram(gl, TEXT_VERTEX_SHADER_SRC, TEXT_FRAGMENT_SHADER_SRC)
        : createProgram(gl, ...litSources(TEXT_VERTEX_SHADER_SRC, TEXT_FRAGMENT_SHADER_SRC, lights));
      this.textLight = lights === null ? null : lightLocations(gl, this.textProgram);
      this.textAspect = lights === null ? null : gl.getUniformLocation(this.textProgram, "u_aspect");
      this.textLoc = {
        a_ndcX: gl.getAttribLocation(this.textProgram, "a_ndcX"),
        a_ndcY: gl.getAttribLocation(this.textProgram, "a_ndcY"),
        a_scale: gl.getAttribLocation(this.textProgram, "a_scale"),
        a_uScaled: gl.getAttribLocation(this.textProgram, "a_uScaled"),
        a_vScaled: gl.getAttribLocation(this.textProgram, "a_vScaled"),
      };
      this.textLocList = Object.values(this.textLoc);
      gl.useProgram(this.textProgram); // the uniforms below bind to the active program
      // Same depth bounds as the road (text shares its depth space — road-anchored occlusion) + the atlas
      // sampler on unit 0 + the fade reference. u_color is per-label (set in draw), so only its loc is kept.
      gl.uniform1f(
        gl.getUniformLocation(this.textProgram, "u_scaleNear"),
        bounds[0]!,
      );
      gl.uniform1f(
        gl.getUniformLocation(this.textProgram, "u_scaleFar"),
        bounds[1]!,
      );
      gl.uniform1i(gl.getUniformLocation(this.textProgram, "u_atlas"), 0); // u_atlas samples texture unit 0
      // The focal length is a Rust const, read once. Only a lit program declares it: its vertex stage sends
      // each corner's place to the light.
      if (lights !== null) {
        gl.uniform1f(gl.getUniformLocation(this.textProgram, "u_cameraDepth"), engine.camera_depth());
      }
      this.uColor = gl.getUniformLocation(this.textProgram, "u_color");
      // Size the text GL store ONCE to the worst case (road/field/scenery-store parity), null data; per-frame
      // bufferSubData fills a sized sub-range from the zero-copy view — no realloc, no overflow.
      this.textBuffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, this.textBuffer);
      gl.bufferData(
        gl.ARRAY_BUFFER,
        engine.max_text_draw_bytes(),
        gl.DYNAMIC_DRAW,
      );

      // quad-index-buffer Phase 8 (the capstone phase — composes both the ranged-draw conversion,
      // Phase 4's mechanism, and the fail-loud capacity guard, Phase 6's): text's quad count is
      // Σ every configured label's glyph-quad count — unbounded like scenery's, not
      // VIEW_DISTANCE-window-bounded — so it needs the same guard.
      const maxQuads =
        engine.max_text_draw_bytes() /
        4 /
        TEXT_FLOATS_PER_VERTEX /
        VERTS_PER_QUAD_INDEXED;
      assertQuadCapacity("text", maxQuads, "TEXT_CAPACITY", TEXT_ERRORS.TEXT_CAPACITY);
      this.textIndexBuffer = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.textIndexBuffer);
      gl.bufferData(
        gl.ELEMENT_ARRAY_BUFFER,
        buildQuadIndices(maxQuads),
        gl.STATIC_DRAW,
      );
    }
  }

  /// Register the JS-owned glyph atlas for the text pass (contract §7). **gl.ALPHA** — only the alpha
  /// channel is kept (the glyph coverage mask, ¼ VRAM ≈ 64 KB; the shader reads `.a`, colour comes from
  /// `u_color`) — + `generateMipmap`, which needs a LOADED, power-of-two image (WebGL 1 makes any other
  /// size texture-incomplete → black coverage, no GL error anyone reads; checked here, not left to the
  /// page) + `CLAMP_TO_EDGE` + **NEAREST mag** (crunchy retro up close) / **LINEAR_MIPMAP_LINEAR min**
  /// (clean, shimmer-free far). `createScene` calls it with `text({ atlas })`.
  setTextAtlas(bitmap: TexImageSource): void {
    assertMipmapable(
      "TEXT_IMAGE_SIZE",
      TEXT_ERRORS.TEXT_IMAGE_SIZE,
      "text({ atlas })",
      bitmap,
    );
    const gl = this.gl;
    if (!this.textProgram) return; // no text program ⇒ nothing will ever bind this atlas
    const tex = gl.createTexture();
    if (!tex) throw new Error("createTexture failed");
    gl.bindTexture(gl.TEXTURE_2D, tex);
    // gl.ALPHA upload — the source RGBA's alpha channel becomes the coverage mask (the field's RGB / scenery's
    // RGBA twin, diverging by one enum: text is 1-channel coverage, not colour).
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      gl.ALPHA,
      gl.ALPHA,
      gl.UNSIGNED_BYTE,
      bitmap,
    );
    gl.generateMipmap(gl.TEXTURE_2D); // POT (checked in setTextAtlas) → legal; a coverage mask mipmaps correctly
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); // glyph rects → no REPEAT
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(
      gl.TEXTURE_2D,
      gl.TEXTURE_MIN_FILTER,
      gl.LINEAR_MIPMAP_LINEAR,
    ); // clean, shimmer-free far
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST); // crunchy retro up close
    this.textTexture = tex;
  }

  // The glyph-billboard pass (engine-text.v1, 1.1.0 road-only). Uploads the zero-copy text view, then draws
  // ONE drawElements per label (text_draw_ranges' [start, count, r, g, b] tuples): set u_color, draw. All
  // labels are road-anchored (depth-TESTED, occluded by hills/scenery per-pixel). depthMask is off for the
  // WHOLE pass (text never writes depth); BLEND is straight-alpha OVER.
  // `lights` is the frame's light, for a lit scene: the scene filled it for this frame.
  draw(lights: Lighting | null = null): void {
    const gl = this.gl;
    if (!this.textProgram || !this.textLoc || !this.textTexture) return;

    gl.useProgram(this.textProgram);
    if (this.textLight && lights) uploadLights(gl, this.textLight, lights);
    // A lit program finds each corner's place from the corner Rust projected: ndc_x = scale · right /
    // aspect. So the vertex stage reads the aspect back.
    if (this.textAspect) gl.uniform1f(this.textAspect, this.engine.aspect());
    gl.bindBuffer(gl.ARRAY_BUFFER, this.textBuffer);
    // Zero-copy text upload (the scenery seam): fill_text_and_view() refills the reused text_vbuf and returns
    // a VIEW over WASM memory — consume it (bufferSubData) before any further WASM call. text_draw_ranges()
    // below reads THIS fill's cached per-label buckets (no second emit).
    const view = this.engine.fill_text_and_view();
    if (view.length === 0) return; // nothing in view this frame ⇒ nothing to upload or draw
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, view);

    // Text's own stride: [ndc_x, ndc_y, scale, uScaled, vScaled] — 5 floats × 4 bytes (TEXT_FLOATS_PER_VERTEX,
    // module-level above).
    bindFloat(gl, this.textLoc.a_ndcX, 0);
    bindFloat(gl, this.textLoc.a_ndcY, 1);
    bindFloat(gl, this.textLoc.a_scale, 2);
    bindFloat(gl, this.textLoc.a_uScaled, 3);
    bindFloat(gl, this.textLoc.a_vScaled, 4);

    // Alpha-blend pass; depthMask OFF for the whole pass (text writes no depth — its transparent margins must
    // not punch holes). Road labels are depth-TESTED (occluded per-pixel), so the depth TEST stays enabled.
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); // straight-alpha OVER (matches the non-premult upload)
    gl.enable(gl.DEPTH_TEST);
    gl.depthMask(false);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.textTexture);

    // quad-index-buffer Phase 8: re-bind every frame — WebGL1 has no VAO, so ELEMENT_ARRAY_BUFFER is
    // global GL state and road/field/scenery each bind their OWN index buffer too.
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.textIndexBuffer);

    // Per-label [start, count, r, g, b, a] tuples (all road-anchored, depth-tested). Only u_color changes per
    // label; the depth TEST stays enabled (set above, restored below).
    const ranges = this.engine.text_draw_ranges();
    for (let i = 0; i + 5 < ranges.length; i += 6) {
      const start = ranges[i]!;
      const count = ranges[i + 1]!;
      gl.uniform4f(this.uColor, ranges[i + 2]!, ranges[i + 3]!, ranges[i + 4]!, ranges[i + 5]!);
      drawQuadRange(gl, start, count);
    }
    disableAttributes(gl, this.textLocList);

    // RESTORE. depthMask(true) is LOAD-BEARING: the write-mask gates gl.clear(DEPTH_BUFFER_BIT), so leaving
    // it false would no-op the NEXT frame's depth clear → stale depth corrupts frame 2. Disable BLEND (the
    // depth TEST stayed enabled the whole pass — road labels are depth-tested).
    gl.depthMask(true);
    gl.disable(gl.BLEND);
  }
}
