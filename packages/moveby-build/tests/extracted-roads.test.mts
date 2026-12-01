// The two committed roads as road.json files (road-file, decision 6): each one, read and encoded, gives
// its committed bytes. `wasm-engine/tests/baseline_test.rs` then draws those bytes against the frames of
// the old tracks. `ROAD_FIXTURES=1` rewrites the two files. Needs `build:stable:tooling`.
import { readFileSync, writeFileSync } from 'node:fs'
import { expect, it } from 'bun:test'
import { encodeTrack, type AtlasGrid } from '../src/encode'
import { readRoad } from '../src/road'

/// The field grid of both rides: the grid the old `.bin` files hold.
const GRID: AtlasGrid = { cols: 2, rows: 2, pxWidth: 512, pxHeight: 512 }

/// Each road file, and the bytes it must give.
const ROADS = [
  ['home', 'home.road.bin'],
  ['deployment-service', 'track.road.bin'],
] as const

it('extracted_road_bytes_match_the_committed_fixtures', () => {
  for (const [road, file] of ROADS) {
    const json = new URL(`./fixtures/road/${road}.road.json`, import.meta.url)
    const bytes = encodeTrack(readRoad(JSON.parse(readFileSync(json, 'utf8'))), { fields: GRID })
    const committed = new URL(`../../wasm-engine/tests/fixtures/road/${file}`, import.meta.url)
    if (process.env.ROAD_FIXTURES === '1') {
      writeFileSync(committed, bytes)
    }
    expect(Buffer.from(bytes)).toEqual(readFileSync(committed))
  }
})
