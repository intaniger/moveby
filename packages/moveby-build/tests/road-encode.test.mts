// The build's path from a road.json to bytes: readRoad, then the tooling flavor of the engine. The
// committed file is also what the Rust tests expect, native and in WASM. Needs `build:stable:tooling`.
import { readFileSync } from 'node:fs'
import { expect, it } from 'bun:test'
import { encodeTrack } from '../src/encode'
import { readRoad } from '../src/road'

const ROAD = new URL('./fixtures/road/valid.example.road.json', import.meta.url)
const BYTES = new URL('../../wasm-engine/tests/fixtures/road/example.road.bin', import.meta.url)

it('road_json_gives_the_committed_bytes', () => {
  const road = readRoad(JSON.parse(readFileSync(ROAD, 'utf8')))
  const bytes = encodeTrack(road, { fields: { cols: 4, rows: 4, pxWidth: 512, pxHeight: 512 } })
  expect(Buffer.from(bytes)).toEqual(readFileSync(BYTES))
})
