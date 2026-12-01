// The shell around the core (decision 3): the thin shell of ONE build. It reads the files, it calls
// `build`, it prints one line, and it writes the three outputs, each to a temporary name in its folder
// and then by a rename (decision 6). A dev server never reads half a file. When an input has a fault,
// it prints the lines and it writes nothing: the last good files stay. The single command runs it once
// (`command.ts`). The watch runs it after each save (`watch.ts`).
import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import type { Resolver } from "moveby-lang";
import { build, type BuildInputs, type BuildResult, type InputFile } from "./build";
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
  /// The files that the build asked for, as absolute paths: the named files, the font file, and each
  /// file of the scene that its resolver looked for. A file that was not there is among them. They are
  /// the files of interest of the watch. A build that failed asked for them too.
  readonly read: readonly string[];
}

/// One build. It reads the files, it builds, it prints one line, and it writes when the build holds.
export async function buildOnce(command: Command, io: Io, compiler: SceneCompiler): Promise<Built> {
  const started = performance.now();
  let read: { inputs: BuildInputs; files: string[] };
  try {
    read = await readInputs(command.paths, io.cwd);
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

  // Three renames, not one. A page that loads between two of them can get a new file beside an old
  // one. One more reload fixes it (decision 6).
  const folder = command.out ?? dirname(command.paths.scene);
  await mkdir(folder, { recursive: true });
  await writeAtomically(join(folder, "track.bin"), result.files["track.bin"]);
  await writeAtomically(join(folder, "scene.wasm"), result.files["scene.wasm"]);
  await writeAtomically(join(folder, "track.d.ts"), result.files["track.d.ts"]);
  return { code: 0, read: [...read.files, ...sceneFiles] };
}

/// A file of the command that cannot be used. The message is the line to print. The exit code is 2 for
/// a file that the command line names, and 1 for the font file: the author did not name that one, so
/// its fault is a fault of the data (decision 5). `files` are the files that were asked for up to the
/// fault, the one that is missing among them: the watch keeps watching them.
class UsageError extends Error {
  constructor(message: string, readonly exit: 1 | 2, readonly files: readonly string[]) {
    super(message);
  }
}

/// Read the files into the inputs of the core. `files` holds the absolute path of every file that was
/// asked for.
///
/// The scene's resolver reads the files that the scene names (`import`, `move`). The one key of
/// `atlas.json` that the shell reads itself is `font`: it needs the path to read the file. The core
/// checks that file against its schema.
async function readInputs(paths: Paths, cwd: string): Promise<{ inputs: BuildInputs; files: string[] }> {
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
    },
    files: [...named, ...(fontFile === undefined ? [] : [fontFile])],
  };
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
