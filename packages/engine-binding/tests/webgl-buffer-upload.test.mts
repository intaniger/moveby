// GL-spy gate for the Layer-2 zero-copy upload (zero-copy-vertex-upload), the field pass
// (roadside-field F3), AND the quad-index-buffer RFC's indexed-draw wiring (ELEMENT_ARRAY_BUFFER +
// drawElements + the fail-loud Uint16 capacity guard). Run with `bun test`. Imports only SceneRenderer
// (webgl.ts imports the Engine type ONLY, erased at runtime — no wasm binary is loaded). A hand-rolled
// spy WebGLRenderingContext records bufferData / bufferSubData / drawElements / bindTexture; the tests pin:
//   1. the GL store(s) are created ONCE (bufferData at init, never per frame) — vertex AND index stores,
//   2. each frame uploads a byte-identical sub-range via bufferSubData,
//   3. with zero field spans the road is byte-identical to today (no field program, no field draw),
//   4. with a field span: one field store sized once, one texture bound + one extra draw per frame, and
//   5. scenery/text throw at construction when their configured quad count would overflow the Uint16
//      index cap (quad-index-buffer Phase 6/8's fail-loud guard) — never silently.
//
// Every *_FRAME fixture below is now 4 UNIQUE corners per quad (quad-index-buffer's push_quad4! shape),
// not the pre-RFC 6-record push_quad! shape — and every *_MAX_BYTES is a multiple of its pass's
// (4 bytes/float × its FLOATS_PER_VERTEX × VERTS_PER_QUAD_INDEXED(4)) so the constructor's
// `maxQuads = maxBytes / 4 / floatsPerVertex / 4` divides evenly (a non-aligned store size is a
// synthetic-fixture bug now, not a legal engine output — `max_*_floats` on the Rust side is ALWAYS a
// whole multiple of VERTS_PER_QUAD_INDEXED by construction).
//
// Copied from interactive-resume apps/studio/tests/webgl-buffer-upload.test.mts at 663e262, where it was
// red: the sky pass (268eb9d, passes/sky.ts) landed after the test's last change. Every count that moved
// is written as "what the test expected + what the sky pass adds". The sky pass is always built, and it
// draws every frame on this fake (horizon_ndc_y 0.02 ⇒ groundRows 306 < height 600), between the field
// and the scenery (webgl.ts render()):
//   at construction  SKY_STORES = 2 bufferData: one STATIC_DRAW vertex quad (ARRAY_BUFFER) and one
//                    index buffer (ELEMENT_ARRAY_BUFFER). No bufferSubData: the quad never changes.
//   each frame       SKY_DRAWS = 1 drawElements of 6 indices at offset 0, one enable(BLEND), one
//                    blendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA), one disable(BLEND), and
//                    depthMask(false) then depthMask(true). No texture, no uniform3f, no uniform4f.
import { describe, it, expect } from 'bun:test'
import { SceneRenderer } from '@repo/engine-binding/webgl'

// One frame's ROAD vertices: 4 unique corners × stride 12 = 48 floats (one quad; shape irrelevant
// beyond that — only round-trip identity is pinned).
const FRAME = new Float32Array([
  -1, -1, 0, 0, 0, 2, 0, 0, 0, 1, 1, 1,
  1, -1, 0, 0, 0, 2, 0, 0, 0, 1, 1, 1,
  1, 1, 0, 0, 0, 1, 0, 0, 0, 1, 1, 1,
  -1, 1, 0, 0, 0, 1, 0, 0, 0, 1, 1, 1,
])
// One frame's FIELD vertices: 4 unique corners × stride 5 [ndcX, ndcY, scale, uScaled, vScaled] — one
// quad, distinct from FRAME.
const FIELD_FRAME = new Float32Array([
  -1, -1, 2, 0.5, 0.5, 1, -1, 2, 4, 0.5, 1, 1, 1, 4, 9, -1, 1, 1, 0.5, 9,
])
// One frame's SCENERY billboard: 4 unique corners × stride 5 [ndcX, ndcY, scale, uScaled, vScaled] —
// the roadside-objects ST3 emit (exact values irrelevant; only the pass's state + ordering + upload is
// pinned).
const SCENERY_FRAME = new Float32Array([
  -0.1, -0.1, 2, 0, 2, 0.1, -0.1, 2, 0.2, 2, 0.1, 0.3, 2, 0.2, 0, -0.1, 0.3, 2, 0, 0,
])
// Road store: 38400 = 4 bytes × 12 floats/vertex × 4 verts/quad × 200 quads — a multiple of 192.
const MAX_DRAW_BYTES = 38400
// Field/scenery/text stores: their stride-5 divisor is 4×5×4 = 80; 7680/80=96, 1200/80=15 (both exact).
const FIELD_MAX_BYTES = 7680 // arbitrary field store size; pinned via the field bufferData round-trip.
const SCENERY_MAX_BYTES = 1200 // arbitrary scenery store size; pinned via the scenery bufferData round-trip.
// One bucket: [texture_id 0, start_vertex 0, count 4] — the single-texture (N=1), one-quad case.
const FIELD_RANGES = new Uint32Array([0, 0, 4])
// v1.1 (scenery-atlas-cells): one atlas-cell bucket [u0, v0, u1, v1, start_vertex, count] — the field
// atlas's ½-texel-inset sub-rect + the vertex range the fract-tile field program draws.
const FIELD_ATLAS_RANGES = new Float32Array([0.25, 0.25, 0.75, 0.75, 0, 4])
// Text seam (engine-text.v1 Appendix A, 1.1.0 road-only): 2 road labels, 4 unique corners each (one
// glyph quad each: verts 0..4, 4..8). The exact verts are irrelevant (only the upload identity +
// per-label state is pinned).
const TEXT_FRAME = new Float32Array([
  -0.2, -0.2, 2, 0, 2, 0.2, -0.2, 2, 0.5, 2, 0.2, 0.2, 2, 0.5, 0, -0.2, 0.2, 2, 0, 0,
  -0.8, 0.8, 1, 0, 1, -0.6, 0.8, 1, 0.3, 1, -0.6, 0.9, 1, 0.3, 0, -0.8, 0.9, 1, 0, 0,
])
const TEXT_MAX_BYTES = 2400 // arbitrary text store size; pinned via the text bufferData round-trip.
// [start, count, r, g, b] per label (road-only): label 0 (white, verts 0..4), label 1 (red, verts 4..8).
const TEXT_RANGES = new Float32Array([0, 4, 1, 1, 1, 4, 4, 1, 0, 0])
// quad-index-buffer Phase 6/8: the Uint16 index cap is 65535/4 = 16383 quads (floor). A byte count ONE
// quad over the cap (16384 quads × 80 B/quad = 1,310,720) must throw at construction; the cap itself
// (16383 quads × 80 B = 1,310,640) must not.
const BYTES_OVER_CAP_STRIDE5 = 16384 * 80
const BYTES_AT_CAP_STRIDE5 = 16383 * 80

const SKY_STORES = 2 // sky.ts constructor: bufferData for the quad's vertices and for its indices
const SKY_INDEX_STORES = 1 // … of which one is the ELEMENT_ARRAY_BUFFER
const SKY_DRAWS = 1 // sky.ts draw(): one drawElements per frame
const SKY_BLENDS = 1 // sky.ts draw(): one enable(BLEND) · blendFunc · disable(BLEND) per frame
const SKY_DEPTH_MASKS = [false, true] // sky.ts draw(): depthMask(false) … depthMask(true) per frame

// A spy GL context: every method render()/the constructor calls is a no-op except the ones we record.
// Shader/program/uniform lookups return truthy so compile+link "succeed".
function makeSpyGl(canvas: unknown) {
  const bufferDataCalls: Array<{ target: unknown; size: unknown; usage: unknown }> = []
  const bufferSubDataCalls: Array<{ offset: number; data: Float32Array }> = []
  // quad-index-buffer RFC: every pass now draws via drawElements, not drawArrays — count is an INDEX
  // count (2 triangles = 6 indices/quad), offset a BYTE offset into the bound ELEMENT_ARRAY_BUFFER.
  const drawElementsCalls: Array<{ mode: unknown; count: number; type: unknown; offset: number }> = []
  const bindBufferCalls: Array<{ target: unknown; buffer: unknown }> = []
  const bindTextureCalls: Array<{ target: unknown; tex: unknown }> = []
  const enableCalls: unknown[] = []
  const disableCalls: unknown[] = []
  const depthMaskCalls: boolean[] = []
  const blendFuncCalls: Array<[unknown, unknown]> = []
  const uniform3fCalls: Array<[number, number, number]> = [] // per-label u_color (text pass)
  const uniform4fCalls: Array<[number, number, number, number]> = [] // u_cellRect (field atlas-cell pass)
  const createTextureCalls: unknown[] = [] // one per createTexture — pins the scenery/field atlas texture count
  const generateMipmapCalls: unknown[] = [] // mips ⇒ a field REPEAT tile; atlas-cell ground is no-mips
  const ops: string[] = [] // ordered clear/texture/draw timeline — pins "scenery drawn LAST" (after the sky)
  let attr = 0
  const gl: Record<string, unknown> = {
    canvas,
    // GL enum constants (arbitrary distinct values — only identity matters)
    VERTEX_SHADER: 1, FRAGMENT_SHADER: 2, COMPILE_STATUS: 3, LINK_STATUS: 4,
    ARRAY_BUFFER: 5, DYNAMIC_DRAW: 6, FLOAT: 7, TRIANGLES: 8,
    COLOR_BUFFER_BIT: 16, DEPTH_BUFFER_BIT: 32, DEPTH_TEST: 9, LEQUAL: 10,
    TEXTURE_2D: 11, TEXTURE0: 12, RGB: 13, UNSIGNED_BYTE: 14, TEXTURE_WRAP_S: 15,
    TEXTURE_WRAP_T: 17, REPEAT: 18, TEXTURE_MIN_FILTER: 19, TEXTURE_MAG_FILTER: 20,
    LINEAR_MIPMAP_LINEAR: 21, NEAREST: 22, SCISSOR_TEST: 23,
    BLEND: 24, SRC_ALPHA: 25, ONE_MINUS_SRC_ALPHA: 26, RGBA: 27, CLAMP_TO_EDGE: 28, ALPHA: 29,
    // quad-index-buffer RFC additions.
    ELEMENT_ARRAY_BUFFER: 30, STATIC_DRAW: 31, UNSIGNED_SHORT: 32,
    // shader/program plumbing
    createShader: () => ({}), shaderSource: () => {}, compileShader: () => {},
    getShaderParameter: () => true, getShaderInfoLog: () => '', deleteShader: () => {},
    createProgram: () => ({}), attachShader: () => {}, linkProgram: () => {},
    getProgramParameter: () => true, getProgramInfoLog: () => '',
    getAttribLocation: () => attr++, getUniformLocation: () => ({}),
    createBuffer: () => ({}),
    // per-frame state (mostly no-ops; the scenery-pass state is recorded)
    viewport: () => {}, clearColor: () => {},
    clear: () => ops.push('clear'), // a clear marks a frame boundary / the sky overpaint in the timeline
    enable: (cap: unknown) => enableCalls.push(cap),
    disable: (cap: unknown) => disableCalls.push(cap), scissor: () => {}, // background sky+ground band
    depthMask: (flag: boolean) => depthMaskCalls.push(flag), // the load-bearing scenery state-restore
    blendFunc: (sf: unknown, df: unknown) => blendFuncCalls.push([sf, df]),
    depthFunc: () => {}, useProgram: () => {}, uniform1f: () => {}, uniform1i: () => {},
    uniform3f: (_l: unknown, r: number, g: number, b: number) => uniform3fCalls.push([r, g, b]),
    // project-in-shader (scenery slice): the per-frame camera uniforms (u_camPos/u_camForward) use
    // uniform3fv (a Float32Array), NOT uniform3f — deliberately, so they land in a SEPARATE GL call from
    // uniform3f and never pollute uniform3fCalls (scoped to per-label u_color in the text-pass tests below).
    uniform3fv: () => {},
    uniform4f: (_l: unknown, a: number, b: number, c: number, d: number) =>
      uniform4fCalls.push([a, b, c, d]),
    bindBuffer: (target: unknown, buffer: unknown) => bindBufferCalls.push({ target, buffer }),
    enableVertexAttribArray: () => {}, vertexAttribPointer: () => {},
    // texture plumbing (field pass + setFieldTexture)
    createTexture: () => {
      const t = {}
      createTextureCalls.push(t)
      return t
    },
    texImage2D: () => {}, generateMipmap: () => generateMipmapCalls.push(1),
    texParameteri: () => {}, activeTexture: () => {},
    // v1 setFieldTexture does NOT probe for EXT_texture_filter_anisotropic (anisotropy is a reserved
    // follow-up, roadside-field Non-goals), so this stub is never reached today; kept so a future
    // probe-and-degrade path (a device without the ext) stays green.
    getExtension: () => null,
    // the ones we record
    bufferData: (target: unknown, size: unknown, usage: unknown) =>
      bufferDataCalls.push({ target, size, usage }),
    bufferSubData: (_t: unknown, offset: number, data: Float32Array) =>
      bufferSubDataCalls.push({ offset, data: data.slice() }),
    drawElements: (mode: unknown, count: number, type: unknown, offset: number) => {
      drawElementsCalls.push({ mode, count, type, offset })
      ops.push('draw')
    },
    bindTexture: (target: unknown, tex: unknown) => {
      bindTextureCalls.push({ target, tex })
      ops.push('texture')
    },
  }
  return {
    gl, bufferDataCalls, bufferSubDataCalls, drawElementsCalls, bindBufferCalls, bindTextureCalls,
    enableCalls, disableCalls, depthMaskCalls, blendFuncCalls, uniform3fCalls, ops,
    uniform4fCalls, createTextureCalls, generateMipmapCalls,
  }
}

// A fake engine: render() drives the sim step itself, then uploads. The GL-spy pins only the UPLOAD +
// draw contract. `maxFieldBytes` 0 ⇒ road-only baseline (no field program); > 0 ⇒ the field pass runs.
// `maxSceneryBytes` 0 ⇒ no scenery program is compiled (the gate); > 0 ⇒ the scenery program is built
// and the pass runs once an atlas is registered (engine-scenery-objects.v1 ST3 / Appendix A).
function makeFakeEngine(maxFieldBytes: number, maxSceneryBytes = 0, maxTextBytes = 0) {
  return {
    update: () => {}, // render() calls engine.update(dt); the GL-spy pins only upload+draw, so a no-op stands in
    set_aspect: () => {}, // render() reports the live canvas aspect; the GL-spy pins upload+draw, so a no-op stands in
    depth_bounds: () => new Float32Array([100, 1]),
    horizon_ndc_y: () => 0.02, // background backstop: top of the road ribbon (ndc_y) — drives the scissor split
    sky_parallax: () => 0, // the sky pass reads it every frame for u_skyOffset (sky.ts draw())

    // project-in-shader: the per-frame camera uniforms every pass (road/field/scenery/text) now reads.
    // The GL-spy pins only the UPLOAD + draw contract, so fixed stand-in values are fine (no projection
    // math actually runs against them here).
    aspect: () => 1,
    camera_basis: () => new Float32Array([0, 2, 0, 0, 0, 1]), // [pos.xyz, forward.xyz]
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
  }
}

function setupRenderer(maxFieldBytes: number, maxSceneryBytes = 0, maxTextBytes = 0) {
  const spies: ReturnType<typeof makeSpyGl> = {
    gl: null, bufferDataCalls: [], bufferSubDataCalls: [], drawElementsCalls: [],
    bindBufferCalls: [], bindTextureCalls: [],
  } as never
  // Fake canvas: dimensions already match so render() does not resize; getContext hands back the spy.
  const canvas = { width: 800, height: 600, clientWidth: 800, clientHeight: 600 } as Record<string, unknown>
  canvas.getContext = () => {
    const made = makeSpyGl(canvas)
    Object.assign(spies, made)
    return made.gl
  }
  const engine = makeFakeEngine(maxFieldBytes, maxSceneryBytes, maxTextBytes) as never
  // Capture the live-aspect wire (overrides the no-op stub) so a test can pin canvas.width / canvas.height.
  const setAspectCalls: number[] = []
  ;(engine as { set_aspect: (a: number) => void }).set_aspect = (a) => {
    setAspectCalls.push(a)
  }
  const renderer = new SceneRenderer(canvas as unknown as HTMLCanvasElement, engine)
  return { renderer, spies, setAspectCalls }
}

describe('Layer-2 zero-copy upload (webgl.ts)', () => {
  it('allocates the store ONCE and uploads the fill_and_view buffer byte-identically each frame', () => {
    const { renderer, spies } = setupRenderer(0) // road only — no field spans

    const FRAMES = 5
    for (let i = 0; i < FRAMES; i++) renderer.render(i)

    const GL = spies.gl as unknown as Record<string, number>

    // (1) Two road stores created exactly once each — the vertex store (ARRAY_BUFFER, DYNAMIC_DRAW) and the
    // quad-index-buffer RFC's index store (ELEMENT_ARRAY_BUFFER, STATIC_DRAW) — never a per-frame realloc.
    // The sky's two come after them, so each find() below still returns the road's store.
    expect(spies.bufferDataCalls.length).toBe(2 + SKY_STORES)
    const vertexStore = spies.bufferDataCalls.find((c) => c.target === GL.ARRAY_BUFFER)
    const indexStore = spies.bufferDataCalls.find((c) => c.target === GL.ELEMENT_ARRAY_BUFFER)
    expect(vertexStore?.size).toBe(MAX_DRAW_BYTES)
    expect(vertexStore?.usage).toBe(GL.DYNAMIC_DRAW)
    expect(indexStore?.usage).toBe(GL.STATIC_DRAW)
    // maxQuads = MAX_DRAW_BYTES / 4 / 12 / 4 = 200; the index buffer is maxQuads × 6 Uint16 indices.
    expect((indexStore?.size as Uint16Array).length).toBe(200 * 6)

    // (2) One upload per frame, at offset 0, byte-identical to the fill_and_view buffer.
    expect(spies.bufferSubDataCalls.length).toBe(FRAMES)
    for (const call of spies.bufferSubDataCalls) {
      expect(call.offset).toBe(0)
      expect(Array.from(call.data)).toEqual(Array.from(FRAME))
      expect(call.data.length).toBe(FRAME.length)
    }

    // (3) Byte-identical baseline (guarantee §6.1): zero spans ⇒ road and sky only, no texture.
    // FRAME is 1 quad (4 corners) ⇒ drawElements(TRIANGLES, 1*6, UNSIGNED_SHORT, 0), the sky's shape too.
    expect(spies.drawElementsCalls.length).toBe((1 + SKY_DRAWS) * FRAMES)
    for (const call of spies.drawElementsCalls) {
      expect(call.count).toBe(6)
      expect(call.type).toBe(GL.UNSIGNED_SHORT)
      expect(call.offset).toBe(0)
    }
    expect(spies.bindTextureCalls.length).toBe(0)
  })

  it('feeds the live canvas aspect (canvas.width / canvas.height) into the engine each frame', () => {
    const { renderer, setAspectCalls } = setupRenderer(0)
    const FRAMES = 3
    for (let i = 0; i < FRAMES; i++) renderer.render(i)
    // The fake canvas is 800×600 ⇒ aspect 4/3; the binding must feed THAT (not its inverse, not a constant).
    expect(setAspectCalls.length).toBe(FRAMES)
    for (const a of setAspectCalls) expect(a).toBe(800 / 600)
  })
})

describe('Field pass (roadside-field F3, webgl.ts)', () => {
  it('sizes the field store once, binds the tile, and draws one extra bucket per frame', () => {
    const { renderer, spies } = setupRenderer(FIELD_MAX_BYTES) // a field span is declared
    renderer.setFieldTexture(0, {} as unknown as TexImageSource) // register the POT tile for id 0
    const GL = spies.gl as unknown as Record<string, number>

    const FRAMES = 4
    for (let i = 0; i < FRAMES; i++) renderer.render(i)

    // (1) Four GL stores for road + field, each sized ONCE at construction: a vertex store
    // (ARRAY_BUFFER) AND the quad-index-buffer RFC's index store (ELEMENT_ARRAY_BUFFER) — no
    // per-frame realloc. The sky adds its two.
    expect(spies.bufferDataCalls.length).toBe(4 + SKY_STORES)
    const vertexSizes = spies.bufferDataCalls
      .filter((c) => c.target === GL.ARRAY_BUFFER)
      .map((c) => c.size)
    expect(vertexSizes).toContain(MAX_DRAW_BYTES)
    expect(vertexSizes.filter((s) => s === FIELD_MAX_BYTES).length).toBe(1) // field store allocated exactly once
    expect(spies.bufferDataCalls.filter((c) => c.target === GL.ELEMENT_ARRAY_BUFFER).length).toBe(2 + SKY_INDEX_STORES)

    // (2) The field view is uploaded byte-identically each frame (alongside the road's).
    const fieldUploads = spies.bufferSubDataCalls.filter(
      (c) => c.data.length === FIELD_FRAME.length && Array.from(c.data).every((v, k) => v === FIELD_FRAME[k]),
    )
    expect(fieldUploads.length).toBe(FRAMES)
    for (const call of fieldUploads) expect(call.offset).toBe(0)

    // (3) One extra drawElements per frame (road, field, then sky — webgl.ts render()) and the tile is
    // bound each frame's field pass (plus the one-time setFieldTexture upload bind). Both FRAME and
    // FIELD_RANGES are 1 quad ⇒ every draw this test sees is 6 indices; the field's draw is the SECOND
    // of each frame's three (index 1, 4, 7, ... — road before it, sky after it).
    expect(spies.drawElementsCalls.length).toBe((2 + SKY_DRAWS) * FRAMES) // road + sky is the baseline ⇒ +1/frame is the field
    for (const d of spies.drawElementsCalls) expect(d.count).toBe(6)
    const fieldDraws = spies.drawElementsCalls.filter((_, i) => i % (2 + SKY_DRAWS) === 1)
    expect(fieldDraws.length).toBe(FRAMES)
    for (const d of fieldDraws) expect(d.offset).toBe(0) // FIELD_RANGES' one bucket starts at vertex 0
    expect(spies.bindTextureCalls.length).toBe(FRAMES + 1) // one-time setFieldTexture upload + one per frame
  })
})

describe('Field atlas-cell ground (field-owned-atlas — decoupled from SceneryPass, webgl.ts)', () => {
  it('draws the fract-tile bucket with u_cellRect via its OWN atlas, separate from the scenery atlas', () => {
    // Field + scenery declared; each pass now registers its OWN atlas (setFieldAtlas no longer piggybacks
    // on setSceneryAtlas — the two sheets are different images at different resolutions). NO setFieldTexture
    // ⇒ the file bucket has no tile and is skipped, so the field draws ONLY its atlas-cell bucket.
    const { renderer, spies } = setupRenderer(FIELD_MAX_BYTES, SCENERY_MAX_BYTES)
    renderer.setSceneryAtlas({} as unknown as TexImageSource) // scenery's own atlas
    renderer.setFieldAtlas({} as unknown as TexImageSource) // field's own atlas — a SEPARATE texture object

    const FRAMES = 3
    for (let i = 0; i < FRAMES; i++) renderer.render(i)

    // (1) Decoupled: TWO VRAM copies now (the scenery atlas AND the field atlas are distinct textures) —
    // no more one-shared-copy premise.
    expect(spies.createTextureCalls.length).toBe(2)

    // (2) No-mips atlas ground: both atlases are NEAREST/no-mips (unlike a mipmapped field REPEAT tile),
    // so generateMipmap is never called this run.
    expect(spies.generateMipmapCalls.length).toBe(0)

    // (3) The fract-tile program ran each frame with the ½-texel-inset sub-rect as u_cellRect. uniform4f is
    // UNIQUE to the field atlas-cell pass (the road/field-file/scenery/text programs never set it).
    const cellRectCalls = spies.uniform4fCalls.filter(
      (c) => c.join(',') === Array.from(FIELD_ATLAS_RANGES.slice(0, 4)).join(','),
    )
    expect(cellRectCalls.length).toBe(FRAMES)

    // (4) Three draws per frame — road + scenery + the extra field atlas-cell bucket (the file bucket is
    // skipped, no tile registered) — and the sky's.
    expect(spies.drawElementsCalls.length).toBe((3 + SKY_DRAWS) * FRAMES)
  })

  it('draws atlas-cell ground with NO scenery declared at all — no longer gated on a SceneryPass existing', () => {
    // The premise this pins: under the OLD architecture, the field borrowed the SceneryPass's texture
    // object, so atlas-cell ground was unreachable with zero scenery objects (setSceneryAtlas early-returns
    // when this.scenery is null). Now the field owns its atlas outright — this must draw with scenery ABSENT.
    const { renderer, spies } = setupRenderer(FIELD_MAX_BYTES, 0) // field declared, NO scenery at all
    renderer.setFieldAtlas({} as unknown as TexImageSource)

    const FRAMES = 2
    for (let i = 0; i < FRAMES; i++) renderer.render(i)

    expect(spies.createTextureCalls.length).toBe(1) // only the field's own atlas texture
    const cellRectCalls = spies.uniform4fCalls.filter(
      (c) => c.join(',') === Array.from(FIELD_ATLAS_RANGES.slice(0, 4)).join(','),
    )
    expect(cellRectCalls.length).toBe(FRAMES)
    expect(spies.drawElementsCalls.length).toBe((2 + SKY_DRAWS) * FRAMES) // road + field atlas-cell bucket, and the sky
  })
})

describe('Scenery pass (roadside-objects ST3, webgl.ts)', () => {
  it('compiles NO scenery program when none is declared — byte-identical baseline, even if an atlas is set', () => {
    const { renderer, spies } = setupRenderer(0, 0) // road only, NO scenery declared (max_scenery = 0)
    const GL = spies.gl as unknown as Record<string, number>

    // With no scenery program, setSceneryAtlas early-returns (no texture created), so the pass can never run.
    renderer.setSceneryAtlas({} as unknown as TexImageSource)
    expect(spies.bindTextureCalls.length).toBe(0) // setSceneryAtlas created/bound no texture

    const FRAMES = 3
    for (let i = 0; i < FRAMES; i++) renderer.render(i)

    // Byte-identical baseline (contract 6.1): no scenery blend, depthMask, store or draw. What blends and
    // draws is the sky and the road.
    expect(spies.depthMaskCalls).toEqual(Array.from({ length: FRAMES }, () => SKY_DEPTH_MASKS).flat())
    expect(spies.enableCalls.filter((c) => c === GL.BLEND).length).toBe(SKY_BLENDS * FRAMES)
    expect(spies.drawElementsCalls.length).toBe((1 + SKY_DRAWS) * FRAMES) // road + sky
    expect(spies.bindTextureCalls.length).toBe(0)
    expect(spies.bufferDataCalls.length).toBe(2 + SKY_STORES) // the road's two stores and the sky's (no field, no scenery)
  })

  it('declared but no atlas yet ⇒ still a no-op (the async image-load lag)', () => {
    const { renderer, spies } = setupRenderer(0, SCENERY_MAX_BYTES) // scenery DECLARED, atlas NOT registered
    const GL = spies.gl as unknown as Record<string, number>

    const FRAMES = 3
    for (let i = 0; i < FRAMES; i++) renderer.render(i)

    // The program exists, but renderScenery returns on the null texture: no blend, depthMask or draw of its
    // own. What is left is the sky's and the road's.
    expect(spies.depthMaskCalls).toEqual(Array.from({ length: FRAMES }, () => SKY_DEPTH_MASKS).flat())
    expect(spies.enableCalls.filter((c) => c === GL.BLEND).length).toBe(SKY_BLENDS * FRAMES)
    expect(spies.drawElementsCalls.length).toBe((1 + SKY_DRAWS) * FRAMES) // road + sky — the sprite draw waits for the atlas
    // The scenery VERTEX store IS sized once up front (gated on max_scenery_draw_bytes), even before the
    // atlas — the fail-loud capacity guard (quad-index-buffer Phase 6) runs at construction too, so the
    // index store is sized then as well.
    expect(
      spies.bufferDataCalls.some((c) => c.target === GL.ARRAY_BUFFER && c.size === SCENERY_MAX_BYTES),
    ).toBe(true)
  })

  it('blends with depthMask(false), RESTORES depthMask(true), zero-copy uploads, and draws last once an atlas is set', () => {
    const { renderer, spies } = setupRenderer(0, SCENERY_MAX_BYTES)
    renderer.setSceneryAtlas({} as unknown as TexImageSource) // register the RGBA atlas
    const GL = spies.gl as unknown as Record<string, number>

    const FRAMES = 3
    for (let i = 0; i < FRAMES; i++) renderer.render(i)

    // (1) The LOAD-BEARING assertion — depthMask restore: each frame sets false (the blend pass) then
    // true. A missing restore leaves depthMask(false), no-op'ing the NEXT frame's gl.clear(DEPTH) → the
    // depth buffer never clears → the scene corrupts from frame 2. The no-atlas baseline can't catch this.
    // Each frame holds the sky's pair, then the scenery's pair.
    expect(spies.depthMaskCalls).toEqual(Array.from({ length: FRAMES }, () => [...SKY_DEPTH_MASKS, false, true]).flat())

    // (2) BLEND enabled with straight-alpha OVER, then disabled, each frame.
    expect(spies.enableCalls.filter((c) => c === GL.BLEND).length).toBe((1 + SKY_BLENDS) * FRAMES)
    expect(spies.disableCalls.filter((c) => c === GL.BLEND).length).toBe((1 + SKY_BLENDS) * FRAMES)
    expect(spies.blendFuncCalls.length).toBe((1 + SKY_BLENDS) * FRAMES)
    for (const bf of spies.blendFuncCalls) {
      expect(bf).toEqual([GL.SRC_ALPHA, GL.ONE_MINUS_SRC_ALPHA])
    }

    // (3) One extra draw per frame (road + scenery, and the sky); the atlas is bound each frame (+ the
    // upload bind). SCENERY_FRAME is 1 quad ⇒ every draw this test sees is 6 indices.
    expect(spies.drawElementsCalls.length).toBe((2 + SKY_DRAWS) * FRAMES)
    for (const d of spies.drawElementsCalls) expect(d.count).toBe(6)
    expect(spies.bindTextureCalls.length).toBe(FRAMES + 1) // setSceneryAtlas upload + one per frame

    // (4) ZERO-COPY upload: the scenery store is sized ONCE (bufferData), then each frame the
    // fill_scenery_and_view buffer is bufferSubData'd at offset 0 — never a per-frame bufferData realloc.
    expect(
      spies.bufferDataCalls.some((c) => c.target === GL.ARRAY_BUFFER && c.size === SCENERY_MAX_BYTES),
    ).toBe(true)
    const sceneryUploads = spies.bufferSubDataCalls.filter(
      (c) => c.offset === 0 && Array.from(c.data).join(',') === Array.from(SCENERY_FRAME).join(','),
    )
    expect(sceneryUploads.length).toBe(FRAMES)

    // (5) Drawn LAST: after the final clear (the sky overpaint) AND after the sky pass, so above-horizon
    // sprite pixels land on the fresh sky and its clouds (contract guarantee 6.4). After that clear the
    // frame is: the sky's draw (no texture), then the scenery binds its atlas and draws. A test of "some
    // draw after the clear" would be satisfied by the sky's draw alone.
    expect(spies.ops.slice(spies.ops.lastIndexOf('clear') + 1)).toEqual(['draw', 'texture', 'draw'])

    // (6) OCCLUSION stays active (ST4): the blend pass suppresses depth WRITES (depthMask false) but
    // never disables the depth TEST — so sprites still depth-reject behind the road/field. Nothing in the
    // frame disables DEPTH_TEST (it is enabled once at setup); only BLEND + SCISSOR_TEST are toggled.
    expect(spies.disableCalls.filter((c) => c === GL.DEPTH_TEST).length).toBe(0)
  })

  // quad-index-buffer Phase 6's own test gate: "a unit test that the guard throws for a synthetic
  // maxQuads above the cap and is silent below it." Scenery's quad count is the CONFIGURED object
  // count — unbounded, unlike road/field's VIEW_DISTANCE-window bound — so it's the first pass that
  // needs this fail-loud construction-time guard (Foundations §8's wraparound failure mode, made real).
  it('throws at construction when the configured scenery quad count exceeds the Uint16 index cap', () => {
    expect(() => setupRenderer(0, BYTES_OVER_CAP_STRIDE5)).toThrow(/exceeds the Uint16 index cap/)
  })

  it('does NOT throw at exactly the Uint16 index cap (16383 quads)', () => {
    expect(() => setupRenderer(0, BYTES_AT_CAP_STRIDE5)).not.toThrow()
  })
})

describe('Text pass (engine-text.v1, text.ts)', () => {
  it('is skipped wholesale when no text is declared (byte-identical baseline)', () => {
    const { renderer, spies } = setupRenderer(0, 0, 0) // no text
    renderer.render(0)
    // No text program / store (only the road's and the sky's stores), and no text draw.
    expect(spies.bufferDataCalls.length).toBe(2 + SKY_STORES)
    expect(spies.bufferDataCalls.some((c) => c.size === TEXT_MAX_BYTES)).toBe(false)
    expect(spies.drawElementsCalls.length).toBe(1 + SKY_DRAWS) // road + sky
  })

  it('sizes the store once, waits for an atlas, then draws per-label with the right group depth state', () => {
    const { renderer, spies } = setupRenderer(0, 0, TEXT_MAX_BYTES)
    const GL = spies.gl as unknown as Record<string, number>

    // (1) The text GL store is sized ONCE at construction (alongside the road store) — never per frame.
    expect(
      spies.bufferDataCalls.some((c) => c.target === GL.ARRAY_BUFFER && c.size === TEXT_MAX_BYTES),
    ).toBe(true)

    // (2) Before an atlas is registered, the text pass does NOT draw (the async image lag) — road + sky.
    renderer.render(0)
    expect(spies.drawElementsCalls.length).toBe(1 + SKY_DRAWS)

    // Register the atlas, then inspect ONE clean frame.
    renderer.setTextAtlas({} as never)
    spies.drawElementsCalls.length = 0
    spies.depthMaskCalls.length = 0
    spies.disableCalls.length = 0
    spies.uniform3fCalls.length = 0
    spies.bufferSubDataCalls.length = 0
    renderer.render(1)

    // (3) Zero-copy: the text view is bufferSubData'd byte-identically (no per-frame realloc).
    expect(
      spies.bufferSubDataCalls.some(
        (c) => Array.from(c.data).join() === Array.from(TEXT_FRAME).join(),
      ),
    ).toBe(true)

    // (4) ONE drawElements PER LABEL, after the road and sky draws: [road, sky, text(label0), text(label1)].
    // TEXT_RANGES is [start=0,count=4, ...][start=4,count=4, ...] — label0 → quadStart=0,quadCount=1
    // → {count:6, offset:0}; label1 → quadStart=1,quadCount=1 → {count:6, offset:1*6*2=12}.
    expect(spies.drawElementsCalls.length).toBe(3 + SKY_DRAWS)
    const textDraws = spies.drawElementsCalls.slice(1 + SKY_DRAWS)
    expect(textDraws.map((d) => [d.offset, d.count])).toEqual([
      [0, 6],
      [12, 6],
    ])

    // (5) Per-label u_color: white (label 0) then red (label 1).
    expect(spies.uniform3fCalls).toEqual([
      [1, 1, 1],
      [1, 0, 0],
    ])

    // (6) Blends with depthMask(false), and RESTORES depthMask(true) LAST — load-bearing (the write-mask
    // gates the next frame's depth clear, so a leftover false corrupts frame 2). The sky's pair comes
    // first, then the text pass's own one pair for all its labels. "Contains false" would be satisfied
    // by the sky alone.
    expect(spies.depthMaskCalls).toEqual([...SKY_DEPTH_MASKS, false, true])

    // (7) Road labels are depth-TESTED (1.1.0 road-only): the depth test is NOT disabled (no always-on-top
    // camera group any more — it stays enabled for the whole pass).
    expect(spies.disableCalls).not.toContain(GL.DEPTH_TEST)
  })

  // quad-index-buffer Phase 8's own test gate (text composes Phase 4's ranged-draw conversion AND
  // Phase 6's fail-loud capacity guard — text's quad count is Σ every label's glyph-quad count,
  // unbounded like scenery's).
  it('throws at construction when the configured text quad count exceeds the Uint16 index cap', () => {
    expect(() => setupRenderer(0, 0, BYTES_OVER_CAP_STRIDE5)).toThrow(/exceeds the Uint16 index cap/)
  })

  it('does NOT throw at exactly the Uint16 index cap (16383 quads)', () => {
    expect(() => setupRenderer(0, 0, BYTES_AT_CAP_STRIDE5)).not.toThrow()
  })
})
