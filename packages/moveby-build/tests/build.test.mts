// One build, end to end, through the core (moveby-build Phase 2): the three inputs in, the three
// outputs out. The compiler is the `@i7r.tech/moveby-lang` npm dependency, so each build here also
// says that the dependency compiles the guide scene. The engine is the gate build: run `bun run
// --cwd packages/wasm-engine build:stable` once.
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { afterAll, describe, expect, it } from 'bun:test'
import {
  type Asset, asset, checkScene, loadTrack, readHostTable,
} from '@repo/engine-binding/scene-module'
import {
  FIXTURES, SCENE_TRACK, expectedStage, file,
} from '../../engine-binding/tests/scene-fixtures.mts'
import { build, type BuildInputs, type BuildResult } from '../src/build'
import { run } from '../src/command'
import { language } from '../src/language'
import { decodePng, encodePng } from '../src/png'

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

/// A build with the real compiler: the `@i7r.tech/moveby-lang` dependency.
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

it('a road with a viewDistance builds a track whose engine draws to it', async () => {
  // view-distance.md: the road carries the setting, the build writes it as ROUTE version 3, and the
  // engine built from the bytes draws to the road's value. `valid.view-distance` is the guide road's
  // twin (one flat route) with the value set.
  const road = readFileSync(new URL('../road/valid.view-distance.road.json', BUILD), 'utf8')
  const files = filesOf(await compile(inputs(road, text('atlas.json'))))
  const route = sections(files['track.bin']!).find((section) => section.tag === 1)
  expect(route?.version, 'the ROUTE section carries the value as version 3').toBe(3)

  const { Engine } = await import('@repo/wasm-engine')
  const engine = Engine.from_config_bytes(files['track.bin'])
  // The engine's far scale is an f32 (CAMERA_DEPTH / cull_max_cz in Rust); fround computes the same
  // f32 quotient in JS.
  expect(engine.depth_bounds()[1]).toBe(Math.fround(engine.camera_depth() / 250.25))
})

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
  // The binding's fixtures come from moveby-lang 0.21.0-ywc (rebuilt at ride 5a43848). The
  // dependency is pinned to the npm package at that version. So this is an anchor no code of this
  // package wrote.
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

// ── The atlas images (atlas-pack) ────────────────────────────────────────────────────────────────

describe('a grid with cells', () => {
  const SCRATCH = mkdtempSync(join(tmpdir(), 'moveby-sheet-'))
  afterAll(() => rmSync(SCRATCH, { recursive: true, force: true }))

  type Rgba = [number, number, number, number]
  const RED: Rgba = [255, 0, 0, 255]
  const GREEN: Rgba = [0, 255, 0, 255]

  /// A PNG of one colour.
  const solid = (width: number, height: number, colour: Rgba): Uint8Array =>
    encodePng(width, height, Uint8Array.from({ length: width * height * 4 }, (_, at) => colour[at % 4]!))

  /// The sprite grid of the guide scene, 8 × 8 cells, at 8 pixels a cell, with these cells.
  const sprites = (cells?: unknown): Record<string, unknown> => ({
    cols: 8,
    rows: 8,
    pxWidth: 64,
    pxHeight: 64,
    ...(cells === undefined ? {} : { cells }),
  })

  /// Cell 0 holds `art/tree.png`, and cell 9 (column 1 of row 1) holds `art/bush.png`.
  const CELLS = [
    { cell: 0, image: 'art/tree.png' },
    { cell: 9, image: 'art/bush.png' },
  ]

  /// A new folder with the guide scene, its road, its font, an `atlas.json` of this content and the
  /// two images.
  function folderWith(atlas: Record<string, unknown>): string {
    const folder = mkdtempSync(join(SCRATCH, 'scene-'))
    cpSync(fileURLToPath(BUILD), folder, { recursive: true })
    mkdirSync(join(folder, 'art'))
    writeFileSync(join(folder, 'art', 'tree.png'), solid(8, 8, RED))
    writeFileSync(join(folder, 'art', 'bush.png'), solid(32, 32, GREEN))
    writeFileSync(join(folder, 'atlas.json'), JSON.stringify({ font: 'minecraft_fnt.json', ...atlas }))
    return folder
  }

  /// `moveby build` in the folder: the exit code and the lines.
  async function command(folder: string, ...more: string[]) {
    const out: string[] = []
    const err: string[] = []
    const code = await run(['main.moveby', 'road.json', 'atlas.json', ...more], {
      cwd: folder,
      out: (line) => out.push(line),
      err: (line) => err.push(line),
    })
    return { code, out, err }
  }

  const bytes = (folder: string, name: string): Buffer => readFileSync(join(folder, name))

  /// The pixel of an atlas image.
  function pixel(png: Buffer, x: number, y: number): number[] {
    const picture = decodePng(png)
    const at = (y * picture.width + x) * 4
    return [...picture.rgba.subarray(at, at + 4)]
  }

  it('writes sprites.png at pxWidth × pxHeight, each image in its cell', async () => {
    const folder = folderWith({ sprites: sprites(CELLS) })
    const built = await command(folder)
    expect(built.err).toEqual([])
    expect(built.code).toBe(0)
    expect(built.out[0]).toMatch(/track\.d\.ts \d+ B, sprites\.png \d+ B  \d+ ms$/)

    const sheet = bytes(folder, 'sprites.png')
    const picture = decodePng(sheet)
    expect([picture.width, picture.height]).toEqual([64, 64])
    expect(pixel(sheet, 0, 0)).toEqual(RED)
    expect(pixel(sheet, 7, 7)).toEqual(RED)
    expect(pixel(sheet, 8, 8)).toEqual(GREEN)
    expect(pixel(sheet, 15, 15)).toEqual(GREEN)
    expect(pixel(sheet, 8, 0)).toEqual([0, 0, 0, 0])
    expect(pixel(sheet, 63, 63)).toEqual([0, 0, 0, 0])
    expect(existsSync(join(folder, 'fields.png'))).toBe(false)
  })

  it('writes the atlas to the --out folder', async () => {
    const folder = folderWith({ sprites: sprites(CELLS) })
    expect((await command(folder, '--out', 'out')).code).toBe(0)
    expect(readdirSync(join(folder, 'out')).sort()).toEqual([
      'scene.wasm',
      'sprites.png',
      'track.bin',
      'track.d.ts',
    ])
    expect(existsSync(join(folder, 'sprites.png'))).toBe(false)
  })

  it('two builds give the same sheet bytes', async () => {
    const folder = folderWith({ sprites: sprites(CELLS) })
    await command(folder)
    const first = bytes(folder, 'sprites.png')
    await command(folder)
    expect(bytes(folder, 'sprites.png').equals(first)).toBe(true)
  })

  it('the track is the track of the same grid with no cells, and no atlas is written for that', async () => {
    const packed = folderWith({ sprites: sprites(CELLS) })
    const plain = folderWith({ sprites: sprites() })
    expect((await command(packed)).code).toBe(0)
    const built = await command(plain)
    expect(built.code).toBe(0)
    for (const name of ['track.bin', 'scene.wasm', 'track.d.ts']) {
      expect(bytes(packed, name).equals(bytes(plain, name)), name).toBe(true)
    }
    expect(built.out[0]).not.toContain('.png')
    expect(readdirSync(plain).filter((name) => name.endsWith('.png'))).toEqual([])
  })

  it('a grid of field tiles with cells writes fields.png', async () => {
    // The example road of road-file names tiles of a 4 × 4 grid. The core writes the sheet of each
    // grid that has cells.
    const road = ROADS[1]!.road()
    const atlas = JSON.stringify({
      sprites: sprites(),
      fields: { cols: 4, rows: 4, pxWidth: 64, pxHeight: 64, cells: [{ cell: 5, image: 'grass.png' }] },
    })
    const files = filesOf(
      await compile({ ...inputs(road, atlas), images: new Map([['grass.png', solid(4, 4, GREEN)]]) }),
    )
    expect(files['sprites.png']).toBeUndefined()
    expect(Object.keys(files)).toEqual(['track.bin', 'scene.wasm', 'track.d.ts', 'fields.png'])
    const sheet = Buffer.from(files['fields.png']!)
    // Cell 5 of a grid of 4 columns: column 1 of row 1, at (16, 16).
    expect(pixel(sheet, 16, 16)).toEqual(GREEN)
    expect(pixel(sheet, 31, 31)).toEqual(GREEN)
    expect(pixel(sheet, 15, 16)).toEqual([0, 0, 0, 0])
  })

  it('a missing image exits 1 with ATLAS_IMAGE, and the last good atlas stays', async () => {
    const folder = folderWith({ sprites: sprites(CELLS) })
    expect((await command(folder)).code).toBe(0)
    const good = bytes(folder, 'sprites.png')
    const track = bytes(folder, 'track.bin')
    rmSync(join(folder, 'art', 'bush.png'))
    const built = await command(folder)
    expect(built.code).toBe(1)
    expect(built.err).toEqual(['art/bush.png  ATLAS_IMAGE  cannot read the file: ENOENT'])
    expect(built.out[0]).toMatch(/^\d\d:\d\d:\d\d  1 diagnostic  \d+ ms$/)
    expect(bytes(folder, 'sprites.png').equals(good)).toBe(true)
    expect(bytes(folder, 'track.bin').equals(track)).toBe(true)
  })

  it.each([
    [
      'a file that is not a PNG',
      (folder: string) => writeFileSync(join(folder, 'art', 'bush.png'), 'not an image'),
      'atlas.json#/sprites/cells/1/image  ATLAS_IMAGE  the file art/bush.png is not a PNG file',
    ],
    [
      'a cell past the grid',
      (folder: string) =>
        writeFileSync(
          join(folder, 'atlas.json'),
          JSON.stringify({ font: 'minecraft_fnt.json', sprites: sprites([{ cell: 64, image: 'art/tree.png' }]) }),
        ),
      'atlas.json#/sprites/cells/0  ATLAS_CELLS  names cell 64: a grid of 8 × 8 has the cells 0 to 63',
    ],
    [
      'an entry with no cell number',
      (folder: string) =>
        writeFileSync(
          join(folder, 'atlas.json'),
          JSON.stringify({ font: 'minecraft_fnt.json', sprites: sprites([{ image: 'art/tree.png' }]) }),
        ),
      'atlas.json#/sprites/cells/0/cell  ATLAS_SCHEMA  is missing "cell"',
    ],
  ])('%s exits 1 with its place, and writes nothing', async (_about, break_, line) => {
    const folder = folderWith({ sprites: sprites(CELLS) })
    break_(folder)
    const built = await command(folder)
    expect(built.err).toEqual([line])
    expect(built.code).toBe(1)
    expect(existsSync(join(folder, 'sprites.png'))).toBe(false)
    expect(existsSync(join(folder, 'track.bin'))).toBe(false)
  })

  it.each([['sprites.png'], ['Sprites.png']])(
    'an image that the build would write (%s) is refused, and the file stays as it was',
    async (name) => {
      const folder = folderWith({ sprites: sprites([{ cell: 0, image: name }]) })
      const own = solid(8, 8, RED)
      writeFileSync(join(folder, name), own)
      const built = await command(folder)
      expect(built.err).toEqual([
        `${name}  ATLAS_IMAGE  the build writes this file: give the source image another name, or use --out`,
      ])
      expect(built.code).toBe(1)
      expect(bytes(folder, name).equals(own)).toBe(true)
    },
  )

  it('an empty list of cells still writes its atlas, so a source of that name is refused', async () => {
    // `sprites` writes `sprites.png` with no entry of its own. A cell of `fields` reads that file.
    const folder = folderWith({
      sprites: sprites([]),
      fields: { cols: 2, rows: 2, pxWidth: 64, pxHeight: 64, cells: [{ cell: 0, image: 'sprites.png' }] },
    })
    const own = solid(8, 8, RED)
    writeFileSync(join(folder, 'sprites.png'), own)
    const built = await command(folder)
    expect(built.err).toEqual([
      'sprites.png  ATLAS_IMAGE  the build writes this file: give the source image another name, or use --out',
    ])
    expect(bytes(folder, 'sprites.png').equals(own)).toBe(true)
  })

  it('a side past 16384 pixels is a diagnostic, and nothing is written', async () => {
    const folder = folderWith({ sprites: { ...sprites([]), pxWidth: 20_480_000 } })
    const built = await command(folder)
    expect(built.err).toEqual([
      'atlas.json#/sprites/pxWidth  ATLAS_CELLS  pxWidth 20480000 is past 16384, the longest side of an atlas that the build writes',
    ])
    expect(built.code).toBe(1)
    expect(existsSync(join(folder, 'sprites.png'))).toBe(false)
    expect(existsSync(join(folder, 'track.bin'))).toBe(false)
  })

  it('with --out, a source of the same name beside atlas.json is not the file that is written', async () => {
    const folder = folderWith({ sprites: sprites([{ cell: 0, image: 'sprites.png' }]) })
    writeFileSync(join(folder, 'sprites.png'), solid(8, 8, RED))
    const built = await command(folder, '--out', 'out')
    expect(built.err).toEqual([])
    expect(pixel(bytes(join(folder, 'out'), 'sprites.png'), 0, 0)).toEqual(RED)
  })

  it('the core says which image it was not given', async () => {
    const atlas = JSON.stringify({ sprites: sprites([{ cell: 0, image: 'art/tree.png' }]), font: 'f' })
    const result = await compile(inputs(text('road.json'), atlas))
    expect(result.ok).toBe(false)
    if (result.ok) return
    expect(result.diagnostics).toEqual([
      {
        code: 'ATLAS_IMAGE',
        file: 'atlas.json',
        path: '/sprites/cells/0/image',
        message: 'the file art/tree.png was not read',
      },
    ])
  })
})
