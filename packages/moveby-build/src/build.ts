// The core of a build (decision 3): inputs in, outputs out. One pure function. It reads no file and it
// writes no file: its inputs are texts, and the bytes of the images of the atlas. The two things that
// reach out are given by the caller: the scene's resolver, and the compiler. The command, the watch
// and the studio preview all call this core.
//
//   scene.moveby ─► compileScene ─► scene.wasm · track.d.ts · what the scene needs ─┐
//   road.json ────► readRoad ──────────────────────────────────────────────────────┤
//   atlas.json ───► readAtlas ─► the grids ──┐                                     ├─► encodeTrack ─► track.bin
//   the font ─────► readFont ─► the numbers ─┴─────────────────────────────────────┘
//   each image of a grid's `cells` ─► packGrid ─► encodePng ─► sprites.png · fields.png
import { CORE_ERRORS } from "@repo/engine-binding/errors";
import { AtlasError, readAtlas, readFont, type Atlas, type SheetName } from "./atlas";
import type { Diagnostic } from "./diagnostics";
import { encodeTrack } from "./encode";
import { packGrid } from "./pack";
import { encodePng } from "./png";
import { RoadError, readRoad, type Road } from "./road";
import {
  compileScene,
  declarationOf,
  type SceneBuilt,
  type SceneCompiler,
  type SceneFiles,
  type SceneInput,
} from "./scene";

/// One input file beside the scene: its text, and the name that the diagnostics give it.
export interface InputFile {
  readonly text: string;
  readonly name: string;
}

/// What a build takes. `atlas` and `font` are absent when the caller has none.
export interface BuildInputs {
  /// The scene. The command gives it a resolver that reads from disk.
  readonly scene: SceneInput;
  /// `road.json`.
  readonly road: InputFile;
  /// `atlas.json`.
  readonly atlas?: InputFile;
  /// The BMFont file that `atlas.json` names.
  readonly font?: InputFile;
  /// The bytes of each image that a grid of `atlas.json` names in `cells`, by the path as the file
  /// writes it. An image that is not here is a fault of the build (`ATLAS_IMAGE`).
  readonly images?: ReadonlyMap<string, Uint8Array>;
}

/// The file name of each atlas that the build can write.
export const SHEET_FILES = { sprites: "sprites.png", fields: "fields.png" } as const;

/// The outputs of a build, by file name: always the first three, and the atlas of each grid that has
/// `cells`.
export interface BuiltFiles {
  readonly "track.bin": Uint8Array;
  readonly "scene.wasm": Uint8Array;
  readonly "track.d.ts": string;
  readonly "sprites.png"?: Uint8Array;
  readonly "fields.png"?: Uint8Array;
}

/// A build's result: the files, or the diagnostics. `read` lists the files of the scene that the
/// build asked for, as URIs: the scene's, then each file that its resolver looked for. A file that was
/// not there is among them. A build that failed asked for them too. The watch follows them.
export type BuildResult =
  | { readonly ok: true; readonly files: BuiltFiles; readonly read: readonly string[] }
  | { readonly ok: false; readonly diagnostics: readonly Diagnostic[]; readonly read: readonly string[] };

/// The using group that the library reserves for assets (decision 65: `ASSET_GROUP` in
/// `engine-binding/src/scene-module.ts`). The build reads it to find the image that binds an asset.
const ASSET_GROUP = "moveby.asset.";

/**
 * Build a track from the inputs. The stages run in the order of the arguments: the scene, the road,
 * `atlas.json`, its font, then the needs (decision 2), then the encoding, then the atlas images. The
 * first stage that fails gives the diagnostics.
 */
export async function build(inputs: BuildInputs, compiler: SceneCompiler): Promise<BuildResult> {
  const scene = await compileScene(inputs.scene, compiler);
  if (!scene.ok) return scene;
  const read = scene.read;
  try {
    const roadJson = parseJson(inputs.road, "ROAD_SCHEMA");
    const road = readPart(inputs.road, () => readRoad(roadJson));
    // Bound first: a property of `inputs` is not known to stay defined inside a callback.
    const atlasFile = inputs.atlas;
    const fontFile = inputs.font;
    const atlas: Atlas = atlasFile
      ? readPart(atlasFile, () => readAtlas(parseJson(atlasFile, "ATLAS_SCHEMA")))
      : {};
    const font = fontFile
      ? readPart(fontFile, () => readFont(parseJson(fontFile, "FONT_SCHEMA")))
      : undefined;

    const missing = missingPart({
      scene: scene.scene,
      road,
      roadJson,
      atlas,
      hasFont: font !== undefined,
      hasAtlas: atlasFile !== undefined,
      roadName: inputs.road.name,
      files: { uri: inputs.scene.uri, read, manifest: scene.scene.manifest },
    });
    if (missing) throw new InputFault(missing);

    let track: Uint8Array;
    try {
      track = encodeTrack(road, { fields: atlas.fields, sprites: atlas.sprites, font });
    } catch (error) {
      throw new InputFault(engineRefusal(error, inputs));
    }
    const sheets = atlasFile ? packSheets(atlasFile, atlas, inputs.images ?? new Map()) : {};
    return {
      ok: true,
      files: {
        "track.bin": track,
        "scene.wasm": scene.scene.bytes,
        "track.d.ts": scene.scene.types,
        ...sheets,
      },
      read,
    };
  } catch (error) {
    if (!(error instanceof InputFault)) throw error;
    return { ok: false, diagnostics: [error.diagnostic], read };
  }
}

/// The atlas image of each grid that has `cells`, as a PNG, by its file name. A grid with no `cells`
/// gets no key: the author makes that image.
function packSheets(
  atlasFile: InputFile,
  atlas: Atlas,
  images: ReadonlyMap<string, Uint8Array>,
): Partial<Pick<BuiltFiles, "sprites.png" | "fields.png">> {
  const sheets: { "sprites.png"?: Uint8Array; "fields.png"?: Uint8Array } = {};
  for (const name of Object.keys(SHEET_FILES) as SheetName[]) {
    const grid = atlas[name];
    if (grid?.cells === undefined) continue;
    const rgba = readPart(atlasFile, () => packGrid(name, grid, images));
    sheets[SHEET_FILES[name]] = encodePng(grid.pxWidth, grid.pxHeight, rgba);
  }
  return sheets;
}

/// What decides whether each need of the scene and of the road has its part of `atlas.json`.
interface Needs {
  readonly scene: SceneBuilt;
  readonly road: Road;
  /// The parsed road, for the place that names a tile.
  readonly roadJson: unknown;
  readonly atlas: Atlas;
  /// The name that the diagnostics give the road.
  readonly roadName: string;
  /// Whether a font file was read, and whether an `atlas.json` was given.
  readonly hasFont: boolean;
  readonly hasAtlas: boolean;
  readonly files: SceneFiles;
}

/// The first part of `atlas.json` that the scene or the road needs and the file does not hold
/// (decision 2): the first asset, then the first sign, then the first field tile. `undefined` when each
/// need has its part. The line names where the need is: the image that binds the asset, the sign, or
/// the place in the road that names the tile.
function missingPart(needs: Needs): Diagnostic | undefined {
  const { scene, road, roadJson, atlas, files } = needs;
  const need = (
    what: string,
    key: string,
    file: string,
    where?: { readonly line?: number; readonly path?: string },
  ): Diagnostic => ({
    code: "ATLAS_MISSING",
    file,
    ...where,
    message: `${what}, which needs "${key}" in atlas.json: ${
      needs.hasAtlas ? "the file does not have it" : "no atlas.json was given"
    }`,
  });
  // The line of an output of the scene, or the scene file alone when the language names no place.
  const at = (name: string): { file: string; line?: number } => {
    const found = declarationOf(name, files);
    return found ? { file: found.file, line: found.line } : { file: files.uri };
  };

  const [asset] = scene.plan.assets;
  if (asset !== undefined && atlas.sprites === undefined) {
    // The image that binds the asset: its kind argument is the using word of the asset's leaf.
    const using = scene.plan.using.indexOf(`${ASSET_GROUP}${asset}`);
    const image = scene.plan.objects.find(
      (object) => object.assetSlot - scene.plan.dynamic.length === using,
    );
    const place = at(image?.name ?? "");
    return need(
      `the image "${image?.name ?? "?"}" binds the asset "${asset}"`,
      "sprites",
      place.file,
      { line: place.line },
    );
  }
  const [label] = scene.plan.labels;
  if (label !== undefined && !needs.hasFont) {
    const place = at(label.name);
    return need(`the sign "${label.name}" needs a font`, "font", place.file, { line: place.line });
  }
  if (road.fieldRecords.length > 0 && atlas.fields === undefined) {
    // The road is read, so each entry of `along` is well formed. The first side it names is the tile.
    const along = (roadJson as { fields?: { along?: Record<string, unknown>[] } }).fields?.along ?? [];
    for (const [index, entry] of along.entries()) {
      for (const side of ["left", "right"] as const) {
        const tile = entry[side];
        if (typeof tile === "string") {
          return need(`the road names the tile "${tile}" on the ${side}`, "fields", needs.roadName, {
            path: `/fields/along/${index}/${side}`,
          });
        }
      }
    }
  }
  return undefined;
}

/// The engine refused a number that the build's checks let through. Its code is stable, and the binding
/// holds its message. The file is the one that holds what it refused. The refusal that a build can
/// reach is `WIRE_GLYPH_METRIC`: an atlas side of the font is not a power of two, or a glyph sits past
/// the 256 pixels that the track file holds for a place.
function engineRefusal(error: unknown, inputs: BuildInputs): Diagnostic {
  const code = error instanceof Error ? error.message : String(error);
  const file = inputs.font ?? inputs.atlas ?? inputs.road;
  const message = (CORE_ERRORS as Record<string, string>)[code] ?? "The engine refused the track.";
  return { code, file: file.name, message };
}

/// A fault of one input, on its way out of the core as a diagnostic.
class InputFault extends Error {
  constructor(readonly diagnostic: Diagnostic) {
    super(diagnostic.message);
  }
}

/// Parse a JSON input. A text that is not JSON is a fault of the file's shape, so it has the code of
/// the file's schema.
function parseJson(file: InputFile, code: string): unknown {
  try {
    return JSON.parse(file.text);
  } catch (error) {
    throw new InputFault({
      code,
      file: file.name,
      path: "/",
      message: `is not JSON: ${error instanceof Error ? error.message : String(error)}`,
    });
  }
}

/// What a reader gives for an input. A reader throws `RoadError` or `AtlasError` for its first fault:
/// the fault becomes the diagnostic of the input.
function readPart<T>(file: InputFile, read: () => T): T {
  try {
    return read();
  } catch (error) {
    if (!(error instanceof RoadError || error instanceof AtlasError)) throw error;
    throw new InputFault({
      code: error.code,
      file: file.name,
      path: error.path,
      message: error.message,
    });
  }
}
