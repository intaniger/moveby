---
artifact: diff-plan (M_review `settle`, CODE_REVIEW.md I.2e)
subject: slope-ramp@196c506
date: 2026-06-13
reconciles: slope-ramp-196c506-claude-20260610.md (track-C) × slope-ramp-196c506-tiger-20260610.md (track-T, `t` fired 2026-06-13: T-1 & T-2 staked, both severity HIGH)
status: APPLIED to the working tree 2026-06-13 (Tiger approved; C-finding-2 ruled → precise rewrite) — uncommitted, awaiting T9 `approve`
applies_to: the MAIN working tree at HEAD (post-hills-settle; the 196c506 review worktree is gone)
note: EMPIRICALLY VERIFIED (2026-06-13). The full ①.1 refactor was prototyped on a throwaway copy of
  HEAD (apply → measure → revert clean to 48/48). BOTH bugs measured red→green — T-2 −3.857→−0.000 m,
  C-5 −84.842→−0.717 m — byte-identity held bit-for-bit, 50/50 + clippy clean. Advisor concurred on
  retry (and caught the C-5 gap, now closed). The reverted prototype is the SOURCE OF TRUTH: apply its
  exact strings, not a re-derivation from this prose.
---

# Diff plan — slope-ramp@196c506 (reconcile → adjudicate → settle)

## 0. What this is

The join `(C,T)` is satisfied — Tiger declared track-T complete (`t`) and set **both T-1 and T-2 to
HIGH severity**. This is the `reconcile → settle` artifact, against **HEAD** (not `196c506`): three of
track-C's findings already shifted under the hills settle that just landed (`ccdbbf3`), so every diff
is re-anchored to the live tree.

**The reproduced anchor (T-2, BLOCKING).** Before driving the settle I reproduced T-2 against HEAD
(temporary test, since reverted): `integrate_track` on the real route emits final `center.y` =
**203.743 m** vs survey net rise **207.600 m** → **−3.857 m drift** — matching Tiger's measurement to
the mm. Mechanism confirmed by reading `track.rs:155/187/211`: the one `ramped = r.abs() > 1e-6` flag
gates BOTH the tessellation decision AND the `y`-formula, so an edge with `0 < |r| ≤ 1e-6` takes the
linear branch `y0 + g0·u`, **dropping `½·r·u²`** — which scales as L² and the route's longest edge is
2948 m.

**Baseline:** `cargo test` 48/48 green at HEAD. This plan adds **4 guard tests → 52/52**.

**Prototype-verified (apply → measure → revert clean).** The full ①.1 refactor was applied to a
throwaway copy of HEAD, measured, then reverted (tree back to 48/48):
- **T-2 (elevation):** real-route integrated `center.y` drift **−3.857 m → −0.000 m**; the synthetic
  pin reds at `150` / greens at `147.75`; the r=0 byte-identity regression held bit-for-bit.
- **C-5 (surface):** real-route `surface_length` vs an f64 left-endpoint reference: **−84.842 m →
  −0.717 m** (the route-deep f32 accumulation collapsed to the hills per-segment floor — the residual
  −0.717 m is the irreducible per-segment carry, like hills).
- **50/50** + clippy clean (the 1 `map_or` warning is depth-test's pre-existing co-resident).

So the diffs below are *known* to compile, hold byte-identity, and close BOTH measured bugs.

---

## 1. Reconcile — buckets (I.2c)

The defining fact: **T-1 and T-2 are exactly the two candidates track-C *dropped*.** So the reconcile
is a drop-vs-stake adjudication — Tiger's stake is ground truth.

| Finding | Bucket | Disposition |
|---|---|---|
| **T-2** — dropped `½·r·u²` → −3.857 m drift (§3/§1) | track-C **dropped** §8 here ("no interaction term, YAGNI"); Tiger stakes HIGH | **only-Tiger; track-C's drop EMPIRICALLY REFUTED** (reproduced). Confirmed **BLOCKING** (book-consistent: correctness). → **①.1** (variant A) + guard test |
| **T-1** — the `ramped` triplication → `VerticalProfile` (§20/§25) | track-C **dropped** §25 here ("Fix A unsound, Fix B = §20 Don't"); Tiger stakes HIGH | **only-Tiger.** Confirmed. **Severity provenance:** book-intrinsic §20/§25 is **ADVISORY**; Tiger's HIGH is a **project-calibration** BLOCKING — the integration-core erosion + it is the structural **home** for T-2's correctness fix and C-5's precision fix (recorded per Part V: don't let a project gate masquerade as a book violation). → **①.1** (the refactor) + guard test |
| **C-5** — surface f32 −84.84 m drift (track-T grounding) | Tiger **FOLDED into T-1** (2026-06-13) | rides ①.1 (the `Ramped` arm: per-segment base+offset) |
| **C-finding-1** — bare `1e-6` ramp epsilon @ `track.rs:155` (§18) | only-Claude | confirmed **ADVISORY** → **①.1** (`RAMP_EPSILON` homes in `VerticalProfile::new`, colocated with hills' `STRAIGHT_CURVATURE_EPSILON`) |
| **C-finding-2** — `polyline.rs:194-5` comment "misattributes" telescoping (§21) | **CONTESTED**: track-C flags it; track-T **GF-1** grounding says "the comment's claim is correct" | **Tiger adjudicates.** Math (below) shows the phrase is **ambiguous, not false** → recommend the precise rewrite to dissolve it. → **①.2** (re-anchored; Tiger's call) |
| **C-finding-3** — `velocity` dead-comment + magic (§21/§18) @ `lib.rs:105-6` | only-Claude | **RESOLVED by the hills settle** — now a CODE_REVIEW.md **Part IV do-not-flag** (the dev-toggle harvest). **Not a fix here.** |
| C-drop (near-tautological real-route C¹ assert, §8) | track-C dropped; uncontested | stays dropped |

**The C-finding-2 math (resolves the C-vs-T dispute, exact rationals on track-C's fixture
`e=[0,3,7,2,10] L=[2,5,3,4]`):** total = 10 = `e_last−e_first` ✓ (both agree). The "deficit"
`full − interior = 11/2` equals **exactly** the endpoint half-terms `½Δe₀+½Δe_last = 11/2` → **GF-1's
charitable reading is true**. BUT the *per-edge* deficits `[−1/2, −29/16, 611/112, −22/7]` **sum to 0**,
not to the endpoint terms → **track-C is right that "per-edge … deficit" is the wrong decomposition.**
So: not false, but imprecise. The fix is to state the real mechanism (denominator-cancel → telescope →
endpoint-complete) and drop the ambiguous "per-edge deficit" phrase.

---

## Group ① — source fixes + tests

### ①.1 — `VerticalProfile` refactor: T-1 + T-2 + C-5 + RAMP_EPSILON, one coupled change

> **The design (Tiger's chosen `enum VerticalProfile` form).** `y(u)` is **always** the closed-form
> quadratic `y0 + g0·u + ½·r·u²` — in BOTH arms. At `r = 0` the `½·0·u²` term is `+0.0` (IEEE identity),
> so r=0 stays **byte-for-byte** hills AND `0 < |r| ≤ RAMP_EPSILON` becomes **correct** (T-2's fix falls
> out of this — `ramped` no longer gates the height). The arms differ ONLY in the **surface** integral:
> `Constant` keeps hills' closed form `√(1+g₀²)·u`; `Ramped` accumulates the left-endpoint slant sum —
> as a **per-segment base + within-segment offset** (C-5: the route-deep 1.17 M-add chain that drifts
> −84.84 m becomes ~one add per segment, like hills). The `1e-6` cut is named **`RAMP_EPSILON`**
> (C-finding-1) and lives in exactly one place: `new()`.

**`consts.rs` — name the ramp epsilon (beside hills' now-landed sibling):**
```diff
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@ (immediately after STRAIGHT_CURVATURE_EPSILON, added by the hills settle)
 pub const STRAIGHT_CURVATURE_EPSILON: f32 = 1e-6;
+
+/// |slope_rate| at or below which a segment keeps the CONSTANT-slope SURFACE form (closed-form
+/// √(1+g₀²)·u) and merges if Straight; above it the parabolic ramp tessellates and the slant accrues
+/// per step. The VERTICAL twin of STRAIGHT_CURVATURE_EPSILON (the horizontal κ test) — same value,
+/// different axis. NOTE: this gates the SURFACE form + the merge ONLY — never the height `y`, which is
+/// always the quadratic (so a sub-threshold ramp's rise is no longer dropped). See `VerticalProfile`.
+pub const RAMP_EPSILON: f32 = 1e-6;
```

**`track.rs` — the enum + impl (new; `private` to the module — tests reach it through
`integrate_track`):**
```rust
// track.rs gains `use crate::consts::RAMP_EPSILON;` at the top (beside `use crate::vec::Vec3;`).
// The enum + impl go directly above integrate_track:

/// A segment's VERTICAL strategy, chosen ONCE per segment — the vertical twin of `SegmentKind`
/// (Straight/Arc). `y(u)` is ALWAYS the closed-form quadratic `y0 + g0·u + ½·r·u²`; the arms differ
/// only in the SURFACE (slant) integral. `Constant` (|r| ≤ RAMP_EPSILON) keeps hills' closed form
/// `√(1+g₀²)·u` (byte-identical at r=0; the surface error at a sub-threshold r is sub-mm). `Ramped`
/// accumulates the left-endpoint slant sum as a per-SEGMENT `base` + a within-segment `offset` (so the
/// route-deep f32 accumulation never happens — C-5).
enum VerticalProfile {
    Constant { y0: f32, surf0: f32, g0: f32, r: f32, slant: f32 },
    Ramped { y0: f32, base: f32, g0: f32, r: f32, offset: f32, u_prev: f32 },
}

impl VerticalProfile {
    /// The ONE home of the ramp threshold (track-C's RAMP_EPSILON finding lands here).
    fn new(seg: &TrackSegment, y0: f32, surf0: f32) -> Self {
        let (g0, r) = (seg.slope, seg.slope_rate);
        if r.abs() > RAMP_EPSILON {
            Self::Ramped { y0, base: surf0, g0, r, offset: 0.0, u_prev: 0.0 }
        } else {
            Self::Constant { y0, surf0, g0, r, slant: (1.0 + g0 * g0).sqrt() }
        }
    }

    fn is_ramped(&self) -> bool {
        matches!(self, Self::Ramped { .. })
    }

    /// Advance to horizontal offset `u` (non-decreasing across calls) → `(y(u), surface(u))`.
    /// `y` is the SAME quadratic in both arms; only the surface differs. The `Ramped` arm accrues its
    /// within-segment left-endpoint surface offset (the one mutating seam); `Constant` is pure.
    fn advance_to(&mut self, u: f32) -> (f32, f32) {
        match self {
            Self::Constant { y0, surf0, g0, r, slant } => {
                (*y0 + *g0 * u + 0.5 * *r * u * u, *surf0 + *slant * u)
            }
            Self::Ramped { y0, base, g0, r, offset, u_prev } => {
                let g_prev = *g0 + *r * *u_prev;
                *offset += (1.0 + g_prev * g_prev).sqrt() * (u - *u_prev);
                *u_prev = u;
                (*y0 + *g0 * u + 0.5 * *r * u * u, *base + *offset)
            }
        }
    }
}
```

**`track.rs` — `integrate_track`'s per-segment body (replaces `:151-:214`):**
```rust
    for seg in segments {
        let k = seg.kind.curvature();
        let mut vert = VerticalProfile::new(seg, y0, s_surf0);

        // Merge policy unchanged: a Straight stays one sample ⇔ its slope is constant (lerp-exact);
        // a ramp (or any Arc) emits one sample per ds so the quadratic y / curve is captured.
        let steps = if matches!(seg.kind, SegmentKind::Straight) && !vert.is_ramped() {
            1
        } else {
            (seg.length / ds).ceil() as usize
        };

        for step in 0..steps {
            let u = (step as f32 * ds).min(seg.length); // clamp the last step to the exact end
            let (x, z, theta) = integrate_arc(x0, z0, th0, k, u);
            let (y, surface_length) = vert.advance_to(u);
            samples.push(TrackPoint {
                arc_length: s0 + u,
                center: Vec3 { x, y, z },
                heading: theta,
                curvature: k,
                surface_length,
            });
        }

        // Endpoint carry = the SAME seam at u = length — the old per-branch if/else is gone.
        let (xe, ze, the) = integrate_arc(x0, z0, th0, k, seg.length);
        let (ye, se) = vert.advance_to(seg.length);
        s0 += seg.length;
        x0 = xe;
        z0 = ze;
        th0 = the;
        y0 = ye;
        s_surf0 = se;
    }
```
*(The segment-local `slant0`/`surf`/`u_prev` lets are gone — they now live inside the arms that own
them.)*

**Bit-identity / behavior audit** (the load-bearing part — verify before trusting):

| case | HEAD (196c506) | enum form | result |
|---|---|---|---|
| **Constant, r = 0** — y | `y0 + g0·u` | `(y0 + g0·u) + 0.5·0·u²` = `(…) + 0.0` | **byte-identical** (`x + 0.0 == x`) |
| **Constant, r = 0** — surface | `s_surf0 + slant0·u` | `surf0 + slant·u` (surf0≡s_surf0, slant≡slant0) | **byte-identical** |
| **Constant, r = 0** — endpoint | `y0 += g0·L` · `s_surf0 += slant0·L` | `advance_to(L)` = same exprs `+0.0` | **byte-identical** → `zero_slope_rate_is_byte_identical` holds |
| **Constant, 0<\|r\|≤RAMP_EPSILON** — y | `y0 + g0·u` *(drops ½ru²)* | `(y0 + g0·u) + ½·r·u²` | **THE T-2 FIX** — restores the dropped term (−3.857 m → 0) |
| **Ramped, \|r\|>RAMP_EPSILON** — y per-step | `((y0+g0·u)+½·r·u²)` | identical expression | **byte-identical** |
| **Ramped** — y endpoint | `y0 + (g0·L + ½·r·L²)` | `(y0 + g0·L) + ½·r·L²` | **≤ 1 ulp** (re-association; ramped values new, tol 1e-3) |
| **Ramped** — surface | `surf += inc` (route-deep, 1.17 M adds) | `base + (offset += inc)` (per-segment) | **C-5 FIX** — −84.84 m → ~mm; tests use tolerance+band |

Two intended behavior changes (T-2 height, C-5 surface); one ≤1-ulp incidental (ramped endpoint y);
everything else **byte-for-bit hills**. The `Constant` arm carries the whole byte-identity regression.

**Guard tests (`track_test.rs`):**

```rust
// (A) T-1's pin — extends zero_slope_rate_is_byte_identical with a constant-slope ARC (the multi-step
//     input the refactor must keep bit-exact; forbids any "always-accumulate surface" simplification).
#[allow(clippy::float_cmp)]
#[test]
fn constant_slope_arc_is_byte_identical_per_step() {
    let g = 0.2_f32;
    let slant = (1.0 + g * g).sqrt();
    let arc = integrate_track(
        &[TrackSegment { length: 30.0, kind: SegmentKind::Arc { curvature: 0.05 }, slope: g, slope_rate: 0.0 }],
        SEGMENT_LENGTH,
    );
    assert_eq!(arc.len(), 61, "⌈30/0.5⌉ interior steps + the explicit endpoint");
    for (i, p) in arc.iter().enumerate() {
        let u = (i as f32 * SEGMENT_LENGTH).min(30.0);
        assert_eq!(p.center.y, g * u, "closed-form y bit-for-bit at every step");
        assert_eq!(p.surface_length, slant * u, "closed-form surface bit-for-bit at every step");
    }
}

// (B) T-2's pin — the §1 seam-gap that let the −3.857 m ship green: integrate a route with
//     sub-threshold ramps and assert the EMITTED center.y, not the segment-field sum.
#[test]
fn subthreshold_ramp_rise_is_integrated_not_dropped() {
    // A long edge whose slope ramps a TINY amount (|r| < RAMP_EPSILON): the dropped ½·r·L² is
    // significant because L is large. r = -5e-7 over L = 3000 m ⇒ ½·5e-7·3000² = 2.25 m of rise the
    // old `ramped`-gated linear branch silently discarded.
    let l = 3000.0_f32;
    let r = -5e-7_f32;
    let segs = [TrackSegment { length: l, kind: SegmentKind::Straight, slope: 0.05, slope_rate: r }];
    let s = integrate_track(&segs, SEGMENT_LENGTH);
    let got = s.last().unwrap().center.y;
    let want = 0.05 * l + 0.5 * r * l * l; // closed-form quadratic rise
    assert!((got - want).abs() < 0.05, "sub-threshold ramp rise must be integrated: got {got}, want {want}");
}
```
*(Pins A + B live in `track_test.rs`; B is a synthetic, fixture-free worst case — reds ~2.25 m on
HEAD, greens after ①.1.)*

**Real-route guards (`real_world_test.rs`) — PROMOTED to included** (they pin the *deployed*
regression, not just the synthetic mechanism; the advisor's call, both verified). The file gains
`use wasm_engine::{consts::SEGMENT_LENGTH, track::integrate_track};`:
```rust
// (C) T-2 on the deployed route: integrated center.y must equal the survey net rise (was −3.857 m).
#[test]
fn real_route_elevation_integrates_to_survey_net_rise() {
    let segs = encoded_to_segments(POLYLINE.trim(), Some(ELEVATION.trim())).unwrap();
    let integrated = integrate_track(&segs, SEGMENT_LENGTH).last().unwrap().center.y;
    let elevs = decode_elevation(ELEVATION.trim());
    let survey = elevs.last().unwrap() - elevs.first().unwrap();
    assert!((integrated - survey).abs() < 0.5, "integrated rise {integrated} vs survey {survey}");
} // VERIFIED: −0.000 m post-fix (was −3.857 m).

// (D) C-5 on the deployed route: f32 surface_length must track an f64 left-endpoint reference (the
//     per-segment base+offset fix; the old per-step accumulation drifted −84.84 m).
#[test]
fn real_route_surface_tracks_f64_reference() {
    let segs = encoded_to_segments(POLYLINE.trim(), Some(ELEVATION.trim())).unwrap();
    let f32_surface = integrate_track(&segs, SEGMENT_LENGTH).last().unwrap().surface_length;
    let ds = SEGMENT_LENGTH as f64;
    let mut ref64 = 0.0_f64;
    for seg in &segs {
        let (g0, r, l) = (seg.slope as f64, seg.slope_rate as f64, seg.length as f64);
        if r.abs() > 1e-6 {
            let steps = (l / ds).ceil() as usize;
            let mut u_prev = 0.0_f64;
            for step in 0..steps {
                let u = (step as f64 * ds).min(l);
                ref64 += (1.0 + (g0 + r * u_prev).powi(2)).sqrt() * (u - u_prev);
                u_prev = u;
            }
            ref64 += (1.0 + (g0 + r * u_prev).powi(2)).sqrt() * (l - u_prev);
        } else {
            ref64 += (1.0 + g0 * g0).sqrt() * l;
        }
    }
    assert!((f32_surface as f64 - ref64).abs() < 1.0, "C-5: f32 surface must track f64 within 1 m");
} // VERIFIED: −0.717 m post-fix (was −84.842 m). The < 1 m tolerance is the per-segment f32 floor.
```

### ①.2 — C-finding-2: rewrite the imprecise telescoping comment (CONTESTED → Tiger adjudicates)

Re-anchored to HEAD (hills' T-6 already edited the adjacent `None ⇒` clause; the misattributing
sentence is untouched, by design). Recommend the precise rewrite (the math above shows why "per-edge
deficit" is the wrong decomposition); **Tiger's call** given GF-1's charitable-reading defense.
```diff
--- a/packages/wasm-engine/src/polyline.rs
+++ b/packages/wasm-engine/src/polyline.rs
@@ (Stage 3b comment, current HEAD)
     // (Stage 4a), so the slope is continuous across every boundary (C¹ — no crease) AND the rise still
-    // telescopes to net: the secant's ½Δe₀ + ½Δe_last endpoint terms exactly cancel the per-edge
-    // trapezoidal deficit. An absent or mismatched channel never reaches here — the boundary
+    // telescopes to net: with the length-weighted secant, each interior vertex's tangent times its
+    // combined half-edges ḡ_j·½(L_{j−1}+L_j) reduces to exactly ½(e_{j+1}−e_{j−1}) (the secant
+    // DENOMINATOR cancels the trapezoid weights); the interior then telescopes to ½[(e_n+e_{n−1})−
+    // (e₀+e₁)], and the two endpoint half-terms ½(e₁−e₀)+½(e_n−e_{n−1}) complete the sum to
+    // e_last−e_first. An absent or mismatched channel never reaches here — the boundary
```

---

## Group ② — calibration harvest (generalizable-only)

### ②.1 — NEW `feedback_*.md`: a DROP needs the worst case measured, same as a fix

The teaching delta: **both** of Tiger's HIGH findings are findings track-C **dropped** — and one drop
was empirically wrong. track-C dropped T-2's territory (§8 importer/integrate composition) reasoning
"curvature-independent vertical math, no interaction term → YAGNI" — an *analytic* dismissal that
never measured the worst case. The dropped term scales as `½·r·L²`; on the route's 2948 m edge that is
2.95 m, and −3.857 m net. **Rule:** `feedback_verify_review_finding_before_fixing` applies to **DROPS**,
not just fixes — a coverage/composition DROP justified by "no interaction / YAGNI / negligible" must
**bound the worst case with a number** before dropping (the L²-scaling here is exactly what
[[feedback-quantify-before-microoptimizing]] guards, *inverted*: track-C UNDER-quantified a risk
instead of over-quantifying a saving). And the §25 drop (T-1's territory): track-C dropped it because
the two fixes IT considered (helper / `slant()` fn) were unsound — but an unsound *candidate fix* is an
argument for a **better form** (the strategy enum Tiger chose), not for dropping a real smell. Proposed
file: `feedback_measure_before_dropping_a_finding.md`.

### ②.2 — log "no delta" (no new artifact)

The C-finding-2 C-vs-T dispute resolved to "ambiguous comment, both readings have a grain" — a
one-off math reconciliation, not a generalizable calibration rule. The §18 RAMP_EPSILON /
STRAIGHT_CURVATURE_EPSILON coordination is already captured by the hills harvest. No Part III/IV edit.

---

## 2. Apply order & acceptance

1. **`consts.rs`** RAMP_EPSILON → **`track.rs`** `use` + enum + body (①.1) → **`track_test.rs`** pins
   A+B → **`real_world_test.rs`** pins C+D (+ the `use`) → **`polyline.rs`** comment (①.2, on Tiger's go).
2. `cd packages/wasm-engine && cargo test` → **52/52** (48 + 4 guards), 0 failed. *(Prototype-confirmed
   — see §0.)* The proof, all reproduced: pin B red→green (`150`→`147.75`); pin C real-route elevation
   −3.857 → −0.000 m; pin D real-route surface −84.842 → −0.717 m; `zero_slope_rate_is_byte_identical`
   + pin A stay bit-for-bit green; the ramped/crest tests stay green.
3. `cargo clippy --all-targets` → clean (0 new; the 1 `map_or` is depth-test's co-resident).

**Behavioral invariant:** every r=0 site is byte-for-bit hills (the `Constant` arm). The only intended
changes are the two measured bugs — T-2 (sub-threshold height, −3.857 m) and C-5 (surface f32,
−84.84 m) — both now under guard.

---

## 3. §6 cross-ref — this settle builds on the landed hills tree

- `RAMP_EPSILON` lands beside hills' `STRAIGHT_CURVATURE_EPSILON` (Fix 2) in `consts.rs` — the
  coordinated pair the hills diff-plan §6 anticipated.
- ①.2's comment fix re-anchors cleanly because hills' T-6 edited only the *adjacent* `None ⇒` clause,
  not the misattributing sentence (left for this review, by design).
- `integrate_track` (T-1/T-2/C-5's target) was **untouched** by the hills settle (hills only changed
  `track.rs:112`, the κ epsilon), so ①.1 rebases with no conflict.

## 4. On approval

Apply Group ① to the working tree (uncommitted) — re-applying the **prototype's exact strings** (the
verified source of truth, not a re-derivation) — run the gate (§2), settle ①.2 + the ②.1 harvest per
Tiger's rulings on the contested comment and the severity provenance. This file is the **T9 trace**.
The refactor is prototype-verified (§0); if anything lands on the branch before approval, re-run the
prototype against the new HEAD first ([[feedback-rederive-superseded-finding-against-live-code]]).
