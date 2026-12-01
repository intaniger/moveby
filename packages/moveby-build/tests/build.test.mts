// One build, end to end, through the core (moveby-build Phase 2): the three inputs in, the three
// outputs out. The compiler is the git dependency, so each build here also says that the dependency
// compiles the guide scene. The engine is the gate build: run `bun run --cwd packages/wasm-engine
// build:stable` once.
import { readFileSync } from 'node:fs'
import { expect, it } from 'bun:test'
import {
  type Asset, asset, checkScene, loadTrack, readHostTable,
} from '@repo/engine-binding/scene-module'
import {
  FIXTURES, SCENE_TRACK, expectedStage, file,
} from '../../engine-binding/tests/scene-fixtures.mts'
import { build, type BuildInputs, type BuildResult } from '../src/build'
import { language } from '../src/language'

const BUILD = new URL('./fixtures/build/', import.meta.url)
const text = (path: string): string => readFileSync(new URL(path, BUILD), 'utf8')

/// Each road the plan names, with the atlas that its needs ask for. The second is road-file's approved
/// example. It names field tiles, so its atlas holds their grid: the 4 × 4 one that its own test
/// encodes it with. `committed` is the bytes that road-file committed for that road alone.
const ROADS = [
  {
    about: 'a road of one segment',
    road: (): string => text('road.json'),
    atlas: (): string => text('atlas.json'),
    committed: undefined,
  },
  {
    about: 'the example road of road-file',
    road: (): string => readFileSync(new URL('../road/valid.example.road.json', BUILD), 'utf8'),
    atlas: (): string =>
      JSON.stringify({
        ...JSON.parse(text('atlas.json')),
        fields: { cols: 4, rows: 4, pxWidth: 512, pxHeight: 512 },
      }),
    committed: 'example.road.bin',
  },
]

/// The inputs of the guide scene on a road: one asset, one sign, and the atlas and the font they need.
const inputs = (road: string, atlas: string): BuildInputs => ({
  scene: { text: text('main.moveby'), uri: new URL('main.moveby', BUILD).href },
  road: { text: road, name: 'road.json' },
  atlas: { text: atlas, name: 'atlas.json' },
  font: { text: text('minecraft_fnt.json'), name: 'minecraft_fnt.json' },
})

/// The guide scene on its one-segment road, from the files on disk.
const guide = (): BuildInputs => inputs(text('road.json'), text('atlas.json'))

/// A build with the real compiler: the git dependency.
const compile = (inputs: BuildInputs): Promise<BuildResult> => build(inputs, language)

/// The guide scene's one asset, as the binding's fixtures declare it.
const TREE: Asset = asset('tree', { cell: 0, width: 6, height: 3 })

/// The files of a build that succeeded, or the build's lines when it did not.
function filesOf(result: BuildResult) {
  if (!result.ok) throw new Error(result.diagnostics.map((d) => `${d.code}: ${d.message}`).join('\n'))
  return result.files
}

/// Every section of a track file, read by hand: its tag, its layout version and its payload. So the
/// test reads the frame, and not the decoder that the engine owns.
function sections(bytes: Uint8Array): { tag: number; version: number; payload: Uint8Array }[] {
  expect(bytes[0]).toBe(5)
  const found: { tag: number; version: number; payload: Uint8Array }[] = []
  let at = 1
  while (at < bytes.length) {
    const tag = bytes[at++]!
    const version = bytes[at++]!
    let length = 0
    for (let shift = 0; ; shift += 7) {
      const byte = bytes[at++]!
      length |= (byte & 0x7f) << shift
      if ((byte & 0x80) === 0) break
    }
    found.push({ tag, version, payload: bytes.subarray(at, at + length) })
    at += length
  }
  return found
}

/// The one section of a tag, as bytes.
function section(bytes: Uint8Array, tag: number): Buffer {
  const found = sections(bytes).filter((section) => section.tag === tag)
  expect(found.length).toBe(1)
  return Buffer.from(found[0]!.payload)
}

it('the same inputs give the same three files twice', async () => {
  for (const { about, road, atlas, committed } of ROADS) {
    const first = filesOf(await compile(inputs(road(), atlas())))
    // The second build runs after the first start-up of the compiler. The plan asks for under 1 s.
    const started = performance.now()
    const second = filesOf(await compile(inputs(road(), atlas())))
    const millis = performance.now() - started
    expect(millis).toBeLessThan(1000)

    expect(Buffer.from(first['track.bin']).equals(Buffer.from(second['track.bin']))).toBe(true)
    expect(Buffer.from(first['scene.wasm']).equals(Buffer.from(second['scene.wasm']))).toBe(true)
    expect(second['track.d.ts']).toBe(first['track.d.ts'])
    expect(second['track.bin'].byteLength, about).toBeGreaterThan(0)

    if (committed !== undefined) {
      // The road keeps its own bytes. Its sections are a prefix of the track, exactly the file that
      // road-file committed for the road alone: ROUTE, LANES and FIELD, and nothing else.
      // `road-encode.test.mts` reads the same file by the same path.
      const roadBytes = readFileSync(
        new URL(`../../wasm-engine/tests/fixtures/road/${committed}`, import.meta.url),
      )
      const prefix = second['track.bin'].subarray(0, roadBytes.byteLength)
      expect(Buffer.from(prefix).equals(roadBytes), `${about}: its road sections`).toBe(true)
    }
  }
})

it('the scene.wasm of the guide scene is the committed fixture, byte for byte', async () => {
  // The binding's fixtures come from the language at commit 89a7840. The dependency is pinned to
  // d694e20, which changed no compiler source. So this is an anchor no code of this package wrote.
  const files = filesOf(await compile(guide()))
  expect(Buffer.from(files['scene.wasm']).equals(file(FIXTURES.guide!.module!))).toBe(true)
})

it('the built files load with loadTrack and draw 50 frames', async () => {
  const files = filesOf(await compile(guide()))
  // The load takes bytes over a buffer of their own.
  const track = await loadTrack(files['track.bin'], new Uint8Array(files['scene.wasm']), {
    assets: [TREE],
  })
  // Each frame's staging block is the language's own value of every leaf, bit for bit: the fixtures
  // come with the language's values (the binding's `expectLanguageValues` idiom).
  const plan = checkScene(readHostTable(file(FIXTURES.guide!.host)))
  const frames = FIXTURES.guide!.frames!
  expect(frames.length).toBe(50)
  frames.forEach((frame, i) => {
    track.draw(frame.dynamic)
    const block = track.engine.value_view()
    expectedStage(plan, frame.values!, [TREE]).forEach((expected, slot) => {
      expect(Object.is(block[slot], expected)).toBe(true, `frame ${i}, slot ${slot}`)
    })
  })
})

it('the track holds no placed rows', async () => {
  const files = filesOf(await compile(guide()))
  // ROUTE (version 2: segments), then SCENERY and TEXT. Both at layout version 1: a placed part rides
  // version 2 (lib-world-objects), so version 1 holds none. The page's engine takes the placed rows
  // from the scene module at load (decision 66).
  expect(
    sections(files['track.bin']).map(({ tag, version }) => [tag, version]),
  ).toEqual([
    [1, 2],
    [4, 1],
    [5, 1],
  ])
})

it('the built TEXT section equals the TEXT section of SCENE_TRACK', async () => {
  const files = filesOf(await compile(guide()))
  // SCENE_TRACK is the studio encoder's track of minecraft_glyph_table.json, the studio's conversion of
  // the same BMFont file. So the derive in Rust gives the bytes the studio's division in JavaScript gave.
  expect(section(files['track.bin'], 5).equals(section(SCENE_TRACK, 5))).toBe(true)
  // The sprite grid is the same 8 × 8 grid of 16-pixel cells.
  expect(section(files['track.bin'], 4).equals(section(SCENE_TRACK, 4))).toBe(true)
})
