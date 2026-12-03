// One fault of a build, and the line the command prints for it (decisions 5 and 12).

/**
 * One fault: a stable code, the file it is in, the place that its source gives, and a message.
 *
 * The code is one of decision 11's (`SCENE_COMPILE`, `SCENE_DEPTH`, `SCENE_LIMIT`, `SCENE_VERIFY`,
 * `SCENE_INTERNAL`), one of `checkScene` (`SCENE_*`), one of `readRoad` (`RoadErrorCode`), one of
 * `ATLAS_SCHEMA`, `ATLAS_CELLS`, `ATLAS_IMAGE`, `ATLAS_MISSING` and `FONT_SCHEMA`, or an engine code
 * (`WIRE_*`): the engine can refuse a number that the build's own checks let through.
 */
export interface Diagnostic {
  readonly code: string;
  /**
   * The file the fault is in. A file of the scene is a `file:` URL: an imported file is known to the
   * build by its URL only. Every other file is the name the caller gave it.
   */
  readonly file: string;
  /** The line, when the source gives one: the declaration of an object of the scene. */
  readonly line?: number;
  /** The place in a JSON file, as a JSON pointer: `/lanes/0/from`. */
  readonly path?: string;
  /** For a person. */
  readonly message: string;
}

/**
 * The line the command prints: the most that the source gives (decision 12). The place comes first,
 * then the code, then the message, two spaces between each.
 *
 * | the source                       | the line                            |
 * |----------------------------------|-------------------------------------|
 * | an object of the scene           | `file:line  CODE  message`           |
 * | a fault at a place of a JSON file| `file#/json/path  CODE  message`     |
 * | anything else                    | `file  CODE  message`                |
 */
export function diagnosticLine(diagnostic: Diagnostic): string {
  const { file, line, path, code, message } = diagnostic;
  const place =
    line !== undefined ? `${file}:${line}` : path !== undefined ? `${file}#${path}` : file;
  // One diagnostic is one physical line. The language's messages can hold line breaks (a syntax
  // error lists the tokens it expected), and an editor's problem matcher reads line by line.
  return `${place}  ${code}  ${message.replace(/\s+/g, " ")}`;
}
