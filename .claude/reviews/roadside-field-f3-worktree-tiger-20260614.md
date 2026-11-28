---
reviewer: tiger
subject: roadside-field-f3-worktree
date: 2026-06-14
status: COMPLETE — findings T-1…T-6 settled and validated by an OFF-RECORD apply-spike (worktree `ir-field-reviews` @ detached `a05b1d5`, NOT committed). Tiger approved the design 2026-06-18 ("it's sounds now").
verdict: SHIP WITH FIXES — the F3 changeset's geometry is sound (no defects); the review produced 6 ADVISORY refactors (module decomposition + a public-contract reduction), all applied off-record and green — 72 tests, clippy clean, fmt clean — plus T-7 (a DRY review that landed on NO change). Reconcile vs track-C → settle → commit when on-record.
paired_with: roadside-field-f3-worktree-claude-20260614.md
---

<!--
  Track-T report — Tiger's INDEPENDENT review (CODE_REVIEW.md Part I, track T) of the
  roadside-field-f3-worktree changeset (the roadside-field RFC: F1 construction-config constructor +
  F2 field emit + F3 textured field render + horizon backstop; landed on `a05b1d5`).

  Every FINDING, SEVERITY, DISPOSITION, and the VERDICT here are TIGER'S (CODE_REVIEW.md I.2h). The
  six findings were staked interactively across the 2026-06-17/18 companion session; Claude supplies
  the explicitly-marked grounding + the apply-spike that validated them.

  IMPORTANT — these findings are NOT defects in F3. F3's geometry came back clean. They are a set of
  ADVISORY structural refactors (module decomposition + the width-knob removal). They were APPLIED
  OFF-RECORD in the `ir-field-reviews` worktree (detached HEAD @ a05b1d5) as an experiment to "see how
  it goes" — gates re-run green at every step — but NOTHING is committed. The on-record path is still
  reconcile-vs-track-C → settle → commit. The design evolved twice mid-experiment (see "Design
  evolution" below); this file records the SETTLED end state Tiger approved, with the dead branches
  noted so the journey is honest.
-->

## Track-T report — settled

**Scope** — the `roadside-field-f3-worktree` changeset (the roadside-field RFC). Touched files:
`packages/wasm-engine/src/lib.rs`, `packages/wasm-engine/tests/lib_test.rs`,
`packages/engine-binding/src/webgl.ts`, `apps/web/app/page.tsx`,
`apps/web/tests/webgl-buffer-upload.test.mts`. Build/config excluded. Lens: does this fit *this*
renderer.

_Grounding (Claude, objective):_ F3's riskiest geometry — the field trapezoid emit, perspective-UV
foreshortening (`uScaled/vScaled ÷ scale`), the λ-clip, the horizon backstop's NDC math — was the
by-construction target; **no correctness finding emerged**. The six findings are all structural /
footprint. Co-resident caveat still holds: `lib.rs`/`webgl.ts`/`page.tsx`/`lib_test.rs` are shared by
several in-review RFCs — these findings touch only roadside-field's own additions.

---

## The settled architecture (what the experiment landed on)

The engine crate went from one ~937-line `lib.rs` (8 jobs in one file) to a thin manifest + cohesive
modules, **with the whole `impl Engine` kept in ONE file**:

```
src/lib.rs       24   manifest only — `mod` decls + `pub use` re-exports. Zero definitions.
src/engine.rs   549   `struct Engine` + its WHOLE inherent impl (2 blocks: #[wasm_bindgen] + plain)
src/geometry.rs 158   pure free fns: dash_anchor · field_tile_anchor · clip_lambda
                      · emit_field_trapezoid · max_window_quads/floats · max_field_floats
src/contract.rs 142   Side · FieldSpan · EngineConfig · FieldError · resolve_and_validate_fields
src/consts.rs   ~190  all constants — now incl. the vertex-layout strides (T-6)
src/test_ext.rs  92   EngineTestExt — the test-only Engine API behind one trait
```

**`impl Engine` fragmentation: 8 blocks / 5 files → 2 blocks / 1 file (`engine.rs`).**

---

**Findings (Tiger) — final; T-1…T-6 applied off-record and green, T-7/T-8 reviewed → no change**

| # | Principle · severity | Disposition (settled) | Status |
|---|---|---|---|
| **T-1** | module cohesion / SRP · `[ADVISORY]` | Extract the field model out of `lib.rs`. **Evolved → folded into T-4** (`contract.rs`): the field model *is* the construction schema, so it didn't get its own `field.rs`. | ✅ applied (as contract.rs) |
| **T-2** | module cohesion / SRP · `[ADVISORY]` | Decompose the 937-line `lib.rs`. **Evolved** (Tiger, mid-experiment): the first cut split `impl Engine` *by concern* across `emit`/`buffer`/`construct` — Tiger rejected the scattered impl ("one struct can have a large impl in one file; just move the non-impl out"). **Settled: keep the whole `impl Engine` in `engine.rs`; extract only the leaves** — pure free fns → `geometry.rs`, types → `contract.rs`, consts → `consts.rs`. | ✅ applied (engine.rs + geometry.rs) |
| **T-3** | footprint / YAGNI · `[ADVISORY]` | Remove `FieldSpan.width`; every span is **auto-width ∞** (`λ = min(λ_near, λ_cap)`). Public-contract reduction: drops the E3 rule + the `FIELD_WIDTH` code. | ✅ applied (RFC text amend still TODO — see notes) |
| **T-4** | module cohesion / SRP · `[ADVISORY]` | Group the construction-parameter schema (`EngineConfig`, `FieldSpan`, `Side`) **+ its validation** (`FieldError`, `resolve_and_validate_fields`) into one module. **Name: `contract.rs`** (chosen over `schema`/`config` — matches the RFC's "engine-scenery-field.v1 contract"). Absorbs T-1. | ✅ applied |
| **T-5** | footprint / API segregation · `[ADVISORY]` | Move the six test-only, JS-unused methods (`demo`, `demo_with_fields`, `vertex_buffer`, `field_buffer`, `fill_vertex_buffer`, `fill_field_buffer`) behind one `pub trait EngineTestExt` (option **a**: trait kept; the ~5 internals it reaches stay `pub(crate)`). | ✅ applied |
| **T-6** | const ownership · `[ADVISORY]` | The vertex-layout strides (`FLOATS_PER_VERTEX`, `FIELD_FLOATS_PER_VERTEX`, `VERTS_PER_SEGMENT`) don't belong in the thin `lib.rs` — move to `consts.rs` (where every other const lives) and import via `wasm_engine::consts::`, consistent with the rest. | ✅ applied |
| **T-7** | DRY / §20 name-the-combination · `[ADVISORY]` | Reviewed whether `emit_field_trapezoid` and `Engine::emit_into` share a body worth merging into one fn. **Verdict: do NOT merge** — corner acquisition is *dependency-chained* in the field path (project inner → derive λ via `clip_lambda` → project outer, with an early-out) vs *independent/batched* in the road path, plus an altitude mismatch (road owns the window loop; field is one strip-side). The only true overlap is the 6-vertex quad **winding** `(b_a, b_b, t_b, b_a, t_b, t_a)`. A `push_quad(&[f32]×4)` winding helper was considered (byte-identical — the doubled corners carry identical args — and width-agnostic, so no stride coupling) but **declined (Tiger, 2026-06-18)**: 12 trivial, already-commented lines at 2 sites; extraction trades call-site locality (Core Principle 2) for a remote helper, and the two windings are *independent contracts* (road L/R vs field inner/outer columns) that only coincide today. | ⚪ reviewed — no change |
| **T-8** | module taxonomy · `[ADVISORY]` | Reviewed whether `geometry.rs` is "more of a `utils.rs`". **Verdict: keep separate — different in KIND** (Tiger, 2026-06-18). `utils.rs` is domain-AGNOSTIC generic math (a single `#[wasm_bindgen] lerp`); `geometry.rs` is domain-SPECIFIC engine free fns (dash/tile anchors, `clip_lambda`, `emit_field_trapezoid`, the `max_*` sizing) coupled to `TrackPoint`/`Camera`/`consts`. Folding domain logic into the generic `utils` bucket is the junk-drawer anti-pattern; `geometry` follows the domain-named convention (`track`/`camera`/`vec`/`contract`), `utils` is the deliberate generic exception. *(Minor: "geometry" loosely spans anchors/field-clip/sizing — a future naming nicety, not a utils merge.)* | ↩ **REVERSED at settle** (Tiger, 2026-06-18) — see "T-8 reversal" below |

---

### T-3 detail — `width` removal (the one contract change)

**Soundness:** `clip_lambda(cz, dot_f, ∞)` = `λ_near.min(λ_cap).max(0)` — already the tested auto-width
path. Forcing ∞ deletes the `width` *argument*, not the geometry. **What changed:**
- Rust: `FieldSpan.width` gone; `FieldError::Width` + `"FIELD_WIDTH"` gone (E-table = E1/E2/E4); E3
  block gone; `clip_lambda(cz, dot_f)`; `emit_field_trapezoid`/`emit_field_into` width plumbing gone.
- TS: `page.tsx:15` `FIELD_WIDTH` message removed. **(No TS `FieldSpan` interface exists** — `page.tsx`
  passes only `polyline` + `elevation` to `new Engine({…})`, no `fields` — so the TS surface was just
  that one error string.)
- Tests: `e3_rejects_…` deleted; `end_null_…` trimmed; `span()`/`engine_with_field` lose the param;
  the `clip_lambda` test's **finite-width-wins case was replaced** by a depth-far-cap case (the one
  real coverage change — the finite-width branch is *deleted*, not orphaned; the ∞ tests remain the
  sole λ-clip coverage).
- **RFC text NOT yet amended** — `roadside-field.md` §3.2/§5/examples still describe `width`. The spike
  touched only the worktree's engine code; amend the RFC at settle (it lives in this on-record tree).

### T-5 detail — `EngineTestExt`

Because a trait is impl'd once, the six methods consolidate into a single `impl EngineTestExt for
Engine` in `test_ext.rs`. The internals they reach therefore stay `pub(crate)`: `from_samples`,
`emit_into`, `emit_field_into`, `refill`, `refill_field` (5 methods). Everything else internal went
**back to private** once the whole impl lived in one file (T-2 settled) — `visible_window` in
particular. **Net `pub(crate)` surface: those 5 methods + 1 field.**

---

### T-8 reversal — `lerp` → `geometry.rs`, `utils.rs` eliminated (settle, 2026-06-18)

At settle Tiger **reversed T-8**: `lerp` (the lone `#[wasm_bindgen]` generic) moved from `utils.rs`
INTO `geometry.rs`, and the now-empty `utils.rs` was **eliminated** (`mod utils;` dropped from the
manifest). The original verdict ("keep `utils.rs` as the deliberate generic exception") is superseded —
a single-fn module wasn't worth keeping; `geometry.rs` now owns every pure free fn incl. the one
generic (its module doc updated to say so). `#[wasm_bindgen]` **kept** ⇒ surface-neutral: the exported
`lerp` signature is byte-identical, the only `.d.ts` delta is an added JSDoc doc-comment (non-breaking).
Sole Rust consumer was `engine.rs::sample()` (rewired to `crate::geometry::lerp`); **no JS consumer** —
a vestigial export (dropping the `#[wasm_bindgen]` is a separate footprint call, flagged not taken).

## Experiment outcome (off-record apply-spike, `ir-field-reviews` @ a05b1d5)

All six applied incrementally, `cargo test` as the oracle at every step:

- **Gates (final):** `cargo test` **72 passing** across 8 binaries (lib_test 27 — was 28; the deleted
  E3 test is the −1). `cargo clippy --all-targets` clean except the **pre-existing** `real_world_test.rs`
  `map_or` warning (co-resident, not this work). `cargo fmt --check` clean.
- **Non-behavioral proof:** every function body moved **verbatim**; the byte-identical guards
  (`fill_vertex_buffer_is_byte_identical_to_vertex_buffer`, the FACT/field/emit suites) stay green ⇒
  zero output drift. The only intentional behavioral change is T-3 (width removal), covered by the
  rewritten `clip_lambda` test + the surviving ∞ tests.
- **`impl Engine`:** 8 blocks/5 files → **2 blocks/1 file**. `pub(crate)` surface collapsed to 5
  methods + 1 field.
- **One forced deviation:** once `Engine` moved out of the crate root into `engine.rs`, `test_ext.rs`
  could no longer read `Engine`'s private `max_floats` via ancestor-visibility, so **that one field
  widened `private → pub(crate)`** (`velocity`, `max_field_floats` stayed private).
- **Not committed.** The spike lives in the `ir-field-reviews` worktree only.
- **Playground footprint (verified vs `git status`).** The SEMANTIC change set is exactly the findings:
  new `src/{engine,geometry,contract,test_ext}.rs`; modified `src/lib.rs` (→ manifest), `src/consts.rs`
  (T-6 strides), `apps/web/app/page.tsx` (T-3 `FIELD_WIDTH`), `tests/lib_test.rs` (T-3/T-5/T-6),
  `tests/depth_test.rs` (T-5 import). The intermediate `emit.rs`/`buffer.rs`/`construct.rs` were
  created then **deleted** (the T-2 evolution). **Additionally, crate-wide `cargo fmt` reformatted six
  files we never semantically touched** — `src/polyline.rs`, `src/track.rs`,
  `tests/{elevation,polyline,real_world,track}_test.rs` (textbook rustfmt: brace-expansion + line
  wraps; `git diff` confirms zero logic change, tests green). **This fmt churn is NOT a finding** —
  exclude it from the on-record commit; don't sweep unrelated reformatting into roadside-field
  (`feedback_scoped_commit_in_shared_tree`). If the crate wants formatting, that's a separate change.

## Design evolution (dead branches, recorded for honesty)

1. **T-1 `field.rs`** (a domain-named field-model module) → never shipped; **T-4 folded it into
   `contract.rs`** (the field model is part of the construction schema).
2. **T-2 by-concern split** (`emit.rs` + `buffer.rs` [renamed from the ambiguous `upload`] +
   `construct.rs`, each carrying `impl Engine` fragments) → built, then **collapsed**. Tiger's
   correction: a large single-struct impl belongs in one file; split out only non-impl. The settled
   shape is `engine.rs` (whole impl) + `geometry.rs` (leaves). This removed most of the `pub(crate)`
   widening the by-concern split had forced.

---

## Next (on-record)

Holding at `(C, ¬T)` was released by Tiger's approval. To land this for real:
1. **Reconcile vs track-C** (`roadside-field-f3-worktree-claude-20260614.md`) — its findings touch the
   same files; bucket overlaps.
2. **Settle diff-plan** to `.claude/reviews/` before touching the on-record tree
   (`feedback_diff_plan_always_to_file`), re-derived against live code (the worktree spike is the
   reference implementation, gates-green).
3. **Amend `roadside-field.md`** for T-3 (§3.2 shape, §5 drop E3, examples) — the spike did not.
4. Register both this file and the track-C in `.claude/reviews/_index.md` (still no `2026-06-14`
   section).

**Verdict (Tiger, 2026-06-18): SHIP WITH FIXES.** F3 geometry sound; six ADVISORY refactors approved +
applied off-record and green; **T-7** (DRY review of `emit_into` vs `emit_field_trapezoid`) and **T-8**
(`geometry.rs` vs `utils.rs`) both reviewed → **no change**. Commit on-record via the steps above.
