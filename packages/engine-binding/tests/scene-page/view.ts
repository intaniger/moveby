// The viewer of the corpus scene. It writes ONE self-contained HTML file: the page, the engine, the
// scene module and the glyph sheet. Open the file in a browser. It needs no server.
//
//   bun run --cwd packages/wasm-engine build:stable    # once, and after an engine change
//   bun run packages/engine-binding/tests/scene-page/view.ts [--font=<glyph sheet .png>]
//
// The page draws `fixtures/scene-corpus.wasm`, the compiled form of `scene-corpus.moveby`. This script
// does not compile the `.moveby` file: after an edit of the scene, rebuild the fixtures first
// (`scripts/rebuild-scene-fixtures.ts`).
//
// The glyph sheet is not in this repository. By default the script reads the one in
// `~/works/interactive-resume`.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";

const HERE = new URL("./", import.meta.url).pathname;
const ENGINE = join(HERE, "../../../wasm-engine/dist/wasm_engine_bg.wasm");
const SCENE = join(HERE, "../fixtures/scene-corpus.wasm");
const FONT =
  process.argv.find((arg) => arg.startsWith("--font="))?.slice("--font=".length) ??
  join(homedir(), "works/interactive-resume/apps/resume/static/minecraft_atlas.png");
const OUT = join(tmpdir(), "moveby-corpus-view.html");

if (!existsSync(ENGINE)) throw new Error('dist/ is missing: run "bun run --cwd packages/wasm-engine build:stable"');
if (!existsSync(FONT)) throw new Error(`no glyph sheet at ${FONT}: pass one with --font=<path>`);

// The three binary files, as text the bundle can hold. The two modules are gzipped: base64 of the
// raw bytes would about double the page.
const gzipped = (path: string): string => Buffer.from(Bun.gzipSync(readFileSync(path))).toString("base64");
const files = [
  `export const engineWasm = "${gzipped(ENGINE)}";`,
  `export const sceneWasm = "${gzipped(SCENE)}";`,
  `export const glyphPng = "data:image/png;base64,${readFileSync(FONT).toString("base64")}";`,
].join("\n");

const built = await Bun.build({
  entrypoints: [join(HERE, "view-page.ts")],
  target: "browser",
  format: "esm",
  minify: true,
  loader: { ".glsl": "text" },
  plugins: [
    {
      name: "view",
      setup(build) {
        // `embed:files` exists only in this build: the three constants above.
        build.onResolve({ filter: /^embed:files$/ }, () => ({ path: "files", namespace: "embed" }));
        build.onLoad({ filter: /.*/, namespace: "embed" }, () => ({ contents: files, loader: "js" }));
        // The binding asks for the engine by its package name. The page's engine is `view-engine.ts`.
        build.onResolve({ filter: /^@repo\/wasm-engine$/ }, () => ({ path: join(HERE, "view-engine.ts") }));
      },
    },
  ],
});
if (!built.success) throw new Error(`the page does not build:\n${built.logs.map(String).join("\n")}`);

// An inline script ends at the first `</script`, so the bundle must not hold that text. The shell's
// marker is replaced through a function: a string replacement would read `$&` in the bundle.
const script = (await built.outputs[0]!.text()).replaceAll("</script", "<\\/script");
writeFileSync(OUT, readFileSync(join(HERE, "view.html"), "utf8").replace("/* PAGE */", () => script));
console.log(`view: ${OUT}`);
