/// The reader of `road.json`. It runs at build time, in Node, and never ships in a page.
///
/// Two steps. First a validator reads `road.schema.json` (decision 80). The schema is the one home of
/// the rules of shape, and a fault there has the code `ROAD_SCHEMA`. Then the checks below give a code
/// each to the rules a schema cannot say: rules between keys, and rules that need the route's length.
import Ajv2020, { type ErrorObject } from "ajv/dist/2020";
import schema from "../road.schema.json" with { type: "json" };

/// The codes of the reader. The schema gives `ROAD_SCHEMA`. Each other code is one rule.
export type RoadErrorCode =
  /// The file does not match `road.schema.json`.
  | "ROAD_SCHEMA"
  /// The route has `segments` and `gps`, or neither.
  | "ROUTE_FORM"
  /// A height is on some gps points and not on the others.
  | "ROUTE_HEIGHT"
  /// The route has fewer than 2 gps points, or no segment.
  | "ROUTE_SHORT"
  /// A `from` does not increase, or the first `from` is not 0.
  | "CHANGE_ORDER"
  /// A `from` is past the route's length.
  | "CHANGE_PAST_END"
  /// `fields.along` names a tile that `fields.tiles` does not hold.
  | "FIELD_TILE";

/// One fault in one road file. `code` is stable. `path` is the fault's place in the file. `message`
/// is for a person.
export class RoadError extends Error {
  readonly code: RoadErrorCode;
  /// The fault's place in the file, as a JSON pointer: `/lanes/0/from`.
  readonly path: string;

  constructor(code: RoadErrorCode, path: string, message: string) {
    super(message);
    this.name = "RoadError";
    this.code = code;
    this.path = path;
  }
}

// ── Step 1: the schema ───────────────────────────────────────────────────────────────────────────

const validateShape = new Ajv2020({ strict: true }).compile(schema);

/// The validator's first fault, as `ROAD_SCHEMA`.
function checkShape(json: unknown): void {
  if (validateShape(json)) {
    return;
  }
  const fault = validateShape.errors?.[0];
  if (fault === undefined) {
    throw new RoadError("ROAD_SCHEMA", "/", "does not match road.schema.json");
  }
  throw new RoadError("ROAD_SCHEMA", faultPath(fault), describe(fault));
}

/// Where the fault is. A missing key is reported at the key, not at the object that lacks it.
function faultPath(fault: ErrorObject): string {
  const base = fault.instancePath;
  if (fault.keyword === "required") {
    return `${base}/${String((fault.params as Record<string, unknown>).missingProperty)}`;
  }
  return base || "/";
}

/// What is wrong, in the validator's words. The validator names the rule. For four keywords the value
/// at fault says more, so it is put in.
function describe(fault: ErrorObject): string {
  const params = fault.params as Record<string, unknown>;
  switch (fault.keyword) {
    case "additionalProperties":
      return `has the unknown key "${String(params.additionalProperty)}"`;
    case "required":
      return `is missing "${String(params.missingProperty)}"`;
    case "enum":
      return `is not one of ${(params.allowedValues as string[]).join(", ")}`;
    case "const":
      return `is not ${JSON.stringify(params.allowedValue)}`;
    default:
      return fault.message ?? "does not match the schema";
  }
}

// ── The document after the schema ───────────────────────────────────────────────────────────────
//
// The schema has checked every type, bound and key. These interfaces only name the keys the reader
// reads. The schema stays the one home of the shape.

interface Segment {
  length: number;
  turn?: number;
  rise?: number;
}

interface Point {
  lat: number;
  lng: number;
  height?: number;
}

interface Entry {
  from: number;
}

interface AlongEntry extends Entry {
  left?: string | null;
  right?: string | null;
}

interface RoadDocument {
  route: { segments?: Segment[]; gps?: Point[] };
  lanes?: Entry[];
  fields?: { tiles: Record<string, number>; along: AlongEntry[] };
}

// ── What the reader gives ───────────────────────────────────────────────────────────────────────

/// The route's form: the first number of `Road.route`, and the form byte of the track file's ROUTE
/// section.
const FORM_POINTS = 1;
const FORM_SEGMENTS = 2;
/// Bit 0 of the flags of the points form: a height follows each point.
const FLAG_HEIGHTS = 1;

/// The units of the numbers of `Road.route`. A latitude and a longitude are degrees times 1e7. A
/// height, a length and a rise are centimetres. A turn is degrees times 1e3.
const E7 = 1e7;
const CENTI = 1e2;
const MILLI = 1e3;

/// A road file after the reader: the numbers the encoder takes.
export interface Road {
  /// The route, as `[form, flags, …records]`. Points form: per point a latitude, a longitude, then a
  /// height when bit 0 of the flags is set. Segments form: per segment a length, a turn, a rise. The
  /// flags are 0 there.
  route: Int32Array;
  /// The route's length in metres. For `segments` it is the sum of the lengths. For `gps` it is the
  /// importer's projection of the points, summed: an estimate a few millimetres from the length the
  /// engine computes. It decides `CHANGE_PAST_END` and nothing else. The engine computes the length
  /// the track uses.
  length: number;
}

/// Read a road file. `json` is the parsed file. The reader gives a `Road`, or it throws a `RoadError`
/// for the first fault. The order decides which fault that is: the schema, the route's form, its
/// heights, its count of points or segments, then each change list in turn (`lanes`, then
/// `fields.along`): its order, then its end. Last, the tile names.
export function readRoad(json: unknown): Road {
  checkShape(json);
  const doc = json as RoadDocument;
  const [route, length] = packRoute(doc);
  checkChangeLists(doc, length);
  checkTiles(doc);
  return { route, length };
}

/// The route as the encoder takes it, with its length. `ROUTE_FORM` runs first: one form only.
function packRoute(doc: RoadDocument): [route: Int32Array, length: number] {
  const { segments, gps } = doc.route;
  if (segments === undefined) {
    if (gps === undefined) {
      throw new RoadError("ROUTE_FORM", "/route", "has neither `segments` nor `gps`");
    }
    return packPoints(gps);
  }
  if (gps !== undefined) {
    throw new RoadError("ROUTE_FORM", "/route", "has `segments` and `gps`: give one form only");
  }
  return packSegments(segments);
}

/// The points form. `ROUTE_SHORT` then `ROUTE_HEIGHT`, then the numbers.
function packPoints(points: Point[]): [route: Int32Array, length: number] {
  const [first, ...others] = points;
  if (first === undefined || others.length === 0) {
    const count = points.length === 1 ? "1 point" : `${points.length} points`;
    throw new RoadError("ROUTE_SHORT", "/route/gps", `the route has ${count}: a route needs two`);
  }
  // Every point has a height, or none does. The walk collects the heights that are there.
  const heights: number[] = [];
  for (const point of points) {
    if (point.height !== undefined) {
      heights.push(point.height);
    }
  }
  if (heights.length !== 0 && heights.length !== points.length) {
    throw new RoadError(
      "ROUTE_HEIGHT",
      "/route/gps",
      `${heights.length} of ${points.length} points have a height: give a height on every point, or on none`,
    );
  }
  const withHeights = heights.length !== 0;
  const stride = withHeights ? 3 : 2;
  const route = new Int32Array(2 + points.length * stride);
  route[0] = FORM_POINTS;
  route[1] = withHeights ? FLAG_HEIGHTS : 0;
  points.forEach((point, index) => {
    route[2 + index * stride] = Math.round(point.lat * E7);
    route[3 + index * stride] = Math.round(point.lng * E7);
  });
  heights.forEach((height, index) => {
    route[4 + index * stride] = Math.round(height * CENTI);
  });
  return [route, gpsLength(first, points)];
}

/// The segments form. `ROUTE_SHORT`, then the numbers.
function packSegments(segments: Segment[]): [route: Int32Array, length: number] {
  if (segments.length === 0) {
    throw new RoadError("ROUTE_SHORT", "/route/segments", "the route has no segment");
  }
  const stride = 3;
  const route = new Int32Array(2 + segments.length * stride);
  route[0] = FORM_SEGMENTS;
  let length = 0;
  segments.forEach((segment, index) => {
    route[2 + index * stride] = Math.round(segment.length * CENTI);
    route[3 + index * stride] = Math.round((segment.turn ?? 0) * MILLI);
    route[4 + index * stride] = Math.round((segment.rise ?? 0) * CENTI);
    length += segment.length;
  });
  return [route, length];
}

/// `CHANGE_ORDER`, then `CHANGE_PAST_END`, for each change list. Both need the route's length, so they
/// run after the route.
function checkChangeLists(doc: RoadDocument, length: number): void {
  const lists: Array<[base: string, entries: Entry[] | undefined]> = [
    ["/lanes", doc.lanes],
    ["/fields/along", doc.fields?.along],
  ];
  for (const [base, entries] of lists) {
    // The `from` before the entry at hand. The first entry has none: it starts the route, at 0.
    let previousFrom = Number.NEGATIVE_INFINITY;
    entries?.forEach((entry, index) => {
      const path = `${base}/${index}/from`;
      if (index === 0 ? entry.from !== 0 : entry.from <= previousFrom) {
        const what = index === 0 ? "is not 0" : "is not greater than the `from` before it";
        throw new RoadError("CHANGE_ORDER", path, `${entry.from} ${what}`);
      }
      if (entry.from > length) {
        throw new RoadError(
          "CHANGE_PAST_END",
          path,
          `${entry.from} is past the route's length, ${length.toFixed(1)} m`,
        );
      }
      previousFrom = entry.from;
    });
  }
}

/// `FIELD_TILE`: every tile that `fields.along` names is in `fields.tiles`.
function checkTiles(doc: RoadDocument): void {
  const fields = doc.fields;
  if (fields === undefined) {
    return;
  }
  const tiles = fields.tiles;
  fields.along.forEach((entry, index) => {
    for (const side of ["left", "right"] as const) {
      const tile = entry[side];
      if (tile !== undefined && tile !== null && !Object.hasOwn(tiles, tile)) {
        throw new RoadError(
          "FIELD_TILE",
          `/fields/along/${index}/${side}`,
          `"${tile}" is not a tile of fields.tiles`,
        );
      }
    }
  });
}

/// The length of a gps route, in metres. The engine's importer puts the points on a flat map around
/// the first point (east and north, in metres) and measures each step. The same projection here gives
/// a length a few millimetres from the engine's own. `first` is the first point; `points` holds it too.
const EARTH_RADIUS = 6_371_000;
const DEGREE = Math.PI / 180;

function gpsLength(first: Point, points: Point[]): number {
  const cosLat = Math.cos(first.lat * DEGREE);
  // Where the previous point is on the map.
  let east = 0;
  let north = 0;
  let length = 0;
  points.forEach((point, index) => {
    const pointEast = EARTH_RADIUS * cosLat * (point.lng - first.lng) * DEGREE;
    const pointNorth = EARTH_RADIUS * (point.lat - first.lat) * DEGREE;
    if (index > 0) {
      length += Math.hypot(pointEast - east, pointNorth - north);
    }
    east = pointEast;
    north = pointNorth;
  });
  return length;
}
