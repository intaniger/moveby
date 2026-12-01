// The pack helper of the package's tests (lib-package): one tarball per test file, packed with its
// file list as JSON. The package's build (`bun run --cwd packages/moveby build`) must have run.
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

export const PACKAGE = join(import.meta.dir, "..");

export interface Packed {
  /// The tarball's path on disk.
  readonly tarball: string;
  /// Every packed path, as npm's JSON lists it: no `package/` head.
  readonly files: string[];
}

const packFolder = mkdtempSync(join(tmpdir(), "moveby-pack-"));

function pack(): Packed {
  if (!existsSync(join(PACKAGE, "dist/index.js"))) {
    throw new Error('dist/ is missing: run "bun run --cwd packages/moveby build" first');
  }
  const run = Bun.spawnSync(["npm", "pack", "--json", "--pack-destination", packFolder], {
    cwd: PACKAGE,
  });
  if (run.exitCode !== 0) {
    throw new Error(`npm pack failed:\n${run.stdout.toString()}${run.stderr.toString()}`);
  }
  const [entry] = JSON.parse(run.stdout.toString()) as { filename: string; files: { path: string }[] }[];
  if (!entry) throw new Error("npm pack printed no entry");
  return { tarball: join(packFolder, entry.filename), files: entry.files.map((file) => file.path) };
}

// The whole run's test files share this module: the folder goes when the process ends, not after
// the first file (a per-file afterAll would delete the tarball the next file still reads).
process.on("exit", () => rmSync(packFolder, { recursive: true, force: true }));

export const packed: Packed = pack();

/// Read one packed file as text (`tar -xOf` — the tarball's entries carry the `package/` head), by
/// its npm-listed path.
export function packedText(path: string): string {
  const run = Bun.spawnSync(["tar", "-xOf", packed.tarball, `package/${path}`]);
  if (run.exitCode !== 0) throw new Error(`the tarball holds no ${path}`);
  return run.stdout.toString();
}

/// The packed paths under one folder of the package.
export const under = (folder: string): string[] =>
  packed.files.filter((path) => path.startsWith(`${folder}/`));
