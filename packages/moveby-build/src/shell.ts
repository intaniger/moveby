// The shell around the core (decision 3): the thin shell of ONE build. It reads the files, it calls
// `build`, it prints one line, and it writes the outputs, each to a temporary name in its folder
// and then by a rename (decision 6). A dev server never reads half a file. When an input has a fault,
// it prints the lines and it writes nothing: the last good files stay. The single command runs it once
// (`command.ts`). The watch runs it after each save (`watch.ts`).
import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import type { Resolver } from "@i7r.tech/moveby-lang";
import { SHEET_FILES, build, type BuildInputs, type BuildResult, type InputFile } from "./build";
import type { SheetName } from "./atlas";
import { diagnosticLine } from "./diagnostics";
import type { SceneCompiler } from "./scene";

/// What the shell prints, and the folder that its relative paths start from. A test gives its own.
export interface Io {
  /// One line per build: the time and the sizes, or the count of the diagnostics.
  readonly out: (line: string) => void;
  /// The diagnostics, one line each.
  readonly err: (line: string) => void;
  readonly cwd: string;
}

/// The files of the command, as absolute paths.
export interface Paths {
  readonly scene: string;
  readonly road: string;
  readonly atlas?: string;
}

/// Everything a build needs, once the arguments are read.
export interface Command {
  readonly paths: Paths;
  /// Absolute. Absent: the outputs go to the folder of the scene (decision 1).
  readonly out?: string;
}

/// What one build came to.
export interface Built {
  /// The exit code that the single command gives for this build: 0, 1, or 2 for a file that cannot be
  /// read.
  readonly code: number;
  /// The files that the build asked for, as absolute paths: the named files, the font file, each
  /// image of the atlas, and each file of the scene that its resolver looked for. A file that was not there is among them. They are
  /// the files of interest of the watch. A build that failed asked for them too.
  readonly read: readonly string[];
}

/// One build. It reads the files, it builds, it prints one line, and it writes when the build holds.
export async function buildOnce(command: Command, io: Io, compiler: SceneCompiler): Promise<Built> {
  const started = performance.now();
  const folder = command.out ?? dirname(command.paths.scene);
  let read: { inputs: BuildInputs; files: string[] };
  try {
    read = await readInputs(command.paths, folder, io.cwd);
  } catch (error) {
    if (!(error instanceof UsageError)) throw error;
    io.err(error.message);
    // A build that could not read a file says its line too: one line per build (decision 7).
    io.out(`${clock()}  ${error.exit === 1 ? "1 diagnostic" : "not built: a file cannot be read"}  ${millisSince(started)} ms`);
    return { code: error.exit, read: error.files };
  }

  const result = await build(read.inputs, compiler);
  report(result, started, io);
  const sceneFiles = result.read.flatMap((uri) => (uri.startsWith("file:") ? [fileURLToPath(uri)] : []));
  if (!result.ok) return { code: 1, read: [...read.files, ...sceneFiles] };

  // One rename per file, not one for all: the track first, then each atlas image. A page that loads
  // between two of them can get a new file beside an old one. One more reload fixes it (decision 6).
  await mkdir(folder, { recursive: true });
  for (const [name, content] of Object.entries(result.files)) {
    await writeAtomically(join(folder, name), content);
  }
  return { code: 0, read: [...read.files, ...sceneFiles] };
}

/// A file of the command that cannot be used. The message is the line to print. The exit code is 2 for
/// a file that the command line names, and 1 for the font file and for an image of the atlas: the
/// author did not name those there, so their fault is a fault of the data (decision 5). `files` are the files that were asked for up to the
/// fault, the one that is missing among them: the watch keeps watching them.
class UsageError extends Error {
  constructor(message: string, readonly exit: 1 | 2, readonly files: readonly string[]) {
    super(message);
  }
}

/// Read the files into the inputs of the core. `files` holds the absolute path of every file that was
/// asked for.
///
/// The scene's resolver reads the files that the scene names (`import`, `move`). The shell reads two
/// things of `atlas.json` itself, because it needs their paths to read the files: `font`, and the
/// `image` of each entry of `cells`. The core checks what they hold. `folder` is where the outputs go.
async function readInputs(
  paths: Paths,
  folder: string,
  cwd: string,
): Promise<{ inputs: BuildInputs; files: string[] }> {
  const named = [paths.scene, paths.road, paths.atlas].filter((path) => path !== undefined);
  const texts = new Map<string, string>();
  for (const path of named) {
    try {
      texts.set(path, await readFile(path, "utf8"));
    } catch (error) {
      throw new UsageError(`moveby build: cannot read ${shown(path, cwd)}: ${reasonOf(error)}`, 2, named);
    }
  }
  const file = (path: string): InputFile => ({ text: texts.get(path)!, name: shown(path, cwd) });

  let font: InputFile | undefined;
  let fontFile: string | undefined;
  const fontPath = paths.atlas === undefined ? undefined : fontPathOf(texts.get(paths.atlas)!);
  if (paths.atlas !== undefined && fontPath !== undefined) {
    fontFile = resolve(dirname(paths.atlas), fontPath);
    try {
      font = { text: await readFile(fontFile, "utf8"), name: shown(fontFile, cwd) };
    } catch (error) {
      throw new UsageError(
        diagnosticLine({
          code: "FONT_SCHEMA",
          file: shown(fontFile, cwd),
          message: `cannot read the file: ${reasonOf(error)}`,
        }),
        1,
        [...named, fontFile],
      );
    }
  }
  const beforeImages = [...named, ...(fontFile === undefined ? [] : [fontFile])];
  const { images, files: imageFiles } =
    paths.atlas === undefined
      ? { images: new Map<string, Uint8Array>(), files: [] }
      : await readImages(texts.get(paths.atlas)!, paths.atlas, folder, cwd, beforeImages);

  return {
    inputs: {
      scene: {
        text: texts.get(paths.scene)!,
        uri: pathToFileURL(paths.scene).href,
        resolve: fromDisk,
      },
      road: file(paths.road),
      atlas: paths.atlas === undefined ? undefined : file(paths.atlas),
      font,
      images,
    },
    files: [...beforeImages, ...imageFiles],
  };
}

/// Read each image that `atlas.json` names in `cells`, from the folder of that file. `images` is keyed
/// by the path as `atlas.json` writes it, and `files` holds the absolute paths. `before` is every file
/// asked for so far.
///
/// An image that cannot be read is a fault of the data. So is an image that the build would write: the
/// build would replace the author's file with the atlas, and a watch would then build without end.
async function readImages(
  atlasText: string,
  atlasPath: string,
  folder: string,
  cwd: string,
  before: readonly string[],
): Promise<{ images: Map<string, Uint8Array>; files: string[] }> {
  const { written, named } = cellsOf(atlasText);
  const files = named.map((image) => resolve(dirname(atlasPath), image));
  // The compare ignores case: on macOS `Sprites.png` and `sprites.png` are one file.
  const outputs = new Set(written.map((sheet) => join(folder, SHEET_FILES[sheet]).toLowerCase()));
  const images = new Map<string, Uint8Array>();
  for (const [index, image] of named.entries()) {
    const path = files[index]!;
    const fault = (message: string): UsageError =>
      new UsageError(
        diagnosticLine({ code: "ATLAS_IMAGE", file: shown(path, cwd), message }),
        1,
        [...before, ...files],
      );
    if (outputs.has(path.toLowerCase())) {
      throw fault("the build writes this file: give the source image another name, or use --out");
    }
    try {
      images.set(image, await readFile(path));
    } catch (error) {
      throw fault(`cannot read the file: ${reasonOf(error)}`);
    }
  }
  return { images, files };
}

/// What the shell needs of the `cells` of `atlas.json`. `written`: the grids that have the key, so the
/// build writes their atlas, also when the list is empty. `named`: each image that an entry names with
/// a string. A file of another shape gives nothing here: the core reports it (`ATLAS_SCHEMA`).
function cellsOf(atlasText: string): { written: SheetName[]; named: string[] } {
  let atlas: Partial<Record<SheetName, { cells?: unknown } | null>> | null;
  try {
    atlas = JSON.parse(atlasText);
  } catch {
    return { written: [], named: [] };
  }
  const written: SheetName[] = [];
  const named: string[] = [];
  for (const sheet of Object.keys(SHEET_FILES) as SheetName[]) {
    const cells = atlas?.[sheet]?.cells;
    if (!Array.isArray(cells)) continue;
    written.push(sheet);
    for (const entry of cells as ({ image?: unknown } | null)[]) {
      if (typeof entry?.image === "string" && entry.image !== "") named.push(entry.image);
    }
  }
  return { written, named };
}

/// The path of the font that `atlas.json` names, when it names one with a string.
function fontPathOf(atlasText: string): string | undefined {
  try {
    const font = (JSON.parse(atlasText) as { font?: unknown }).font;
    return typeof font === "string" ? font : undefined;
  } catch {
    return undefined;
  }
}

/// Reads a file that a scene names, from the folder of the file that wrote the path. No text says that
/// there is no such file: the compiler makes a diagnostic of it.
const fromDisk: Resolver = async (path, importer) => {
  try {
    return await readFile(fileURLToPath(new URL(path, importer)), "utf8");
  } catch {
    return undefined;
  }
};

/// One line per build (decision 7): the time, then the sizes, or the count of the diagnostics. The
/// diagnostics come first, one line each.
function report(result: BuildResult, started: number, io: Io): void {
  if (!result.ok) {
    for (const diagnostic of result.diagnostics) {
      io.err(diagnosticLine({ ...diagnostic, file: shownFile(diagnostic.file, io.cwd) }));
    }
  }
  const clockText = clock();
  io.out(`${clockText}  ${summary(result)}  ${millisSince(started)} ms`);
}

function summary(result: BuildResult): string {
  if (!result.ok) {
    const count = result.diagnostics.length;
    return `${count} diagnostic${count === 1 ? "" : "s"}`;
  }
  const size = (content: Uint8Array | string): number =>
    typeof content === "string" ? Buffer.byteLength(content) : content.byteLength;
  return Object.entries(result.files)
    .map(([name, content]) => `${name} ${size(content)} B`)
    .join(", ");
}

/// The time of day of a line: `HH:MM:SS`.
function clock(): string {
  return new Date().toTimeString().slice(0, 8);
}

function millisSince(started: number): number {
  return Math.round(performance.now() - started);
}

/// The file of a diagnostic as the shell shows it. A file of the scene is a `file:` URL. Every other
/// file already is the name that the caller gave it.
function shownFile(file: string, cwd: string): string {
  return file.startsWith("file:") ? shown(fileURLToPath(file), cwd) : file;
}

/// A path as the shell shows it and names it: its path from the folder of the command.
export function shown(path: string, cwd: string): string {
  return relative(cwd, path);
}

/// Write a file so that a reader never sees half of it (ST1). The temporary file is in the same folder,
/// so the rename stays on one file system. POSIX `rename()` replaces the target in one step.
async function writeAtomically(path: string, content: Uint8Array | string): Promise<void> {
  const temporary = `${path}.${process.pid}.tmp`;
  await writeFile(temporary, content);
  await rename(temporary, path);
}

function reasonOf(error: unknown): string {
  const code = (error as NodeJS.ErrnoException | null)?.code;
  return code ?? (error instanceof Error ? error.message : String(error));
}
