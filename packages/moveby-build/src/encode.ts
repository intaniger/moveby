/// The encoder of a track. It runs at build time and never ships in a page: it loads the `tooling`
/// flavor of the engine, whose one export is `encode_track_bytes`.
import { encode_track_bytes } from "@repo/wasm-engine/tooling";
import type { Road } from "./road";

/// The four numbers of the grid of an atlas, as the track file holds them: the field tiles' grid
/// (`fields`), or the sprites' (`sprites`).
export interface AtlasGrid {
  cols: number;
  rows: number;
  pxWidth: number;
  pxHeight: number;
}

/// A BMFont's numbers, as the encoder takes them: `scaleW`, `scaleH`, `lineHeight`, `base`, then per
/// glyph `id`, `x`, `y`, `width`, `height`, `xoffset`, `yoffset`, `xadvance`. All in atlas pixels. The
/// engine derives each glyph's place in the atlas.
export type FontNumbers = Float32Array;

/// What a track holds beside its road: the parts of `atlas.json`, after the reader. Each one is
/// optional.
export interface TrackParts {
  /// The grid of the field tiles. The track holds it only when the road has a field.
  fields?: AtlasGrid;
  /// The grid of the sprites. It gives the SCENERY section. Absent: no section.
  sprites?: AtlasGrid;
  /// The font. It gives the TEXT section. Absent: no section.
  font?: FontNumbers;
}

/// A grid as the encoder takes it: its four numbers. No grid: no number.
function gridNumbers(grid: AtlasGrid | undefined): Uint32Array {
  return grid === undefined
    ? new Uint32Array()
    : Uint32Array.of(grid.cols, grid.rows, grid.pxWidth, grid.pxHeight);
}

/// The track bytes of a road and its parts: ROUTE, LANES and FIELD from the road, SCENERY from the
/// sprite grid, TEXT from the font. The road's `viewDistance`, when it sets one, rides the ROUTE
/// section as version 3. A road with neither part gives the bytes it always gave. It throws
/// an `Error` whose message is the engine's code.
export function encodeTrack(road: Road, parts: TrackParts): Uint8Array {
  const fields = parts.fields ?? { cols: 0, rows: 0, pxWidth: 0, pxHeight: 0 };
  return encode_track_bytes(
    road.route,
    road.laneRecords,
    road.fieldRecords,
    fields.cols,
    fields.rows,
    fields.pxWidth,
    fields.pxHeight,
    gridNumbers(parts.sprites),
    parts.font ?? new Float32Array(),
    road.viewDistance,
  );
}
