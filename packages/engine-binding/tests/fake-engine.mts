// The fake engine and its frame fixtures, shared by the binding's GL tests. No wasm is loaded: the passes
// import the Engine type only, so a plain object with the methods they call stands in for it.

// One frame's ROAD vertices: 4 unique corners × stride 12 = 48 floats (one quad; shape irrelevant
// beyond that — only round-trip identity is pinned).
export const FRAME = new Float32Array([
  -1, -1, 0, 0, 0, 2, 0, 0, 0, 1, 1, 1,
  1, -1, 0, 0, 0, 2, 0, 0, 0, 1, 1, 1,
  1, 1, 0, 0, 0, 1, 0, 0, 0, 1, 1, 1,
  -1, 1, 0, 0, 0, 1, 0, 0, 0, 1, 1, 1,
])
// One frame's FIELD vertices: 4 unique corners × stride 5 [ndcX, ndcY, scale, uScaled, vScaled] — one
// quad, distinct from FRAME.
export const FIELD_FRAME = new Float32Array([
  -1, -1, 2, 0.5, 0.5, 1, -1, 2, 4, 0.5, 1, 1, 1, 4, 9, -1, 1, 1, 0.5, 9,
])
// One frame's SCENERY billboard: 4 unique corners × stride 5 [ndcX, ndcY, scale, uScaled, vScaled] —
// the roadside-objects ST3 emit (exact values irrelevant; only the pass's state + ordering + upload is
// pinned).
export const SCENERY_FRAME = new Float32Array([
  -0.1, -0.1, 2, 0, 2, 0.1, -0.1, 2, 0.2, 2, 0.1, 0.3, 2, 0.2, 0, -0.1, 0.3, 2, 0, 0,
])
// Road store: 38400 = 4 bytes × 12 floats/vertex × 4 verts/quad × 200 quads — a multiple of 192.
export const MAX_DRAW_BYTES = 38400
// Field/scenery/text stores: their stride-5 divisor is 4×5×4 = 80; 7680/80=96, 1200/80=15 (both exact).
export const FIELD_MAX_BYTES = 7680 // arbitrary field store size; pinned via the field bufferData round-trip.
export const SCENERY_MAX_BYTES = 1200 // arbitrary scenery store size; pinned via the scenery bufferData round-trip.
// One bucket: [texture_id 0, start_vertex 0, count 4] — the single-texture (N=1), one-quad case.
export const FIELD_RANGES = new Uint32Array([0, 0, 4])
// v1.1 (scenery-atlas-cells): one atlas-cell bucket [u0, v0, u1, v1, start_vertex, count] — the field
// atlas's ½-texel-inset sub-rect + the vertex range the fract-tile field program draws.
export const FIELD_ATLAS_RANGES = new Float32Array([0.25, 0.25, 0.75, 0.75, 0, 4])
// Text seam (engine-text.v1 Appendix A, 1.1.0 road-only): 2 road labels, 4 unique corners each (one
// glyph quad each: verts 0..4, 4..8). The exact verts are irrelevant (only the upload identity +
// per-label state is pinned).
export const TEXT_FRAME = new Float32Array([
  -0.2, -0.2, 2, 0, 2, 0.2, -0.2, 2, 0.5, 2, 0.2, 0.2, 2, 0.5, 0, -0.2, 0.2, 2, 0, 0,
  -0.8, 0.8, 1, 0, 1, -0.6, 0.8, 1, 0.3, 1, -0.6, 0.9, 1, 0.3, 0, -0.8, 0.9, 1, 0, 0,
])
export const TEXT_MAX_BYTES = 2400 // arbitrary text store size; pinned via the text bufferData round-trip.
// [start, count, r, g, b, a] per label (v2, lib-world-objects): label 0 (white, a=1, verts 0..4),
// label 1 (red, a=0.5, verts 4..8).
export const TEXT_RANGES = new Float32Array([0, 4, 1, 1, 1, 1, 4, 4, 1, 0, 0, 0.5])
// quad-index-buffer Phase 6/8: the Uint16 index cap is 65535/4 = 16383 quads (floor). A byte count ONE
// quad over the cap (16384 quads × 80 B/quad = 1,310,720) must throw at construction; the cap itself
// (16383 quads × 80 B = 1,310,640) must not.
export const BYTES_OVER_CAP_STRIDE5 = 16384 * 80
export const BYTES_AT_CAP_STRIDE5 = 16383 * 80
// Light seam (light-sources.md): the light scratch lives in the same WebAssembly memory, at its own
// address. `fill_lights` writes one frame's colours there, as the real engine writes its own scratch.
export const LIGHT_ADDRESS = 96
/** One frame's light for a fake engine: ambient 0.2 · 0.3 · 0.4, and the sky at full colour. */
export const LIGHT_FRAME = new Float32Array([0.2, 0.3, 0.4, 1, 1, 1, 1, 1])

// A fake engine: render() drives the sim step itself, then uploads. The GL-spy pins only the UPLOAD +
// draw contract. `maxFieldBytes` 0 ⇒ road-only baseline (no field program); > 0 ⇒ the field pass runs.
// `maxSceneryBytes` 0 ⇒ no scenery program is compiled (the gate); > 0 ⇒ the scenery program is built
// and the pass runs once an atlas is registered (engine-scenery-objects.v1 ST3 / Appendix A).
// `lighting` true ⇒ the scene's rows declared a light value: section tag 6, and the light scratch. `lights` is
// how many `light()` objects the scene declares: the scratch holds three vec4 for each, all zeros here.
export function makeFakeEngine(maxFieldBytes: number, maxSceneryBytes = 0, maxTextBytes = 0, lanes = false, lighting = false, lights = 0) {
  // The camera scratch lives in a WebAssembly memory of its own, as the real one does in the engine's: the scene
  // reads it through two views (`CameraViews`), so the stand-in must be a real `WebAssembly.Memory`.
  const memory = new WebAssembly.Memory({ initial: 16 }) // room for the light scratch of 16 383 lights
  const CAMERA_ADDRESS = 64
  return {
    // The track's section tags, from the same sizes as the stores below, so the two cannot disagree.
    layers: () =>
      new Uint8Array([
        1, // ROUTE
        ...(lanes ? [2] : []),
        ...(maxFieldBytes > 0 ? [3] : []),
        ...(maxSceneryBytes > 0 ? [4] : []),
        ...(maxTextBytes > 0 ? [5] : []),
        ...(lighting ? [6] : []), // the scene's light value: no section of the file
      ]),
    set_aspect: () => {}, // render() reports the live canvas aspect; the GL-spy pins upload+draw, so a no-op stands in
    depth_bounds: () => new Float32Array([100, 1]),
    horizon_ndc_y: () => 0.02, // background backstop: top of the road ribbon (ndc_y) — drives the scissor split
    sky_parallax: () => 0, // the sky pass reads it every frame for u_skyOffset (sky.ts draw())

    // project-in-shader: the per-frame camera uniforms every pass (road/field/scenery/text) now reads.
    // The GL-spy pins only the UPLOAD + draw contract, so fixed stand-in values are fine (no projection
    // math actually runs against them here).
    aspect: () => 1,
    wasm_memory: () => memory,
    camera_ptr: () => CAMERA_ADDRESS,
    fill_camera: () => new Float32Array(memory.buffer, CAMERA_ADDRESS, 6).set([0, 2, 0, 0, 0, 1]), // [pos.xyz, forward.xyz]
    camera_depth: () => 0.2679491924,
    near_plane: () => 0.25, // NEAR_PLANE — feeds the shader's per-vertex near-clip safety net uniform
    dash_anchor: () => 0, // road's u_dashAnchor — the shader forms sScaled = (s − anchor)·scale itself

    max_draw_bytes: () => MAX_DRAW_BYTES,
    fill_and_view: () => FRAME,
    // Field seam (engine-scenery-field.v1 Appendix A) — only reached when maxFieldBytes > 0.
    max_field_draw_bytes: () => maxFieldBytes,
    fill_field_and_view: () => FIELD_FRAME,
    field_draw_ranges: () => FIELD_RANGES,
    field_atlas_draw_ranges: () => FIELD_ATLAS_RANGES, // v1.1 — atlas-cell buckets (drawn only if a shared atlas is wired)
    // Scenery seam (engine-scenery-objects.v1 ST3 / Appendix A): the GL store is sized from
    // max_scenery_draw_bytes(); the zero-copy view (fill_scenery_and_view) is uploaded each frame an atlas exists.
    max_scenery_draw_bytes: () => maxSceneryBytes,
    fill_scenery_and_view: () => SCENERY_FRAME,
    // Text seam (engine-text.v1 Appendix A): the GL store is sized from max_text_draw_bytes(); the zero-copy
    // view (fill_text_and_view) + per-label ranges (text_draw_ranges) drive the per-label draws once an atlas exists.
    max_text_draw_bytes: () => maxTextBytes,
    fill_text_and_view: () => TEXT_FRAME,
    text_draw_ranges: () => TEXT_RANGES,
    // Light seam (light-sources.md): the scratch's address, and the frame's write into it. Only reached
    // when the page lists lighting().
    light_count: () => lights,
    // One quad of 4 × 8 floats per light. The fake shows the first light's halo alone.
    max_glow_draw_bytes: () => lights * 128,
    fill_glow_and_view: () => new Float32Array(lights > 0 ? 32 : 0),
    lights_ptr: () => LIGHT_ADDRESS,
    fill_lights: () => new Float32Array(memory.buffer, LIGHT_ADDRESS, 8).set(LIGHT_FRAME),
    // asset-image.md: the block of asset 0 on the sheet the grid describes — 2 cells of 256 px from
    // cell 9, on a 2048² grid (the RFC's Context numbers). Asset 1 and past: nothing to name.
    asset_cell_rect: (asset: number) => (asset === 0 ? [256, 256, 512, 256, 2048, 2048] : []),
  }
}
