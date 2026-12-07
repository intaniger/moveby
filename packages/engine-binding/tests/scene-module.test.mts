// The scene module's reader, its check and its gather plan (scene-wasm-handoff Phase 1), against
// committed fixtures that the language's own compiler made, named by its own reader:
// tests/fixtures/scene-modules.json. Rebuild them with
//
//   bun run packages/engine-binding/scripts/rebuild-scene-fixtures.ts
//
// No test here needs the language. The fixtures are data (decision 72).
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'bun:test'
import { MovebyError } from '@repo/engine-binding/scene'
import {
  type HostTable, checkScene, readHostTable, trackTypes,
} from '@repo/engine-binding/scene-module'

interface Fixture {
  readonly about: string
  readonly dynamic: string[]
  readonly using: string[]
  readonly outOffset: number
  readonly leaves: string[]
  readonly objects: HostTable['objects']
  /// The custom section `moveby.host`, base64.
  readonly host: string
}

/// What the language's own reader makes of a fixture's section: the fields this library keeps.
function languageView(fixture: Fixture): HostTable {
  const { dynamic, using, outOffset, leaves, objects } = fixture
  return { version: 2, dynamic, using, outOffset, leaves, objects }
}

const FILE = JSON.parse(readFileSync(new URL('./fixtures/scene-modules.json', import.meta.url), 'utf8'))
const FIXTURES: Readonly<Record<string, Fixture>> = FILE.fixtures

/// The scenes this library can draw. Every other fixture is one fault.
const LEGAL = ['guide', 'reverse-order', 'labels-only', 'moved', 'moved-group', 'nested-inputs', 'faults', 'nan-camera', 'no-camera', 'lighting', 'lamps', 'beam']
/// The light's colour slots at the end of the block of a scene that writes a light value (light-sources.md).
const LIGHT_COLOUR_SLOTS = 6
const LIGHT_RECORD_SLOTS = 11
/// An object's record, then a label's, in the engine's order. A light's record is 11 slots: lighting.test.mts
/// pins it.
const IMAGE = ['x', 'y', 'z', 'yaw', 'pitch', 'roll', 'scale', 'origin_x', 'origin_y']
const LABEL = ['x', 'y', 'z', 'yaw', 'height', 'alpha', 'color_r', 'color_g', 'color_b']
/// A slot no leaf feeds: an asset size, or a camera field the scene does not declare.
const NO_LEAF = '—'

function hostOf(name: string): Uint8Array {
  return new Uint8Array(Buffer.from(FIXTURES[name]!.host, 'base64'))
}

/// The fault of a check that must fail: its error, with the code and the detail a person reads.
function faultOf(check: () => unknown): MovebyError {
  try {
    check()
  } catch (error) {
    expect(error).toBeInstanceOf(MovebyError)
    return error as MovebyError
  }
  throw new Error('the check passed where it must fail')
}

/// The fault of a fixture's table.
const faultOn = (name: string): MovebyError => faultOf(() => planOf(name))

/// What each slot of the value block gathers, by leaf path: the gather plan, read aloud.
function slotPaths(name: string): string[] {
  const table = readHostTable(hostOf(name))
  const { map } = checkScene(table)
  return Array.from(map, (leaf) => (leaf < 0 ? NO_LEAF : table.leaves[leaf]!))
}

const planOf = (name: string) => checkScene(readHostTable(hostOf(name)))

describe('the host table reader', () => {
  for (const [name, fixture] of Object.entries(FIXTURES)) {
    it(`reads ${name} as the language's own reader does`, () => {
      expect(readHostTable(hostOf(name))).toEqual(languageView(fixture))
    })
  }

  it('reads a section through a view that starts inside its buffer', () => {
    const host = hostOf('guide')
    const padded = new Uint8Array(host.length + 2)
    padded.set(host, 1)
    expect(readHostTable(padded.subarray(1, 1 + host.length))).toEqual(languageView(FIXTURES.guide!))
  })

  it('stops at another version with SCENE_HOST', () => {
    const host = hostOf('guide')
    host[0] = 3 // the table's first byte is its version
    const error = faultOf(() => readHostTable(host))
    expect(error.code).toBe('SCENE_HOST')
    expect(error.message).toContain('version 3, this reader reads 2')
  })

  it('stops at a stream that ends early, or that holds trailing bytes', () => {
    const host = hostOf('guide')
    const broken: Array<[Uint8Array, string]> = [
      [host.subarray(0, host.length - 1), 'ends early'],
      [new Uint8Array(0), 'ends early'],
      [new Uint8Array([...host, 0]), 'trailing bytes'],
    ]
    for (const [section, detail] of broken) {
      const error = faultOf(() => readHostTable(section))
      expect(error.code).toBe('SCENE_HOST')
      expect(error.message).toContain(detail)
    }
  })
})

describe('the check', () => {
  it('SCENE_POSITION: no dynamic input named position', () => {
    const error = faultOn('no-position')
    expect(error.code).toBe('SCENE_POSITION')
    expect(error.message).toContain('(dynamic { time })')
  })

  it('SCENE_KIND: a call name that is no kind of this library, though its id moved', () => {
    const error = faultOn('unknown-kind')
    expect(error.code).toBe('SCENE_KIND')
    expect(error.message).toContain('(banner: banner)')
  })

  it('SCENE_KIND: a wrong argument count', () => {
    const error = faultOn('argument-count')
    expect(error.code).toBe('SCENE_KIND')
    expect(error.message).toContain('hello: text takes one string argument')
  })

  it('SCENE_PROPERTY: a missing property', () => {
    const error = faultOn('missing-property')
    expect(error.code).toBe('SCENE_PROPERTY')
    expect(error.message).toContain('(tree_1: roll is missing)')
  })

  it('SCENE_PROPERTY: an extra property', () => {
    const error = faultOn('extra-property')
    expect(error.code).toBe('SCENE_PROPERTY')
    expect(error.message).toContain('tree_1.opacity: tree_1 takes exactly')
  })

  it('SCENE_ASSET: an image whose argument is a literal', () => {
    const error = faultOn('literal-asset')
    expect(error.code).toBe('SCENE_ASSET')
    expect(error.message).toContain('(tree_1: image takes an asset')
  })

  it('SCENE_ASSET: an image argument that with computes, a word past the using range', () => {
    const error = faultOn('computed-asset')
    expect(error.code).toBe('SCENE_ASSET')
    expect(error.message).toContain('(c.board: image takes an asset')
  })

  it('SCENE_NAME: an out field that helps the scene, and no camera value', () => {
    const error = faultOn('helper-field')
    expect(error.code).toBe('SCENE_NAME')
    expect(error.message).toContain('(near)')
  })

  it('SCENE_NAME: an out field that a moved file brings', () => {
    const error = faultOn('moved-field')
    expect(error.code).toBe('SCENE_NAME')
    expect(error.message).toContain('(a.gap)')
  })

  it('SCENE_HOST: a table of another version, or whose object sits outside out[]', () => {
    const guide = readHostTable(hostOf('guide'))
    const version = faultOf(() => checkScene({ ...guide, version: 1 }))
    expect(version.code).toBe('SCENE_HOST')
    expect(version.message).toContain('version 1, this reader reads 2')

    const [tree, ...rest] = guide.objects
    const outside = faultOf(() =>
      checkScene({ ...guide, objects: [{ ...tree!, firstLeaf: guide.leaves.length }, ...rest] }),
    )
    expect(outside.code).toBe('SCENE_HOST')
    expect(outside.message).toContain('tree_1 does not cover a range of its own in out[]')
  })
})

describe('the gather plan', () => {
  it('the guide scene gives the canonical plan: the pivot and the colour end their record', () => {
    expect(slotPaths('guide')).toEqual([
      'camera_x', 'camera_y', NO_LEAF, NO_LEAF,
      'tree_1.x', 'tree_1.y', 'tree_1.z', 'tree_1.yaw', 'tree_1.pitch', 'tree_1.roll',
      'tree_1.scale', 'tree_1.origin_x', 'tree_1.origin_y',
      'hello.x', 'hello.y', 'hello.z', 'hello.yaw', 'hello.height', 'hello.alpha',
      'hello.color_r', 'hello.color_g', 'hello.color_b',
    ])
    const plan = planOf('guide')
    expect(plan.assets).toEqual(['tree'])
    expect(plan.objects).toEqual([{ name: 'tree_1', assetSlot: 2 }]) // the word of `moveby.asset.tree`
    expect(plan.labels).toEqual([{ name: 'hello', text: 'HELLO' }])
  })

  for (const name of LEGAL) {
    it(`${name}: gathers each slot from the leaf of its own property`, () => {
      const plan = planOf(name)
      const paths = slotPaths(name)
      expect(paths.slice(0, 2).every((path) => path === NO_LEAF || path.startsWith('camera_'))).toBe(true)
      const records = [
        ...plan.objects.map((object) => [object.name, IMAGE] as const),
        ...plan.labels.map((label) => [label.name, LABEL] as const),
      ]
      let slot = 2 + plan.assets.length * 2
      for (const [owner, properties] of records) {
        expect(paths.slice(slot, slot + properties.length)).toEqual(properties.map((p) => `${owner}.${p}`))
        slot += properties.length
      }
      // The light slice, when the scene writes a light value: six colour slots after every record, then
      // each light's record.
      const lightSlots = LIGHT_COLOUR_SLOTS + plan.lights.length * LIGHT_RECORD_SLOTS
      expect(paths).toHaveLength(slot + (plan.lighting ? lightSlots : 0))
    })
  }

  it('the source order of the properties does not change the block', () => {
    expect(slotPaths('reverse-order')).toEqual(slotPaths('guide'))
  })

  it('keys a kind by its name, never its id: with labels only, text is id 0', () => {
    const table = readHostTable(hostOf('labels-only'))
    expect(table.objects[0]!.kind.id).toBe(0)
    const plan = checkScene(table)
    expect(plan.objects).toEqual([])
    expect(plan.labels.map((label) => label.text)).toEqual(['EXIT'])
  })

  it('an absent camera field leaves its slot to the default seat', () => {
    expect(slotPaths('labels-only').slice(0, 2)).toEqual(['camera_x', NO_LEAF])
  })

  // `moved` passes the asset through under a new name (`look`); `moved-group` passes the group.
  for (const [name, owner] of [['moved', 'a.board'], ['moved-group', 'b.board']] as const) {
    it(`${name}: an object behind move … as a, its asset word in the using range`, () => {
      const table = readHostTable(hostOf(name))
      const [object] = planOf(name).objects
      expect(object!.name).toBe(owner)
      expect(slotPaths(name).slice(4, 13)).toEqual(IMAGE.map((p) => `${owner}.${p}`))
      // `in[]` holds the dynamic inputs first: the using range starts after them.
      expect(object!.assetSlot).toBeGreaterThanOrEqual(table.dynamic.length)
      expect(object!.assetSlot).toBeLessThan(table.dynamic.length + table.using.length)
    })
  }
})

describe('track.d.ts', () => {
  it('types the dynamic inputs and the using inputs outside moveby.asset, a dotted path as a nested type', () => {
    expect(trackTypes(readHostTable(hostOf('nested-inputs')))).toEqual(
      [
        '// Generated by moveby from the scene module. Do not edit: build the scene again.',
        '',
        '/** The dynamic inputs, one number each per frame: `scene.draw(dynamic)`. */',
        'export interface SceneDynamic {',
        '  position: number;',
        '  camera: {',
        '    x: number;',
        '  };',
        '}',
        '',
        '/** The using inputs the page gives once: `loadTrack(trackBytes, sceneBytes, { using })`. An asset is not among them: `asset()` declares it. */',
        'export interface SceneUsing {',
        '  lamp: {',
        '    start: number;',
        '  };',
        '}',
        '',
      ].join('\n'),
    )
  })

  it('leaves the assets out, and an empty interface when the scene has no other using input', () => {
    const text = trackTypes(readHostTable(hostOf('guide')))
    expect(text).toContain('export interface SceneDynamic {\n  position: number;\n  time: number;\n}')
    expect(text).toContain('export interface SceneUsing {\n}')
    // `{\n}` is an empty body: the scene's one asset, `moveby.asset.tree`, is no member here.
    expect(text).not.toContain('tree')
  })
})
