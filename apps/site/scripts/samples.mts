// What the site's build and its tests share: where the samples are, which Node runs the package's
// `moveby` command, and how one sample is built.
import { copyFileSync, existsSync, mkdirSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";

export const SITE = join(import.meta.dir, "..");
export const SAMPLES = join(SITE, "samples");
/// The command of the installed package: the one a reader gets from `npm install`.
export const MOVEBY_BIN = join(SITE, "node_modules/@i7r.tech/moveby/bin/moveby.js");
/// Where the build copies each variant's track and scene module, for the playground to fetch.
export const TRACKS = join(SITE, "static/tracks");

/// Every folder under `root` that holds a `scene.moveby`, in a fixed (sorted) order.
function scenesUnder(root: string): string[] {
  const found: string[] = [];
  for (const name of readdirSync(root).sort()) {
    const path = join(root, name);
    if (!statSync(path).isDirectory()) continue;
    if (existsSync(join(path, "scene.moveby"))) found.push(path);
    found.push(...scenesUnder(path));
  }
  return found;
}

/// The samples that build: a folder with a scene and no `expected.txt`.
export function sampleFolders(root = SAMPLES): string[] {
  return scenesUnder(root).filter((folder) => !existsSync(join(folder, "expected.txt")));
}

/// The samples that fail on purpose, to show a reader the error. `expected.txt` holds the first line of
/// the command's output.
export function failingFolders(root = SAMPLES): string[] {
  return scenesUnder(root).filter((folder) => existsSync(join(folder, "expected.txt")));
}

/// The Node that runs `moveby`. The package needs Node 22 or later (`engines`; the compiler calls
/// `Object.groupBy`), and the machine's `node` may be older: it is a fault, never a skip.
export function findNode(): string {
  const candidates = [process.env.MOVEBY_NODE, "node"].filter((path): path is string => Boolean(path));
  const seen: string[] = [];
  for (const candidate of candidates) {
    const run = Bun.spawnSync([candidate, "--version"]);
    const version = run.exitCode === 0 ? run.stdout.toString().trim() : "not found";
    seen.push(`${candidate}: ${version}`);
    if (Number(/^v(\d+)\./.exec(version)?.[1]) >= 22) return candidate;
  }
  throw new Error(
    `moveby needs Node 22 or later, and none was found (${seen.join("; ")}). ` +
      "Put one first on PATH, or set MOVEBY_NODE to its path.",
  );
}

export interface BuildResult {
  exitCode: number;
  output: string;
}

/// `moveby build` on one sample folder, as a reader runs it: the scene, the road and the atlas file (when
/// there is one), the three outputs written beside the scene.
export function buildSample(folder: string, node = findNode()): BuildResult {
  const files = ["scene.moveby", "road.json", ...(existsSync(join(folder, "atlas.json")) ? ["atlas.json"] : [])];
  const run = Bun.spawnSync([node, MOVEBY_BIN, "build", ...files], { cwd: folder });
  return { exitCode: run.exitCode ?? 1, output: run.stdout.toString() + run.stderr.toString() };
}

/// The id of a playground variant: its folder's name.
export function variantId(folder: string): string {
  return folder.split("/").at(-1)!;
}

/// The folders with a `variant.json`: what the playground offers.
export function variantFolders(): string[] {
  return sampleFolders().filter((folder) => existsSync(join(folder, "variant.json")));
}

/// Copy a built variant's two files to `static/tracks/<id>/`.
export function publishVariant(folder: string): string {
  const target = join(TRACKS, variantId(folder));
  mkdirSync(target, { recursive: true });
  for (const name of ["track.bin", "scene.wasm"]) copyFileSync(join(folder, name), join(target, name));
  return relative(SITE, target);
}
