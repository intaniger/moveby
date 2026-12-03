// The watch (decisions 7 and 14): one build, then a build again when a file of interest changes.
//
//   first build ─► one line ─► follow the files of interest ─► one fs.watch per folder
//                                                                    │ an event names a file
//      ┌─────────────────────────────────────────────────────────┤ is it a name of interest, and not
//      │ no: dropped                                               │ an output or a temporary file?
//      │                                                           ▼ yes
//      │                                     the timer starts again: 50 ms ─► one build ─► one line ─► follow
//      └─────────────────────────────────────────────────────────┘
//
// The files of interest are the files that the last build asked for: the named inputs, the font file,
// each image of the atlas, and each file that the scene's resolver looked for. A file that was not there is among them, so that
// the watch sees it appear. The set changes after each build. The watch is on folders, not on files: an
// editor that saves by a temporary file and a rename replaces the file, and a watch on the file would
// follow the old one away (Node.js documentation, `fs.watch`, "Caveats", "Inodes").
//
// So the outputs and the temporary files of the build give events too, in a watched folder. The filter
// drops them. An event that names no file is dropped as well: a rebuild that the build itself caused
// would never end.
//
// A folder of interest goes the same way as a file. One that is not there yet cannot be watched
// (`fs.watch` throws). Its parent watches for the folder's own name. One that is watched is also a name
// of interest in its parent, when the parent is watched. So a folder that goes away, and one that
// comes back, each start a build. A folder is watched again after the first build that asks for it
// while it is there.
import { existsSync, watch, type FSWatcher } from "node:fs";
import { basename, dirname } from "node:path";
import { buildOnce, type Command, type Io } from "./shell";
import type { SceneCompiler } from "./scene";

/// How long the watch waits after the last event before it builds (decision 7). Saves inside this
/// window are one build.
export const DEBOUNCE_MS = 50;

/// The files that the watch never reacts to, in whatever folder they are: the three outputs of every
/// build, and the temporary file of each (decision 6, ST1). The atlas images that a build writes are
/// not here: a source image may have the same name in another folder. The shell refuses a source that
/// is a file it writes, so a written atlas is never a file of interest.
const OUTPUT = /^(track\.bin|scene\.wasm|track\.d\.ts)(\.\d+\.tmp)?$/;

/**
 * Build, and build again after each save of a file of interest. Each build prints one line, as the
 * single command does. The promise stays open while the watch runs. It comes back with 2 when a named
 * file cannot be read at the start, because then there is nothing to watch. A `signal` stops it: the
 * watchers close, and it comes back with 0.
 */
export async function watchScene(
  command: Command,
  io: Io,
  compiler: SceneCompiler,
  signal?: AbortSignal,
): Promise<number> {
  /** A watcher for each watched folder. */
  const watchers = new Map<string, FSWatcher>();
  /** For each watched folder, the names it reacts to. The listener of the folder reads this set when an
   * event comes, so each `follow` changes it in place. */
  const namesOfInterest = new Map<string, Set<string>>();
  let timer: NodeJS.Timeout | undefined;
  let running = false;
  /** A save came in while a build ran: one more build follows it. */
  let again = false;

  /** Every event of a burst starts the timer again. So the build runs 50 ms after the last one. */
  const schedule = (): void => {
    clearTimeout(timer);
    timer = setTimeout(() => void build(), DEBOUNCE_MS);
  };

  const build = async (): Promise<void> => {
    if (running) {
      again = true;
      return;
    }
    running = true;
    try {
      const { read } = await buildOnce(command, io, compiler);
      follow(read);
    } finally {
      running = false;
      if (again) {
        again = false;
        schedule();
      }
    }
  };

  /** Watch the folder of each file of interest. A folder that no file of interest lives in any more is let go. */
  const follow = (files: readonly string[]): void => {
    /** The folders to watch, each with the names it reacts to. */
    const watched = new Map<string, Set<string>>();
    const add = (folder: string, name: string): void => {
      const names = watched.get(folder) ?? new Set<string>();
      names.add(name);
      watched.set(folder, names);
    };
    for (const file of files) {
      const folder = dirname(file);
      if (existsSync(folder)) add(folder, basename(file));
      else if (existsSync(dirname(folder))) add(dirname(folder), basename(folder));
    }
    // A watched folder is a name of interest in a watched parent.
    for (const folder of watched.keys()) {
      if (watched.has(dirname(folder))) add(dirname(folder), basename(folder));
    }

    for (const [folder, watcher] of watchers) {
      if (!watched.has(folder)) {
        watcher.close();
        watchers.delete(folder);
        namesOfInterest.delete(folder);
      }
    }
    for (const [folder, names] of watched) {
      const known = namesOfInterest.get(folder) ?? new Set<string>();
      known.clear();
      for (const name of names) known.add(name);
      namesOfInterest.set(folder, known);
      if (watchers.has(folder)) continue;
      try {
        const watcher = watch(folder, (_event, name) => {
          // `name` is a name in the folder. An event that names nothing is dropped: a rebuild that the
          // build itself caused would never end.
          if (name === null) return;
          const changed = basename(name);
          if (known.has(changed) && !OUTPUT.test(changed)) schedule();
        });
        // A folder that goes away under the watch is let go. The next build that asks for it while it
        // is there watches it again.
        watcher.on("error", () => {
          watcher.close();
          watchers.delete(folder);
        });
        watchers.set(folder, watcher);
      } catch {
        // It went away between the look and the watch. The next build asks for it again.
      }
    }
  };

  const stop = (): void => {
    clearTimeout(timer);
    for (const watcher of watchers.values()) watcher.close();
    watchers.clear();
  };
  signal?.addEventListener("abort", stop, { once: true });

  const first = await buildOnce(command, io, compiler);
  if (first.code === 2) return 2;
  follow(first.read);
  return new Promise<number>((resolve) => {
    signal?.addEventListener("abort", () => resolve(0), { once: true });
  });
}
