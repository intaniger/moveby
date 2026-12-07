// The build of `@i7r.tech/moveby` (lib-package Phase 1). One command, four outputs:
//
//   dist/index.js        the binding, bundled for a page: the shaders are inlined as string
//                        constants, and the engine import points at the web-target glue below
//   dist/*.d.ts          the declarations of the entry, emitted by tsc and rewritten to the
//                        package's own paths
//   dist/engine/         the core flavor, prebuilt by wasm-pack `--target web` (decision 49): its
//                        glue, its `.wasm`, its `.d.ts`
//   bin/                 the `moveby` command: the shell of `@repo/moveby-build` bundled with ajv,
//                        the tooling engine beside it, and moveby-lang's compiler with its
//                        `parse-worker.mjs` (decision 98)
//
// Run `bun install` once first: the workspace links and the moveby-lang dependency must be in
// place. The engine's ship build runs as the build's first step, so `dist/engine/` always holds the
// nightly recipe's bytes (the `nightly-2025-10-27` toolchain must be installed).
//
//   bun run packages/moveby/scripts/build.ts
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { writeLlms } from "./llms";

const PACKAGE = resolve(import.meta.dir, "..");
const REPO = resolve(PACKAGE, "../..");
const WASM_ENGINE = join(REPO, "packages/wasm-engine");
const MOVEBY_BUILD = join(REPO, "packages/moveby-build");
const DIST = join(PACKAGE, "dist");
const BIN = join(PACKAGE, "bin");
/// The engine's out-dir this build copies: the core flavor, built with `--target web`.
const DIST_CORE = join(WASM_ENGINE, "dist-core");
/// The tooling flavor's out-dir: the encoder of the `moveby` command (decision 79).
const DIST_TOOLING = join(WASM_ENGINE, "dist-tooling");
/// The tsc emission lands here first; the rewrite then moves it into `dist/`.
const DIST_TYPES = join(PACKAGE, "dist-types");

// ── The engine folder ──────────────────────────────────────────────────────────

/// The files of the core flavor this build ships, as the names they keep in `dist/engine/`. The
/// glue's own fallback fetch names `wasm_engine_bg.wasm` beside itself, so the names stay
/// wasm-pack's. (The `web` target writes exactly these three; `wasm_engine_bg.js` belongs to the
/// `bundler` target and is never there.)
const ENGINE_FILES = ["wasm_engine.js", "wasm_engine_bg.wasm", "wasm_engine.d.ts"];

/// Build the engine this package ships: the core flavor, with the ship recipe, by the engine's own
/// named script (decision 2: the script names the pinned nightly, so the same command serves a
/// workflow later, decision 99). The package never ships the stable build's larger bytes.
function buildEngine(): void {
  const build = Bun.spawnSync([process.execPath, "run", "build:core"], { cwd: WASM_ENGINE });
  if (build.exitCode !== 0) {
    throw new Error(
      `the engine's ship build failed:\n${build.stdout.toString()}${build.stderr.toString()}`,
    );
  }
  const missing = ENGINE_FILES.filter((name) => !existsSync(join(DIST_CORE, name)));
  if (missing.length > 0) {
    throw new Error(`dist-core/ is missing ${missing.join(", ")}`);
  }
}

// ── The runtime bundle ─────────────────────────────────────────────────────────

/// The engine import stays external through the bundling and the build rewrites it in the emitted
/// text — a plugin's own rewrite or `external` with a path drops the module's functions instead
/// (bun 1.3.10: a dynamic import of a workspace-resolvable module, claimed by a resolve hook or
/// marked external with a path, tree-shakes away with its exports). The emitted bundle holds
/// exactly one `@repo/wasm-engine` — the dynamic import in `loadTrack` — and the rewrite points it
/// at the shipped glue. The glue stays an unbundled file so its
/// `new URL("wasm_engine_bg.wasm", import.meta.url)` — the `.wasm` beside it — stays honest under
/// every bundler (decision 103's probe).
const ENGINE_SPECIFIER = "@repo/wasm-engine";
const ENGINE_GLUE_IMPORT = "./engine/wasm_engine.js";

async function bundlePage(): Promise<void> {
  const built = await Bun.build({
    entrypoints: [join(PACKAGE, "src/index.ts")],
    outdir: DIST,
    target: "browser",
    format: "esm",
    loader: { ".glsl": "text" },
    external: [ENGINE_SPECIFIER],
  });
  if (!built.success) throw new Error(`the page bundle does not build:\n${built.logs.map(String).join("\n")}`);
  const page = join(DIST, "index.js");
  const text = readFileSync(page, "utf8");
  const occurrences = text.split(`"${ENGINE_SPECIFIER}"`).length - 1;
  if (occurrences !== 1) {
    throw new Error(`the page bundle holds ${occurrences} engine imports, expected exactly 1`);
  }
  writeFileSync(page, text.replace(`"${ENGINE_SPECIFIER}"`, `"${ENGINE_GLUE_IMPORT}"`));
}

// ── The declarations ───────────────────────────────────────────────────────────

/// Rewrite the tsc emission into the package's declaration tree. tsc emits the common root of its
/// inputs, so the files come out as `moveby/src/index.d.ts` and `engine-binding/src/*.d.ts`; the
/// package flattens them into `dist/`. Three specifier kinds change:
///   `@repo/wasm-engine`            → the shipped glue, relative to the file
///   `@repo/engine-binding/<sub>`   → `dist/<sub>`, relative to the file
///   `./scene-module`, `./passes`   → the same target, resolved in the new tree, with a `.js`
/// The `.js` suffixes make the tree resolve under `moduleResolution: node16` as well as `bundler`.
function rewriteDeclarations(): void {
  rmSync(DIST_TYPES, { recursive: true, force: true });
  const tsc = Bun.spawnSync([process.execPath, join(REPO, "node_modules/.bin/tsc"), "-p", join(PACKAGE, "tsconfig.build.json")]);
  if (tsc.exitCode !== 0) {
    throw new Error(`the declarations do not build:\n${tsc.stdout.toString()}${tsc.stderr.toString()}`);
  }

  /// One emitted file: where it sits in the emission tree, and where it lands in `dist/`. The React
  /// hook (`client.d.ts`) is not the package's (decision 5): its declaration is dropped here, and
  /// no bundler reaches its source.
  const emitted: { from: string; to: string }[] = [];
  for (const source of ["engine-binding", "moveby"]) {
    const root = join(DIST_TYPES, source, "src");
    if (!existsSync(root)) continue;
    const walk = (folder: string): void => {
      for (const name of readdirSync(folder)) {
        const from = join(folder, name);
        if (statSync(from).isDirectory()) walk(from);
        else if (name.endsWith(".d.ts") && name !== "client.d.ts") {
          emitted.push({ from, to: join(DIST, relative(root, from)) });
        }
      }
    };
    walk(root);
  }

  for (const file of emitted) {
    const text = readFileSync(file.from, "utf8");
    const folder = dirname(file.to);
    /// Resolve one specifier of the emitted text against the emission tree, and name it for the new
    /// tree, with a `.js` suffix so the tree also resolves under `moduleResolution: node16`.
    /// Unresolved specifiers stay as written: nothing in the closure should be one.
    const name = (specifier: string): string => {
      if (specifier === "@repo/wasm-engine") {
        return relativeImport(folder, join(DIST, "engine/wasm_engine.js"));
      }
      const binding = specifier.match(/^@repo\/engine-binding\/(.+)$/)?.[1];
      if (binding !== undefined) return `${relativeImport(folder, join(DIST, binding))}.js`;
      if (!specifier.startsWith(".")) return specifier;
      for (const candidate of [specifier, `${specifier}/index`]) {
        const target = resolve(dirname(file.from), candidate);
        const found = emitted.find(({ from }) => from === `${target}.d.ts`);
        if (found) return relativeImport(folder, `${found.to.slice(0, -".d.ts".length)}.js`);
      }
      return specifier;
    };
    const rewritten = text.replace(
      /(from\s*"([^"]+)"|import\("([^"]+)"\))/g,
      (whole: string, clause: string, fromSpec: string, importSpec: string) => {
        const specifier = fromSpec ?? importSpec;
        const named = name(specifier);
        return named === specifier ? whole : whole.replace(`"${specifier}"`, `"${named}"`);
      },
    );
    mkdirSync(folder, { recursive: true });
    writeFileSync(file.to, rewritten);
  }
  rmSync(DIST_TYPES, { recursive: true, force: true });
}

/// A relative import specifier of `target` from `folder`, always with a leading `./`.
function relativeImport(folder: string, target: string): string {
  const relativePath = relative(folder, target).replaceAll("\\", "/");
  return relativePath.startsWith(".") ? relativePath : `./${relativePath}`;
}

// ── The command bundle ─────────────────────────────────────────────────────────

/// moveby-lang resolves to its TypeScript source through the package's `"bun"` export line
/// (decision 94 keeps it), so the bundle compiles the same source the repository tests.
const RIDE = Bun.resolveSync("@i7r.tech/moveby-lang", MOVEBY_BUILD);

/// The command's two workspace imports stay external through the bundling (their code is the
/// bundles and files this build ships beside the command), and the build rewrites the emitted bare
/// specifiers to the shipped paths — the same recipe as the page bundle, on the command's static
/// imports. moveby-lang's compiler becomes `bin/index.js`, so the worker's own
/// `import("./index.js")` — the file it expects beside itself — is that bundle. The tooling engine
/// stays the flavor's own file: its glue reads its `.wasm` from beside itself.
const COMMAND_SPECIFIERS: [string, string][] = [
  ["@i7r.tech/moveby-lang", "./index.js"],
  ["@repo/wasm-engine/tooling", "./tooling/wasm_engine.cjs"],
];

/// The worker's fallback loader is never imported in the package (its `./index.js` is plain
/// JavaScript), but bundling would fail on the unresolvable specifier without this.
const NEVER_LOADED = ["tsx"];

async function bundleCommand(): Promise<void> {
  // The compiler bundle first: the command's rewritten import names it.
  const compiler = await Bun.build({
    entrypoints: [RIDE],
    outdir: BIN,
    target: "node",
    format: "esm",
    naming: { entry: "index.[ext]" },
    external: NEVER_LOADED,
  });
  if (!compiler.success) {
    throw new Error(`the compiler bundle does not build:\n${compiler.logs.map(String).join("\n")}`);
  }
  // The worker the compiler spawns at a deep program: it ships beside the bundle, and it loads
  // `./index.js` itself, which is the bundle above.
  const worker = join(RIDE, "..", "parse-worker.mjs");
  cpSync(worker, join(BIN, "parse-worker.mjs"));
  const compilerText = readFileSync(join(BIN, "index.js"), "utf8");
  if (!compilerText.includes("parse-worker.mjs")) {
    throw new Error("the compiler bundle no longer names its parse-worker.mjs");
  }

  const command = await Bun.build({
    entrypoints: [join(MOVEBY_BUILD, "src/cli.ts")],
    outdir: BIN,
    target: "node",
    format: "esm",
    naming: { entry: "moveby.[ext]" },
    external: [...NEVER_LOADED, ...COMMAND_SPECIFIERS.map(([specifier]) => specifier)],
  });
  if (!command.success) {
    throw new Error(`the command bundle does not build:\n${command.logs.map(String).join("\n")}`);
  }
  // The source entry's shebang names bun; a user of the package has Node. The bundle is the only
  // file that needs the change.
  const moveby = join(BIN, "moveby.js");
  const lines = readFileSync(moveby, "utf8").split("\n");
  if (lines[0]?.startsWith("#!")) {
    lines[0] = "#!/usr/bin/env node";
    writeFileSync(moveby, lines.join("\n"));
  }
  // Rewrite the two external imports to the shipped paths, then drop what resolving them made the
  // bundler copy beside the command: an unreferenced `wasm_engine_bg-*.wasm` asset (the FULL
  // flavor's wasm, walked out of the workspace package's exports while the import itself stayed
  // external). Nothing in the bundle names it.
  let commandText = readFileSync(moveby, "utf8");
  for (const [specifier, path] of COMMAND_SPECIFIERS) {
    const occurrences = commandText.split(`"${specifier}"`).length - 1;
    if (occurrences !== 1) {
      throw new Error(`the command bundle holds ${occurrences} ${specifier} imports, expected exactly 1`);
    }
    commandText = commandText.replaceAll(`"${specifier}"`, `"${path}"`);
  }
  writeFileSync(moveby, commandText);
  const commandFileNames = readdirSync(BIN);
  for (const name of commandFileNames) {
    if (/^wasm_engine_bg-.*\.wasm$/.test(name)) rmSync(join(BIN, name));
  }
  // The tooling flavor: copied, not bundled. The glue is CommonJS (`__dirname`), so it takes a
  // `.cjs` name under this package's `"type": "module"`, and it reads the `.wasm` beside itself.
  mkdirSync(join(BIN, "tooling"), { recursive: true });
  cpSync(join(DIST_TOOLING, "wasm_engine.js"), join(BIN, "tooling", "wasm_engine.cjs"));
  cpSync(join(DIST_TOOLING, "wasm_engine_bg.wasm"), join(BIN, "tooling", "wasm_engine_bg.wasm"));
}

// ── Run ───────────────────────────────────────────────────────────────────────

rmSync(DIST, { recursive: true, force: true });
rmSync(BIN, { recursive: true, force: true });
mkdirSync(join(DIST, "engine"), { recursive: true });
buildEngine();
for (const name of ENGINE_FILES) cpSync(join(DIST_CORE, name), join(DIST, "engine", name));
await bundlePage();
rewriteDeclarations();
await bundleCommand();

const wasm = statSync(join(DIST, "engine", "wasm_engine_bg.wasm")).size;
const page = statSync(join(DIST, "index.js")).size;
const pageGzip = Bun.gzipSync(readFileSync(join(DIST, "index.js"))).length;
console.log(
  `moveby: dist/index.js ${page} B (${pageGzip} B gzip), engine/wasm_engine_bg.wasm ${wasm} B, bin/moveby.js ${statSync(join(BIN, "moveby.js")).size} B`,
);
// The last step (llms-txt.md): the two agent files, stamped with the version this build ships.
writeLlms();
