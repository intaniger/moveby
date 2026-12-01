// The command `moveby build` (decisions 1 and 7): it reads the arguments, then it runs one build
// (`shell.ts`), or a build and a watch (`watch.ts`). A usage error exits 2.
//
//   moveby build <scene.moveby> <road.json> [atlas.json] [--out <dir>] [--watch]
import { resolve } from "node:path";
import { language } from "./language";
import type { SceneCompiler } from "./scene";
import { buildOnce, shown, type Command, type Io } from "./shell";
import { watchScene } from "./watch";

/// What the caller of `run` may choose. A test stands in for the compiler, or stops the watch.
export interface Control {
  readonly compiler?: SceneCompiler;
  /// Stops a `--watch` that is running: the watchers close, and `run` answers 0.
  readonly signal?: AbortSignal;
}

export const USAGE = "usage: moveby build <scene.moveby> <road.json> [atlas.json] [--out <dir>] [--watch]";

/// Run `moveby build`. The result is the exit code: 0 for a build, 1 for a fault in an input, 2 for a
/// usage error. A named file that cannot be read is a usage error. With `--watch`, the promise stays
/// open while the watch runs, unless a `signal` stops it.
export async function run(args: readonly string[], io: Io, control: Control = {}): Promise<number> {
  const parsed = parseArguments(args, io.cwd);
  if (typeof parsed === "string") {
    io.err(`moveby build: ${parsed}`);
    io.err(USAGE);
    return 2;
  }
  const compiler = control.compiler ?? language;
  return parsed.watch
    ? watchScene(parsed.command, io, compiler, control.signal)
    : (await buildOnce(parsed.command, io, compiler)).code;
}

/// The arguments of the `build` subcommand (the word `build` is not among them), or why they are a
/// usage error.
function parseArguments(args: readonly string[], cwd: string): { command: Command; watch: boolean } | string {
  const files: string[] = [];
  let out: string | undefined;
  let watching = false;
  for (let at = 0; at < args.length; at++) {
    const argument = args[at]!;
    if (argument === "--out") {
      const folder = args[at + 1];
      if (folder === undefined || folder.startsWith("--")) return "--out needs a folder";
      out = resolve(cwd, folder);
      at++;
    } else if (argument === "--watch") {
      watching = true;
    } else if (argument.startsWith("--")) {
      return `unknown option ${argument}`;
    } else {
      files.push(resolve(cwd, argument));
    }
  }
  const [scene, road, atlas, ...rest] = files;
  if (scene === undefined || road === undefined) return "a scene file and a road file are required";
  if (rest.length > 0) return `one file too many: ${shown(rest[0]!, cwd)}`;
  const paths = atlas === undefined ? { scene, road } : { scene, road, atlas };
  return { command: out === undefined ? { paths } : { paths, out }, watch: watching };
}
