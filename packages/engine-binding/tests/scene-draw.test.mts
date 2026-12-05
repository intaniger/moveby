// The scene module's load and frame against the REAL engine, in bun (scene-wasm-handoff Phase 4).
//
// The scenes are the committed fixtures: the language's compiler built them, and each frame comes with
// the language's own value of every leaf (the oracle). A frame the library gathers must equal that
// value, bit for bit. The engine is the gate build: run `bun run --cwd packages/wasm-engine
// build:stable` once. bunfig.toml preloads the plugin through which bun loads it.
import { describe, expect, it } from 'bun:test'
import { Engine } from '@repo/wasm-engine'
import { encode_track_bytes } from '@repo/wasm-engine/tooling'
import * as engineGlue from '../../wasm-engine/dist/wasm_engine_bg.js'
import * as engineWasm from '../../wasm-engine/dist/wasm_engine_bg.wasm'
import { type Layer, ERROR_MESSAGES, createScene, road, scenery, text } from '@repo/engine-binding/scene'
import {
  type Asset, type LoadInputs, type Track, asset, checkScene, loadTrack, readHostTable,
} from '@repo/engine-binding/scene-module'
import {
  FIXTURES, SCENE_TRACK, TREE, cameraOf, expectedStage, faultAsync, faultOf, file, load, moduleOf,
} from './scene-fixtures.mts'
import { image, makeRecordingGl } from './recording-gl.mts'

/// A WebAssembly module with no code and one custom section, `moveby.host`, holding `host`: a host
/// table in a module that exports nothing.
function moduleWith(host: Uint8Array): Uint8Array<ArrayBuffer> {
  const name = new TextEncoder().encode('moveby.host')
  const payload = [name.length, ...name, ...host]
  // The section's length is an unsigned LEB128 (one or two bytes at this size).
  const length = payload.length < 128 ? [payload.length] : [(payload.length & 0x7f) | 0x80, payload.length >> 7]
  return new Uint8Array([0x00, 0x61, 0x73, 0x6d, 1, 0, 0, 0, 0, ...length, ...payload])
}

/// Where `needle`'s bytes start inside `haystack`, or −1.
function indexOfBytes(haystack: Uint8Array, needle: Uint8Array): number {
  outer: for (let at = 0; at + needle.length <= haystack.length; at++) {
    for (let i = 0; i < needle.length; i++) {
      if (haystack[at + i] !== needle[i]) continue outer
    }
    return at
  }
  return -1
}

/// Draw every frame of a fixture in order and expect each frame's staging block to be the language's,
/// slot for slot. The draw is the track's own, or a composed scene's when a test passes one.
function expectLanguageValues(
  track: Track,
  name: string,
  records: readonly Asset[] = [TREE],
  draw: (dynamic: object) => void = (dynamic) => track.draw(dynamic),
): void {
  const fixture = FIXTURES[name]!
  const plan = checkScene(readHostTable(file(fixture.host)))
  fixture.frames!.forEach((frame, i) => {
    draw(frame.dynamic)
    const block = track.engine.value_view()
    expectedStage(plan, frame.values!, records).forEach((expected, slot) => {
      expect(Object.is(block[slot], expected)).toBe(true, `frame ${i}, slot ${slot}`)
    })
  })
}

/// The scene every test composes: the track under a recording GL, with every layer the track declares.
function makeScene(track: Track) {
  const spy = makeRecordingGl({ width: 800, height: 600, clientWidth: 800, clientHeight: 600 })
  const canvas = { getContext: () => spy.gl } as unknown as HTMLCanvasElement
  const layers: Layer[] = [road(), scenery({ atlas: image('scenery-atlas') }), text({ atlas: image('text-atlas') })]
  return { track, spy, scene: createScene(canvas, track, layers) }
}

/// What the passes uploaded so far: one line per `bufferSubData`, each with its bytes' digest.
const uploadsOf = (spy: ReturnType<typeof makeRecordingGl>): string[] =>
  spy.render().filter((line) => line.startsWith('bufferSubData('))

/// How many times the GL saw a call so far.
const countOf = (spy: ReturnType<typeof makeRecordingGl>, name: string): number =>
  spy.render().filter((line) => line.startsWith(`${name}(`)).length

/// Load a scene while counting the module's calls, through the instance `loadTrack` gets. A wasm
/// instance's exports are fixed properties (a Proxy may not stand in for one), so the load gets a
/// plain copy with the three counted calls wrapped.
async function loadCounting(name: string, inputs: LoadInputs = { assets: [TREE] }) {
  const counts = { $init: 0, $fill: 0, $reset: 0 }
  const instantiate = WebAssembly.instantiate
  WebAssembly.instantiate = (async (...args: Parameters<typeof WebAssembly.instantiate>) => {
    const { exports } = (await instantiate(...args)) as WebAssembly.Instance
    const counted = Object.fromEntries(
      (['$init', '$fill', '$reset'] as const).map((key) => [
        key,
        (...call: unknown[]) => {
          counts[key] += 1
          return (exports[key] as (...values: unknown[]) => unknown)(...call)
        },
      ]),
    )
    return { exports: { ...exports, ...counted } }
  }) as typeof WebAssembly.instantiate
  try {
    return { track: await load(name, inputs), counts }
  } finally {
    WebAssembly.instantiate = instantiate
  }
}

/// The engine's allocations during a run: every call the glue makes of `__wbindgen_malloc`. The glue
/// reaches the module through one object; this hands it a counting proxy, then the object back. The
/// call takes the size and the alignment: both go on.
function mallocsDuring(run: () => void): number {
  return callsDuring('__wbindgen_malloc', run)
}

/// The engine's frees during a run: every call the glue makes of `__wbindgen_free`. A `Vec` that a method
/// returns is copied out and then freed, so a frame that returns none frees nothing.
function freesDuring(run: () => void): number {
  return callsDuring('__wbindgen_free', run)
}

/// How many times the glue calls one export of the module during a run (the counting proxy of `mallocsDuring`).
function callsDuring(name: string, run: () => void): number {
  let count = 0
  const real = engineWasm as unknown as Record<string, (...args: unknown[]) => number>
  const proxy = new Proxy(real, {
    get(target, key: string) {
      if (key !== name) return target[key]
      return (...args: unknown[]) => {
        count += 1
        return real[name]!(...args)
      }
    },
  })
  engineGlue.__wbg_set_wasm(proxy)
  try {
    run()
  } finally {
    engineGlue.__wbg_set_wasm(engineWasm)
  }
  return count
}

describe('the load', () => {
  it('calls $init once, and no $fill: the first scene.draw is the module\'s first frame', async () => {
    const { track, counts } = await loadCounting('guide')
    expect(counts).toEqual({ $init: 1, $fill: 0, $reset: 0 })
    track.draw(FIXTURES.guide!.frames![0]!.dynamic)
    expect(counts.$fill).toBe(1)
    track.reset()
    expect(counts.$reset).toBe(1)
  })

  it('builds the engine from the track and the rows: ROUTE, SCENERY, TEXT and 22 block slots', async () => {
    const track = await load('guide')
    expect(Array.from(track.engine.layers())).toEqual([1, 4, 5])
    // camera 2 + asset 2 + object 9 + label 9.
    expect(track.engine.value_view().length).toBe(22)
  })

  // ── the view distance (view-distance.md Ph4): the page's value, else the track's, else the default
  // ── (the `no-camera` fixture: one image object, no labels, no camera leaves — the smallest scene
  // ── that loads a real engine).

  /// A track whose ROUTE section is version 3 with `viewDistance` metres, by the tooling export: the
  /// example road's numbers, no lanes, no fields, a scenery grid for the tree's cell, no font.
  const trackWithView = (viewDistance?: number) =>
    encode_track_bytes(
      Int32Array.of(2, 0, 12000, 0, 0, 8000, 45000, 400, 20000, -30000, 0),
      new Float32Array(),
      new Float32Array(),
      4, 4, 512, 512,
      Uint32Array.of(8, 8, 16, 16),
      new Float32Array(),
      viewDistance,
    )

  it('a page viewDistance sets the far edge', async () => {
    const track = await loadTrack(SCENE_TRACK, moduleOf(FIXTURES['no-camera']!), {
      assets: [TREE],
      viewDistance: 250,
    })
    expect(track.engine.depth_bounds()[1]).toBe(Math.fround(track.engine.camera_depth() / 250.25))
  })

  it('a track with a viewDistance and no page value draws to the track', async () => {
    const track = await loadTrack(trackWithView(300), moduleOf(FIXTURES['no-camera']!), {
      assets: [TREE],
    })
    expect(track.engine.depth_bounds()[1]).toBe(Math.fround(track.engine.camera_depth() / 300.25))
  })

  it('the page wins over the track', async () => {
    const track = await loadTrack(trackWithView(300), moduleOf(FIXTURES['no-camera']!), {
      assets: [TREE],
      viewDistance: 250,
    })
    expect(track.engine.depth_bounds()[1]).toBe(Math.fround(track.engine.camera_depth() / 250.25))
  })

  it('a viewDistance that is not a number above 0 rejects with VIEW_DISTANCE', async () => {
    const rejection = loadTrack(SCENE_TRACK, moduleOf(FIXTURES['no-camera']!), {
      assets: [TREE],
      viewDistance: -1,
    })
    // An ENGINE fault arrives as a plain Error whose message is the code (not a MovebyError —
    // docs-integrator-gaps F6); ERROR_MESSAGES names the sentence for the page.
    const error = await rejection.then(
      () => null,
      (rejection: unknown) => rejection,
    )
    expect(error).toBeInstanceOf(Error)
    expect((error as Error).message).toBe('VIEW_DISTANCE')
    expect(ERROR_MESSAGES.VIEW_DISTANCE).toBe(
      'The view distance must be a number above 0, in metres. Nothing was built.',
    )
  })

  it('SCENE_ASSET: a bound name with no record, two records of one name — each names its asset', async () => {
    const none = await faultAsync(() => load('guide', { assets: [] }))
    expect(none.code).toBe('SCENE_ASSET')
    expect(none.message).toContain('(no record for tree)')
    const twice = await faultAsync(() => load('guide', { assets: [TREE, { ...TREE }] }))
    expect(twice.code).toBe('SCENE_ASSET')
    expect(twice.message).toContain('(two records named tree)')
  })

  it("SCENE_ASSET: a cell block outside the track's atlas, or not whole cells — the record is named", async () => {
    // An 8×8 atlas: cell 63 is its last, so a block two columns wide runs off it.
    const off = await faultAsync(() =>
      load('guide', { assets: [asset('tree', { cell: 63, cols: 2, width: 6, height: 3 })] }))
    expect(off.code).toBe('SCENE_ASSET')
    expect(off.message).toContain("(tree: cell 63 with a block of 2 × 1 is outside the track's atlas)")
    const half = await faultAsync(() =>
      load('guide', { assets: [asset('tree', { cell: 1.5, width: 6, height: 3 })] }))
    expect(half.code).toBe('SCENE_ASSET')
    expect(half.message).toContain('(tree: cell 1.5 with a block of 1 × 1 is not whole cells)')
  })

  it('ignores a record of a name the scene does not bind', async () => {
    const grove = asset('grove', { cell: 99, cols: 8, width: -1, height: NaN }) // never looked at
    const track = await load('guide', { assets: [TREE, grove] })
    expect(track.engine.value_view().length).toBe(22)
  })

  it('SCENE_VALUE at load: a record that is not finite, or a size below 0', async () => {
    const nan = await faultAsync(() =>
      load('guide', { assets: [asset('tree', { cell: 0, width: NaN, height: 3 })] }))
    expect(nan.code).toBe('SCENE_VALUE')
    expect(nan.message).toContain('(asset tree holds a value that is not finite)')
    const size = await faultAsync(() =>
      load('guide', { assets: [asset('tree', { cell: 0, width: 6, height: -3 })] }))
    expect(size.code).toBe('SCENE_VALUE')
    expect(size.message).toContain('(asset tree: a size below 0 (6 × -3))')
  })

  it('SCENE_USING: a using input with no value, or one that is not a number, by its path', async () => {
    const none = await faultAsync(() => load('nested-inputs'))
    expect(none.code).toBe('SCENE_USING')
    expect(none.message).toContain('(lamp.start)')
    const word = await faultAsync(() =>
      load('nested-inputs', { assets: [TREE], using: { lamp: { start: 'three' } } }))
    expect(word.code).toBe('SCENE_USING')
    expect(word.message).toContain('(lamp.start)')
  })

  it('a module that is no scene module is SCENE_HOST', async () => {
    const empty = new Uint8Array(new ArrayBuffer(8))
    const error = await faultAsync(() => loadTrack(SCENE_TRACK, empty))
    expect(error.code).toBe('SCENE_HOST')
  })

  it("SCENE_HOST: a host table that reads and checks, in a module that exports nothing", async () => {
    // The guide's whole host section, alone in a module with no code. Every check of the table passes,
    // and the page's inputs bind; the load stops before its first call into the module, and builds no
    // engine.
    const error = await faultAsync(() =>
      loadTrack(SCENE_TRACK, moduleWith(file(FIXTURES.guide!.host)), { assets: [TREE] }))
    expect(error.code).toBe('SCENE_HOST')
    expect(error.message).toContain('(the module does not export $memory, $init, $fill and $reset)')
  })

  it("SCENE_HOST: a host table whose out[] is not inside the module's memory", async () => {
    // The guide's table has `outOffset` at byte 35 of its section: the version, then the two dynamic
    // paths, then `moveby.asset.tree` with its length (1 + 15 + 19 bytes). It is a multiple of 4; one
    // byte more is not, and the same module no longer loads.
    const guide = FIXTURES.guide!
    const host = file(guide.host)
    const outOffset = readHostTable(host).outOffset
    expect(outOffset % 4).toBe(0)
    expect(host[35]).toBe(outOffset)
    const module = moduleOf(guide)
    const at = indexOfBytes(module, host)
    expect(at).toBeGreaterThan(0)
    const moved = module.slice()
    moved[at + 35] = outOffset + 1
    const error = await faultAsync(() => loadTrack(SCENE_TRACK, moved, { assets: [TREE] }))
    expect(error.code).toBe('SCENE_HOST')
    expect(error.message).toContain("out[] is not inside the module's memory")
  })
})

describe('the frame', () => {
  it("for 50 frames of the guide scene, in the fixture's order, every staging slot is the language's value, bit for bit", async () => {
    const track = await load('guide')
    expect(FIXTURES.guide!.frames).toHaveLength(50)
    expectLanguageValues(track, 'guide')
    expect(track.engine.position()).toBeCloseTo(49 * 1.7, 4)
  })

  it('the same through the composed scene, with its passes drawing each frame', async () => {
    const { track, scene, spy } = makeScene(await load('guide'))
    expectLanguageValues(track, 'guide', [TREE], (dynamic) => scene.draw(dynamic))
    // The road draws once per frame; each draw uploads its geometry in place first.
    expect(countOf(spy, 'drawElements')).toBeGreaterThanOrEqual(50)
    expect(countOf(spy, 'bufferSubData')).toBeGreaterThanOrEqual(50)
  })

  it("the scene's image draws: the placed tree reaches the scenery pass", async () => {
    const { track, scene, spy } = makeScene(await load('guide'))
    // The scenery store holds the placed card. At 0 bytes the pass would build no program and draw no
    // image: the guide's track has no road-frame object.
    expect(track.engine.max_scenery_draw_bytes()).toBeGreaterThan(0)
    // Frame 0 stands the tree 20 m ahead of the eye (slots 4–6 of the block: x 12, y 0, z 20).
    scene.draw(FIXTURES.guide!.frames![0]!.dynamic)
    expect(Array.from(track.engine.value_view().subarray(4, 7))).toEqual([12, 0, 20])
    expect(spy.draws.filter(({ program }) => program.includes('scenery'))).toHaveLength(1)
  })

  it('the pivot that follows time differs between two frames of that run', async () => {
    const track = await load('guide')
    // tree_1.origin_x: 2 camera + 2 asset + the record's 8th value.
    const slot = 2 + 2 + 7
    const origin = () => track.engine.value_view()[slot]!
    track.draw(FIXTURES.guide!.frames![0]!.dynamic)
    const first = origin()
    track.draw(FIXTURES.guide!.frames![25]!.dynamic)
    expect(origin()).not.toBe(first)
    track.draw(FIXTURES.guide!.frames![49]!.dynamic)
    expect(origin()).not.toBe(first)
  })

  it('a missing dynamic input, or a NaN one, is SCENE_DYNAMIC with its path', async () => {
    const track = await load('guide')
    expect(faultOf(() => track.draw({ time: 1 })).message).toContain('(position)')
    expect(faultOf(() => track.draw({ position: 0, time: NaN })).message).toContain('(time)')
    const nested = await load('nested-inputs', { assets: [TREE], using: { lamp: { start: 3 } } })
    expect(faultOf(() => nested.draw({ position: 1 })).message).toContain('(camera.x)')
  })

  it('a nested input is read by its path, and its frames are the language\'s', async () => {
    const track = await load('nested-inputs', { assets: [TREE], using: { lamp: { start: 3 } } })
    expectLanguageValues(track, 'nested-inputs')
  })

  const FAULTS = [
    [1, 'tree_1.x is NaN'],
    [2, 'tree_1.scale is -1'],
    [3, 'tree_1.origin_x is 1.5'],
    [4, 'hello.color_r is -0.5'],
  ] as const

  for (const [frame, detail] of FAULTS) {
    it(`a bad value is SCENE_VALUE with its leaf path, and the frame is rejected as a whole: ${detail}`, async () => {
      const { track, scene, spy } = makeScene(await load('faults'))
      const frames = FIXTURES.faults!.frames!
      scene.draw(frames[0]!.dynamic) // a good frame
      const uploads = uploadsOf(spy)
      const at = track.engine.position()

      const error = faultOf(() => scene.draw(frames[frame]!.dynamic))
      expect(error.code).toBe('SCENE_VALUE')
      expect(error.message).toContain(`(${detail})`)
      expect(track.engine.position()).toBe(at)
      // The next draw is still the good frame: every upload is the one it made before.
      scene.draw()
      expect(uploadsOf(spy).slice(uploads.length)).toEqual(uploads)
    })
  }

  it('a NaN camera value is SCENE_VALUE, and leaves the camera where it was', async () => {
    const track = await load('nan-camera')
    const frames = FIXTURES['nan-camera']!.frames!
    track.draw(frames[0]!.dynamic)
    const seat = cameraOf(track.engine)
    const error = faultOf(() => track.draw(frames[1]!.dynamic))
    expect(error.code).toBe('SCENE_VALUE')
    expect(error.message).toContain('(camera_x is NaN)')
    expect(cameraOf(track.engine)).toEqual(seat)
  })

  it('a scene with no camera field draws from the default seat', async () => {
    const track = await load('no-camera')
    track.draw({ position: 30 })
    const reference = Engine.from_config_bytes(SCENE_TRACK)
    reference.seek(30)
    expect(cameraOf(track.engine)).toEqual(cameraOf(reference))
  })

  it('scene.reset drops every delta snapshot: the next frame the block holds is a rising edge again', async () => {
    // tree_1.yaw: 2 camera + 2 asset + the record's 4th value.
    const yawOf = (track: Track) => track.engine.value_view()[7]!
    const { track, scene } = makeScene(await load('guide'))
    scene.draw({ position: 45, time: 1 }) // the block turns on: a rising edge, delta 0
    expect(yawOf(track)).toBe(0)
    scene.draw({ position: 45, time: 2 }) // one second on: the spring has moved the card
    expect(Math.abs(yawOf(track))).toBeGreaterThan(1)
    scene.reset()
    scene.draw({ position: 45, time: 2 }) // a rising edge again, from the frame after the reset
    expect(yawOf(track)).toBe(0)

    // The control: with no reset, that same third frame is one second on again.
    const kept = await load('guide')
    kept.draw({ position: 45, time: 1 })
    kept.draw({ position: 45, time: 2 })
    kept.draw({ position: 45, time: 2 })
    expect(Math.abs(yawOf(kept))).toBeGreaterThan(1)
  })

  it('a scene over an engine alone draws its current state, and takes no dynamic inputs', () => {
    const spy = makeRecordingGl({ width: 800, height: 600, clientWidth: 800, clientHeight: 600 })
    const canvas = { getContext: () => spy.gl } as unknown as HTMLCanvasElement
    const layers: Layer[] = [road(), scenery({ atlas: image('scenery-atlas') }), text({ atlas: image('text-atlas') })]
    const scene = createScene(canvas, Engine.from_config_bytes(SCENE_TRACK), layers)
    expect(scene.draw()).toBeUndefined()
    expect(countOf(spy, 'drawElements')).toBeGreaterThan(0)
    scene.reset() // nothing to drop: no fault
    const error = faultOf(() => (scene as unknown as { draw(dynamic: object): void }).draw({ position: 0 }))
    expect(error.code).toBe('SCENE_NO_TRACK')
  })
})

describe('allocation', () => {
  it('a thousand frames create no GL store, texture or program, and the glue never calls __wbindgen_malloc', async () => {
    const { spy, scene } = makeScene(await load('guide'))
    // What the spy records of an allocation: a store sized, a texture uploaded, a shader compiled or a
    // program linked. The controls: construction sized the stores, so the spy sees one when there is one…
    const names = () => new Set(spy.render().map((line) => line.split('(')[0]))
    const ALLOCATING = ['bufferData', 'texImage2D', 'generateMipmap', 'compileShader', 'linkProgram']
    expect(names().has('bufferData')).toBe(true)
    // …and the counter sees a malloc when there is one: a construction copies its bytes in.
    expect(mallocsDuring(() => Engine.from_config_bytes(SCENE_TRACK))).toBeGreaterThan(0)

    scene.draw(FIXTURES.guide!.frames![0]!.dynamic)
    spy.calls.length = 0
    const sceneryDraws = () => spy.draws.filter(({ program }) => program.includes('scenery')).length
    const sceneryBefore = sceneryDraws()
    const mallocs = mallocsDuring(() => {
      for (let i = 0; i < 1000; i++) scene.draw({ position: i * 0.08, time: i / 60 })
    })
    expect(mallocs).toBe(0)
    // The run covers the scenery pass: the tree is in view for part of it, so its store went up too.
    expect(sceneryDraws() - sceneryBefore).toBeGreaterThan(0)
    expect([...names()].filter((name) => ALLOCATING.includes(name))).toEqual([])
    // And the frames drew: the road went up in place and drew once per frame.
    expect(countOf(spy, 'bufferSubData')).toBeGreaterThanOrEqual(1000)
    expect(countOf(spy, 'drawElements')).toBeGreaterThanOrEqual(1000)
  })

  // frame-static-memory: a `Vec` that an export returns is copied into a new JS array and freed in WebAssembly
  // memory. The camera and the three draw-range lists were such returns; now they are views over storage the
  // engine keeps. So a frame frees nothing.
  it('a thousand frames call __wbindgen_free zero times', async () => {
    const { scene, track } = makeScene(await load('guide'))
    // The control: the counter sees a free when there is one. `depth_bounds()` returns a `Vec`.
    expect(freesDuring(() => track.engine.depth_bounds())).toBeGreaterThan(0)

    scene.draw(FIXTURES.guide!.frames![0]!.dynamic)
    const frees = freesDuring(() => {
      for (let i = 0; i < 1000; i++) scene.draw({ position: i * 0.08, time: i / 60 })
    })
    expect(frees).toBe(0)
  })
})

describe('the camera after WebAssembly memory grows', () => {
  // Growth replaces memory.buffer and empties every view of the old one. A uniform3fv of an empty view sets
  // nothing, so a pass that kept its views would draw the next frame from the camera of the frame before, and no
  // error would say so. The scene checks the buffer before it uploads, and makes the views again.
  it('after the engine memory grows, the next frame uploads the same camera as before', async () => {
    const { scene, spy, track } = makeScene(await load('guide'))
    const cameraLines = () =>
      spy.render().filter((line) => line.includes('.u_camPos,') || line.includes('.u_camForward,'))

    scene.draw({ position: 40, time: 1 })
    const first = cameraLines()
    expect(first.length).toBeGreaterThan(0)
    expect(first.every((line) => /Float32Array\[-?[\d.e-]+,-?[\d.e-]+,-?[\d.e-]+\]/.test(line))).toBe(true)

    // The precondition: the growth really empties a view that was taken before it.
    const memory = track.engine.wasm_memory()
    const stale = new Float32Array(memory.buffer, track.engine.camera_ptr(), 6)
    expect(stale.length).toBe(6)
    memory.grow(1)
    expect(stale.length).toBe(0)

    spy.calls.length = 0
    scene.draw() // the same position: the engine was not moved
    expect(cameraLines()).toEqual(first)
  })
})
