// The URL atlas (lib-package, decision 6): a layer's `atlas` may be a URL. The library fetches it,
// decodes it with the texture contract's options — no premultiplication, no colour-space conversion
// (Foundations §12: the sheet is not premultiplied and its texels must reach the GPU as authored) —
// and uploads it when it arrives; the pass draws nothing until then. A failed fetch or decode
// rejects `scene.ready` with SCENE_ATLAS, naming the URL. `fetch` and `createImageBitmap` are
// stubbed: the network and the browser's decoder are not this test's subject.
import { afterEach, describe, expect, it } from 'bun:test'
import { type Layer, MovebyError, backdrop, createScene, road, scenery } from '@repo/engine-binding/scene'
import { SCENERY_MAX_BYTES, makeFakeEngine } from './fake-engine.mts'
import { makeRecordingGl } from './recording-gl.mts'

const realFetch = globalThis.fetch
const realCreateImageBitmap = globalThis.createImageBitmap

afterEach(() => {
  globalThis.fetch = realFetch
  globalThis.createImageBitmap = realCreateImageBitmap
})

/// A response stand-in, as far as `decodeAtlas` reads it.
interface FakeResponse {
  ok: boolean
  status: number
  statusText: string
  blob(): Promise<unknown>
}

/// One decode call: the blob the page's fetch gave, and the options the decode took.
interface DecodeCall {
  readonly blob: unknown
  readonly options: { premultiplyAlpha?: string; colorSpaceConversion?: string }
}

/// Stub the fetch and the decode. A `decode` that throws stands for a broken image.
function stubNetwork(fetch: () => Promise<FakeResponse>, decode: (blob: unknown, options: DecodeCall["options"]) => Promise<unknown>): { fetches: number; decodes: DecodeCall[] } {
  const state = { fetches: 0, decodes: [] as DecodeCall[] }
  globalThis.fetch = (async () => {
    state.fetches += 1
    return fetch()
  }) as typeof fetch
  globalThis.createImageBitmap = (async (blob: unknown, options: DecodeCall["options"]) => {
    state.decodes.push({ blob, options })
    return decode(blob, options)
  }) as typeof createImageBitmap
  return state
}

function makeScene(layers: Layer[]) {
  const canvas = { width: 800, height: 600, clientWidth: 800, clientHeight: 600 } as Record<string, unknown>
  const spy = makeRecordingGl(canvas)
  canvas.getContext = () => spy.gl
  const engine = makeFakeEngine(0, SCENERY_MAX_BYTES, 0)
  return { canvas: canvas as unknown as HTMLCanvasElement, spy, scene: createScene(canvas as unknown as HTMLCanvasElement, engine as never, layers) }
}

const URL_ATLAS = 'http://127.0.0.1:9999/sprites.png'

describe('a URL atlas', () => {
  it('resolves ready, decodes with the texture contract, and uploads when it arrives', async () => {
    const blob = { blob: 'the sheet bytes' }
    const bitmap = { imageName: 'decoded-sheet', width: 128, height: 128 }
    const state = stubNetwork(
      () => ({ ok: true, status: 200, statusText: 'OK', blob: async () => blob }),
      async () => bitmap,
    )
    const { spy, scene } = makeScene([backdrop(), road(), scenery({ atlas: URL_ATLAS })])

    // Before the sheet: the frame draws (the pass waits for its texture), nothing uploads.
    scene.draw()
    expect(spy.calls.filter((call) => call.name === 'texImage2D')).toEqual([])

    await scene.ready
    expect(state.fetches).toBe(1)
    expect(state.decodes).toEqual([{ blob, options: { premultiplyAlpha: 'none', colorSpaceConversion: 'none' } }])
    expect(spy.render().some((line) => line.includes('texImage2D') && line.includes('decoded-sheet'))).toBe(true)
  })

  it('rejects ready with SCENE_ATLAS when the fetch fails', async () => {
    stubNetwork(
      () => ({ ok: false, status: 404, statusText: 'Not Found', blob: async () => ({}) }),
      async () => ({ imageName: 'never', width: 1, height: 1 }),
    )
    const { scene } = makeScene([backdrop(), road(), scenery({ atlas: URL_ATLAS })])
    const rejection = await scene.ready.then(
      () => undefined,
      (error) => error,
    )
    expect(rejection).toBeInstanceOf(MovebyError)
    expect((rejection as MovebyError).code).toBe('SCENE_ATLAS')
    expect((rejection as Error).message).toContain(URL_ATLAS)
    expect((rejection as Error).message).toContain('404')
  })

  it('rejects ready with SCENE_ATLAS when the decode fails', async () => {
    const blob = { blob: 'not an image' }
    stubNetwork(
      () => ({ ok: true, status: 200, statusText: 'OK', blob: async () => blob }),
      () => Promise.reject(new Error('the source could not be decoded')),
    )
    const { scene } = makeScene([backdrop(), road(), scenery({ atlas: URL_ATLAS })])
    const rejection = await scene.ready.then(
      () => undefined,
      (error) => error,
    )
    expect(rejection).toBeInstanceOf(MovebyError)
    expect((rejection as MovebyError).code).toBe('SCENE_ATLAS')
    expect((rejection as Error).message).toContain('could not be decoded')
  })
})
