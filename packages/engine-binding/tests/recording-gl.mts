// A WebGL context that writes down every call, one line each. GL objects are named by what they ARE,
// never by the order they were made in, so two renderers that do the same GL work record the same lines
// even if they build their passes in a different order:
//
//   program   its two shader files           buffer    what its first bufferData put in it
//   texture   the image uploaded into it     uniform   its program and its name
//   attribute a location per program, 0, 1, 2 … in the order asked (each program has its own, as in GL)
//
// Names can arrive after the first call that uses an object (a buffer is bound before it is filled), so
// the lines are rendered at the end, not as the calls happen.
import backdropFrag from '../src/shaders/backdrop.frag.glsl'
import backdropVert from '../src/shaders/backdrop.vert.glsl'
import fieldAtlasFrag from '../src/shaders/field-atlas.frag.glsl'
import fieldFrag from '../src/shaders/field.frag.glsl'
import fieldVert from '../src/shaders/field.vert.glsl'
import glowFrag from '../src/shaders/glow.frag.glsl'
import glowVert from '../src/shaders/glow.vert.glsl'
import lightGlsl from '../src/shaders/light.glsl'
import roadFrag from '../src/shaders/road.frag.glsl'
import roadVert from '../src/shaders/road.vert.glsl'
import sceneryFrag from '../src/shaders/scenery.frag.glsl'
import sceneryVert from '../src/shaders/scenery.vert.glsl'
import skyFrag from '../src/shaders/sky.frag.glsl'
import skyVert from '../src/shaders/sky.vert.glsl'
import textFrag from '../src/shaders/text.frag.glsl'
import textVert from '../src/shaders/text.vert.glsl'

const SHADER_FILES = new Map<string, string>([
  [fieldAtlasFrag, 'field-atlas.frag'], [fieldFrag, 'field.frag'], [fieldVert, 'field.vert'],
  [roadFrag, 'road.frag'], [roadVert, 'road.vert'], [sceneryFrag, 'scenery.frag'],
  [sceneryVert, 'scenery.vert'], [skyFrag, 'sky.frag'], [skyVert, 'sky.vert'],
  [textFrag, 'text.frag'], [textVert, 'text.vert'], [backdropFrag, 'backdrop.frag'], [backdropVert, 'backdrop.vert'],
  [glowFrag, 'glow.frag'], [glowVert, 'glow.vert'],
])

/// The file a shader source comes from. A LIT scene's source (light-sources.md) carries `#define LIGHTS N`
/// in front, and a world pass's fragment carries light.glsl after it: that file's name gets `(lit)`.
function shaderFile(source: string): string {
  const file = SHADER_FILES.get(source)
  if (file) return file
  const stripped = source.replace(/^#define LIGHTS \d+\n/, '')
  const base = SHADER_FILES.get(stripped.startsWith(lightGlsl) ? stripped.slice(lightGlsl.length) : stripped)
  if (stripped === source || !base) throw new Error('a shader source this spy does not know')
  return `${base}(lit)`
}

// The real WebGL 1 values, so every constant is distinct and bit masks still combine.
const CONSTANTS = {
  VERTEX_SHADER: 0x8b31, FRAGMENT_SHADER: 0x8b30, COMPILE_STATUS: 0x8b81, LINK_STATUS: 0x8b82,
  ARRAY_BUFFER: 0x8892, ELEMENT_ARRAY_BUFFER: 0x8893, STATIC_DRAW: 0x88e4, DYNAMIC_DRAW: 0x88e8,
  FLOAT: 0x1406, UNSIGNED_BYTE: 0x1401, UNSIGNED_SHORT: 0x1403, TRIANGLES: 0x0004,
  COLOR_BUFFER_BIT: 0x4000, DEPTH_BUFFER_BIT: 0x0100, DEPTH_TEST: 0x0b71, LEQUAL: 0x0203,
  SCISSOR_TEST: 0x0c11, BLEND: 0x0be2, SRC_ALPHA: 0x0302, ONE_MINUS_SRC_ALPHA: 0x0303,
  TEXTURE_2D: 0x0de1, TEXTURE0: 0x84c0, RGB: 0x1907, RGBA: 0x1908, ALPHA: 0x1906,
  TEXTURE_WRAP_S: 0x2802, TEXTURE_WRAP_T: 0x2803, TEXTURE_MIN_FILTER: 0x2801, TEXTURE_MAG_FILTER: 0x2800,
  REPEAT: 0x2901, CLAMP_TO_EDGE: 0x812f, NEAREST: 0x2600, LINEAR_MIPMAP_LINEAR: 0x2703,
  ONE: 1, LINEAR: 0x2601, MAX_TEXTURE_SIZE: 0x0d33, UNPACK_PREMULTIPLY_ALPHA_WEBGL: 0x9241,
  MAX_FRAGMENT_UNIFORM_VECTORS: 0x8b4d,
} as const

/// Calls with no effect on naming: recorded as they come.
const PLAIN_CALLS = [
  'viewport', 'clearColor', 'clear', 'enable', 'disable', 'scissor', 'depthMask', 'blendFunc',
  'depthFunc', 'uniform1f', 'uniform1i', 'uniform3f', 'uniform3fv', 'uniform4f',
  'vertexAttribPointer', 'compileShader', 'linkProgram', 'deleteShader',
  'generateMipmap', 'texParameteri', 'activeTexture', 'bufferSubData', 'uniform4fv', 'pixelStorei',
  'texSubImage2D',
] as const

/// A stand-in image whose name labels the texture it is uploaded into. 256 × 256: a LOADED,
/// power-of-two image — what every real page passes (the mipmapped uploads reject anything else).
export function image(name: string): TexImageSource {
  return { imageName: name, width: 256, height: 256 } as unknown as TexImageSource
}

class SkyBitmap {
  constructor(readonly imageName: string, readonly width: number, readonly height: number) {}
}

/// A stand-in sky image. `createScene` rejects a plain object as a sky, because a browser image never is
/// one, so this one is a class instance.
export function skyImage(name: string, width = 2048, height = 512): TexImageSource {
  return new SkyBitmap(name, width, height) as unknown as TexImageSource
}

function digest(text: string): string {
  let hash = 0x811c9dc5 // FNV-1a
  for (let i = 0; i < text.length; i++) hash = Math.imul(hash ^ text.charCodeAt(i), 0x01000193) >>> 0
  return hash.toString(16).padStart(8, '0')
}

export function makeRecordingGl(canvas: unknown, { maxTextureSize = 4096, maxFragmentUniformVectors = 1024 } = {}) {
  const calls: Array<{ name: string; args: unknown[] }> = []
  const names = new Map<unknown, string>()
  const enabledArrays = new Set<number>()
  const shaderFiles = new Map<object, string>()
  const programShaders = new Map<object, string[]>()
  const attributes = new Map<object, Map<string, number>>()
  const boundBuffer = new Map<number, object>()
  let boundTexture: object | null = null
  let currentProgram: object | null = null
  const draws: Array<{ program: string; enabled: number[]; read: number[] }> = []

  // A typed array argument is copied at the call: the real engine's views alias WebAssembly memory, which the
  // next frame overwrites (and a memory grow empties), so a line rendered later would show another frame's bytes.
  const frozen = (arg: unknown) => (ArrayBuffer.isView(arg) && 'slice' in arg ? (arg as Float32Array).slice() : arg)
  const log = (name: string, ...args: unknown[]) => calls.push({ name, args: args.map(frozen) })

  const show = (value: unknown): string => {
    const named = names.get(value)
    if (named) return named
    if (ArrayBuffer.isView(value)) {
      const items = Array.from(value as unknown as ArrayLike<number>).join(',')
      const length = (value as unknown as ArrayLike<number>).length
      const kind = value.constructor.name
      return length > 24 ? `${kind}(${length})#${digest(items)}` : `${kind}[${items}]`
    }
    if (value && typeof value === 'object' && 'imageName' in value) return String(value.imageName)
    return JSON.stringify(value)
  }
  const render = () => calls.map((c) => `${c.name}(${c.args.map(show).join(', ')})`)

  const gl: Record<string, unknown> = { ...CONSTANTS, canvas }
  for (const name of PLAIN_CALLS) gl[name] = (...args: unknown[]) => log(name, ...args)

  Object.assign(gl, {
    useProgram: (program: object) => {
      currentProgram = program
      log('useProgram', program)
    },
    drawElements: (...args: unknown[]) => {
      draws.push({
        program: names.get(currentProgram) ?? 'no program',
        enabled: [...enabledArrays].sort((a, b) => a - b),
        read: [...(attributes.get(currentProgram!)?.values() ?? [])].sort((a, b) => a - b),
      })
      log('drawElements', ...args)
    },
    createShader: () => ({}),
    shaderSource: (shader: object, source: string) => {
      shaderFiles.set(shader, shaderFile(source))
    },
    getShaderParameter: () => true,
    getShaderInfoLog: () => '',
    createProgram: () => ({}),
    attachShader: (program: object, shader: object) => {
      const files = [...(programShaders.get(program) ?? []), shaderFiles.get(shader)!]
      programShaders.set(program, files)
      names.set(program, `program<${files.join('+')}>`)
    },
    getProgramParameter: () => true,
    getProgramInfoLog: () => '',
    getAttribLocation: (program: object, attribute: string) => {
      const known = attributes.get(program) ?? new Map<string, number>()
      attributes.set(program, known)
      if (!known.has(attribute)) known.set(attribute, known.size)
      return known.get(attribute)!
    },
    getUniformLocation: (program: object, uniform: string) => {
      const location = {}
      names.set(location, `${names.get(program)}.${uniform}`)
      return location
    },
    createBuffer: () => ({}),
    bindBuffer: (target: number, buffer: object) => {
      boundBuffer.set(target, buffer)
      log('bindBuffer', target, buffer)
    },
    bufferData: (target: number, data: unknown, usage: number) => {
      const buffer = boundBuffer.get(target)!
      if (!names.has(buffer)) names.set(buffer, `buffer<${target}:${show(data)}>`)
      log('bufferData', target, data, usage)
    },
    enableVertexAttribArray: (location: number) => {
      enabledArrays.add(location)
      log('enableVertexAttribArray', location)
    },
    disableVertexAttribArray: (location: number) => {
      enabledArrays.delete(location)
      log('disableVertexAttribArray', location)
    },
    createTexture: () => ({}),
    bindTexture: (target: number, texture: object) => {
      boundTexture = texture
      log('bindTexture', target, texture)
    },
    texImage2D: (...args: unknown[]) => {
      const source = args[args.length - 1]
      if (boundTexture) names.set(boundTexture, `texture<${show(source)}>`)
      log('texImage2D', ...args)
    },
    getExtension: () => null,
    getParameter: (name: number) => {
      if (name === CONSTANTS.MAX_TEXTURE_SIZE) return maxTextureSize
      // The weakest device answers 16 (OpenGL ES 2.0's floor); a desktop answers hundreds.
      if (name === CONSTANTS.MAX_FRAGMENT_UNIFORM_VECTORS) return maxFragmentUniformVectors
      throw new Error(`a parameter this spy does not know: ${name}`)
    },
  })

  const name = (value: unknown) => names.get(value) ?? ''
  return { gl, calls, render, enabledArrays, draws, name }
}
