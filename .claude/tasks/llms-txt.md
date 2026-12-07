# Task: llms-txt — two files for agents, on the site and in the package

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the board). -->

## Status — latest (2026-12-07, end of build)

**Lifecycle.** Phases 1–3 are built and test-gated: the row is `implemented` through Phase 3. Phase 4 waits for a release that carries the files — the pin moves, then the site copies (Non-goal: publishing a release is Tiger's act). Built on branch `rfc/llms-txt` off `main` `17164b5`. **Committed (`5fb8434` feat + `d0d44cb` docs), pushed, and opened as PR #17 at Tiger's word 2026-12-07** ("commit, push, and create a new PR") — https://github.com/intaniger/moveby/pull/17; the `workflow_dispatch` dry run (run 47843812774) dispatched the same hour — the push was the gate item it needed. T3 + T4 by Tiger's executive order + T5 WAIVER of 2026-12-07 (§4, R8; OQ = ∅); standing T5 deferral — D102–D104 booked on the board. T8 not fired.

**Base, recorded at `17164b5` before the first edit.** `bun run test` green — 882 Rust (294 × 3 flavors), 374 bun / 0 fail; `test:wasm` green — 83 (48 + 18 + 17); `check-types` 0; `dist/index.d.ts` sha256 `852036ed…` (equals the plan's own record), `dist/index.js` `9b10f767…` (120 371 B), `dist/scene-module.d.ts` `22e3f985…`; ship core `.wasm` 151 039 B; tarball 27 members.

**Phase 1 — the package build writes the two files.** Green. The seven lists of `scene-module.ts` exported; `dist/index.d.ts` and `dist/index.js` byte-identical to base (hashes equal); `dist/scene-module.d.ts` = base + exactly the seven `export declare const` lines (stripping them reproduces the base hash byte for byte). `llms/index.md`, `llms/full/01–07`, `scripts/llms.ts` (renderIndex, renderFull, writeLlms, and the four block builders the tests compare), `build.ts` calls `writeLlms()` last, root `.gitignore` + the two outputs, `comments.test.mts` scans `.txt`, `tests/llms.test.mts` (8 tests). Full suite 382 bun. Build prints `llms: docs/llms.txt 2083 B, docs/llms-full.txt 84347 B` (after Phase 3's README sentence).

**Phase 2 — the prose.** Green. The six prose files carry the nine facts and the thirteen corrections; every sentence that states an engine or language behaviour carries an HTML comment naming the test, the sample, or the source lines that reproduce it. Three new reproducers: `text_test.rs a_label_drops_the_glyph_inside_the_near_plane_and_keeps_the_others` (probed geometry: label at s=60 viewed from position 52, height 25.5 m — 'g' dips at cz −3.29, 'A' keeps at 1.96; the buffer equals an 'A'-only label's), `scenery_test.rs the_card_turns_roll_then_pitch_then_yaw` (placed path on the 400 m straight; hand-derived literals pin roll → pitch → the record's yaw negated: BL(−3,0,30) BR(3,0,30) TR(3,0,33) TL(−3,0,33)), `scene-gl.test.mts no_pass_enables_back_face_culling` (the unlit six-pass scene and a lit one, so the glow pass is scanned too). Two more llms tests: the built-ins table is read out of the pinned compiler's `src/compile.ts` `BUILTINS` object; no decision number in the prose. Gate: `bun run test` exit 0 — 385 bun, 888 Rust (296 × 3); `check-types` 0; both GL goldens and the baseline goldens unblessed.

**Phase 3 — the tarball carries both files, stamped.** Green. `pack.test.mts` gains `the agent files ship, and each names the version of the tarball`; the smoke's `llmsCheck` runs after the Vite project's `npmInstall` and prints `llms: ok` beside the four lines; the README sentence sits under the title; `CLAUDE.md` §10 names the agent files in both path rows. Tarball: 29 members = base 27 + 2. The report step of `publish.yml` needs no change (it counts members generically). **The `workflow_dispatch` dry run ran at Tiger's word (the push was his): run 47843812774 green — the runner printed `tarball members: 29 files` and `llms: ok`, every gate ✓, the publish step skipped, wall 3m47s.**

**Departures from the plan's letter.**
1. The base moved under the plan: it drafted against a 26-member tarball; `17164b5` packs 27 (`dist/passes/glow.d.ts`, light-sources). Phase 3's "28 members" is 29 here.
2. The shipped `.d.ts` doc comments cite decision numbers (`decision 62`, `decisions 25–27`). Choice 3 (the declarations as shipped, byte for byte) wins over the no-decision-number requirement at those bytes: the test strips the declarations block and scans the prose only. The prose itself cites no decision number.
3. `scripts/llms.ts` exports the four block builders (`kindsBlock`, `declarationsBlock`, `errorsBlock`, `readmeBlock`) beside the three functions the plan names — each test compares a block against its own independent assembly.
4. The rotation test lives in `scenery_test.rs` as the plan says, but drives the **placed** path: the negation claim is the placed record's (the road path feeds `rotation_deg` un-negated — the board's `road-frame-values` row). Its helpers mirror `placed_test.rs`'s idiom.
5. The text-cull test's geometry drops the **last** glyph of the row (the probed spots where cz falls along the row), not the first — the fact is per-glyph granularity, which either order demonstrates.
6. The acceptance run's tasks are a reconstruction: the request letter is not in this repository. The agent worked from `llms-full.txt` and the packed tarball only; its answers and the judges' verdicts are in `.claude/research/llms-acceptance-2026-12-07.md`.

**The index's sections.** The sketch's four sections became six, mirroring `apps/site/src/lib/nav.ts` one to one (Get started, Try it, Learn, Reference, More, For agents) — Phase 4's test maps every address to a built page.

---

## Summary

Coding agents cannot read the site. Its pages are HTML with scripts. The npm package carries no page for them. So each consumer writes its own copy of the rules. Each copy drifts. This plan makes the package build generate two files: `docs/llms.txt`, an index, and `docs/llms-full.txt`, the full text. The site copies both files from the installed package. A machine writes each list that has a source in the repository. A person writes the rest. The cost: the prose is one more hand-written account of what the site teaches. The site's half also waits for a release.

---

## Context

### The words in this plan

| Word | Its one meaning here |
|---|---|
| the request | the letter of the YWC21 gacha project, 2026-12-07. It holds two drafts. |
| the agent files | `llms.txt` and `llms-full.txt` |
| the index | `llms.txt` |
| the full text | `llms-full.txt` |
| a source | a markdown file in `packages/moveby/llms/`. A person writes it. |
| a block | a part of an agent file that a machine writes |
| a directive | a `{{name}}` line in a source. The build replaces it with a block. |
| a `WHEN` | the rule of the language that overrides a property while a condition holds. It is never called a block here. |
| the entry | the public surface of the package: what `dist/index.d.ts` exports. It has 26 names today. |
| the base | the counts and the hashes that the agent records before the first edit |
| the pin | the one exact version of `@i7r.tech/moveby` that `apps/site/package.json` names |
| a promise | a fact that the full text states. A later change to the fact must change the text. |

### What exists today

**The site** (`apps/site/`) is outside the root workspace. It installs the package from npm at one exact version (decisions 107, 112): `0.21.5`. `tests/published.test.mts` pins that. The layout reads that version at build time (`src/routes/+layout.svelte:8`). Every page ends with one line (`:113`): `These pages document @i7r.tech/moveby <version>.` The API page reads the signatures from the installed `.d.ts` with the TypeScript checker (`src/lib/server/api.ts`). A test fails for an export with no hand-written sentence (`src/lib/api.ts`). `scripts/build-samples.mts` is the first step of the site's build. It already writes generated files into `static/` (`static/tracks/`). `adapter-static` serves `static/` at the root.

**The package** (`packages/moveby/`) ships `dist`, `bin` and `docs` (`package.json:27-31`). `docs/` holds `attribution.md` and `decisions.md`. The build (`scripts/build.ts`) writes the engine, the page bundle, the declarations and the command. The pack test allows what the build wrote, `docs/`, and three files (`tests/pack.test.mts:11-32`). The test `comments.test.mts` scans the text files of the tarball for a `.claude/` path and a person's name. Its list of suffixes has no `.txt`.

**The release** (`.github/workflows/publish.yml`). The repository holds `0.0.0-dev`. On a release, the step "the tag is the version" writes the tag into `package.json` (`:60-70`). Then the package build runs (`:143-144`). Then the gates, the smoke and the publish run. `bun run test` is one gate (`:146-157`). The smoke installs the tarball into two projects (`packages/moveby/scripts/smoke.mts:635-682`).

**The convention.** The `/llms.txt` file, v2.1 (llmstxt.org, "Format"): an H1 with the name of the site, a blockquote with a summary, then H2 sections. Each section holds a list of links in the form `[name](url): notes`. `llms-full.txt` is not in that specification. It is a name that the community uses, and the request uses it.

**Nothing exists.** No file of the repository names `llms`.

### Where each fact of the text comes from

| The text needs | Its source | Written or generated |
|---|---|---|
| the version | `packages/moveby/package.json`. A release writes the tag there. | generated |
| the API | every `.d.ts` of `dist/`, with their doc comments | generated |
| the codes of the load and the draw | `ERROR_MESSAGES` (`packages/engine-binding/src/scene.ts:138-146`, 71 keys) | generated |
| the kinds, their properties, the `out field` names | seven lists in `packages/engine-binding/src/scene-module.ts:202-224`. They are private today. | generated |
| the reader's reference | `packages/moveby/README.md` | generated (included as it is) |
| the codes of the build | the places that throw in `packages/moveby-build/src/` | written |
| the built-ins and the rules of the language | `@i7r.tech/moveby-lang`, pinned at `0.21.0-ywc` | written |
| what the engine does with a card, a light and a road | the engine's source and its tests | written |
| the Vite recipe | `apps/site/samples/app/` | written |

### The request against the source

**Thirteen corrections.** The full text uses the right-hand column.

| The request says | The source says | Where |
|---|---|---|
| A `WHEN` arms only when its condition turns true. A canvas that mounts past the edge never arms it. | A `WHEN` is on at the first frame whose condition holds. `delta` is 0 on that frame and counts from it. | `packages/engine-binding/tests/scene-draw.test.mts:394-404`; `apps/site/tests/samples.test.mts:93-94` |
| Quads sort by their nearest corner's z. | The key is the camera depth of the card's foot. The sort is stable and descending. | `layers/scenery.rs:156`, `:188`; `layers/text.rs:195`, `:225` |
| A card is dropped whole if any corner is nearer than 0.25 m. | True for an image. A label drops only the glyph quad that dips inside. | `layers/scenery.rs:490-492`; `layers/text.rs:388-390` |
| `-x^2` is `-(x^2)` = 9. | `-x^2` is `(-x)^2` = 9. `-(x^2)` is −9. | `moveby-lang.langium:179-188` of the pinned compiler |
| A 6 m card 30 m ahead is a few pixels tall. | It is 19.3 px tall on a canvas 720 px high. That is 0.054 of the view's height. | `base/consts.rs:146-149`; `camera.rs:143-145` |
| `origin_x` is foot-referenced. The pivot never moves the card. To centre B on A: `foot_b = foot_a + (origin_y_a − half_b)·scale_a`. | `origin_x` reads the unrotated width (0 left, 1 right). A rotated card turns about the pivot. The formula holds only when A is 1 m high and B has A's scale. For two unrotated cards: `foot_b.y = foot_a.y + origin_y_a·h_a·s_a − h_b·s_b / 2`. | `layers/scenery.rs:176-177`, `:457-464` |
| A halo is `glow × 0.268 × h / (2 × d)` pixels tall. | That number is the halo's **radius** in pixels. `d` is the camera depth. The halo adds to the picture. | `layers/light.rs:259-264`; `packages/engine-binding/src/passes/glow.ts:73` |
| `pixel = surface × (ambient + Σ colour·reach²)`. | The term is `colour·reach²·edge²`. `edge` is 1 for a lamp. | `packages/engine-binding/src/shaders/light.glsl:63-69` |
| `SCENE_COMPILE` is a code of `ERROR_MESSAGES`. | It is a code of the build's diagnostics. `ERROR_MESSAGES` holds the codes of the load and the draw. | `packages/moveby-build/src/diagnostics.ts:5-9` |
| Every fault is a `MovebyError`. | An engine fault is a plain `Error`. Its message is the code. | `packages/engine-binding/src/errors.ts:14-15` |
| The build writes whole or not at all. | The build writes each file alone, through a temporary file and a rename. After a fault nothing is written. | `packages/moveby-build/src/shell.ts:276-282` |
| `setAssetImage` needs a cell with no `atlas.json` entry. | No code reads `atlas.json` at run time. A cell with no entry is transparent. The packer starts from an empty sheet. | `packages/moveby-build/src/pack.ts:46`; `README.md:173` |
| `decision 34`, `75` and `115` resolve in `docs/decisions.md`. | That file holds three notes with no numbers. The numbered list is the private design log of another repository. | `packages/moveby/docs/decisions.md` |

**The rest holds.** Phase 2 uses these claims as the request states them:

- The language: twelve built-ins and no other (`compile.ts:325-338` of the pinned compiler); operators and comparisons; the five curve names; `let`; `move`, `with` and `import`; the property lists of the three kinds; the eight `out field` names. The library's `checkScene` enforces the kinds, the properties, `position` and the `out field` names. The compiler alone does not (`packages/engine-binding/src/scene-module.ts:288-290`, `:375-431`).
- The framework: one context with `alpha: false`; the canvas takes its CSS size at each draw; `createScene` ignores `devicePixelRatio`; there is no `dispose` (`packages/engine-binding/src/scene.ts:403-406`, `:501-502`). `createScene` checks the layer list at run time only (`:172-184`). The entry has 26 exports.
- The command: its usage line (`packages/moveby-build/src/command.ts:18`) and its exit codes 0, 1 and 2.
- Light: the ambient is 1 when the scene leaves it out (`layers/light.rs:139-141`); the beam is full to 0.8 of its cone (`light.rs:33`, `:86-91`); the nearest lights take the slots and every halo draws; `lighting()` is listed if and only if the scene writes a light value (`scene.ts:172-184`).
- The world: metres and radians; the camera sits aside of and above the road (`camera.rs:52-74`); the road's height is one quadratic per segment with secant end slopes (`route/polyline.rs:241`); the packer fits each image at the bottom centre of its cell (`packages/moveby-build/src/pack.ts:24`); the page's `viewDistance` wins (`packages/wasm-engine/src/engine.rs:667-668`).

### Why it is not enough

```
  WRITTEN BY HAND (in git)                 GENERATED AT EACH BUILD (not in git)
  ─────────────────────────                ─────────────────────────────────────
  llms/index.md  ……………… the prose ─┐
  llms/full/*.md  ………… the prose ──┤   scripts/llms.ts
  dist/*.d.ts  ………………… the API ───┤   reads package.json for the version,
  ERROR_MESSAGES  ……… the codes ───┼─► replaces each directive,
  the lists of scene-module.ts  the ─┤   writes  docs/llms.txt       (the index)
  README.md  …………………… the README ┘          docs/llms-full.txt   (the full text)
                                                       │
                                            npm pack  │  (on a release: after the tag)
                                                       ▼
                                            the tarball ──► npm ──► apps/site/node_modules/@i7r.tech/moveby/docs/
                                                                                       │
  apps/site: scripts/build-samples.mts copies both files ◄────────────────────────────┘
                       │
                       ▼
  static/llms.txt, static/llms-full.txt ── vite build ──► build/ ──► https://moveby.i7r.tech/llms.txt
```

An agent with a browser can read the site. An agent without one cannot. An agent inside `node_modules/@i7r.tech/moveby/` finds the README and three design notes. It finds no account of the language, of the cards or of the page's loop. So each consumer writes its own. The request says that its own copy went out of date on the day it was written.

---

## Decision

The package build generates two agent files from markdown sources in the package and from its own build output. The site copies both files from the installed package, so one build serves both homes with the same bytes and the same version line. A machine writes each list that has a source in the repository. A person writes the prose. The full text states a fact of the engine or the language only when a test or a sample reproduces it.

### The choices this plan makes itself

Each choice names the option that lost and its cost.

| # | Choice | The option that lost | The cost of the choice |
|---|---|---|---|
| 1 | The sources live in the package. | Generate from the site's pages. | The package copy would lag one release, because the site installs what npm has (decisions 107, 112). So that option gives no package copy. |
| 2 | The build writes the agent files. Git does not hold them. | Commit the files and check in CI that a build reproduces them. | A committed file would name `0.0.0-dev`. The tag is the only version (lib-ci, Decision 3). A reader of the repository reads the sources. |
| 3 | The API block is the shipped `.d.ts`, as it is. | A reader that prints only the entry's exports. | That reader would be a twin of `apps/site/src/lib/server/api.ts`. The block also shows declarations that the entry does not export (16 896 B today). |
| 4 | One build serves both homes. The site copies. | A second generator in the site, fed by `nav.ts`. | The index's addresses are written in the package. A site test maps each to a page. |
| 5 | The seven lists of `scene-module.ts` become module exports. | A copy of the lists in the prose. | Seven `export` keywords in the `caller` surface. The entry keeps its 26 exports. |
| 6 | The full text cites no decision number. | Ship the numbered rows that the request names. | The request's test 9 is not met. The numbered list is private, and it lives in another repository. |
| 7 | The full text includes the README as it is. | Rewrite the README's sections for agents. | About 8 kB more in the file. The README speaks to a person. |
| 8 | The prose states only what a test or a sample reproduces. | State what the request measured. | Two of its measured findings were wrong (Status). A fact with no test gets one in Phase 2. |
| 9 | No workflow file changes. | A new step in `publish.yml`. | The proof is a test inside `bun run test`. The workflow already runs that gate after the tag and before the publish. |
| 10 | The site's half lands with the pin, in one commit, after a release. | Land the site's half first. | The site's build stops on the installed `0.21.5`, which has no agent files. |

---

## Architecture / Design

| Option | Verdict | Why |
|---|---|---|
| **A. The package generates. The site copies.** | **chosen** | One home for the bytes. The stamp is the tag, because the build runs after it (`publish.yml:60-70`, `:143-144`). The dependency direction permits it: the site already reads the installed package. |
| B. The site converts its built pages to markdown. The package ships a pointer. | lost | The pages carry live canvases, figures and components. The conversion would be lossy. The package would have no full text, or one release late. |
| C. One content module renders the site's pages and the agent files. | lost | It rewrites the pages that Tiger shaped (decisions 104–114). That is a plan of its own. The wall is in Non-goals. |
| D. A person writes both files and commits them. A script stamps them. | lost | A script generates only the stamp. The tables drift. That is the fault the request reports. |

**The shape of the two files.**

```
llms.txt                              llms-full.txt
# moveby                             # moveby — the full text for agents
> <description of package.json>      These pages document `@i7r.tech/moveby` <version>.
These pages document … <version>.    <description of package.json>
## Learn                             ## Build and draw
- [Scenes in moveby-lang](…/language/): …   ## The language            {{kinds}}
## Reference                         ## Constructing a scene
- [The JavaScript API](…/reference/api/): … ## The TypeScript framework  {{declarations}}
## Guides                            ## Errors                  {{errors}}
- [moveby in a Vite app](…/vite/): … ## Not in the library
## For agents                        ## The README               {{readme}}
- [The full text](…/llms-full.txt): everything in one file
```

**What a release proves, and what it cannot prove.** On a release, the build writes the files after the tag. So the version line cannot be old. The blocks come from their sources at each build. So a new export, code or property cannot be missing. A sentence of the prose can go stale when a behaviour changes and no list changes. No test can prove a sentence. The reviewer reads the sources when a change touches a fact that the text states.

---

## Implementation Plan

The work runs on a branch `rfc/llms-txt` off `main`. Phases 1–3 merge before a release. Phase 4 follows the release.

### Phase 1 — the package build writes the two files

Writes: `packaging`, `caller`.

0. Record the base at `17164b5` before the first edit. `bun run test` and `test:wasm` give their counts. `dist/index.d.ts` has the hash `852036ed…` (the local build of 2026-12-07). Record the hash of `dist/index.js` and the members of the tarball (26 at the last report).
1. In `packages/engine-binding/src/scene-module.ts`, add `export` to seven lists: `IMAGE_PROPERTIES`, `LABEL_PROPERTIES`, `LAMP_PROPERTIES`, `AIM_PROPERTIES`, `CAMERA_FIELDS`, `AMBIENT_FIELDS`, `SKY_FIELDS`. The entry `scene.ts` does not re-export them.
2. Add `packages/moveby/llms/`: `index.md`, and `full/01-build-and-draw.md` to `full/07-readme.md`. `index.md` lists the pages of `apps/site/src/lib/nav.ts`, with one note for each, and the full text. In this phase each file of `full/` holds its heading and its directive only.
3. Add `packages/moveby/scripts/llms.ts`:
   - `renderIndex()` reads `llms/index.md`. It replaces `{{description}}` and `{{version}}`.
   - `renderFull()` joins the files of `llms/full/` in name order under one title and the version line. It replaces each directive and drops HTML comments.
   - An unknown directive throws.
   - `writeLlms()` writes `docs/llms.txt` and `docs/llms-full.txt`.
4. `scripts/build.ts` calls `writeLlms()` as its last step.
5. The root `.gitignore` gains the two outputs.
6. Add `packages/moveby/tests/llms.test.mts`.
7. `tests/comments.test.mts`: `TEXT_SUFFIXES` gains `.txt`.

| Directive | Its source | What the block holds |
|---|---|---|
| `{{description}}`, `{{version}}` | `package.json` | the description; the version line |
| `{{kinds}}` | the seven lists of `scene-module.ts` | each kind with its properties; which properties come together; the eight `out field` names |
| `{{declarations}}` | every `.d.ts` of `dist/` | the declarations as the package ships them, with their doc comments |
| `{{errors}}` | `ERROR_MESSAGES` of `@repo/engine-binding/scene` | a table of code and message |
| `{{readme}}` | `README.md` | the README after its title |

8. **Test gate (objective):** `bun run --cwd packages/moveby build`, then `bun test packages/moveby/tests/llms.test.mts` passes: `the two files on disk equal a fresh generation`, `both files name the version of package.json`, `the declarations block is the shipped .d.ts, file for file`, `the error table holds every code of ERROR_MESSAGES and no other`, `the kinds block holds the lists of scene-module.ts`, `the README block is the README`, `no directive is left unresolved`, `the index has the shape of the convention`. `dist/index.d.ts` and `dist/index.js` are byte-identical to the base. `dist/scene-module.d.ts` gains exactly seven exported declarations. `bun run test` has no failure beyond the base. `bun run check-types` reports 0 errors.
9. **Comprehension gate (subjective):** a developer edits `docs/llms-full.txt` by hand after the build, then runs `bun test packages/moveby/tests/llms.test.mts`. Which test turns red? What happens to the edit on the next build?

### Phase 2 — the prose, sentence by sentence

Writes: `packaging`, and three test files: two Rust test files and one binding test file.

1. Write the six prose files of `llms/full/` from the drafts of the request. Apply the thirteen corrections. State the nine facts:
   - the record pins the foot of a card, and the pivot rule;
   - cards sort by the camera depth of their foot;
   - the near-plane cull drops a whole image, and a single glyph of a label;
   - there is no back-face culling;
   - the rotation is roll, then pitch, then yaw, and the record's yaw is negated;
   - the road's height is one smoothed quadratic per segment, not the raw rise;
   - the packer keeps the aspect of an image, at the bottom centre of its cell;
   - the view is 150° high, with its pixel cost;
   - `createScene` sizes the canvas to its CSS size, ignores `devicePixelRatio`, and has no `dispose`.
   
   Each sentence that states a behaviour of the engine or the language carries an HTML comment with the test or the sample that reproduces it. The comment is for the reviewer. Nothing checks it.
2. Add a test where none pins a fact today:
   - `packages/wasm-engine/tests/text_test.rs`: `a_label_drops_the_glyph_inside_the_near_plane_and_keeps_the_others`.
   - `packages/wasm-engine/tests/scenery_test.rs`: `the_card_turns_roll_then_pitch_then_yaw`.
   - `packages/engine-binding/tests/scene-gl.test.mts`: `no_pass_enables_back_face_culling`.
3. Add two tests to `tests/llms.test.mts`:
   - `the built-ins the text lists are the compiler's table`. It reads the `BUILTINS` object of the pinned `@i7r.tech/moveby-lang`.
   - `the text names no decision number`.
4. **The acceptance run.** This is evidence for the review, not a gate. A fresh agent gets only `docs/llms-full.txt`. It has no repository and no site. It does the tasks of the request, with tasks 2, 3 and 4 corrected as in Context. `moveby build` and `tsc` judge the files it writes. Its answers and the two results go to `.claude/research/llms-acceptance-<date>.md`.
5. **Test gate (objective):** `bun test packages/moveby/tests/llms.test.mts` passes, with the two new tests. `cargo test --test text_test a_label_drops_the_glyph_inside_the_near_plane_and_keeps_the_others` and `cargo test --test scenery_test the_card_turns_roll_then_pitch_then_yaw` pass in the three flavors. `bun test packages/engine-binding/tests/scene-gl.test.mts` passes with `no_pass_enables_back_face_culling`. Both goldens are unblessed. `bun run test` has no failure beyond the base.
6. **Comprehension gate (subjective):** the compiler adds a thirteenth built-in, `tan`. Which test of this phase turns red? Where does that test read the truth? What changes in `llms/02-language.md`?

### Phase 3 — the tarball carries both files, stamped

Writes: `packaging`.

1. `tests/pack.test.mts` gains `the agent files ship, and each names the version of the tarball`. The expected version is the tarball's own `package.json`.
2. `scripts/smoke.mts`: after `npmInstall` in the Vite project, read `node_modules/@i7r.tech/moveby/docs/llms-full.txt` and its `package.json`. The file must hold that version. Print `llms: ok`.
3. `README.md` gains one sentence under its title. It names the two files and their address on the site.
4. `CLAUDE.md` §10: two clauses in the path table. The `packages/moveby/` row names the agent files. The `apps/site/` row says that the site copies them.
5. **Test gate (objective):** `bun test packages/moveby/tests/pack.test.mts` passes with the new test. `bun run packages/moveby/scripts/smoke.mts` prints `llms: ok` beside its four lines. The tarball has 28 members. The report step of `publish.yml` needs no change. A dry run of the workflow (`workflow_dispatch`) is green. It takes about 4 minutes on the macOS runner (the board's row `lib-ci` records 3 m 22 s and 3 m 35 s).
6. **Comprehension gate (subjective):** a release is cut as `0.21.6`. Which step of `publish.yml` writes that number into `package.json`? Which test would fail if `docs/llms-full.txt` still said `0.0.0-dev`? Why can that not happen in the workflow?

### Phase 4 — the site serves both files

Writes: `site`. It starts after a release that carries the files.

1. Add `apps/site/scripts/llms.mts`. `publishLlms()` copies the two files from the installed package into `static/`. A missing file throws. The message names the file and says that the pin must move.
2. `scripts/build-samples.mts` calls `publishLlms()` after the samples.
3. `apps/site/.gitignore` gains `static/llms.txt` and `static/llms-full.txt`.
4. Move the pin and `bun.lock` to the release. They go in one commit with the steps above (the site-radians precedent).
5. Add `apps/site/tests/llms.test.mts`.
6. **Test gate (objective):** `bun run --cwd apps/site build` exits 0. `bun run --cwd apps/site test` has no failure beyond the base. `bun test tests/llms.test.mts` passes: `the built site holds both files, byte for byte as the installed package ships them`, `both files name the version that the pages document`, `every address of the index is a page or a file of the built site`, `the index has the shape of the convention`. `bun run --cwd apps/site check-types` reports 0 errors. `bun run --cwd apps/site check` runs once, at the end.
7. **Comprehension gate (subjective):** the pin is still `0.21.5`. A developer runs `bun run --cwd apps/site build`. What does the command print? Does `vite build` run?

---

## Requirements

### Functional

- [x] `bun run --cwd packages/moveby build` writes `docs/llms.txt` and `docs/llms-full.txt`.
- [x] Each file holds the line `These pages document \`@i7r.tech/moveby\` <version>.` The version is the version of `package.json`.
- [x] The npm tarball holds both files under `docs/`.
- [ ] `https://moveby.i7r.tech/llms.txt` and `https://moveby.i7r.tech/llms-full.txt` answer 200. Each equals the file of the installed package, byte for byte. *(Phase 4 — waits for the release.)*
- [x] The index follows the convention: an H1, a summary blockquote, H2 sections, and lists in the form `[name](url): notes`. Each address is a page of the site or the full text.
- [x] Each block equals its source (the table in Phase 1).
- [x] The full text covers the three levels of the request: authoring a scene, constructing a scene, and the TypeScript framework. It uses the thirteen corrections.
- [x] The full text states the nine facts that Phase 2 lists.
- [x] The full text states a behaviour of the engine or the language only when a test or a sample reproduces it.
- [x] The full text has no decision number, no person's name and no `.claude/` path. *(The prose; the quoted declarations keep the shipped comments — see Status, departure 2.)*
- [x] On a release, `bun run test` fails when an agent file does not name the version of the tarball. The workflow runs that gate before the smoke and the publish.
- [ ] The site's build stops with a message when the installed package has no agent files. *(Phase 4 — waits for the release.)*

### Non-functional

- [x] The prose of the sources uses short sentences in the active voice. Each word has one meaning.
- [x] No engine code changes. Rust changes are tests only.
- [x] `dist/index.d.ts` is byte-identical to the base. The entry keeps its 26 exports.
- [x] Git holds the sources and not the agent files.
- [x] No workflow file changes.

---

## Non-goals

- **Markdown versions of the site's pages.** The convention proposes them. The site has none, and the pages are not markdown. The index links to the HTML pages and to the full text.
- **A link relation to the index** (`rel="describedby"`), and a visible link on the pages. The request does not ask for them.
- **One content source for the site's pages and the agent files** (option C). It rewrites the pages that decisions 104–114 shaped. It needs a plan of its own.
- **The compiler's guide as the language section.** The pinned `@i7r.tech/moveby-lang` ships its guide (41 kB). The guide teaches the bare language. Its examples use `out field` names and kinds that `moveby build` refuses.
- **The numbered decision list in the package.** It is private, and it lives in another repository.
- **An `llms.txt` for `@i7r.tech/moveby-lang`.** That package belongs to `~/works/ride`.
- **A change to a page's prose.** The request found gaps in the pages. They need a site row of their own.
- **Publishing a release.** That is Tiger's act.
- **The answer to the request.** Tiger writes it.

---

## Open Questions

*None.* Tiger answered the one question on 2026-12-07: state all nine facts (OQ1, option a). The answer lives in Phase 2 and in Requirements. The cost stands: nine promises, and a row that changes one of them edits the sources in the same change.

---

## Constraints

- **The site installs the npm copy** and is outside the root workspace (decisions 107, 112). `apps/site/tests/published.test.mts` pins it. So the site copies the files. It does not generate them from the workspace.
- **The tag is the only version** (lib-ci, Decision 3). The repository holds `0.0.0-dev`. `.github/workflows/publish.yml:60-70` writes the tag before the package build (`:143-144`). So the agent files are outputs of the build.
- **The convention.** llmstxt.org, "The /llms.txt file, v2.1", section "Format".
- **Decision 7.** The packed files hold no `.claude/` path and no person's name. `packages/moveby/tests/comments.test.mts` scans them. The scan must cover `.txt`.
- **The JS surface.** `CLAUDE.md` §10. `dist/index.d.ts` must not change.
- **No golden is blessed** (`CLAUDE.md` §10). The tests of Phase 2 add none.
- **One Chrome check at the end**, not one for each phase (`feedback_site_chrome_check_once_at_end`).
- **The pin, `bun.lock` and the site's code go in one commit** (the site-radians row).
- **Record the base first** (`CLAUDE.md` §10).
- **No commit, no push and no publish without Tiger's word.**
- **The park.** The row starts on Tiger's executive order. It overrides the clearance rule for `packaging`, `caller` and `site`.
- **A comprehension question tests tracing.** It asks what a line does. It is not a yes-or-no question (`feedback_t5_comprehension_no_complex_math`).

---

## References

| Topic | File / URL |
|-------|-----------|
| The convention of the index (Tier 1) | llmstxt.org, "The /llms.txt file, v2.1" (Jeremy Howard, 2024-09-03), sections "Proposal" and "Format": https://llmstxt.org/ |
| The request and its two drafts | The letter of the YWC21 gacha project, 2026-12-07. It is not in this repository. |
| The site: version line, readers, tests (Tier 3) | `apps/site/src/routes/+layout.svelte:8`, `:113`; `apps/site/src/lib/server/api.ts`; `apps/site/tests/{published,links,meta}.test.mts`; `apps/site/scripts/build-samples.mts`; `apps/site/svelte.config.js` |
| The package: manifest, build, pack, smoke (Tier 3) | `packages/moveby/package.json`; `packages/moveby/scripts/{build.ts,smoke.mts}`; `packages/moveby/tests/{pack,comments}.test.mts`; `packages/moveby/docs/decisions.md` |
| The release workflow (Tier 3) | `.github/workflows/publish.yml`; `.claude/tasks/lib-ci.md` (Decision 3) |
| The decisions this plan stands on | `~/works/interactive-resume/docs/engine-library/10-decisions.md`: 7, 107, 112 |
| The tests that pin the corrected facts (Tier 3) | `packages/engine-binding/tests/scene-draw.test.mts:394-404`; `packages/wasm-engine/tests/scenery_test.rs:611`; `packages/wasm-engine/tests/placed_test.rs:266`, `:452`, `:632`; `packages/wasm-engine/tests/polyline_test.rs:630` |
| The language (Tier 3) | `@i7r.tech/moveby-lang` `0.21.0-ywc`, `packages/moveby-build/package.json:19`: `src/compile.ts:325-338`; `src/moveby-lang.langium:179-188`. The guide: `~/works/ride/guide/` |
| The engine cards that the prose restates | `.claude/ENGINE_FOUNDATIONS.md` §2, §13, §15, §17. This plan writes no engine sector, so no card's RFC hook binds it. |
| The precedent: the site's half waits for a release | `.claude/tasks/_library-extraction.md`, rows `site-radians` and `site-lighting` |
