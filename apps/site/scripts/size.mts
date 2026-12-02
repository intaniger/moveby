// The size of the installed package, as a page loads it (landing-page Phase 3). The page's size fact reads the
// file that this script writes, `src/lib/generated/size.json`, and a test measures again by another route.
//
// The method: the package's JS is minified with Bun's bundler (`bun build --minify --target=browser`, here as
// `Bun.build`, one output) and gzipped at level 9. The engine's `.wasm` is gzipped at level 9. The total is their
// sum. The JS part holds the entry `dist/index.js` and the engine's JS glue, which the bundler inlines.
//
// The gzip is `Bun.gzipSync`. A deflate stream at level 9 is not one number: for the JS and the `.wasm` of
// `0.0.21-ywc` the reference zlib (Apple `gzip -9 -n`, Node 18) gives 23 638 + 54 186 = 77 824 B, Node 24 gives
// 23 814 + 54 501 = 78 315 B, and Bun gives 23 814 + 54 473 = 78 287 B. The build must give the same number on
// every machine, so it uses the one implementation that this repository pins (bun 1.3.10), and not whichever
// Node `findNode` meets. All three round to the same kilobytes (24, 54 and 78).
//
// Bundlephobia counts 78 125 B for the same version (21 046 + 2 482 + 54 597 gzip, read 2026-12-02). Bun's figure
// is 162 B (0.21 %) more: the minifier and the deflate implementation differ. Brotli is not measured.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { SITE } from "./samples.mts";

export const PACKAGE = join(SITE, "node_modules/@i7r.tech/moveby");
export const SIZE_JSON = join(SITE, "src/lib/generated/size.json");

/// What `size.json` holds: bytes, gzipped. `version` is the installed package's.
export interface Size {
  version: string;
  js: number;
  engine: number;
  total: number;
}

/// The gzip length of `bytes` at level 9.
const gzipLength = (bytes: Uint8Array) => Bun.gzipSync(bytes, { level: 9 }).length;

/// Measure the installed package. A bundle that is not one file, or a missing file, is a fault: a size that
/// leaves a part out is a wrong number on a page.
export async function measureSize(): Promise<Size> {
  const manifest = JSON.parse(readFileSync(join(PACKAGE, "package.json"), "utf8")) as { version: string };
  const built = await Bun.build({ entrypoints: [join(PACKAGE, "dist/index.js")], minify: true, target: "browser" });
  if (!built.success || built.outputs.length !== 1) {
    throw new Error(`the package's JS did not bundle into one file (${built.outputs.length} outputs): ${built.logs.join("\n")}`);
  }
  const js = gzipLength(new Uint8Array(await built.outputs[0]!.arrayBuffer()));
  const engine = gzipLength(new Uint8Array(readFileSync(join(PACKAGE, "dist/engine/wasm_engine_bg.wasm"))));
  return { version: manifest.version, js, engine, total: js + engine };
}

/// Write `src/lib/generated/size.json`, which the home page reads. Not in version control.
export async function writeSize(): Promise<string> {
  mkdirSync(dirname(SIZE_JSON), { recursive: true });
  writeFileSync(SIZE_JSON, JSON.stringify(await measureSize()));
  return SIZE_JSON;
}
