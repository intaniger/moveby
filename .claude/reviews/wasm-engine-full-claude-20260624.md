---
reviewer: claude
subject: wasm-engine-full
date: 2026-06-24
verdict: SHIP WITH FIXES
mode: independent
paired_with: none
---

# Code Review — `packages/wasm-engine` (whole package)

> **Independent track-C review** (CODE_REVIEW.md I.2d) — a one-shot pass of Parts II–V, **not** inside any
> `M_review` FSM. **Review-only:** the diffs below are proposals; the author applies them. Run on Tiger's
> request "Review `packages/wasm-engine/` with our precedents pair-review `.claude/reviews/` in mind."

## 1. Scope

Subject **`wasm-engine-full`** · mode **independent** · date **2026-06-24** · branch `rfc-hills-settle` @ `b4e0700`
(working tree: only `consts.rs` dirty — `CAMERA_HEIGHT 3.0→1.7`, a benign tuning value, not a finding).

12 `.rs` files reviewed (3 815 LOC src): `camera.rs`, `consts.rs`, `contract.rs`, `decode.rs`, `engine.rs`,
`geometry.rs`, `lib.rs`, `macros.rs`, `polyline.rs`, `test_ext.rs`, `track.rs`, `vec.rs`. Excluded (Part II §4):
`Cargo.*` / `package.json` (config), `target/` / `dist/` (build output), and non-inline shaders
(`engine-binding/src/shaders/*.glsl` — no inline shader string literal appears in any `.rs`). Reference PDFs
present: `1.pdf` (Clean Architecture), `2.pdf` (Clean Code), `3.pdf` (SICP).

## 2. Methodology

Hybrid fan-out (21 agents) reproducing the precedent template (`wasm-engine-review-20260607.md`, scaled for the
package's growth): one ownership-by-location reviewer per file + a cross-cutting **§8 test-seam** agent + a
cross-cutting **§20 cross-file-DRY** agent → per-candidate **adversarial PDF re-read** of every
BLOCKING/borderline candidate (pipelined) → synthesis. Each reviewer was armed up-front with the Part IV
do-not-flag specifics (parallel twins, `tests/`-crate `pub`, dev-tuning velocity toggle, `.transpose()` /
`#[track_caller]` non-vetoes, macro N-fold codegen) + the §18/§20/§21 heat-map. Severity calibrated per Part 0 —
**CLAUDE.md decides what to flag, the book decides how bad it is.** Every load-bearing external claim (GLSL
references, cross-file duplication, the `track_length` re-spell, the velocity literal's git provenance) was
reproduced against the live tree before being kept.

**Two cross-cutting results worth stating up front:**
- **§8 (test-seam / riskiest-geometry coverage) — CLEAN, zero findings — INDEPENDENTLY VERIFIED.** The §8
  agent's empty result was not taken on faith (a negative deserves the same rigor as a positive): I enumerated
  the 191 test fns across the 11 `tests/` `.rs` files myself and confirmed a named assertion exists for every
  risky path — **near-clip cull** `cull_outcome_is_elevation_blind_on_both_sides_of_the_fence` +
  `elevation_test` `cz=-10`/`cz=0<CULL_MIN_CZ` cull asserts + `lib_test:545` inner-corner `cz≥CULL_MIN_CZ`
  (the *pre-hills gap is closed*); **polyline/elevation truncation** `decode_does_not_panic_on_truncated_varint`,
  `a_truncated_channel_drops_the_cut_off_point_and_never_panics`; **depth/painter's-order**
  `depth_ndc_walks_monotonically_from_minus_one_to_plus_one_across_the_window`, `depth_is_independent_of_elevation`,
  `cz_sort_orders_a_divergent_pair_far_first_where_reverse_s_would_fail`, `…emit_back_to_front_by_view_depth`;
  **occlusion** `overhead_sign_behind_crest_lifts_its_base_yet_is_occluded_while_its_top_peeks`; **aspect** (8
  tests incl. `aspect_divides_ndc_x_only…`, `set_aspect_keeps_the_prior_value_on_a_degenerate_ratio`);
  **divider phantom-style/taper** `divider_style_is_constant_per_quad_and_switches_at_a_style_only_boundary`,
  `the_taper_is_smoothstep_c1_no_corner`, `the_l0_divider_isoline_is_kink_free…`; **config decode**
  `mismatched_elevation_channel_is_surfaced_not_silently_flattened`, `engine_new_builds_from_decoded_config`;
  **field λ-clip** `clip_lambda_drops_near_clipped_rows_and_caps_at_the_window`. No coverage gap surfaced.
- **§20 cross-file DRY — CLEAN, zero findings.** No *cross-file* duplication survives: the one genuine
  cross-validator predicate (`color_bad`'s `[0,1]`-check, reused by L6 lanes and T4 text) is already DRY'd via
  `pub(crate)`, and the FIELD/SCENERY/TEXT strides are the blessed deliberately-parallel twins (Part IV — not a
  duplication to collapse). The §20 items below are all *within-file*.

The package is **clean on every correctness axis** — projection (`camera.rs`), arc/vertical integration
(`track.rs`), the config decode seam (`decode.rs`, §7-correct: every JS read returns `Result`, no `panic!`/
`unwrap` on the boundary, `build-time-input-not-untrusted` correctly invoked), the per-frame emit hot path
(`engine.rs`, fail-soft `else continue` backstops, deterministic `total_cmp` sorts), and the full construction
validator model (`contract.rs`, E1–E4 / L1–L6 / O1–O6 / T1–T8, all fail-loud with stable seam codes). **No
BLOCKING finding exists.** The 11 surviving findings are all ADVISORY, and — as the heat-map (Part II §3)
predicts — concentrate in the `[GAP]` principles: **7× §21 (stale comments)** and **4× §20 (DRY)**.

One candidate was **DROPPED** on adversarial re-read (see the ledger): `contract.rs:320` `cols*rows` u32
overflow — verdict DROP, text-confirmed against both cited chapters (neither SICP §3.1.3 mutation theory —
`cell_count` is an immutable `let` — nor Clean Code Ch.7 error-handling structure mandates overflow-guarding;
the worst-case wrap, requiring a physically-impossible ≥4.3-gigatexel atlas, only *false-rejects* and the code
already fails loud). The reproduce-before-you-DROP discipline held.

## 3. Findings

All ADVISORY. Ordered by file, then by stakes within file.

| Principle | Reasoning | Proposed diff |
|---|---|---|
| `[Comments — must never lie]` · `[ADVISORY]` · `consts.rs:41` | **Verified live.** The lane-divider-type change (`728b3eb`) moved dash on/gap from a GLSL constant to **per-span varyings**, but this comment was missed. It now lies twice: (1) "MUST match … in `engine-binding/src/webgl.ts`" — `grep DASH webgl.ts` returns **nothing**; (2) "the value is duplicated across Rust and GLSL, enforced only by this comment" — `road.frag.glsl:15` states verbatim "The dash ON/GAP lengths are now PER-SPAN varyings (v_dashOn / v_dashGap)". The consts are only the *default* fed into per-span `dash_on`/`dash_gap` (decode.rs:260-261, track.rs:277-278). A maintainer trusting it would hunt for a nonexistent webgl.ts constant. Clean Code Ch.4, p.63 ("Inaccurate comments are far worse than no comments at all"). (from PRINCIPLES.md) | Fix 1 ↓ |
| `[Comments — Inobvious Connection]` · `[ADVISORY]` · `consts.rs:96,109` | **Verified live.** The GLSL `depthNdc` was relocated out of `webgl.ts` into `shaders/*.vert.glsl` (the documented six-shaders move), but two depth-map comments still point at `webgl.ts` — `grep depthNdc webgl.ts` returns nothing; it lives in `{road,field,scenery,text}.vert.glsl`. The mirror FACT itself is still true (`road.vert.glsl` matches `consts.rs:111`), so this is the milder Ch.4 sub-smell — a stale cross-file pointer (pp.69-70 "Nonlocal Information"), not a behavioral lie. (from PRINCIPLES.md) | Fix 2 ↓ |
| `[DRY / Name the Combination]` · `[ADVISORY]` · `contract.rs:486 & :518` | The per-element "invalid iff NaN or outside [0,1]" predicate `\|&c\| c.is_nan() \|\| !(0.0..=1.0).contains(&c)` is spelled character-identically at `color_bad` (L486) and `validate_text`'s `bad_uv` (L518). FROM TEXT (2.pdf p.320-321, G5 Duplication: "clumps of identical code … should be replaced with simple methods") — supports extracting a named predicate; SICP §1.3 is the weaker citation (it's about *parameterized* abstraction; here the predicate is identical). **Options:** **(A)** extract `outside_unit_interval`; **(B)** leave it — `feedback_dry_worth_scales_with_site_count` (skip at 2, extract at 3) lands exactly at these **2 sites**, a legitimate author keep. Not mandated. | Fix 3 ↓ (option A) |
| `[Name the Combination (DRY)]` · `[ADVISORY]` · `decode.rs:319` | **Strongest DRY (CONFIRM).** The 4-step optional-nested-object shape `opt_object(_,k)?.as_ref().map(_::decode).transpose()?` is re-spelled at **3 sites** — `fall` (319-322), `scenery` (358-361), `text` (362-365) — varying only in the per-struct `decode`. FROM TEXT (2.pdf p.289-290, G5: "the most obvious form of duplication … replaced with simple methods"). The author already hoisted the *array* sibling `decode_each` (L188); this is its un-hoisted optional-object case, and `feedback_dry_worth_scales_with_site_count` puts 3 sites at the flip point. Orthogonal to Part IV's `.transpose()` blessing (that blesses the combinator's clarity; this names a 3×-repeated shape). | Fix 4 ↓ |
| `[Name the Combination (DRY)]` · `[ADVISORY]` · `engine.rs:357` | **CONFIRM (verified myself).** `visible_window` writes `let track_end = self.samples[self.samples.len() - 1].arc_length;` — verbatim the body of the published query `track_length()` (engine.rs:255). Strengthened: `seek` (engine.rs:274) **already** calls `self.track_length()`, so L357 is the *lone same-file convention deviation*. FROM TEXT (2.pdf p.79 DRY: "four-fold opportunity for an error of omission"; 3.pdf §1.3 `(* x x x)` vs `(cube x)`). Fix confined to L357 — the other `samples[len-1]` sites (test_ext, engine.rs:554) are construction/test contexts where `&self`/the query isn't available. Not §10 (engine reads its own field). | `engine.rs:357`<br>`-  let track_end = self.samples[self.samples.len() - 1].arc_length;`<br>`+  let track_end = self.track_length();` |
| `[Comments — must never lie]` · `[ADVISORY]` · `engine.rs:563` | **Verified (git provenance).** The comment `// velocity (dev-toggle): 30 m/s here; …` misstates the active literal: `from_samples(samples, 10.0, …)` passes **10.0** (the literal was changed without updating the comment). A line-by-line reader tracing the demo's drive speed is told 30. Clean Code Ch.4, p.63. **CALIBRATION — Tiger's call:** Tiger has previously ruled velocity-mess acceptable ("just leave a little mess there, it's fine", rfc-hills reconcile 2026-06-13). The Part IV carve-out blesses the *parked alternate value* + forbids §18-naming the active literal; it does *not* squarely bless a comment that misstates the *active* value — but this sits adjacent to that blessing, so it is surfaced, not pressed. The fix is a 1-token comment correction that keeps the toggle intact. (from PRINCIPLES.md) | `engine.rs:563`<br>`-  // velocity (dev-toggle): 30 m/s here; …`<br>`+  // velocity (dev-toggle): 10 m/s here; …` |
| `[Comments — must never lie]` · `[ADVISORY]` · `lib.rs:59` | **Verified live.** The re-export note "`Side` is the #[wasm_bindgen] JS enum" became stale: `728b3eb` added `DividerPattern` — also `#[wasm_bindgen]` (contract.rs:54-56) and re-exported in the same `pub use contract::{…}` block (lib.rs:65). The comment under-describes the JS-enum set. Clean Code Ch.4 (Misleading Comments, p.63). (from PRINCIPLES.md) | `lib.rs:59`<br>`-// the split), and `Side` is the #[wasm_bindgen] JS enum.`<br>`+// the split), and `Side`/`DividerPattern` are the #[wasm_bindgen] JS enums.` |
| `[Comments — imprecise]` · `[ADVISORY]` · `macros.rs:14` | **Verified live.** `zero_copy_pass!`'s doc closes "Two arms: 1-buffer (road, scenery) · field (+ `field_ranges`)", naming field as the sole `$ranges`-arm user — but the **text** pass invokes the same arm (engine.rs:172-181, `$ranges = text_ranges`). Under-enumerates the arm's callers and implies the companion is always `field_ranges`. Clean Code Ch.4, p.63. (from PRINCIPLES.md) | Fix 5 ↓ |
| `[Comments — imprecise]` · `[ADVISORY]` · `polyline.rs:6` | **Lowest-stakes (numerically reproduced).** The comment asserts `atan2(sin a, cos a) = a for any a`. Reproduced: a=3π/2→−π/2, a=2π+0.1→0.1 — the identity holds *only* for a ∈ (−π, π]. Internally self-contradictory (a fn with range (−π,π] can't be the identity over all reals), though the very next clause states the range and the `wrap_to_pi` name makes intent recoverable — so no defect today, a precision nit only. Clean Code Ch.4. | `polyline.rs:6`<br>`-// atan2(sin a, cos a) = a for any a, output range is exactly (−π, π]. ✓`<br>`+// atan2(sin a, cos a) = a only for a ∈ (−π, π]; any other a maps to its (−π, π] representative. ✓` |
| `[Names — searchable named const]` · `[ADVISORY]` · `track.rs:356 & :370` | **Discretionary (REFINED, not a G25 defect).** The 1 mm boundary-probe `let eps = 1e-3;` recurs at `lane_discontinuities` (L356) and `lane_half_width` (L370). Already behind a name + documented ("Sampled 1 mm either side", L345/L348), so G25 (2.pdf p.300-301) does **not** bite — what remains is a project-consistency nudge (consts.rs houses named sibling tolerances), at the 2-site DRY borderline. Optional. | Fix 6 ↓ |
| `[Comments — must never lie]` · `[ADVISORY]` · `track.rs:455` | **Verified myself.** `validate_lanes`'s summary says "L1–L4, table order — FIRST failure returns", but the body validates **six** rules and not in strict table order: L1 (L462), L2 (L466), **L5 (L477), L6 (L488)** added in v1.1 lane-divider-type, then post-sort **L3 (L495), L4 (L501)** — actual precedence is 1,2,5,6,3,4 (a span failing both L6 Color and L3 Overlap returns Color, the higher number). The section header (L322) and `LaneError` (contract.rs:201-208) already say L1–L6; this fn-doc lagged. A naive "L1–L4→L1–L6" swap would re-introduce the "table order" lie — fix both clauses. (from PRINCIPLES.md) | Fix 7 ↓ |

---

**Fix 1** — `consts.rs:41`
```diff
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@ -40,3 +40,5 @@
-/// Centre-line dash: metres painted, then metres skipped (set either freely).
-/// MUST match DASH_ON_LENGTH / DASH_GAP_LENGTH in engine-binding/src/webgl.ts — the value is duplicated
-/// across Rust and GLSL, enforced only by this comment.
+/// Default centre-line dash: metres painted, then metres skipped (set either freely). Since
+/// lane-divider-type (728b3eb) the dash lengths are PER-SPAN — these are only the DEFAULT for an
+/// uncovered span's `dash_on`/`dash_gap` (decode.rs / track.rs); the engine emits them PER-QUAD as the
+/// `v_dashOn`/`v_dashGap` varyings (road.frag.glsl), so no value is duplicated into GLSL.
 pub const DASH_ON_LENGTH: f32 = 3.0;
```

**Fix 2** — `consts.rs:96` and `:109`
```diff
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@ -96 +96 @@
-// is that map; the GLSL `depthNdc` (webgl.ts) mirrors it line-for-line, fed the two bounds below as
+// is that map; the GLSL `depthNdc` (shaders/*.vert.glsl) mirrors it line-for-line, fed the two bounds below as
@@ -109 +109 @@
-/// GPU far-clipped (a one-pixel horizon sliver). Mirrored EXACTLY by GLSL `depthNdc` (webgl.ts).
+/// GPU far-clipped (a one-pixel horizon sliver). Mirrored EXACTLY by GLSL `depthNdc` (shaders/*.vert.glsl).
```

**Fix 3** — `contract.rs:486` & `:518` (option A — extract; option B is to leave both sites unchanged)
```diff
--- a/packages/wasm-engine/src/contract.rs
+++ b/packages/wasm-engine/src/contract.rs
@@
-/// A color component is invalid iff NaN or outside [0, 1] (T4 text labels + L6 lane dividers — `pub(crate)`
-/// so `track::validate_lanes` reuses the exact same `[0, 1]` check).
+/// A value is invalid iff NaN or outside [0, 1] — the unit-interval domain check shared by colour
+/// components (T4 / L6) and glyph UVs (T2).
+fn outside_unit_interval(c: f32) -> bool {
+    c.is_nan() || !(0.0..=1.0).contains(&c)
+}
+
+/// A color component is invalid iff NaN or outside [0, 1] (T4 text labels + L6 lane dividers — `pub(crate)`
+/// so `track::validate_lanes` reuses the exact same `[0, 1]` check).
 pub(crate) fn color_bad(color: &[f32; 3]) -> bool {
-    color
-        .iter()
-        .any(|&c| c.is_nan() || !(0.0..=1.0).contains(&c))
+    color.iter().copied().any(outside_unit_interval)
 }
@@
-        let bad_uv = [g.u0, g.v0, g.u1, g.v1]
-            .iter()
-            .any(|&c| c.is_nan() || !(0.0..=1.0).contains(&c));
+        let bad_uv = [g.u0, g.v0, g.u1, g.v1].into_iter().any(outside_unit_interval);
```

**Fix 4** — `decode.rs:319` (the strongest DRY — 3 sites)
```diff
--- a/packages/wasm-engine/src/decode.rs
+++ b/packages/wasm-engine/src/decode.rs
@@
 /// Decode each element of `arr` through a struct's `decode`, short-circuiting on the first `Err`.
 fn decode_each<T>(
     arr: &Array,
     decode: impl Fn(&JsValue) -> Result<T, JsError>,
 ) -> Result<Vec<T>, JsError> {
     (0..arr.length()).map(|i| decode(&arr.get(i))).collect()
 }
+
+/// Decode an OPTIONAL nested object through a struct's `decode`: absent ⇒ `None`, present ⇒ the
+/// decoded `Some(_)` (the single-object sibling of `decode_each`; the `.transpose()` shape, named once).
+fn opt_decode<T>(
+    obj: &JsValue,
+    key: &str,
+    decode: impl Fn(&JsValue) -> Result<T, JsError>,
+) -> Result<Option<T>, JsError> {
+    opt_object(obj, key)?.as_ref().map(decode).transpose()
+}
@@
                 text: req_string(v, "text")?,
-                fall: opt_object(v, "fall")?
-                    .as_ref()
-                    .map(FallModifier::decode)
-                    .transpose()?,
+                fall: opt_decode(v, "fall", FallModifier::decode)?,
             }),
@@
-            scenery: opt_object(config, "scenery")?
-                .as_ref()
-                .map(SceneryConfig::decode)
-                .transpose()?,
-            text: opt_object(config, "text")?
-                .as_ref()
-                .map(TextConfig::decode)
-                .transpose()?,
+            scenery: opt_decode(config, "scenery", SceneryConfig::decode)?,
+            text: opt_decode(config, "text", TextConfig::decode)?,
         })
```

**Fix 5** — `macros.rs:14`
```diff
--- a/packages/wasm-engine/src/macros.rs
+++ b/packages/wasm-engine/src/macros.rs
@@ -14 +14 @@
-/// EXPANDS TO a `#[wasm_bindgen] impl` (wasm-bindgen#3707). Two arms: 1-buffer (road, scenery) · field (+ `field_ranges`).
+/// EXPANDS TO a `#[wasm_bindgen] impl` (wasm-bindgen#3707). Two arms: 1-buffer (road, scenery) · 1-buffer + a `$ranges` companion (field, text).
```

**Fix 6** — `track.rs:356` & `:370` (optional consistency tidy, not a defect fix)
```diff
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@
 pub const LANE_TAPER_M: f32 = 30.0;
+
+/// Half-width of the ±probe used to read the un-tapered `step_width` on EACH side of a width-change
+/// boundary (m). 1 mm — spans are metres-scale, so this lands strictly inside the adjacent span. The
+/// lateral twin of the curvature/slope epsilons above.
+pub const LANE_BOUNDARY_PROBE_M: f32 = 1e-3;
--- a/packages/wasm-engine/src/track.rs
+++ b/packages/wasm-engine/src/track.rs
@@ use crate::consts
-    DASH_GAP_LENGTH, DASH_ON_LENGTH, LANE_TAPER_M, LANE_WIDTH, RAMP_EPSILON, SEGMENT_LENGTH,
+    DASH_GAP_LENGTH, DASH_ON_LENGTH, LANE_BOUNDARY_PROBE_M, LANE_TAPER_M, LANE_WIDTH, RAMP_EPSILON,
+    SEGMENT_LENGTH,
@@ fn lane_discontinuities
-    let eps = 1e-3;
+    let eps = LANE_BOUNDARY_PROBE_M;
@@ fn lane_half_width
-            let eps = 1e-3;
+            let eps = LANE_BOUNDARY_PROBE_M;
```

**Fix 7** — `track.rs:455`
```diff
--- a/packages/wasm-engine/src/track.rs
+++ b/packages/wasm-engine/src/track.rs
@@ -455 +455 @@
-/// Validate the lane spans (L1–L4, table order — FIRST failure returns, atomic) and sort by `start`. A PURE
+/// Validate the lane spans (L1–L6 — FIRST failure returns, atomic) and sort by `start`. A PURE
 /// fn of `(spans, track_length)` — the `cargo test` seam for the lane error model. `track_length` is the
 /// HORIZONTAL `Σ seg.length` (known before integration; the split is length-preserving). L4 reads the
-/// width-profile geometry (`lane_discontinuities`), so this validator lives here, not in `contract.rs`.
+/// width-profile geometry (`lane_discontinuities`), so this validator lives here, not in `contract.rs`.
+/// NOT strict table order: the per-span checks (L1, L2, L5, L6) run before the sort; L3 (overlap) and L4
+/// (taper) run after it — so a span failing several rules returns by THAT order, not lowest-number-first.
```

## 4. Verdict

**SHIP WITH FIXES.** No BLOCKING finding survives; all 11 are ADVISORY, and the package is correct on every
geometry/decode/validation axis (§8 coverage and §20 cross-file DRY both came back clean).

**Highest-value fix: `consts.rs:41`** — the dash-sync comment that instructs a maintainer to keep a
Rust↔GLSL duplication that *no longer exists* (the dash lengths are per-span varyings now). It is the one stale
comment that would actively *cause* wrong work — sending someone to hunt a nonexistent `webgl.ts` constant —
and, unlike `engine.rs:563`, it is not adjacent to a Tiger blessing. The architecture-drift comments
(`consts.rs:41`/`:96`, `track.rs:455`) are the real value of this pass: each describes a contract/location that
a feature commit silently invalidated. `engine.rs:563` (velocity 30↔10) is a real lie but is Tiger's call given
his standing "leave a little mess" velocity ruling. The §20 DRY items split: `decode.rs:319` (3 sites) and
`engine.rs:357` (same-file convention deviation) are clean keepers; `contract.rs:486` and `track.rs:356` (2
sites each) and `polyline.rs:6` (precision nit) are legitimately leave-able.

## 5. Fidelity ledger

| # | Location | Source |
|---|---|---|
| 1 | consts.rs:41 | FROM CACHE (PRINCIPLES.md §21; Clean Code Ch.4 p.63) — **GLSL claim reproduced live** (grep) |
| 2 | consts.rs:96,109 | FROM CACHE (PRINCIPLES.md §21; Ch.4 pp.69-70) — **location claim reproduced live** (grep) |
| 3 | contract.rs:486 & :518 | FROM TEXT — Clean Code Ch.17 G5, 2.pdf p.320-321; SICP §1.3, 3.pdf p.84-85 (secondary) |
| 4 | decode.rs:319 | FROM TEXT — Clean Code Ch.17 G5, 2.pdf p.289-291; Ch.3 p.36-39 |
| 5 | engine.rs:357 | FROM TEXT — Clean Code Ch.3 DRY, 2.pdf p.79-80; SICP §1.3, 3.pdf p.67-68 — **re-spell reproduced myself** |
| 6 | engine.rs:563 | FROM CACHE (PRINCIPLES.md §21; Ch.4 p.63) — **literal/comment drift reproduced via git** |
| 7 | lib.rs:59 | FROM CACHE (PRINCIPLES.md §21; Ch.4 p.63) — **reproduced live** (DividerPattern is #[wasm_bindgen]) |
| 8 | macros.rs:14 | FROM CACHE (PRINCIPLES.md §21; Ch.4 p.63) — **reproduced live** (text uses the $ranges arm) |
| 9 | polyline.rs:6 | FROM TEXT — Clean Code Ch.4, 2.pdf p.63 — **inaccuracy reproduced numerically** |
| 10 | track.rs:356,370 | FROM TEXT — Clean Code Ch.17 G25, 2.pdf p.300-301 (downgraded to discretionary) |
| 11 | track.rs:455 | FROM CACHE (PRINCIPLES.md §21; Ch.4 p.63) — **six-rule order reproduced myself** |

**DROPPED:** `contract.rs:320` §11/§7 `cols*rows` overflow — verdict DROP, FROM TEXT (SICP 3.pdf pp.217-222;
Clean Code 2.pdf pp.134-143); worst case reproduced and bounded (only false-rejects, unreachable input).

---

*Independent review per CODE_REVIEW.md I.2d — produces this report and stops (no reconcile/adjudicate/settle;
those need an RFC `in-review` node + Tiger). Calibration tape: `.claude/reviews/_index.md`.*
