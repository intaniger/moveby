// The generated glue of the value entry (lib-value-entry). A `#[wasm_bindgen]` method that takes a
// slice makes the glue copy it into WebAssembly memory through `__wbindgen_malloc` on every call —
// an allocation per frame that no GL spy and no JS GC count can see. The entry is a view plus a
// no-argument commit instead, and this pins that shape in the SHIPPED glue of both flavors. The full
// flavor's glue is `wasm_engine_bg.js` (the `bundler` target's second file); the lean flavor's is
// the single `wasm_engine.js` (the `web` target this package ships, lib-package decision 49 — the
// bodies are the same generated code). Needs the gate build once:
// `bun run --cwd packages/wasm-engine build:stable` (writes dist/ and dist-core/, both git-ignored).
import { existsSync, readFileSync } from 'node:fs'
import { describe, expect, it } from 'bun:test'
import { Engine } from '@repo/wasm-engine'
import * as engineWasm from '../../wasm-engine/dist/wasm_engine_bg.wasm'
import { SCENE_TRACK } from './scene-fixtures.mts'

const GLUE = {
  full: new URL('../../wasm-engine/dist/wasm_engine_bg.js', import.meta.url),
  lean: new URL('../../wasm-engine/dist-core/wasm_engine.js', import.meta.url),
}

/// One `Engine` class method's generated body: from its head line to the line that closes it. The
/// glue is pretty-printed one member per line, indented four, so the next line at that indent ends
/// the method. A `static` method's head carries the keyword.
function method(glue: string, name: string): string {
  const instance = glue.indexOf(`\n    ${name}(`)
  const head = instance >= 0 ? instance : glue.indexOf(`\n    static ${name}(`)
  expect(head).toBeGreaterThanOrEqual(0) // a missing method must fail here, not match nothing
  const end = glue.indexOf('\n    }', head)
  return glue.slice(head, end)
}

describe('the value entry glue', () => {
  for (const [flavor, url] of Object.entries(GLUE)) {
    it(`${flavor}: value_view and commit_value_block allocate nothing`, () => {
      if (!existsSync(url)) {
        throw new Error(`${url.pathname} is missing: run "bun run --cwd packages/wasm-engine build:stable"`)
      }
      const glue = readFileSync(url, 'utf8')

      // The control: a slice-argument export DOES go through the allocator. It proves the extractor
      // finds a malloc when one is there, so the two assertions below cannot pass vacuously.
      expect(method(glue, 'from_config_bytes')).toContain('__wbindgen_malloc')

      for (const name of ['value_view', 'commit_value_block']) {
        expect(method(glue, name)).not.toContain('__wbindgen_malloc')
      }
    })
  }
})

// frame-static-memory: the camera and the draw ranges cross the seam as views over the engine's own storage.
// A `Vec` return would copy into a new array and free its copy through `__wbindgen_free` on every call.
describe('the frame glue', () => {
  const FRAME_CALLS = [
    'fill_camera', 'camera_ptr', 'wasm_memory', 'field_draw_ranges', 'field_atlas_draw_ranges', 'text_draw_ranges',
  ]
  for (const [flavor, url] of Object.entries(GLUE)) {
    it(`${flavor}: the camera and the draw-range calls neither allocate nor free`, () => {
      const glue = readFileSync(url, 'utf8')
      // The control: a `Vec` return DOES go through the allocator, to free its copy.
      expect(method(glue, 'depth_bounds')).toContain('__wbindgen_free')
      for (const name of FRAME_CALLS) {
        const body = method(glue, name)
        expect(body).not.toContain('__wbindgen_malloc')
        expect(body).not.toContain('__wbindgen_free')
      }
    })
  }
})

describe('the engine memory', () => {
  it('wasm_memory() is the memory of the engine, and camera_ptr() is an address in it', () => {
    const engine = Engine.from_config_bytes(SCENE_TRACK)
    const memory = (engineWasm as unknown as { memory: WebAssembly.Memory }).memory
    expect(memory).toBeInstanceOf(WebAssembly.Memory)
    expect(engine.wasm_memory()).toBe(memory)
    // Six floats, 4-byte aligned, inside the memory: a view over them is legal and reads what fill_camera wrote.
    const address = engine.camera_ptr()
    expect(address % 4).toBe(0)
    expect(address + 6 * 4).toBeLessThanOrEqual(memory.buffer.byteLength)
    engine.seek(25)
    engine.fill_camera()
    const view = new Float32Array(memory.buffer, address, 6)
    expect(view[1]).toBe(2) // CAMERA_HEIGHT: the eye is 2 m above the route at the default seat
    expect(Math.hypot(view[3]!, view[4]!, view[5]!)).toBeCloseTo(1, 5) // forward is a unit vector
    // The address does not move: the same view reads the next frame's camera.
    const first = Array.from(view)
    engine.seek(60)
    engine.fill_camera()
    expect(Array.from(view)).not.toEqual(first)
  })
})
