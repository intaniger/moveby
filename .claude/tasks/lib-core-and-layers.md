# Task: lib-core-and-layers — split the one `Engine` struct into a core and one struct per layer

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Summary

Tiger decided to split the engine by layer, composable by the developer, WebAssembly included
(decision 3). Today one `Engine` struct holds the state of every layer, and one function validates and
connects all of them. This RFC moves that state into a `Core` struct and four layer structs: `RoadLayer`,
`FieldLayer`, `SceneryLayer` and `TextLayer`. Each new struct keeps its whole `impl` in its own file.
`Engine` stays as the one `#[wasm_bindgen]` façade, with the same JS surface. Every frame stays
byte-identical: the `lib-baseline-gate` digests must not change. The cost is a large, mechanical diff:
about 1 800 lines of `engine.rs` move, and about 70 test lines that write `engine.position` or
`engine.time` change their path.

---

## Context

**What the code shows** ([04-core-and-layers.md](~/works/interactive-resume/docs/engine-library/04-core-and-layers.md), map
§10.1). The layers already act on their own. The field, scenery and text emit code reads only core
state (`samples`, `position`, `time`, `camera_at`, `visible_window`) and its own fields. Scenery and text
have no code reference to each other. They are tied together by file layout only:

```
  engine.rs (1 791 lines)
  ┌──────────────────────────────────────────────────────────────────────────────────┐
  │ struct Engine   30 fields, four groups                         engine.rs:37-160   │
  │   core:     position · time · velocity · aspect · paused · samples                │
  │   road:     vbuf · max_floats                                                     │
  │   field:    field_spans · field_vbuf · field_ranges · field_atlas_ranges · …      │
  │   scenery:  scenery · scenery_vbuf · scenery_triggers · max_s_displacement · …    │
  │   text:     text · text_vbuf · text_ranges · text_max_s_displacement · …          │
  │ from_parts        validates and builds every layer              engine.rs:762      │
  │ emit_into (road)  601 · emit_field_into 1083 · emit_scenery_into 1232 ·           │
  │ emit_text_into 1603 · resolve_prop 1493 · resolve_text_prop 1567                  │
  └──────────────────────────────────────────────────────────────────────────────────┘
```

**The seam macro.** `zero_copy_pass!` (`macros.rs:15-102`) expands to one `#[wasm_bindgen] impl Engine`
block per pass. It reads `self.$vbuf`, `self.$ranges` and `self.$max` as fields of `Engine`. It is
invoked four times at `engine.rs:240-270`. A macro call inside an `impl` is rejected by `#[wasm_bindgen]`.
A macro that expands to a whole `#[wasm_bindgen] impl` is accepted (wasm-bindgen#3707;
`feedback_macro_expands_to_wasm_bindgen_impl.md`).

**Tests reach fields directly.** `Engine` fields are `#[wasm_bindgen(skip)] pub` so that `tests/` can
read and write them (`engine.rs:39-150`; `feedback_tests_folder_pub_idiom.md`). About 70 test lines write
`position` or `time`. More lines read `samples`, `scenery_triggers` and the buffers.

**Foundations.** The split moves the camera and projection queries without a change (§1, §2). The core in
this RFC is still the road-relative model of §4: state is `(s, lateral)`, and a world position comes from
`sample(s)`. The per-pass buffers keep the seam contract of §6: "full size at construction; a fill never
allocates".

---

## Decision

1. **Five structs, one file each.** `core.rs` holds `Core`. `road_layer.rs`, `field_layer.rs`,
   `scenery_layer.rs` and `text_layer.rs` hold one layer each. Each struct keeps its whole `impl` in its
   own file. This follows the settled rule: do not scatter one struct's `impl`; making new structs is
   allowed (`feedback_whole_impl_one_file_over_by_concern_split.md`).
2. **`Engine` stays the façade.** It holds `core: Core`, `road: RoadLayer`, and
   `field: Option<FieldLayer>`, `scenery: Option<SceneryLayer>`, `text: Option<TextLayer>`. Its
   `#[wasm_bindgen]` methods keep their names, signatures and order. The JS surface does not change.
3. **A layer reads the core, never another layer.** Each emit function takes `&Core` and its own buffer.
   A layer struct has no field of another layer's type. The compiler enforces "no layer reaches another"
   only across crates. Inside one crate, a review checks it (decision 31).
4. **The core is today's shared state.** It holds the sample table, the position, the time, the
   velocity, the pause flag and the aspect. The route stays in the core for good, because the camera
   follows it (decisions 25, 28). `lib-world-objects` moves objects out of the road frame, and
   `lib-route-camera` removes the integrator. This RFC only moves code, so the digests stay the same.
5. **The `RoadLayer` always exists in Rust.** Every track has a route. Whether a page draws the road is
   `lib-layer-composer`'s list.
6. **`zero_copy_pass!` takes the layer path.** It gains a `$layer` argument and reads
   `self.$layer.$vbuf`. For an optional layer, the fill on an absent layer returns an empty view, as
   today's code does when `scenery` is `None`.

### The shape after the split

```
  #[wasm_bindgen] Engine (engine.rs)   ── the façade: construction + the JS methods, delegating
     │
     ├── core: Core (core.rs)           samples · position · time · velocity · paused · aspect
     │      queries: sample · camera_at · visible_window · horizon_ndc_y · sky_parallax ·
     │               camera_basis · camera_depth · depth_bounds · near_plane
     │
     ├── road: RoadLayer (road_layer.rs)            vbuf · max_floats · emit(&Core) · dash_anchor(&Core)
     ├── field: Option<FieldLayer> (field_layer.rs) spans · atlas · vbuf · ranges · emit(&Core)
     ├── scenery: Option<SceneryLayer> (scenery_layer.rs)  config · triggers · vbuf · emit(&Core)
     └── text: Option<TextLayer> (text_layer.rs)    data · vbuf · ranges · emit(&Core)

  construction (from_parts), in the order the checks run:
     lanes (L-codes) ─► integrate ─► Core::new(samples, velocity)
       ─► field spans (E1–E4)
       ─► SceneryLayer::new(&core, config)?     (O-codes)
       ─► TextLayer::new(&core, config)?        (T-codes)
       ─► field atlas check (E5/E6)
       ─► RoadLayer::new(&core) · FieldLayer::new(&core, spans, atlas) → Option
```

The validation order stays the same as before the split. So a config with two faults reports the same
code. An error keeps its code. The field checks are not in `FieldLayer::new`: E5/E6 runs after text, and it
runs for an atlas that has no span. Lanes shape the sample table, so they run before the core exists.

---

## Architecture / Design

### Options considered

| Option | What it costs | Verdict |
|---|---|---|
| **New structs, one file each, inside one crate (chosen)** | a review, not the compiler, keeps layers apart | smallest step; easy to reverse; crates stay possible later |
| A Cargo workspace with one crate per layer | a crate boundary per layer; the core must become a public API; `#[wasm_bindgen]` across crates; more build setup | Not now (decision 31). It can follow this RFC without new churn, because the file split is the same. |
| Keep one struct, split `impl Engine` by concern across files | none | rejected by the settled rule: one struct's `impl` stays in one file |
| Trait objects (`Vec<Box<dyn Layer>>`) | dynamic dispatch per frame; the layers have different inputs (atlas, font) | no gain. The set of layers is fixed. |

### Moving the time triggers

`arm_time_triggers` (`engine.rs:914`) and `reconcile_time_triggers` (`engine.rs:952`) read the core's
`position` and `time`, and write the scenery's `scenery_triggers`. After the split they become
`SceneryLayer::arm(&mut self, core: &Core)` and `SceneryLayer::reconcile(&mut self, core: &Core)`. The
façade calls them from `update` and `seek`, in the same order as today. Text has its own displacement
bound (`text_max_s_displacement`) but no triggers.

### What changes in `tests/`

The path changes: `engine.position` becomes `engine.core.position`, and `engine.scenery_triggers`
becomes `engine.scenery.as_ref().unwrap().triggers`. Phase 1 changes the core paths. Each later phase
changes its own layer's paths. No assertion changes. A test that needs a new assertion is a sign that
behaviour changed, and the phase stops.

---

## Implementation Plan

Every phase has the same objective gate: `lib-baseline-gate` is green with **no bless**, and
`cargo test`, `cargo test --no-default-features`, `cargo clippy` (no new warnings), and
`bun run build:stable` all pass.

### Phase 1 — `Core`

1. Create `core.rs` with `Core`: `samples`, `position`, `time`, `velocity`, `paused`, `aspect`.
2. Move these queries into `impl Core`, without a change in their bodies: `sample` (`engine.rs:1697`),
   `camera_at` (749), `visible_window` (584), `horizon_ndc_y` (497), `sky_parallax` (544),
   `camera_basis` (453), `camera_depth` (468), `depth_bounds` (432), `near_plane` (486).
3. `Engine` holds `core: Core`. Its `#[wasm_bindgen]` getters delegate.
4. Change the core field paths in `tests/`.
5. **Test gate (objective):** the shared gate above.
6. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:1`.

### Phase 2 — `RoadLayer` and `FieldLayer`

1. Move `vbuf`, `max_floats`, `emit_into` (601) and `dash_anchor` (476) into `road_layer.rs`.
2. Move the field fields, `emit_field_into` (1083) and the field range getters into `field_layer.rs`.
   `field` becomes `Option<FieldLayer>`: `None` when the track has no field spans.
3. Give `zero_copy_pass!` its `$layer` argument. Update the four invocations.
4. **Test gate (objective):** the shared gate above. The GL-spy test (this repository's copy,
   `packages/engine-binding/tests/webgl-buffer-upload.test.mts`, from `moveby-bootstrap`) is green under
   `bun test`.
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:2`.

### Phase 3 — `SceneryLayer`

1. Move `set_scenery` (835), `PropTriggers` (166), the arm/reconcile pair, `resolve_prop` (1493) and
   `emit_scenery_into` (1232) into `scenery_layer.rs`.
2. Add `SceneryLayer::new(&Core, SceneryConfig) -> Result<Self, …>`. Keep the O-codes.
3. **Test gate (objective):** the shared gate above.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:3`.

### Phase 4 — `TextLayer` and the construction path

1. Move `set_text` (1009), `TextData`, `resolve_text_prop` (1567) and `emit_text_into` (1603) into
   `text_layer.rs`.
2. Rewrite `from_parts` (762) as the construction sequence in the Decision. Keep the validation order
   and every error code.
3. Check by `grep` that no layer file names another layer's type.
4. **Test gate (objective):** the shared gate above. The `grep` check finds no cross-layer reference.
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:4`.

---

## Requirements

### Functional

- [x] The five structs exist, one file each, each with its whole `impl`.
- [x] The JS surface of `Engine` is unchanged: the same names, signatures and order in the generated
      `dist/wasm_engine.d.ts` and `dist-core/wasm_engine.d.ts`. One doc comment changed (`near_plane`).
- [x] Every error code and its trigger are unchanged.

### Non-functional

- [x] `lib-baseline-gate` stays green with no bless, after every phase.
- [x] The shipped core `.wasm` size changes by less than 1 % (144 469 B raw today,
      [technical/wasm-size.md](~/works/interactive-resume/docs/engine-library/technical/wasm-size.md)).

---

## Non-goals

- **The JS side.** The passes and `SceneRenderer` do not change. `lib-layer-composer` changes them.
- **The wire format.** `lib-tagged-track` changes it.
- **The frame.** Objects stay in the road frame. `lib-world-objects` changes that; `lib-route-camera` adds
  the camera's offsets.
- **Removing the integrator** (`update`'s `position += velocity·dt`, `engine.rs:385-392`).
  `lib-route-camera` removes it.
- **Renaming error codes or messages.** `lib-layer-composer` moves the messages.

---

## Open Questions

*None.* Modules in one crate (decision 31).

---

## Constraints

- **Byte-identical, no bless.** This RFC moves code. A digest change is a defect.
- **Whole `impl` in one file** (`feedback_whole_impl_one_file_over_by_concern_split.md`).
- **The `tests/` `pub` idiom stays** (`feedback_tests_folder_pub_idiom.md`): fields stay
  `#[wasm_bindgen(skip)] pub` where tests read them.
- **The macro expands to a whole `#[wasm_bindgen] impl`** (`feedback_macro_expands_to_wasm_bindgen_impl.md`).
- **No `dead_code` suppression** (`feedback_collaboration_session_20260604.md`).
- **No collision with the feature board** (decision 54). The two repositories share no files. The text port
  of `project-in-shader` is drift (board §4). It is not part of this RFC.

---

## Sub-tasks

**ST1 — the macro change (Phase 2).**

```rust
// before: self.$vbuf            after: self.$layer.$vbuf
zero_copy_pass!(road, max_draw_bytes, fill_and_view, refill, vbuf, max_floats, emit, "…");
```

For an optional layer, the `$fill` body becomes `match &mut self.$layer { Some(l) => …, None => empty }`.
The empty case returns `Float32Array::view(&[])`, as an absent scenery does today.

**ST2 — a layer's emit signature.**

```rust
impl SceneryLayer {
    pub(crate) fn emit(&self, core: &Core, buf: &mut Vec<f32>) { /* body of emit_scenery_into */ }
}
```

The body changes `self.position` to `core.position` and `self.sample(s)` to `core.sample(s)`. Nothing
else changes.

---

## Build notes

**Base (2026-11-28, before any engine edit).** `cargo test`: 320 passed in both flavors. Clippy: 7
warnings (in `engine.rs`, `macros.rs` and `tests/real_world_test.rs`). Core `.wasm`: 144 469 bytes. Wasm
tests in node: the default flavor has 1 failure, `shape_expr_rejects_at_the_decode_boundary`. It expects a
64-token cap, and `expr.rs:51` says 2 048. This RFC does not touch it.

**Pins added before the move.** The gate's two tracks both declare a field and scenery, so it never sees an
absent layer. `tests/absent_layer_test.rs` and `tests/absent_layer_wasm_test.rs` pin the empty answers of
an absent layer and the order in which `from_parts` reports two faults.

**Phase 1 (2026-11-28).** `core.rs` holds `Core`. Gate green: 322 passed in both flavors, the goldens
unchanged, `.d.ts` and `.js` byte-identical in both flavors, core `.wasm` 144 406 bytes (−0.04 %), the
same clippy warnings and wasm results as the base.

- `Core` also took `track_length`, the transport setters, `advance` and `seek`, so `Engine` writes no core
  field. The pause check stays in `Engine::update`, because a paused tick also arms no time animation.
- No test pinned that rule. With the check moved into `advance`, all 321 tests passed.
  `a_paused_update_arms_no_time_animation` pins it now.
- `Engine::sample` stays, and delegates. The tests call it.
- `engine.rs` is rustfmt-formatted. It had 4 hunks of drift before.

**Phase 2 (2026-11-28).** `road_layer.rs` and `field_layer.rs`. Gate green: 322 passed in both flavors,
the goldens unchanged, `.d.ts` and `.js` byte-identical, core `.wasm` 144 576 bytes (+0.07 %), same clippy
and wasm results. The GL spy: 14 pass, and `tsc` is green.

- `zero_copy_pass!` has two layer forms. `required road` reads `self.road`. `optional field […]` answers 0,
  does nothing, or returns an empty view when the layer is absent.
- `FieldLayer::new` returns `Option` and cannot fail. The field checks stay in `from_parts`, at their old
  positions: E1–E4 first, and E5/E6 after text. The Decision's diagram puts E1–E5 together. That order
  would change which error a config with two faults reports. And E6 must run for an atlas with no spans,
  where there is no field layer.
- The field emit's "no spans, return" check is gone, because the layer exists only with a span.
- The layer's fields lost their `field_` prefix (`spans`, `vbuf`, `ranges`, `atlas_ranges`, `max_floats`,
  `atlas`).

**Phase 3 (2026-11-28).** `scenery_layer.rs`. Gate green: 322 passed in both flavors, the goldens
unchanged, core `.wasm` 145 422 bytes (+0.66 %), same clippy and wasm results. `.js` is byte-identical.
`.d.ts` differs in one line of one doc comment: `near_plane` named `emit_scenery_into`, and now names
`SceneryLayer::emit`.

- `SceneryLayer::new` validates (O-codes) and sizes every per-object store. `set_scenery` is gone.
- `from_parts` now builds the `Core` first, because a layer is checked against it. `from_samples` became
  `from_core`. The checks keep their order.
- The time-trigger pair is `SceneryLayer::arm` and `SceneryLayer::reconcile`.

**Phase 4 (2026-11-28).** `text_layer.rs`, and `from_parts` as the sequence in the Decision. Gate green: 322
passed in both flavors, the goldens unchanged, core `.wasm` 145 524 bytes (+0.73 %), same clippy and wasm
results. No layer file names another layer's type. The GL spy: 14 pass, and `tsc` is green.

- `engine.rs` went from 1 791 lines to 419.
- The gate's buffer test now reaches the text buffer through `Option`, because `home` has no text layer.
- Two comments were wrong before this RFC, and still are (`text_layer.rs`): a label's quads are laid out at
  `1 / lineHeight`, not at `height_m / lineHeight`; and a draw range holds 5 numbers, not 6 with a `group`.

**Deferred comprehension questions (debt D).** Tiger deferred them by executive order on 2026-11-28.
`approved` needs every one passed.

- **D5 (Phase 1).** Move the pause check from `Engine::update` into `Core::advance`. A track is paused from
  the start. What does its first `update` now do that it did not do before, and why?
- **D6 (Phase 2).** A config declares `fieldsAtlas` with `cols: 0` and no field span. Does it build? Name
  the function that decides, and say why `FieldLayer::new` cannot be that function.
- **D7 (Phase 3).** A time animation is armed. The caller pauses, seeks back before the trigger, then calls
  `update`. What does the slot hold, and which two functions decide it?
- **D8 (Phase 4).** A config has a bad scenery sprite and a font page with no width. Which code does the
  constructor throw? Which line of `from_parts` would you move to get the other one?

---

## References

| Topic | File / URL |
|-------|-----------|
| The split and its cost | `docs/engine-library/04-core-and-layers.md`; map §10.1–10.3 |
| Decisions 3 and 17 | `docs/engine-library/10-decisions.md` |
| The struct and the builder | `packages/wasm-engine/src/engine.rs:37-160`, `:762` |
| The seam macro | `packages/wasm-engine/src/macros.rs:15-102`; invocations `engine.rs:240-270` |
| Road-relative model; the seam | `.claude/ENGINE_FOUNDATIONS.md` §1, §2, §4, §6 |
| Hide the representation; one level per fn | `PRINCIPLES.md` §10, §25 |
| The gate | `.claude/tasks/lib-baseline-gate.md` |
