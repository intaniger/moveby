// The message tables against the engine's own source. The .wasm ships codes only, so a code the engine
// raises with no message here reaches a person as a bare word.
import { readdirSync, readFileSync } from 'node:fs'
import { describe, expect, it } from 'bun:test'
import {
  CORE_ERRORS, ERROR_MESSAGES, FIELD_ERRORS, ROAD_ERRORS, SCENE_ERRORS, SCENE_MODULE_ERRORS,
  SCENERY_ERRORS, TEXT_ERRORS,
} from '@repo/engine-binding/scene'

const TABLES: Array<Record<string, string>> = [
  CORE_ERRORS, SCENE_ERRORS, ROAD_ERRORS, FIELD_ERRORS, SCENERY_ERRORS, TEXT_ERRORS, SCENE_MODULE_ERRORS,
]

// Raised by the binding, not by the engine. The scene module's codes are the binding's: the check of
// a module's host table, its inputs, and the values it names for the engine (which sends an index
// only). SCENE_TRACK is the engine's own. SCENE_NO_TRACK is the composed scene's. SCENE_ATLAS is the
// URL atlas fetch (lib-package, decision 102). ROAD_ASPHALT is the check of the road() option. The
// SCENE_IMAGE_* codes are the checks of the sky image of backdrop(). SCENE_ASSET_IMAGE is the write
// of a page image into an asset's block (asset-image.md). LIGHTING_MAX is the check of the lighting()
// option, and LIGHTING_CAPACITY the check of the scene's count of lights.
const NOT_FROM_THE_ENGINE = [
  'LAYER_DUPLICATE', 'LAYER_UNLISTED', 'LAYER_MISSING', 'WEBGL_UNSUPPORTED', 'FIELD_IMAGE_MISSING',
  'SCENERY_IMAGE_MISSING', 'TEXT_IMAGE_MISSING', 'SCENERY_CAPACITY', 'TEXT_CAPACITY',
  'ROAD_CAPACITY', 'FIELD_CAPACITY', 'FIELD_IMAGE_SIZE', 'TEXT_IMAGE_SIZE', 'SCENE_NO_TRACK',
  'SCENE_HOST', 'SCENE_POSITION', 'SCENE_KIND', 'SCENE_PROPERTY', 'SCENE_NAME', 'SCENE_ASSET',
  'SCENE_USING', 'SCENE_DYNAMIC', 'SCENE_VALUE', 'SCENE_ATLAS', 'ROAD_ASPHALT', 'SCENE_IMAGE_SIZE',
  'SCENE_IMAGE_MISSING', 'SCENE_IMAGE_SHARE', 'SCENE_ASSET_IMAGE', 'LIGHTING_MAX', 'LIGHTING_CAPACITY',
]

/// Every code in the engine's source: the `=> "CODE"` arms of its `code()` functions and the codes it
/// throws directly.
function engineCodes(): string[] {
  const folder = new URL('../../wasm-engine/src/', import.meta.url)
  const source = readdirSync(folder, { recursive: true })
    .filter((file) => file.endsWith('.rs'))
    .map((file) => readFileSync(new URL(file, folder), 'utf8'))
    .join('\n')
  const found = [
    ...source.matchAll(/=> "([A-Z][A-Z0-9_]+)"/g),
    ...source.matchAll(/JsError::new\("([A-Z][A-Z0-9_]+)"\)/g),
    // The typed-error idiom: a pure constructor that IS the code's one home returns it as its own
    // Err (`ViewDistance::metres` — the wasm pin maps it to the seam's message).
    ...source.matchAll(/Err\("([A-Z][A-Z0-9_]+)"\)/g),
  ].map((match) => match[1]!)
  return [...new Set(found)].sort()
}

describe('error messages', () => {
  it('give every engine code exactly one message', () => {
    const codes = engineCodes()
    // A pattern that matched nothing would pass the loop below: one code from each source, by name.
    for (const known of ['LANE_COUNT', 'FIELD_END', 'SCENERY_ANIM', 'TEXT_ANIM', 'WIRE_ROUTE', 'TRACK_EMPTY']) {
      expect(codes).toContain(known)
    }
    const counts = codes.map((code) => [code, TABLES.filter((table) => code in table).length])
    expect(counts.filter(([, count]) => count !== 1)).toEqual([])
  })

  it('hold no code that nothing raises', () => {
    const raised = new Set([...engineCodes(), ...NOT_FROM_THE_ENGINE])
    const stale = TABLES.flatMap((table) => Object.keys(table)).filter((code) => !raised.has(code))
    expect(stale).toEqual([])
  })

  it('are all in ERROR_MESSAGES', () => {
    for (const table of TABLES) {
      for (const [code, message] of Object.entries(table)) {
        expect(ERROR_MESSAGES[code]).toBe(message)
        expect(message.length).toBeGreaterThan(0)
      }
    }
  })
})
