// The reader of road.json: the approved example, one test per code, and the verdict of every example
// file. Each input is an example file in tests/fixtures/road/, so a test and its input have one home.
import { readdirSync, readFileSync } from 'node:fs'
import { describe, expect, it } from 'bun:test'
import { readRoad, RoadError } from '../src/road'

const FIXTURES = new URL('./fixtures/road/', import.meta.url)
const SUFFIX = '.road.json'
/// The two committed roads (`extracted-roads.test.mts`). They are real roads, so they carry no verdict
/// in their name, and both must read.
const REAL_ROADS = new Set(['home.road.json', 'deployment-service.road.json'])

/// The parsed example file of that name.
function example(name: string): unknown {
  return JSON.parse(readFileSync(new URL(`${name}${SUFFIX}`, FIXTURES), 'utf8'))
}

/// The fault of an example file. The file must fail to read, and the fault must be a `RoadError`.
function fault(name: string): RoadError {
  try {
    readRoad(example(name))
  } catch (error) {
    if (error instanceof RoadError) {
      return error
    }
    throw error
  }
  throw new Error(`${name}: the example reads, and it should not`)
}

describe('readRoad', () => {
  it('the approved example reads', () => {
    const road = readRoad(example('valid.example'))
    // [form 2, flags 0, then length, turn, rise per segment], in centimetres and thousandths of a degree.
    expect(road.route).toEqual(
      new Int32Array([2, 0, 12000, 0, 0, 8000, 45000, 400, 20000, -30000, 0]),
    )
    expect(road.length).toBe(400)
  })

  it('the gps form reads: a height on every point', () => {
    const road = readRoad(example('valid.gps'))
    // [form 1, flags 1 (heights), then lat × 1e7, lng × 1e7, height in cm per point].
    expect(road.route).toEqual(
      new Int32Array([1, 1, 137000000, 1007672000, 0, 137010000, 1007673000, 150, 137020000, 1007672000, 25]),
    )
    // Three steps of about 111 m and 157 m: the length is a few hundred metres, not a few degrees.
    expect(road.length).toBeGreaterThan(200)
    expect(road.length).toBeLessThan(400)
  })

  it('the gps form reads: no height', () => {
    const road = readRoad(example('valid.gps-level'))
    expect(road.route).toEqual(new Int32Array([1, 0, 137000000, 1007672000, 137010000, 1007673000]))
  })

  it('ROUTE_FORM: both forms', () => {
    const error = fault('invalid.ROUTE_FORM.both-forms')
    expect(error.code).toBe('ROUTE_FORM')
    expect(error.path).toBe('/route')
  })

  it('viewDistance reads, and is absent when the file sets none', () => {
    expect(readRoad(example('valid.view-distance')).viewDistance).toBe(250)
    expect(readRoad(example('valid.example')).viewDistance).toBeUndefined()
  })

  it('ROAD_SCHEMA: a viewDistance of 0', () => {
    const error = fault('invalid.ROAD_SCHEMA.view-distance-0')
    expect(error.code).toBe('ROAD_SCHEMA')
    expect(error.path).toBe('/viewDistance')
  })

  it('ROAD_SCHEMA: a viewDistance that is a string', () => {
    const error = fault('invalid.ROAD_SCHEMA.view-distance-string')
    expect(error.code).toBe('ROAD_SCHEMA')
    expect(error.path).toBe('/viewDistance')
  })

  it('ROUTE_FORM: neither form', () => {
    const error = fault('invalid.ROUTE_FORM.neither-form')
    expect(error.code).toBe('ROUTE_FORM')
    expect(error.path).toBe('/route')
  })

  it('ROUTE_HEIGHT: a height on some points only', () => {
    const error = fault('invalid.ROUTE_HEIGHT.some-points')
    expect(error.code).toBe('ROUTE_HEIGHT')
    expect(error.path).toBe('/route/gps')
    expect(error.message).toContain('2 of 3 points')
  })

  it('ROUTE_SHORT: one gps point', () => {
    const error = fault('invalid.ROUTE_SHORT.one-point')
    expect(error.code).toBe('ROUTE_SHORT')
    expect(error.path).toBe('/route/gps')
  })

  it('ROUTE_SHORT: no segment', () => {
    const error = fault('invalid.ROUTE_SHORT.no-segment')
    expect(error.code).toBe('ROUTE_SHORT')
    expect(error.path).toBe('/route/segments')
  })

  it('CHANGE_ORDER: a from that does not increase', () => {
    const error = fault('invalid.CHANGE_ORDER.from-not-increasing')
    expect(error.code).toBe('CHANGE_ORDER')
    expect(error.path).toBe('/lanes/2/from')
  })

  it('CHANGE_ORDER: a first from that is not 0', () => {
    const error = fault('invalid.CHANGE_ORDER.first-from-not-0')
    expect(error.code).toBe('CHANGE_ORDER')
    expect(error.path).toBe('/lanes/0/from')
  })

  it('CHANGE_PAST_END', () => {
    const error = fault('invalid.CHANGE_PAST_END.from-past-the-route')
    expect(error.code).toBe('CHANGE_PAST_END')
    expect(error.path).toBe('/lanes/1/from')
  })

  it('FIELD_TILE', () => {
    const error = fault('invalid.FIELD_TILE.unknown-tile')
    expect(error.code).toBe('FIELD_TILE')
    expect(error.path).toBe('/fields/along/1/left')
    expect(error.message).toContain('"mud"')
  })

  it('ROAD_SCHEMA: a wrong type', () => {
    const error = fault('invalid.ROAD_SCHEMA.wrong-type')
    expect(error.code).toBe('ROAD_SCHEMA')
    expect(error.path).toBe('/lanes/0/count')
  })

  it('ROAD_SCHEMA: an unknown key', () => {
    const error = fault('invalid.ROAD_SCHEMA.unknown-key')
    expect(error.code).toBe('ROAD_SCHEMA')
    expect(error.path).toBe('/lanes/0')
    expect(error.message).toContain('"colour"')
  })

  it('each_lane_entry_becomes_a_span_record', () => {
    const records = readRoad(example('valid.change-lists')).laneRecords
    // 9 numbers per span: start, end, count, divider, r, g, b, dash on, dash gap. The third entry holds
    // the defaults alone: it ends the span before it at 200 m and writes none of its own.
    expect(records).toEqual(
      new Float32Array([
        0, 100, 3, 0, 1, 1, 1, 3, 9,
        100, 200, 4, 2, 1, 128 / 255, 0, 1, 3,
      ]),
    )
    // The last entry of the approved example runs to the route's end.
    expect(readRoad(example('valid.example')).laneRecords).toEqual(
      new Float32Array([300, Infinity, 3, 1, 1, 1, 1, 3, 9]),
    )
  })

  it('each_along_entry_becomes_two_field_records', () => {
    const records = readRoad(example('valid.change-lists')).fieldRecords
    // 4 numbers per span: start, end, side (0 left, 1 right), tile. Each side ends where the next entry
    // names it. The third entry names the left side with null: the left field ends at 200 m, and the
    // right field runs on to the route's end.
    expect(records).toEqual(
      new Float32Array([
        0, 100, 0, 0,
        0, 100, 1, 9,
        100, 200, 0, 9,
        100, Infinity, 1, 0,
      ]),
    )
  })

  it('two sides with one tile and one end are one record for both', () => {
    // The approved example: grass on both sides to 250 m (side 2), then sand left and grass right.
    expect(readRoad(example('valid.example')).fieldRecords).toEqual(
      new Float32Array([0, 250, 2, 0, 250, Infinity, 0, 9, 250, Infinity, 1, 0]),
    )
  })

  it('a road with no change list has no record', () => {
    const road = readRoad(example('valid.gps'))
    expect(road.laneRecords).toHaveLength(0)
    expect(road.fieldRecords).toHaveLength(0)
  })

  it('ROAD_SCHEMA: a metre value past what the track file holds', () => {
    // 3e7 m is 3e9 cm: past an Int32, where it would wrap to a negative rise with no fault.
    const error = fault('invalid.ROAD_SCHEMA.rise-past-the-file')
    expect(error.code).toBe('ROAD_SCHEMA')
    expect(error.path).toBe('/route/segments/0/rise')
  })

  it('the schema holds standard keywords only', () => {
    // An editor reads the schema with no `ajv`. `nullable` is a keyword `ajv` knows and an editor does
    // not: a side named null would show as an error there.
    const schema = readFileSync(new URL('../road.schema.json', import.meta.url), 'utf8')
    expect(schema).not.toContain('"nullable"')
  })

  it('each example file gets its verdict', () => {
    // A name is `valid.<name>` or `invalid.<CODE>.<name>`: the verdict, then why.
    let valid = 0
    let invalid = 0
    for (const file of readdirSync(FIXTURES).filter((name) => name.endsWith(SUFFIX))) {
      const [verdict, code] = file.split('.')
      const name = file.slice(0, -SUFFIX.length)
      if (verdict === 'valid' || REAL_ROADS.has(file)) {
        expect(() => readRoad(example(name))).not.toThrow()
        valid += 1
      } else if (verdict === 'invalid' && code !== undefined) {
        expect(fault(name).code).toBe(code)
        invalid += 1
      } else {
        throw new Error(`${file}: the name states no verdict`)
      }
    }
    // Both kinds were looked at: an empty folder would pass the loop above.
    expect(valid).toBeGreaterThan(0)
    expect(invalid).toBeGreaterThan(0)
  })
})
