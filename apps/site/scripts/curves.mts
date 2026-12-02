// The showcase's eight curves, sampled (showcase-page Phase 3). Each excerpt of the production ride in
// `samples/showcase/curves/` is compiled with the compiler that the installed package bundles, converted to
// its wasm module, and drawn frame by frame: the numbers are the compiled module's own.
//
// The excerpts keep the production dialect (`cell(N) { s, lateral, … }`). The package's own check
// (`checkScene`) refuses that dialect, so `moveby build` cannot build them and `loadTrack` cannot draw them.
// The sampler does neither. It reads the module's frames with the language's `loadWasm`, which the package's
// `bin/index.js` exports. The three rows of the home page are different: their variants are in the library's dialect,
// `moveby build` builds them, and the sampler reads the built `scene.wasm` (`sampleRows`). That file is not in the package's `exports` map: the path is pinned by the site's
// exact version of the package (decision 107), and a test reads it.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { CURVES, ROWS, curveOf, type CurveDef, type RowDef, type SampledCurve, type SampledCurves } from "../src/lib/curves.ts";
import { SITE } from "./samples.mts";

export const CURVE_SAMPLES = join(SITE, "samples/showcase/curves");
export const CURVES_JSON = join(SITE, "src/lib/generated/curves.json");
export const ROWS_JSON = join(SITE, "src/lib/generated/rows.json");
/// The variants of the home page's three rows: `samples/showcase/<id>/`, built by `moveby build`.
export const VARIANT_SAMPLES = join(SITE, "samples/showcase");
/// The language that the installed package bundles: `compileSource`, `toWasm`, `loadWasm`.
export const COMPILER = join(SITE, "node_modules/@i7r.tech/moveby/bin/index.js");

/// Four decimals: far finer than a pixel, and a file the size of a page, not of a video.
const round = (value: number) => Math.round(value * 1e4) / 1e4;

/// A scene's text, compiled with the bundled compiler to the bytes of its module. Imports resolve beside `file`. A
/// compile error or a refused module is a fault with its text, and `label` says whose.
async function compileText(label: string, file: string, text: string) {
  const language: any = await import(pathToFileURL(COMPILER).href);
  const compiled = await language.compileSource(text, pathToFileURL(file).href, {
    resolve: (path: string, importer: string) => readFileSync(resolve(dirname(fileURLToPath(importer)), path), "utf8"),
  });
  if (!compiled.ok) throw new Error(`${label}: does not compile: ${JSON.stringify(compiled.errors)}`);
  const wasm = language.toWasm(compiled.bytecode);
  if (!wasm.ok) throw new Error(`${label}: toWasm refuses it: ${wasm.diagnostic?.message}`);
  return { language, bytes: wasm.bytes as Uint8Array };
}

/// One excerpt's compiled module, ready to draw: from its file, or from `text` when a test changes the source.
export async function loadExcerpt(def: CurveDef, text?: string) {
  const file = join(CURVE_SAMPLES, `${def.id}.moveby`);
  const { language, bytes } = await compileText(def.id, file, text ?? readFileSync(file, "utf8"));
  return language.loadWasm(bytes).init({ anchor: 0 });
}

export function sweepOf(def: CurveDef, instance: any): SampledCurve {
  const { axis, from, to, steps, speed = 0 } = def.sweep;
  const curve: SampledCurve = { x: [], series: Object.fromEntries(def.series.map((entry) => [entry.name, [] as number[]])) };
  for (let step = 0; step <= steps; step++) {
    const x = from + ((to - from) * step) / steps;
    // A time sweep is one ride in order: a `delta` block reads the frames before it.
    const frame = instance.draw(axis === "position" ? { position: x, time: 0 } : { position: speed * x, time: x });
    curve.x.push(round(x));
    for (const entry of def.series) curve.series[entry.name]!.push(round(frame[entry.object][entry.prop]));
  }
  return curve;
}

/// Every curve of `CURVES`, each from a fresh instance of its module.
export async function sampleCurves(): Promise<SampledCurves> {
  const sampled: SampledCurves = {};
  for (const def of CURVES) sampled[def.id] = sweepOf(def, await loadExcerpt(def));
  return sampled;
}

/// Write `src/lib/generated/curves.json`, which the home page reads. Not in version control.
export async function writeCurves(): Promise<string> {
  mkdirSync(dirname(CURVES_JSON), { recursive: true });
  writeFileSync(CURVES_JSON, JSON.stringify(await sampleCurves()));
  return CURVES_JSON;
}

/// The assets of a row's variant, each bound to cell 0: the sampler reads numbers, and draws no picture.
function assetsOf(row: RowDef): Record<string, number> {
  const variant = JSON.parse(readFileSync(join(VARIANT_SAMPLES, row.id, "variant.json"), "utf8")) as { assets: { name: string }[] };
  return Object.fromEntries(variant.assets.map((asset) => [asset.name, 0]));
}

/// The module of a row's variant, ready to draw: the `scene.wasm` that `moveby build` wrote beside the scene, which
/// is also the file that the row's canvas loads (`static/tracks/<id>/scene.wasm` is its copy).
export async function loadVariant(row: RowDef, wasmFile = join(VARIANT_SAMPLES, row.id, "scene.wasm")) {
  if (!existsSync(wasmFile)) throw new Error(`${wasmFile} is missing: run "bun run --cwd apps/site build-samples" first.`);
  const language: any = await import(pathToFileURL(COMPILER).href);
  return language.loadWasm(new Uint8Array(readFileSync(wasmFile))).init({ moveby: { asset: assetsOf(row) } });
}

/// A row's variant compiled again from `text`, for a test that changes the source. Its imports resolve beside the
/// real file.
export async function loadVariantSource(row: RowDef, text: string) {
  const { language, bytes } = await compileText(row.id, join(VARIANT_SAMPLES, row.id, "scene.moveby"), text);
  return language.loadWasm(bytes).init({ moveby: { asset: assetsOf(row) } });
}

/// One row's curve, sampled from its variant: the curve's own sweep, read through the variant's property names.
export async function sampleRow(row: RowDef): Promise<SampledCurve> {
  return sweepOf({ ...curveOf(row.id), series: row.series }, await loadVariant(row));
}

/// Every row of `ROWS`, each from a fresh instance of its variant.
export async function sampleRows(): Promise<SampledCurves> {
  const sampled: SampledCurves = {};
  for (const row of ROWS) sampled[row.id] = await sampleRow(row);
  return sampled;
}

/// Write `src/lib/generated/rows.json`, which the home page reads. Not in version control.
export async function writeRows(): Promise<string> {
  mkdirSync(dirname(ROWS_JSON), { recursive: true });
  writeFileSync(ROWS_JSON, JSON.stringify(await sampleRows()));
  return ROWS_JSON;
}
