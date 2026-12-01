# Task: lib-package — ship `@i7r.tech/moveby`: one package, prebuilt, no bundler settings

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Status — latest (2026-12-02)

`implemented` — every phase test-gated (the standing T5 deferral: D45–D48 booked, § the board's §5).
T8 is Tiger's to ask for. **The final gate:** `bun run test` 786 Rust (262 × 3) + 199 bun
(189 base + 5 pack + 1 comments + 1 type + 3 atlas), `bun run --cwd packages/wasm-engine
test:wasm` 71 (44 + 14 + 13), clippy 0 (`--release --all-targets`), the binding's `tsc` leg green (the `moveby-build` leg of
`check-types` is red at the base too: `packages/moveby-build/src/scene.ts:173`, TS2345, row 11's code),
`bun run packages/moveby/scripts/smoke.mts` exit 0 with `vite: ok`, `plain: ok`,
`publish: dry-run ok`.

**The base, recorded at `2572768` before the first edit:** the three flavors green — 786 Rust
(262 × 3), 71 wasm (44 full + 14 lean + 13 tooling), 189 bun; `.d.ts` `d3782d79…` (full),
`e3d3c750…` (lean), `14986cb2…` (tooling); `.wasm` (stable) 224 561 B full, 177 909 B lean,
64 903 B tooling; the ship-recipe core (bundler target, `nightly-2025-10-27`) 142 835 B raw — the
Context's number.

**Phase 1 — the build.** `bun test packages/moveby/tests/pack.test.mts` green, 5 tests (the four the
RFC names and `pack: no react in the package`, Phase 2's, which passed from the first pack: the hook
was never in the closure). The package's build (`bun run --cwd packages/moveby build`) bundles the
binding, runs the engine's ship `build:core` as its first step and ships its 142 835 B core (within
the 5 % budget), emits the declarations with `tsc` and rewrites them to the package's own paths, and
bundles the command with ride and ajv. The command runs under Node and its outputs are
byte-identical to the workspace command's (`track.bin`, `scene.wasm`, `track.d.ts` on the guide
fixtures). The lean flavor's `.d.ts` changed with the `web` target (`e3d3c750…` → `09e88b95…`: the
`init`/`initSync` surface the package needs); the `.wasm` is unchanged by the target.

**Phase 2 — the API surface.** `pack: no react in the package` green in the pack suite, and the type
test green: the tarball packs into its own folder, `npm install` puts it in `node_modules`, and
`tsc --noEmit` (moduleResolution `node16`) accepts a page that imports every export. The seam
(ST1) is `engineReady()` in `scene-module.ts`: the workspace's bundler-target module needs no init;
the shipped web-target glue's default `init` resolves before its kinds work, and it fetches the
`.wasm` beside its own file. A bun check of the BUILT package loads the guide track end to end:
`loadTrack` → the glue's `init` → `Engine.from_config_bytes_with_rows`, sections [1, 4, 5], and
`draw({ position: 10 })` seeks. The atlas URL (decision 6): `scenery`, `text` and `field` take
`string | TexImageSource`; a URL is fetched and decoded with the texture contract's options
(`premultiplyAlpha: "none"`, `colorSpaceConversion: "none"`, Foundations §12), uploaded when it
arrives (`scene.ready`, one `SCENE_ATLAS` `MovebyError` on a failed fetch or decode — decision 102's
readings, now real). Three binding tests pin the decode options, the late upload, and both failure
paths.

**Phase 3 — clean the shipped source.** `shipped: no .claude/ path and no person name in the packed
files` green (the scan covers every text file of the tarball), and `cargo test --test baseline_test`
green with no bless. The four citations: the `lib.rs` legend line lost its contracts path, the
`schema.rs` O5 comment now reads "settled 2026-08-05", and the two `Cargo.toml` pointer lines say
the tables are recorded in the engine's source tree. The carried facts landed in the package's
`docs/decisions.md`. The full Rust suite: 786 passed, 0 failed (the base count — comments only);
clippy 0.

**Phase 4 — the first program.** `bun run packages/moveby/scripts/smoke.mts` exits 0 and prints
`vite: ok` and `plain: ok`; `npm publish --dry-run` exits 0. The Vite project (pinned 8.4.0): the
tarball installed beside it, `npx moveby build` on the guide fixtures, `vite build` with no config,
and a separate Chrome instance (the `measure.ts` DevTools pattern) reports no console error and a
canvas drawn at three rows — the first program of 09-the-first-program.md, from the packed tarball
with no bundler settings. The plain project: the same program through an import map and no bundler
at all. Both pages pass the atlas layers URLs and draw once before `scene.ready` and once after
(decision 6 exercised live). The publish's dry run needed two facts npm holds: a bin path without
`./`, and a `--tag` for a prerelease version (decision 100's reading, confirmed by npm) — the dry
run uses `--tag next`; the real publish's tag is Tiger's call.

**Phase 1 departures from the plan's letter, each reproduced first:**
- The engine folder keeps wasm-pack's own names (`dist/engine/wasm_engine_bg.wasm`, not `engine.wasm`):
  the web glue's own fallback fetch names the `.wasm` beside its file, so the names must stay.
- The build rewrites the emitted import specifiers as text (external + one deterministic replace),
  not through a resolve plugin. bun 1.3.10 drops a dynamic import's module and its exports when a
  plugin or an external path claims a workspace-resolvable specifier — reproduced with a four-file
  probe; the shipped form holds exactly one engine import, and the build asserts that count.
- The scene-module surface rides `scene.ts`'s re-export (a Phase 2 step in the letter), so the
  package's entry is one `export *` and the bundle's engine-import assertion holds from the first
  build.
- `bin/` holds the compiler as `index.js` beside `moveby.js` and `parse-worker.mjs`: the worker's own
  `import("./index.js")` — the file it expects beside itself — is that bundle. The tooling engine
  ships as `bin/tooling/wasm_engine.cjs` (its glue is CommonJS under this package's
  `"type": "module"`).
- The lean glue-text test reads `dist-core/wasm_engine.js` (the `web` target's single file; the
  `bundler` target's `wasm_engine_bg.js` is never written there now).

**Close-out, outside the plan's list:** `.gitignore` gains `packages/moveby/bin/` and `*.tgz` (the
build writes `bin/`, 1.5 MB, and the root ignore held only `dist/`). `CLAUDE.md` §10 gains the
package's path row, the `packaging` legend row, and its two commands. The scratch `scripts/probe.ts`
(the Phase 1 bundler probe) is deleted.

**Phase 2 and 3 departures:** none beyond Phase 1's. The JavaScript at Phase 3: 86 649 B raw,
**23 967 B gzip** (Decision 8's budget, recorded at Phase 1's 23 549 B).

The survey of this morning found six forks, Q57–Q62. Tiger answered them the same day; they are
decisions 98–103 and are folded into the Decisions below. The probe of 103 ran: Vite 8.4.0,
node 24.11.1, a fresh single-package app. `vite dev` pre-bundles the dependency, rewrites the
relative `.wasm` URL to a root-absolute path, and serves the file from `node_modules` (HTTP 200).
`vite build` resolves the URL statically; a file below the inline limit ships inlined as a `data:`
URL, so the 142 835 B engine takes the emitted-asset path. The claim holds for a fresh app, on one
Vite version, on one machine. A workspace-root app, which the consumers are, is untested. The phases
now name their exact commands. One Phase 1 choice reads with the T3: the package is a new workspace
package, `packages/moveby/`; the rejected alternative is named there.

---

## Summary

Tiger named the library **moveby**. npm publishes it as `@i7r.tech/moveby` (decisions 22 and 97). Today a new user meets
four walls before one road shows: bundler settings, an untyped config, the host loop, and error codes
with no messages ([09-the-first-program.md](~/works/interactive-resume/docs/engine-library/09-the-first-program.md)). The
earlier rows remove the last three. This RFC removes the first one and ships the result. It builds one
npm package with a prebuilt engine `.wasm` (M1, decision 14), the shaders inside the JavaScript, compiled
JavaScript with types, the `moveby` command, and no React dependency. It proves the first program of
09-the-first-program.md in a fresh Vite app and in a plain HTML page with no bundler settings. It stops
at `npm publish --dry-run`: the real publish is Tiger's account action on the scope `@i7r.tech` (decision 91).
F2, F3 and F4 are decided (decisions 54, 48, 49). Decision 56 is amended (decision 90): moveby-lang
publishes to npm, and this package depends on it or bundles it (Q57).

---

## Context

**The walls today** (09-the-first-program.md, "Today"):

| Wall | Coupling ([03-coupling.md](~/works/interactive-resume/docs/engine-library/03-coupling.md)) | Removed by |
|---|---|---|
| Bundler settings: a wasm plugin, raw `.glsl` imports, TS source exports | d | **this RFC** |
| Untyped config | a | `road-file`, `scene-wasm-handoff`, `moveby-build` |
| The seek ritual and the host loop | f, g | `lib-route-camera`, `scene-wasm-handoff` |
| Codes with no messages | h | `lib-layer-composer` |

**What the packages are today.**

- `@repo/wasm-engine` is `private`, built with nightly Rust, `-Z build-std` and
  `-Cpanic=immediate-abort` (`packages/wasm-engine/package.json`, `build:full`, `build:core`), with
  `wasm-pack --target bundler`. It builds three artifacts: `dist` (studio), `dist-core` (core) and
  `dist-tooling` (the encoder of the build, decision 79). The core `.wasm` is 142 835 B raw with the ship
  recipe, measured on 2026-12-02 with `nightly-2025-10-27`. It was 144 469 B on 2026-11-27
  ([technical/wasm-size.md](~/works/interactive-resume/docs/engine-library/technical/wasm-size.md)).
- `@repo/engine-binding` is `private` and exports TypeScript source (`./client`, `./scene`,
  `./scene-module`). It imports `.glsl` files as raw text (`src/glsl.d.ts`), and depends on
  `react: "latest"` for one 32-line hook (`package.json`, `src/client.ts`; coupling m).
- 2 source files cite `Tiger` or a `.claude/` path, both in the Rust engine (`src/lib.rs`,
  `src/layers/scenery/schema.rs`). `Cargo.toml` cites `.claude/` twice more. The TypeScript binding cites
  neither (coupling k; `grep -rlE "Tiger\|\.claude/"` over `packages/*/src`, 2026-12-02. It was 7 files
  on 2026-11-27, with `scroll-ride/src` in the count,
  [technical/toolchains-and-measurements.md](~/works/interactive-resume/docs/engine-library/technical/toolchains-and-measurements.md)).
- `Engine` fields are `pub` for `tests/` (coupling l). This matters only on crates.io.
- The package name is `@i7r.tech/moveby` (decision 97). Tiger owns the scope `@i7r.tech` (decision 91).
  Nobody checked the name on the registry. The first publish of a scoped package is private, so it adds
  `--access public` (npm docs, `scope`; Tier 2).
- This repository has no CI. The ship build runs on Tiger's machine with the pinned nightly (decision
  99); `lib-ci` (row 15) owns the future workflow. The goldens have no skip guard
  (`packages/wasm-engine/tests/baseline_test.rs:39`), so a hosted runner would show them red.

**The target** (09-the-first-program.md, "After"):

```
  $ npm install @i7r.tech/moveby
  $ npx moveby build scene.moveby road.json atlas.json
  import { loadTrack, createScene, backdrop, road, scenery } from "@i7r.tech/moveby";
  const track = await loadTrack(trackBytes, sceneBytes);
  const scene = createScene<SceneState>(canvas, track, [backdrop(), road(), scenery({ atlas: "/sprites.webp" })]);
  scene.draw({ position: 120, time: now / 1000 });
```

The snippet is the page's text. Its `loadTrack` line predates `scene-wasm-handoff` Phase 4. Today
`loadTrack` takes a third argument, `{ assets, using }`, and the page's `asset()` records go there
(`packages/engine-binding/src/scene-module.ts`, `loadTrack`; decisions 65, 76, 77).

Note `atlas: "/sprites.webp"`: a URL. Today the page must decode each atlas itself, with
`premultiplyAlpha: "none"` and `colorSpaceConversion: "none"` (09-the-first-program.md, step 5).

**Foundations.** §12: the atlas decode options are part of the texture contract (premultiplication,
y-flip); the library owns them. §6: the build flavors decide which exports ship (`engine-build-flavors`).

---

## Decision

1. **One package, `@i7r.tech/moveby`, published from this repository** (decisions 54 and 97). Its exports:
   `loadTrack`, `asset`, `createScene`, the six layer factories (`backdrop`, `road`, `field`, `sky`,
   `scenery`, `text`), `MovebyError`, and the types. Its `bin`: `moveby`.
2. **A prebuilt engine.** This repository builds the core flavor with the ship recipe on Tiger's machine,
   with the nightly pinned by date (`nightly-2025-10-27`); the ship scripts name the date, so a workflow
   can call the same commands later (decision 99; the new row `lib-ci` owns that workflow). A user never
   needs Rust. The tooling flavor (`tooling`, decision 79) is a build-time file of the `moveby` command,
   not a runtime export.
3. **Shaders inside the JavaScript.** The library's build turns each `.glsl` file into a string constant.
4. **Compiled JavaScript and `.d.ts`**, not TypeScript source.
5. **No React.** The hook leaves the package (F3).
6. **An atlas is a URL or an image.** For a URL, the library fetches it, decodes it with the texture
   contract's options — `premultiplyAlpha: "none"`, `colorSpaceConversion: "none"` (Foundations §12) —
   and uploads it when it arrives. The passes draw nothing before that, as they already do. A failed
   fetch or decode rejects a promise the page can await, with a new `MovebyError` code (decision 102;
   the promise `scene.ready` and the code `SCENE_ATLAS` are Claude's readings, not yet confirmed).
7. **No spec references in shipped code.** Comments that cite `.claude/` paths or a person move to the
   package's `docs/`, or are cut.
8. **Size budget.** The engine `.wasm` stays within 5 % of 144 469 B raw, measured the same way
   (technical/wasm-size.md). The JavaScript, gzipped, is recorded at Phase 1 and becomes the budget.
9. **ride's compiler is bundled into the `moveby` command** (decision 98). The bundle takes it from the
   git dependency (87), which `bun.lock` pins; `@i7r.tech/moveby-lang` is not a dependency of this
   package. The worker file ships beside the bundle, and the Apache-2.0 notice (92) and `langium`'s MIT
   notice ship in the tarball. Each ride change needs a rebuild of this package.
10. **The package's public facts** (decision 100): the license is Apache-2.0, to match moveby-lang (92);
    the first version is `0.0.21-ywc`; `engines.node` is `>=22`. *Claude's reading, not yet confirmed:
    `0.0.21-ywc` is a prerelease for npm — `latest` and `^0.0.21` treat it as one.*

---

## Architecture / Design

### F4: how the page loads the `.wasm` (decision 49: `--target web`)

| Option | What the page does | Cost |
|---|---|---|
| `--target bundler` (today) | its bundler needs a wasm plugin | wall d stays |
| **`--target web` with `init()` inside `loadTrack` (recommended)** | nothing: `loadTrack` fetches the `.wasm` beside the JS (`new URL("./engine.wasm", import.meta.url)`) | one fetch. Measured on Vite 8.4.0 (decision 103): `vite dev` rewrites the URL to a root-absolute path and serves the file from `node_modules`; `vite build` resolves it statically, and a file below the inline limit ships as a `data:` URL. One version, one machine; a workspace-root app is untested |
| Inline the `.wasm` as base64 in the JS | nothing | +33 % bytes; no streaming compile |

---

## Implementation Plan

**Before Phase 1.** Record the base (`CLAUDE.md` §10): the test counts of all flavors, the `.d.ts`
digests, and the ship-recipe core size with the pinned nightly. Today that size is 142 835 B raw.

### Phase 1 — the build of the package

1. A new workspace package, `packages/moveby/`. Its `package.json` carries the public facts (Decision
   10). Its build (a bun script) bundles `@repo/engine-binding` with the shaders inlined, copies the
   core `.wasm` in as `engine.wasm`, emits the `.d.ts` with `tsc`, and bundles the `moveby` command with
   ride (Decision 9) and `ajv`, with `parse-worker.mjs` beside it. The core flavor's target becomes
   `web` (decision 49): `packages/wasm-engine/package.json`, `build:core` and `build:stable:core`. The
   rejected alternative: publish `packages/engine-binding` itself under the new name. It lost: the
   package would carry the React hook and the `@repo/*` paths, and the `bin` would have no home.
2. A pack check: only the built files, the `README`, the `LICENSE` and `docs/` are in the tarball.
3. **Test gate (objective):** `bun test packages/moveby/tests/pack.test.mts` passes
   `pack: the file list is the allowed set`, `pack: the core wasm is within the budget of Decision 8`,
   `pack: the public facts are license, version and engines`, `pack: the worker file and the notices
   ship`. The JS gzip size is recorded in this RFC.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:1`.

### Phase 2 — the API surface

1. The export list of Decision 1, from the package's entry. The engine init through the package glue
   (Sub-task ST1): the `.wasm` sits beside the built JS.
2. The atlas URL (Decision 6): the fetch, the decode, the late upload, and the rejecting promise.
3. The React hook and the `react` dependency leave the package.
4. **Test gate (objective):** `bun test packages/moveby/tests/pack.test.mts` passes `pack: no react in
   the package`. The type test packs the tarball into its own folder, installs it, and
   `tsc --noEmit -p packages/moveby/tests/types` passes: the page there imports every export.
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:2`.

### Phase 3 — clean the shipped source

1. Move or cut every comment that cites `.claude/` or a person (coupling k). Today that is 2 lines in
   the Rust engine and 2 in `Cargo.toml`; the TypeScript has none. The moved text lands in the
   package's `docs/`.
2. **Test gate (objective):** `bun test packages/moveby/tests/comments.test.mts` passes `shipped: no
   .claude/ path and no person name in the packed files`. `cargo test --test baseline_test` in
   `packages/wasm-engine` is green with no bless (comments only).
3. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:3`.

### Phase 4 — the first program

1. `packages/moveby/scripts/smoke.mts`: two projects in a temp folder. One is a fresh Vite app. One is a
   plain HTML page with an import map and no bundler. Each installs the packed tarball, runs
   `npx moveby build` on fixtures, and draws the first program.
2. The Chrome check uses the `packages/engine-binding/tests/scene-page/measure.ts` pattern: no console
   error, and the canvas holds non-background pixels at three positions.
3. `npm publish --dry-run`.
4. **Test gate (objective):** `bun run packages/moveby/scripts/smoke.mts` exits 0 and prints `vite: ok`
   and `plain: ok`. `npm publish --dry-run` exits 0.
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:4`.

---

## Requirements

### Functional

- [ ] The first program runs from the packed tarball with no bundler settings.
- [ ] An atlas can be given as a URL.
- [ ] The package has no React dependency.

### Non-functional

- [ ] The `.wasm` within 5 % of 144 469 B raw.
- [ ] No `.claude/` path or person's name in the shipped files.

---

## Non-goals

- **The real `npm publish`.** It is Tiger's account action on the scope `@i7r.tech` (decision 91), with `--access public`. Tiger runs it.
- **A workspace-root Vite app.** The probe of decision 103 covers a fresh single-package app. The consumers test their own roots (rows 12 and 14).
- **crates.io** (F4; coupling l).
- **Speed zones and stops** (decision 1).
- **Moving the resume.** `resume-on-moveby`.

---

## Open Questions

*None.* Q57–Q62 are decisions 98–103 (2026-12-02), folded into the Decisions above. The probe of 103
ran the same hour; its result is in Status.

---

## Constraints

- **Core Principle 1:** no graphics or runtime library is added to make packaging easier.
- **Build flavors** (`engine-build-flavors`): a tooling export never ships in the runtime `.wasm`.
- **Measure before claiming a size** (`feedback_measure_full_impl_not_probe_for_footprint.md`).
- **Outward-facing actions are Tiger's**: the npm scope and the publish.

---

## Sub-tasks

**ST1 — the `.wasm` beside the JS.**

```ts
import init, { Engine } from "./engine/wasm_engine.js";          // wasm-pack --target web
let ready: Promise<unknown> | null = null;
export async function loadTrack(trackBytes: Uint8Array, sceneBytes: Uint8Array) {
  ready ??= init({ module_or_path: new URL("./engine/wasm_engine_bg.wasm", import.meta.url) });
  await ready;
  // … `Rows` from the module's kinds (decision 76), then `Engine.from_config_bytes_with_rows(trackBytes, rows)`
  //     — today's `loadTrack` (scene-wasm-handoff; `packages/engine-binding/src/scene-module.ts`)
}
```

---

## References

| Topic | File / URL |
|-------|-----------|
| Decisions 14, 22, 97 | `docs/engine-library/10-decisions.md` |
| moveby-lang on npm (56 amended) | decisions 90–96, the same list |
| The rules of a scope | npm docs, `scope` (Tier 2): https://docs.npmjs.com/cli/using-npm/scope |
| The first program and its walls | `docs/engine-library/09-the-first-program.md` |
| Couplings d, e, k, l, m | `docs/engine-library/03-coupling.md` |
| The `.wasm` size | `docs/engine-library/technical/wasm-size.md` |
| Today's packages | `packages/wasm-engine/package.json`; `packages/engine-binding/package.json`, `src/scene.ts`, `src/scene-module.ts`, `src/glsl.d.ts` |
| The core `.wasm` size, 2026-12-02 | the ship recipe on `11f22c2` with `nightly-2025-10-27`: 142 835 B raw |
| Q57–Q62 answered | decisions 98–103, `docs/engine-library/10-decisions.md` |
| The CI row | `.claude/tasks/lib-ci.md` (new, `proposed`) |
| The Vite probe, 2026-12-02 | Vite 8.4.0, node 24.11.1: `vite dev` rewrites the URL and serves the file (HTTP 200); `vite build` inlines a small file as `data:`. The scratch folder is deleted |
| Texture contract | `.claude/ENGINE_FOUNDATIONS.md` §12 |
| Flavors | `.claude/tasks/engine-build-flavors.md` |
| ride's publish (Q57) | `~/works/ride/.claude/tasks/publish-package.md`; `~/works/ride/src/index.ts:252` (the worker) |
| The goldens' platform (Q58) | `packages/wasm-engine/tests/baseline_test.rs:39`; `CLAUDE.md` §10 |
| The studio's build core (Q60) | `~/works/interactive-resume/.claude/tasks/studio-preview.md`, Decision 2 and its option table |
