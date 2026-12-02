// The committed scene fixtures, and what every test of the REAL engine needs to load them: the files
// as bytes, a track for a scene, the block a frame must produce, and the fault of a call that must
// fail. Shared by the scene tests, as `fake-engine.mts` is by the GL tests. The engine is the gate
// build: run `bun run --cwd packages/wasm-engine build:stable` once; bunfig.toml preloads the plugin
// through which bun loads it.
import { existsSync, readFileSync } from 'node:fs'
import { expect } from 'bun:test'
import { type Engine, encode_config_bytes } from '@repo/wasm-engine'
import { MovebyError } from '@repo/engine-binding/scene'
import {
  type Asset, type GatherPlan, type LoadInputs, type Track, asset, loadTrack,
} from '@repo/engine-binding/scene-module'

const DIST = new URL('../../wasm-engine/dist/wasm_engine_bg.wasm', import.meta.url)
if (!existsSync(DIST)) {
  throw new Error(`${DIST.pathname} is missing: run "bun run --cwd packages/wasm-engine build:stable"`)
}

export interface Fixture {
  /// The module, base64. A large one is a file beside the fixtures instead (`moduleFile`).
  readonly module?: string
  readonly moduleFile?: string
  /// With `moduleFile`: the frames' values, as a file of `f32` beside the fixtures, frame after frame.
  readonly valuesFile?: string
  /// The chain scene's depth in calls: the number its source is made from.
  readonly chain?: number
  readonly host: string
  readonly frames?: ReadonlyArray<{ readonly dynamic: object; readonly values?: ReadonlyArray<unknown> }>
}

export const FIXTURES: Readonly<Record<string, Fixture>> = JSON.parse(
  readFileSync(new URL('./fixtures/scene-modules.json', import.meta.url), 'utf8'),
).fixtures

/// Bytes over a buffer of their own: the load takes no view into another buffer, and a `Buffer` may
/// be a view into a pooled one.
function ownBytes(view: Uint8Array): Uint8Array<ArrayBuffer> {
  const own = view.buffer.slice(view.byteOffset, view.byteOffset + view.byteLength)
  return new Uint8Array<ArrayBuffer>(own)
}

/// A fixture's file as the fixtures keep it: base64 in the JSON, or the file beside it.
export function file(base64: string): Uint8Array<ArrayBuffer> {
  return ownBytes(new Uint8Array(Buffer.from(base64, 'base64')))
}

/// The file of a fixture that is too large for the JSON.
export function fixtureFile(name: string): Uint8Array<ArrayBuffer> {
  return ownBytes(new Uint8Array(readFileSync(new URL(`./fixtures/${name}`, import.meta.url))))
}

/// A fixture's module, wherever the fixtures keep it.
export const moduleOf = (fixture: Fixture): Uint8Array<ArrayBuffer> =>
  fixture.moduleFile ? fixtureFile(fixture.moduleFile) : file(fixture.module!)

/// A track for a scene, made with the studio encoder: the deployed route, an 8×8 atlas of 16-pixel
/// cells, and the Minecraft font. No placed part (both sections version 1).
export const SCENE_TRACK: Uint8Array = encode_config_bytes({
  polyline: readFileSync(new URL('../../wasm-engine/tests/fixtures/polyline.txt', import.meta.url), 'utf8').trim(),
  scenery: { atlas: { cols: 8, rows: 8, pxWidth: 16, pxHeight: 16 }, sprites: [], objects: [] },
  text: {
    font: JSON.parse(
      readFileSync(new URL('../../wasm-engine/tests/fixtures/minecraft_glyph_table.json', import.meta.url), 'utf8'),
    ),
    labels: [],
  },
})

/// The guide's one asset.
export const TREE: Asset = asset('tree', { cell: 0, width: 6, height: 3 })

/// Load a fixture's scene on the scene track. A scene's assets are the records given; a scene with
/// one asset named `tree` gets `TREE` by default.
export const load = (name: string, inputs: LoadInputs = { assets: [TREE] }): Promise<Track> =>
  loadTrack(SCENE_TRACK, moduleOf(FIXTURES[name]!), inputs)

/// The camera the engine draws from: `[pos.x, pos.y, pos.z, forward.x, forward.y, forward.z]`, read the way the
/// scene reads it, through a view over the engine's scratch in WebAssembly memory after `fill_camera`.
export function cameraOf(engine: Engine): number[] {
  engine.fill_camera()
  return Array.from(new Float32Array(engine.wasm_memory().buffer, engine.camera_ptr(), 6))
}

/// A language value as a fixture keeps it: a number, or the word `NaN` for one.
export function number(value: unknown): number {
  return value === 'NaN' ? NaN : (value as number)
}

/// What the staging block must hold after a frame: the language's value of each leaf (by leaf index,
/// as the frame's `values` list them), through the gather plan. Where no leaf feeds a slot, the
/// asset's size, or the camera's default seat `(0, 2)`.
export function expectedStage(plan: GatherPlan, leafValues: ArrayLike<unknown>, records: readonly Asset[]): unknown[] {
  return Array.from(plan.map, (leaf, slot) => {
    if (leaf >= 0) return number(leafValues[leaf])
    if (slot === 0) return 0
    if (slot === 1) return 2
    // The asset slots run two per asset: width at an even slot, height at an odd one.
    return slot % 2 === 0 ? records[(slot - 2) >> 1]!.width : records[(slot - 2) >> 1]!.height
  })
}

/// The fault of a call that must fail: its error, with the code and the detail a person reads.
export function faultOf(call: () => unknown): MovebyError {
  try {
    call()
  } catch (error) {
    expect(error).toBeInstanceOf(MovebyError)
    return error as MovebyError
  }
  throw new Error('the call passed where it must fail')
}

export async function faultAsync(call: () => Promise<unknown>): Promise<MovebyError> {
  try {
    await call()
  } catch (error) {
    expect(error).toBeInstanceOf(MovebyError)
    return error as MovebyError
  }
  throw new Error('the call passed where it must fail')
}
