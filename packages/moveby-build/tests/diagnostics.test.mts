// The diagnostics of the command, and its safe writes (moveby-build Phase 3): each code prints its
// line and exits 1, a bad argument exits 2, and a build that fails writes nothing. The command runs in
// the process, with its lines captured, from the folder of the faults. The compiler is the git
// dependency, except in the cases that need an answer the real compiler does not give: there a test
// stands in for it. The engine is the gate build: run `bun run --cwd packages/wasm-engine build:stable`
// once.
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { CORE_ERRORS } from '@repo/engine-binding/errors'
import { SCENE_MODULE_ERRORS } from '@repo/engine-binding/scene-module'
import { afterAll, describe, expect, it } from 'bun:test'
import { run, USAGE } from '../src/command'
import { language } from '../src/language'
import type { SceneCompiler } from '../src/scene'

/// The folder of the faults. The command runs from it, so a line names a fault by its file name alone.
const FAULTS = fileURLToPath(new URL('./fixtures/faults/', import.meta.url))
/// The guide scene's folder, as the command sees it from the folder of the faults: one asset, one sign.
const GUIDE = '../build/'
const SCENE = `${GUIDE}main.moveby`
const ROAD = `${GUIDE}road.json`
/// The same road, absolute: for the cases that run from the scratch folder.
const ROAD_FILE = fileURLToPath(new URL('./fixtures/build/road.json', import.meta.url))
const ATLAS = `${GUIDE}atlas.json`
/// The approved example road of road-file, and one of its files that is refused.
const EXAMPLE = '../road/valid.example.road.json'
const REFUSED_ROAD = '../road/invalid.CHANGE_ORDER.from-not-increasing.road.json'

/// A scratch folder of this run. The outputs of every build go into a folder of their own in it, never
/// into the fixtures. The two scenes that are too large to keep as files are written here too.
const SCRATCH = mkdtempSync(join(tmpdir(), 'moveby-diagnostics-'))
const outputs = (name: string): string => join(SCRATCH, `out-${name}`)
afterAll(() => rmSync(SCRATCH, { recursive: true, force: true }))

/// The files of a folder, by name and content, in name order. So "unchanged" also says that no
/// temporary file is left behind.
function outputsOf(folder: string): Record<string, Buffer> {
  return Object.fromEntries(
    readdirSync(folder)
      .sort()
      .map((name) => [name, readFileSync(join(folder, name))]),
  )
}

/// Run `moveby build` from the folder of the faults, with its lines captured. `compiler` stands in for
/// the language where a case needs it.
async function moveby(args: readonly string[], compiler?: SceneCompiler, cwd = FAULTS) {
  const out: string[] = []
  const err: string[] = []
  const code = await run(
    args,
    { cwd, out: (line) => out.push(line), err: (line) => err.push(line) },
    { compiler },
  )
  return { code, out, err }
}

/// The line of a fault of the check. The message is the binding's, from its one home; the detail is
/// what the build reads the place from (decision 12).
function checkLine(place: string, code: keyof typeof SCENE_MODULE_ERRORS, detail: string): string {
  return `${place}  ${code}  ${SCENE_MODULE_ERRORS[code]} (${detail})`
}

/// A WebAssembly module with nothing in it: no exports, and no host table.
const EMPTY_MODULE = new Uint8Array([0x00, 0x61, 0x73, 0x6d, 1, 0, 0, 0])

/// A scene that is one chain of `depth` `let` functions. Each takes `width` parameters and calls the
/// one before, so each call needs a stack frame for them all.
function chain(depth: number, width: number): string {
  const names = Array.from({ length: width }, (_, at) => `a${at}`)
  const calls = Array.from({ length: depth }, (_, at) => at + 1)
  return [
    'dynamic { position }',
    '',
    'out field camera_y = 2',
    `let f0 ${names.join(' ')} = a0`,
    ...calls.map((at) => `let f${at} ${names.join(' ')} = f${at - 1}(${names.join(', ')}) + 1`),
    '',
    `out field camera_x = f${depth}(${names.map(() => 'position').join(', ')}) * 0.001`,
    '',
  ].join('\n')
}

/// A scene with `count` dynamic inputs, and nothing else.
function manyInputs(count: number): string {
  return [
    `dynamic { ${Array.from({ length: count }, (_, at) => `p${at}`).join(', ')} }`,
    '',
    'out field camera_x = p0',
    'out field camera_y = 2',
    '',
  ].join('\n')
}

// ── The language ───────────────────────────────────────────────────────────────────────────────────

it('a compile error prints its file and SCENE_COMPILE and exits 1', async () => {
  const built = await moveby(['compile-error.moveby', ROAD, '--out', outputs('compile')])
  expect(built.err).toEqual(['compile-error.moveby  SCENE_COMPILE  tmie - unknown name `tmie`'])
  expect(built.code).toBe(1)
  // One build, one line on stdout: the count of the diagnostics.
  expect(built.out).toHaveLength(1)
  expect(built.out[0]).toMatch(/^\d\d:\d\d:\d\d  1 diagnostic  \d+ ms$/)

  // A syntax error has no `at`, and its message holds line breaks. One diagnostic stays one line.
  const syntax = await moveby(['syntax-error.moveby', ROAD, '--out', outputs('syntax')])
  expect(syntax.err).toHaveLength(1)
  expect(syntax.err[0]!.startsWith(
    "syntax-error.moveby  SCENE_COMPILE  Expecting: one of these possible Token sequences: 1. [let] 2. [interpolate] 3. [if] ",
  )).toBe(true)
  expect(syntax.err[0]).not.toContain('\n')
})

describe('each toWasm kind prints its code and exits 1', () => {
  it('SCENE_DEPTH: a chain of calls that costs more stack than a module has', async () => {
    // Measured on 2026-12-02 (ride d694e20): a plain chain is refused from 5177 calls on. With 24
    // parameters a call costs more stack, so this shape is refused from 1089 on. 1200 keeps a margin,
    // and it compiles in about a second where a plain chain takes three.
    writeFileSync(join(SCRATCH, 'deep.moveby'), chain(1200, 24))
    const built = await moveby(['deep.moveby', ROAD_FILE, '--out', outputs('depth')], undefined, SCRATCH)
    expect(built.err).toHaveLength(1)
    expect(built.err[0]).toMatch(
      /^deep\.moveby  SCENE_DEPTH  the costliest call path costs \d+ bytes of stack, over the bound of 248588 /,
    )
    expect(built.code).toBe(1)
  })

  it('SCENE_LIMIT: more dynamic inputs than a function of a module takes parameters', async () => {
    writeFileSync(join(SCRATCH, 'many.moveby'), manyInputs(1001))
    const built = await moveby(['many.moveby', ROAD_FILE, '--out', outputs('limit')], undefined, SCRATCH)
    expect(built.err).toEqual([
      'many.moveby  SCENE_LIMIT  too_many_params: `$fill` takes 1001 parameters, one per dynamic ' +
        'input. A module holds no function of more than 1000 parameters, so this program runs on ' +
        '`init` only.',
    ])
    expect(built.code).toBe(1)
  })

  it('SCENE_VERIFY: bytecode that breaks a rule of the verifier', async () => {
    // The compiler never writes such bytecode (the language's guide, `toWasm`), so a stand-in answers
    // for it. The code is one of the verifier's own.
    const refusing: SceneCompiler = {
      ...language,
      toWasm: () => ({
        ok: false,
        diagnostic: {
          kind: 'verify',
          code: 'stack_underflow',
          message: 'a value is read that no call put on the stack',
        },
      }),
    }
    const built = await moveby([SCENE, ROAD, ATLAS, '--out', outputs('verify')], refusing)
    expect(built.err).toEqual([
      `${SCENE}  SCENE_VERIFY  stack_underflow: a value is read that no call put on the stack`,
    ])
    expect(built.code).toBe(1)
  })
})

it('a throw from the compiler prints SCENE_INTERNAL and exits 1', async () => {
  const compileThrows: SceneCompiler = {
    ...language,
    compileSource: async () => {
      throw new TypeError('boom')
    },
  }
  expect((await moveby([SCENE, ROAD, ATLAS], compileThrows)).err).toEqual([
    `${SCENE}  SCENE_INTERNAL  compileSource threw: boom`,
  ])
  const toWasmThrows: SceneCompiler = {
    ...language,
    toWasm: () => {
      throw new RangeError('too deep to encode')
    },
  }
  const built = await moveby([SCENE, ROAD, ATLAS, '--out', outputs('internal')], toWasmThrows)
  expect(built.err).toEqual([`${SCENE}  SCENE_INTERNAL  toWasm threw: too deep to encode`])
  expect(built.code).toBe(1)
})

// ── The check of the scene ────────────────────────────────────────────────────────────────────────

describe("each checkScene code names its object's file and line", () => {
  const at = (file: string, code: keyof typeof SCENE_MODULE_ERRORS, detail: string): string =>
    checkLine(`${file}:4`, code, detail)

  it('SCENE_KIND: the object whose kind is no kind of this library', async () => {
    const built = await moveby(['kind.moveby', ROAD, '--out', outputs('kind')])
    expect(built.err).toEqual([at('kind.moveby', 'SCENE_KIND', 'banner: banner')])
  })

  it('SCENE_KIND: a kind with a wrong argument count', async () => {
    const built = await moveby(['argument-count.moveby', ROAD, '--out', outputs('arity')])
    expect(built.err).toEqual([at('argument-count.moveby', 'SCENE_KIND', 'hello: text takes one string argument')])
  })

  it('SCENE_PROPERTY: a missing property. The detail names the object', async () => {
    const built = await moveby(['missing-property.moveby', ROAD, '--out', outputs('missing')])
    expect(built.err).toEqual([at('missing-property.moveby', 'SCENE_PROPERTY', 'tree_1: roll is missing')])
  })

  it('SCENE_PROPERTY: an extra property. The detail names a leaf, and the line is the leaf\'s object', async () => {
    const built = await moveby(['extra-property.moveby', ROAD, '--out', outputs('extra')])
    expect(built.err).toEqual([
      at(
        'extra-property.moveby',
        'SCENE_PROPERTY',
        'tree_1.opacity: tree_1 takes exactly x, y, z, yaw, pitch, roll, scale, origin_x, origin_y',
      ),
    ])
  })

  it('SCENE_PROPERTY: a light with a part of yaw, pitch and cone. The detail names both lists', async () => {
    const built = await moveby(['half-beam.moveby', ROAD, '--out', outputs('half-beam')])
    const lamp = 'x, y, z, radius, color_r, color_g, color_b, glow'
    expect(built.err).toEqual([
      at('half-beam.moveby', 'SCENE_PROPERTY', `tower: a lamp takes exactly ${lamp}; a beam takes exactly ${lamp}, yaw, pitch, cone`),
    ])
  })

  it('SCENE_ASSET: an image whose argument is a number, not an asset', async () => {
    const built = await moveby(['literal-asset.moveby', ROAD, '--out', outputs('literal')])
    expect(built.err).toEqual([
      at('literal-asset.moveby', 'SCENE_ASSET', 'tree_1: image takes an asset of the moveby.asset.* group'),
    ])
  })

  it('SCENE_ASSET: an image in a file that the scene moves in. The line names that file', async () => {
    // The resolver read `part.moveby` from disk, and the manifest labels it by its name: the label is
    // resolved to the file the build read.
    const built = await moveby(['computed/main.moveby', ROAD, '--out', outputs('computed')])
    expect(built.err).toEqual([
      checkLine('computed/part.moveby:3', 'SCENE_ASSET', 'c.board: image takes an asset of the moveby.asset.* group'),
    ])
    expect(built.code).toBe(1)
  })

  it("SCENE_NAME: an out field that is no camera value. It is no object, so the file alone", async () => {
    const built = await moveby(['helper-field.moveby', ROAD, '--out', outputs('helper')])
    expect(built.err).toEqual([checkLine('helper-field.moveby', 'SCENE_NAME', 'near')])
  })

  it('SCENE_NAME: an out field that a moved file brings. The file alone', async () => {
    const built = await moveby(['moved/main.moveby', ROAD, '--out', outputs('moved')])
    expect(built.err).toEqual([checkLine('moved/main.moveby', 'SCENE_NAME', 'a.gap')])
  })

  it('SCENE_POSITION prints the file only', async () => {
    const built = await moveby(['no-position.moveby', ROAD, '--out', outputs('position')])
    expect(built.err).toEqual([checkLine('no-position.moveby', 'SCENE_POSITION', 'dynamic { time }')])
    expect(built.code).toBe(1)
  })

  it('SCENE_HOST: a module with no host table. The file alone', async () => {
    // The compiler always writes the table, so a stand-in gives a module without one.
    const noTable: SceneCompiler = { ...language, toWasm: () => ({ ok: true, bytes: EMPTY_MODULE }) }
    const built = await moveby([SCENE, ROAD, ATLAS, '--out', outputs('host')], noTable)
    expect(built.err).toEqual([
      checkLine(SCENE, 'SCENE_HOST', 'the module has no moveby.host section'),
    ])
    expect(built.code).toBe(1)
  })
})

// ── The road, the atlas and the font ──────────────────────────────────────────────────────────────

it('a road error prints its JSON path and exits 1', async () => {
  const built = await moveby([SCENE, REFUSED_ROAD, ATLAS, '--out', outputs('road')])
  expect(built.err).toEqual([
    `${REFUSED_ROAD}#/lanes/2/from  CHANGE_ORDER  300 is not greater than the \`from\` before it`,
  ])
  expect(built.code).toBe(1)
  // A road that is not JSON is a fault of its shape: the code of its schema, at the root.
  const notJson = await moveby([SCENE, 'road.not-json.json', ATLAS, '--out', outputs('road-json')])
  expect(notJson.err[0]!.startsWith('road.not-json.json#/  ROAD_SCHEMA  is not JSON: ')).toBe(true)
  expect(notJson.code).toBe(1)
})

it('a bad atlas.json prints ATLAS_SCHEMA with its JSON path and exits 1', async () => {
  const built = await moveby([SCENE, ROAD, 'atlas.bad.json', '--out', outputs('atlas')])
  expect(built.err).toEqual(['atlas.bad.json#/sprites/cols  ATLAS_SCHEMA  must be >= 1'])
  expect(built.code).toBe(1)
})

it('a bad font file prints FONT_SCHEMA with its JSON path and exits 1', async () => {
  const built = await moveby([SCENE, ROAD, 'atlas.font.missing.json', '--out', outputs('font')])
  // The validator's fault is at the key, not at the object that lacks it (the reader's rule).
  expect(built.err).toEqual(['font.missing.json#/common/scaleW  FONT_SCHEMA  is missing "scaleW"'])
  expect(built.code).toBe(1)
})

it('each other way a font file can be wrong names its place', async () => {
  const cases: readonly [atlas: string, line: RegExp][] = [
    ['atlas.font.bad.json', /^font\.bad\.json#\/chars\/3\/width  FONT_SCHEMA  must be integer$/],
    [
      'atlas.font.two-pages.json',
      /^font\.two-pages\.json#\/pages  FONT_SCHEMA  must NOT have more than 1 items$/,
    ],
    ['atlas.font.not-json.json', /^font\.not-json\.json#\/  FONT_SCHEMA  is not JSON: /],
    ['atlas.font.absent.json', /^no-such-font\.json  FONT_SCHEMA  cannot read the file: ENOENT$/],
  ]
  for (const [atlas, line] of cases) {
    const built = await moveby([SCENE, ROAD, atlas, '--out', outputs('fonts')])
    expect(built.err.length, atlas).toBe(1)
    expect(built.err[0], atlas).toMatch(line)
    expect(built.code, atlas).toBe(1)
  }
})

it('a font that the schema holds and the engine refuses has the code of the engine', async () => {
  // The one refusal of the engine that a build can reach: an atlas side that is not a power of two.
  // The message is the binding's, from its one home.
  const built = await moveby([SCENE, ROAD, 'atlas.font.non-pot.json', '--out', outputs('non-pot')])
  expect(built.err).toEqual([`font.non-pot.json  WIRE_GLYPH_METRIC  ${CORE_ERRORS.WIRE_GLYPH_METRIC}`])
  expect(built.code).toBe(1)
})

// ── The parts of the atlas that a need asks for ───────────────────────────────────────────────────

it('an asset with no atlas.json prints ATLAS_MISSING, names the asset and exits 1', async () => {
  const built = await moveby([SCENE, ROAD, '--out', outputs('no-atlas')])
  expect(built.err).toEqual([
    `${SCENE}:9  ATLAS_MISSING  the image "tree_1" binds the asset "tree", which needs "sprites" in atlas.json: no atlas.json was given`,
  ])
  expect(built.code).toBe(1)
})

it('a sign with an atlas.json that has no font prints ATLAS_MISSING and exits 1', async () => {
  const built = await moveby([SCENE, ROAD, 'atlas.no-font.json', '--out', outputs('no-font')])
  expect(built.err).toEqual([
    `${SCENE}:15  ATLAS_MISSING  the sign "hello" needs a font, which needs "font" in atlas.json: the file does not have it`,
  ])
  expect(built.code).toBe(1)
})

it('a field tile with no atlas.json prints ATLAS_MISSING at its place in the road', async () => {
  const built = await moveby(['plain.moveby', EXAMPLE, '--out', outputs('no-fields')])
  expect(built.err).toEqual([
    `${EXAMPLE}#/fields/along/0/left  ATLAS_MISSING  the road names the tile "grass" on the left, which needs "fields" in atlas.json: no atlas.json was given`,
  ])
  expect(built.code).toBe(1)
})

// ── The arguments, and the outputs ────────────────────────────────────────────────────────────────

it('a bad argument exits 2', async () => {
  expect(await moveby([SCENE])).toEqual({
    code: 2,
    out: [],
    err: ['moveby build: a scene file and a road file are required', USAGE],
  })
  const cases: readonly [args: readonly string[], why: string][] = [
    [['a', 'b', 'c', 'd'], 'moveby build: one file too many: d'],
    [['a', 'b', '--wat'], 'moveby build: unknown option --wat'],
    [['a', 'b', '--out'], 'moveby build: --out needs a folder'],
  ]
  for (const [args, why] of cases) {
    const built = await moveby(args)
    expect(built.err[0], why).toBe(why)
    expect(built.code, why).toBe(2)
    // Nothing ran: no line of a build.
    expect(built.out, why).toEqual([])
  }
  // A named file that is not there is a usage error too. A build was tried, so it says its line.
  const missing = await moveby(['no-such.moveby', ROAD])
  expect(missing.err[0]).toBe('moveby build: cannot read no-such.moveby: ENOENT')
  expect(missing.out).toHaveLength(1)
  expect(missing.out[0]).toMatch(/^\d\d:\d\d:\d\d  not built: a file cannot be read  \d+ ms$/)
  expect(missing.code).toBe(2)
})

it('after an error the previous outputs are unchanged', async () => {
  const out = outputs('unchanged')
  expect((await moveby([SCENE, ROAD, ATLAS, '--out', out])).code).toBe(0)
  const good = outputsOf(out)
  expect(Object.keys(good)).toEqual(['scene.wasm', 'track.bin', 'track.d.ts'])

  // A fault in a later stage each time: the scene, the road, then the atlas.
  const failures: readonly (readonly string[])[] = [
    ['compile-error.moveby', ROAD],
    [SCENE, 'road.not-json.json', ATLAS],
    [SCENE, ROAD, 'atlas.no-font.json'],
  ]
  for (const args of failures) {
    const built = await moveby([...args, '--out', out])
    expect(built.code, args.join(' ')).toBe(1)
    // The same three files, and no fourth: no temporary file is left behind.
    expect(outputsOf(out)).toEqual(good)
  }
})

it('a scene with no asset and no sign builds from two inputs', async () => {
  const out = outputs('plain')
  const built = await moveby(['plain.moveby', ROAD, '--out', out])
  expect(built.err).toEqual([])
  expect(built.code).toBe(0)
  expect(Object.keys(outputsOf(out))).toEqual(['scene.wasm', 'track.bin', 'track.d.ts'])
})

it('the entry reads the subcommand, and exits with the code of the build', async () => {
  const entry = fileURLToPath(new URL('../src/cli.ts', import.meta.url))
  const good = Bun.spawnSync([process.execPath, entry, 'build', SCENE, ROAD, ATLAS, '--out', outputs('entry')], {
    cwd: FAULTS,
  })
  expect(good.exitCode).toBe(0)
  expect(good.stderr.toString()).toBe('')
  expect(Object.keys(outputsOf(outputs('entry')))).toEqual(['scene.wasm', 'track.bin', 'track.d.ts'])

  const bad = Bun.spawnSync([process.execPath, entry, 'bild', 'a', 'b'], { cwd: FAULTS })
  expect(bad.exitCode).toBe(2)
  expect(bad.stderr.toString().split('\n')[0]).toBe('moveby: unknown command "bild"')

  const fault = Bun.spawnSync([process.execPath, entry, 'build', 'compile-error.moveby', ROAD, '--out', outputs('entry-fault')], {
    cwd: FAULTS,
  })
  expect(fault.exitCode).toBe(1)
  expect(fault.stderr.toString().trim()).toBe('compile-error.moveby  SCENE_COMPILE  tmie - unknown name `tmie`')
})
