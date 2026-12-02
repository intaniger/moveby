# Task: docs-site — a web application for the library's documentation and a playground

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board), row 16. -->

> **Paths (decision 54).** `packages/`, `apps/` and `.claude/tasks/` are this repository's (moveby). The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`. The Quick Start
> sketch is the artifact https://claude.ai/artifact/1GKLHpb2MbTAhM1k2bNZGk.

## Status — latest (2026-12-02)

`implemented` (all three phases verified; T8 is Tiger's). Tiger ordered the build the same day: T3 and T4 by
executive order (R8), with a standing T5 deferral over every phase. Each phase's comprehension question is in
the debt: D49, D50 and D51 (board §5). Tiger ordered a commit at `implemented`: `2f04982` on branch
`rfc/docs-site`, pushed. Nothing is merged into `main` or deployed.

The order overrode two clearances, as the board row says: row 13 is `implemented`, not `approved`, and
`bunfig.toml` is row 13's file. The npm half of decision 107 was already met: `@i7r.tech/moveby@0.0.21-ywc` is
`latest` on npm (published 2026-12-01, `gitHead` `259a5af` = `main`).

**What shipped.** `apps/site` (SvelteKit 2.66, `adapter-static`, own `bun.lock`, outside the root workspace) with
9 pages: Quick Start, Playground, the language page, the command, the road file, the atlas file, the error
codes, Planned, and the home page. `adapter-static` follows from the requirement "static, no server code", so
the plan's "not yet confirmed" no longer stands. 11 sample folders: 8 build, and 3 fail on purpose. `bunfig.toml` has
`[test] root = "packages"`. `CLAUDE.md` §10 has the path row, the `site` legend row and three command rows.

**The gate, measured 2026-12-02.**

| Gate | Result |
|------|--------|
| `bun run --cwd apps/site test` | 23 tests, 7 files, green |
| `bun run --cwd apps/site build` | exit 0, 9 pages |
| `bun run --cwd apps/site check` (Chrome) | `playground: ok` for both variants and the Quick Start embed. It also RUNS four Quick Start samples (`main.ts`, `layers/layers.ts`, `smallest-road/driving.ts`, `errors.ts`) and shows the WEBGL_UNSUPPORTED message in a browser with no WebGL |
| `bun run --cwd apps/site check-types` | 0 errors, 0 warnings |
| root `bun run test` | exit 0 on 2026-12-02: 786 Rust tests (the sum of every `test result` line over the three flavors), the wasm legs green, 199 bun tests in 18 files. All equal to the base, and no file under `apps/` |
| `packages/moveby/dist/index.d.ts` | `852036ed…`, the base hash: nothing under `packages/` changed |

**A review caught what a type check cannot.** The first build type-checked every sample, and the Chrome check
ran only the playground component. Three samples would have failed in a reader's browser. `main.ts` drew
before `await scene.ready` and died on `FIELD_IMAGE_MISSING`. `layers.ts` and `driving.ts` listed layers that
the Quick Start track holds content for, so `createScene` would give `LAYER_UNLISTED`. The check now runs the
samples themselves: it strips their types, serves them in a plain page with an import map to the installed
package, and asserts no console error and a drawn canvas. It went red on the old `main.ts` (the
`FIELD_IMAGE_MISSING` throw) before the fix. `layers.ts` and `driving.ts` now have their own folders, with
tracks that fit their lists. The page text that said a pixel no layer draws keeps the last frame was wrong:
the library makes its context with `alpha: false` and the browser clears the buffer, so that pixel is black
(`packages/engine-binding/src/scene.ts:289`). The page now says so.

**Tiger's page review, 2026-12-02.** Tiger marked four changes on the Quick Start page, and they are made.
The "You will learn" box is gone. Three paragraphs under the build diagram now describe the workflow in plain
words. The "Which way turn goes" diagram moved to the road file reference (`/reference/road-file/#turn`).
The first scene is smaller: one input (`position`), one tree, and a sign that appears after 20 m. It has no
`time`, no function and no `delta`. The language page keeps those. The live canvas sits under the scene code
in the article column, and does not stay pinned when the page scrolls. It plays by itself (`autoplay` on the
`Playground`, 12 m/s, loops at the end of the track), shows `position` in large type, and the slider scrubs it.
The second canvas under "Showing a track" is gone. The tree asset is
now 6 × 9 m, because the engine's view is wide (focal length `1/tan(75°)`, `base/consts.rs:100`), and a
3 m tree 10 m ahead covered about 18 px. After the change: site tests 44 green (the count includes the
uncommitted showcase-page tests), `check-types` 0 errors, `check` green.

**One flaky test, recorded.** In the first final run, `packages/moveby-build/tests/watch.test.mts:263`
(a watch test, timing-based) failed once (expected 3 builds, got 4). It passed 3 of 3 alone and in the
second full run. The file is outside this row and unchanged.

**Where the build diverged from the plan.**

- The Quick Start corrects more than the three listed drifts. The sketch said the package ships a JSON Schema
  and the studio, used `track.length` (no such property: the call is `track.engine.track_length()`), called
  `loadTrack(bytes)` with one array, quoted an old engine size, and typed the `SCENE_*` table by hand. The
  page now reads the size from the file, links to the error page, and shows real command output from failing
  samples (`expected.txt`, compared with the real command by `samples.test.mts`).
- The sample set has failing samples (`samples/failing/*`) beside the building ones. The `moveby build`
  lines in the pages are text, not files. The usage text is a file (`samples/cli/usage.txt`).
- The tests need Node 22 or later (`engines`; the compiler calls `Object.groupBy`). `scripts/samples.mts`
  finds one, or fails with the versions it saw. `MOVEBY_NODE` names another.
- Test names are the ones of the files, for example `samples > every scene and road builds`. Extra tests: the
  type check bites (a drifted sample turns it red), the site uses the npm copy, a link check with a dead-link
  mutation, a CLI exit-status test, and a manifest test for the playground variants.
- The playground waits for `scene.ready` before it shows a new scene, and a scene that was replaced loses its
  canvas (`WEBGL_lose_context`). Removing any of `road`, `field`, `scenery` or `text` gives `LAYER_UNLISTED`:
  the track holds content for each. `backdrop` and `sky` can go.
- `scripts/make-atlases.mts` writes the sprite and field sheets. Its PNG writer repeats the one in
  `packages/moveby/scripts/smoke.mts` (two sites).

**Defects found in the package, for row 13 (not fixed here).**

1. `dist/engine/wasm_engine.d.ts` uses `Symbol.dispose`. A project with `lib: ES2022` and no `skipLibCheck`
   gets TS2550. The samples' tsconfig uses `lib: ESNext`.
2. The field layer throws `FIELD_IMAGE_MISSING` from `scene.draw` when its atlas URL has not arrived. The
   README says a pass "draws nothing until it arrives". A page must `await scene.ready` before the first
   frame.

**Left for Tiger.** The font and glyph page (`minecraft_fnt.json`, `glyphs.png`) come from the package's
fixtures: check their licence before the first deploy. The deploy, the Vercel project and the address are
after `approved` (R6).

## Summary

moveby has no documentation that a user can open. The only full guide is the Quick Start sketch, a
private artifact. Three of its facts are already wrong. This plan adds one SvelteKit application,
`apps/site`, hosted on Vercel. It serves the documentation pages and a playground. In the playground the
reader picks a prebuilt track, changes its inputs and its layers, and sees it draw. Every code sample on
the site is a real file. The gate builds and type-checks each one against the published package. So a
sample cannot silently disagree with the version a reader installs. **The cost:** a new app, a
new framework dependency, and a host. The site also trails the workspace by one release, because it
uses the published package. The reader cannot type a scene or a road. The playground offers only the
variants that the site's build compiled. The road and atlas pages read the workspace's schemas, so they
can show a key that the published version does not have yet (decision 113). The site has its own
lockfile, outside the root workspace (decision 112).

## Context

**What exists today.**

- The package `@i7r.tech/moveby` is built and packed (`lib-package`, row 13). It is not on npm yet. Its
  `README.md` (`packages/moveby/README.md`) shows install, build, draw, atlas and errors in 60 lines.
- The Quick Start sketch covers the whole first program: the road file, the scene, `moveby build`, the
  scene's inputs, `loadTrack` / `createScene` / `draw`, the layers, the errors, and the studio. Its
  footer says "a sketch from 2026-11-27, updated 2026-12-01" and calls its TypeScript "a picture of the
  future API".
- The sketch has drifted from the shipped library. Three points, checked against the decision list and
  the tree:

  | The sketch says | The library does | Source |
  |-----------------|------------------|--------|
  | `npm install @i7r/moveby` | the name is `@i7r.tech/moveby` | decision 97 |
  | `fields.grid` sits in `road.json` | the field grid sits in `atlas.json` | decision 46; `road.schema.json` `$defs.fields`: "The grid of the atlas is not here: it lives in atlas.json" |
  | `npx moveby studio scene.moveby road.json` | the package has one command, `moveby build`; the studio is interactive-resume's app | decision 101; `packages/moveby/package.json` `bin` |

  Other drift is likely. The sketch's samples were never run against the package.
- The language guide is `~/works/ride/guide/` (16 pages). The ride repository is private.
- The language compiler has no browser entry point: "Known issue B5: there is no browser-only entry
  point" (`~/works/ride/guide/loading-the-module.md:110`; the board's external row, D23). The road
  encoder is the `tooling` flavor, built for `nodejs` (`packages/wasm-engine/package.json`, `build:tooling`).
  So a browser cannot turn a `.moveby` file or a `road.json` into a track. Only Node and bun can.
- The packed package bundles the compiler into `bin: moveby` (decision 98). So an install of the
  published package needs no key for the private compiler.
- The packed package exports `ERROR_MESSAGES` (`packages/moveby/dist/scene.d.ts:51`). It does not ship
  the schema files. Its `files` are `dist`, `bin` and `docs` (`packages/moveby/package.json`). The schemas
  exist in the tarball only inside the bundle `bin/index.js`.
- The studio (`~/works/interactive-resume/apps/studio`, Next.js) is the local authoring tool. Its row,
  `studio-preview` (interactive-resume row 12), makes it spawn `moveby build --watch` in a local server
  (decisions 47, 101).
- The root workspace lists `packages/*` only (`package.json`). No `apps/` folder exists.
- The SvelteKit precedent, `~/works/interactive-resume/apps/resume`, prerenders with
  `@sveltejs/adapter-static` (`svelte.config.js`).

**The data flow, and where each step runs for the site:**

```
  scene.moveby ─┐                                            ┌─► track.bin  ─┐
  road.json    ─┼─► moveby build   (the site's build, bun)  ─┼─► scene.wasm ─┼─► loadTrack ─► createScene ─► draw(inputs)
  atlas.json   ─┘    one run per prebuilt variant            └─► track.d.ts  │       (the reader's browser)
  images (atlas sheets) ────────────────────────────────────────────────────┘
        └──────── step 1: at build time, never in a page ───────┘   └──── step 2: the playground ────┘
```

The playground runs step 2 only (decision 104). Step 1 runs in the site's build, once for each prebuilt
variant (decision 105). The site needs no new compile path.

**The workspace clash (decision 112).** Decision 110 puts the app at `apps/site`. Q69's option text said the root
`workspaces` gains `apps/*`. Decision 107 makes the site use the published package. bun 1.3.10 does not
do both:

```
  root package.json  workspaces: ["packages/*", "apps/*"]
      packages/moveby      name @i7r.tech/moveby  version 0.0.21-ywc
      apps/site            dependencies: { "@i7r.tech/moveby": "0.0.21-ywc" }
                                  │
                       bun install│  the version matches a workspace package
                                  ▼
      apps/site/node_modules/@i7r.tech/moveby  →  ../../../packages/moveby   (the workspace, not npm)
```

A probe on 2026-12-02 showed this with a stand-in package (scratchpad, bun 1.3.10). A workspace package
`is-number` at `7.0.0` and at `0.0.21-ywc`, and a dependency of the same version: bun linked the
workspace folder both times. The `npm:is-number@7.0.0` alias form also linked the workspace folder. So
the site in the root workspace silently tests the workspace, which is decision 107's rejected option.

A second probe checked the other side. The root `workspaces` was `packages/*` only. `bun install` in
`apps/site` wrote its own `bun.lock` and a real `node_modules/is-number` folder with npm's contents. A
later `bun install` at the root did not change `apps/site`.

**The root test run (decision 114).** Decision 112 keeps `apps/site` out of the root workspace. But root
`bun test` does not read `workspaces`. It finds every `*.test.*` file under the root, outside
`node_modules`. A probe on 2026-12-02 (scratchpad, bun 1.3.10) showed this:

```
  root/
    packages/x/tests/a.test.mts      passes
    apps/site/tests/b.test.mts       imports a package that apps/site did not install
                                     │
  bun test                ─► 2 files, 1 fail       (the site's test is found, and it fails)
  bun test ./packages     ─► 1 file,  0 fail       (a path filter)
  bunfig [test] root = "packages"  ─► 1 file, 0 fail
```

Today every test file of this repository is under `packages/`. So a scope of `packages/` drops no test.
The site's tests check the published package, not the workspace. So a change in `packages/` cannot make
the site's tests red. Only a change in `apps/site` or a new publish can.

## Decision

1. **One SvelteKit application, `apps/site`,** serves the documentation and the playground (decisions
   106, 110). It prerenders to a static site with `@sveltejs/adapter-static`, as `apps/resume` does.
   The adapter is the agent's reading of decision 106, not yet confirmed. Vercel hosts it (decision
   108). It adds no graphics library (`CLAUDE.md` §10, commitment 1).
2. **The site uses the published `@i7r.tech/moveby`, at one exact version** (decision 107). It uses the
   package like any user. The root `workspaces` stays `packages/*`. `apps/site` has its own
   `package.json` and its own `bun.lock`, and installs from npm only (decision 112). Root `bun test` reads only
   `packages/`. The site's tests run with their own command, `bun run --cwd apps/site test` (decision
   114).
3. **Every code sample is a file.** A page includes the sample from its file. The gate builds every
   scene and road with the package's `moveby build`, type-checks every TypeScript sample against the
   package's `.d.ts`, and draws every live example in Chrome. A sample that drifts from the published
   library makes the gate red.
4. **The content:** the Quick Start, corrected to the shipped library. Then the reference pages for the
   CLI, the road file, the atlas file and the error codes. One page for the part of the language that a
   scene needs (decision 109). One "Planned" page for what is still open (decision 111). A reference page
   reads its facts from the one home of each fact: the error table from the package's `ERROR_MESSAGES`,
   the file keys from the workspace's JSON schemas, `packages/moveby-build/*.schema.json` (decision 113).
5. **The playground draws prebuilt tracks** (decision 104). The reader picks one of a fixed set of
   prebuilt variants, changes the dynamic inputs, and changes the layer list. The reader types no scene
   and no road (decision 105).

## Architecture

**What the playground lets the reader change** (decision 104). Each level adds to the one before it.

```
  level   the reader changes                   the site must                          new cost
  ─────   ───────────────────────────────────  ────────────────────────────────────   ─────────────────────────────
  (a) ◄   inputs (position, time, …), layers   run draw() on a prebuilt track         none: the package does it
  (b)     + the page's TypeScript               run the reader's code in the page      a code editor, a sandbox frame
  (c)     + scene.moveby, road.json             compile step 1                         a compile path that does not exist
```

- **(a) is chosen.** It shows the runtime half of the library: the scene's inputs, the layers, the fixed
  draw order. It needs only the package and the tracks the site's build makes. Its cost: the reader
  cannot try the language or the road file in the page.
- **(b) lost.** It needs a code editor and an isolated frame for code that shows no more of the library.
- **(c) lost.** It needs a compile path that does not exist, and it repeats what the studio does.

**Where a compile runs** (decision 105). **(c) is chosen: no compile in a page.** The playground offers
prebuilt variants of each sample. The cost: the reader picks, but cannot type.

- *In the browser* lost. Ride must ship a browser entry (B5/D23), outside this repository. The engine
  needs a `web` build of the `tooling` flavor, which writes `packages/wasm-engine/package.json`.
- *On a server* lost. The host must run code on untrusted source, with time, size and rate limits.

**The framework** (decision 106). **SvelteKit is chosen.** The precedent is
`~/works/interactive-resume/apps/resume`. Its cost: the docs pages, the navigation and the search are
hand-built.

- *Next.js* lost. It has the same hand-built cost, and it puts a React runtime on every page.
- *A documentation framework* (Astro Starlight, VitePress) lost. It is a new tool with no precedent in
  Tiger's repositories.
- *Plain Vite and HTML* lost. Every docs feature is hand-built.

**Which build of the package** (decision 107). **The published npm version is chosen.** Its cost: the
package is not on npm yet, and the docs trail each change by one release.

- *The workspace packages* lost. The site can pass while the packed tarball fails.
- *The packed tarball* lost on Tiger's choice. Its costs: the site's build needs the pinned nightly, and
  the site shows a release that is not on npm yet.

**The host** (decision 108). **Vercel is chosen.** Its cost: a project and a team account. The address
is chosen at the first deploy, after `approved`.

- *GitHub Pages* lost. It is static only. With decision 105 the site needs no server, so this option
  lost on Tiger's preference, not on a capability.

**The language page** (decision 109). **One moveby page is chosen:** the part of the language a scene
needs (`dynamic`, `using`, `object`, `WHEN`, `out field`). Its cost: a second home for those facts. The
samples build, but the prose can drift from ride's guide.

- *A link to `~/works/ride/guide/`* lost. The repository is private, so a public reader gets a dead link.
- *Ask ride to publish its guide* lost. It is ride's work, outside this repository.

**The app's folder** (decision 110). **`apps/site` is chosen.** Its cost: a second top folder.

- *`packages/site`* lost. `packages/` holds libraries.
- *A separate repository* lost. It cannot read the workspace's schemas (decision 113).

**The site and the root workspace** (decision 112). **The site stays out of the root workspace.** The
root `workspaces` stays `packages/*`. `apps/site` has its own `package.json` and its own `bun.lock`. Its
cost: a second lockfile and a second install step. Its gain: the install on Vercel needs no key for the
private compiler, because the published package bundles it (decision 98).

- *Join the workspace and use the workspace package* lost. It undoes decision 107, and the install on
  Vercel needs the key (decision 87).
- *Join the workspace and pin a version that differs from the workspace's* lost. The pin breaks the first
  time the two versions are equal.

**Where the reference pages read the schemas** (decision 113). **The workspace's schema files are
chosen**, `packages/moveby-build/{road,atlas,font}.schema.json`. Its cost: the road and atlas pages can
show a key that the pinned version does not have yet, or miss one that it has. The samples and the
schema pages can show two different versions of the library.

- *The package ships the schemas* lost. It changes `packages/moveby/**`, which row 13 holds as a lock.
- *The workspace at the published version's commit* lost. It needs a git tag for each publish, and no
  rule makes one today.

**The sketch's open boxes** (decision 111). **One "Planned" page is chosen.** Its cost: the page must
change when each plan lands.

- *Drop the boxes* lost. The reader does not see the plan.

**The root test run** (decision 114). **Root `bun test` reads only `packages/`**: `bunfig.toml` gains
`[test] root = "packages"`. The site's tests have their own command, `bun run --cwd apps/site test`, with
its own row in `CLAUDE.md` §10. Its cost: two test commands, and a change in `apps/site` must run the
second one. The write-set gains `bunfig.toml`, which row 13 holds until its `approved`. This plan starts
after that.

- *Install the site in the root run* lost. Every root run then needs the npm registry. The site's tests
  check the published package, so they add no cover for a change in `packages/`.
- *Skip the site's tests when the site is not installed* lost. The skip is silent, so a green run can test
  nothing of the site (`PRINCIPLES.md` §7, fail loud).

**Why a site and not a longer README.** A README holds no live example and no playground. The package
already ships a short one. The site links to it, and the README links back.

## Implementation Plan

Phase 1 names the base before the first edit: the test counts of `bun run test` and the hashes of
`packages/moveby/dist/index.d.ts` (`CLAUDE.md` §10, "Record the base first"). No phase changes the
engine, the binding, `moveby-build` or the package. So every phase also proves that `bun run test` keeps
the base count. The site's tests are not in that count (decision 114).

The site's tests run in the site's folder: `bun run --cwd apps/site test`. Its `test` script is
`bun test`. bun reads `bunfig.toml` from the folder it runs in (the root `bunfig.toml`'s own comment). The
same probe confirmed it: with `[test] root = "packages"` at the root, `bun test` in `apps/site` still ran
the site's test.

Phase 1 starts only when `@i7r.tech/moveby` is on npm (see Status).

### Phase 1 — the app, and the Quick Start whose samples build

1. Create `apps/site` with SvelteKit and `@sveltejs/adapter-static`. Its `build` script writes a static
   site. Its `package.json` names `@i7r.tech/moveby` at the exact published version. `bun install` in
   `apps/site` writes `apps/site/bun.lock`. The root `workspaces` does not change (decision 112).
2. Add `root = "packages"` to the `[test]` section of the root `bunfig.toml` (decision 114). The
   section's `preload` stays. The base count proves that root `bun test` still finds every test and still
   loads the engine.
3. Write the Quick Start page from the sketch, corrected to the shipped library. Each sample is a file in
   `apps/site/samples/quick-start/` (`scene.moveby`, `road.json`, `atlas.json`, `main.ts`). The page
   includes each file. No sample text is pasted into a page.
4. Add `apps/site/tests/samples.test.mts`. It runs the installed package's `moveby build` on each folder
   under `apps/site/samples/`. It runs `tsc --noEmit` on each TypeScript sample against the installed
   package's `.d.ts`.
5. Add the `site` row to the surface legend and the path and test rows to `CLAUDE.md` §10.
6. **Test gate:** `bun run --cwd apps/site build` exits 0, and `bun run --cwd apps/site test` is green:
   `samples: every scene and road builds` and `samples: every TypeScript sample type-checks`.
   `bun run test` keeps the base count, and its output names no file under `apps/`.
7. **Comprehension gate:** the agent asks one question, three lines or shorter, about how a page shows a
   sample from its file.

### Phase 2 — the reference pages, the language page and the Planned page

1. The error-code page reads `ERROR_MESSAGES` from the installed `@i7r.tech/moveby` at build time. No
   code or message is typed into the page.
2. The road-file and atlas-file pages read `road.schema.json`, `atlas.schema.json` and
   `font.schema.json` from `packages/moveby-build/` at build time, for each key and its description
   (decision 113).
3. The CLI page shows `moveby build`'s usage, with samples from files.
4. The language page shows `dynamic`, `using`, `object`, `WHEN` and `out field`. Each sample is a folder
   under `apps/site/samples/language/`. So Phase 1's samples test builds each one.
5. The Planned page lists what is still open: the sketch's open boxes that no decision answers. Phase 2
   checks each box against the decision list's "Open" section before it writes the item. Its only gate
   is the link check.
6. Add a link check over the built site.
7. **Test gate:** `bun run --cwd apps/site test` is green: `reference: every error code has one row`,
   `reference: every schema key has one row`, and `links: no dead internal link` in
   `tests/reference.test.mts`. The two `samples:` tests stay green with the language samples.
8. **Comprehension gate:** one question, three lines or shorter, about where the error page's text comes
   from.

### Phase 3 — the playground: prebuilt variants, live inputs and layers

1. The site's build builds each variant under `apps/site/samples/playground/<variant>/` with
   `moveby build`. The first set is the Quick Start sample and at least one more road. Tiger may change
   the set at T3.
2. A playground page offers the variants. It loads the picked variant's track and draws it with
   `createScene`. Controls change the dynamic inputs and the layer list. A change of the layer list
   builds a new scene from the same track. A pick of a new variant loads a new track.
3. A Quick Start section can embed the same live example.
4. Add `apps/site/scripts/check.mts`, in the pattern of `packages/moveby/scripts/smoke.mts`: a separate
   Chrome instance over the DevTools protocol opens the built site.
5. **Test gate:** `bun run apps/site/scripts/check.mts` exits 0 and prints `playground: ok`: no console
   error, and for each variant the canvas holds non-background pixels at three positions and with two
   layer lists.
6. **Comprehension gate:** one question, three lines or shorter, about what happens to the scene when the
   reader removes `road()` from the list.

**Deploy is not a phase.** The first deploy is shipping, and shipping comes after `approved` (R6). The
host is Vercel (decision 108). The deploy configuration and the address are written after T9.

## Requirements

### Functional

- [x] The site has a Quick Start page that a reader can follow from `npm install` to a drawn canvas. — `check` runs its samples against the installed package: `main.ts` draws 6 layers, `driving.ts` draws the road.
- [x] Every sample on the site is a file that the gate builds or type-checks. — `samples.test.mts`: every scene builds, every TypeScript sample type-checks, and the type check bites.
- [x] The error-code page lists every key of the published `ERROR_MESSAGES`, with its message, and
      nothing else. — `reference.test.mts`, rows against `ERROR_MESSAGES` (63 codes).
- [x] The road and atlas pages list every key of their schemas. — `reference.test.mts`, rows against an independent walk of the schemas.
- [x] The language page shows `dynamic`, `using`, `object`, `WHEN` and `out field`, each with a sample
      that builds. — `samples/language/{inputs,objects,when}` build in `samples.test.mts`.
- [x] The Planned page lists the open items, and every link on it resolves. — `links.test.mts`, with a dead-link mutation.
- [x] The playground offers each prebuilt variant, and draws the picked one. — `check`: both variants draw at three positions.
- [x] The playground changes the inputs and the layers while it runs. — `check`: the position input and the layer boxes change the picture. The `sway` input of `switchbacks` is not driven by the check.
- [x] The playground shows a `MovebyError`'s code and message when a load or a draw fails. — `check`: `LAYER_UNLISTED` for a refused list, `WEBGL_UNSUPPORTED` with no WebGL.

### Non-functional

- [x] The site draws with `@i7r.tech/moveby` only. It adds no graphics library (commitment 1). — `apps/site/package.json` lists no graphics library.
- [x] The site uses the published package at one exact version. — `published.test.mts`: exact pin, npm copy, lockfile hash.
- [x] `bun run test` keeps its base count and runs no test under `apps/`. — 786 Rust and 199 bun tests, equal to the base; `bunfig.toml` `[test] root`.
- [x] `bun run --cwd apps/site test` is green. — 23 tests, 7 files.
- [ ] **Not measured.** The playground's frame loop makes no allocation of its own beyond the input record of
      `scene.draw` (the library's rule, Quick Start "One call, no allocation").
- [x] The built site is static. It runs no server code. — `adapter-static`; `check` serves `build/` as plain files.
- [x] The built site works with JavaScript and WebGL 1. A browser with no WebGL sees a message, not a
      blank canvas. — `check` makes `getContext` answer null for WebGL and finds the visible `WEBGL_UNSUPPORTED` message. (Chrome's `--disable-3d-apis` left a software WebGL on this machine, so the check removes it in the page.)

## Non-goals

- **The playground does not replace the studio.** The studio stays the local authoring tool, with the
  reader's own files (decisions 47, 101). The playground is a demonstration for a reader.
- **No compile in a page, and no server.** The reader picks prebuilt variants (decision 105).
- **No editor for the reader's TypeScript** (decision 104, level (b) lost).
- **No generated API reference in this plan.** A generator (for example `typedoc`, which ride uses) adds
  a tool and a second form of the API text. The JavaScript API page is written by hand from typed
  samples. A later plan can add a generator.
- **No deploy before `approved`** (R6).
- **No change to the engine, the binding, `moveby-build` or the package.** The site uses the published
  package as it is. A defect that the site finds goes to the row that owns the code.
- **No change to the root `workspaces`** (decision 112).
- **No translation.** The site is in English.
- **No work in `~/works/ride`.** A browser entry for the compiler (B5/D23) is ride's own work.

## Open Questions

*None.* Q63–Q73 are decisions 104–114 (2026-12-02).

## Constraints

- **No graphics library.** The site and its playground draw with the package only (`CLAUDE.md` §10,
  commitment 1; `feedback_architecture_performance_goal.md`).
- **The site's copy is published copy.** ASD-STE100 governs this plan's prose, not the site's pages
  (`CLAUDE.md` §5.2). The pages follow the product voice of the Quick Start sketch. The secretbox pattern
  is for internal technical documents (`feedback_tech_docs_secretbox_pattern.md`), not for these pages.
- **One home per fact.** A reference page reads its facts from the code or the schema. It never copies
  them (`CLAUDE.md` §7.3).
- **Samples are tested.** A sample that is not a built or type-checked file is a defect.
- **The site uses the published package** (decision 107). A workspace link in its `node_modules` is a
  defect.
- **No work in `~/works/ride`, no moveby remote change without a yes**
  (`feedback_extraction_has_own_board.md`).
- **Deploy after `approved`** (R6). The deploy is outward-facing.
- **The base test count holds** (`CLAUDE.md` §10, "Record the base first"). Root `bun test` reads only
  `packages/` (decision 114).

## References

| Topic | Tier | File / URL |
|-------|------|-----------|
| Tiger's answers to Q63–Q73 | 3 | decisions 104–114, `10-decisions.md` (2026-12-02) |
| Root `bun test` finds every test file; a path or `[test] root` scopes it | 3 | probe 2026-12-02, bun 1.3.10 (Context, "The root test run") |
| The Quick Start sketch | 3 | https://claude.ai/artifact/1GKLHpb2MbTAhM1k2bNZGk (read 2026-12-02) |
| The package name | 3 | decision 97, `10-decisions.md:112` |
| The field grid in `atlas.json` | 3 | decision 46, `10-decisions.md:61` |
| The package is `bin` only; the studio spawns `moveby build --watch` | 3 | decisions 47, 101, `10-decisions.md:62`, `:116` |
| The compiler is bundled into `bin` | 3 | decision 98, `10-decisions.md:113` |
| The compiler has no browser entry | 3 | `~/works/ride/guide/loading-the-module.md:110` (B5); the board's external row (D23) |
| The encoder's target | 3 | `packages/wasm-engine/package.json` (`build:tooling`) |
| The published error messages | 3 | `packages/moveby/dist/scene.d.ts:51` (`ERROR_MESSAGES`); source `packages/engine-binding/src/scene.ts:97` |
| The package's shipped files | 3 | `packages/moveby/package.json` (`files`) |
| The file schemas | 3 | `packages/moveby-build/{road,atlas,font}.schema.json` |
| bun links a workspace package over npm; a folder outside `workspaces` installs from npm | 3 | probes 2026-12-02, bun 1.3.10: plain and `npm:` alias forms; `workspaces` = `packages/*` only (Context) |
| The SvelteKit precedent | 3 | `~/works/interactive-resume/apps/resume/svelte.config.js` |
| The Chrome check pattern | 3 | `packages/moveby/scripts/smoke.mts` |
| The git dependency and its key | 3 | decision 87; `.claude/tasks/lib-ci.md` OQ4 |
| The studio's plan | 3 | `~/works/interactive-resume/.claude/tasks/studio-preview.md` |
