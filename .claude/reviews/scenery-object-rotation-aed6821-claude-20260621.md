# Track-C Review — scenery-object-rotation @ aed6821

**Mode:** RFC-triggered (`M_review` track-C producer, `CODE_REVIEW.md` Part I). **Date:** 2026-06-21.
**Subject:** the `scenery-object-rotation` changeset (optional `rotationDeg` — yaw a scenery billboard
about world-up — through the wasm-engine emit + the RoadForge studio). **Commit reviewed:** `aed6821`
(branch `rfc-hills-settle`, parent `0a2c39a`); **amended to apply Fix 1** (see below).

Two producer passes were run and are merged here:
- **Rust changeset** — the named `code-review` workflow (`wf_d5436f38-9f9`, 12 agents): one reviewer per
  file + a `cargo test` §8 test-seam agent → adversarial PDF re-read of every BLOCKING/borderline finding
  → synthesis. Scope: 5 `.rs` files. **0 dropped by the book re-read** (3 refined, 2 confirmed).
- **Studio TS changeset** — a focused reviewer agent (the Rust-oriented workflow does not fit `.ts`).
  Scope: 6 `apps/studio` files.

**Calibration** (Part 0): the **book is the standard** (severity from `PRINCIPLES.md` / the three PDFs);
**this `CLAUDE.md` is the calibration baseline** (what counts as a deliberate idiom here);
`AUTHOR_PROFILE`'s other-repo idiom list was **not** imported. This is track-C only — it **halts** here.
Reconcile / adjudicate / settle (track-T → join → settle) are Tiger's.

---

## Verdict: **SHIP WITH FIXES** — 0 BLOCKING · 7 ADVISORY (1 CHANGESET, applied; 6 co-resident, tagged)

The one finding that misleads about the **changed feature itself** is **Fix 1** (a lying comment I
introduced this changeset) — **applied** (Self-Review Policy: a defect in code I presented is fixed, not
buried). Every other finding is **co-resident** (pre-existing, surfaced by the whole-file read, owned by a
different RFC) — **tagged, not fixed** (provenance discipline: a co-resident "fix" double-owns the finding
and pre-empts the owning RFC's reconcile).

---

## CHANGESET findings (mine — fixed)

| # | Principle · Tag · location | Reasoning | Disposition |
|---|---|---|---|
| **Fix 1** | §21 Comments-must-not-lie · `[ADVISORY]` · `contract.rs:225,255` | `validate_scenery` gained **O6** (`RotationNotFinite`) this changeset, but the doc-comment (`O1–O5`) and the inline per-object comment (`O3–O5`) lagged — they now misstate the checks the fn performs (`validate_text` correctly tracks `T1–T8`). Clean Code Ch.4 (Misleading Comments, p.63): "Inaccurate comments are far worse than no comments at all." | **APPLIED** — `O1–O5`→`O1–O6`, `O3–O5`→`O3–O6`. Comment-only; gates unaffected. |

---

## Co-resident findings (other RFCs' — tagged, NOT fixed)

Each lives on a line I did **not** introduce; the whole-file read surfaced it. Routed to the owning RFC's
reconcile. All **ADVISORY**, all non-blocking.

| Principle · Tag · location | Reasoning (abridged) | Owner / route |
|---|---|---|
| §20 DRY (`opt<T>` combinator) · `[ADVISORY]` · `decode.rs:41–58,74–81,92–99` | Four `opt_*` getters re-spell the two-branch `absent ? default : convert` shape; lift the varying conversion to a higher-order param (the `decode_each` move already in-file). Scope = the **four** two-branch getters (`opt_object`/`opt_array` don't fold). My change added only one *call* (`opt_f32(…,"rotationDeg",0)`), not a getter. | **`engineconfig-decoder`** (authored `decode.rs`). Fix 2 in the Rust report. |
| §21 Nonlocal comment · `[ADVISORY]` · `engine.rs:239` | `update`'s `///` doc ("…before `vertex_buffer`") propagates to the JS `.d.ts`, but `vertex_buffer` is the **test-only** seam (`test_ext.rs`, DCE'd) — the production upload is `fill_*_and_view`. Pre-existing; I did not touch line 239. | **`zero-copy-vertex-upload`** / `update`'s owner. Fix 3 in the Rust report. |
| §20 DRY (`track_length()` selector) · `[ADVISORY]` · `engine.rs:337` | `visible_window` re-spells `self.samples[len-1].arc_length` inline instead of the published selector `track_length()` (which `seek()` already calls). One-token fix. Pre-existing. | **engine-core** (hills/zero-copy tree). Inline diff in the Rust report. |
| §20 DRY (crest-occlusion proof) · `[ADVISORY]` · `scenery_test.rs:186–274,732–828` | The ~65-line analytic occlusion proof is near-verbatim in two **pre-existing** tests (differ only in slope/lift data). Judgment-call: book scope is *production* duplication, N=2 is the weakest site count (`feedback_dry_worth_scales_with_site_count`), and a hoist drops per-test diagnostic prose. My 4 new pins are elsewhere — I did not touch these two. | **`roadside-objects`** (authored these tests). Fix 4 in the Rust report — Tiger's calibration call. |
| §8 boundary-reject coverage (sub-§8 consistency) · `[ADVISORY]` · `decode_wasm_test.rs:188` | Two decoder reject branches are unexercised: `f32_array::<N>` wrong-length and `req_side` out-of-range. Recast by the book re-read from a §8 gate-miss to a **consistency add** (the riskiest decode paths are already covered; CA Ch.23 is about the seam, satisfied). Defensive hygiene on build-time config. The uncovered branches are `engineconfig-decoder`'s decoder. | **`engineconfig-decoder`** (its decode.rs / wasm test gate). Fix 5 in the Rust report. |

> The studio TS pass (`apps/studio/lib/objects.ts`, `lib/project.ts`, `lib/errors.ts`,
> `components/ObjectsPanel.tsx`, `tests/objects.test.mts`, `tests/project.test.mts`) returned
> **zero findings — SHIP**. It reproduced four scrutiny axes against the source: the import shape-guard
> validates `rotationDeg` to sibling depth and the tolerate-absent disjunct is necessary
> (`feedback_shape_guard_match_sibling_depth`); `normalizeObject`'s `?? 0` is load-bearing (without it the
> edit form renders `"undefined"`; the legacy-import test exercises it); the control is correctly
> sprite-only (sign yaw = deferred W3 hand-off); coverage pins threading, round-trip, and pre-1.1 default.

---

## Fidelity ledger

| Finding | Source |
|---|---|
| Fix 1 §21 range-comments | FROM CACHE (`PRINCIPLES.md §21`; claims reproduced against `contract.rs:225/255/276`). |
| §20 `opt<T>` | FROM TEXT — Clean Code DRY (p79) + G5 (p320–321); SICP §1.3.1 (p67–70). REFINE (fabricated counter-cite struck; scope 6→4). |
| §21 nonlocal `update` doc | FROM TEXT — Clean Code Ch.4 (pp.88–102). CONFIRM. |
| §20 `track_length()` | FROM TEXT — SICP §2.1.2 (pp.94–97); Clean Code Ch.6 (pp.124–131). REFINE (Demeter cite dropped; §10 BLOCKING-intrinsic → §20 ADVISORY). |
| §20 crest proof | FROM TEXT — Clean Code DRY (p78–81); SICP §1.3.1 (p67–71). REFINE (production-not-test; N=2). |
| §8 boundary coverage | FROM TEXT — CA Ch.23 (pp.239–244); Clean Code F.I.R.S.T. (pp.155–173). REFINE (gate-miss → consistency add). |
| Studio TS (6 files) | Direct source reproduction + in-scope `bun test` green; advisor unavailable (rate-limited) that run. |

**Next (Tiger):** track-T → join → adjudicate the 6 co-resident findings (route each to its owning RFC's
reconcile, or defer) → settle. The full per-finding diffs (Fix 2–5) are in the workflow output. T9 also
discharges the 2 deferred comprehension Qs (debt `D`, in the board row + session log).
