# Task: lib-package — ship `@i7r/moveby`: one package, prebuilt, no bundler settings

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Summary

Tiger named the library **moveby**, published as `@i7r/moveby` (decision 22). Today a new user meets
four walls before one road shows: bundler settings, an untyped config, the host loop, and error codes
with no messages ([09-the-first-program.md](~/works/interactive-resume/docs/engine-library/09-the-first-program.md)). The
earlier rows remove the last three. This RFC removes the first one and ships the result. It builds one
npm package with a prebuilt engine `.wasm` (M1, decision 14), the shaders inside the JavaScript, compiled
JavaScript with types, the `moveby` command, and no React dependency. It proves the first program of
09-the-first-program.md in a fresh Vite app and in a plain HTML page with no bundler settings. It stops
at `npm publish --dry-run`: the real publish needs the npm scope `i7r`, which is Tiger's account action.
F2, F3 and F4 are decided (decisions 54, 48, 49). One question is open: how the package gets ride.

---

## Context

**The walls today** (09-the-first-program.md, "Today"):

| Wall | Coupling ([03-coupling.md](~/works/interactive-resume/docs/engine-library/03-coupling.md)) | Removed by |
|---|---|---|
| Bundler settings: a wasm plugin, raw `.glsl` imports, TS source exports | d | **this RFC** |
| Untyped config | a | `road-file`, `scene-grammar` |
| The seek ritual and the host loop | f, g | `lib-route-camera`, `scene-wasm-handoff` |
| Codes with no messages | h | `lib-layer-composer` |

**What the packages are today.**

- `@repo/wasm-engine` is `private`, built with nightly Rust, `-Z build-std` and
  `-Cpanic=immediate-abort` (`packages/wasm-engine/package.json`, `build:full`, `build:core`), with
  `wasm-pack --target bundler`. It ships two flavors, `dist` (studio) and `dist-core` (core). The core
  `.wasm` is 144 469 B raw ([technical/wasm-size.md](~/works/interactive-resume/docs/engine-library/technical/wasm-size.md)).
- `@repo/engine-binding` is `private` and exports TypeScript source (`./client`, `./webgl`). It imports
  `.glsl` files as raw text (`src/glsl.d.ts`), and depends on `react: "latest"` for one 32-line hook
  (`package.json`, `src/client.ts`; coupling m).
- 7 source files cite `Tiger` or a `.claude/` path (coupling k;
  [technical/toolchains-and-measurements.md](~/works/interactive-resume/docs/engine-library/technical/toolchains-and-measurements.md)).
- `Engine` fields are `pub` for `tests/` (coupling l). This matters only on crates.io.
- `@i7r/moveby` was free on npm on 2026-11-27. No package exists under `@i7r` yet; publishing needs the
  npm user or organization `i7r`.

**The target** (09-the-first-program.md, "After"):

```
  $ npm install @i7r/moveby
  $ npx moveby build scene.moveby road.json atlas.json
  import { loadTrack, createScene, backdrop, road, scenery } from "@i7r/moveby";
  const track = await loadTrack(trackBytes, sceneBytes);
  const scene = createScene<SceneState>(canvas, track, [backdrop(), road(), scenery({ atlas: "/sprites.webp" })]);
  scene.draw({ position: 120, time: now / 1000 });
```

Note `atlas: "/sprites.webp"`: a URL. Today the page must decode each atlas itself, with
`premultiplyAlpha: "none"` and `colorSpaceConversion: "none"` (09-the-first-program.md, step 5).

**Foundations.** §12: the atlas decode options are part of the texture contract (premultiplication,
y-flip); the library owns them. §6: the build flavors decide which exports ship (`engine-build-flavors`).

---

## Decision

1. **One package, `@i7r/moveby`, published from this repository** (decision 54). Its exports: `loadTrack`,
   `createScene`, the six layer factories,
   `MovebyError`, and the types. Its `bin`: `moveby`.
2. **A prebuilt engine.** The library's CI builds the core flavor with nightly Rust and ships the `.wasm`.
   A user never needs Rust. The tooling flavor (the encoder, if G2 is (b)) is a build-time file of the
   `moveby` command, not a runtime export.
3. **Shaders inside the JavaScript.** The library's build turns each `.glsl` file into a string constant.
4. **Compiled JavaScript and `.d.ts`**, not TypeScript source.
5. **No React.** The hook leaves the package (F3).
6. **An atlas is a URL or an image.** For a URL, the library fetches and decodes it with the texture
   contract's options (Foundations §12).
7. **No spec references in shipped code.** Comments that cite `.claude/` paths or a person move to the
   package's `docs/`, or are cut.
8. **Size budget.** The engine `.wasm` stays within 5 % of 144 469 B raw, measured the same way
   (technical/wasm-size.md). The JavaScript, gzipped, is recorded at Phase 1 and becomes the budget.

---

## Architecture / Design

### F4: how the page loads the `.wasm` (decision 49: `--target web`)

| Option | What the page does | Cost |
|---|---|---|
| `--target bundler` (today) | its bundler needs a wasm plugin | wall d stays |
| **`--target web` with `init()` inside `loadTrack` (recommended)** | nothing: `loadTrack` fetches the `.wasm` beside the JS (`new URL("./engine.wasm", import.meta.url)`) | one fetch; every modern bundler copies `new URL(…, import.meta.url)` files |
| Inline the `.wasm` as base64 in the JS | nothing | +33 % bytes; no streaming compile |

---

## Implementation Plan

### Phase 1 — the build of the package

1. The package layout and its build: the CI recipe for the `.wasm`, the shader inlining, the TypeScript
   compile, the `.d.ts`.
2. A `npm pack` content check: only the built files, the `README`, the `LICENSE` and `docs/` are in the
   tarball.
3. **Test gate (objective):** the pack check green; the `.wasm` size within the budget; the JS gzip size
   recorded.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — the API surface

1. The export list. The atlas URL loading. Remove the React hook and the `react` dependency.
2. A type test: a page that imports every export compiles with `tsc --noEmit` against the packed `.d.ts`.
3. **Test gate (objective):** the type test green; no `react` in the packed `package.json`.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:2`.

### Phase 3 — clean the shipped source

1. Remove or move every comment that cites `.claude/` or a person (coupling k).
2. A `grep` check in CI: no `.claude/` and no `Tiger` in the shipped files.
3. **Test gate (objective):** the `grep` check green; `lib-baseline-gate` green with no bless (comments
   only).
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:3`.

### Phase 4 — the first program

1. Two smoke projects outside the monorepo: a fresh Vite app with no added config, and one plain HTML
   page with a `<script type="module">` and no bundler. Each installs the packed tarball, runs
   `npx moveby build`, and shows the first program.
2. Check each in Chrome: no console error, and the canvas has non-background pixels at three positions.
3. `npm publish --dry-run`.
4. **Test gate (objective):** both smoke projects pass; the dry run succeeds.
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:4`.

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

- **The real `npm publish`.** It needs the `i7r` scope and Tiger's account. Tiger runs it.
- **crates.io** (F4; coupling l).
- **Speed zones and stops** (decision 1).
- **Moving the resume.** `resume-on-moveby`.

---

## Open Questions

1. **How does the package get ride?** The `moveby` command needs ride's compiler (`scene-grammar`,
   `scene-wasm-handoff`). ride is a `file:` dependency on `~/works/ride` and is not on npm. (a) Bundle
   ride's compiler into the `moveby` command when the package builds; ride stays unpublished. (b) Publish
   ride to npm first, as a dependency. (c) Copy ride's source into this repository. **Recommendation:**
   (a). It needs no work in ride, and no second copy to keep equal. The cost: ride's code ships inside
   moveby's tarball, and a ride change needs a moveby rebuild. This is a choice about how another project
   is distributed, so it is Tiger's.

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
  // … Engine.from_config_bytes(trackBytes), then scene.wasm (scene-wasm-handoff)
}
```

---

## References

| Topic | File / URL |
|-------|-----------|
| Decisions 14, 22 | `docs/engine-library/10-decisions.md` |
| The first program and its walls | `docs/engine-library/09-the-first-program.md` |
| Couplings d, e, k, l, m | `docs/engine-library/03-coupling.md` |
| The `.wasm` size | `docs/engine-library/technical/wasm-size.md` |
| Today's packages | `packages/wasm-engine/package.json`; `packages/engine-binding/package.json`, `src/client.ts`, `src/glsl.d.ts` |
| Texture contract | `.claude/ENGINE_FOUNDATIONS.md` §12 |
| Flavors | `.claude/tasks/engine-build-flavors.md` |
