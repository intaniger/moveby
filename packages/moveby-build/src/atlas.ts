// The reader of `atlas.json`, and of the BMFont file that it names (decision 10). It runs at build time
// and never ships in a page. Two schemas hold the rules of shape, as `road.schema.json` does for the
// road (decision 80): `atlas.schema.json` and `font.schema.json`. A fault of shape has the code
// `ATLAS_SCHEMA` or `FONT_SCHEMA`, with the place that the validator gives. The reader checks what the
// schema cannot say of the `cells` of a grid (`ATLAS_CELLS`). The packer reads the images that the
// cells name (`pack.ts`, `ATLAS_IMAGE`).
import Ajv2020 from "ajv/dist/2020";
import atlasSchema from "../atlas.schema.json" with { type: "json" };
import fontSchema from "../font.schema.json" with { type: "json" };
import type { AtlasGrid, FontNumbers } from "./encode";
import { shapeFault } from "./schema";

/// The codes of the atlas: one per schema, one for the cells of a grid, and one for an image that a
/// cell names.
export type AtlasErrorCode = "ATLAS_SCHEMA" | "FONT_SCHEMA" | "ATLAS_CELLS" | "ATLAS_IMAGE";

/// One fault in `atlas.json` or in a file that it names. `code` is stable. `path` is the fault's place in the
/// file. `message` is for a person.
export class AtlasError extends Error {
  readonly code: AtlasErrorCode;
  /// The fault's place in the file, as a JSON pointer: `/sprites/cols`.
  readonly path: string;

  constructor(code: AtlasErrorCode, path: string, message: string) {
    super(message);
    this.name = "AtlasError";
    this.code = code;
    this.path = path;
  }
}

// ── atlas.json ───────────────────────────────────────────────────────────────────────────────────

const validator = new Ajv2020({ strict: true });
const validateAtlas = validator.compile(atlasSchema);
const validateFont = validator.compile(fontSchema);

/// One image in one cell of a grid. `image` is a path as `atlas.json` writes it: relative to its folder.
export interface AtlasCell {
  readonly cell: number;
  readonly image: string;
}

/// A grid of `atlas.json`: the four numbers that the track file holds, and the images that the build
/// packs into the atlas. With no `cells`, the author makes the atlas image.
export interface SheetGrid extends AtlasGrid {
  readonly cells?: readonly AtlasCell[];
}

/// The two grids of `atlas.json`, by their keys.
export type SheetName = "sprites" | "fields";

/// `atlas.json` after its schema. Each key is optional.
export interface Atlas {
  /// The grid of the sprite atlas, for the images of the scene.
  readonly sprites?: SheetGrid;
  /// The grid of the atlas of the field tiles, for a road that names a tile.
  readonly fields?: SheetGrid;
  /// The BMFont file of the signs of the scene: a path, relative to the folder of `atlas.json`.
  readonly font?: string;
}

/// Read `atlas.json`. `json` is the parsed file. The reader gives its three keys, or it throws an
/// `AtlasError` for the first fault: `ATLAS_SCHEMA` for a fault of shape, then `ATLAS_CELLS`.
export function readAtlas(json: unknown): Atlas {
  const fault = shapeFault(validateAtlas, json, "does not match atlas.schema.json");
  if (fault) {
    throw new AtlasError("ATLAS_SCHEMA", fault.path, fault.message);
  }
  // The schema has checked every type, bound and key. The cast only names the keys the reader reads.
  const { sprites, fields, font } = json as Atlas;
  checkCells("sprites", sprites);
  checkCells("fields", fields);
  return { sprites, fields, font };
}

/// The longest side, in pixels, of an atlas that the build writes. A square sheet at this side is
/// 1 GiB of RGBA, and the build of one such sheet peaked at 3.3 GB (Node 24, 12 s). The bound is on
/// each atlas, so two of them cost more. With no bound, a typo that adds a digit to `pxWidth` asks for
/// far more, and the system stops the process with no line of output.
export const MAX_SHEET_SIDE = 16384;

/// What the schema cannot say of the cells of a grid. The engine cuts an atlas into cells of whole
/// texels (`grid_cell_uv`), so the pixel size is a multiple of the grid. Each entry names a cell of
/// the grid, and no cell has two entries. A grid with no `cells` is not checked here: the engine
/// checks its numbers when it encodes them.
function checkCells(name: SheetName, grid: SheetGrid | undefined): void {
  if (grid?.cells === undefined) return;
  const { cols, rows, pxWidth, pxHeight, cells } = grid;
  for (const [key, side] of Object.entries({ pxWidth, pxHeight })) {
    if (side > MAX_SHEET_SIDE) {
      throw new AtlasError(
        "ATLAS_CELLS",
        `/${name}/${key}`,
        `${key} ${side} is past ${MAX_SHEET_SIDE}, the longest side of an atlas that the build writes`,
      );
    }
  }
  const entryOfCell = new Map<number, number>();
  for (const [index, { cell }] of cells.entries()) {
    const fail = (message: string): never => {
      throw new AtlasError("ATLAS_CELLS", `/${name}/cells/${index}`, message);
    };
    if (pxWidth % cols !== 0) fail(`pxWidth ${pxWidth} is not a multiple of cols ${cols}`);
    if (pxHeight % rows !== 0) fail(`pxHeight ${pxHeight} is not a multiple of rows ${rows}`);
    if (cell >= cols * rows) {
      fail(`names cell ${cell}: a grid of ${cols} × ${rows} has the cells 0 to ${cols * rows - 1}`);
    }
    const first = entryOfCell.get(cell);
    if (first !== undefined) fail(`names cell ${cell}, which entry ${first} already holds`);
    entryOfCell.set(cell, index);
  }
}

// ── The font file ────────────────────────────────────────────────────────────────────────────────

// The keys of a BMFont file that the build reads. The schema stays the one home of the shape.
interface BmChar {
  id: number;
  x: number;
  y: number;
  width: number;
  height: number;
  xoffset: number;
  yoffset: number;
  xadvance: number;
}
interface BmFont {
  common: { scaleW: number; scaleH: number; lineHeight: number; base: number };
  chars: BmChar[];
}

/// Read a BMFont file and give its numbers as the encoder takes them (`FontNumbers`): `scaleW`,
/// `scaleH`, `lineHeight` and `base`, then eight numbers per glyph. It throws an `AtlasError`
/// (`FONT_SCHEMA`) for the first fault of shape. The engine derives each glyph's place in the atlas,
/// and it refuses a font that its file cannot carry.
export function readFont(json: unknown): FontNumbers {
  const fault = shapeFault(validateFont, json, "does not match font.schema.json");
  if (fault) {
    throw new AtlasError("FONT_SCHEMA", fault.path, fault.message);
  }
  const font = json as BmFont;
  const numbers = [font.common.scaleW, font.common.scaleH, font.common.lineHeight, font.common.base];
  for (const char of font.chars) {
    numbers.push(
      char.id,
      char.x,
      char.y,
      char.width,
      char.height,
      char.xoffset,
      char.yoffset,
      char.xadvance,
    );
  }
  return Float32Array.from(numbers);
}
