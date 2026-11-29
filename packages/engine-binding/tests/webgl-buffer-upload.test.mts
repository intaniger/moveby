// GL-spy gate for the passes' GL work, driven through createScene: the zero-copy upload, the field pass,
// the indexed draws, and the fail-loud Uint16 capacity guard. Run with `bun test`. No wasm binary is
// loaded (the binding imports the Engine type only). A hand-rolled spy WebGLRenderingContext records
// bufferData / bufferSubData / drawElements / bindTexture; the tests pin:
//   1. the GL store(s) are created ONCE (bufferData at construction, never per frame) — vertex AND index,
//   2. each frame uploads a byte-identical sub-range via bufferSubData,
//   3. with no field span there is no field program and no field draw,
//   4. with a field span: one field store sized once, one texture bound + one extra draw per frame, and
//      a bucket whose image was not given is an error,
//   5. scenery/text throw at construction when their quad count would overflow the Uint16 index cap.
//
// Every *_FRAME fixture is 4 UNIQUE corners per quad, and every *_MAX_BYTES is a multiple of its pass's
// (4 bytes/float × its FLOATS_PER_VERTEX × 4 corners), so `maxQuads` divides evenly (a non-aligned store
// size is a synthetic-fixture bug, not a legal engine output).
//
// Counts that include the sky layer are written as "the layer under test + what sky() adds". On this fake
// the sky draws every frame (horizon_ndc_y 0.02 ⇒ row 306 < height 600), between the field and the scenery:
//   at construction  SKY_STORES = 2 bufferData: one STATIC_DRAW vertex quad (ARRAY_BUFFER) and one
//                    index buffer (ELEMENT_ARRAY_BUFFER). No bufferSubData: the quad never changes.
//   each frame       SKY_DRAWS = 1 drawElements of 6 indices at offset 0, one enable(BLEND), one
//                    blendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA), one disable(BLEND), and
//                    depthMask(false) then depthMask(true). No texture, no uniform3f, no uniform4f.
import { describe, it, expect } from 'bun:test'
import {
  type Layer, MovebyError, backdrop, createScene, field, road, scenery, sky, text,
} from '@repo/engine-binding/scene'
import { FieldPass, TextPass } from '../src/passes'
import {
  BYTES_AT_CAP_STRIDE5, BYTES_OVER_CAP_STRIDE5, FIELD_ATLAS_RANGES, FIELD_FRAME, FIELD_MAX_BYTES, FRAME,
  MAX_DRAW_BYTES, SCENERY_FRAME, SCENERY_MAX_BYTES, TEXT_FRAME, TEXT_MAX_BYTES, makeFakeEngine,
} from './fake-engine.mts'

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
  const uniform4fCalls: Array<[number, number, number, number]> = [] // per-label u_color (text pass, v2 vec4) + u_cellRect (field atlas-cell pass)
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
    uniform3f: () => {}, // no pass calls it since the text pass's u_color went vec4 (v2) — kept as the method's no-op
    // project-in-shader (scenery slice): the per-frame camera uniforms (u_camPos/u_camForward) use
    // uniform3fv (a Float32Array), NOT uniform4f — deliberately, so they land in a SEPARATE GL call
    // and never pollute uniform4fCalls (per-label u_color in the text-pass test, u_cellRect in the field ones).
    uniform3fv: () => {},
    uniform4f: (_l: unknown, a: number, b: number, c: number, d: number) =>
      uniform4fCalls.push([a, b, c, d]),
    bindBuffer: (target: unknown, buffer: unknown) => bindBufferCalls.push({ target, buffer }),
    enableVertexAttribArray: () => {}, disableVertexAttribArray: () => {}, vertexAttribPointer: () => {},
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
    enableCalls, disableCalls, depthMaskCalls, blendFuncCalls, ops,
    uniform4fCalls, createTextureCalls, generateMipmapCalls,
  }
}

type FieldInputs = Parameters<typeof field>[0]

const NO_FILE_BUCKET = { field_draw_ranges: () => new Uint32Array(0) } // no span with a texture ground
const NO_ATLAS_BUCKET = { field_atlas_draw_ranges: () => new Float32Array(0) } // no atlas-cell span
const anImage = () =>
  ({ width: 256, height: 256 }) as unknown as TexImageSource // loaded, POT — what a real page passes

/// A scene that lists backdrop(), road(), sky() and one layer for each other size above 0.
/// `fieldInputs` is what field() is given; `engineOverrides` replaces methods of the fake engine.
function setupScene(
  maxFieldBytes: number,
  maxSceneryBytes = 0,
  maxTextBytes = 0,
  fieldInputs: FieldInputs = { textures: { 0: anImage() } },
  engineOverrides: Record<string, unknown> = NO_ATLAS_BUCKET,
) {
  const spies: ReturnType<typeof makeSpyGl> = {
    gl: null, bufferDataCalls: [], bufferSubDataCalls: [], drawElementsCalls: [],
    bindBufferCalls: [], bindTextureCalls: [],
  } as never
  // Fake canvas: dimensions already match so draw() does not resize; getContext hands back the spy.
  const canvas = { width: 800, height: 600, clientWidth: 800, clientHeight: 600 } as Record<string, unknown>
  canvas.getContext = () => {
    const made = makeSpyGl(canvas)
    Object.assign(spies, made)
    return made.gl
  }
  // Capture the live-aspect wire so a test can pin canvas.width / canvas.height.
  const setAspectCalls: number[] = []
  const engine = {
    ...makeFakeEngine(maxFieldBytes, maxSceneryBytes, maxTextBytes),
    set_aspect: (aspect: number) => setAspectCalls.push(aspect),
    ...engineOverrides,
  } as never
  const layers: Layer[] = [backdrop(), road(), sky()]
  if (maxFieldBytes > 0) layers.push(field(fieldInputs))
  if (maxSceneryBytes > 0) layers.push(scenery({ atlas: anImage() }))
  if (maxTextBytes > 0) layers.push(text({ atlas: anImage() }))
  const scene = createScene(canvas as unknown as HTMLCanvasElement, engine, layers)
  return { scene, spies, setAspectCalls }
}

/// The code a call throws.
function codeOf(run: () => unknown): string | undefined {
  try {
    run()
  } catch (error) {
    if (!(error instanceof MovebyError)) throw error
    return error.code
  }
  return undefined
}

describe('Layer-2 zero-copy upload', () => {
  it('allocates the store ONCE and uploads the fill_and_view buffer byte-identically each frame', () => {
    const { scene, spies } = setupScene(0) // road only — no field spans

    const FRAMES = 5
    for (let i = 0; i < FRAMES; i++) scene.draw()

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
    const { scene, setAspectCalls } = setupScene(0)
    const FRAMES = 3
    for (let i = 0; i < FRAMES; i++) scene.draw()
    // The fake canvas is 800×600 ⇒ aspect 4/3; the binding must feed THAT (not its inverse, not a constant).
    expect(setAspectCalls.length).toBe(FRAMES)
    for (const a of setAspectCalls) expect(a).toBe(800 / 600)
  })
})

describe('Field pass (roadside-field F3)', () => {
  it('sizes the field store once, binds the tile, and draws one extra bucket per frame', () => {
    const { scene, spies } = setupScene(FIELD_MAX_BYTES) // a field span, with the POT tile for id 0
    const GL = spies.gl as unknown as Record<string, number>

    const FRAMES = 4
    for (let i = 0; i < FRAMES; i++) scene.draw()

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

    // (3) One extra drawElements per frame (road, field, then sky — scene.ts draw()) and the tile is
    // bound each frame's field pass (plus the one-time upload bind). Both FRAME and
    // FIELD_RANGES are 1 quad ⇒ every draw this test sees is 6 indices; the field's draw is the SECOND
    // of each frame's three (index 1, 4, 7, ... — road before it, sky after it).
    expect(spies.drawElementsCalls.length).toBe((2 + SKY_DRAWS) * FRAMES) // road + sky is the baseline ⇒ +1/frame is the field
    for (const d of spies.drawElementsCalls) expect(d.count).toBe(6)
    const fieldDraws = spies.drawElementsCalls.filter((_, i) => i % (2 + SKY_DRAWS) === 1)
    expect(fieldDraws.length).toBe(FRAMES)
    for (const d of fieldDraws) expect(d.offset).toBe(0) // FIELD_RANGES' one bucket starts at vertex 0
    expect(spies.bindTextureCalls.length).toBe(FRAMES + 1) // one-time tile upload + one per frame
  })

  it('throws when a bucket has no image, never drawing a hole', () => {
    // A span with a texture ground (id 0) and a field() that has only an atlas.
    const noTile = setupScene(FIELD_MAX_BYTES, 0, 0, { atlas: anImage() }, NO_ATLAS_BUCKET)
    expect(codeOf(() => noTile.scene.draw())).toBe('FIELD_IMAGE_MISSING')
    // An atlas-cell span and a field() that has only textures.
    const noAtlas = setupScene(FIELD_MAX_BYTES, 0, 0, { textures: { 0: anImage() } }, {})
    expect(codeOf(() => noAtlas.scene.draw())).toBe('FIELD_IMAGE_MISSING')
  })

  // The 2026-11-29 review (F6): a mipmapped upload needs a LOADED power-of-two image. WebGL 1 makes any
  // other size texture-incomplete — every sample returns black, and GL raises only an error flag nobody
  // reads. Before the check both uploads silently accepted a 300 × 200 tile and a 0 × 0 image.
  it('rejects a field tile that is not a loaded power-of-two image', () => {
    const spy = makeSpyGl({ width: 800, height: 600 })
    const pass = new FieldPass(spy.gl as never, makeFakeEngine(FIELD_MAX_BYTES) as never)
    const bad = { width: 300, height: 200 } as unknown as TexImageSource
    expect(codeOf(() => pass.setFieldTexture(0, bad))).toBe('FIELD_IMAGE_SIZE')
    const notLoaded = { width: 0, height: 0 } as unknown as TexImageSource
    expect(codeOf(() => pass.setFieldTexture(0, notLoaded))).toBe('FIELD_IMAGE_SIZE')
    // A POT tile passes (the anImage fixture's own size, stated for the reader).
    expect(() => pass.setFieldTexture(0, { width: 256, height: 256 } as unknown as TexImageSource)).not.toThrow()
  })

  it('rejects a text atlas that is not a loaded power-of-two image', () => {
    const spy = makeSpyGl({ width: 800, height: 600 })
    const pass = new TextPass(spy.gl as never, makeFakeEngine(0, 0, TEXT_MAX_BYTES) as never)
    const bad = { width: 128, height: 200 } as unknown as TexImageSource
    expect(codeOf(() => pass.setTextAtlas(bad))).toBe('TEXT_IMAGE_SIZE')
    expect(() => pass.setTextAtlas({ width: 256, height: 256 } as unknown as TexImageSource)).not.toThrow()
  })
})

describe('Field atlas-cell ground (field-owned-atlas — decoupled from SceneryPass)', () => {
  it('draws the fract-tile bucket with u_cellRect via its OWN atlas, separate from the scenery atlas', () => {
    // Field + scenery declared; each layer has its OWN atlas (the two sheets are different images at
    // different resolutions). No file bucket, so the field draws ONLY its atlas-cell bucket.
    const { scene, spies } = setupScene(
      FIELD_MAX_BYTES, SCENERY_MAX_BYTES, 0, { atlas: anImage() }, NO_FILE_BUCKET,
    )

    const FRAMES = 3
    for (let i = 0; i < FRAMES; i++) scene.draw()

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

    // (4) Three draws per frame — road + scenery + the field atlas-cell bucket — and the sky's.
    expect(spies.drawElementsCalls.length).toBe((3 + SKY_DRAWS) * FRAMES)
  })

  it('draws atlas-cell ground with NO scenery declared at all — no longer gated on a SceneryPass existing', () => {
    // The premise this pins: under the OLD architecture, the field borrowed the SceneryPass's texture
    // object, so atlas-cell ground was unreachable with zero scenery objects. Now the field owns its atlas
    // outright — this must draw with scenery ABSENT.
    const { scene, spies } = setupScene(FIELD_MAX_BYTES, 0, 0, { atlas: anImage() }, NO_FILE_BUCKET)

    const FRAMES = 2
    for (let i = 0; i < FRAMES; i++) scene.draw()

    expect(spies.createTextureCalls.length).toBe(1) // only the field's own atlas texture
    const cellRectCalls = spies.uniform4fCalls.filter(
      (c) => c.join(',') === Array.from(FIELD_ATLAS_RANGES.slice(0, 4)).join(','),
    )
    expect(cellRectCalls.length).toBe(FRAMES)
    expect(spies.drawElementsCalls.length).toBe((2 + SKY_DRAWS) * FRAMES) // road + field atlas-cell bucket, and the sky
  })
})

describe('Scenery pass (roadside-objects ST3)', () => {
  it('adds nothing to a scene whose track has no scenery', () => {
    const { scene, spies } = setupScene(0, 0) // road only, NO scenery declared
    const GL = spies.gl as unknown as Record<string, number>

    const FRAMES = 3
    for (let i = 0; i < FRAMES; i++) scene.draw()

    // No scenery blend, depthMask, store or draw. What blends and draws is the sky and the road.
    expect(spies.depthMaskCalls).toEqual(Array.from({ length: FRAMES }, () => SKY_DEPTH_MASKS).flat())
    expect(spies.enableCalls.filter((c) => c === GL.BLEND).length).toBe(SKY_BLENDS * FRAMES)
    expect(spies.drawElementsCalls.length).toBe((1 + SKY_DRAWS) * FRAMES) // road + sky
    expect(spies.bindTextureCalls.length).toBe(0)
    expect(spies.bufferDataCalls.length).toBe(2 + SKY_STORES) // the road's two stores and the sky's
  })

  it('blends with depthMask(false), RESTORES depthMask(true), zero-copy uploads, and draws last', () => {
    const { scene, spies } = setupScene(0, SCENERY_MAX_BYTES)
    const GL = spies.gl as unknown as Record<string, number>

    const FRAMES = 3
    for (let i = 0; i < FRAMES; i++) scene.draw()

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
    expect(spies.bindTextureCalls.length).toBe(FRAMES + 1) // the atlas upload + one per frame

    // (4) ZERO-COPY upload: the scenery store is sized ONCE (bufferData), then each frame the
    // fill_scenery_and_view buffer is bufferSubData'd at offset 0 — never a per-frame bufferData realloc.
    expect(
      spies.bufferDataCalls.some((c) => c.target === GL.ARRAY_BUFFER && c.size === SCENERY_MAX_BYTES),
    ).toBe(true)
    const sceneryUploads = spies.bufferSubDataCalls.filter(
      (c) => c.offset === 0 && Array.from(c.data).join(',') === Array.from(SCENERY_FRAME).join(','),
    )
    expect(sceneryUploads.length).toBe(FRAMES)

    // (5) Drawn LAST: after the final clear (the backdrop's sky fill) AND after the sky pass, so above-horizon
    // sprite pixels land on the fresh sky and its clouds (contract guarantee 6.4). After that clear the
    // frame is: the sky's draw (no texture), then the scenery binds its atlas and draws. A test of "some
    // draw after the clear" would be satisfied by the sky's draw alone.
    expect(spies.ops.slice(spies.ops.lastIndexOf('clear') + 1)).toEqual(['draw', 'texture', 'draw'])

    // (6) OCCLUSION stays active (ST4): the blend pass suppresses depth WRITES (depthMask false) but
    // never disables the depth TEST — so sprites still depth-reject behind the road/field. Nothing in the
    // frame disables DEPTH_TEST (the scene enables it each frame); only BLEND + SCISSOR_TEST are toggled.
    expect(spies.disableCalls.filter((c) => c === GL.DEPTH_TEST).length).toBe(0)
  })

  // quad-index-buffer Phase 6's own test gate: "a unit test that the guard throws for a synthetic
  // maxQuads above the cap and is silent below it." Scenery's quad count is the CONFIGURED object
  // count — unbounded, unlike road/field's VIEW_DISTANCE-window bound — so it's the first pass that
  // needs this fail-loud construction-time guard (Foundations §8's wraparound failure mode, made real).
  it('throws at construction when the configured scenery quad count exceeds the Uint16 index cap', () => {
    expect(() => setupScene(0, BYTES_OVER_CAP_STRIDE5)).toThrow(/exceeds the Uint16 index cap/)
    expect(codeOf(() => setupScene(0, BYTES_OVER_CAP_STRIDE5))).toBe('SCENERY_CAPACITY')
  })

  it('does NOT throw at exactly the Uint16 index cap (16383 quads)', () => {
    expect(() => setupScene(0, BYTES_AT_CAP_STRIDE5)).not.toThrow()
  })
})

describe('Text pass (engine-text.v1, text.ts)', () => {
  it('is skipped wholesale when no text is declared (byte-identical baseline)', () => {
    const { scene, spies } = setupScene(0, 0, 0) // no text
    scene.draw()
    // No text program / store (only the road's and the sky's stores), and no text draw.
    expect(spies.bufferDataCalls.length).toBe(2 + SKY_STORES)
    expect(spies.bufferDataCalls.some((c) => c.size === TEXT_MAX_BYTES)).toBe(false)
    expect(spies.drawElementsCalls.length).toBe(1 + SKY_DRAWS) // road + sky
  })

  it('sizes the store once, then draws per-label with the right group depth state', () => {
    const { scene, spies } = setupScene(0, 0, TEXT_MAX_BYTES)
    const GL = spies.gl as unknown as Record<string, number>

    // (1) The text GL store is sized ONCE at construction (alongside the road store) — never per frame.
    expect(
      spies.bufferDataCalls.some((c) => c.target === GL.ARRAY_BUFFER && c.size === TEXT_MAX_BYTES),
    ).toBe(true)

    // (2) Inspect ONE clean frame, after a first one.
    scene.draw()
    spies.drawElementsCalls.length = 0
    spies.depthMaskCalls.length = 0
    spies.disableCalls.length = 0
    spies.uniform4fCalls.length = 0
    spies.bufferSubDataCalls.length = 0
    scene.draw()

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

    // (5) Per-label u_color, a vec4 since v2 (lib-world-objects): white a=1 (label 0) then red a=0.5
    // (label 1) — the alpha rides the ranges 6-tuple, so it lands here, not in a vertex float.
    expect(spies.uniform4fCalls).toEqual([
      [1, 1, 1, 1],
      [1, 0, 0, 0.5],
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
    expect(() => setupScene(0, 0, BYTES_OVER_CAP_STRIDE5)).toThrow(/exceeds the Uint16 index cap/)
    expect(codeOf(() => setupScene(0, 0, BYTES_OVER_CAP_STRIDE5))).toBe('TEXT_CAPACITY')
  })

  it('does NOT throw at exactly the Uint16 index cap (16383 quads)', () => {
    expect(() => setupScene(0, 0, BYTES_AT_CAP_STRIDE5)).not.toThrow()
  })
})

// The 2026-11-29 review (F5): the Uint16 index cap is guarded for the ROAD too. Its window bound is
// EXACT (`max_window_quads`), so the construction-time check is exact — it fires only when one window
// of this track holds more quads than one draw can index (a lane-boundary density a file can carry).
describe('Road pass Uint16 cap (F5)', () => {
  it('throws at construction when the road quad count exceeds the Uint16 index cap', () => {
    const QUAD_BYTES = 4 * 4 * 12 // 4 verts × 12 floats × 4 B
    expect(codeOf(() => setupScene(0, 0, 0, undefined, { max_draw_bytes: () => 16384 * QUAD_BYTES })))
      .toBe('ROAD_CAPACITY')
    expect(() => setupScene(0, 0, 0, undefined, { max_draw_bytes: () => 16383 * QUAD_BYTES })).not.toThrow()
  })
})

// …and per FIELD bucket at draw time: the field's worst case has a `2·n_spans` term, so a
// construction-time check on it would reject tracks whose frames never come near the cap. A frame
// that WOULD wrap is an error, never wrapped-index garbage.
describe('Field pass Uint16 cap (F5)', () => {
  it('throws when a field bucket would draw past the Uint16 index cap, and draws at it', () => {
    const wraps = setupScene(FIELD_MAX_BYTES, 0, 0, { textures: { 0: anImage() } }, {
      ...NO_ATLAS_BUCKET,
      field_draw_ranges: () => new Uint32Array([0, 0, 16384 * 4]), // 65,536 verts > the 65,532-vertex line
    })
    expect(codeOf(() => wraps.scene.draw())).toBe('FIELD_CAPACITY')
    const atCap = setupScene(FIELD_MAX_BYTES, 0, 0, { textures: { 0: anImage() } }, {
      ...NO_ATLAS_BUCKET,
      field_draw_ranges: () => new Uint32Array([0, 0, 16383 * 4]), // exactly the cap: draws
    })
    expect(() => atCap.scene.draw()).not.toThrow()
  })
})
