# Task: scene-wasm-handoff — load a moveby-lang scene module, check it, and draw its values each frame

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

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

| Read, in this order | What it settles | Phases |
|---|---|---|
| `loading-the-module.md`, with "Rules the sample follows" | exports, host table, kind arguments, the browser, stack depth | 1, 3, 4 |
| `frames.md` | `$kind`, `$args`, dotted object names | 1, 3 |
| `delta.md` | rising and falling edges, `reset()` | 3 |
| `many-files.md` | `move … with`, `resolve` | 1 |
| `compiling.md` | `compileSource`, the manifest, `at` | 1 |
| `troubleshooting.md` | errors, known issues B1–B5 | all |
| `installation.md` | Node 22, import by path | 1 |
| `performance.md` | unchanged leaves, the debug build | 4 |

Phase 2 changes the engine only, and needs none of them.

---

## Summary

This plan joins moveby-lang to the engine. A scene is a plain moveby-lang program (decision 63). The
language compiles it to one WebAssembly module with four exports (`$memory`, `$init`, `$fill`, `$reset`)
and a host table that names every value. The library loads the module, checks its host table, derives the
engine's placed rows from it (decision 66), and builds the engine. Each frame it calls `$fill`, gathers
`out[]` into the engine's staging block (`lib-value-entry`), commits it, and draws. This plan replaces
three rows: `scene-grammar`, `scene-handoff-spike` and the external `ride-many-exports`. The costs: the
library depends on the language's module format (host table version 2), it has its own reader of that
format (decision 72), and the engine gets a new construction path.

---

## Context

**What the language gives** (`~/works/ride`; the guide at `0e08146`, the built code of `b5c9525`):

```
 BUILD   scene.moveby (+ the files it imports or moves) ─compileSource─► bytecode + manifest ─toWasm─► scene.wasm

 LOAD    module ─► host table ─► checkScene ─► instantiate ─► $init(using…) ─► $fill(0…) ─► read rows ─► $reset
         ─► engine = track bytes + rows ─► gather plan + views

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
  It refuses a call chain that is too deep (`diagnostic.kind` `'depth'`; `running.md`).
- **The package.** Node 22 or newer. It is not published, and its name does not resolve, so import
  `out/src/` by path. The built package also fails on an expression nested about 50 parentheses deep
  (B1). It has no browser entry: `out/src/wasm.js` is internal and untested in a browser (B5).
- **Time.** A frame with `delta` depends on the frames before it (`delta.md`). A `WHEN` condition that
  is NaN counts as true (`concepts.md`). The library cannot see a NaN inside a scene.
- **The language tree is not clean** (2026-12-01): the `retire-runtime` work is uncommitted
  (`src/wasm.ts`, the new `src/verify.ts`), and `out/` is older than `src/`. The probes of this plan ran
  on that older `out/`. `toWasm` can refuse more programs after that work lands.
- `$reset` undoes a load-time `$fill`. Checked on 2026-12-01 at `b5c9525`: an instance that ran `$init`,
  `$fill(0, 0)` and `$reset` gave the same bits as a fresh instance, over three frame sequences, in a
  scene with two `delta` blocks.
- `out[]` is one `f32` per leaf, in source order. It is read-only for the host: it is also the
  module's memo.
- The guide holds the full contract and the load and frame steps:
  `.claude/research/moveby-lang-integration-guide-20261201.md` §4–§9, §11.

**What the engine takes.** One value block
`[camera 2][asset width, height × A][object x, y, z, yaw, pitch, roll, scale × O][label x, y, z, yaw, height, alpha × L]`
(decision 59). Static rows, fixed at construction: per asset `cell` and `cell_span`
(`layers/scenery/schema.rs:58`); per placed object `asset` and `rotation_origin` (`:70`); per placed
label `text` and `color` (`layers/text/schema.rs:68`). Construction validates them (O12, O13, and the
label colour and glyph rules). Today the rows come from the track's SCENERY and TEXT version-2 sections
through `from_config_bytes` (`engine.rs:181`) and `from_parts` (`:363`). The JS-object decoder is in the
studio flavor only (`lib.rs:62`).

**Why a gather map.** The two orders differ. The module follows the source text. The engine's block has a
fixed order.

**Measured** (guide §11, Node 22, not a browser): the whole resume corpus as one module is 694 KB and
2,697 leaves. `$fill` plus a gather of every leaf takes about 40 µs median per frame.

**The reserved track tags.** `lib-tagged-track` reserves tags `6 STATE` and `7 SCENE` for
`scene-grammar`. Neither has content: the host table names the inputs, and the rows come from the module.
The tags stay reserved and unused.

**Foundations.** §6: the seam rule (full size at construction; no allocation per frame). §1/§2: the
values feed the projection unchanged. §14: a time-per-frame claim needs a protocol (Phase 4).

---

## Decision

1. **A scene is a moveby-lang program** (decision 63). The library has no grammar and no lowering.
2. **The kinds** (decision 70). `image(<asset>)` is a placed object. `text("<string>")` is a placed
   label with exactly one string argument. Any other call, argument count or argument type is
   `SCENE_KIND`. Key a kind by its call name, never by its `id`.
3. **The properties.** An `image` has `x, y, z, yaw, pitch, roll, scale` and two pivot properties. A
   `text` has `x, y, z, yaw, height, alpha` and three colour properties (decision 67). Every property is
   required (decision 39). Q42 fixes the pivot and colour names. A missing or extra property is
   `SCENE_PROPERTY`. Find an object's leaves by `firstLeaf` and `leafCount`.
4. **The out fields** (decisions 68, 69). Every leaf outside every object's range must be exactly
   `camera_x` or `camera_y`. Any other name is `SCENE_NAME`. This includes a field that a moved file
   brings.
5. **The assets** (decision 65). The library reserves the using group `moveby.asset`. The page declares
   `asset(name, { cell, cols, rows, width, height })`. The library fills each leaf `moveby.asset.<name>`
   with the index of the record of that name. The page gives every other using leaf.
   - An `image` argument must be a memory word in the using range that belongs to a leaf of
     `moveby.asset`. Decide by the word's number, never by a path. A pass-through
     (`with { look = moveby.asset.tree }`, `with { moveby }`) resolves to that leaf, so it is legal. A
     computed argument (a word past `in[]`) and a literal are `SCENE_ASSET`. The cost: this uses the
     order of `in[]`, which the guide does not promise.
   - A bound name with no record, two records with one name, and a cell outside the track's grid are
     `SCENE_ASSET`. A record that no scene binds is ignored. A record value that is not finite, or a size
     below 0, is `SCENE_VALUE` (`asset-binding-design-20261129.md` §4).
6. **The rows come from the module** (decision 66). At load the library calls `$init`, then `$fill` with
   every dynamic input 0, reads each pivot and colour leaf, and calls `$reset`. It builds the engine from
   the track bytes and the rows together, at construction. Q43 covers a value that changes later. Q44
   covers the form of the rows.
7. **The track keeps the atlas grid and the font, and no placed rows.** A track that declares placed
   rows, or that lacks the section that a scene object needs, is `SCENE_TRACK`.
8. **One pure check, `checkScene(hostTable)`,** in the binding, with the binding's own reader of host
   table version 2 (decision 72). `loadTrack` runs it. `moveby build` runs the same function and maps
   each leaf path to `file:line` through the manifest. A wrong version is `SCENE_HOST`. No dynamic
   `position` is `SCENE_POSITION`.
9. **`loadTrack(trackBytes, moduleBytes, { assets, using })` is async.** It uses `WebAssembly.compile`,
   then `instantiate(module, {})`. A missing using value is `SCENE_USING`.
10. **`scene.draw(dynamic)`** reads each dynamic path once, calls `$fill` with a fixed arity (a spread
    allocates; `loading-the-module.md`), gathers into
    `engine.value_view()`, commits, then calls `seek`, then the passes. The gather writes the camera
    values into slots 0 and 1, and the commit seats the camera (decision 62). A slot with no camera value
    keeps the default seat that the engine wrote at construction. A dynamic value that is missing or not
    finite is `SCENE_DYNAMIC`. A bad value from the module, a camera value too, is `SCENE_VALUE`. A value
    is checked at the frame only (decision 73). No allocation, and no reference to the page's record.
11. **Time starts inside the module** (decision 64). `scene.reset()` calls `$reset`, for a replay from
    the start.
12. **`track.d.ts`** types the dynamic inputs and every using input outside `moveby.asset`. A dotted path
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
| **Pivot and colour as properties (chosen)** | more leaves per object, and the read-once rule | named values (decision 67) |
| Pivot on the asset record, colour as arguments | a positional colour | rejected (decision 67) |
| **Our own host-table reader and committed fixtures (chosen)** | a second reader of one format | no wait for the language's package (decision 72) |
| Import `moveby-lang` at run time | waits for the package fix (B1), and there is no browser entry (B5) | rejected (decision 72) |

---

## Implementation Plan

A phase that an Open Question changes says so.

### Phase 1 — the host-table reader, the check and the gather plan (needs Q42)

1. `packages/engine-binding/src/scene-module.ts` (new): the reader of host table version 2,
   `checkScene(hostTable)` and the gather plan.
2. A script that rebuilds the fixtures from `~/works/ride`. It stops if Node is older than 22 (`PATH` has
   18.17.1 on 2026-12-01; an older Node fails with `Object.groupBy is not a function`). It imports the
   language's `out/src/` files by path (B1). It never runs the language's build. It stops if `out/` is
   older than `src/`. It stops if `compileSource` or `toWasm` gives `ok: false`. It writes the language
   commit and the language's own values for each test frame into the fixtures. For a scene with `delta`,
   it draws the frames in order on one instance, and records that order. Fixture expressions stay
   shallow (B1).
3. Fixtures: the guide's §6 scene with the pivot and colour properties; an object with its properties in
   reverse order; a second call name that sorts first (it moves every `id`); an object behind
   `move … as a`; an `image` argument that `with` passes through under a new name, one that it passes as
   a group, one that it computes, and one that it sets to a literal.
4. Tests: the reader reads a section that `Uint8Array` wraps. Each legal fixture gives the canonical gather
   plan. One test per code: a missing property, an
   extra property, an unknown call name, a wrong argument count, a literal and a computed asset argument,
   an `out field` that is not a camera name (a helper, and one from a moved file), a wrong host version,
   no `position`.
5. **Test gate (objective):** `bun test packages/engine-binding/tests/scene-module.test.mts` green;
   `bun run check-types` green.
6. **Comprehension gate (subjective):** one unpredictable question of 3 lines or less. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — the engine takes the rows at construction (needs Q44)

1. A construction path that takes the track bytes and the placed rows together, in both flavors. It
   decodes the track, sets the rows, and runs `from_parts`, so the existing rules apply.
2. A track that declares placed rows, or lacks a needed section, gives `SCENE_TRACK`. A track whose
   SCENERY section holds only the atlas grid, and whose TEXT section holds only the font, loads.
3. **Test gate (objective):** `cargo test` in both flavors green, with: an engine from rows draws the
   same buffers as an engine from a version-2 track with the same rows; one test per `SCENE_TRACK` case.
   `baseline_test` green with no bless. Clippy 0. The `.d.ts` diff is exactly the new constructor.
4. **Comprehension gate (subjective):** as above, to reach `verified:2`.

### Phase 3 — `loadTrack`, `scene.draw` and `track.d.ts` (needs Q43, Q45)

1. `asset()`, `loadTrack` as in Decisions 5, 6 and 9, `scene.draw`, `scene.reset`, `trackTypes`.
2. Tests: for 50 frames of the §6 scene, drawn in the fixture's order, each staging slot equals the
   language's value in the fixture, at the same leaf path, bit for bit; a missing dynamic input and a NaN each give `SCENE_DYNAMIC`; `0 / 0`
   and a `scale` of −1 give `SCENE_VALUE` with the leaf path; a NaN camera value gives `SCENE_VALUE` and
   leaves the camera where it was; a scene with no camera value draws from the default seat; each
   `SCENE_ASSET` and `SCENE_USING` case; `tsc` rejects `scene.draw({ position: 1 })`
   (`// @ts-expect-error`); the GL spy over 1,000 frames shows no allocation call, and
   `__wbindgen_malloc` is not called.
3. **Test gate (objective):** `bun run test` green; `baseline_test` green with no bless.
4. **Comprehension gate (subjective):** as above, to reach `verified:3`.

### Phase 4 — the corpus size, and two browsers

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
5. **Comprehension gate (subjective):** as above, to reach `verified:4`.

---

## Requirements

### Functional

- [ ] `loadTrack` rejects a module or a track that does not fit, with a code.
- [ ] `scene.draw(dynamic)` draws the frame that the record describes, and nothing from an earlier record,
      except a `delta` start time.
- [ ] The staging block equals the language's values, bit for bit.

### Non-functional

- [ ] No allocation per frame, in JavaScript or in WebAssembly memory, except the views that each pass
      already takes.
- [ ] The library never writes into the module's `out[]` or its kind-argument words.

---

## Non-goals

- **The `moveby build` command and its watch.** `moveby-build` calls `compileSource` with a disk
  resolver, then `toWasm`, then this plan's `checkScene` and `trackTypes`.
- **A value check at build time** (decision 73).
- **Road values** (`s`, `lateral`, `elevation`). Q41 on the Decision Queue. It belongs to
  `resume-on-moveby`, or to a later row here.
- **An index in the engine's construction errors.** A pivot off the card, a colour outside 0 to 1, or a
  missing glyph comes from the engine and names no object. The cost: the author finds the object by hand.
- **A NaN inside the scene.** A `WHEN` condition that is NaN counts as true. The library sees only the
  values that come out.
- **Any change in `~/works/ride`.** A language fault goes to Tiger for the language's board.

---

## Open Questions

Each question is a decision Tiger owes. The numbers are the Decision Queue's
(https://claude.ai/artifact/LXBAhm3hJMU1hm1SQxJWHd). They follow from the answers of 2026-12-01.

- **Q42 — the names of the pivot and colour properties.** Each name is public scene syntax. (a)
  `origin_x`, `origin_y`, and `color_r`, `color_g`, `color_b`. These are the engine's own words. (b)
  `pivot_x`, `pivot_y`, and `red`, `green`, `blue`. Cost: a second word for the engine's
  `rotation_origin`.
- **Q43 — a pivot or colour that depends on a dynamic input.** The library reads these once. (a) Allow
  it, and use the value at inputs 0. Cost: a later change is silent. (b) `moveby build` rejects it, from
  the leaf's read-set. Cost: the read-set is in the bytecode types, which the language lists as free to
  change without notice (`guide/api-index.md`); and only a module that the build made has this check.
  (c) `scene.draw` compares the leaves each frame and fails. Cost: about 630 compares per frame at the corpus size. (d) Read them
  each frame. Cost: it changes decision 67, the block of decision 59, and the engine.
- **Q44 — the form of the rows at construction.** The production flavor has no JS-object decoder, and the
  studio decoder does not read placed rows (`decode.rs:299`, `:388`). The sizes are the added brotli bytes
  of the `.wasm` and its glue, on a base of 58,798 (`q44-rows-form-size-20261201.md`). (a) The binding
  encodes the track's placed payload: 960 bytes. Cost: a TypeScript twin of the Rust encoder (decision 44),
  and the payload rounds the pivot and the colour. (b) Typed arrays and a string array: 1,883 bytes. Cost:
  a positional layout, and two `Uint16Array` arguments that can swap with no type error. (c) A JavaScript
  object: 2,341 bytes. Cost: the signature is `rows: any`, so TypeScript checks no key. (d) A `Rows`
  object with one method for each row, which the constructor consumes: 1,419 bytes. Cost: one more
  exported class, and the arguments inside a method call are positional.
- **Q45 — can the page change an asset's cell after load?** The engine fixes `cell` and `cell_span` at
  construction. `width` and `height` are per frame. Your 2026-11-29 requirement is "let an asset
  programmable and dynamic at runtime". (a) `cell`, `cols` and `rows` are read once. Cost: a cell swap
  needs two assets and two objects, one hidden by `scale = 0`. (b) A new engine method changes an asset's
  cell between frames. Cost: engine work, and a check on each call.

---

## Constraints

- **Read the guide before each phase** ("Read first"). Follow its loader rules: check your inputs, never
  write into the results, read kind arguments from memory.
- **Compare kind names, never `$kind` numbers** (`frames.md`).
- **Fail loud** (Core Principle 3). Each binding code names its leaf path, asset or input.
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
| The language's usage guide (read first) | `~/works/ride/guide/README.md`, at `0e08146` |
| The language chapter | `~/works/ride/docs/02-language.md` |
| The package faults on the language's board | `~/works/ride/.claude/tasks/_index.md`, D21–D23 (`6de2f74`) |
| The integration guide | `.claude/research/moveby-lang-integration-guide-20261201.md` |
| The size of each rows form (Q44) | `.claude/research/q44-rows-form-size-20261201.md` |
| Asset binding rules | `.claude/research/asset-binding-design-20261129.md` §4, §9 |
| The module contract | `~/works/ride/README.md`, "A host of the WebAssembly module" |
| The host table's layout and read-sets | `~/works/ride/src/wasm.ts` (`encodeHostTable`, `HostTable`); `src/compile.ts` (`FieldOutput`, `ObjectPropertyLeaf`) |
| The value block and its entry | `.claude/tasks/lib-world-objects.md`; `.claude/tasks/lib-value-entry.md` |
| Decisions 9, 39, 42, 57–73 | `~/works/interactive-resume/docs/engine-library/10-decisions.md` |
