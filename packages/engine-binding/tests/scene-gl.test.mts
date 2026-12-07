// The GL golden (lib-layer-composer): every GL call that a scene with EVERY layer makes. It was recorded from
// `SceneRenderer`, the renderer as copied from interactive-resume, before the layer composer existed and
// before that class was removed. Rewrite it ("bless") only when an RFC changes the calls by design:
// GL_GOLDEN_BLESS=1 bun test scene-gl
//
//   setup  every call before the first frame, SORTED: what is set up, not the order it is set up in
//   frame  every call of one frame, in order
//
// Each pass now also turns its attribute arrays off, which the copied renderer did not, so those calls are
// taken out before the comparison: nothing else may differ from the file. A later change of the calls by
// design is blessed into it, as `road({ asphalt })` did with its one `setup` line (u_asphalt).
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { afterEach, describe, expect, it } from 'bun:test'
import { Engine, encode_config_bytes } from '@repo/wasm-engine'
import {
  type Layer, MovebyError, backdrop, createScene, field, lighting, road, scenery, sky, text,
} from '@repo/engine-binding/scene'
import { FieldPass, RoadPass, SceneryPass, SkyPass, TextPass } from '../src/passes'
import { FIELD_MAX_BYTES, SCENERY_MAX_BYTES, TEXT_MAX_BYTES, makeFakeEngine } from './fake-engine.mts'
import { image, makeRecordingGl, skyImage } from './recording-gl.mts'

const GOLDEN = new URL('./fixtures/scene-gl-calls.golden.json', import.meta.url)

function makeCanvas(limits?: { maxTextureSize: number }) {
  // The sizes already match, so a frame does not resize.
  const canvas = { width: 800, height: 600, clientWidth: 800, clientHeight: 600 } as Record<string, unknown>
  const spy = makeRecordingGl(canvas, limits)
  const contexts: unknown[][] = [] // the arguments of every getContext call
  canvas.getContext = (...args: unknown[]) => {
    contexts.push(args)
    return spy.gl
  }
  return { canvas: canvas as unknown as HTMLCanvasElement, spy, contexts }
}

const engineWithEverything = () => makeFakeEngine(FIELD_MAX_BYTES, SCENERY_MAX_BYTES, TEXT_MAX_BYTES) as never

/// Every layer, with the resume's two colours: the renderer as copied had them built in.
const everyLayer = (): Layer[] => [
  backdrop({ ground: [0.6, 0.584, 0.165], sky: [0.53, 0.81, 0.98] }),
  road(),
  field({ atlas: image('field-atlas'), textures: { 0: image('field-tile-0') } }),
  sky(),
  scenery({ atlas: image('scenery-atlas') }),
  text({ atlas: image('text-atlas') }),
]

/// The GL calls of setting a scene up and drawing one frame.
function record(build: (canvas: HTMLCanvasElement) => () => void) {
  const { canvas, spy } = makeCanvas()
  const draw = build(canvas)
  const setupCalls = spy.calls.length
  draw()
  const lines = spy.render()
  return { setup: lines.slice(0, setupCalls).sort(), frame: lines.slice(setupCalls) }
}

const composed = (layers: Layer[], engine = engineWithEverything()) => (canvas: HTMLCanvasElement) => {
  const scene = createScene(canvas, engine, layers)
  return () => scene.draw()
}

const golden = () => JSON.parse(readFileSync(GOLDEN, 'utf8')) as { setup: string[]; frame: string[] }

const isDisable = (line: string) => line.startsWith('disableVertexAttribArray(')
const withoutDisables = (calls: { setup: string[]; frame: string[] }) => ({
  setup: calls.setup,
  frame: calls.frame.filter((line) => !isDisable(line)),
})

// The bless, when asked for: rewrite the golden before any test reads it.
if (process.env.GL_GOLDEN_BLESS) {
  const now = withoutDisables(record(composed(everyLayer())))
  writeFileSync(GOLDEN, JSON.stringify(now, null, 1) + '\n')
}

describe('GL golden: every layer', () => {
  const [ground, roadLayer, fieldLayer, skyLayer, sceneryLayer, textLayer] = everyLayer() as [
    Layer, Layer, Layer, Layer, Layer, Layer,
  ]
  const orders: Array<[string, Layer[]]> = [
    ['in draw order', everyLayer()],
    ['reversed', everyLayer().reverse()],
    ['shuffled', [sceneryLayer, ground, textLayer, fieldLayer, roadLayer, skyLayer]],
  ]
  for (const [name, layers] of orders) {
    it(`a scene listing every layer ${name} makes the same calls`, () => {
      const now = record(composed(layers))
      expect(withoutDisables(now)).toEqual(golden())
      // What was taken out: one disable for each array of road 8, field 5 + 5, sky 1, scenery 5, text 5.
      expect(now.frame.filter(isDisable).length).toBe(29)
    })
  }
})

/// The shader pair of every program a frame switches to, in order.
const programsOf = (frame: string[]) =>
  frame.filter((line) => line.startsWith('useProgram(')).map((line) => line.slice(19, -2))
const callsOf = (frame: string[], name: string) => frame.filter((line) => line.startsWith(`${name}(`))

describe('a scene with layers left out', () => {
  const sceneryOnly = () => makeFakeEngine(0, SCENERY_MAX_BYTES, 0) as never // sections: ROUTE, SCENERY

  it('draws only its layers, in the library order', () => {
    const layers = [scenery({ atlas: image('scenery-atlas') }), backdrop(), road()]
    const { frame } = record(composed(layers, sceneryOnly()))
    expect(programsOf(frame)).toEqual(['road.vert+road.frag', 'scenery.vert+scenery.frag'])
    // The backdrop's neutral defaults: black ground, then white sky above the horizon.
    expect(callsOf(frame, 'clearColor')).toEqual(['clearColor(0, 0, 0, 1)', 'clearColor(1, 1, 1, 1)'])
  })

  it('without backdrop() clears depth every frame and never the colour', () => {
    const { frame } = record(composed([road()], makeFakeEngine(0) as never))
    expect(callsOf(frame, 'clear')).toEqual(['clear(256)']) // DEPTH_BUFFER_BIT alone
    expect(callsOf(frame, 'clearColor')).toEqual([])
    expect(callsOf(frame, 'scissor')).toEqual([])
  })

  it('draws sky() above the horizon without a backdrop()', () => {
    const { frame } = record(composed([road(), sky()], makeFakeEngine(0) as never))
    expect(programsOf(frame)).toEqual(['road.vert+road.frag', 'sky.vert+sky.frag'])
    expect(callsOf(frame, 'scissor')).toEqual(['scissor(0, 306, 800, 294)'])
    expect(callsOf(frame, 'clearColor')).toEqual([])
  })

  it('without road() draws no road, on a track with no lanes', () => {
    const { frame } = record(composed([scenery({ atlas: image('scenery-atlas') })], sceneryOnly()))
    expect(programsOf(frame)).toEqual(['scenery.vert+scenery.frag'])
  })
})

describe('road({ asphalt })', () => {
  /// Every call that names the road's colour uniform, from setting the scene up and from one frame.
  const asphaltCalls = (layer: Layer) => {
    const { setup, frame } = record(composed([layer], makeFakeEngine(0) as never))
    const named = (calls: string[]) => calls.filter((line) => line.includes('u_asphalt'))
    return { setup: named(setup), frame: named(frame) }
  }
  const set = (colour: string) => `uniform3f(program<road.vert+road.frag>.u_asphalt, ${colour})`

  it('road() sets the default asphalt once, at construction', () => {
    expect(asphaltCalls(road())).toEqual({ setup: [set('0.43, 0.43, 0.43')], frame: [] })
  })

  it('road({ asphalt }) sets that colour', () => {
    expect(asphaltCalls(road({ asphalt: [0.2, 0.3, 0.4] }))).toEqual({ setup: [set('0.2, 0.3, 0.4')], frame: [] })
    // Both ends of the range are colours.
    expect(asphaltCalls(road({ asphalt: [0, 1, 0] })).setup).toEqual([set('0, 1, 0')])
  })
})

// The constants of the spy, as its log prints them.
const DEPTH_TEST = 2929
const BLEND = 3042
const SCISSOR_TEST = 3089
const IMAGE_PROGRAM = 'useProgram(program<backdrop.vert+backdrop.frag>)'
const PREMULTIPLY = 'pixelStorei(37441, '

/// The state that the calls before `end` leave: the three switches, the depth write and the blend function.
function stateAt(frame: string[], end: number) {
  const state = { depthTest: false, blend: false, scissor: false, depthWrite: true, blendFunc: '' }
  const switches = { [DEPTH_TEST]: 'depthTest', [BLEND]: 'blend', [SCISSOR_TEST]: 'scissor' } as const
  for (const line of frame.slice(0, end)) {
    const [, call, argument] = /^(\w+)\((.*)\)$/.exec(line) ?? []
    if (call === 'enable' || call === 'disable') {
      state[switches[Number(argument) as keyof typeof switches]] = call === 'enable'
    }
    if (call === 'depthMask') state.depthWrite = argument === 'true'
    if (call === 'blendFunc') state.blendFunc = argument!
  }
  return state
}

describe('backdrop({ sky: image })', () => {
  /// The calls of setting up and of one frame, in order, with a sky image and the clouds over it.
  const withImage = (above: Parameters<typeof backdrop>[0], engine: unknown = makeFakeEngine(0)) => {
    const { canvas, spy } = makeCanvas()
    const scene = createScene(canvas, engine as never, [backdrop(above), road(), sky()])
    const setupCalls = spy.calls.length
    scene.draw()
    const lines = spy.render()
    return { setup: lines.slice(0, setupCalls), frame: lines.slice(setupCalls) }
  }
  const rectOf = (frame: string[]) => {
    const line = frame.find((call) => call.includes('backdrop.vert+backdrop.frag>.u_rect'))!
    return /Float32Array\[(.*)\]/.exec(line)![1]!.split(',').map(Number)
  }

  it('a backdrop image draws after the sky fill and before the clouds, with depth off', () => {
    const { frame } = withImage({ sky: { image: skyImage('hills'), color: [0.2, 0.4, 0.6] } })
    const fill = frame.indexOf('clearColor(0.2, 0.4, 0.6, 1)')
    const program = frame.indexOf(IMAGE_PROGRAM)
    const clouds = frame.indexOf('useProgram(program<sky.vert+sky.frag>)')
    expect(fill).toBeGreaterThan(-1)
    expect(program).toBeGreaterThan(fill)
    expect(clouds).toBeGreaterThan(program)
    const draw = frame.findIndex((line, at) => at > program && line.startsWith('drawElements('))
    expect(draw).toBeLessThan(clouds)
    expect(stateAt(frame, draw)).toEqual({
      depthTest: false, blend: true, scissor: true, depthWrite: false, blendFunc: '1, 771', // ONE, ONE_MINUS_SRC_ALPHA
    })
    expect(frame).toContain('bindTexture(3553, texture<hills>)')
    // The same band as the fill: the fake horizon is row 306 of 600.
    expect(frame.slice(program - 8, draw)).toContain('scissor(0, 306, 800, 294)')
    // Everything is back before the clouds: the depth test on for scenery and text, no blend, no scissor.
    const after = frame.findIndex((line, at) => at > draw && line === `disable(${SCISSOR_TEST})`)
    expect(after).toBeLessThan(clouds)
    expect(stateAt(frame, after + 1)).toMatchObject({ depthTest: true, blend: false, scissor: false, depthWrite: true })
  })

  it('a bare image is cleared to white under it', () => {
    const { frame } = withImage({ sky: skyImage('hills') })
    expect(callsOf(frame, 'clearColor')).toEqual(['clearColor(0, 0, 0, 1)', 'clearColor(1, 1, 1, 1)'])
    expect(frame).toContain(IMAGE_PROGRAM)
  })

  it('a backdrop image sets the premultiply flag for its upload and resets it', () => {
    const { setup } = withImage({ sky: skyImage('hills') })
    const upload = setup.findIndex((line) => line.startsWith('texImage2D(') && line.endsWith('hills)'))
    expect(upload).toBeGreaterThan(-1)
    const flags = setup.flatMap((line, at) => (line.startsWith(PREMULTIPLY) ? [{ line, before: at < upload }] : []))
    expect(flags).toEqual([
      { line: `${PREMULTIPLY}true)`, before: true },
      { line: `${PREMULTIPLY}false)`, before: false },
    ])
    // A colour sets neither, and makes no program for an image.
    const colour = withImage({ sky: [1, 1, 1] })
    expect([...colour.setup, ...colour.frame].filter((line) => line.startsWith(PREMULTIPLY))).toEqual([])
    expect(colour.frame).not.toContain(IMAGE_PROGRAM)
  })

  it('a backdrop image above MAX_TEXTURE_SIZE throws before the upload', () => {
    for (const [width, height] of [[1025, 8], [8, 1025]] as const) {
      const { canvas, spy } = makeCanvas({ maxTextureSize: 1024 })
      const layers = [backdrop({ sky: skyImage('wide', width, height) }), road()]
      let thrown: unknown
      try {
        createScene(canvas, makeFakeEngine(0) as never, layers)
      } catch (error) {
        thrown = error
      }
      expect(thrown).toBeInstanceOf(MovebyError)
      expect((thrown as MovebyError).code).toBe('SCENE_IMAGE_SIZE')
      expect((thrown as Error).message).toContain(`${width} × ${height}`)
      expect(spy.calls.filter((call) => call.name === 'texImage2D')).toEqual([])
    }
    // The limit itself is a legal size.
    const { canvas } = makeCanvas({ maxTextureSize: 1024 })
    createScene(canvas, makeFakeEngine(0) as never, [backdrop({ sky: skyImage('edge', 1024, 1024) }), road()])
  })

  it('a sky image with no share is drawn at half the canvas height', () => {
    const height = (above: Parameters<typeof backdrop>[0]) => {
      const [, bottom, , top] = rectOf(withImage(above).frame)
      return top! - bottom!
    }
    expect(height({ sky: skyImage('hills') })).toBeCloseTo(1.0) // 2 NDC units are the whole canvas
    expect(height({ sky: { image: skyImage('hills') } })).toBeCloseTo(1.0)
    expect(height({ sky: { image: skyImage('hills'), share: 0.3 } })).toBeCloseTo(0.6)
    expect(height({ sky: { image: skyImage('hills'), share: 1 } })).toBeCloseTo(2.0)
  })

  it('the image moves by the parallax of the engine', () => {
    const centre = (parallax: number) => {
      const engine = { ...makeFakeEngine(0), sky_parallax: () => parallax }
      const [left, , right] = rectOf(withImage({ sky: skyImage('hills') }, engine).frame)
      return (left! + right!) / 2
    }
    expect(centre(0)).toBeCloseTo(0)
    expect(centre(-0.2)).toBeCloseTo(-0.2)
    expect(centre(0.25)).toBeCloseTo(0.25)
  })

  it('a horizon at the top of the canvas draws no image', () => {
    const engine = { ...makeFakeEngine(0), horizon_ndc_y: () => 1 }
    const { frame } = withImage({ sky: skyImage('hills') }, engine)
    expect(frame).not.toContain(IMAGE_PROGRAM)
  })
})

describe('the scene and the page', () => {
  it('asks for an opaque canvas', () => {
    const { canvas, contexts } = makeCanvas()
    createScene(canvas, engineWithEverything(), everyLayer())
    expect(contexts).toEqual([['webgl', { alpha: false }]])
  })

  it('draws without moving the engine', () => {
    const { canvas } = makeCanvas()
    const fake = makeFakeEngine(FIELD_MAX_BYTES, SCENERY_MAX_BYTES, TEXT_MAX_BYTES)
    const called: string[] = []
    const watched = Object.fromEntries(
      Object.entries(fake).map(([name, method]) => [
        name,
        (...args: unknown[]) => {
          called.push(name)
          return (method as (...a: unknown[]) => unknown)(...args)
        },
      ]),
    )
    const scene = createScene(canvas, watched as never, everyLayer())
    called.length = 0
    scene.draw()
    expect(called).toContain('set_aspect')
    expect(called).not.toContain('update') // the page moves the engine (seek, update), the scene never does
  })
})

/// The code createScene throws, and how many contexts it asked the canvas for.
function rejection(engine: unknown, layers: Layer[]) {
  const { canvas, contexts } = makeCanvas()
  try {
    createScene(canvas, engine as never, layers)
  } catch (error) {
    if (!(error instanceof MovebyError)) throw error
    return { code: error.code, contexts: contexts.length }
  }
  return { code: undefined, contexts: contexts.length }
}

describe('createScene rejects a list before it touches the canvas', () => {
  const rejects = (code: string) => ({ code, contexts: 0 })
  const atlas = image('an-atlas')

  it('a declared section with no listed layer', () => {
    expect(rejection(makeFakeEngine(FIELD_MAX_BYTES), [road()])).toEqual(rejects('LAYER_UNLISTED'))
    // LANES belongs to road(): a track with lanes needs it.
    expect(rejection(makeFakeEngine(0, 0, 0, true), [sky()])).toEqual(rejects('LAYER_UNLISTED'))
    const newer = { ...makeFakeEngine(0), layers: () => new Uint8Array([1, 9]) }
    expect(rejection(newer, [road()])).toEqual(rejects('LAYER_UNLISTED'))
  })

  it('a listed layer with no declared section', () => {
    for (const layer of [field({ atlas }), scenery({ atlas }), text({ atlas })]) {
      expect(rejection(makeFakeEngine(0), [road(), layer])).toEqual(rejects('LAYER_MISSING'))
    }
  })

  it('a layer listed twice', () => {
    expect(rejection(makeFakeEngine(0), [road(), road()])).toEqual(rejects('LAYER_DUPLICATE'))
  })

  it('a layer without its image', () => {
    const none = undefined as unknown as TexImageSource
    const ground = makeFakeEngine(FIELD_MAX_BYTES)
    expect(rejection(ground, [field({})])).toEqual(rejects('FIELD_IMAGE_MISSING'))
    expect(rejection(ground, [field({ textures: {} })])).toEqual(rejects('FIELD_IMAGE_MISSING'))
    expect(rejection(makeFakeEngine(0, SCENERY_MAX_BYTES), [scenery({ atlas: none })])).toEqual(
      rejects('SCENERY_IMAGE_MISSING'),
    )
    expect(rejection(makeFakeEngine(0, 0, TEXT_MAX_BYTES), [text({ atlas: none })])).toEqual(
      rejects('TEXT_IMAGE_MISSING'),
    )
  })

  it('refuses a bad asphalt colour before any GL call', () => {
    const bad: unknown[] = [
      [1.2, 0, 0],
      [0, -0.1, 0],
      [Number.NaN, 0, 0],
      [0, 0],
      [0, 0, 0, 0],
      ['0.5', 0, 0],
      new Array(3), // three holes: no part is there
      null,
      new Float32Array(3),
    ]
    for (const asphalt of bad) {
      const layers = [road({ asphalt: asphalt as never })]
      expect(rejection(makeFakeEngine(0), layers)).toEqual(rejects('ROAD_ASPHALT'))
    }
  })

  it('a sky object with no image', () => {
    const bad: unknown[] = [
      { color: [0, 0, 0] },
      { img: skyImage('hills') },
      { image: undefined },
      { image: '' },
      '',
      { image: { img: skyImage('hills') } },
      {},
      null,
    ]
    for (const above of bad) {
      const layers = [backdrop({ sky: above as never }), road()]
      expect(rejection(makeFakeEngine(0), layers)).toEqual(rejects('SCENE_IMAGE_MISSING'))
    }
  })

  it('a sky share out of range', () => {
    for (const share of [0, 1.5, -0.5, Number.NaN, Number.POSITIVE_INFINITY, '0.5', null]) {
      const layers = [backdrop({ sky: { image: skyImage('hills'), share: share as never } }), road()]
      expect(rejection(makeFakeEngine(0), layers)).toEqual(rejects('SCENE_IMAGE_SHARE'))
    }
  })

  it('a canvas that gives no WebGL context', () => {
    const canvas = { getContext: () => null } as unknown as HTMLCanvasElement
    expect(() => createScene(canvas, makeFakeEngine(0) as never, [road()])).toThrow(/no WebGL context/)
  })
})

/// Wrap each pass's draw so the enabled attribute arrays are read right after it.
const PASSES = { road: RoadPass, field: FieldPass, sky: SkyPass, scenery: SceneryPass, text: TextPass }
const originals = Object.values(PASSES).map((pass) => [pass, pass.prototype.draw] as const)
afterEach(() => {
  for (const [pass, draw] of originals) pass.prototype.draw = draw as never
})

function enabledAfterEachPass(): Record<string, number[]> {
  const { canvas, spy } = makeCanvas()
  const scene = createScene(canvas, engineWithEverything(), everyLayer())
  const after: Record<string, number[]> = {}
  for (const [kind, pass] of Object.entries(PASSES)) {
    const prototype = pass.prototype as unknown as { draw: (...args: unknown[]) => void }
    const original = prototype.draw
    prototype.draw = function (this: unknown, ...args: unknown[]) {
      original.apply(this, args)
      after[kind] = [...spy.enabledArrays].sort((a, b) => a - b)
    }
  }
  scene.draw()
  return after
}

describe('attribute arrays', () => {
  // As copied, no pass turned an array off, and the road's eight stayed on through every later pass.
  it('are all off after each pass', () => {
    expect(enabledAfterEachPass()).toEqual({ road: [], field: [], sky: [], scenery: [], text: [] })
  })

  // A disable placed BEFORE its draw would pass the test above and the filtered golden, and draw garbage.
  it('are, at every draw, exactly the ones the program reads', () => {
    const { canvas, spy } = makeCanvas()
    const scene = createScene(canvas, engineWithEverything(), everyLayer())
    scene.draw()
    scene.draw() // a second frame starts from the state the first one left
    expect(spy.draws.length).toBe(2 * 7) // road, 2 field programs, sky, scenery, 2 labels
    for (const { program, enabled, read } of spy.draws) {
      expect({ program, enabled }).toEqual({ program, enabled: read })
      expect(read.length).toBeGreaterThan(0)
    }
  })
})

// ── The GL log of 60 frames (frame-static-memory) ───────────────────────────────────────────────────────
// The golden above is one frame of a FAKE engine. This one is 60 frames of the REAL engine, with every layer
// listed, moving along the route: the camera, the draw ranges and every upload change from frame to frame. Its
// frames were recorded from the code before the allocation work of `frame-static-memory`, so a change that
// removes an allocation from the frame must leave the GL calls equal, byte for byte. Do not bless it for such a
// change. GL_GOLDEN_BLESS=1 rewrites the file: bless only for a change of the calls by design, and read the
// diff. `road({ asphalt })` added one `setup` line (the u_asphalt call) and changed no frame.
//
//   setup   every call before the first frame, SORTED
//   first   every call of frame 0, in order: a failure can be read against it
//   frames  the digest of the calls of each frame, in order
const GOLDEN_60 = new URL('./fixtures/scene-gl-60-frames.golden.json', import.meta.url)
const FRAMES_60 = 60

/// A track with every layer: the deployed route, ground cells on both sides, three cards and two labels. Every
/// `s` is inside the first 100 m, which the 60 frames cover.
function trackWithEveryLayer(): Uint8Array {
  const here = (path: string) => new URL(path, import.meta.url)
  return encode_config_bytes({
    polyline: readFileSync(here('../../wasm-engine/tests/fixtures/polyline.txt'), 'utf8').trim(),
    scenery: {
      atlas: { cols: 8, rows: 8, pxWidth: 128, pxHeight: 128 },
      sprites: [{ sprite: 0, worldSize: [6, 3] }],
      objects: [
        { s: 20, lateral: 5, sprite: 0 },
        { s: 45, lateral: -5, sprite: 0 },
        { s: 80, lateral: 5, sprite: 0 },
      ],
    },
    text: {
      font: JSON.parse(readFileSync(here('../../wasm-engine/tests/fixtures/minecraft_glyph_table.json'), 'utf8')),
      labels: [
        { s: 30, lateral: 2, heightM: 2, color: [1, 1, 1], text: 'MOVE' },
        { s: 70, lateral: -2, heightM: 2, color: [1, 0.5, 0], text: 'BY' },
      ],
    },
    fields: [
      { start: 0, end: 60, side: 2, sprite: 1, cellSpan: [1, 1] },
      { start: 60, side: 2, sprite: 2, cellSpan: [2, 2] },
    ],
    fieldsAtlas: { cols: 8, rows: 8, pxWidth: 128, pxHeight: 128 },
  })
}

const sha = (lines: string[]) => createHash('sha1').update(lines.join('\n')).digest('hex')

function record60() {
  const { canvas, spy } = makeCanvas()
  const engine = Engine.from_config_bytes(trackWithEveryLayer())
  const scene = createScene(canvas, engine, [
    backdrop({ ground: [0.6, 0.584, 0.165], sky: [0.53, 0.81, 0.98] }),
    road(),
    field({ atlas: image('field-atlas') }),
    sky(),
    scenery({ atlas: image('scenery-atlas') }),
    text({ atlas: image('text-atlas') }),
  ])
  const setupCalls = spy.calls.length
  const ends: number[] = []
  for (let i = 0; i < FRAMES_60; i++) {
    engine.seek(i * 1.7)
    scene.draw()
    ends.push(spy.calls.length)
  }
  const lines = spy.render()
  const frames = ends.map((end, i) => lines.slice(i === 0 ? setupCalls : ends[i - 1]!, end))
  return { setup: lines.slice(0, setupCalls).sort(), frames, draws: spy.draws }
}

describe('the GL call log of 60 frames', () => {
  const now = record60()
  const logOf = () => ({ setup: now.setup, first: now.frames[0]!, frames: now.frames.map(sha) })
  if (process.env.GL_GOLDEN_BLESS) writeFileSync(GOLDEN_60, JSON.stringify(logOf(), null, 1) + '\n')

  it('draws every layer, and the camera moves', () => {
    const programs = new Set(now.draws.map(({ program }) => program))
    for (const layer of ['road', 'field-atlas', 'sky', 'scenery', 'text']) {
      expect([...programs].some((program) => program.includes(layer))).toBe(true, layer)
    }
    const cameras = new Set(
      now.frames.map((frame) => frame.find((line) => line.includes('u_camPos'))),
    )
    expect(cameras.size).toBeGreaterThan(30)
  })

  it('equals the log of the base commit', () => {
    const golden = JSON.parse(readFileSync(GOLDEN_60, 'utf8')) as ReturnType<typeof logOf>
    expect(now.setup).toEqual(golden.setup)
    expect(now.frames[0]).toEqual(golden.first)
    const changed = now.frames.map(sha).findIndex((digest, i) => digest !== golden.frames[i])
    expect(changed).toBe(-1) // the first frame whose calls differ
  })
})

// ENGINE_FOUNDATIONS §15: backface culling is deliberately absent — a card's back is a legal view, and
// the text row's right vector assumes it (no facing flip). So no pass may turn CULL_FACE on (GL
// constant 0x0BE2 = 2884) or name a cull face. The recording spy hears every call of the setup and of
// one frame, for the unlit six-pass scene and for a lit one — the glow pass rides lighting().
it('no_pass_enables_back_face_culling', () => {
  const lit = (canvas: HTMLCanvasElement) => {
    // lanes ⇒ the road section: every layer of the list is declared.
    const engine = makeFakeEngine(FIELD_MAX_BYTES, SCENERY_MAX_BYTES, TEXT_MAX_BYTES, true, true, 2) as never
    const scene = createScene(canvas, engine, [...everyLayer(), lighting()])
    return () => scene.draw()
  }
  for (const calls of [record(composed(everyLayer())), record(lit)]) {
    for (const half of [calls.setup, calls.frame]) {
      expect(half.length).toBeGreaterThan(0) // the scan has a subject
      for (const line of half) {
        expect(line.startsWith('cullFace('), line).toBe(false)
        expect(line, line).not.toBe('enable(2884)')
      }
    }
  }
})
