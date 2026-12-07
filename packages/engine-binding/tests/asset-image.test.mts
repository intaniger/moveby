// The write of a page image into an asset's cell block (asset-image.md): `scene.setAssetImage` makes
// exactly three GL calls — unit 0 active, the sheet bound there, `texSubImage2D` into the block the
// ENGINE names — and refuses every bad case before any of them. The fake engine pins the calls and
// the refusals; the real engine pins the rectangle's provenance: the write lands where the track's
// own grid says, or not at all.
import { afterEach, describe, expect, it } from 'bun:test'
import { readFileSync } from 'node:fs'
import { MovebyError, createScene, road, scenery, text, type Layer } from '@repo/engine-binding/scene'
import { Track, asset, loadTrack } from '@repo/engine-binding/scene-module'
import { Engine, Rows, encode_config_bytes } from '@repo/wasm-engine'
import { SCENERY_MAX_BYTES, makeFakeEngine } from './fake-engine.mts'
import { image, makeRecordingGl } from './recording-gl.mts'
import { FIXTURES, TREE, moduleOf } from './scene-fixtures.mts'

/// A scene over a fake engine, with the layers given. The canvas carries a recording GL, so every
/// call the library makes is one line in `spy.render()`.
function makeScene(layers: Layer[]): { spy: ReturnType<typeof makeRecordingGl>; scene: ReturnType<typeof createScene> } {
  const spy = makeRecordingGl({ width: 800, height: 600, clientWidth: 800, clientHeight: 600 })
  const canvas = { getContext: () => spy.gl } as unknown as HTMLCanvasElement
  return { spy, scene: createScene(canvas, fakeTrack(makeFakeEngine(0, SCENERY_MAX_BYTES, 0), ['drawing']), layers) }
}

/// A track the scene can name assets in, over a fake engine. The load's checks are not this test's
/// subject, so the constructor gets the smallest table and plan that name `assets` — the same shape
/// `loadTrack` builds, with no dynamic input and no row of its own.
function fakeTrack(engine: Engine, assets: readonly string[]): Track {
  return new Track(
    engine,
    {
      $memory: new WebAssembly.Memory({ initial: 1 }),
      $init: () => {},
      $fill: () => {},
      $reset: () => {},
    },
    { version: 2, dynamic: [], using: [], outOffset: 0, leaves: [], objects: [] },
    { dynamic: [], using: [], assets, objects: [], labels: [], map: new Int32Array(0) },
    [],
    new Float32Array(0),
  )
}

/// A stand-in image of any size: `pixelSize` reads its width and height, and the spy names it by
/// its `imageName`.
function standIn(name: string, width: number, height: number): TexImageSource {
  return { imageName: name, width, height } as unknown as TexImageSource
}

/// The fault of a call that must fail, as a `MovebyError`.
function faultOf(call: () => unknown): MovebyError {
  try {
    call()
  } catch (error) {
    expect(error).toBeInstanceOf(MovebyError)
    return error as MovebyError
  }
  throw new Error('the call passed where it must fail')
}

/// The guide track the real-engine tests load: the fixture's recipe, with the grid the RFC's gate
/// names — 8 × 8 cells of 16 px, a sheet of 128 × 128. (The committed fixture's own grid describes
/// a 16 px sheet; the gate's "through a sheet of 128 × 128" needs the sheet its grid describes.)
const GUIDE_TRACK_128 = encode_config_bytes({
  polyline: readFileSync(
    new URL('../../wasm-engine/tests/fixtures/polyline.txt', import.meta.url),
    'utf8',
  ).trim(),
  scenery: { atlas: { cols: 8, rows: 8, pxWidth: 128, pxHeight: 128 }, sprites: [], objects: [] },
  text: {
    font: JSON.parse(
      readFileSync(
        new URL('../../wasm-engine/tests/fixtures/minecraft_glyph_table.json', import.meta.url),
        'utf8',
      ),
    ),
    labels: [],
  },
})

describe('the write into an asset block', () => {
  it('writes the image into the block of the asset, on the sheet the pass holds', () => {
    const { spy, scene } = makeScene([road(), scenery({ atlas: standIn('scenery-atlas', 2048, 2048) })])
    const handwriting = standIn('handwriting', 512, 256) // the block's own size
    const before = spy.calls.length

    scene.setAssetImage('drawing', handwriting)

    expect(spy.render().slice(before)).toEqual([
      'activeTexture(33984)',
      'bindTexture(3553, texture<scenery-atlas>)',
      'texSubImage2D(3553, 0, 256, 256, 6408, 5121, handwriting)',
    ])
  })

  it('makes no other GL call', () => {
    const { spy, scene } = makeScene([road(), scenery({ atlas: standIn('scenery-atlas', 2048, 2048) })])
    const before = spy.calls.length

    scene.setAssetImage('drawing', standIn('handwriting', 512, 256))

    const lines = spy.render().slice(before)
    expect(
      lines.filter((line) => /texImage2D|texParameteri|pixelStorei|drawElements/.test(line)),
    ).toEqual([])
  })

  it('an image of the block\u2019s own size is the source GL receives', () => {
    const { spy, scene } = makeScene([road(), scenery({ atlas: standIn('scenery-atlas', 2048, 2048) })])
    const handwriting = standIn('handwriting', 512, 256)

    scene.setAssetImage('drawing', handwriting)

    const write = spy.calls.find((call) => call.name === 'texSubImage2D')
    expect(write?.args[6]).toBe(handwriting)
  })

  it('an image of another size reaches GL through a canvas of the block\u2019s size', () => {
    const { spy, scene } = makeScene([road(), scenery({ atlas: standIn('scenery-atlas', 2048, 2048) })])
    const drawing = standIn('drawing-pad', 600, 400)
    const drawCalls: unknown[][] = []
    const fakeContext = {
      imageSmoothingQuality: '',
      drawImage: (...args: unknown[]) => drawCalls.push(args),
    }
    const fakeCanvas = Object.assign(
      { imageName: 'scaled', width: 0, height: 0 },
      {
        getContext: (kind: string) => (kind === '2d' ? fakeContext : null),
      },
    )
    const realDocument = globalThis.document
    globalThis.document = {
      createElement: (tag: string) => (tag === 'canvas' ? (fakeCanvas as unknown as HTMLCanvasElement) : realDocument?.createElement(tag)),
    } as unknown as typeof document

    try {
      scene.setAssetImage('drawing', drawing)
    } finally {
      globalThis.document = realDocument
    }

    expect(drawCalls).toEqual([[drawing, 0, 0, 512, 256]])
    expect(fakeContext.imageSmoothingQuality).toBe('high')
    const write = spy.calls.find((call) => call.name === 'texSubImage2D')
    expect(write?.args[6]).toBe(fakeCanvas)
  })

  it('an ImageData of another size than the block is refused. One of the block\u2019s size is written as it is.', () => {
    const { spy, scene } = makeScene([road(), scenery({ atlas: standIn('scenery-atlas', 2048, 2048) })])
    const wrong = {
      imageName: 'pad-data',
      data: new Uint8ClampedArray(4),
      width: 600,
      height: 400,
    } as unknown as TexImageSource
    const fault = faultOf(() => scene.setAssetImage('drawing', wrong))
    expect(fault.code).toBe('SCENE_ASSET_IMAGE')
    expect(fault.message).toContain('ImageData 600 × 400')
    expect(fault.message).toContain('the block is 512 × 256')
    const before = spy.calls.length

    const right = {
      imageName: 'pad-data',
      data: new Uint8ClampedArray(512 * 256 * 4),
      width: 512,
      height: 256,
    } as unknown as TexImageSource
    scene.setAssetImage('drawing', right)

    expect(spy.render().slice(before)).toEqual([
      'activeTexture(33984)',
      'bindTexture(3553, texture<scenery-atlas>)',
      'texSubImage2D(3553, 0, 256, 256, 6408, 5121, pad-data)',
    ])
  })

  it('a frame after the write makes the calls of a frame before it', () => {
    const { spy, scene } = makeScene([road(), scenery({ atlas: standIn('scenery-atlas', 2048, 2048) })])

    const at = spy.calls.length
    scene.draw()
    const first = spy.render().slice(at)

    scene.setAssetImage('drawing', standIn('handwriting', 512, 256))
    const after = spy.calls.length

    scene.draw()
    expect(spy.render().slice(after)).toEqual(first)
  })

  it('refuses before any GL call, each with SCENE_ASSET_IMAGE and its case', () => {
    // A scene over an engine alone: no scene module, so no name has a table to be found in.
    {
      const spy = makeRecordingGl({ width: 800, height: 600, clientWidth: 800, clientHeight: 600 })
      const canvas = { getContext: () => spy.gl } as unknown as HTMLCanvasElement
      const engineScene = createScene(canvas, makeFakeEngine(0, SCENERY_MAX_BYTES, 0) as never, [
        road(),
        scenery({ atlas: standIn('scenery-atlas', 2048, 2048) }),
      ])
      const before = spy.calls.length
      const fault = faultOf(() => engineScene.setAssetImage('drawing', standIn('pad', 512, 256)))
      expect(fault.code).toBe('SCENE_ASSET_IMAGE')
      expect(fault.message).toContain('the scene draws an engine the page moves itself')
      expect(spy.calls.length).toBe(before)
    }
    // An unknown name.
    {
      const { spy, scene } = makeScene([road(), scenery({ atlas: standIn('scenery-atlas', 2048, 2048) })])
      const before = spy.calls.length
      const fault = faultOf(() => scene.setAssetImage('sketch', standIn('pad', 512, 256)))
      expect(fault.code).toBe('SCENE_ASSET_IMAGE')
      expect(fault.message).toContain('no asset named sketch')
      expect(spy.calls.length).toBe(before)
    }
    // A URL sheet before it arrives: the fetch never settles, so the pass holds no texture.
    {
      const realFetch = globalThis.fetch
      globalThis.fetch = (() => new Promise<void>(() => {})) as unknown as typeof fetch
      try {
        const spy = makeRecordingGl({ width: 800, height: 600, clientWidth: 800, clientHeight: 600 })
        const canvas = { getContext: () => spy.gl } as unknown as HTMLCanvasElement
        const scene = createScene(canvas, fakeTrack(makeFakeEngine(0, SCENERY_MAX_BYTES, 0), ['drawing']), [
          road(),
          scenery({ atlas: 'http://127.0.0.1:9999/sprites.png' }),
        ])
        const before = spy.calls.length
        const fault = faultOf(() => scene.setAssetImage('drawing', standIn('pad', 512, 256)))
        expect(fault.code).toBe('SCENE_ASSET_IMAGE')
        expect(fault.message).toContain('the sheet has not arrived yet')
        expect(spy.calls.length).toBe(before)
      } finally {
        globalThis.fetch = realFetch
      }
    }
    // An image of 0 × 0.
    {
      const { spy, scene } = makeScene([road(), scenery({ atlas: standIn('scenery-atlas', 2048, 2048) })])
      const before = spy.calls.length
      const fault = faultOf(() => scene.setAssetImage('drawing', standIn('empty', 0, 0)))
      expect(fault.code).toBe('SCENE_ASSET_IMAGE')
      expect(fault.message).toContain('the image is 0 × 0')
      expect(spy.calls.length).toBe(before)
    }
    // An ImageData of another size than the block.
    {
      const { spy, scene } = makeScene([road(), scenery({ atlas: standIn('scenery-atlas', 2048, 2048) })])
      const before = spy.calls.length
      const wrong = {
        data: new Uint8ClampedArray(4),
        width: 600,
        height: 400,
      } as unknown as TexImageSource
      const fault = faultOf(() => scene.setAssetImage('drawing', wrong))
      expect(fault.code).toBe('SCENE_ASSET_IMAGE')
      expect(fault.message).toContain('ImageData 600 × 400')
      expect(spy.calls.length).toBe(before)
    }
    // A sheet of another pixel size than its grid: the message names both sizes.
    {
      const { spy, scene } = makeScene([road(), scenery({ atlas: standIn('scenery-atlas', 128, 128) })])
      const before = spy.calls.length
      const fault = faultOf(() => scene.setAssetImage('drawing', standIn('pad', 512, 256)))
      expect(fault.code).toBe('SCENE_ASSET_IMAGE')
      expect(fault.message).toContain('the sheet is 128 × 128 texels')
      expect(fault.message).toContain('the grid describes 2048 × 2048')
      expect(spy.calls.length).toBe(before)
    }
  })
})

describe('the rectangle the real engine names', () => {
  it('the rectangle comes from the engine', async () => {
    const track = await loadTrack(GUIDE_TRACK_128, moduleOf(FIXTURES.guide!), { assets: [TREE] })
    const { spy, scene } = realScene(track, standIn('scenery-atlas', 128, 128))
    const before = spy.calls.length

    scene.setAssetImage('tree', standIn('pad', 16, 16)) // the block's own size: one 16-px cell

    expect(spy.render().slice(before)).toEqual([
      'activeTexture(33984)',
      'bindTexture(3553, texture<scenery-atlas>)',
      'texSubImage2D(3553, 0, 0, 0, 6408, 5121, pad)',
    ])

    // The same tree, a sheet of another size than its grid: refused.
    const { spy: spy256, scene: scene256 } = realScene(track, standIn('scenery-atlas', 256, 256))
    const fault = faultOf(() => scene256.setAssetImage('tree', standIn('pad', 16, 16)))
    expect(fault.code).toBe('SCENE_ASSET_IMAGE')
    expect(fault.message).toContain('the sheet is 256 × 256 texels')
    expect(fault.message).toContain('the grid describes 128 × 128')
    expect(spy256.render().some((line) => line.startsWith('texSubImage2D'))).toBe(false)
  })

  it('the rectangle of every block that fits the grid lies inside the sheet', () => {
    const rows = new Rows()
    let count = 0
    for (let cell = 0; cell < 64; cell++) {
      for (const [cols, spanRows] of [[1, 1], [2, 1], [1, 2], [2, 2]]) {
        if (cell % 8 + cols <= 8 && Math.floor(cell / 8) + spanRows <= 8) {
          rows.asset(cell, cols, spanRows)
          count++
        }
      }
    }
    const engine = Engine.from_config_bytes_with_rows(GUIDE_TRACK_128, rows, null)
    for (let index = 0; index < count; index++) {
      const rect = engine.asset_cell_rect(index)
      expect(rect.length).toBe(6)
      expect(rect[0]! + rect[2]!).toBeLessThanOrEqual(128)
      expect(rect[1]! + rect[3]!).toBeLessThanOrEqual(128)
    }
    expect(engine.asset_cell_rect(count).length).toBe(0)
  })
})

/// A scene over a real track, under a recording GL, with the layers the guide track declares.
function realScene(track: Track, atlas: TexImageSource): {
  spy: ReturnType<typeof makeRecordingGl>
  scene: ReturnType<typeof createScene>
} {
  const spy = makeRecordingGl({ width: 800, height: 600, clientWidth: 800, clientHeight: 600 })
  const canvas = { getContext: () => spy.gl } as unknown as HTMLCanvasElement
  const layers: Layer[] = [road(), scenery({ atlas }), text({ atlas: image('text-atlas') })]
  return { spy, scene: createScene(canvas, track, layers) }
}
