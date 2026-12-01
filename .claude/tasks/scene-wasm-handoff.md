# Task: scene-wasm-handoff — load a moveby-lang scene module, check it, and draw its values each frame

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

## Status — latest (2026-12-02)

**Implemented. All five phases passed their test gates.** Tiger ordered every phase built without a T5
stop (the board, §4). Each phase advanced on its test gate alone. Its comprehension question is in the
debt `D` on the board (D31–D35). Review (T8) waits for Tiger.

**Base record.** `a4f1360` is `main`: 466 Rust tests (233 × 2 flavors), 48 `test:wasm`, 39 binding,
`.d.ts` digests `2ebc7858…` (full) and `89bf1dd6…` (lean), `.wasm` 216 375 bytes (full) and 170 081
(lean) from `build:stable`.

| Phase | Gate | Result |
|-------|------|--------|
| 1 | `bun test packages/engine-binding/tests/scene-module.test.mts`; `bun run check-types` | 38 pass; `check-types` green; the whole binding suite 77; no Rust change |
| 2 | `cargo test` × 2; `test:wasm`; `baseline_test` no bless; `cargo clippy`; both `.d.ts` | 474 Rust (237 × 2, +4); wasm 48; clippy 0 in four forms; goldens unblessed; `.d.ts` identical to the base; `.wasm` 217 209 (+834) and 171 341 (+1 260) |
| 3 | `cargo test` × 2; `baseline_test` no bless; clippy; both `.d.ts` | 486 Rust (243 × 2, +6); wasm 54 (+3 × 2); clippy 0 in four forms; goldens unblessed; `.d.ts` = exactly `class Rows` and `static from_config_bytes_with_rows(bytes, rows)`; `.wasm` 219 949 and 174 360 |
| 4 | `bun run test`; `baseline_test` no bless | 490 Rust (245 × 2, +1) and 113 binding (+34), one command; wasm 58 (+2 × 2); clippy 0 in four forms; `tsc` and `check-types` green; goldens unblessed; `.d.ts` = phase 3's surface and `static first_asset_outside_grid(bytes, rows): number`; `.wasm` 220 657 and 175 080 |
| 5 | `bun test packages/engine-binding/tests/scene-load.test.mts`; the research file | 5 pass; `bun run test` 492 Rust (246 × 2, +1) and 121 binding (+8); wasm 58; clippy `-D warnings` exit 0 in four forms; `tsc -p packages/engine-binding` green (`check-types` cannot build here: no nightly toolchain); goldens unblessed; `.d.ts` identical to phase 4's (both flavors, built from `HEAD` beside); `.wasm` 220 697 and 175 120; `.claude/research/scene-draw-browser-2026-12-02.md` has the rows Chrome 1×, Chrome 4× and Safari 1× |

**Where the build differs from the plan.**

- **Phase 5: an engine fix in `scenery`. Before it, a scene's images never drew.**
  `SceneryLayer::new` sized the store from the road-frame objects only. A scene's track has none, so
  the store was 0 bytes, and the binding built no scenery pass. The first measurement showed it: the
  guide scene drew its label and not its image. The store now counts the placed objects too
  (`layers/scenery.rs`). The test `the_store_counts_placed_objects` was red first (0 bytes, not 80).
  Two binding tests prove that a guide frame and a corpus frame each draw the scenery program once.
  Phase 4's allocation test had passed with no scenery pass. It now expects a scenery draw inside its
  thousand frames, and it passes. The goldens and both `.d.ts` files did not change.
- **Phase 5: the measurement reports more than the median and the p95.** A page that is not
  cross-origin isolated gets a coarse clock: 100 µs in Chrome and 1 ms in Safari. Every frame here is
  shorter than that. The harness now sends COOP and COEP, and the clock steps by 5 µs in Chrome and
  20 µs in Safari. The page also reports the clock step, the mean over the whole run, and the share of
  frames that read one step. A median of one step or less is below the clock's resolution. The
  research file uses the mean there. The timing itself is decision 71's: `performance.now()` around
  `scene.draw`.
- **Phase 5: the corpus camera holds at the end of the page's road.** The road is one segment of 222 m,
  as step 1 says. The corpus objects stand along 2 km. About 16 objects are in view at each frame, and
  every frame gathers all 193 object records and 82 label records. The research file states it.
- **Phase 5: the deepest chain is 5 175 calls.** The fixture script finds the deepest chain that
  `toWasm` accepts. Bun (JavaScriptCore) and Safari load and draw it with no trap.

- **Phase 3: `Rows` has its own file, `rows.rs`.** The plan names no file. The repository keeps one
  file per type with its whole `impl`, and `engine.rs` holds the one `Engine` façade.
- **Phase 3: the export is `Engine.from_config_bytes_with_rows(bytes, rows)`.** It takes the bytes
  that `from_config_bytes` takes, so it keeps that name's word for them.
- **Phase 3: the `SCENE_TRACK` rule is a pure function, `EngineConfig::fit_scene_rows`**
  (`contract.rs`), with a plain Rust error of three cases. So each case is tested natively, to its
  reason; the wasm test pins the code at the seam. `Engine::from_config(config, rows)` is the
  function both the export and the tests call.
- **Phase 3: a version-2 track is refused even for empty rows.** "A track that declares placed rows"
  reads as a track with a version-2 SCENERY section (an asset table or placed entries) or a version-2
  TEXT section. `from_config_bytes` does not change: a page with no scene still loads such a track.
- **Phase 4: `loadTrack` returns a `Track`; `createScene` takes it.** `Track` holds the engine (public,
  for a page with its own passes) and the module. `createScene(canvas, track, layers)` gives a scene
  whose `draw(dynamic)` runs `Track.draw`, then the passes, and whose `reset()` calls `$reset`. Over an
  engine alone, `draw()` takes nothing and `reset()` does nothing: a type-level fact (`Scene<Dynamic>`
  with `never`), and `SCENE_NO_TRACK` at run time for JavaScript.
- **Phase 4: one engine export outside the plan's list, `Engine.first_asset_outside_grid(bytes, rows)`.**
  Decision 5 wants `SCENE_ASSET` to name the asset whose cell leaves the track's grid. The engine's own
  O12 sends a code that names nothing, and the binding cannot read the grid (a TypeScript twin of the
  codec is what decision 44 rejected). The query answers with an index; the rule stays in one home,
  `SceneryAsset::block_fits_grid`, which O12 reads too. **A defect in it, found in self-review and
  fixed:** the query runs before O1, and a track whose atlas count is 0 (which the wire carries) made
  it divide by zero. Now a degenerate grid fits nothing, the query names no asset for it, and the
  construction refuses the track with O1's own code.
- **Phase 4: two more host-contract checks in `loadTrack`.** A host table that reads, in a module
  without the four exports, is `SCENE_HOST`. So is a table whose `out[]` lies outside the module's
  memory or off a word boundary. Both were a raw `TypeError` or `RangeError`.
- **Phase 4: `SCENE_VALUE` has one home now.** It left the scenery and the text tables
  (`SCENE_MODULE_ERRORS`), as the error test's own comment said it should.
- **Phase 4: an asset's size is read once.** `loadTrack` copies each record's width and height, and
  the frame writes them into the staging block. No frame reads the page's record (decision 11). So the
  asset-binding research's "mutable between frames" does not hold: an author animates a size with the
  object's `scale`.
- **Phase 4: bun could not load the real engine.** The engine is built for bundlers; its entry imports
  the module's exports by name, and bun's runtime gives a `.wasm` one default export. No bun test had
  loaded it before. `packages/engine-binding/tests/wasm-exports.ts` is a preload plugin that
  instantiates the module with its glue and hands out its exports by name, as a page's bundler does.
  `bunfig.toml` preloads it under `[test]`. `bun test` needs `build:stable` once for the scene tests.
- **Phase 4: the type test runs `tsc`.** It writes a `track.d.ts` from a fixture and a page beside it,
  and fails on an unused `@ts-expect-error`. A trailing marker in `tsc` 5.9 suppresses the line after
  it, so each marker sits on its own line.
- **Phase 4: `$fill` has a listed arity up to eight dynamic inputs.** A scene with more takes
  `Reflect.apply`. The corpus's scenes have two.
- **The fixtures are 18.** Four scenes joined in phase 4: `nested-inputs` (a dynamic group and a using
  group), `faults` (one input steers `0 / 0`, `scale` −1, `origin_x` 1.5 and `color_r` −0.5),
  `nan-camera`, and `no-camera`. The script's guard is scoped to `src/`: the language's checkout had
  a memory file modified while this ran, and a note compiles no scene.
- **`scene-module.ts` is 774 lines, in three sections.** The plan names one file. A split (the reader,
  the check, the page's side) is a placement decision for Tiger.

- **Phase 2: three files outside the plan's list changed shape.** `tests/value_entry_wasm_test.rs`
  builds a `PlacedObject` and a 7-value record (it came after the plan's line numbers). The binding's
  message for `SCENERY_PLACED` still named a rotation origin, and `SCENE_VALUE`'s text did not know a
  share outside 0 to 1. Both are true now (`passes/scenery.ts`, `passes/text.ts`).
- **Phase 2: the wire round-trip tests pin the format's bytes.** The two version-2 tests now end with
  the placed part's exact bytes (the default pivot `7f 00`, white `ff ff ff`), and decode a blob whose
  pivot or colour bytes differ: the rows do not change.

- **The fixture script loads the language's source, not its built `out/src/`.** ride's `out/` (18:43) was
  older than its `src/` (20:17), so the plan's own guard stopped the script, and the two constraints
  forbid the remedy (write nothing in ride; never run the language's build). The script
  (`packages/engine-binding/scripts/rebuild-scene-fixtures.ts`) imports `~/works/ride/src/index.ts`
  through bun's loader. It writes nothing in ride (its status is the same before and after a run). The
  guard becomes stronger: the fixtures come from the commit's source itself. The script stops when the
  checkout has a modified tracked file, in place of the `out/`-older-than-`src/` stop.
- **`checkScene` returns the gather plan.** The plan named `checkScene(hostTable)` and "the gather
  plan". One function does both: the check is pure and returns a `GatherPlan` (the map, the assets, the
  objects and the labels in `out[]` order). A fault throws the code.
- **One code for a structural fault.** A host table whose objects do not cover `out[]` in ascending,
  disjoint ranges is `SCENE_HOST`. The language's writer never makes one. A page can load any bytes, so
  the check is there before a wrong index is.
- **The fixtures hold a labels-only scene.** "A second call name that sorts first" cannot be a legal
  scene now (decision 70 refuses every other call name). The `labels-only` fixture moves an `id` the
  legal way: with no `image`, `text` is id 0. The `unknown-kind` fixture is the fault.

**Comprehension debt.**

- **D31 (Phase 1).** In `checkScene`, the scene `moved` binds `a.board` to `image(look)`, and the root
  passes `with { look = moveby.asset.tree }`. The host table gives that argument `{ kind: 'using', slot: 1 }`
  with `dynamic = ['position']`. Which two comparisons in `sceneImage` accept slot 1 — and what code
  does slot 3 (`anchor`, a leaf of no asset) get, and slot 20 (a word that `with` computed)?
- **D32 (Phase 2).** One engine, one asset, one placed card. A frame's block holds `scale` = −1 at slot
  10 and `origin_x` = 1.5 at slot 11. Which number does `commit_value_block` return, what do slots 10
  and 11 of `values` hold afterwards, and which line in `adopt_value_block` makes that so?
- **D33 (Phase 3).** A track holds a SCENERY section with the atlas grid and no placed part, and no
  TEXT section. The page fills `rows.asset(1, 1, 1)`, `rows.image(0)` and `rows.text("A")`, then calls
  `from_config_bytes_with_rows`. Which `SceneTrackError` does `fit_scene_rows` return, how many of its
  three checks ran before that — and does the track's SCENERY section hold the asset afterwards?
- **D34 (Phase 4).** The guide scene, a good frame. `Track.draw` writes 20 of the 22 staging slots from
  `out[]`. Which two does no leaf feed, and where does each get the value it commits? Then, if
  `tree_1.scale` came back NaN: which line of `draw` throws, and what does `engine.position()` read
  afterwards?
- **D35 (Phase 5).** The corpus scene: 193 placed objects and no road-frame object. What did
  `max_scenery_draw_bytes()` return before Phase 5 and after it, and which line computes it? Which `if`
  in `SceneryPass` decided whether a page drew any image?

---

> **Paths (decision 54).** `packages/` and `.claude/` are this repository's (moveby). The language is
> `~/works/ride` (package `moveby-lang`). The decision list is
> `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Read first — the language's usage guide

Before you implement a phase, read the guide of moveby-lang: `~/works/ride/guide/` (read at ride commit
`0e08146`). It is the formal statement of how to use the language. With the language chapter
(`~/works/ride/docs/02-language.md`) it is authoritative. The front page of the handbook describes an
older language (known issue B3). Where a research file of this repository differs from the guide, the
guide wins. In the guide, "host" means the code that runs a module. Here that is moveby's binding and its
build.

**The language moved after that commit.** `811eb66` (2026-12-01) verifies the bytecode before it runs,
and retires the Rust runtime. It changed `guide/running.md`, `guide/troubleshooting.md`, `README.md`,
`docs/02-language.md`, `src/wasm.ts` and `src/compile.ts`. Read those six at `89a7840`. The other guide
files did not change. The four exports and host table version 2 are still there (`src/wasm.ts:290`,
`:1317`).

| Read, in this order | What it settles | Phases |
|---|---|---|
| `loading-the-module.md`, with "Rules the sample follows" | exports, host table, kind arguments, the browser, stack depth | 1, 4 |
| `frames.md` | `$kind`, `$args`, dotted object names | 1, 4 |
| `delta.md` | rising and falling edges, `reset()` | 4 |
| `many-files.md` | `move … with`, `resolve` | 1 |
| `compiling.md` | `compileSource`, the manifest, `at` | 1 |
| `running.md`, `troubleshooting.md` | `ok: false` and `diagnostic.kind`, errors, known issues B1–B5 | all |
| `installation.md` | Node 22, import by path | 1 |
| `performance.md` | unchanged leaves, the debug build | 5 |

Phases 2 and 3 change the engine only, and need none of them.

---

## Summary

This plan joins moveby-lang to the engine. A scene is a plain moveby-lang program (decision 63). The
language compiles it to one WebAssembly module with four exports (`$memory`, `$init`, `$fill`, `$reset`)
and a host table that names every value. The library loads the module, checks its host table, fills a
`Rows` object from it (decisions 66, 76), and builds the engine. Each frame it calls `$fill`, gathers
`out[]` into the engine's staging block (`lib-value-entry`), commits it, and draws. The pivot of an
object and the colour of a label are values of that block, read each frame (decision 75). This plan
replaces three rows: `scene-grammar`, `scene-handoff-spike` and the external `ride-many-exports`. The
costs: the library depends on the language's module format (host table version 2), it has its own reader
of that format (decision 72), the engine gets a new construction path and one more exported class, and
the value block grows by 2 `f32` per object and 3 `f32` per label.

---

## Context

**What the language gives** (`~/works/ride`; the guide at `0e08146`, the built code of `b5c9525`):

```
  BUILD   scene.moveby (+ the files it imports or moves) ─compileSource─► bytecode + manifest ─toWasm─► scene.wasm

  LOAD    module ─► host table ─► checkScene ─► instantiate ─► $init(using…) ─► read each kind argument
          ─► Rows (asset, image, text) ─► engine = track bytes + Rows ─► gather plan + views
          (no $fill at load)

  FRAME   scene.draw({ position, time }) ─► $fill(position, time) ─► out[] in $memory
          ─gather─► engine.value_view() ─► engine.commit_value_block() (seats the camera) ─► seek(position) ─► passes
```

- A scene declares `dynamic { position, time }` (per frame) and `using { … }` (once, at load). An
  output is `out field <name> = …` or a property of `object <name> = <call>(…) { … }`. `WHEN` and
  `delta` give time-armed values inside the module.
- The host table (`HostTable` in `src/wasm.ts`, version 2) lists the dynamic paths in `$fill` order,
  the using paths in `$init` order, `outOffset`, each leaf path in `out[]` order, and per object its
  `name`, `firstLeaf`, `leafCount` and `kind` (a call name and its arguments).
- A leaf's read-set (the input slots that its code can read) is in the compiler's bytecode
  (`FieldOutput.reads`, `ObjectPropertyLeaf.reads`, `src/compile.ts:105–125`). It is not in the host
  table. So the build can see what a value depends on, and the load cannot.
- **The table's byte layout** is in the comment above `encodeHostTable` (`src/wasm.ts`). The guide says to
  read the table with `decodeHostTable`, and its API index lists `encodeHostTable` as free to change.
  `decodeHostTable` takes a `Uint8Array`, so wrap the custom section first.
- **A kind argument** is a literal, or the number of a memory word. Read the word after `$init`
  (`loading-the-module.md`). `in[]` holds the dynamic inputs, then the using inputs (the header of
  `src/wasm.ts`), so a word in the using range names one using leaf. A decoded argument carries no path:
  checked on 2026-12-01, `move … with { look = moveby.asset.tree }` decodes as
  `{ kind: 'using', slot, path: '' }`. The integration guide's probe B (2026-12-01) reported a path for a
  computed argument. Do not rely on a path.
- **Compile and build results.** `compileSource` does not throw for a mistake in a program. An error's
  `at` can be a name, a `file:line`, empty or absent: "do not parse `at`" (`compiling.md`). A manifest
  output's `at` is `file:line`. `toWasm` returns `{ ok: true, bytes }` or `{ ok: false, diagnostic }`.
  It refuses a call chain that is too deep (`diagnostic.kind` `'depth'`) and a program that breaks a
  rule of the verifier (`'verify'`; `troubleshooting.md` at `89a7840`).
- **The package.** Node 22 or newer. It is not published, and its name does not resolve, so import
  `out/src/` by path. The built package also fails on an expression nested about 50 parentheses deep
  (B1). It has no browser entry: `out/src/wasm.js` is internal and untested in a browser (B5).
- **Time.** A frame with `delta` depends on the frames before it (`delta.md`). A `WHEN` condition that
  is NaN counts as true (`concepts.md`). The library cannot see a NaN inside a scene.
- **The language tree is clean, and its `out/` is old** (2026-12-01). The `retire-runtime` work is
  committed (`811eb66`, `89a7840`). `out/src/wasm.js` is older than `src/wasm.ts` by file time. The
  probes of this plan ran on that older `out/`. The fixture script of Phase 1 stops until the language's
  `out/` is built again.
- `$reset` drops every stored `delta` value (`guide/delta.md`, `reset()`). Checked on 2026-12-01 at
  `b5c9525`, before the verifier: an instance that ran `$init`, `$fill(0, 0)` and `$reset` gave the
  same bits as a fresh instance, over three frame sequences, in a scene with two `delta` blocks. The
  load calls no `$fill`, so the first `scene.draw` is the module's first `$fill` after `$init`
  (the `$fresh` global, `src/wasm.ts:216` at `89a7840`).
- `out[]` is one `f32` per leaf, in source order. It is read-only for the host: it is also the
  module's memo.
- The guide holds the full contract and the load and frame steps:
  `.claude/research/moveby-lang-integration-guide-20261201.md` §4–§9, §11.

**What the engine takes today** (line numbers at `996eed9`). One value block
`[camera 2][asset width, height × A][object x, y, z, yaw, pitch, roll, scale × O][label x, y, z, yaw, height, alpha × L]`
(decision 59). Static rows, fixed at construction: per asset `cell` and `cell_span`
(`layers/scenery/schema.rs:58`); per placed object `asset` and `rotation_origin` (`:70`); per placed
label `text` and `color` (`layers/text/schema.rs:68`). Construction validates them (O12, O13, and the
label colour and glyph rules). The placed emit reads the pivot from the row (`layers/scenery.rs:173`).
The label emit reads the colour from the row (`layers/text.rs:103`, `:348`). Today the rows come from
the track's SCENERY and TEXT version-2 sections through `from_config_bytes` (`engine.rs:181`) and
`from_parts` (`:363`). The JS-object decoder is in the studio flavor only (`lib.rs:62`).

**Why that is not enough (decision 75).** A pivot or a colour that follows `position` or `time` has no
home. It is fixed at construction. So the pivot and the colour join the block. It becomes
`[camera 2][asset width, height × A][object x, y, z, yaw, pitch, roll, scale, origin_x, origin_y × O][label x, y, z, yaw, height, alpha, color_r, color_g, color_b × L]`.
A record is then 9 `f32` for an object and 9 `f32` for a label.

**Why a gather map.** The two orders differ. The module follows the source text. The engine's block has a
fixed order.

**Measured** (guide §11, Node 22, not a browser): the whole resume corpus as one module is 694 KB and
2,697 leaves. `$fill` plus a gather of every leaf takes about 40 µs median per frame. That gather
includes the pivot and the colour leaves. Decision 75 adds no gather to it.

**The reserved track tags.** `lib-tagged-track` reserves tags `6 STATE` and `7 SCENE` for
`scene-grammar`. Neither has content: the host table names the inputs, and the rows come from the module.
The tags stay reserved and unused.

**Foundations.** §6: the seam rule (full size at construction; no allocation per frame). §1/§2: the
values feed the projection unchanged. §14: a time-per-frame claim needs a protocol (Phase 5).

---

## Decision

1. **A scene is a moveby-lang program** (decision 63). The library has no grammar and no lowering.
2. **The kinds** (decision 70). `image(<asset>)` is a placed object. `text("<string>")` is a placed
   label with exactly one string argument. Any other call, argument count or argument type is
   `SCENE_KIND`. Key a kind by its call name, never by its `id`.
3. **The properties** (decisions 39, 67, 74). An `image` has exactly `x, y, z, yaw, pitch, roll, scale,
   origin_x, origin_y`. A `text` has exactly `x, y, z, yaw, height, alpha, color_r, color_g, color_b`.
   Every property is required. A missing or extra property is `SCENE_PROPERTY`. Find an object's leaves
   by `firstLeaf` and `leafCount`.
4. **The out fields** (decisions 68, 69). Every leaf outside every object's range must be exactly
   `camera_x` or `camera_y`. Any other name is `SCENE_NAME`. This includes a field that a moved file
   brings.
5. **The assets** (decisions 65, 77). The library reserves the using group `moveby.asset`. The page
   declares `asset(name, { cell, cols, rows, width, height })`. The library fills each leaf
   `moveby.asset.<name>` with the index of the record of that name. The page gives every other using
   leaf. The record's `cell`, `cols` and `rows` are read once, at construction. No method changes them
   later. To swap a cell, the page declares two assets and two objects, and hides one object with
   `scale = 0`.
   - An `image` argument must be a memory word in the using range that belongs to a leaf of
     `moveby.asset`. Decide by the word's number, never by a path. A pass-through
     (`with { look = moveby.asset.tree }`, `with { moveby }`) resolves to that leaf, so it is legal. A
     computed argument (a word past `in[]`) and a literal are `SCENE_ASSET`. The cost: this uses the
     order of `in[]`, which the guide does not promise.
   - A bound name with no record, two records with one name, and a cell outside the track's grid are
     `SCENE_ASSET`. A record that no scene binds is ignored. A record value that is not finite, or a size
     below 0, is `SCENE_VALUE` (`asset-binding-design-20261129.md` §4).
6. **The rows come from the module** (decisions 66, 76). At load the library calls `$init`, then reads
   each `image` argument and each `text` argument. It calls no `$fill` at load. It fills a `Rows`
   object: `rows.asset(cell, cols, rows)` once per page record, `rows.image(asset)` once per placed
   object in `out[]` order, and `rows.text(text)` once per placed label. It builds the engine from the
   track bytes and the `Rows` object together, at construction. The constructor consumes the `Rows`.
7. **The pivot and the colour are per-frame values** (decision 75). `origin_x`, `origin_y`, `color_r`,
   `color_g` and `color_b` ride the value block each frame, at the end of their record. The engine
   checks them at the frame as it checks `alpha`: a value outside 0 to 1 is `SCENE_VALUE`. No value is
   clamped. The static row of a placed object keeps only `asset`. The static row of a placed label keeps
   only `text`.
8. **The track keeps the atlas grid and the font, and no placed rows.** A track that declares placed
   rows, or that lacks the section that a scene object needs, is `SCENE_TRACK`.
9. **One pure check, `checkScene(hostTable)`,** in the binding, with the binding's own reader of host
   table version 2 (decision 72). `loadTrack` runs it. `moveby build` runs the same function and maps
   each leaf path to `file:line` through the manifest. A wrong version is `SCENE_HOST`. No dynamic
   `position` is `SCENE_POSITION`.
10. **`loadTrack(trackBytes, moduleBytes, { assets, using })` is async.** It uses `WebAssembly.compile`,
    then `instantiate(module, {})`. A missing using value is `SCENE_USING`.
11. **`scene.draw(dynamic)`** reads each dynamic path once, calls `$fill` with a fixed arity (a spread
    allocates; `loading-the-module.md`), gathers into
    `engine.value_view()`, commits, then calls `seek`, then the passes. The gather writes the camera
    values into slots 0 and 1, and the commit seats the camera (decision 62). A slot with no camera value
    keeps the default seat that the engine wrote at construction. A dynamic value that is missing or not
    finite is `SCENE_DYNAMIC`. A bad value from the module, a camera value too, is `SCENE_VALUE`. The
    pivot and the colour go through the same check. A value is checked at the frame only (decision 73).
    No allocation, and no reference to the page's record.
12. **Time starts inside the module** (decision 64). `scene.reset()` calls `$reset`, for a replay from
    the start.
13. **`track.d.ts`** types the dynamic inputs and every using input outside `moveby.asset`. A dotted path
    becomes a nested type. The generator is a pure function here. `moveby build` writes the file.

---

## Architecture / Design

| Option | Cost | Verdict |
|--------|------|---------|
| **Read the language's module and host table (chosen)** | the library depends on host table version 2 | the language owns its grammar, its proofs and its backend |
| A moveby grammar over the language (old `scene-grammar`) | two grammars, a lowering, a precedence test | rejected (decision 63) |
| **Derive the placed rows at load (chosen)** | a new engine construction path; the version-2 placed part is not used | one file is the scene (decision 66) |
| The build writes the rows into the track | two files describe one scene and can drift | rejected (decision 66) |
| **A track with placed rows is refused (chosen)** | an old track with placed rows does not load with a scene | no silent source of rows (Core Principle 3) |
| A track with placed rows is read as if it had none | — | rejected: the rows vanish with no message |
| **Rows at construction (chosen)** | the module loads before the engine | the stores are sized once (`feedback_construction_time_config_over_builder.md`) |
| An install call after construction | a lifecycle state, and stores sized twice | rejected |
| **The names `origin_x`, `origin_y`, `color_r`, `color_g`, `color_b` (chosen, Q42)** | `rotation_origin` is one field in the engine and two properties in a scene | the engine's own words; each name says its property |
| `pivot_x`, `pivot_y`, `red`, `green`, `blue` | a second word for `rotation_origin`; `red` alone does not say colour | rejected (Q42) |
| **Pivot and colour as properties (chosen)** | more leaves per object | named values (decision 67) |
| Pivot on the asset record, colour as arguments | a positional colour | rejected (decision 67) |
| **The pivot and the colour as per-frame values (chosen, Q43)** | the block grows by 2 `f32` per object and 3 `f32` per label; the pivot bound and the colour rule move from construction to the frame | a pivot or a colour that follows an input animates (decision 75) |
| Read the leaves once, and use the value at inputs 0 | a later change is silent | rejected (Q43) |
| `moveby build` rejects a pivot or a colour that reads a dynamic input | the read-set is in the bytecode types, which the language may change; only a built module has the check | rejected (Q43) |
| `scene.draw` compares the leaves each frame and fails | about 630 compares per frame, and a legal scene fails | rejected (Q43) |
| **A `Rows` object with one method per row (chosen, Q44)** | one more exported class; the arguments inside a call are positional | exact values, a typed signature, no second encoder. Measured at 1,419 added brotli bytes with the pivot and the colour as arguments (`q44-rows-form-size-20261201.md`); decision 75 removes those arguments, and the size is not measured again |
| The binding encodes the track's placed payload | a TypeScript twin of the Rust encoder (decision 44); the payload rounds the pivot and the colour | rejected (Q44) |
| Typed arrays and a string array | a positional layout; two `Uint16Array` arguments that can swap with no type error | rejected (Q44) |
| A JavaScript object | the signature is `rows: any`, so TypeScript checks no key | rejected (Q44) |
| **An asset's cell is fixed at construction (chosen, Q45)** | a cell swap needs two assets and two objects, one hidden by `scale = 0` | no engine method, and no check on each call; the stores are sized once |
| A method that changes an asset's cell between frames | engine work, and a check on each call | rejected (Q45) |
| **The version-2 track reader steps over the pivot and the colour (chosen)** | two unused fields stay in the format; `loadTrack` refuses a track that has them | no format change, no re-encoded fixture, no write in `decode` |
| Version-3 sections without those fields, or no placed part | a format change in `config_wire.rs`, which `road-file` writes; every placed fixture is encoded again | rejected: `resume-on-moveby` deletes the road-frame part later |
| **Our own host-table reader and committed fixtures (chosen)** | a second reader of one format | no wait for the language's package (decision 72) |
| Import `moveby-lang` at run time | waits for the package fix (B1), and there is no browser entry (B5) | rejected (decision 72) |

---

## Implementation Plan

Record the base first: the test count of each flavor, `test:wasm`, `bun test`, and both `.d.ts` files.
Each phase compares against that record.

The answers of 2026-12-01 (decisions 74–77) are folded in. No phase waits for an answer.

### Phase 1 — the host-table reader, the check and the gather plan

1. `packages/engine-binding/src/scene-module.ts` (new): the reader of host table version 2,
   `checkScene(hostTable)` and the gather plan. The gather plan holds 9 `f32` for each placed object and
   9 `f32` for each placed label.
2. A script that rebuilds the fixtures from `~/works/ride`. It stops if the runner is older than the
   language needs (`PATH` has Node 18.17.1 on 2026-12-01; an older Node fails with `Object.groupBy is
   not a function`). It loads the language's TypeScript source by path, `src/index.ts`, through bun's
   loader (changed in the build from `out/src/`: see the status section). It never runs the language's
   build. It stops if the checkout has a modified tracked file under `src/`. It stops if `compileSource`
   or `toWasm` gives `ok: false`. It writes the language
   commit and the language's own values for each test frame into the fixtures. For a scene with `delta`,
   it draws the frames in order on one instance, and records that order. Its instance runs `$init` and
   no `$fill` before the first recorded frame, as the library does. Fixture expressions stay
   shallow (B1).
3. Fixtures: the guide's §6 scene with `origin_x`, `origin_y` on `tree_1` and `color_r`, `color_g`,
   `color_b` on `hello`, where one pivot follows `time`; an object with its properties in reverse order;
   a second call name that sorts first (it moves every `id`); an object behind `move … as a`; an
   `image` argument that `with` passes through under a new name, one that it passes as a group, one
   that it computes, and one that it sets to a literal.
4. Tests: the reader reads a section that `Uint8Array` wraps. Each legal fixture gives the canonical
   gather plan, with the pivot and the colour at the end of their record. One test per code: a missing
   property, an extra property, an unknown call name, a wrong argument count, a literal and a computed
   asset argument, an `out field` that is not a camera name (a helper, and one from a moved file), a
   wrong host version, no `position`.
5. **Test gate (objective):** `bun test packages/engine-binding/tests/scene-module.test.mts` green;
   `bun run check-types` green.
6. **Comprehension gate (subjective):** one unpredictable question of 3 lines or less. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — the pivot and the colour join the value block

1. `PlacedObject` keeps `asset` only (`layers/scenery/schema.rs:70`). `PlacedLabel` keeps `text` only
   (`layers/text/schema.rs:68`). O13 keeps the asset join and loses the pivot bound. The colour rule of
   the placed label leaves `validate_text` (`layers/text/schema.rs:196–198`).
2. A record is 9 `f32`. `value_len` and `check_values` change (`layers/scenery.rs:292`, `:301`;
   `layers/text.rs:128`, `:137`): `x, y, z, yaw, pitch, roll, scale, origin_x, origin_y` for an object,
   and `x, y, z, yaw, height, alpha, color_r, color_g, color_b` for a label. Every new value must be
   finite and inside 0 to 1, as `alpha` must be. The check returns the slot of the first bad value.
3. The placed emits read the pivot and the colour from the record (`layers/scenery.rs:137–173`; the
   placed pass of `layers/text.rs` and `emit_label`, `:348`). The road-frame path does not change.
4. The version-2 reader steps over the two pivot bytes and the three colour bytes. The writer writes the
   default pivot and white (`layers/scenery/wire.rs:58–70`, `:168–178`; `layers/text/wire.rs:119–126`,
   `:228–240`). The format and the committed fixtures do not change.
5. The cost in `tests/`: the 14 `set_value_block` calls of `tests/placed_test.rs`, the 7 of
   `tests/text_test.rs`, and the 7 row literals of `tests/config_wire_test.rs`, `tests/placed_test.rs`
   and `tests/text_test.rs` change shape. `placed_pivot_keeps_the_road_card_in_place`
   (`tests/placed_test.rs:239`) stays, and sends the pivot through the block. New tests, in
   `tests/placed_test.rs`: a pivot of 1.5 at slot `k` returns `k` and writes nothing; one engine, with
   the same record and `origin_x` 0 and then 1, draws two different buffers. New tests, in
   `tests/text_test.rs`: a `color_r` of −0.5 returns its slot; a colour of `1, 0, 0` puts `1, 0, 0` in
   the `r, g, b` of the label's ranges tuple.
6. Correct the record lengths in `lib-world-objects.md` (Decision 2 and 3) and the layout line in
   `lib-value-entry.md` (Context).
7. **Test gate (objective):** `cargo test` and `cargo test --no-default-features` green;
   `bun run --cwd packages/wasm-engine test:wasm` green; `baseline_test` green with no bless;
   `cargo clippy` 0. The `.d.ts` diff of both flavors is empty.
8. **Comprehension gate (subjective):** as Phase 1, to reach `verified:2`.

### Phase 3 — the engine takes a `Rows` object at construction

1. `Rows`, a `#[wasm_bindgen]` struct in both flavors: `new()`, then `asset(cell, cols, rows)`,
   `image(asset)` and `text(text)`. The arguments inside a call are positional.
2. A new `#[wasm_bindgen]` export builds an `Engine` from the track bytes and a `Rows` object. It
   decodes the track, sets the assets and the placed rows from the `Rows`, and runs `from_parts`, so the
   existing rules apply (O12, O13, T6).
3. A track that declares placed rows, or lacks a section that a row needs, gives `SCENE_TRACK`. A track
   whose SCENERY section holds only the atlas grid, and whose TEXT section holds only the font, loads.
4. Tests: an engine from track bytes and a `Rows` object draws the same buffers as an engine from a
   version-2 track with the same assets, the same asset per object and the same text per label, given
   the same block; one test per `SCENE_TRACK` case. A wasm test (`test:wasm`): JavaScript fills a `Rows`
   object, builds the engine, and reads the rows back through the Rust test hook.
5. **Test gate (objective):** `cargo test` in both flavors green; `baseline_test` green with no bless.
   Clippy 0. The `.d.ts` diff of both flavors is exactly `Rows` and the new export.
6. **Comprehension gate (subjective):** as Phase 1, to reach `verified:3`.

### Phase 4 — `loadTrack`, `scene.draw`, `scene.reset` and `track.d.ts`

1. `asset()`, `loadTrack` as in Decisions 5, 6 and 10: no `$fill` at load. `scene.draw`, `scene.reset`,
   `trackTypes`.
2. Tests: for 50 frames of the §6 scene, drawn in the fixture's order, each staging slot equals the
   language's value in the fixture, at the same leaf path, bit for bit; the pivot that follows `time`
   differs between two frames of that run; a missing dynamic input and a NaN each give `SCENE_DYNAMIC`;
   `0 / 0`, a `scale` of −1, an `origin_x` of 1.5 and a `color_r` of −0.5 give `SCENE_VALUE` with the
   leaf path; a NaN camera value gives `SCENE_VALUE` and leaves the camera where it was; a scene with no
   camera value draws from the default seat; each `SCENE_ASSET` and `SCENE_USING` case; `tsc` rejects
   `scene.draw({ position: 1 })` (`// @ts-expect-error`); the GL spy over 1,000 frames shows no
   allocation call, and `__wbindgen_malloc` is not called.
3. **Test gate (objective):** `bun run test` green; `baseline_test` green with no bless.
4. **Comprehension gate (subjective):** as Phase 1, to reach `verified:4`.

### Phase 5 — the corpus size, and two browsers

1. A test page: the §6 scene with a one-segment road, and only `scenery()` and `text()` listed.
2. A load test at the corpus size: a generated scene with the resume's counts (193 objects, 82 labels).
3. **The browser measurement** (decision 71). Chrome and Safari on Tiger's machine, with no CPU
   throttle, and Chrome at 4× throttle. 2,000 frames after 200 warm-up frames, timed with
   `performance.now()` around `scene.draw`. Use the ordinary module build: a debug build adds counters
   (`performance.md`). Report the median and the 95th percentile in microseconds.
   Also load and draw a scene at the deepest call chain that `toWasm` accepts, to prove that Safari does
   not trap. Write the numbers to `.claude/research/scene-draw-browser-<date>.md`.
4. **Test gate (objective):** `bun test packages/engine-binding/tests/scene-load.test.mts` green: the
   corpus-size scene loads, and its values at `position` 0, 27.5 and 45 equal the fixtures. The research
   file holds a row for each browser and throttle.
5. **Comprehension gate (subjective):** as Phase 1, to reach `verified:5`.

---

## Requirements

### Functional

- [ ] `loadTrack` rejects a module or a track that does not fit, with a code.
- [ ] `scene.draw(dynamic)` draws the frame that the record describes, and nothing from an earlier record,
      except a `delta` start time.
- [ ] The staging block equals the language's values, bit for bit.
- [ ] `origin_x`, `origin_y`, `color_r`, `color_g` and `color_b` can follow a dynamic input. Each is
      read at the frame that draws it.
- [ ] The load calls `$init` and no `$fill`.

### Non-functional

- [ ] No allocation per frame, in JavaScript or in WebAssembly memory, except the views that each pass
      already takes.
- [ ] The library never writes into the module's `out[]` or its kind-argument words.

---

## Non-goals

- **The `moveby build` command and its watch.** `moveby-build` calls `compileSource` with a disk
  resolver, then `toWasm`, then this plan's `checkScene` and `trackTypes`.
- **A value check at build time** (decision 73). This includes a build-time check that the pivot and the
  colour read no dynamic input (Q43 = (d)).
- **Road values** (`s`, `lateral`, `elevation`). Q41 on the Decision Queue. It belongs to
  `resume-on-moveby`, or to a later row here.
- **An index in the engine's construction errors.** A missing glyph comes from the engine and names no
  object. A pivot or a colour outside 0 to 1 no longer comes from construction: it is `SCENE_VALUE` at
  the frame, with its leaf path. The cost: the author finds a label with a missing glyph by hand.
- **A method that changes an asset's cell after load** (decision 77).
- **A change to the version-2 track format.** Its reader steps over the pivot and the colour. The format
  changes when `resume-on-moveby` deletes the road-frame part.
- **A NaN inside the scene.** A `WHEN` condition that is NaN counts as true. The library sees only the
  values that come out.
- **Any change in `~/works/ride`.** A language fault goes to Tiger for the language's board.

---

## Open Questions

*None.* Q42–Q45 are decisions 74–77 (2026-12-01). Q41 (road values) is on the Decision Queue for
`resume-on-moveby`.

---

## Constraints

- **Read the guide before each phase** ("Read first"). Follow its loader rules: check your inputs, never
  write into the results, read kind arguments from memory.
- **Compare kind names, never `$kind` numbers** (`frames.md`).
- **Fail loud** (Core Principle 3). Each binding code names its leaf path, asset or input.
- **A per-frame value is checked at the frame, and is never clamped** (O11, `layers/scenery/schema.rs:110`;
  decision 60).
- **Key a kind by name, find leaves by `firstLeaf`/`leafCount`** (guide §4.2, §7).
- **Never write into `out[]`** (`~/works/ride/README.md`, "A host of the WebAssembly module").
- **No allocation per frame** (`ENGINE_FOUNDATIONS.md` §6).
- **Load only a module that `moveby build` made.** The language's proofs run in its compiler, not on the
  module.
- **One word per meaning** (`feedback_one_word_per_meaning.md`).
- **An API name must not echo the caller's idiom** (`feedback_api_name_must_not_echo_caller_idiom.md`):
  `scene.draw` stays.
- **Write nothing in `~/works/ride`** (`feedback_extraction_has_own_board.md`).

---

## References

| Topic | File / URL |
|-------|-----------|
| The language's usage guide (read first) | `~/works/ride/guide/README.md`, at `0e08146`; `running.md`, `troubleshooting.md` at `89a7840` |
| The language chapter | `~/works/ride/docs/02-language.md` |
| The package faults on the language's board | `~/works/ride/.claude/tasks/_index.md`, D21–D23 (`6de2f74`) |
| The integration guide | `.claude/research/moveby-lang-integration-guide-20261201.md` |
| The size of each rows form (Q44) | `.claude/research/q44-rows-form-size-20261201.md` |
| Asset binding rules | `.claude/research/asset-binding-design-20261129.md` §4, §9 |
| The module contract | `~/works/ride/README.md`, "A host of the WebAssembly module" |
| `reset()` and the `$fresh` global | `~/works/ride/guide/delta.md`; `~/works/ride/src/wasm.ts:216` (`89a7840`) |
| The host table's layout and read-sets | `~/works/ride/src/wasm.ts` (`encodeHostTable`, `HostTable`); `src/compile.ts` (`FieldOutput`, `ObjectPropertyLeaf`) |
| The value block and its entry | `.claude/tasks/lib-world-objects.md`; `.claude/tasks/lib-value-entry.md` |
| Decisions 9, 39, 42, 57–77 | `~/works/interactive-resume/docs/engine-library/10-decisions.md` |
