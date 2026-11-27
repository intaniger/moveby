// The GL golden (lib-layer-composer): every GL call that a scene with EVERY layer makes, recorded from the
// renderer as it was before the layer composer existed. Rewrite it ("bless") only when an RFC changes the
// calls by design: GL_GOLDEN_BLESS=1 bun test scene-gl
//
//   setup  every call before the first frame, SORTED: what is set up, not the order it is set up in
//   frame  every call of one frame, in order
import { readFileSync, writeFileSync } from 'node:fs'
import { afterEach, describe, expect, it } from 'bun:test'
import { SceneRenderer } from '@repo/engine-binding/webgl'
import { FieldPass, RoadPass, SceneryPass, SkyPass, TextPass } from '../src/passes'
import { FIELD_MAX_BYTES, SCENERY_MAX_BYTES, TEXT_MAX_BYTES, makeFakeEngine } from './fake-engine.mts'
import { image, makeRecordingGl } from './recording-gl.mts'

const GOLDEN = new URL('./fixtures/scene-gl-calls.golden.json', import.meta.url)

function makeCanvas() {
  // The sizes already match, so a frame does not resize.
  const canvas = { width: 800, height: 600, clientWidth: 800, clientHeight: 600 } as Record<string, unknown>
  const spy = makeRecordingGl(canvas)
  canvas.getContext = () => spy.gl
  return { canvas: canvas as unknown as HTMLCanvasElement, spy }
}

/// A scene with every layer, its images registered, ready to draw one frame.
function fullScene() {
  const { canvas, spy } = makeCanvas()
  const engine = makeFakeEngine(FIELD_MAX_BYTES, SCENERY_MAX_BYTES, TEXT_MAX_BYTES) as never
  const renderer = new SceneRenderer(canvas, engine)
  renderer.setFieldTexture(0, image('field-tile-0'))
  renderer.setFieldAtlas(image('field-atlas'))
  renderer.setSceneryAtlas(image('scenery-atlas'))
  renderer.setTextAtlas(image('text-atlas'))
  return { spy, draw: () => renderer.render(1000) }
}

function record() {
  const { spy, draw } = fullScene()
  const setupCalls = spy.calls.length
  draw()
  const lines = spy.render()
  return { setup: lines.slice(0, setupCalls).sort(), frame: lines.slice(setupCalls) }
}

describe('GL golden: every layer', () => {
  it('sets up and draws one frame with exactly the recorded calls', () => {
    const now = record()
    if (process.env.GL_GOLDEN_BLESS) writeFileSync(GOLDEN, JSON.stringify(now, null, 1) + '\n')
    expect(now).toEqual(JSON.parse(readFileSync(GOLDEN, 'utf8')))
  })
})

/// Wrap each pass's draw so the enabled attribute arrays are read right after it.
const PASSES = { road: RoadPass, field: FieldPass, sky: SkyPass, scenery: SceneryPass, text: TextPass }
const originals = Object.values(PASSES).map((pass) => [pass, pass.prototype.draw] as const)
afterEach(() => {
  for (const [pass, draw] of originals) pass.prototype.draw = draw as never
})

function enabledAfterEachPass(): Record<string, number[]> {
  const { spy, draw } = fullScene()
  const after: Record<string, number[]> = {}
  for (const [kind, pass] of Object.entries(PASSES)) {
    const prototype = pass.prototype as unknown as { draw: (...args: unknown[]) => void }
    const original = prototype.draw
    prototype.draw = function (this: unknown, ...args: unknown[]) {
      original.apply(this, args)
      after[kind] = [...spy.enabledArrays].sort((a, b) => a - b)
    }
  }
  draw()
  return after
}

describe('attribute arrays after each pass', () => {
  // A FACT about the renderer as copied: no pass disables an array, so the road's eight stay enabled
  // through every later pass, whichever of them it uses itself.
  it('are all still enabled', () => {
    const road = [0, 1, 2, 3, 4, 5, 6, 7]
    expect(enabledAfterEachPass()).toEqual({ road, field: road, sky: road, scenery: road, text: road })
  })
})
