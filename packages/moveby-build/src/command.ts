// The command `moveby build` (decisions 1, 5 and 6): the shell around the core. It reads the files, it
// calls `build`, and it writes the three outputs, each to a temporary name in its folder and then by a
// rename. A dev server never reads half a file. When an input has a fault, it prints the lines and it
// writes nothing: the last good files stay. A usage error exits 2.
//
//   moveby build <scene.moveby> <road.json> [atlas.json] [--out <dir>]
import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import type { Resolver } from "moveby-lang";
import { build, type BuildInputs, type BuildResult, type InputFile } from "./build";
import { diagnosticLine } from "./diagnostics";
import { language } from "./language";
import type { SceneCompiler } from "./scene";

/// What the command prints, and the folder that its relative paths start from. A test gives its own.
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

export const USAGE = "usage: moveby build <scene.moveby> <road.json> [atlas.json] [--out <dir>]";

interface Arguments {
  readonly paths: Paths;
  /// Absolute. Absent: the outputs go to the folder of the scene (decision 1).
  readonly out?: string;
}

/// Run `moveby build`. The result is the exit code: 0 for a build, 1 for a fault in an input, 2 for a
/// usage error. A named file that cannot be read is a usage error. `compiler` is the language; a test
/// stands in for a compiler that answers in a way the real one does not.
export async function run(args: readonly string[], io: Io, compiler: SceneCompiler = language): Promise<number> {
  const parsed = parseArguments(args, io.cwd);
  if (typeof parsed === "string") {
    io.err(`moveby build: ${parsed}`);
    io.err(USAGE);
    return 2;
  }
  let inputs: BuildInputs;
  try {
    inputs = await readInputs(parsed.paths, io.cwd);
  } catch (error) {
    if (!(error instanceof UsageError)) throw error;
    io.err(error.message);
    return error.exit;
  }

  const started = performance.now();
  const result = await build(inputs, compiler);
  report(result, started, io);
  if (!result.ok) return 1;

  // Three renames, not one. A page that loads between two of them can get a new file beside an old
  // one. One more reload fixes it (decision 6).
  const folder = parsed.out ?? dirname(parsed.paths.scene);
  await mkdir(folder, { recursive: true });
  await writeAtomically(join(folder, "track.bin"), result.files["track.bin"]);
  await writeAtomically(join(folder, "scene.wasm"), result.files["scene.wasm"]);
  await writeAtomically(join(folder, "track.d.ts"), result.files["track.d.ts"]);
  return 0;
}

/// The arguments of the `build` subcommand (the word `build` is not among them), or why they are a
/// usage error.
function parseArguments(args: readonly string[], cwd: string): Arguments | string {
  const files: string[] = [];
  let out: string | undefined;
  for (let at = 0; at < args.length; at++) {
    const argument = args[at]!;
    if (argument === "--out") {
      const folder = args[at + 1];
      if (folder === undefined || folder.startsWith("--")) return "--out needs a folder";
      out = resolve(cwd, folder);
      at++;
    } else if (argument.startsWith("--")) {
      return `unknown option ${argument}`;
    } else {
      files.push(resolve(cwd, argument));
    }
  }
  const [scene, road, atlas, ...rest] = files;
  if (scene === undefined || road === undefined) return "a scene file and a road file are required";
  if (rest.length > 0) return `one file too many: ${shown(rest[0]!, cwd)}`;
  return { paths: atlas === undefined ? { scene, road } : { scene, road, atlas }, out };
}

/// A file of the command that cannot be used. The message is the line to print. The exit code is 2 for
/// a file that the command line names, and 1 for the font file: the author did not name that one, so
/// its fault is a fault of the data (decision 5).
class UsageError extends Error {
  constructor(message: string, readonly exit: 1 | 2) {
    super(message);
  }
}

/// Read the files into the inputs of the core.
///
/// The scene's resolver reads the files that the scene names (`import`, `move`). The one key of
/// `atlas.json` that the shell reads itself is `font`: it needs the path to read the file. The core
/// checks that file against its schema.
async function readInputs(paths: Paths, cwd: string): Promise<BuildInputs> {
  const texts = new Map<string, string>();
  for (const path of [paths.scene, paths.road, paths.atlas]) {
    if (path === undefined) continue;
    try {
      texts.set(path, await readFile(path, "utf8"));
    } catch (error) {
      throw new UsageError(`moveby build: cannot read ${shown(path, cwd)}: ${reasonOf(error)}`, 2);
    }
  }
  const file = (path: string): InputFile => ({ text: texts.get(path)!, name: shown(path, cwd) });

  let font: BuildInputs["font"];
  const fontPath = paths.atlas === undefined ? undefined : fontPathOf(texts.get(paths.atlas)!);
  if (paths.atlas !== undefined && fontPath !== undefined) {
    const path = resolve(dirname(paths.atlas), fontPath);
    try {
      font = { text: await readFile(path, "utf8"), name: shown(path, cwd) };
    } catch (error) {
      throw new UsageError(
        diagnosticLine({
          code: "FONT_SCHEMA",
          file: shown(path, cwd),
          message: `cannot read the file: ${reasonOf(error)}`,
        }),
        1,
      );
    }
  }
  return {
    scene: {
      text: texts.get(paths.scene)!,
      uri: pathToFileURL(paths.scene).href,
      resolve: fromDisk,
    },
    road: file(paths.road),
    atlas: paths.atlas === undefined ? undefined : file(paths.atlas),
    font,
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
      const file = diagnostic.file.startsWith("file:")
        ? shown(fileURLToPath(diagnostic.file), io.cwd)
        : diagnostic.file;
      io.err(diagnosticLine({ ...diagnostic, file }));
    }
  }
  const clock = new Date().toTimeString().slice(0, 8);
  io.out(`${clock}  ${summary(result)}  ${Math.round(performance.now() - started)} ms`);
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

/// A path as the command shows it and names it: its path from the folder of the command.
function shown(path: string, cwd: string): string {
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
