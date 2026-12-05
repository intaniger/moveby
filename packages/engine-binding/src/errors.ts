/// An error of the library: a stable `code`, and a `message` a person can read. The `.wasm` carries codes
/// only (the engine never ships English), so every message lives on this side of the seam.
export class MovebyError extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = "MovebyError";
    this.code = code;
  }
}

/// The codes that belong to no one layer: the route and the track file. Each layer's codes are in its
/// pass file; scene.ts joins all of them (`ERROR_MESSAGES`). An engine error arrives as an `Error` whose
/// message is the code.
export const CORE_ERRORS = {
  ELEV_MISMATCH: "The elevation data does not match the route: one height for each point of the route.",
  TRACK_EMPTY: "The route has fewer than 2 points, or its text is cut short.",
  WIRE_TRUNCATED: "The track file is cut short or malformed: a value runs past its section.",
  WIRE_TRAILING: "A section of the track file has bytes after its content.",
  WIRE_VERSION:
    "The track file has a format or a section version that this library does not read. Build the file again.",
  WIRE_SECTION:
    "The track file has a section that is unknown, repeated, empty or out of order. Build the file again.",
  WIRE_ROUTE: "The track file has no route section. Build the file again.",
  WIRE_UNSUPPORTED:
    "The track file cannot carry a field span with a texture ground. Use an atlas cell for the span.",
  WIRE_ANIM:
    "The track file holds animation. Animation moved to the scene module. Build the file again without it.",
  WIRE_GLYPH_METRIC:
    "A glyph of the font does not fit the track file: the atlas sides are powers of two, and each glyph rectangle is whole pixels.",
  VIEW_DISTANCE:
    "The view distance must be a number above 0, in metres. Nothing was built.",
} as const;
