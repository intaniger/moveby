// webgl.ts — Wires the WASM vertex buffer into a WebGL canvas.
//
// Audience note (no GL background assumed):
//   WebGL is a low-level drawing API. Instead of "draw a rectangle here",
//   you write tiny GPU programs (shaders) and feed them raw number arrays.
//   This file bridges the Rust engine → raw floats → GPU → pixels pipeline.

import type { Engine } from "@repo/wasm-engine";
import { RoadPass, FieldPass, SceneryPass, SkyPass, TextPass } from "./passes";

// ── SceneRenderer ─────────────────────────────────────────────────────────────

export class SceneRenderer {
  private gl: WebGLRenderingContext;

  // ── Road pass — the base road ribbon. Always built; drawn FIRST each frame. ──────────────────
  private road: RoadPass;

  // ── Sky pass (sky-cloud.md) — the analytic cloud. Always built (procedural GLSL, no atlas to wait
  // on, like road) — drawn AFTER the sky-blue overpaint and BEFORE scenery, so scenery/text still land
  // on top of it. ──────────────────────────────────────────────────────────────────────────────────
  private sky: SkyPass;

  // The renderer owns its engine for its lifetime, bound once at construction (immutable). This lets the
  // depth-map bounds AND the GL vertex store be set up in the constructor — no per-frame lazy-init flag.
  private engine: Engine;

  // ── Field pass (engine-scenery-field.v1) — null when no spans are declared ──────────────────
  // Owns the second program + its own VBO + a texture registry; drawn AFTER the road. Built only when
  // the engine declares field spans (max_field_draw_bytes > 0); otherwise null and the road stays
  // byte-identical to today (guarantee §6.1).
  private field: FieldPass | null = null;

  // ── Scenery pass (engine-scenery-objects.v1, roadside-objects ST0) — null when no scenery declared ──
  // Owns the third program + its own VBO + the sprite atlas; drawn LAST (after the sky overpaint). Built
  // only when the engine declares scenery (max_scenery_draw_bytes > 0); otherwise null and never drawn.
  private scenery: SceneryPass | null = null;

  // ── Text pass (engine-text.v1) — null when no text is declared ──────────────────────────────
  // Owns the fourth program + its own VBO + the gl.ALPHA glyph atlas; drawn AFTER scenery (road-anchored
  // glyphs depth-tested, blended back-to-front with scenery — 1.1.0 road-only). Built
  // only when the engine declares text (max_text_draw_bytes > 0); otherwise null and never drawn.
  private text: TextPass | null = null;

  private latestTimestamp: number = 0;

  constructor(canvas: HTMLCanvasElement, engine: Engine) {
    // getContext('webgl') hands us a WebGLRenderingContext — think of it as
    // the "connection" to the GPU for this canvas.
    //
    // { alpha: false }: this scene is ALWAYS fully opaque (ground + sky fill the whole frame, every
    // frame) — so the canvas itself should be too. Without this, WebGL's default `alpha:true` context
    // means the browser composites the canvas's OWN alpha channel against whatever DOM content sits
    // behind it. A blended pass (e.g. the sky pass's soft cloud edges) legitimately writes a
    // less-than-1 alpha into the framebuffer there — SRC_ALPHA blending applies to alpha too, so a
    // cloud fragment at alpha 0.85 leaves the canvas pixel at 0.85² + 1·0.15 ≈ 0.87, not 1.0 — and at
    // that alpha the page's own text (positioned behind the fixed-position canvas, normally fully
    // hidden by an opaque canvas) visibly bled through. `alpha:false` makes the browser treat the
    // canvas as opaque unconditionally, so no per-pixel alpha value can ever leak page content through
    // it — the fix is at the boundary, not in every blended pass's math.
    //
    // NOTE: a canvas's WebGL context is fixed at its FIRST getContext() call for the canvas's whole
    // lifetime — passing `{ alpha: false }` HERE is a no-op if anything already called getContext() on
    // this same canvas with different options first. `EngineCanvas.svelte`'s WebGL-capability probe
    // does exactly that (and runs first) — it carries the matching `{ alpha: false }`, and that is the
    // call that actually decides this. Kept here too so this constructor is correct read on its own.
    const gl = canvas.getContext("webgl", { alpha: false });
    if (!gl) throw new Error("WebGL not supported");
    this.gl = gl;

    // The renderer owns its engine for its lifetime, bound once at construction (immutable).
    this.engine = engine;

    // ── Road pass — always built (the road is never optional); drawn FIRST each frame. ──
    this.road = new RoadPass(gl, engine);

    // ── Sky pass — always built, like road (procedural GLSL, no atlas gate). ──
    this.sky = new SkyPass(gl);

    // ── Field pass — built ONLY if the engine declares field spans (max_field_draw_bytes > 0); else
    // null and the field pass never runs ⇒ the road stays byte-identical to today (guarantee §6.1).
    this.field =
      engine.max_field_draw_bytes() > 0 ? new FieldPass(gl, engine) : null;

    // ── Scenery pass — built ONLY when scenery is declared (max_scenery_draw_bytes > 0), the field's
    // gate. With no scenery the pass is null and never reached ⇒ the road + field are byte-identical to
    // today (contract 6.1). When scenery IS declared, the pass still waits for an atlas (setSceneryAtlas)
    // before drawing — the async image lag.
    this.scenery =
      engine.max_scenery_draw_bytes() > 0 ? new SceneryPass(gl, engine) : null;

    // ── Text pass — built ONLY when text is declared (max_text_draw_bytes > 0). With no text the pass is
    // null and never reached ⇒ road + field + scenery are byte-identical to today (contract 6.1). When text
    // IS declared, the pass still waits for an atlas (setTextAtlas) before drawing — the async image lag.
    this.text =
      engine.max_text_draw_bytes() > 0 ? new TextPass(gl, engine) : null;
  }

  render(timestamp: number): void {
    const gl = this.gl;
    const engine = this.engine;
    const canvas = gl.canvas as HTMLCanvasElement;

    // Keep the canvas pixel dimensions in sync with its CSS display size.
    // Without this, drawing is blurry or incorrectly scaled.
    if (
      canvas.width !== canvas.clientWidth ||
      canvas.height !== canvas.clientHeight
    ) {
      canvas.width = canvas.clientWidth;
      canvas.height = canvas.clientHeight;
    }

    // Aspect-correct the projection to the live viewport (aspect-ratio-correction RFC): the engine
    // divides ndc_x by canvasW/canvasH so a landscape canvas does not stretch the scene horizontally.
    // A cheap per-frame f32 store; the engine fail-soft-ignores a degenerate (e.g. 0-height) ratio.
    engine.set_aspect(canvas.width / canvas.height);

    // dt in seconds; skip physics on the very first frame to avoid a large jump.
    const dt =
      this.latestTimestamp === 0
        ? 0
        : (timestamp - this.latestTimestamp) / 1000;
    this.latestTimestamp = timestamp;

    engine.update(dt);

    // Tell WebGL which portion of the canvas to draw into (all of it).
    gl.viewport(0, 0, canvas.width, canvas.height);

    // Background = ground below the visible horizon, sky above it. The horizon is the highest point of
    // the road ribbon over the visible window (engine.horizon_ndc_y(), per frame) — NOT a fixed line:
    // on this climbing route it sits at ndc_y ≈ +0.024, above screen centre. Clear the WHOLE canvas to
    // the ground colour (so any pixel the road/field miss reads as ground, never sky), draw road + field
    // on top, then overpaint SKY above the horizon at the END of the frame. This is the backstop the
    // field itself cannot provide: the field is depth-capped at NEAR+VIEW and its outer edge FOLDS on
    // the inside of a sharp bend, leaving thin sky slivers between strips — filling ground up to the
    // horizon turns every such sliver (all of them below the horizon) into ground.
    const horizonNdcY = engine.horizon_ndc_y(); // top of the visible road ribbon, ndc_y ∈ [-1, 1]
    // ndc_y → screen row from the bottom: (ndcY + 1) / 2 × height. Ground occupies rows [0, groundRows].
    const groundRows = Math.max(
      0,
      Math.min(
        canvas.height,
        Math.round(((horizonNdcY + 1) / 2) * canvas.height),
      ),
    );
    gl.clearColor(0.6, 0.584, 0.165, 1.0); // ground = grass-texture.webp (v3) mean (seamless at the horizon)
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

    // Depth-test: keep the per-pixel NEAREST fragment (smallest gl_Position.z), independent of
    // draw order. LEQUAL (not LESS) lets a later fragment at EQUAL depth still draw — needed so
    // text can sit on a billboard at the same depth (roadside-scenery). See depth-test.md.
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);

    // ── Road pass — drawn FIRST, into the freshly-cleared colour + depth buffers. ──
    this.road.draw();

    // ── Field pass — rides INSIDE render(), AFTER the road (contract §7) ─────────
    // Same depth buffer + the same w=1 depth space, so the opaque ground depth-tests against the road
    // per-pixel (order-free). A no-op when no spans are declared or no tile has loaded yet.
    this.field?.draw();

    // ── Sky overpaint — the SECOND half of the background backstop ───────────────
    // Repaint everything ABOVE the horizon sky-blue. Colour-only scissored clear of the top band;
    // depth is untouched (geometry already drawn). This covers the field's inside-bend OVERSHOOT —
    // grass whose outer corner projects above the road's far line — so the sky reads clean, and pairs
    // with the ground-coloured full clear above to guarantee: ground below the horizon, sky above it,
    // no slivers either side. groundRows == height (steep climb, road fills the screen) ⇒ zero-height
    // band ⇒ the clear is a no-op.
    if (groundRows < canvas.height) {
      gl.enable(gl.SCISSOR_TEST);
      gl.scissor(0, groundRows, canvas.width, canvas.height - groundRows);
      gl.clearColor(0.53, 0.81, 0.98, 1.0); // sky blue
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.disable(gl.SCISSOR_TEST);
    }

    // ── Sky pass (sky-cloud.md) — the analytic cloud, blended over the fresh sky-blue. Draws BEFORE
    // scenery, so scenery/text still land on top of it. Reuses the SAME groundRows/scissor band the
    // overpaint above just used (passed in, not recomputed — sky-cloud.md §3) and no-ops on the same
    // steep-climb guard (groundRows >= canvas.height ⇒ zero-height sky band).
    this.sky.draw(engine, groundRows, canvas.width, canvas.height);

    // Scenery billboards draw LAST — after the sky overpaint — so above-horizon sprite pixels land on
    // the fresh sky (the overpaint is colour-only; depth survives, so behind-crest sprites still reject).
    this.scenery?.draw();

    // Text draws after scenery (also onto the fresh sky): road-anchored glyphs depth-test against the
    // road/field (occluded by hills), blended back-to-front with scenery (1.1.0 road-only). The pass owns
    // its own BLEND / depthMask / depth-test state + restore.
    this.text?.draw();
  }

  /// Register one ground texture for a `texture_id` (contract §7 — JS owns the pixels). Delegates to the
  /// field pass (null until field spans are declared); page.tsx calls this once the decode resolves.
  setFieldTexture(id: number, bitmap: TexImageSource): void {
    this.field?.setFieldTexture(id, bitmap);
  }

  /// Register the JS-owned sprite atlas for the scenery pass (contract §7). Delegates to the scenery
  /// pass (null until scenery is declared); page.tsx calls this once the atlas image decode resolves.
  setSceneryAtlas(bitmap: TexImageSource): void {
    this.scenery?.setSceneryAtlas(bitmap);
  }

  /// Register the JS-owned sprite atlas for atlas-cell GROUND (a dedicated sheet, distinct from the scenery
  /// atlas — the two are different images at different resolutions; field-owned-atlas). Delegates to the
  /// field pass (null until field spans are declared); page.tsx calls this once the atlas image decode
  /// resolves.
  setFieldAtlas(bitmap: TexImageSource): void {
    this.field?.setFieldAtlas(bitmap);
  }

  /// Register the JS-owned glyph atlas for the text pass (engine-text.v1 §7 — JS owns the pixels).
  /// Delegates to the text pass (null until text is declared); page.tsx calls this once the atlas image
  /// decode resolves. Uploaded gl.ALPHA + mipmapped (the coverage-mask loader).
  setTextAtlas(bitmap: TexImageSource): void {
    this.text?.setTextAtlas(bitmap);
  }
}
