// The reader of `atlas.json`, and of the BMFont file that it names (decision 10). It runs at build time
// and never ships in a page. Two schemas hold the rules of shape, as `road.schema.json` does for the
// road (decision 80): `atlas.schema.json` and `font.schema.json`. A fault of shape has the code
// `ATLAS_SCHEMA` or `FONT_SCHEMA`, with the place that the validator gives.
import Ajv2020 from "ajv/dist/2020";
import atlasSchema from "../atlas.schema.json" with { type: "json" };
import fontSchema from "../font.schema.json" with { type: "json" };
import type { AtlasGrid, FontNumbers } from "./encode";
import { shapeFault } from "./schema";

/// The codes of this reader: one per schema.
export type AtlasErrorCode = "ATLAS_SCHEMA" | "FONT_SCHEMA";

/// One fault in `atlas.json` or in its font file. `code` is stable. `path` is the fault's place in the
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

/// `atlas.json` after its schema. Each key is optional.
export interface Atlas {
  /// The grid of the sprite atlas, for the images of the scene.
  readonly sprites?: AtlasGrid;
  /// The grid of the atlas of the field tiles, for a road that names a tile.
  readonly fields?: AtlasGrid;
  /// The BMFont file of the signs of the scene: a path, relative to the folder of `atlas.json`.
  readonly font?: string;
}

/// Read `atlas.json`. `json` is the parsed file. The reader gives its three keys, or it throws an
/// `AtlasError` (`ATLAS_SCHEMA`) for the first fault of shape.
export function readAtlas(json: unknown): Atlas {
  const fault = shapeFault(validateAtlas, json, "does not match atlas.schema.json");
  if (fault) {
    throw new AtlasError("ATLAS_SCHEMA", fault.path, fault.message);
  }
  // The schema has checked every type, bound and key. The cast only names the keys the reader reads.
  const { sprites, fields, font } = json as Atlas;
  return { sprites, fields, font };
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
