// The GL golden (lib-layer-composer): every GL call that a scene with EVERY layer makes, recorded from the
// renderer as it was before the layer composer existed. Rewrite it ("bless") only when an RFC changes the
// calls by design: GL_GOLDEN_BLESS=1 bun test scene-gl
//
//   setup  every call before the first frame, SORTED: what is set up, not the order it is set up in
//   frame  every call of one frame, in order
//
// The file is as phase 1 recorded it. Since phase 3 each pass also turns its attribute arrays off, so
// those calls are taken out before the comparison: they are the only calls allowed to differ.
import { readFileSync, writeFileSync } from 'node:fs'
import { afterEach, describe, expect, it } from 'bun:test'
import {
  type Layer, MovebyError, backdrop, createScene, field, road, scenery, sky, text,
} from '@repo/engine-binding/scene'
import { SceneRenderer } from '@repo/engine-binding/webgl'
import { FieldPass, RoadPass, SceneryPass, SkyPass, TextPass } from '../src/passes'
import { FIELD_MAX_BYTES, SCENERY_MAX_BYTES, TEXT_MAX_BYTES, makeFakeEngine } from './fake-engine.mts'
import { image, makeRecordingGl } from './recording-gl.mts'

const GOLDEN = new URL('./fixtures/scene-gl-calls.golden.json', import.meta.url)

function makeCanvas() {
  // The sizes already match, so a frame does not resize.
  const canvas = { width: 800, height: 600, clientWidth: 800, clientHeight: 600 } as Record<string, unknown>
  const spy = makeRecordingGl(canvas)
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

/// Today's renderer with every image registered: what the golden was recorded from.
function copiedRenderer(canvas: HTMLCanvasElement): () => void {
  const renderer = new SceneRenderer(canvas, engineWithEverything())
  renderer.setFieldTexture(0, image('field-tile-0'))
  renderer.setFieldAtlas(image('field-atlas'))
  renderer.setSceneryAtlas(image('scenery-atlas'))
  renderer.setTextAtlas(image('text-atlas'))
  return () => renderer.render(1000)
}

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

describe('GL golden: every layer', () => {
  it('the renderer as copied sets up and draws one frame with the recorded calls', () => {
    const now = record(copiedRenderer)
    if (process.env.GL_GOLDEN_BLESS) writeFileSync(GOLDEN, JSON.stringify(now, null, 1) + '\n')
    expect(withoutDisables(now)).toEqual(golden())
  })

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
