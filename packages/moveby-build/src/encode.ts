/// The encoder of a road. It runs at build time, in Node, and never ships in a page: it loads the
/// `tooling` flavor of the engine, whose one export is `encode_road_bytes`.
import { encode_road_bytes } from "@repo/wasm-engine/tooling";
import type { Road } from "./road";

/// The grid of the field tiles' atlas, as `atlas.json` holds it.
export interface FieldGrid {
  cols: number;
  rows: number;
  pxWidth: number;
  pxHeight: number;
}

/// The track bytes of a road that `readRoad` gave: its ROUTE, LANES and FIELD sections. The grid is
/// written only when the road has a field. It throws an `Error` whose message is the engine's code.
export function encodeRoad(road: Road, grid: FieldGrid): Uint8Array {
  return encode_road_bytes(
    road.route,
    road.laneRecords,
    road.fieldRecords,
    grid.cols,
    grid.rows,
    grid.pxWidth,
    grid.pxHeight,
  );
}
