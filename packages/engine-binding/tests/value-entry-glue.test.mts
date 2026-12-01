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
