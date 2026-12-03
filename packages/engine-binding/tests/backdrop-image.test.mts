// The placement of the sky image of backdrop(): pure math, so it is pinned with numbers. The last test
// reads the real engine, for the bound of the parallax that the placement relies on (it needs the gate
// build: `bun run --cwd packages/wasm-engine build:stable`).
import { describe, expect, it } from 'bun:test'
import { Engine } from '@repo/wasm-engine'
import { encodeTrack } from '../../moveby-build/src/encode'
import { readRoad } from '../../moveby-build/src/road'
import { skyImageRect } from '../src/passes/backdrop'

/// [left, bottom, right, top] in NDC, close to the numbers given.
function expectRect(rect: Float32Array, expected: [number, number, number, number]) {
  expected.forEach((value, part) => expect(rect[part]).toBeCloseTo(value))
}

describe('skyImageRect', () => {
  it('skyImageRect stands the image on the horizon at its share of the height', () => {
    // A 1000 × 600 canvas, the horizon at row 300, a 2000 × 500 image with a share of 0.4: 960 × 240 px.
    expectRect(skyImageRect(300, 1000, 600, 2000, 500, 0.4, 0), [-0.96, 0, 0.96, 0.8])
    // The bottom edge follows the horizon row, and the size does not change.
    expectRect(skyImageRect(150, 1000, 600, 2000, 500, 0.4, 0), [-0.96, -0.5, 0.96, 0.3])
  })

  it('an image 1.25 canvases wide leaves no column uncovered at the largest parallax', () => {
    // A 2600 × 600 image at half of a 600 px canvas is drawn 1300 px wide on 1000 px: a little more
    // than the 1250 px that a parallax of 0.25 needs, so rounding does not decide.
    for (const parallax of [0.25, -0.25]) {
      const [left, , right] = skyImageRect(300, 1000, 600, 2600, 600, 0.5, parallax)
      expect(left).toBeLessThanOrEqual(-1)
      expect(right).toBeGreaterThanOrEqual(1)
    }
  })

  it('a narrower image keeps its aspect and shows its edge', () => {
    // 2000 × 500 is drawn 1200 × 300 px. A parallax of +0.25 moves it right: 25 px of colour at the left.
    expectRect(skyImageRect(300, 1000, 600, 2000, 500, 0.5, 0.25), [-0.95, 0, 1.45, 1])
  })
})

describe('the parallax', () => {
  it("the engine's parallax stays within the margin", () => {
    // 90 degrees to the right: the heading reaches the largest value of the sine the parallax is made of.
    const road = readRoad({ version: 1, route: { segments: [{ length: 100 }, { length: 100, turn: 90 }, { length: 200 }] } })
    const engine = Engine.from_config_bytes(encodeTrack(road, {}))
    const seen: number[] = []
    for (let s = 0; s <= 400; s += 1) {
      engine.seek(s)
      seen.push(engine.sky_parallax())
    }
    // 0.25 is the margin the placement and the docs name (an image 1.25 canvases wide shows no edge).
    expect(Math.max(...seen.map(Math.abs))).toBeLessThanOrEqual(0.25)
    // The control: this road drives the parallax to that margin, and a right turn gives a negative value.
    expect(Math.min(...seen)).toBeLessThan(-0.249)
  })
})
