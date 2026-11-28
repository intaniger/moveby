---
reviewer: tiger
subject: slope-ramp@196c506
date: 2026-06-10
status: TRACK-T COMPLETE — `t` fired (Tiger, 2026-06-13): T-1 + T-2 the final set, both severity HIGH. Reconciled × track-C → SETTLED + APPLIED (`slope-ramp-196c506-diff-plan-20260613.md`, 52/52, prototype-verified).
verdict: SHIP WITH FIXES — T-1 (VerticalProfile refactor) + T-2 (unconditional-quadratic y, −3.857→−0.000 m) fixed; C-5 folded in (−84.84→−0.72 m); RAMP_EPSILON named; C-finding-2 → precise rewrite (Tiger ruled); A-only (B dropped). Tiger-approved 2026-06-13.
paired_with: slope-ramp-196c506-diff-plan-20260613.md (settle) · slope-ramp-196c506-claude-20260610.md (track-C)
---

<!--
  Track-T report — Tiger's INDEPENDENT review (CODE_REVIEW.md Part I, track T) of the
  slope-ramp@196c506 changeset ("soft-hills"). This file is a TEMPLATE generated for Tiger: the
  scope below is objective grounding (subject / commit / files, lifted from the paired track-C);
  the Findings table fills as Tiger stakes findings (T-1, T-2 staked in-session 2026-06-13). Per CODE_REVIEW.md I.2h +
  feedback_no_settle_before_track_t_finished (Rule 1, NO VOICE-OVER): every finding, severity,
  disposition, and the final verdict here are TIGER'S to author. Claude must NOT assert them in
  Tiger's name — at most it may add an explicitly-marked "grounding (Claude)" corroboration once
  Tiger has staked a finding. The file stays status: IN PROGRESS / verdict: pending until Tiger
  fills and declares it complete (the `t` event). No reconcile / adjudicate / settle / diff-plan
  until then (Rule 2, NO PREMATURE SETTLE) — the machine holds at (C, ¬T).
-->

## Track-T report (in progress — template)

**Scope** — Subject: the `slope-ramp@196c506` changeset (the soft-hills RFC: quadratic-`y`
integrate, per-step surface accrual, `&&!ramped` tessellation, construction-A secant importer).
Track-T runs INDEPENDENT of track-C (`slope-ramp-196c506-claude-20260610.md`); overlap is
reconciled at the join, not pre-merged. Lens: does this fit *this* renderer, not a book-page audit.

_Grounding (Claude, objective — NOT a disposition):_ track-C enumerated the changeset via
`git diff 9416c1d 196c506` (the COMMIT, not the working tree). In-scope `.rs`:
`packages/wasm-engine/src/{track.rs, polyline.rs, consts.rs, lib.rs}` + the test suite
(`tests/{track_test.rs, polyline_test.rs, real_world_test.rs}`) via a §8 coverage agent. Excluded:
`.claude/tasks/*`, `CLAUDE.md`, `Cargo.*`, non-inline shaders, all working-tree drift. ~190 source
+ ~250 test lines changed. Cross-reference: track-C scope-narrowed its `track.rs:155`
slope-rate-epsilon finding to NOT touch the curvature epsilons — hills' OPEN track-C Fix 2 owns
those; reconcile at the joint `(C,T)` settle once both track-Ts land.

**Findings**

| # | Principle | Reasoning | Proposed diff |
|---|---|---|---|
| T-1 | §20 name-the-combination · §25 one-altitude — **severity: Tiger to set** | One decision — which vertical strategy integrates this segment — is re-spelled at 3 sites in `integrate_track`: steps policy :160, per-step `(y, S)` fork :178, endpoint-carry fork :205 (a re-spell of :178's formulas at `u = L`), with `surf`/`u_prev` leaking into segment scope though only the ramp path owns them. CPU + construction-time ⇒ NOT the GLSL-branching rule; structural, not cycles. | `VerticalProfile { Constant, Ramped }`, chosen ONCE per segment; loop and endpoint both consume one `advance_to(u)` seam (endpoint = `advance_to(length)`, deleting the :205 block). Also carries the **C-5** surface-precision fix (Tiger folded it in 2026-06-13: the `Ramped` arm accumulates a per-segment base + within-segment offset, not a route-deep `surf`). Full sketch, bit-audit, and the pin-first guard test: **T-1 grounding** below. |
| T-2 | §3 fail-loud-not-silent · §1 test-behind-a-seam — **severity: Tiger to set** | `integrate_track` silently DROPS the `½·slope_rate·u²` term from `y` whenever `|slope_rate| ≤ 1e-6` (the `ramped` gate at :155 also selects the y-formula, :184 vs :187 / :208 vs :211). The gate tests the RATE, but the dropped height scales as `½·r·L²`, so on the route's long edges (max **2948 m**) it is far from negligible — **measured:** −3.86 m net end-elevation drift, 2.95 m worst single edge, 15.05 m cumulative-local, 129 Arcs + 7 Straights affected. Breaks the RFC's "preserve telescoping net rise" at the INTEGRATED level; the shipped net-rise test misses it (sums segment *fields*, never integrates `center.y`). | **(A · clear win)** compute `y` via the quadratic UNCONDITIONALLY — byte-identical to hills at `r=0` (`+½·0·u²=+0.0`), correct for `0<|r|≤1e-6`; `ramped` then keeps only the merge + surface roles. **(B · optional)** also make the Straight-merge test sag-aware so long gentle straights tessellate, killing the residual ≤0.74 m mid-edge sag (7 edges). **+ guard test** that integrates the real route and asserts actual `center.y` end ≈ survey (closes the §1 seam-gap that let this ship green). Composes with T-1 — same `VerticalProfile` home. Full measurement + derivation: **C-3** grounding below. |

**T-1 stake (Tiger, in-session 2026-06-13, verbatim):** *"I smelled many `ramped` branching
there. Do you have a better form for it?"* → Claude offered Form A (hoist equations onto
`TrackSegment` selectors) vs Form B (strategy enum) → *"I preferred `enum VerticalProfile`
style."* The row cells above are drafted by Claude FROM that stake — Tiger edits freely; severity
and disposition remain his alone.

**T-2 stake (Tiger, in-session 2026-06-13):** promoted from grounding candidate **C-3** on Tiger's
*"Yes, go ahead."* C-3 was Claude's OWN mis-rated candidate (first called "sub-cm, not worth a fix";
measured to ≈3.9 m) — so this promotion also corrects a Claude self-error into a real finding. Claude
drafted the T-2 row from the already-measured C-3 material at Tiger's direction; **severity,
disposition, and the A-vs-B (+ residual-sag) sub-choices remain Tiger's**, resolved at
adjudicate/settle. No code applied — held at `(C, ¬T)`. Full grounding is the **C-3** block below (not
duplicated here).

#### T-1 grounding (Claude)

**Fork map — three consultations collapse to one choice:**

```
ramped consulted at 3 sites (196c506)              after (enum form)
  :155  let ramped = r.abs() > 1e-6          →     VerticalProfile::new       ← the ONE choice
  :160  steps merge policy                   →     reads vert.is_ramped()     (policy — stays)
  :178  per-step (y, S) if/else              →     vert.advance_to(u)         ← both arms, once
  :205  endpoint-carry if/else               →     vert.advance_to(length)    ← duplication gone
        (re-spells :178 at u = L)                  surf/u_prev hidden inside the Ramped arm
```

**Why two arms must survive somewhere (fork irreducibility).** The ramp's slant integral
`∫√(1+(g₀+rt)²)dt` has no elementary closed form except the asinh one — which divides by `r`,
singular exactly at the constant case. And unifying to always-accumulate instead would break the
RFC's byte-for-byte requirement on constant-slope **Arcs**: multi-step, so an f32 Σ of increments
≠ the closed form `slant·u` (merged Straights, steps = 1, would survive — Arcs sink it). So the
linear/quadratic fork is load-bearing; the refactor's job is to make it once, named — not thrice.
(Form A's unconditional-quadratic `y` was also viable bit-exactly, but B keeps both arms verbatim,
so no floating-point argument is needed at all beyond the one endpoint note below.)

**Proposed shape** (sketch — applies at settle, NOT applied to the tree; enum stays private to
`track.rs`, no `pub`, no bindgen — tests reach it through `integrate_track`):

```rust
/// The segment's VERTICAL strategy — y(u) and S(u) along the horizontal run, chosen ONCE per
/// segment. SegmentKind is the horizontal twin (Straight/Arc); this is the vertical one
/// (Constant/Ramped) — the code mirrors the RFC's two-axis table.
enum VerticalProfile {
    /// slope_rate == 0 — hills' closed forms VERBATIM (the byte-identity arm).
    Constant { y0: f32, surf0: f32, g0: f32, slant: f32 },
    /// slope_rate ≠ 0 — quadratic y; surface accrues left-endpoint per visited u.
    Ramped { y0: f32, g0: f32, r: f32, surf: f32, u_prev: f32 },
}

impl VerticalProfile {
    /// The one home of the ramp threshold (track-C's open epsilon finding lands here).
    fn new(seg: &TrackSegment, y0: f32, surf0: f32) -> Self {
        let (g0, r) = (seg.slope, seg.slope_rate);
        if r.abs() > 1e-6 {
            Self::Ramped { y0, g0, r, surf: surf0, u_prev: 0.0 }
        } else {
            Self::Constant { y0, surf0, g0, slant: (1.0 + g0 * g0).sqrt() }
        }
    }

    fn is_ramped(&self) -> bool {
        matches!(self, Self::Ramped { .. })
    }

    /// Advance to horizontal offset u (non-decreasing across calls) → (y(u), S(u)).
    /// Command-named (the Iterator::next shape): the Ramped arm accrues its left-endpoint
    /// surface sum — the one mutating seam; the Constant arm is pure per call.
    fn advance_to(&mut self, u: f32) -> (f32, f32) {
        match self {
            Self::Constant { y0, surf0, g0, slant } => (*y0 + *g0 * u, *surf0 + *slant * u),
            Self::Ramped { y0, g0, r, surf, u_prev } => {
                let g_prev = *g0 + *r * *u_prev;
                *surf += (1.0 + g_prev * g_prev).sqrt() * (u - *u_prev);
                *u_prev = u;
                (*y0 + *g0 * u + 0.5 * *r * u * u, *surf)
            }
        }
    }
}
```

```rust
// integrate_track's per-segment body (replaces :151-:213):
for seg in segments {
    let k = seg.kind.curvature();
    let mut vert = VerticalProfile::new(seg, y0, s_surf0);

    // Merge policy unchanged: lerp-exact ⇔ Straight AND constant-slope.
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

    // Endpoint carry = the SAME seam at u = length — the old :205-:213 if/else is gone.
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

**Bit-identity audit** (both arms move VERBATIM, so the table is short):

| site | 196c506 | enum form | identical? |
|---|---|---|---|
| Constant per-step + endpoint (y, S) | `y0 + g0*u` · `s_surf0 + slant0*u` · `y0 += g0*L` · `s_surf0 += slant0*L` | same expressions, relocated | **bit-for-bit** |
| Ramped per-step (y, S) + endpoint S | `(y0 + g0*u) + 0.5*r*u*u` · `surf += √(1+g_prev²)·(u−u_prev)` | same expressions, relocated | **bit-for-bit** |
| Ramped endpoint carry, y only | `y0 += g0*L + 0.5*r*L*L` ⇒ `y0 + (a+b)` | `advance_to(L)` ⇒ `(y0 + a) + b` | **≤ 1 ulp** — the refactor's ONE numeric delta. It unifies the carry to the per-step association (196c506 is internally inconsistent between :184 and :208); `r ≠ 0` values are new in this changeset and nothing pins them (test tolerances 1e-3) |

**Guard-rail — land BEFORE the refactor** (green on 196c506; the refactor then runs under it):
extend `zero_slope_rate_is_byte_identical_to_constant_slope` with a constant-slope **Arc** — the
multi-step input that forbids always-accumulate, today unpinned (only the merged Straight is):

```rust
// Same #[allow(clippy::float_cmp)] — bit-for-bit on purpose.
let g = 0.2_f32;
let slant = (1.0 + g * g).sqrt();
let arc = integrate_track(
    &[TrackSegment {
        length: 30.0,
        kind: SegmentKind::Arc { curvature: 0.05 },
        slope: g,
        slope_rate: 0.0,
    }],
    SEGMENT_LENGTH,
);
assert_eq!(arc.len(), 61, "⌈30/0.5⌉ interior steps + the explicit endpoint");
for (i, p) in arc.iter().enumerate() {
    let u = (i as f32 * SEGMENT_LENGTH).min(30.0); // interiors on the ds grid; last = endpoint
    assert_eq!(p.center.y, g * u, "closed-form y bit-for-bit at every step");
    assert_eq!(p.surface_length, slant * u, "closed-form S bit-for-bit at every step");
}
```

Apply-time proof harness: this pin + the existing byte test + FACT A/B + the parabola/crest tests
(both arms covered mechanically; no screenshot needed).

**Reconcile tie-ins:**
- Track-C's open slope-rate-epsilon finding (the `1e-6` at :155) lands in `VerticalProfile::new` —
  the threshold's single home either way. If Tiger rates T-1 a fix, the two compose into ONE
  settle-diff region (same lines); bucket them jointly at adjudication.
- C-3 (below) is now a MEASURED ~3.9 m elevation drift (not a completeness note), and the *naive*
  enum REPRODUCES it (`VerticalProfile::new` keeps the same `|r|>1e-6` cut). The fix composes with
  T-1: make `advance_to` use the quadratic `y` in BOTH arms (byte-identical at `r=0` per the
  bit-audit), so the `Constant`/`Ramped` split narrows to the *surface* only and the enum becomes the
  single home that REPAIRS C-3 instead of re-encoding it. Reconcile T-1 + C-3 jointly.
- C-5 (below) is FOLDED INTO T-1 (Tiger, 2026-06-13) — no separate finding row. The `Ramped` arm's
  surface accumulator becomes a per-SEGMENT base + a within-segment offset (accrued from 0 over just
  that segment's steps), so `surface = base + offset` never sees the route-deep 1.17 M-add chain that
  drifts −84.84 m — mirrors hills' per-segment structure at ≈zero cost. (The sketch above shows the
  naive route-cumulative `surf` for clarity; the folded form splits it into base + offset.)
- The tests' re-spelled equations (C¹ end-slope, quadratic net-rise in `real_world_test` /
  `polyline_test`) remain — defensible as independent-oracle spelling. `TrackSegment::slope_at(u)`
  / `rise(u)` selectors compose with the enum if Tiger's "equation abstracted elsewhere" point
  targets them (not yet pointed).

---

### Grounding (Claude) — candidate observations, NOT findings

Per CODE_REVIEW.md I.2h / `feedback_no_settle_before_track_t_finished` Rule 1 (NO VOICE-OVER), the
table above stays **Tiger's**. The material below is explicitly-marked Claude grounding: reproduced
facts and candidate observations Tiger may **adopt, reword, or reject** as a finding — none carries a
severity or disposition in Tiger's name, and none satisfies the join. Confidence is Claude's own.
Subject re-verified against the working tree at `196c506`; `cargo test` green (track_test **12/12**,
full suite green), `cargo clippy` clean on `src/`.

**Verified-correct (grounding facts — no defect; recorded so they aren't re-litigated):**

- **GF-1 · Telescoping net-rise holds EXACTLY in general, not just on the fixtures.** Construction
  A gives edge `i` per-edge rise `slope·L + ½·slope_rate·L² = ½(ḡ_i + ḡ_{i+1})·L_i` (trapezoid in
  vertex tangents). Proved algebraically that `Σ_i ½(ḡ_i+ḡ_{i+1})L_i = e_last − e_first` for arbitrary
  edge lengths (the secant's ½Δe₀ + ½Δe_last endpoint terms cancel the per-edge deficit — the
  `polyline.rs:189` comment's claim is correct). So the real-route test's `< 2.0 m` tolerance is pure
  f32 accumulation over 4438 edges, not a model approximation. (high)
- **GF-2 · C¹ is by construction.** Edge `i` end slope `= slope + slope_rate·L = ḡ_i + (ḡ_{i+1}−ḡ_i)
  = ḡ_{i+1} =` next edge's start slope (`track.rs`/`polyline.rs:208–224`). Interior boundaries match
  exactly; the two route ends take their one adjacent edge slope. (high)
- **GF-3 · `slope_rate = 0` byte-identical regression is real.** The non-ramped branch
  (`track.rs:185–188, 210–212`) keeps hills' exact closed form `y = y0+g0·u`, `surf = s_surf0+slant0·u`;
  the `zero_slope_rate_is_byte_identical_to_constant_slope` test asserts bit-equality (`assert_eq!`),
  not tolerance. Backward-compat constraint is genuinely met. (high)

**Candidate observations (provisional — Tiger to judge if any is a finding, and at what severity):**

- **C-1 · Demo rounds only the crest; the descent→runout boundaries keep hills' creases.** `consts.rs`
  MOCK: idx4→idx5 (the climb→descent crest) is now C¹ (both 0 at s≈260) ✅. But idx5 still **ends at
  −0.08** into idx6 (`slope 0.0`) — an unchanged `−0.08 → 0.0` valley-floor kink at s≈310 — and
  idx6→idx7 keeps `0.0 → −0.02`. These pre-date slope-ramp (identical in hills) and ST2's stated scope
  was *"round the demo crest"*, so this may be deliberately out of scope. Surfaced as a scope question,
  not a defect: is a partially-smoothed demo (crest rounded, valley not) the intended ST2 result? (low —
  calibration/scope, not correctness)
- **C-2 · Commented-out demo-velocity alternate in `lib.rs`.** The change activates `velocity: 20.0`
  and leaves `// velocity: 16.666667` commented above it (and a prior `// velocity: 50.0` was already
  there). Clean Code §commented-code would flag a commented alternate; *this CLAUDE.md* may bless it as
  a demo-knob idiom. Pure calibration call — keep the idiom or strip the dead line. (low — ADVISORY at
  most)
- **C-3 · [PROMOTED → finding T-2, 2026-06-13] Below the `|r| > 1e-6` threshold (`track.rs:155`),
  `integrate_track` DROPS the `½·r·u²` term from `y`** — both the per-sample `y` (:184 vs the :187
  linear branch) and the endpoint carry
  (:208 vs :211), because the one `ramped` flag gates BOTH the tessellation decision AND the y-formula.
  **CORRECTION — measured 2026-06-13; my first pass rated this "sub-cm, not worth a fix" and that was
  WRONG.** I bounded the dropped `½|r|L²` with `|r| ≤ 1e-6` but *assumed* `L ≈ 148 m` (the mean edge)
  without measuring the max. The term scales as **L²** and the route's longest edge is **2948 m**, so
  `½·6.8e-7·2948² = 2.95 m`, not 1 cm. Measured on the real fixtures (`integrate_track` run end-to-end):
    - gap edges (`0 < |r| ≤ 1e-6`): **129 Arcs + 7 Straights** of 4438;
    - worst single edge **2.95 m** dropped (the 2948 m edge, `r = 6.8e-7`);
    - `integrate_track` ACTUAL end elevation **203.743 m vs survey 207.600 m → −3.86 m net drift**;
      cumulative `Σ|½rL²|` = **15.05 m** of local elevation error scattered along the route;
    - mechanism confirmed to the mm: predicted `seg_sum − Σ(signed ½rL²) = 203.742` = measured `203.743`.
  This **violates the RFC's hard "preserve telescoping net rise" constraint at the INTEGRATED level**
  (the segment *data* telescopes to 207.6; the road `integrate_track` *emits* does not), and **no
  shipped test catches it** — `importer_builds_a_hilly_track_with_telescoping_net_rise` sums segment
  *fields* (`Σ slope·L + ½·slope_rate·L²` = 207.6 ✓), it never integrates and checks `center.y` (§1
  test-behind-a-seam: the riskiest seam — the integrator dropping terms — is unguarded).
  *Fix (falls out of the T-1 bit-audit):* compute `y` via the quadratic **unconditionally** — it is
  byte-identical to hills at `r = 0` (`+ ½·0·u² = +0.0`, IEEE identity), so `r = 0` stays a regression
  and `0 < |r| ≤ 1e-6` becomes correct; `ramped` then governs only the Straight merge + surface
  byte-identity, not `y`. Composes with T-1 (`advance_to` uses the quadratic in both arms). Residual: a
  merged sub-threshold Straight still chord-cuts its parabola (max sag `r·L²/8 ≈ 0.74 m`), so D1's merge
  test arguably wants length/sag-awareness too — smaller, only 7 edges. **No longer a completeness note;
  reads as a real correctness finding — recommend promoting to a Tiger row (T-2?).** (Claude confidence
  high; severity + the finding itself remain Tiger's to author.)
- **C-4 · `surface_length` left-endpoint Riemann sum (`track.rs:181–182, 207–209`) — MEASURED FINE,
  and structurally UNLIKE C-3.** The ramp accrues slant at each sub-interval's START slope `g(u_prev)`
  (a left-endpoint quadrature). C-3 reflex: does it blow up on long edges too? **No** — a *dropped term*
  (C-3) scales as `½rL²` (∝ L², explodes at 2948 m); a quadrature *approximation* telescopes:
  `trapezoid − left = ½·ds·(slant_end − slant_start)` per segment, then again across the C¹ route to
  `½·ds·(slant_route_end − slant_route_start)`, **independent of L**. Measured on the real route:
  `leftsum_f64 − exact_asinh` = **4.4 mm over 658 km** (worst single segment 6.5 mm). Genuinely fine —
  measured, not just asserted (the C-3 lesson applied). (none — confirmed)
- **C-5 · [surfaced WHILE measuring C-4 · FOLDED → T-1 fix, 2026-06-13] `surface_length`'s f32
  accumulator drifts −84.84 m over the route — a precision regression vs hills.** Decomposing the C-4 measurement: the quadrature part is
  4.4 mm, but integrate_track's SHIPPED f32 surface is **−84.84 m** below the f64 same-algorithm sum —
  pure f32 roundoff. Cause: the ramp path accumulates `surf += …` **per ds step (1,174,848 additions**
  on the real route) vs hills' **~4,438** per-segment `s_surf0 += slant·L`. Adding ~0.5 m increments
  into an accumulator at 10⁵–10⁶ m (f32 ULP ≈ 62 mm there) is the small-into-large roundoff trap; hills'
  coarse per-segment steps dodged it. **Likely benign in use** — dashes read LOCAL `surface_length`
  deltas and re-anchor at the player each frame, and it's a smooth ~0.013 % monotone drift, not local
  jitter — but it is a real, slope-ramp-introduced regression. Cheap structural fix (mirrors hills):
  per-SEGMENT base + a within-segment offset (accumulated only over that segment's steps), so surface =
  base + offset never sees a route-deep accumulation; lives in T-1's `VerticalProfile::Ramped` arm
  (it owns `surf`). (low — measured; Tiger's call whether it becomes a finding)

**Measured & CLEARED (a Claude hypothesis that measurement refuted — do not chase):**

- **M-1 · Tessellation does NOT explode the table on the real route.** Hypothesis: construction A gives
  ~every edge a nonzero `slope_rate`, so previously-merged straights now tessellate at `ds=0.5 m`,
  ballooning `Engine.samples`. **Measured** (real fixtures, `integrate_track` len, construction-A vs
  the same segs with `slope_rate` zeroed): **4438 edges, only 39 Straights** — the route is ~99% Arcs
  that *already* tessellated under hills. Samples 1,301,882 vs 1,283,036 = **×1.01** (+18.8k, the 32
  ramped straights). The 41.7 MB full-table footprint is real but **pre-existing (arcs)**, not
  introduced by slope-ramp. Concern withdrawn. (per `feedback_quantify_before_microoptimizing` /
  `feedback_verify_review_finding_before_fixing` — measured before asserting.)

**Pre-existing (out of THIS changeset's scope — noted so they aren't re-investigated):**

- **PX-1 · `cargo clippy --tests`** flags `map_or(true, …)` → `is_none_or` at `real_world_test.rs:84`,
  inside the **dedupe smoke test** — code this changeset did **not** touch (its real_world_test edits
  start at the importer/telescoping test, line ~158). A newer-lint nit, not a slope-ramp finding.

---

**TRACK-T COMPLETE (Tiger, 2026-06-13).** The `t` event fired: **T-1 and T-2 are the final finding
set**, both severity **HIGH** (Tiger's call). The join `(C, T)` is satisfied; reconcile × track-C →
adjudicate → settle ran, **applied + verified** (`slope-ramp-196c506-diff-plan-20260613.md`, 52/52).
Tiger's adjudications, recorded factually (not voice-over): both findings **fixed** via the
`VerticalProfile` refactor (T-1's chosen enum form, carrying T-2's unconditional-quadratic `y`); the
grounding-block **C-5** folded into T-1 (surface −84.84→−0.72 m); **C-finding-2** (the track-C/GF-1
contested comment) → **precise rewrite** (Tiger ruled the phrase ambiguous-not-false); T-2's **A-only**
(B's local ≤0.74 m sag dropped). The ②-harvest is `feedback_measure_before_dropping_a_finding.md`
(track-C dropped both of these on analytic dismissals; one was −3.857 m wrong). Grounding facts
GF-1/2/3 stand as recorded; C-1/C-3/C-5 promoted into the settle; C-2/C-4 cleared; PX-1 is
depth-test's co-resident. Awaiting only the post-`approved` Ship (commit).
