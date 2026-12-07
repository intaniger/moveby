// The shaders of an UNLIT scene (light-sources.md): every shader file that existed before the light, with
// its `#ifdef LIGHTS` blocks and its comments removed, equals the file of the base commit `4c08bea`. So a
// scene without `lighting()` compiles the code it always compiled, and both GL goldens hold with no bless.
//
// The base is pinned here as hashes. A shallow clone cannot read an old commit, and this suite runs in
// one (CI): a hash names the file that moved, and the failure message shows what it compiles to now.
//
// No headless test compiles GLSL. So this file also pins what a compile error would otherwise hide: the
// uniforms the binding looks up by name are declared by a shader.
import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'bun:test'

const SHADERS = new URL('../src/shaders/', import.meta.url)
const SOURCE = new URL('../src/', import.meta.url)

/// The shader files of the base commit, by the hash of what an unlit scene compiles.
const BASE: Readonly<Record<string, string>> = {
  'backdrop.frag.glsl': 'ab69506d4d239256e8bf088635043a0e38b381f78d8722dd2753b1ff31c883bb',
  'backdrop.vert.glsl': 'e11bbe2d3d54544ae27e29b1d6f7de4f7b05601b7e8f81d95a679daca0258321',
  'field-atlas.frag.glsl': 'f83d636b1854a84d921eec0140200698dccaae1cc3b5ffeb0fd90997d2164c86',
  'field.frag.glsl': '664956273180fc0129ff365a59b5ccf3f3b45afaa1a1bce33008908ebf22e81c',
  'field.vert.glsl': '2441feb5df3f7f5f53d1860b87177f5705072ec4ab4c654bdec3090c9c08894f',
  'road.frag.glsl': '0501ac023c30e38b35bb5b11ee0f372ae2036f160350dd3b2140815b3910bc9e',
  'road.vert.glsl': '6adcac60eb0e9c3934bebd9751a7c91efd0addcbe63bd8050081d9cfe59a1bb9',
  'scenery.frag.glsl': 'd1f17c3756aa20d6040f2de971ba1ce6897b235f43ddee053fc5e78b9c0a02fd',
  'scenery.vert.glsl': 'db65f383b65ab1ec3447f14c3293a54336a638590bff6391da3592f865270d16',
  'sky.frag.glsl': 'eb34336b88c3634c08935d2e0a27868b05a8dddeb9b607aa05a8cd0fb51520e2',
  'sky.vert.glsl': 'b898f9d73f2de696972e01b94727576f7e25e6ceb0581da1bfa631cbba5a8527',
  'text.frag.glsl': '9a7197e19e351b2bb05845eedd384a240c5a886b6ea2a9129991a6a7b3b4aa55',
  'text.vert.glsl': '266c5f767057d37bff488a90223163b35a4f170336bca39137952aa6bd7aa618',
}

/// The shader files the light brought: no base to equal. A file that is in neither list is new, and a
/// file of the base that is gone was deleted: both are a change this test must hear of first.
const OF_THE_LIGHT = ['glow.frag.glsl', 'glow.vert.glsl', 'light.glsl']

/// A shader as an UNLIT scene compiles it: its `#ifdef LIGHTS … #endif` blocks gone, its comments gone,
/// its blank lines gone, the whitespace at a line's end gone.
function unlitSource(source: string): string {
  const lines: string[] = []
  let depth = 0 // inside an `#ifdef LIGHTS` block, and any `#if` nested in it
  for (const raw of source.split('\n')) {
    const line = raw.trim()
    if (depth > 0) {
      if (line.startsWith('#if')) depth++
      else if (line === '#endif') depth--
      continue
    }
    if (line === '#ifdef LIGHTS') {
      depth = 1
      continue
    }
    const code = raw.replace(/\/\/.*$/, '').trimEnd()
    if (code.trim() !== '') lines.push(code)
  }
  return lines.join('\n')
}

const sha = (text: string) => createHash('sha256').update(text).digest('hex')

describe('the shaders of an unlit scene', () => {
  const files = readdirSync(SHADERS).filter((name) => name.endsWith('.glsl')).sort()

  it('are the files of the base, and the light’s own', () => {
    expect(files).toEqual([...Object.keys(BASE), ...OF_THE_LIGHT].sort())
  })

  for (const [name, hash] of Object.entries(BASE)) {
    it(`${name}, without its LIGHTS blocks and comments, is the base file`, () => {
      const unlit = unlitSource(readFileSync(new URL(name, SHADERS), 'utf8'))
      // The message shows what the file compiles to for an unlit scene, so a diff is one glance away.
      expect(sha(unlit), `${name} as an unlit scene compiles it:\n${unlit}\n`).toBe(hash)
    })
  }
})

describe('the uniforms the binding looks up', () => {
  /// Every source file of the binding, and of its passes.
  function sourcesOf(folder: URL): string[] {
    return readdirSync(folder, { recursive: true })
      .map((path) => join(folder.pathname, path))
      .filter((path) => path.endsWith('.ts'))
      .map((path) => readFileSync(path, 'utf8'))
  }

  it('are each declared by a shader', () => {
    const declared = new Set<string>()
    for (const name of readdirSync(SHADERS)) {
      for (const match of readFileSync(new URL(name, SHADERS), 'utf8').matchAll(/\buniform\s+\w+\s+(u_\w+)/g)) {
        declared.add(match[1]!)
      }
    }
    const looked = new Set<string>()
    for (const source of sourcesOf(SOURCE)) {
      for (const match of source.matchAll(/getUniformLocation\([^,]+,\s*"(u_\w+)"\)/g)) looked.add(match[1]!)
    }
    // The scan has a subject: a binding that looks nothing up would pass with no shader declaring one.
    expect(looked.size).toBeGreaterThan(5)
    expect([...looked].filter((name) => !declared.has(name))).toEqual([])
  })
})
