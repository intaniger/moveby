---
subject: roadside-field-f3-worktree
type: diff-plan (settle / M_review U5)
date: 2026-06-18
reconciles:
  - roadside-field-f3-worktree-claude-20260614.md   # track C
  - roadside-field-f3-worktree-tiger-20260614.md    # track T
verdict: SHIP WITH FIXES — force-land (B), Tiger's ruling 2026-06-18 (confirmed twice, true cost on the table)
status: PLAN — gates-green in the isolated worktree `ir-field-settle`; PRESENTED before any on-record apply (I.2e). Nothing on-record is touched yet.
---

# Settle diff-plan — roadside-field `M_review`

`reconcile (U3) → adjudicate (U4, Tiger) → settle (U5, this file)`. Derived in an **isolated worktree
off live HEAD** (`043eb83`), gates as oracle; the on-record tree is untouched until Tiger approves this plan.

## Reconcile result — the four buckets (I.2c)

| Bucket | Members | Disposition |
|--------|---------|-------------|
| **both flagged** | **∅** | The two reviews are **disjoint** — track-C = micro-craft, track-T = macro-structure/footprint. *That disjointness IS the I.1 signal*, not a void. |
| **only Claude** | C1–C7 | Tiger-adjudicated → C1·C2·C3·C4·C7 = defects (apply); **C5·C6 deferred** (co-resident / cross-cutting). |
| **only Tiger** | T-1…T-8 | Ground truth → **T-1/T-2/T-4/T-5/T-6** decomposition (force-land, B) + **T-3** width removal (apply); T-7/T-8 reviewed→no-change. |
| **severity conflict** | **∅** | Everything ADVISORY on both sides. |

## Gates (verified in `ir-field-settle`, honest accounting)

- **Rust (decomposed source):** `cargo test` **84/84** · `cargo clippy --all-targets` clean **except the pre-existing `real_world_test.rs:86 map_or`** (depth-test's co-resident, not this work).
- **Zero-drift evidence:** the **native property suite** — `field_uv_foreshortens_not_affine`, `field_corner_v_equals_the_track_geometry`, `inner_edge_corners_equal_the_road_edge_exactly` (watertight), `clip_lambda_*`, `dense_track_*` window-fit, the road merge/flash guards — all green. *(The `fill_*_buffer_is_byte_identical_to_*_buffer` guards prove `fill == alloc`; they share the moved `emit_into`, so the property suite is the real move-vs-HEAD check.)*
- **wasm-bindgen surface:** rebuilt `wasm-pack build --release --target bundler` in **both** trees → `dist/wasm_engine.d.ts` exported **signatures BYTE-IDENTICAL** HEAD vs decomposed (the Core-Principle-2 discharge for the 1300-line move — "verbatim, surface unchanged" proven, not asserted; wasm target compiles). The **only** `.d.ts` delta is a **JSDoc doc-comment added on `lerp`** (the T-8-reversal move below) — signature unchanged, non-breaking.
- **JS:** `tsc --noEmit` exit **0** · `bun test` **14/14** (GL-spy) — against the `@repo/wasm-engine` `.d.ts` now proven identical, so they hold.
- **`cargo fmt`:** **NOT run.** HEAD itself fails `cargo fmt --check` (90+ sites across committed `polyline.rs`/`track.rs`/all test files) — running fmt reproduces exactly the crate-wide churn track-T flagged out-of-scope. The change set touches **only** files I edited; the 4 untouched test files + `track.rs`/`polyline.rs` are left at HEAD.

## Change-set shape (source only; `target/**` build artifacts excluded)

```
 apps/web/app/page.tsx                       |   5 +-   C1 + T-3
 apps/web/tests/webgl-buffer-upload.test.mts |   5 +-   C7
 packages/engine-binding/src/webgl.ts        |   5 +-   C4
 packages/wasm-engine/src/consts.rs          |  +34     T-6 (strides)
 packages/wasm-engine/src/lib.rs             | -1322    → 68-line manifest
 packages/wasm-engine/src/contract.rs        | NEW ~280 T-1/T-4 (+T-3)
 packages/wasm-engine/src/engine.rs          | NEW  729 T-2 (whole impl)
 packages/wasm-engine/src/geometry.rs        | NEW ~186 leaves (+T-3, +lerp)
 packages/wasm-engine/src/utils.rs           | DELETED  lerp→geometry (T-8 reversal)
 packages/wasm-engine/src/test_ext.rs        | NEW  120 T-5 (EngineTestExt)
 packages/wasm-engine/tests/lib_test.rs      | 165 ++   EngineTestExt + T-3 + C2 + C3
 packages/wasm-engine/tests/depth_test.rs    |   1 +    EngineTestExt import
 packages/wasm-engine/tests/scenery_test.rs  |   1 +    EngineTestExt import
```

> **The full literal diff is the gates-green worktree** `ir-field-settle` (`git -C ../ir-field-settle diff` + the 4 new modules). The decomposition is **verbatim block-moves** (shell-extracted, bodies byte-preserved); this plan inlines the **behavioral / craft** diffs in full and *maps* the move (the `.d.ts`-identical + property-suite proof is the line-level guarantee).

---

## GROUP ① — source fixes

### ①.A — Decomposition (T-1 · T-2 · T-4 · T-5 · T-6), force-landed over the COMBINED field+objects `lib.rs`

`lib.rs` 1336→68 (manifest). The whole `impl Engine` stays in **one** file (`engine.rs`) — Tiger's settled
shape ([[feedback-whole-impl-one-file-over-by-concern-split]]); objects' scenery methods (`emit_scenery_into`,
`set_scenery`, `fill_scenery_and_view`, `refill_scenery`) are `impl Engine` members, so they move into
`engine.rs` too (this is *why* B is a hard write-write collision with in-flight objects — see ②/Apply).

| Module | Lines | Holds | ← live `lib.rs` |
|--------|------:|-------|-----------------|
| `lib.rs` | 68 | manifest: `mod` decls + flat `pub use` + the Notation legend. **Zero definitions.** | — |
| `engine.rs` | 729 | `struct Engine` + **whole inherent impl** (2 blocks: `#[wasm_bindgen]` + plain) | 454–880, prod methods of 968–1336 |
| `geometry.rs` | ~186 | pure free fns: `dash_anchor`·`field_tile_anchor`·`clip_lambda`·`emit_field_trapezoid`·`grid_cell_uv`·`max_window_floats`·`max_field_floats` **+ `lerp`** (T-8 reversal ↓) | 91–147, 432–450, 882–966, + `utils.rs` |
| `utils.rs` | **DELETED** | was a single-fn module (`lerp` only) → folded into `geometry.rs`; `mod utils;` dropped | — |
| `contract.rs` | ~280 | `Side`·`FieldSpan`·`EngineConfig`·`Sprite`·`SceneryObject`·`AtlasGrid`·`SceneryConfig`·`FieldError`·`SceneryError`·`resolve_and_validate_fields`·`validate_scenery` | 156–430 |
| `consts.rs` | +34 | + the 4 vertex-layout strides (**T-6**) | 58–89 |
| `test_ext.rs` | 120 | `pub trait EngineTestExt` — the **9** test-only methods (`demo`/`demo_with_fields`/`demo_with_scenery`, `vertex_buffer`/`field_buffer`/`scenery_buffer`, `fill_vertex_buffer`/`fill_field_buffer`/`fill_scenery_buffer`) (**T-5**, extended to scenery) | the test methods of both impl blocks |

**Visibility deltas** (only what cross-module / cross-crate-test reach now requires):
- `contract.rs`: `Side::signs`, `FieldError::code`, `SceneryError::code`, `EngineConfig`(+fields) → `pub(crate)`.
- `geometry.rs`: `emit_field_trapezoid`, `max_window_floats`, `max_field_floats` → `pub(crate)` (`max_window_quads` stays private).
- `engine.rs`: field `max_floats` + `from_samples`/`emit_into`/`refill`/`refill_field`/`refill_scenery`/`set_scenery`/`emit_field_into`/`emit_scenery_into` → `pub(crate)` (reached by `test_ext`).

**T-8 reversal (Tiger, settle 2026-06-18):** `lerp` moved `utils.rs` → `geometry.rs` (the lone domain-agnostic generic); **`utils.rs` eliminated** (`mod utils;` dropped, `engine.rs::sample()` rewired to `crate::geometry::lerp`). `#[wasm_bindgen]` kept ⇒ signature-identical `.d.ts` (+1 JSDoc only). Reverses the original T-8 "keep utils separate" verdict — recorded in track-T § "T-8 reversal".

The manifest (`lib.rs`) — re-exports keep every crate-path the `tests/` + JS surface used resolving, so test churn is limited to **one** `use wasm_engine::EngineTestExt;` per real consumer:

```rust
//! wasm-engine — Architecture B pseudo-3D road renderer (project in Rust, pass-through vertex shader).
//! Thin manifest: module declarations + the flat `pub use` re-exports `tests/` and the JS surface reach
//! by crate path. Every definition lives in a module below ...

// ── Notation ──  [the crate-root legend, moved verbatim from the old lib.rs head]

pub mod camera; pub mod consts; pub mod contract; mod engine; pub mod geometry;
pub mod polyline; pub mod test_ext; pub mod track; mod utils; pub mod vec;

pub use consts::{FIELD_FLOATS_PER_VERTEX, FLOATS_PER_VERTEX, SCENERY_FLOATS_PER_VERTEX, VERTS_PER_SEGMENT};
pub use contract::{AtlasGrid, FieldError, FieldSpan, SceneryConfig, SceneryError, SceneryObject, Side, Sprite, resolve_and_validate_fields, validate_scenery};
pub use engine::Engine;
pub use geometry::{clip_lambda, dash_anchor, field_tile_anchor, grid_cell_uv};
pub use test_ext::EngineTestExt;
```

Test wiring (mechanical): `+ use wasm_engine::EngineTestExt;` in `lib_test.rs`, `depth_test.rs`, `scenery_test.rs`
(the only 3 files that call the moved API; the other 4 test files have **0** call sites → untouched).

### ①.B — T-3: remove `FieldSpan.width` (auto-width ∞ only; the one contract change)

Drops the `width` *argument*, not the geometry: `clip_lambda(cz, dot_f)` = `λ_near.min(λ_cap).max(0)` was
already the only tested (∞) path; the live demo passed `width: Infinity`. E-table → E1/E2/E4.

- `contract.rs`: `FieldSpan.width` field gone · `FieldError::Width` + `"FIELD_WIDTH"` gone · E3 block gone.
- `geometry.rs`: `clip_lambda`/`emit_field_trapezoid` lose the `width` param + plumbing.
- `engine.rs`: `emit_field_into` drops the `span.width` arg.
- `lib_test.rs`: `e3_rejects_…` **deleted**; `end_null_…` trimmed (no width assert); `span()`/`engine_with_field` lose the param; **the `clip_lambda` test's finite-width case → a depth-far-cap case** (`clip_lambda(100.0, 0.5)==120.5`) — the one real coverage change, the ∞ tests stay the λ-clip coverage.

```diff
--- a/apps/web/app/page.tsx
+++ b/apps/web/app/page.tsx
@@ ENGINE_ERRORS @@
-  FIELD_WIDTH:
-    "A field span width must be > 0 m (Infinity = auto-width is allowed).",
@@ demo field span @@
-            width: Infinity,
```

### ①.C — track-C fixes (C1 · C2 · C3 · C4 · C7)

**C1** — `from_parts` empty-track: English prose in `.wasm` → stable code `TRACK_EMPTY` (+ JS translation). The keeper (user-visible, the stable-code-seam rule):
```diff
--- a/packages/wasm-engine/src/engine.rs   (was lib.rs:771)
@@ fn from_parts @@
         if samples.is_empty() {
-            return Err(JsError::new(
-                "from_parts: encoded polyline decoded to an empty track",
-            ));
+            // Short STABLE code, no .wasm prose (apps/web translates it, like ELEV_MISMATCH).
+            return Err(JsError::new("TRACK_EMPTY"));
         }
--- a/apps/web/app/page.tsx
@@ ENGINE_ERRORS @@   (after ELEV_MISMATCH)
+  TRACK_EMPTY:
+    "The encoded polyline decoded to an empty track (need at least 2 points).",
```
**C2** — `lib_test.rs` magic `f[27]`/`f[29]` → named stride slices (`&f[5*FIELD_FLOATS_PER_VERTEX..]`), both the `field_uv` and `field_corner` tests.
**C3** — `lib_test.rs` the duplicated densest-window two-pointer sweep (road + field guards) → one `densest_window_start(&[TrackPoint])` helper. *(track-C's proposed helper returned `usize` but the road guard also used `max_count` in its debug `println!` — applied correctly: helper returns the start index, the stale `max_count={…}` dropped from the debug line.)*
**C4** — `webgl.ts:646` `renderField` `const STRIDE = 5 * FLOAT` → named `FIELD_FLOATS_PER_VERTEX = 5` (road-path idiom). **The `:701` `renderScenery` twin is roadside-objects' — left untouched.**
```diff
--- a/packages/engine-binding/src/webgl.ts
@@ renderField @@
-    const STRIDE = 5 * FLOAT;
+    const FIELD_FLOATS_PER_VERTEX = 5;
+    const STRIDE = FIELD_FLOATS_PER_VERTEX * FLOAT;
```
**C7** — `test.mts:73` misleading anisotropy comment (claimed `setFieldTexture` probes `EXT_texture_filter_anisotropic` / reaches `texParameterf` — it does neither) → forward-pointer to the reserved follow-up.

### Deferred — NOT in this settle (provenance-tagged)

| Item | Why deferred | Routes to |
|------|--------------|-----------|
| **C5** `depthNdc` GLSL DRY | remedy collides depth-test's `shader` lock (owns the road copy `webgl.ts:49` + open track-T `depth.rs` finding) **and** spans objects' 3rd copy `:187` | depth-test settle / cross-cutting shader-DRY |
| **C6** commented-out `// …step(…)` | the road **dash** stripe — adjustable-dash's (LANDED) | adjustable-dash residue, or leave (Tiger) |
| `webgl.ts:701` STRIDE twin · shader `:187` `depthNdc` twin | **roadside-objects'** code | objects' M_review settle (the W3 reconcile) |

---

## GROUP ② — calibration harvest (generalizable-only)

1. **New `feedback_*`:** *a structural refactor reviewed/applied off-record against a stale base must be re-collision-checked against the live board at settle* — generalizes [[feedback-rederive-superseded-finding-against-live-code]] from superseded-*targets* to **stale-base-refactor-vs-live-locks**. The exhibit: track-T's spike was built against the 937-line **field-only** `lib.rs` (forked at `dea0100`); live `lib.rs` is 1336 (roadside-objects added ~400 lines into the same `impl Engine` blocks), so force-land was a **hand re-derivation of the combined tree**, not "apply the green spike."
2. **No Part-III delta (logged):** the track-C(craft) vs track-T(structure) disjointness is the two-track machine working as designed (I.1 — Tiger's structural lens is exactly what track-T exists to surface), **not** a reviewer deficiency. No do-not-flag / checklist edit.

---

## Apply plan (on Tiger's go-ahead — NOT before)

1. **Copy source** files from `ir-field-settle` → main tree (the 4 new modules + the 8 modified source/test/tsx/ts files; **exclude `target/**`**).
2. **Re-run gates** in the main tree: `cargo test` + `clippy` + `wasm-pack build` (+ `.d.ts` re-diff) + `tsc` + `bun test`.
3. **Amend `roadside-field.md`** for T-3 (§3.2 shape · §5 drop E3 · examples) — the worktree spike did not.
4. **Register** `roadside-field-f3-worktree-{claude,tiger}-20260614.md` + this diff-plan in `reviews/_index.md` (no 2026-06-14/06-18 section yet).
5. **Board:** `roadside-field` stays `in-review` until **T9** (Tiger approve ∧ `D=∅`); note the objects-rebase obligation (objects' committed tree + its 10 unresolved simplify candidates re-derive onto the new module layout — the accepted B cascade).
6. **②:** write the `feedback_*` file + MEMORY.md pointer; log the no-Part-III-delta.

**Then `Ship` (post-`approved`):** ① feature commit + ② review-harvest commit (the two-commit split, I.2e).
