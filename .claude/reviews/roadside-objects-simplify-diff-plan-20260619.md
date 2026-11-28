---
artifact: settle-diff-plan
subject: roadside-objects-simplify
date: 2026-06-19
sources:
  - roadside-objects-simplify-20260617-claude.md   # track-C (the /simplify workflow, 18 agents)
  - roadside-objects-simplify-20260617-tiger.md     # track-T (Tiger, companion-driven)
gate: present-before-apply (feedback_diff_plan_always_to_file) — NOTHING applied; each diff re-derives against the live tree at apply
status: APPLIED + COMMITTED (① d3c0d06 wasm-engine, ② ca10d5b engine-binding/web). Two late deltas vs this plan: derive-1/2/3 DROPPED (FPS); zc-1 applied via the wasm-bindgen#3707 macro-expands-to-impl pattern
---

# Settle diff-plan — `roadside-objects` simplification (M_review reconcile / "court")

**What this is.** The CODE_REVIEW.md Part I reconcile of **track-C** (the neutral `/simplify` workflow:
10 candidates, 5 keep / 5 judgment-call / 0 reject, *no dispositions asserted*) against **track-T**
(Tiger's companion-driven pass: every candidate adjudicated, several reframed, new ones surfaced). Per
**I.2c** the reconcile is mechanical (Claude buckets the two files); per **I.2h** every disposition is
Tiger's — recorded in track-T §B and this session, **transcribed here, not fabricated**. Per **I.2e** the
settle is one grouped ①-fixes / ②-calibration artifact, **presented before any apply**.

**Scope boundary.** This is the *simplify-review* reconcile, **not** the RFC's `T8` `M_review` — that, plus
the **W3 field-settle reconcile**, remain downstream (board: roadside-objects is `in-progress:ST5`). Two
consented reaches outside "roadside-objects' own additions": `pass-1`'s road `render()` and the road
shader strings (`glsl-1`); the shipped-field touches (`derive-2/3`, `val-1`) are now just `main` (field
shipped 2026-06-18).

**Live-tree caveat (W3).** The field-settle decomposition has landed (`engine.rs`/`geometry.rs`/
`contract.rs`/`test_ext.rs`; compiles), and the objects-rebase onto it is settling. The plan is authored at
the structure/sequencing level; **exact line-level diffs are finalized against live HEAD at apply**
(`feedback_rederive_superseded_finding_against_live_code`).

---

## 1. Reconcile buckets (I.2c)

track-C asserted **no dispositions** (it deferred all to Tiger) and **dissented on `api-1`**. There are
**no BLOCKING findings and no severity conflicts** — this is a quality/altitude review, so the "book breaks
the tie" row is empty; the calibration authority (I.1: Tiger is ground truth) decides every contested call.

| Candidate | track-C | track-T (Tiger, ground truth) | Bucket | Disposition |
|---|---|---|---|---|
| `tsrp-2`, `tests-2`, `wiring-1`, `wiring-2` | keep | accept | **both-flagged** | **① apply** |
| `tsrp-1` | keep | accept → realized in `pass-1` | both-flagged | **① apply** (inside `pass-1`) |
| `tests-1` | judgment-call | accept (`#[track_caller]`) | both-flagged | **① apply** |
| `api-1` | **dissent** (keep the match) | **accept** (`transpose`) | **disagreement → Tiger** | **① apply** + **② calibration** (§C.2) |
| `dry-1` (merge shaders) | judgment-call | **reversed** → `glsl-1` (relocate, twins kept) | disagreement → Tiger | **① apply `glsl-1`** + **② calibration** (§C.1) |
| `dry-2` (bind seq) | judgment-call | subsumed by `pass-1` | disagreement → Tiger | folded into `pass-1` |
| `dry-3` (setup helper) | judgment-call | **reframed** → `pass-1` (classes) | disagreement → Tiger | **① apply `pass-1`** + **② calibration** (§C.1) |
| `pass-1` | — *(missed)* | originate (SceneRenderer + 3 pass classes) | **only-Tiger** | **① apply** + **② lens-gap** |
| `glsl-1` | — *(missed)* | originate (6 shaders → `.glsl` raw-import) | only-Tiger | **① apply** + **② lens-gap** |
| `quad-1` | **left emit "untouched"** | originate (`push_quad`, 3 sites) | only-Tiger | **① apply** + **② lens-gap** (§C.3) |
| `derive-1/2/3` | — *(not audited)* | originate → **DROPPED**: field→method made a per-frame dev-`debug_assert` recompute the O(n·log n) `max_window_quads` every frame → FPS regression | only-Tiger | **NOT applied** (reverted) + **② calibration REVERSED** (§C.4) |
| `zc-1`/`zc-2` (engine.rs LOC) | — *(missed)* | originate (`zero_copy_pass!` macro + comment-consolidation) | only-Tiger | **① apply** + **② calibration** (§C.5) |
| emit-field nest | — *(missed)* | originate (A+B: group/invert + `span_strip_range` + `emit_field_span`) | only-Tiger | **① apply** + **② lens-gap** |
| `val-1` | — *(missed)* | originate (`resolve_and_check_field` + `collect::<Result>`) | only-Tiger | **① apply (field only)** |

**Net:** 0 defects, 0 false-positives (every track-C candidate is real). The "only-Tiger" set is large
because track-C's `/simplify` lenses (`emit-geometry`, `validation-uv` were declared "clean/minimal")
**missed** a whole class of wins — the §2 lens-gap harvest.

**One un-adjudicated item:** `window_bounds` (the shared `partition_point(k≤lo)/(k<hi)` kernel of
`visible_window` + the scenery cull). Tiger left it open ("OK"). **Carried to §3 as a Tiger-call at apply**,
not settled here.

---

## 2. Group ② — calibration harvest (the teaching deltas)

Per **I.2e/I.2c**, the only-Tiger + disagreement buckets harvest to durable calibration. The five are
fully written in track-T **§C**; destinations:

1. **§C.1 — twin boundary protects parallel *bodies/strides*, not scaffolding; clutter → relocation, not
   collapse; strongest symmetry = encapsulated parallelism (sibling classes).** → `feedback_twin_boundary_dry_vs_relocate.md` + a **CODE_REVIEW.md Part IV** do-not-flag row (don't flag the field/scenery parallel vertex-shaders or the separate `FIELD/SCENERY_FLOATS_PER_VERTEX` strides as DRY violations — `lib.rs`-line deliberate).
2. **§C.2 — "zero crate precedent" / "traceability density" are not auto-vetoes; `#[track_caller]`
   discharges the test-trace cost.** → `feedback_*.md` + **Part IV** (don't flag a standard combinator like `transpose`, or a parameterized test with `#[track_caller]`, as a violation). *Resolves track-C's `api-1` dissent.*
3. **§C.3 — a shared primitive's worth scales with site count; a declined DRY flips when a new instance
   appears** (`push_quad`: "Nothing" at 2 → extract at 3). → `feedback_*.md`.
4. **§C.4 — REVERSED at apply. The opposite is the lesson: a *computed-once* memoization is load-bearing
   when a per-frame dev-`debug_assert` reads it.** Deriving all three `max_*` field→method made that assert
   recompute the O(n·log n) `max_window_quads` EVERY frame → visible FPS regression; reverted to stored
   fields. Calibration becomes *"don't call a per-frame dev-assert recompute 'negligible' without
   measuring"* (cf. [[feedback-verify-review-finding-before-fixing]]). → `feedback_*.md` / **Part III** row.
5. **§C.5 — the traceability veto targets obscured *logic*, not mechanical *codegen*; a macro is fair
   game for identical N-fold boilerplate** (the `zero_copy_pass!` accept). At apply this hit a wasm-bindgen
   wall worth a NEW technical calibration: a macro *invocation INSIDE* `#[wasm_bindgen] impl` is rejected
   ("macros in impls aren't supported"), but a macro that *EXPANDS TO* a `#[wasm_bindgen] impl` (invoked at
   module level) works — **wasm-bindgen#3707**. `push_quad`/`projects!` macros landed too (`projects!` in
   `camera.rs`, the rest in a new `macros.rs`). → `feedback_*.md`.

**Lens-gap (NEW ② harvest — the only-Tiger findings track-C structurally missed):** track-C's
`emit-geometry` lens declared the Rust emit "clean / genuinely-different shapes" and stopped at
*whole-function* merges — missing the shared *sub*-primitive (`quad-1` winding), the **nesting-depth**
smell (`emit_field_into` 4-deep), the **comment-density / triplication** LOC (zc-1/2), the **derived-field**
audit, and the **validator** combinator. → a **CODE_REVIEW.md Part III** calibration: *the simplify
emit-geometry/validation lenses must probe for shared sub-primitives, nesting depth, comment-density
triplication, and derived fields — not only whole-function merges.* (This is the highest-value teaching
output of the court: track-C was thorough on the axes it ran, but its lens set had blind spots Tiger's pass
exposed.)

---

## 3. Group ① — source fixes (apply order: C → B → A; gates green at each step)

> Sequenced low-risk-first. Each item: **what · live module · approach (draft ref) · gate**. Full code
> drafts are in the review session; finalize line-level against live HEAD at apply.

### Stream C — tests (`packages/wasm-engine/tests/scenery_test.rs`) — do FIRST (zero prod risk)
- **`tests-2`** — one `const MOCK_ATLAS: AtlasGrid = …` at the 5 literal sites; line-63 expected-UV now derives from the same const the engine emits from (closes the fixture↔pin coupling). **Gate:** `cargo test` unchanged-green.
- **`tests-1`** — `fn assert_base_occluded_and_top_peeks(slope, base_lift, height)` + **`#[track_caller]`**; both `#[test]` fns stay, each keeping its scenario doc. **Gate:** both tests green; a deliberately-wrong param must still fail with the call-site line.

### Stream B — `engine.rs` cleanup (`engine.rs`, `geometry.rs`, `contract.rs`) — the LOC stream
Apply in this order; re-run `cargo test` + `clippy` + the **byte-identical/dense-route** zero-copy guards after each.
1. **`quad-1`** — `push_quad(corners:[Proj;4], mut vert: impl FnMut(Proj))` in `geometry.rs` emitting `corners[0,1,2,0,2,3]`; the three emits keep their own payload closures. Whole-fn `emit_into`↔`emit_scenery_into` merge **stays declined**. **Gate:** field/road/scenery byte-identical pins green.
2. **emit-field nest (A+B)** — `emit_field_into` → bucket-bookkeeping shell; new `emit_field_span` (per-span strip walk) + `span_strip_range` (binary-search the qi sub-range). Per the session draft. **MANDATORY new test:** pin `span_strip_range`'s `(qi_lo, qi_hi)` against a brute-force overlap scan (the index/off-by-one risk). **Gate:** field tests green (intra-bucket reorder verified test-clean — no same-id multi-span order pin exists).
3. **`derive-1/2/3`** — ~~`max_*` field → method~~ **DROPPED at apply.** The methods made the per-frame fill `debug_assert` recompute the O(n·log n) `max_window_quads` EVERY frame — a visible FPS regression (Tiger: "very ugly FPS now"). Reverted to the stored `max_*` fields; the computed-once memoization is load-bearing. §C.4 reversed.
4. **`val-1`** — extract `resolve_and_check_field(span, track_length) -> Result<FieldSpan, FieldError>` (resolve `end` + E1/E2); `resolve_and_validate_fields` pass-1 → `.map(...).collect::<Result<Vec<_>,_>>()?`; E4 pairwise + sort unchanged. `validate_scenery` **left as-is** (no transform). **Gate:** `validate_*` tests green (table-order first-failure preserved).
5. **`api-1`** — `from_parts`'s `match scenery {…}` → `.map(|s| validate_scenery(s, track_length).map_err(|e| JsError::new(e.code()))).transpose()?`. **Gate:** `from_parts` build/validate order unchanged.
6. **`zc-1` `zero_copy_pass!` macro** — generate `{max_*_draw_bytes, fill_*_and_view, refill_*}` per pass. **At apply (wasm-bindgen#3707):** the macro must **EXPAND TO** a `#[wasm_bindgen] impl Engine {…}` invoked at MODULE level — a macro *invocation inside* a `#[wasm_bindgen] impl` is rejected ("macros in impls aren't supported"). Each invocation passes a distinct `$why` literal (the per-pass bound-justification — §C.1, do NOT collapse to one); field's arm threads `field_ranges`. **Gate:** the SAFETY invariant (`buf` never reallocates ⇒ `Float32Array::view` pointer-stable) survives macro-ization byte-for-byte; `.d.ts` byte-identical (verified, rebuilt).
7. **`zc-2` comment-consolidation** — one canonical zero-copy explanation + terse twin-pointers; per-pass why kept (the real LOC win on the 38% comment density).

### Stream A — TS render (`packages/engine-binding/src/webgl.ts`, `apps/web/app/page.tsx`)
1. **`wiring-2`** — hoist the fragmented 5× tree comment into one block (cosmetic). **Gate:** none (comment).
2. **`wiring-1`** — `loadTextureInto(url, label, apply)` helper; **the note MUST name the blend constraint** (`premultiplyAlpha:'none' ⇒ straight alpha for the SRC_ALPHA/ONE_MINUS_SRC_ALPHA consumer`). **Gate:** `tsc` 0; visual smoke (both textures load).
3. **`glsl-1`** — relocate all six shader sources to `.glsl` files, raw-imported; `webgl.ts` → GL orchestration. **PREREQ (blocking):** confirm against live config how `engine-binding` is bundled by `apps/web` and whether `*.glsl` raw-import + an ambient `declare module '*.glsl…'` resolve under the current Next/turbopack config; **if a raw-loader must be added, that build-config change is part of this item.** **Gate:** `tsc` 0; the three programs still compile/link at runtime.
4. **`pass-1`** — `SceneRenderer` orchestrator + `RoadPass`/`FieldPass`/`SceneryPass` sibling classes (absorbs `tsrp-1` `bindFloatAttr`, `tsrp-2` named draw-count, `dry-2`, `dry-3`). **DECOMPOSE into ordered, individually gate-green steps — NOT one mega-diff:** (a) extract `RoadPass`; (b) `FieldPass`; (c) `SceneryPass`; (d) rename `RoadRenderer`→`SceneRenderer` + repoint `page.tsx` (`import` + `new`). **Regression to pin at each step:** the load-bearing per-frame order `clear→road→field→sky-overpaint→scenery` (scenery draws after the overpaint, depthMask off) stays in the orchestrator; pass `draw()`s are orchestrator-driven, not autonomous. **Gate:** `bun` GL-spy green; `tsc` 0; visual frame parity.

---

## 4. Apply sequencing, gates, prereqs

- **Order:** Stream C → Stream B → Stream A (Rust LOC + tests have no GL risk; `pass-1` is the riskiest, last).
- **Gates (every step):** `cargo test` + `cargo clippy` (Rust) · `tsc --noEmit` + `bun test` (TS) · the zero-copy **byte-identical** + **dense-route** guards (Rust) · the new `span_strip_range` unit test · GL-spy parity (TS).
- **Open prereqs before drafting the affected diffs:** `glsl-1` bundler/`.d.ts` resolution (§3 Stream A.3); `span_strip_range` unit test authored alongside the restructure (§3 Stream B.2).
- **Tiger-call at apply (un-adjudicated):** `window_bounds` — extract the shared `partition_point` kernel of `visible_window` + the scenery cull, or leave the two inline pairs (small DRY; the §C.1 caution: do NOT fold the field's `span_strip_range` strip-overlap semantics into the point-membership cull).

## 5. Next (post-settle)
1. **Apply** on Tiger's go-ahead → working tree (uncommitted) so the test gate is real (the T9 trace artifact).
2. **Register** track-C + track-T + this diff-plan in `.claude/reviews/_index.md`.
3. **②-harvest** the five `feedback_*.md` + the Part III/IV edits (the lens-gap is the headline).
4. Downstream (unchanged): the RFC's own `T8` `M_review` + the **W3 field-settle reconcile** still pending.
