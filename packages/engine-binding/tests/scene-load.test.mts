// The scene module at the corpus's size, against the real engine (scene-wasm-handoff Phase 5). The
// generated scene of 193 objects and 82 labels loads, and its values at three positions equal the
// language's own, bit for bit. The scene at the deepest call chain `toWasm` accepts loads and draws
// here, on JavaScriptCore — bun's engine, and Safari's, of which the language warns that a frame can
// trap. The browsers themselves are measured by `scene-page/measure.ts`.
import { describe, expect, it } from 'bun:test'
import { createScene, scenery, text } from '@repo/engine-binding/scene'
import { asset, checkScene, readHostTable } from '@repo/engine-binding/scene-module'
import { FIXTURES, expectedStage, file, fixtureFile, load } from './scene-fixtures.mts'
import { image, makeRecordingGl } from './recording-gl.mts'

/// The corpus scene's looks: 24, one cell each on the 8×8 atlas, in the order the scene numbers them.
const LOOKS = Array.from({ length: 24 }, (_, i) =>
  asset(`a${i}`, { cell: i, width: 2 + (i % 5), height: 3 + (i % 4) }))

const POSITIONS = [0, 27.5, 45]

describe('the corpus size', () => {
  it('loads: 193 objects, 82 labels and 24 looks, a block of 2 + 48 + 193 × 9 + 82 × 9 slots', async () => {
    const track = await load('corpus', { assets: LOOKS })
    expect(Array.from(track.engine.layers())).toEqual([1, 4, 5])
    expect(track.engine.value_view().length).toBe(2 + 48 + 193 * 9 + 82 * 9)
    const plan = checkScene(readHostTable(file(FIXTURES.corpus!.host)))
    expect(plan.objects).toHaveLength(193)
    expect(plan.labels).toHaveLength(82)
    expect(plan.assets).toHaveLength(24)
    // Every slot is fed by a leaf, but the looks' 48 size slots.
    expect(Array.from(plan.map).filter((leaf) => leaf < 0)).toHaveLength(48)
  })

  it("its values at position 0, 27.5 and 45 equal the language's, bit for bit", async () => {
    const fixture = FIXTURES.corpus!
    const table = readHostTable(file(fixture.host))
    const plan = checkScene(table)
    // The language's values, as f32 bits: frame after frame, each in leaf order.
    const values = new Float32Array(fixtureFile(fixture.valuesFile!).buffer)
    expect(values.length).toBe(fixture.frames!.length * table.leaves.length)

    const track = await load('corpus', { assets: LOOKS })
    fixture.frames!.forEach((frame, f) => {
      expect(frame.dynamic.position).toBe(POSITIONS[f])
      track.draw(frame.dynamic)
      const block = track.engine.value_view()
      expectedStage(plan, values.subarray(f * table.leaves.length, (f + 1) * table.leaves.length), LOOKS)
        .forEach((expected, slot) => {
          expect(Object.is(block[slot], expected)).toBe(true, `position ${POSITIONS[f]}, slot ${slot}`)
        })
    })
  })

  it('its images reach the scenery pass: the browser measurement times a frame that draws them', async () => {
    const track = await load('corpus', { assets: LOOKS })
    const spy = makeRecordingGl({ width: 800, height: 600, clientWidth: 800, clientHeight: 600 })
    const canvas = { getContext: () => spy.gl } as unknown as HTMLCanvasElement
    // The measurement page's layers: `scenery()` and `text()` alone.
    const scene = createScene(canvas, track, [scenery({ atlas: image('scenery') }), text({ atlas: image('text') })])
    scene.draw(FIXTURES.corpus!.frames![0]!.dynamic)
    // At position 0 the first object stands 20 m ahead of the eye: x, y and z of o0, after the camera's
    // 2 slots and the 24 looks' 48.
    expect(Array.from(track.engine.value_view().subarray(50, 53))).toEqual([-4, 0, 20])
    expect(spy.draws.filter(({ program }) => program.includes('scenery'))).toHaveLength(1)
  })

  it('draws two thousand frames of it one after another, with no fault', async () => {
    const track = await load('corpus', { assets: LOOKS })
    for (let i = 0; i < 2000; i++) track.draw({ position: (i * 1.7) % 1900, time: i / 60 })
    expect(track.engine.position()).toBeCloseTo((1999 * 1.7) % 1900, 3)
  })
})

describe('the deepest call chain toWasm accepts', () => {
  it('is deep, and loads and draws on JavaScriptCore with no trap', async () => {
    const fixture = FIXTURES.deep!
    const chain = fixture.chain!
    expect(chain).toBeGreaterThan(1000)
    const track = await load('deep')
    for (let position = 0; position < 200; position++) track.draw({ position })
    // The value at the chain's end: `f<chain>(position) * 0.001`, and each link adds one.
    expect(track.engine.value_view()[4]!).toBeCloseTo((chain + 199) * 0.001, 5)
  })
})
