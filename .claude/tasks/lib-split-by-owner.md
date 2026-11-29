# Task: lib-split-by-owner — put each layer's types, rules, codec and helpers with that layer

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). The other
> `.claude/` files, `PRINCIPLES.md` and `docs/engine-library/` are in `~/works/interactive-resume`, unless
> a line says otherwise. `docs/architecture/` is on the moveby branch `docs/architecture` (PR #1).

## Summary

Each layer has its own struct file. Its types, rules, codec and helpers do not live there. They are in
three files that all layers share: `contract.rs`, `config_wire.rs` and `geometry.rs`. This RFC splits
those three files by owner. Every frame, every track byte, every error code and the JS surface stay the
same. The cost is a large move of code. Tiger's answers widen 43 private items and several module
declarations to `pub(crate)`. Tiger answered the six Open Questions on 2026-11-28
("The six answers", below), and ordered the build the same day — every phase on the test gate alone
(the executive order; the comprehension questions are booked as D16+, "Deferred comprehension questions").

---

## Context

### Where one layer's code is today

```
  the text layer today
  ┌────────────────────────────────────────────────────────────────────────┐
  │ text_layer.rs    struct TextLayer, emit                                │
  │ contract.rs      TextConfig, validate_text     + every other owner     │
  │ config_wire.rs   read_text, write_text         + every other owner     │
  │ geometry.rs      GlyphQuad, layout             + road, field, route    │
  │ decode.rs        TextConfig::decode (studio)   + every other owner     │
  └────────────────────────────────────────────────────────────────────────┘
```

To add one key to a text label, you edit four files. Three of them also hold the code of every other
owner.

| File | Lines | What it holds |
|---|---:|---|
| `config_wire.rs` | 1,533 | the file frame, the byte reader and writer, and every section codec |
| `contract.rs` | 1,299 | `EngineConfig`, every owner's types, and every owner's rules |
| `geometry.rs` | 335 | helpers for the road, the field, the text, the route, and two shared ones |

Page 6 of the architecture documents names this as seam 4 and seam 5. The layers themselves are already
independent: no layer file names another layer's type (page 6, seam 1).

### The owners that the imports show

| Owner | Used by | What it owns |
|---|---|---|
| road | itself | `dash_anchor`, `max_window_floats` |
| field | itself | `FieldSpan`, `Side`, rules E1–E6, FIELD section, the trapezoid mesh |
| scenery | itself | `SceneryConfig`, rules O1–O11, SCENERY section |
| text | itself | `TextConfig`, rules T1–T8, TEXT section, `layout` |
| route | core, camera, the layers | `polyline.rs`, `track.rs`, the sample helpers, the ROUTE section's read side + lanes (OQ3: Route). The ROUTE write side reads the envelope itself (`EngineConfig.polyline`/`elevation`), so it stays in the frame — a route-owned copy would import a TOP module and close a contract ↔ route cycle |
| animation | scenery, text | `PropertyAnimation`, `Oscillation`, `ShapeBinding`, `anim_bad`, `spring.rs`, their codecs |
| atlas | field, scenery | `AtlasGrid`, `grid_cell_uv` |
| envelope | all | `EngineConfig`, `SectionTag`, `WireError`, `Reader`, `encode`, `decode` |

### Three imports point the wrong way

- `consts.rs` imports `track.rs`. The only reason is `MOCK_SEGMENTS`, which only `test_ext.rs` uses.
- `track.rs` imports `contract.rs`, for the lane types and `color_bad`.
- `spring.rs` imports `contract.rs`, for the animation types.

### Foundations

The split does not change the sample table `C(s)` (§3) or the WASM to GL seam (§6). §6 also records that
two decoders give one `EngineConfig`, and that the `studio` feature gates the authoring path. Both facts
must stay true.

---

## Decision

1. **One owner, one place.** Each owner in the table above holds its types, rules, codec and helpers.
2. **The envelope stays at the top.** `contract.rs` keeps `EngineConfig` only. `config_wire.rs` keeps the
   file frame: the format byte, `SectionTag`, `encode`, `decode` and `encode_config_bytes`. These files
   name every owner. A change inside one layer no longer edits them, unless it adds or removes a layer.
3. **Imports go one way.** A module imports from its own level or from a lower level. No layer imports
   another layer.
4. **Move code. Do not change it.** The only edits are paths, visibility words, comments, the place of
   `MOCK_SEGMENTS`, and the directory read in `errors.test.mts`.

### The six answers (Tiger, 2026-11-28)

| OQ | Decision | The retired option, and why it lost |
|---|---|---|
| OQ1 placement | **(c) one folder per owner** | (a) into the files that exist: each layer file grows long again. (b) flat files: the grouping lives in file names only. |
| OQ2 codec home | **(a) next to its owner** | (b) a child of `config_wire`: 22 items stay private, but one layer's code lands in two folders. |
| OQ3 lane owner | **Route** | Road layer matches the binding's `2: "road"`, but `track.rs` would then import 3 lane types from a layer, up a level. |
| OQ4 schedule | **(b) run now** — Tiger overrode the clearance rule | (a) waits for the review of rows 2, 3 and 4. (c) runs after rows 5 and 10; the move then includes their new codecs. |
| OQ5 animation code | **(a) into `anim/` now** | (b) leave it: the scenery and text schemas then import a TOP module until the cleanup. |
| OQ6 test paths | **(a) `pub use` at the root** | (b) edit the 45 uses in `tests/`: one path per module, but `tests/` change, so gate 7 stops proving the move. |

### What OQ4 (b) means

- The RFC starts on `main`, which holds rows 2, 3 and 4 (`878ceca`, with the docs commit `0a860de` on
  top). A review fix to those rows is a commit on a moved path.
- The cost is smaller than the draft said: the deferred questions D5–D15 name functions, and the move
  keeps every name. Only D6, D7 and D10 name a function whose file changes.
- While this RFC is in flight, it holds every engine sector as a lock: rows 5, 6, 9 and 10 wait until it
  is `approved`.
- PR #1 (`docs/architecture`) must merge before Phase 5 step 4.

### The chosen shape

This tree shows the chosen answers. The route holds the lanes (OQ3). The animation code moves now (OQ5).

```
src/
├── lib.rs  macros.rs  test_ext.rs  engine.rs        glue and façade
├── core.rs  camera.rs                               state and camera (not moved)
├── layers.rs  anim.rs  route.rs  base.rs            one module file for each folder
├── contract.rs        EngineConfig                  ┐
├── config_wire.rs     frame, encode, decode         ├ envelope: names every owner
├── decode.rs          not split                     ┘
├── layers/
│   ├── road.rs                                      + dash_anchor, max_window_floats
│   ├── field.rs       field/    schema  wire  mesh
│   ├── scenery.rs     scenery/  schema  wire
│   └── text.rs        text/     schema  wire  layout
├── anim/              schema  wire  spring          scenery and text
├── route/             polyline  track  sample  schema  wire
└── base/              vec  varint  expr  consts  atlas  color  wire
```

### The import rule

```
 TOP      engine · test_ext · contract · config_wire · decode     may name every owner
            ▼
 LAYERS   layers/road · field · scenery · text                    never each other
            ▼
 SHARED   anim/ · core · camera
            ▼
 ROUTE    route/
            ▼
 BASE     base/ · macros                                          base/ imports only base/
```

An arrow means "may import from". A level may import from any lower level.

---

## Architecture / Design

### The codec needs the most care

Rust lets a child module see the private items of its parent. A module elsewhere in the crate cannot see
them. Today the section functions and the byte reader are in one file, so all of them are private. A split
must pick where the section functions go (OQ2: next to its owner).

`base/wire.rs` takes the byte reader, the write primitives and `WireError`. `config_wire.rs` keeps the
frame. So the imports have no cycle: the frame calls the owners, and the owners call the primitives.
`Reader` keeps its whole `impl` in one file.

### What the split widens

A script measured the draft on the code of `878ceca`; its hand count gave 41 to 44. The build gave the
final number: **47 items** widened to `pub(crate)` — 45 in the `config_wire` split, `anim_bad`, and
`max_window_quads` (the two tables below name them; the deltas from the hand count are in the Phase 4
build notes).

| Where it comes from | Items that widen |
|---|---|
| `config_wire.rs`, codec next to its owner | 45 to `pub(crate)`: the `Reader` struct, its 14 methods and 2 fields, `Grain`, 8 write primitives, 7 shared animation codecs, 12 section functions |
| `contract.rs` | 1: `anim_bad` (scenery and text) |
| `geometry.rs` | 1: `max_window_quads` (road and field) |

The table does not count module declarations. A module that another module reaches by path is declared
`pub(crate) mod`, such as `layers::field` and `field::schema`.

The crate has no new public name. The npm package ships the JS surface only (decision 49).

A second script found no rule or type of one layer that reaches a rule or type of another layer. So the
import rule below needs no new code.

### The paths that `tests/` use

OQ1(c) moves five modules that `tests/` reach by path: `consts`, `expr`, `polyline`, `track` and
`vec`. There are 45 such uses in `tests/`. All other names come from the crate root. OQ6 chose a
`pub use` at the root:

```rust
// lib.rs
mod base;                          // private, so `wasm_engine::base` does not exist
mod route;
pub use base::{consts, expr, vec};
pub use route::{polyline, track};

// base.rs
pub mod consts;                    // `pub`, so that the root can re-export it
```

Inside the crate, use the folder path only (`crate::base::consts`). The flat re-exports at the root
(`pub use contract::…`, `geometry::…`, `spring::…`, `config_wire::…`) keep their names. Each phase points
them at the new place. `pub mod geometry` goes away. No test uses that path.

### Options that this RFC rejects

| Option | Why not |
|---|---|
| One crate per layer | decision 31 keeps one crate |
| `#[path]` to keep a file in a layer folder but make it a child of `config_wire` | the folder and the module path then disagree |
| Split one `impl` across files | the settled rule: one struct, one `impl`, one file |
| A `utils` folder | it has no admission rule. `base/` has one: it imports only `base/` |

---

## Implementation Plan

The phases use Tiger's answers ("The six answers", above). They do not change the gates.

### The shared gate

Every phase must pass all of these. Record each value on the base **before** the first edit. Each phase
also corrects the module documents that name what it moved.

1. `cargo test` and `cargo test --no-default-features`: 0 failures, the same count as the base. The count
   was 334 in each flavor when this RFC was written.
2. The `lib-baseline-gate` goldens pass with **no bless**. Run on macOS arm64 with rustc 1.94.
3. `cargo clippy`: no new warning.
4. `bun run --cwd packages/wasm-engine test:wasm`: the same results as the base, in both flavors.
5. `bun test`: green. It includes the error-code test and the GL spy.
6. `bun run --cwd packages/wasm-engine build:stable`: `.d.ts` and `.js` byte-identical in both flavors,
   except a doc comment that names a moved file (`DO_AND_DONTS.md`, "PROVE the `.d.ts` is
   byte-identical"). The core `.wasm` size changes by less than 1 %.
7. `packages/wasm-engine/tests/` has no change, except a comment that names a moved file.
8. **The move proof** (Sub-tasks, ST1) shows only the lines that the phase names in its Build notes.

A move can meet gate 6. I probed it on a copy of the `878ceca` crate. I moved the exported enums `Side` and
`DividerPattern` into two other modules, in the reverse order. `.d.ts` and `.js` were byte-identical in
both flavors.

### Phase 1 — move whole files

1. Record the base. Write the move-proof script.
2. Make `errors.test.mts` read `src/` with `{ recursive: true }`. Without it, the test does not see a code
   in a folder. No code moves in Phase 1, so the test stays green either way. The error enums move in
   Phase 2, and the test then fails on its known-code check. The fix comes first, so Phase 2 cannot land
   a red gate.
3. Create `base/` with `vec`, `varint`, `expr` and `consts`.
4. Move `MOCK_SEGMENTS` into `test_ext.rs`.
5. Create `route/` with `polyline` and `track`.
6. Create `layers/` and rename the four layer files to `road`, `field`, `scenery` and `text`.
7. Add the root `pub use` lines for the five moved modules (OQ6).
8. **Test gate (objective):** the shared gate.
9. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — split `contract.rs` (types and rules)

1. Move the lane types to `route/schema.rs` (OQ3: Route), and `color_bad` to `base/color.rs`.
2. Move `AtlasGrid` to `base/atlas.rs`.
3. Move the animation types and `anim_bad` to `anim/schema.rs` (OQ5). Move `spring.rs` to `anim/spring.rs`.
4. Move each layer's types, rules and error enum to its `schema.rs`. `contract.rs` keeps `EngineConfig`.
5. Change the `use` lines of `decode.rs`. Do not change its code.
6. Point the root re-exports of `contract` and `spring` at the new places.
7. **Test gate (objective):** the shared gate. `route/` and `anim/` do not import `contract`.
8. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:2`.

### Phase 3 — split `geometry.rs` (helpers)

1. `sample_between`, `cursor_advance`, `lerp`, `max_window_quads` go to `route/sample.rs`.
2. `grid_cell_uv` goes to `base/atlas.rs`.
3. `dash_anchor` and `max_window_floats` go to `layers/road.rs`.
4. `field_tile_anchor`, `max_field_floats`, `span_strip_range`, `clip_lambda` and `emit_field_trapezoid`
   go to `layers/field/mesh.rs`.
5. `GlyphQuad` and `layout` go to `layers/text/layout.rs`.
6. Point the root re-exports of `geometry` at the new places.
7. Delete `geometry.rs`. Correct the `lerp` document: only `sample_between` calls it.
8. **Test gate (objective):** the shared gate.
9. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:3`.

### Phase 4 — split `config_wire.rs` (codec)

1. Move `WireError`, `Reader`, the write primitives, `Grain` and the grain constants to `base/wire.rs`.
2. Move the shared animation codecs to `anim/wire.rs`.
3. Move each owner's section functions to its `wire.rs`: route and lanes, field, scenery, text.
4. `config_wire.rs` keeps the frame. Split its module document the same way, so each owner states its own
   payload rules.
5. Do not change a `#[cfg(feature = "studio")]` gate. `encode_config_bytes` stays in `config_wire.rs`.
6. Point the root re-export of `WireError` at `base/wire.rs`.
7. **Test gate (objective):** the shared gate. Both committed track fixtures load.
8. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:4`.

### Phase 5 — close

1. Check the import rule with `grep`: no layer imports another layer, `base/` imports only `base/`, and no
   module below TOP imports a TOP module.
2. Correct each comment in `packages/` that names a file this RFC moved or deleted.
3. Correct the file and line citations in the RFCs that are not built yet: `lib-world-objects`,
   `road-file`, `lib-route-camera`.
4. PR #1 (`docs/architecture`, 5 commits past `main` on 2026-11-28) must merge first. Then correct pages
   2, 6 and 12 of `docs/architecture/`.
5. **Test gate (objective):** the shared gate. The `grep` checks find nothing.
6. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:5`.

---

## Requirements

### Functional

- [x] Each owner's types, rules, codec and helpers are with that owner.
- [x] `geometry.rs` does not exist. `contract.rs` holds `EngineConfig`. `config_wire.rs` holds the frame.
- [x] The import rule holds (Phase 5's greps; the one red they caught — `write_route` reading the envelope — is fixed in place, see the build record).
- [x] The JS surface, the track bytes and the error codes are unchanged.

### Non-functional

- [x] No bless of a golden, after every phase.
- [x] The core `.wasm` size changes by less than 1 % (+0.074 % full, +0.097 % core).
- [x] No `dead_code` suppression.

---

## Non-goals

- **A change of behaviour.** No error code, check order, byte or frame changes.
- **A split of `decode.rs`.** `resume-on-moveby` Decision 7 plans to delete it in a later cleanup. It stays
  one studio-only file. The cost: a new JS key still edits a file that all owners share.
- **A split of `consts.rs`.** It holds numbers that several places must agree on, and page 6 asks for a test
  that compares them with TypeScript.
- **A move of `engine.rs`, `core.rs` or `camera.rs`.**
- **A new test that guards the import rule.** Phase 5 checks it once. A permanent guard can be a later row.
- **The binding.** `packages/engine-binding` keeps its layout. Only one test file changes.
- **The deletion** of the road-frame paths, `spring.rs` or the `expr` parser.

---

## Open Questions

None. Tiger answered all six on 2026-11-28. The decisions and the retired options are in the Decision
section, "The six answers".

---

## Build record (the shared gate, base → final)

Base recorded before the first edit (branch `rfc/lib-split-by-owner`, base `5150930` on `main`
`0a860de`); tools: rustc **1.94.1** (the goldens' pin), wasm-pack 0.15.1, bun 1.3.10.

| Gate | Base | Final (after Phase 5) |
|---|---|---|
| `cargo test` (studio) | 334 passed / 0 failed | 334 / 0 |
| `cargo test --no-default-features` | 334 / 0 | 334 / 0 |
| goldens (`baseline_test`) | 6/6, no bless | 6/6, no bless |
| `cargo clippy --all-targets` | 10 warning lines | 10 (no new) |
| `bun test` | 33 / 0 | 33 / 0 |
| `test:wasm` (both flavors) | 55 / 0 | 55 / 0 |
| `.d.ts` / `.js` | byte-identical | `.js` byte-identical; each `.d.ts` differs by exactly ONE line — `Engine::dash_anchor`'s doc now names `layers/road.rs` (the gate's allowed doc-comment exception; proven by rebuilding the base tree and diffing) |
| core `.wasm` size | 271,850 B / 180,585 B | 272,050 B (+0.074 %) / 180,761 B (+0.097 %) |
| move proof | 0 delta at base | 4 code lines: 3 `crate::` path strings + the corrected `half_width` comment; 45 visibility items + the 2 `Reader` fields — each one a row of "What the split widens" |
| `tests/` | — | no change (45 path uses keep working through the root re-exports, OQ6 a) |

**One gate caught a defect and it was fixed in place (the T5′ self-loop).** Phase 5's import-rule grep
found `route/wire.rs` importing `contract::EngineConfig`: `write_route` reads the envelope's own
fields, so a route-owned copy closes a contract ↔ route cycle (PRINCIPLES.md §4). The placement fix is
move-only: `write_route` stays in the frame (`config_wire.rs`) beside `encode`; the ROUTE read side
stays in `route/wire.rs`. No signature changed.

**Review (2026-11-29, T8 by Tiger's order; track T waived).** The whole codebase on this branch was
reviewed and 11 findings were fixed on top of this build — 6 fail-loud defects (a NaN playhead, ±∞
through four validators, an unbounded polyline varint, an unbounded atlas grid, an unguarded Uint16
index cap, unenforced power-of-two images) and 5 craft items. The record:
`.claude/reviews/whole-codebase-063e3a5-claude-20261129.md`. The move proof's "only moved" claim holds
to `063e3a5`; the review's fixes are that file's diff, not this RFC's. Gates after: 339/339 both
flavors, goldens unblessed, clippy 0, bun 37, wasm 56, `.wasm`/`.js` byte-identical, `.d.ts` +3 doc
lines.

## Deferred comprehension questions (debt D)

The executive order of 2026-11-28 defers the comprehension gate over every phase. Each question here is
asked at its phase boundary and stays until Tiger answers it at review (`approved` needs `D = ∅`).

- **D16 (Phase 1).** In `base/consts.rs`, which `use` line was deleted together with `MOCK_SEGMENTS`,
  and which wrong-way import named in the Context section did that delete close?
- **D17 (Phase 2).** Which item does the `contract.rs` split widen, and which two callers force it?
- **D18 (Phase 3).** Which item does the `geometry.rs` split widen, and which two stores does it size?
- **D19 (Phase 4).** Why do the owner codecs reach the `Reader` through `pub(crate)` methods, and where
  does the whole `impl Reader` stay?
- **D20 (Phase 5).** Which ROUTE codec stayed in the frame, what does it read that no route-owned copy
  could, and which two-module cycle does that placement avoid?

---

## Constraints

- **Byte-identical, no bless.** A digest change is a defect (`PRINCIPLES.md` §11).
- **Whole `impl` in one file** (`DO_AND_DONTS.md`, "Decompose a large module";
  `feedback_whole_impl_one_file_over_by_concern_split.md`).
- **The `tests/` `pub` idiom stays** (`feedback_tests_folder_pub_idiom.md`).
- **The `studio` gates do not change** (Foundations §6).
- **Do not merge two parallel bodies.** The scenery and text codecs stay separate where they are separate
  today (`feedback_twin_boundary_dry_vs_relocate.md`).
- **Collisions.** `lib-world-objects` (row 5), `scene-wasm-handoff` (row 9) and `road-file` (row 10) write
  files that this RFC splits. `lib-route-camera` (row 6) writes `core.rs`, which does not move. The overlap
  there is `use` lines.

---

## Sub-tasks

**ST1 — the move proof (Phase 1 writes it).** A reader cannot check thousands of moved lines by eye. The
script makes the claim "only moved" testable.

1. Read every `.rs` file of `src/` at the base commit and in the working tree.
2. Drop `use` statements, `mod` lines, comment lines and blank lines. Keep the `mod` lines for the list in
   step 5.
3. Remove the words `pub`, `pub(crate)` and `pub(super)`, and the indent.
4. Sort the lines of each side, and compare the two lists.
5. Print a second list: each item and each module declaration whose visibility changed.

The first comparison must show only lines that the Build notes explain. The items in the second list must
match "What the split widens". The Build notes list its module declarations.

The proof does not check which module a line is in. The compiler and the goldens cover that.

**ST2 — module files.** Use one style. A folder `name/` has its module file `name.rs` beside it. There is
no `mod.rs`. `layers.rs`, `anim.rs`, `route.rs` and `base.rs` hold `mod` lines only. `layers/field.rs` holds
the struct and its whole `impl`, and `layers/field/` holds its other pieces.

---

## References

| Topic | File / URL |
|-------|-----------|
| The two seams this closes | `docs/architecture/06-coupling.md`, seams 4 and 5 |
| The module map today | `docs/architecture/02-engine-modules.md` |
| Sample table; the seam and the build flavors | `.claude/ENGINE_FOUNDATIONS.md` §3, §6 |
| No cycles; one reason to change; depend only on what you use; organise by feature | `PRINCIPLES.md` §4, §13, §15, §17 |
| Module placement is Tiger's call | `.claude/DO_AND_DONTS.md`, "Ask before deciding module placement" |
| The layer split that came before | `.claude/tasks/lib-core-and-layers.md` |
| The later cleanup | `~/works/interactive-resume/.claude/tasks/resume-on-moveby.md`, Decision 7 |
| The clearance rule | `.claude/tasks/_index.md` §4 (interactive-resume) |
| The frame and the readers | `packages/wasm-engine/src/config_wire.rs` (frame), `base/wire.rs`, and the per-owner `wire.rs` files |
| The error-code test | `packages/engine-binding/tests/errors.test.mts:22-30` |
| Prove the surface after a move | `.claude/DO_AND_DONTS.md`, "After refactoring `#[wasm_bindgen]`-exported code" |
