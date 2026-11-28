# Code Review — adjustable-lanes (engine-lanes.v1) · track-C · 2026-06-21

**Subject:** `adjustable-lanes` · **mode:** rfc (T8) · **tree:** committed `57c306c` (branch `rfc-hills-settle`)
**Producer:** Claude (track-C). **Status:** filed at **(C, ¬T)** — holding for Tiger's independent track-T; no reconcile/settle (I.2h).

---

## Methodology — COMPLETE coverage (after a 3-run rate-limit saga)

Three workflow runs were needed to get full independent coverage:
1. **`wf_8a3c0f2a-ce2`** — transient server rate-limits killed 14/17 reviewers; only `track.rs`, `contract.rs`, `decode.rs` completed (4 findings).
2. **`wf_557b0402-8e5`** — hit the **session usage limit** mid-run (synthesis died); no usable report.
3. **`wf_e3a8a022-37e`** — after the 8:40pm Bangkok reset, **all 14 remaining files reviewed**, 13 findings, **0 dropped on adversarial PDF re-read** (Clean Code Ch.2/3/4/7/12/17, SICP §1.1.4/§1.3/§2.1.2 read as text).

**So all 17 in-scope files now have independent coverage** (3 from run 1 + 14 from run 3). Calibration per
CODE_REVIEW Part 0 (book = severity, this CLAUDE.md = idiom baseline; AUTHOR_PROFILE not imported).

**Gates (committed `57c306c`):** cargo **117** (incl. 9 lane tests + the inline curve-kink FACT) · clippy
clean · wasm `.d.ts` byte-identical · studio **bun 63** · tsc · eslint-changeset · next build.

---

## The one prove-not-assert claim — RESOLVED inline (the divider kink-freeness)

The straight FACT proved `lateralScaled == ndc_x` (exact); the **curve** case was unproven (and the divider
shader died in runs 1–2). I added `lanes_test.rs::the_l0_divider_isoline_is_kink_free_across_the_diagonal_on_a_curve`:
it reproduces the `L=0` isoline crossing each quad's two edges **and the BL–TR diagonal**, on the MOCK arc
(κ=0.05), and measures the kink **sub-pixel (<1e-3 NDC)**. Kink-free on straight + curve; the `offset/scale`
fallback is not needed. (Run 3 independently reviewed `road.frag.glsl` and raised no divider-geometry defect —
only the `0.1`-name nit below.)

---

## Findings — provenance-tagged (CHANGESET vs co-resident; fix only the changeset's)

### CHANGESET — mine (all ADVISORY; 0 BLOCKING)

| Principle | Location | Disposition |
|---|---|---|
| §18 Searchable Names | `road.frag.glsl:42,45` | **APPLY at settle.** The literal `0.1` is used for **two distinct quantities** — `halfBand = 0.1*v_scale` (stripe world half-width) and `step(0.1, …)` (edge epsilon). Name them `STRIPE_HALF_M` / `EDGE_EPS_M` so a stripe-width tune can't silently move the edge test. Genuine nit. |
| §18 Searchable Names | `lanes_test.rs:236` | **APPLY at settle.** `divider_painted` hardcodes `let lane_width = 4.0` though `LANE_WIDTH` is imported + used elsewhere in the file. Use `LANE_WIDTH`. Genuine nit. |
| §20 DRY | `track.rs:334-336, 348-350` | **DECLINE at N=2** (the ±1 mm boundary-probe shape). Watch for N=3 ([[feedback-dry-worth-scales-with-site-count]]). |
| §20 DRY | `lanes_test.rs:75` | **DECLINE / surface at N=2** (the nearest-sample search, twice). A clean `nearest_to` extraction is offered for Tiger's call; not mandated at N=2. |
| §20 DRY | `LanesPanel.tsx:15-18,165-174` | **Surface at N=2.** `num` + `Field` are character-identical with `ObjectsPanel.tsx`. Hoisting to a shared `lib/form.tsx` is the clean fix (these are pure presentation leaves, not protected twins), but it's an N=2 judgment call — Tiger's. |

### CO-RESIDENT — forwarded to owning RFCs (NOT fixed here — provenance discipline)

| Severity | Location | Owning RFC | Note |
|---|---|---|---|
| **BLOCKING** | `engine.rs:826` (`emit_text_into` cz-sort) | **text-rendering** | The road-text transparent pass's back-to-front cz-sort is pinned only by the STRAIGHT test (where descending-cz ≡ descending-s) — a future `/simplify` could swap to reverse-s, pass every text test, yet invert the blend on a κ-bend. The **scenery twin has the fold discriminator** (`scenery_test.rs`); the **text twin doesn't**. A §8 mutation-killed-tripwire gap in text-rendering's emit — surfaced by the whole-file read of `engine.rs`. **Not my changeset** (the text emit + its tests are `ff2affd`). Like zero-copy's co-resident BLOCKING (depth-test's #12), it does **not** block this ship — it routes to text-rendering's review (CODE_REVIEW I.2g). |
| ADVISORY | `contract.rs:308` O5 admits `+∞` scale | roadside-objects | Real bug (`+∞` → garbled scenery corners); pre-existing `validate_scenery`. |
| ADVISORY | `engine.rs:341` `visible_window` re-spells `track_length()` | engine-core / roadside-field | Pre-existing selector-bypass. |
| ADVISORY | `engine.rs:695-699, 812-816` billboard-base formula ×2 | roadside-objects / text-rendering | A `billboard_base` selector would single-source it; both emit sites pre-date this changeset. |
| ADVISORY | `project.ts:136-144` `isRoadObject` sign branch skips `fall` | roadforge-export | Shape-guard depth gap ([[feedback-shape-guard-match-sibling-depth]]); defense-in-depth (the WASM seam still fails loud). Pre-existing sign branch. |
| ADVISORY | `road.ts:114-125` `bindAttr` 4-copy | the passes RFC | Already adjudicated as `tsrp-1` (accepted, unapplied). |
| ADVISORY | `road.ts:48`, `consts.rs:31/42/91/103`, `lib.rs:43` stale comments | passes-split / roadside-field / scenery-rotation | Pointers to `webgl.ts`/`lib.rs` that moved (the passes + manifest decompositions); `O1–O5`→`O1–O6` (f471502). Cheap repoints, but all pre-date this changeset. |
| ADVISORY | `decode.rs` `opt_object` ×3 DRY; `track.rs:98` "(was hardcoded flat 0.0)" archaeology | text-rendering / hills | From run 1; pre-existing. |

**Net for the CHANGESET: 0 BLOCKING, 5 ADVISORY** (2 genuine searchable-name nits to apply at settle; 3 DRY
declined/surfaced at N=2). Every BLOCKING/borderline is **co-resident** — surfaced by whole-file reads of the
shared engine files, owned by other RFCs.

---

## Verdict

**SHIP (changeset).** No changeset defect blocks; the load-bearing kink-free claim is proven (straight +
curve) and gated. The single **BLOCKING is co-resident** (text-rendering's cz-sort §8 gap) and routes to its
RFC — it does not gate this ship (the zero-copy-vs-depth-test precedent). **Subject to:** (1) **Tiger's
track-T**; (2) discharge of debt **D=4** at settle. **No `t_skip`** (Tier-3 geometry). Held at **(C, ¬T)** —
the 2 settle nits + the N=2 DRY decisions + the co-resident forwards are reconciled with track-T, not applied now.

## ②-harvest candidates (for the settle)

- **`feedback_*`:** a rate-limited review that covers < quorum of in-scope files is **not** a track-C — pivot
  the un-covered HIGH-STAKES dimensions (esp. the prove-not-assert claim) inline, record the partial
  independent coverage as a fidelity caveat, and **re-run after the limit resets** for full coverage (done here).
- **Forward set:** the co-resident BLOCKING (text cz-sort) + the scenery O5 `+∞` bug are real and should be
  picked up by text-rendering / roadside-objects respectively.
