// The light of a scene (light-sources.md): the layer and its rules, the colour fields the scene writes,
// and what a lit scene makes of them. The host tables built by hand pin the gather. The `lighting`
// fixture — which the language's own compiler built — pins a frame against the language's own values,
// through the REAL engine (the gate build: run `bun run --cwd packages/wasm-engine build:stable` once).
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'bun:test'
import { encode_config_bytes } from '@repo/wasm-engine'
import {
  type Layer, MovebyError, backdrop, createScene, field, lighting, road, scenery, sky, text,
} from '@repo/engine-binding/scene'
import { type HostTable, checkScene, loadTrack, readHostTable } from '@repo/engine-binding/scene-module'
import { FIELD_MAX_BYTES, SCENERY_MAX_BYTES, TEXT_MAX_BYTES, makeFakeEngine } from './fake-engine.mts'
import { image, makeRecordingGl } from './recording-gl.mts'
import { FIXTURES, faultOf, file, moduleOf, number } from './scene-fixtures.mts'

function makeCanvas(limits: { maxFragmentUniformVectors?: number } = {}) {
  // The sizes already match, so a frame does not resize.
  const canvas = { width: 800, height: 600, clientWidth: 800, clientHeight: 600 } as Record<string, unknown>
  const spy = makeRecordingGl(canvas, limits)
  const contexts: unknown[][] = [] // the arguments of every getContext call
  canvas.getContext = (...args: unknown[]) => {
    contexts.push(args)
    return spy.gl
  }
  return { canvas: canvas as unknown as HTMLCanvasElement, spy, contexts }
}

/// The code createScene throws, and how many contexts it asked the canvas for.
function rejection(engine: unknown, layers: Layer[]) {
  const { canvas, contexts } = makeCanvas()
  try {
    createScene(canvas, engine as never, layers)
  } catch (error) {
    if (!(error instanceof MovebyError)) throw error
    return { code: error.code, contexts: contexts.length }
  }
  return { code: undefined, contexts: contexts.length }
}

/// A track with a route alone: the `lighting` fixture binds no asset and needs no section.
const ROAD_ONLY: Uint8Array = encode_config_bytes({
  polyline: readFileSync(new URL('../../wasm-engine/tests/fixtures/polyline.txt', import.meta.url), 'utf8').trim(),
})

/// The `lighting` fixture over that track.
const loadLighting = () => loadTrack(ROAD_ONLY, moduleOf(FIXTURES.lighting!), {})

/// The GL lines of one more frame that speak of the light: the uniform uploads and the two clears.
function lightLines(spy: ReturnType<typeof makeRecordingGl>, draw: () => void): string[] {
  spy.calls.length = 0
  draw()
  return spy.render().filter((line) => line.includes('u_ambient') || line.startsWith('clearColor('))
}

describe('lighting()', () => {
  it('is a layer: 8 lights by default, or the count the page gives', () => {
    expect(lighting()).toEqual({ kind: 'lighting', maxLights: 8 })
    expect(lighting({ maxLights: 3 })).toEqual({ kind: 'lighting', maxLights: 3 })
    // Both ends are counts: one light, and more than any device holds.
    const declared = () => makeFakeEngine(0, 0, 0, false, true)
    expect(rejection(declared(), [road(), lighting({ maxLights: 1 })]).code).toBeUndefined()
    expect(rejection(declared(), [road(), lighting({ maxLights: 1000 })]).code).toBeUndefined()
  })

  it('LIGHTING_MAX: a maxLights that is not a whole number above 0 is refused before the canvas is touched', () => {
    const bad: unknown[] = [0, -1, 1.5, Number.NaN, Number.POSITIVE_INFINITY, '3', null]
    for (const maxLights of bad) {
      const engine = makeFakeEngine(0, 0, 0, false, true)
      expect(rejection(engine, [road(), lighting({ maxLights: maxLights as never })])).toEqual({
        code: 'LIGHTING_MAX', contexts: 0,
      })
    }
  })
})

describe('listed ⇔ declared', () => {
  const atlas = image('an-atlas')

  it('lighting() over an engine whose scene writes no light value is LAYER_MISSING', () => {
    expect(rejection(makeFakeEngine(0), [road(), lighting()])).toEqual({ code: 'LAYER_MISSING', contexts: 0 })
    // Every other layer listed, and still no light value in the scene.
    const everything = makeFakeEngine(FIELD_MAX_BYTES, SCENERY_MAX_BYTES, TEXT_MAX_BYTES)
    expect(rejection(everything, [
      backdrop(), road(), field({ atlas }), sky(), scenery({ atlas }), text({ atlas }), lighting(),
    ])).toEqual({ code: 'LAYER_MISSING', contexts: 0 })
  })

  it('a scene that writes a light value needs lighting(): LAYER_UNLISTED names the layer', () => {
    const engine = makeFakeEngine(0, 0, 0, false, true)
    expect(rejection(engine, [road()])).toEqual({ code: 'LAYER_UNLISTED', contexts: 0 })
    const fault = faultOf(() => createScene(makeCanvas().canvas, engine as never, [road()]))
    expect(fault.message).toContain('(list lighting())')
  })

  it('with both, the scene is built', () => {
    expect(rejection(makeFakeEngine(0, 0, 0, false, true), [road(), lighting()])).toEqual({
      code: undefined, contexts: 1,
    })
  })
})

describe('the gather of the colour fields', () => {
  /// A host table of a scene with the given `out` fields and no object.
  const table = (leaves: string[]): HostTable =>
    ({ version: 2, dynamic: ['position'], using: [], outOffset: 0, leaves, objects: [] })
  /// The gather map of those fields: for each block slot, the leaf that feeds it (−1: none).
  const slots = (leaves: string[]) => Array.from(checkScene(table(leaves)).map)
  const NO_LEAF = -1

  it('an absent sky_* follows its ambient_* leaf', () => {
    // Slots: camera ×2, then ambient r g b, sky r g b.
    expect(slots(['ambient_r', 'ambient_g', 'ambient_b'])).toEqual([NO_LEAF, NO_LEAF, 0, 1, 2, 0, 1, 2])
    expect(checkScene(table(['ambient_r'])).lighting).toBe(true)
  })

  it('a written sky_* stands alone, whichever the source lists first', () => {
    // The sky before the ambient colour in `out[]`.
    expect(slots(['sky_r', 'ambient_r', 'ambient_g'])).toEqual([NO_LEAF, NO_LEAF, 1, 2, NO_LEAF, 0, 2, NO_LEAF])
    // The ambient colour before the sky. `sky_g` and `sky_b` follow ambient leaves the scene lacks.
    expect(slots(['ambient_r', 'sky_r'])).toEqual([NO_LEAF, NO_LEAF, 0, NO_LEAF, NO_LEAF, 1, NO_LEAF, NO_LEAF])
  })

  it('a colour the scene writes none of keeps its slot: the block starts at the full colour', () => {
    expect(slots(['sky_b'])).toEqual([NO_LEAF, NO_LEAF, NO_LEAF, NO_LEAF, NO_LEAF, NO_LEAF, NO_LEAF, 0])
  })

  it('a scene with none of the six has no light slice', () => {
    const plan = checkScene(table([]))
    expect(plan.lighting).toBe(false)
    expect(plan.map).toHaveLength(2)
  })

  it('the slice is the last of the block: no offset before it moves', () => {
    // The guide scene, with an ambient colour: camera 2, asset 2, object 9, label 9 — then the slice.
    const guide = readHostTable(file(FIXTURES.guide!.host))
    const withLight = checkScene({ ...guide, leaves: [...guide.leaves, 'ambient_b'] })
    const before = checkScene(guide)
    expect(withLight.map.length).toBe(before.map.length + 6)
    expect(Array.from(withLight.map.slice(0, before.map.length))).toEqual(Array.from(before.map))
    // Ambient blue is the third ambient slot, and the sky's blue follows it.
    expect(Array.from(withLight.map.slice(before.map.length))).toEqual([-1, -1, guide.leaves.length, -1, -1, guide.leaves.length])
  })

  it('an out field that is none of the six is SCENE_NAME', () => {
    // `near` is a field a scene may write for its own use: the library reads none of it.
    const fault = faultOf(() => checkScene(table(['near'])))
    expect(fault.code).toBe('SCENE_NAME')
    expect(fault.message).toContain('(near)')
  })
})

describe('the lighting fixture, through the real engine', () => {
  const fixture = FIXTURES.lighting!
  const frameAt = (i: number) => fixture.frames![i]!

  it('the engine holds a light layer: section tag 6, and the block ends with the slice', async () => {
    const track = await loadLighting()
    expect(Array.from(track.engine.layers())).toEqual([1, 6])
    // camera 2 + ambient 3 + sky 3.
    expect(track.engine.value_view().length).toBe(8)
    // Before the first frame the block holds the full light.
    expect(Array.from(track.engine.value_view().subarray(2, 8))).toEqual([1, 1, 1, 1, 1, 1])
    // A page that does not list the layer is refused.
    const fault = faultOf(() => createScene(makeCanvas().canvas, track, [road()]))
    expect(fault.code).toBe('LAYER_UNLISTED')
  })

  it('each frame gathers the language’s values: a written sky_* alone, the other two from their ambient leaves', async () => {
    const track = await loadLighting()
    fixture.frames!.forEach((frame, i) => {
      track.draw(frame.dynamic)
      const stage = track.engine.value_view()
      // The language's values of ambient_r, ambient_g, ambient_b, sky_g.
      const [ambientR, ambientG, ambientB, skyG] = frame.values!.map(number)
      expect(Array.from(stage.subarray(2, 8)), `frame ${i}`).toEqual([ambientR, ambientG, ambientB, ambientR, skyG, ambientB])
    })
  })

  it('a lit scene compiles lit programs, scales its two clears, and uploads the frame’s colours', async () => {
    const track = await loadLighting()
    const { canvas, spy } = makeCanvas()
    const scene = createScene(canvas, track, [
      backdrop({ ground: [0.5, 0.5, 0.5], sky: [0.5, 0.5, 0.5] }), road(), sky(), lighting(),
    ])
    scene.draw(frameAt(0).dynamic)
    const frame = spy.render()
    const [ambientR, ambientG, ambientB] = frameAt(0).values!.map(number)
    const ambient = `Float32Array[${ambientR},${ambientG},${ambientB},1]`
    const skyColour = `Float32Array[${ambientR},1,${ambientB},1]`
    expect(frame).toContain('useProgram(program<road.vert(lit)+road.frag(lit)>)')
    expect(frame).toContain(`uniform4fv(program<road.vert(lit)+road.frag(lit)>.u_ambient, ${ambient})`)
    // The clouds take the sky colour: its green is the scene's own 1, red and blue follow the ambient.
    expect(frame).toContain('useProgram(program<sky.vert+sky.frag(lit)>)')
    expect(frame).toContain(`uniform4fv(program<sky.vert+sky.frag(lit)>.u_sky, ${skyColour})`)
    // The two clears are CPU-side: the page's ground by the ambient colour, its sky by the sky colour.
    const scaled = (part: number) => part * 0.5
    expect(frame.filter((line) => line.startsWith('clearColor('))).toEqual([
      `clearColor(${scaled(ambientR)}, ${scaled(ambientG)}, ${scaled(ambientB)}, 1)`,
      `clearColor(${scaled(ambientR)}, 0.5, ${scaled(ambientB)}, 1)`,
    ])
  })

  it('before the scene’s first frame, the light is full', async () => {
    const track = await loadLighting()
    const { canvas, spy } = makeCanvas()
    const scene = createScene(canvas, track, [
      backdrop({ ground: [0.5, 0.5, 0.5], sky: [0.5, 0.5, 0.5] }), road(), lighting(),
    ])
    scene.draw() // no dynamic input: the engine's state as it is
    const lines = spy.render()
    expect(lines.filter((line) => line.startsWith('clearColor('))).toEqual([
      'clearColor(0.5, 0.5, 0.5, 1)', 'clearColor(0.5, 0.5, 0.5, 1)',
    ])
    expect(lines).toContain('uniform4fv(program<road.vert(lit)+road.frag(lit)>.u_ambient, Float32Array[1,1,1,1])')
  })

  it('after the engine memory grows, the next frame uploads the same light', async () => {
    const track = await loadLighting()
    const { canvas, spy } = makeCanvas()
    const scene = createScene(canvas, track, [backdrop({ ground: [0.5, 0.5, 0.5] }), road(), lighting()])
    const first = lightLines(spy, () => scene.draw(frameAt(1).dynamic))
    expect(first.length).toBeGreaterThan(0)
    // The precondition: the growth really empties a view that was taken before it.
    const memory = track.engine.wasm_memory()
    const stale = new Float32Array(memory.buffer, track.engine.lights_ptr(), 8)
    expect(stale.length).toBe(8)
    memory.grow(1)
    expect(stale.length).toBe(0)
    // The same frame again: the engine was not moved.
    expect(lightLines(spy, () => scene.draw(frameAt(1).dynamic))).toEqual(first)
  })
})

describe('light()', () => {
  const fixture = FIXTURES.lamps!
  const loadLamps = () => loadTrack(ROAD_ONLY, moduleOf(fixture), {})
  const LAMP = ['x', 'y', 'z', 'radius', 'color_r', 'color_g', 'color_b', 'glow']
  /// A host table with one object of the kind `light` that declares `properties`.
  const table = (properties: string[], args: unknown[] = []): HostTable => ({
    version: 2, dynamic: ['position'], using: [], outOffset: 0,
    leaves: properties.map((property) => `lamp.${property}`),
    objects: [{ name: 'lamp', kind: { id: 0, name: 'light', args }, firstLeaf: 0, leafCount: properties.length }],
  }) as unknown as HostTable

  it('a light alone gives the scene its light slice: six colours no leaf feeds, then its record of 11', () => {
    const plan = checkScene(table(LAMP))
    expect(plan.lighting).toBe(true)
    // camera 2, colours 6, the lamp's eight properties, and the three a beam fills.
    expect(Array.from(plan.map)).toEqual([...new Array(8).fill(-1), 0, 1, 2, 3, 4, 5, 6, 7, -1, -1, -1])
  })

  it('the records end the block: no offset before them moves', () => {
    const guide = readHostTable(file(FIXTURES.guide!.host))
    const lamp = table(LAMP)
    const before = checkScene(guide)
    const withLamp = checkScene({
      ...guide,
      leaves: [...guide.leaves, ...lamp.leaves],
      objects: [...guide.objects, { ...lamp.objects[0]!, firstLeaf: guide.leaves.length }],
    })
    expect(Array.from(withLamp.map.slice(0, before.map.length))).toEqual(Array.from(before.map))
    expect(withLamp.map.length).toBe(before.map.length + 6 + 11)
  })

  it('SCENE_PROPERTY for a missing or an unknown property, SCENE_KIND for an argument', () => {
    const missing = faultOf(() => checkScene(table(LAMP.slice(0, 7))))
    expect(missing.code).toBe('SCENE_PROPERTY')
    expect(missing.message).toContain('(lamp: glow is missing)')
    expect(faultOf(() => checkScene(table([...LAMP, 'brightness']))).code).toBe('SCENE_PROPERTY')
    const argument = faultOf(() => checkScene(table(LAMP, [{ kind: 'string', value: 'A' }])))
    expect(argument.code).toBe('SCENE_KIND')
    expect(argument.message).toContain('lamp: light takes no argument')
  })

  it('yaw, pitch and cone make it a beam: all three or none', () => {
    const beam = checkScene(table([...LAMP, 'yaw', 'pitch', 'cone']))
    expect(beam.lights).toEqual([{ name: 'lamp', beam: true }])
    expect(Array.from(beam.map.slice(8))).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
    expect(checkScene(table(LAMP)).lights).toEqual([{ name: 'lamp', beam: false }])
    for (const part of [['yaw'], ['pitch', 'cone'], ['yaw', 'cone']]) {
      const fault = faultOf(() => checkScene(table([...LAMP, ...part])))
      expect(fault.code).toBe('SCENE_PROPERTY')
      expect(fault.message).toContain('a lamp takes exactly x, y, z, radius, color_r, color_g, color_b, glow; a beam takes')
    }
  })

  it('a beam reaches the shader as a beam: its aim turns with time, and its edge is closed', async () => {
    const track = await loadTrack(ROAD_ONLY, moduleOf(FIXTURES.beam!), {})
    const { canvas, spy } = makeCanvas()
    const scene = createScene(canvas, track, [road(), lighting()])
    const aimAt = (frame: number): Float32Array => {
      spy.calls.length = 0
      scene.draw(FIXTURES.beam!.frames![frame]!.dynamic)
      return spy.calls.find((call) => spy.name(call.args[0]).endsWith('u_lightAim'))!.args[1] as Float32Array
    }
    const [first, second] = [aimAt(0), aimAt(1)]
    expect(first[1]).toBeCloseTo(-Math.sin(0.125), 6) // a positive pitch aims down
    expect(first[3]).toBeLessThan(-1) // m of a narrow cone: −cos cone · k
    expect(second[0]).not.toBe(first[0]!)
  })

  it('each frame lands: the engine holds each lamp’s values in its record order', async () => {
    const track = await loadLamps()
    expect(track.engine.light_count()).toBe(2)
    for (const frame of fixture.frames!.slice(0, 2)) {
      track.draw(frame.dynamic)
      const { position, time } = frame.dynamic as { position: number; time: number }
      expect(Array.from(track.engine.value_view().subarray(2))).toEqual([
        1, 1, 1, 1, 1, 1,
        4, 5, 50, 12, 1, 0.75, 0.5, 2, 0, 0, 0,
        -4, 3, 20 + position, 8 - 8 * time, 1, 0.5, 0.25, 0, 0, 0, 0,
      ])
    }
  })

  it('SCENE_VALUE: a radius below 0 names its leaf', async () => {
    const track = await loadLamps()
    const fault = faultOf(() => track.draw(fixture.frames![2]!.dynamic))
    expect(fault.code).toBe('SCENE_VALUE')
    expect(fault.message).toContain('flare.radius')
  })

  it('the lists a lit program gets: the nearest lights first, as many as maxLights', async () => {
    const track = await loadLamps()
    const { canvas, spy } = makeCanvas()
    const scene = createScene(canvas, track, [road(), lighting({ maxLights: 1 })])
    scene.draw(fixture.frames![0]!.dynamic)
    // `flare` is 20 m ahead and `lamp` 50 m: the one slot holds the flare, though the scene lists it second.
    const lists = spy.render().filter((line) => line.includes('u_light'))
    expect(lists).toHaveLength(3)
    expect(lists[1]).toBe('uniform4fv(program<road.vert(lit)+road.frag(lit)>.u_lightColor, Float32Array[1,0.5,0.25,0])')
    // A lamp's edge is open: k = 0 above, and m = 1 here.
    expect(lists[2]).toBe('uniform4fv(program<road.vert(lit)+road.frag(lit)>.u_lightAim, Float32Array[0,0,1,1])')
  })

  it('N = min(the scene’s lights, maxLights, what the device holds): 16 uniform vectors hold 4', () => {
    /// The vec4 count of the light list that one frame uploads.
    const sent = (lights: number, maxLights: number, maxFragmentUniformVectors: number) => {
      const { canvas, spy } = makeCanvas({ maxFragmentUniformVectors })
      createScene(canvas, makeFakeEngine(0, 0, 0, false, true, lights) as never, [road(), lighting({ maxLights })]).draw()
      const upload = spy.calls.find((call) => call.name === 'uniform4fv' && spy.name(call.args[0]).endsWith('u_lightPlace'))
      return upload ? (upload.args[1] as Float32Array).length / 4 : 0
    }
    expect(sent(20, 8, 1024)).toBe(8) // the page's limit
    expect(sent(20, 8, 16)).toBe(4) // the weakest device: (16 − 4) / 3
    expect(sent(3, 8, 16)).toBe(3) // the scene's own count
    expect(sent(40, 1000, 224)).toBe(40)
    expect(sent(0, 8, 1024)).toBe(0) // an ambient colour alone: no list is declared, none is sent
  })
})

describe('the glow', () => {
  it('draws after the cards and before the text, adds its colour, and leaves the state as it was', () => {
    const { canvas, spy } = makeCanvas()
    const atlas = image('an-atlas')
    const engine = makeFakeEngine(0, SCENERY_MAX_BYTES, TEXT_MAX_BYTES, false, true, 3)
    const scene = createScene(canvas, engine as never, [
      road(), scenery({ atlas }), text({ atlas }), lighting({ maxLights: 1 }),
    ])
    spy.calls.length = 0
    spy.draws.length = 0
    scene.draw()
    const programs = [...new Set(spy.draws.map((draw) => draw.program))]
    expect(programs).toEqual([
      'program<road.vert(lit)+road.frag(lit)>', 'program<scenery.vert(lit)+scenery.frag(lit)>',
      'program<glow.vert+glow.frag>', 'program<text.vert(lit)+text.frag(lit)>',
    ])
    // Each draw finds its own arrays on, and no other: the glow turned its three off again.
    for (const draw of spy.draws) expect(draw.enabled).toEqual(draw.read)

    const lines = spy.render()
    const own = lines.slice(
      lines.indexOf('useProgram(program<glow.vert+glow.frag>)'),
      lines.indexOf('useProgram(program<text.vert(lit)+text.frag(lit)>)'),
    )
    const { gl } = spy
    const state = own.filter((line) => /^(enable|disable|blendFunc|depthMask|drawElements)\(/.test(line))
    expect(state).toEqual([
      `enable(${gl.BLEND})`, `blendFunc(${gl.ONE}, ${gl.ONE})`, 'depthMask(false)',
      `drawElements(${gl.TRIANGLES}, 6, ${gl.UNSIGNED_SHORT}, 0)`, 'depthMask(true)', `disable(${gl.BLEND})`,
    ])
  })

  it('a scene with no light() makes no glow program', () => {
    const { canvas, spy } = makeCanvas()
    createScene(canvas, makeFakeEngine(0, 0, 0, false, true) as never, [road(), lighting()]).draw()
    expect(spy.render().some((line) => line.includes('glow'))).toBe(false)
  })

  it('LIGHTING_CAPACITY: more lights than one draw can index', () => {
    expect(rejection(makeFakeEngine(0, 0, 0, false, true, 16383), [road(), lighting()]).code).toBeUndefined()
    expect(rejection(makeFakeEngine(0, 0, 0, false, true, 16384), [road(), lighting()]).code).toBe('LIGHTING_CAPACITY')
  })
})
