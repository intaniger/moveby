# Task: SlopeRamp — smooth crest/valley curves (the vertical clothoid)

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). RFC lifecycle FSM: CLAUDE.md § "SDLC & RFC Lifecycle". Add a row there for this RFC. -->

## Summary

`hills` gave the road real elevation, but with **constant slope per segment** — so the road's vertical
profile is a chain of straight ramps that meet at **sharp creases** at every segment boundary. On the
coarse deployed route (~148 m/edge, mountainous) those creases are plainly visible (Tiger drove it
2026-06-10: "leveling seems very linear"). This RFC rounds them: a per-segment **`slope_rate`** lets the
slope *ramp linearly* within a segment (`g(u) = g₀ + r·u`), so `y` becomes a **quadratic** in arc-length
and the crest/valley becomes a smooth curve — the **vertical analog of the clothoid** (`CurvatureRamp`),
the deferred-since-`curved-road` "constant first, ramps later" follow-up that `hills` OQ#7 named as its
first candidate.

The load-bearing asymmetry that makes this the **easy** half of "ramps": the vertical integral is
**closed-form**. Slope *is* `dy/ds`, so integrating the ramped slope is just `y = y₀ + g₀·u + ½r·u²` — a
trivial quadratic, no Fresnel. The *horizontal* clothoid is hard precisely because its ramped quantity
(curvature → heading) sits *inside* `∫sin θ, ∫cos θ`, which has no closed form (Euler spiral / Fresnel
integrals; Foundations §3 RFC hook). So SlopeRamp resolves that hook's "closed-form-vs-numerical" Open
Question **in favour of closed-form**. The one real cost: a quadratic `y` is **not** `lerp`-exact (hills
ST1's comprehension result — `lerp` reproduces only *linear* functions), so a ramped segment must
**tessellate** (emit one sample per `ds`, like an `Arc`), forgoing the straight-merge. That is the
accepted tradeoff: smoother hills for more vertices on the ramped stretches only.

---

## Context

**Foundations.** This RFC builds on `ENGINE_FOUNDATIONS.md` **§3** (road geometry as `C(s)` — its RFC
hook *names this exact primitive*: "a clothoid `CurvatureRamp` must state in its Decision that κ varies
*within* a segment … forcing a non-trivial `steps` count and a heading integral that is no longer
`θ0+k·u` — a likely Open Question on closed-form-vs-numerical integration"; SlopeRamp is the vertical
twin of that, and the present RFC answers the closed-form question for the *vertical* axis), and **§4**
(road-relative model — the new degree of freedom is a `sample-table` field derived from the
parameterization, never a world coordinate stored on the vehicle). It does **not** touch §9 (occlusion
stays depth-tested — smoother geometry changes no depth code; `cz ⊥ elevation` still holds, hills §3).

### What exists today — constant slope, piecewise-linear hills

`hills` (implemented 2026-06-10) made `TrackSegment` carry a per-segment **`slope: f32`** (`dy/ds`,
constant within the segment), integrated by `integrate_track` into `center.y`:

```rust
// track.rs — hills v1: slope is CONSTANT within a segment.
let g = seg.slope;            // dy/ds_horizontal, fixed for the whole segment
center.y = y0 + g * u;        // y is LINEAR in u  ⇒  1 sample on a Straight suffices (lerp-exact)
y0 += g * seg.length;         // carry to the next segment's start
```

Because `y` is linear in `u` on a constant-slope segment, hills could keep the **straight-merge**: a
`Straight` emits one sample and the renderer's `lerp` reproduces the elevation exactly between its ends
(hills ST1's load-bearing fact). The price is that the slope can **jump discontinuously** at a segment
boundary — `+0.08` meeting `−0.08` is a sharp roof-peak crease, not a rounded crest.

### Why it must change — the creases are visible on the real route

```
 SIDE VIEW — v1 (constant slope per segment)        what SlopeRamp gives

   Y│        ●  ← sharp crease (slope jumps)          Y│       ╭─╮  ← rounded crest
    │       ╱ ╲                                         │      ╱   ╲   (slope eases through 0)
    │     ╱     ╲                                        │    ╱       ╲
    │   ╱         ╲                                      │  ╱           ╲
    └────────────────► s                                 └────────────────► s
```

The deployed route is **coarse (~148 m/edge) and mountainous** (`tests/real_world_test.rs`: slope median
1% / p95 8% / **max 29.4%**, 24 edges >15%), so every per-edge slope change shows as a visible kink.
This is exactly what hills **OQ#7** predicted ("the deployed route is coarse … so creases will be
**visible** there — the first candidate to pull `SlopeRamp` forward") and what Tiger observed on the live
road. `hills` deliberately deferred this behind the **arcs-first / clothoids-later** build order
(`feedback_build_order_real_curve.md`); this RFC is that deferred step, for the vertical axis.

---

## Decision

1. **`slope_rate: f32` on `TrackSegment`** (`d(slope)/ds = d²y/ds²` — the **vertical curvature**, the
   second-order twin of `slope` just as `slope` is the first-order twin of `curvature`). Within a
   segment the slope ramps linearly: `g(u) = slope + slope_rate·u`. `slope_rate = 0` reproduces hills'
   constant-slope segment exactly (backward compatible).
2. **`y` integrates closed-form quadratically:** `y(u) = y₀ + slope·u + ½·slope_rate·u²`. No Fresnel —
   the vertical axis integrates in closed form because `slope` *is* `dy/ds` (Architecture §1). This
   **answers Foundations §3's closed-form-vs-numerical OQ for the vertical axis: closed-form.**
3. **A ramped segment tessellates.** A quadratic `y` is not `lerp`-exact, so a segment with
   `slope_rate ≠ 0` emits one sample per `ds` (like an `Arc`), not the single merged sample of a
   constant-slope `Straight`. The extra vertices land **only on the ramped stretches**.
4. **`surface_length` accumulates per tessellation step** along the ramp (`s_surf += √(1+g(u)²)·du`),
   since the slant integral `∫√(1+(g₀+r·u)²)du` has no trivial closed form and the segment already
   tessellates — so the per-step sum is the natural, exact-at-`ds` ruler (Scope A stays intact).
5. **Stays the vertical axis only.** The horizontal clothoid (`CurvatureRamp`, the Fresnel one) is a
   **separate** future RFC; banking is a separate axis. SlopeRamp keeps `forward.y = 0` and the
   cross-section horizontal — so `cz ⊥ elevation` (hills §3) and the depth-test transparency are
   untouched.

---

## Architecture / Design

### 1. SlopeRamp is curvature's second-order vertical twin — and it integrates in closed form

The road's two shape channels are independent functions of arc-length `s`; each can be **constant** or
**ramped**:

| axis | state | rate (constant primitive) | ramp (the clothoid) | position integral |
|---|---|---|---|---|
| horizontal | heading `θ` | `curvature κ` (`Arc`) | `κ` ramps → **`CurvatureRamp`** | `x,z = ∫sin θ, ∫cos θ` → **Fresnel** (hard) |
| vertical | elevation `y` | `slope g` (hills) | `g` ramps → **`SlopeRamp`** (this RFC) | `y = ∫g` → **quadratic** (trivial) |

The deep reason the vertical is easy: the ramped quantity (`slope`) is *itself* `dy/ds`, so recovering
position is **one** integration of a linear function:

```
   g(u) = g₀ + r·u                          (slope ramps linearly; r = slope_rate)
   y(u) = y₀ + ∫₀ᵘ g(t) dt
        = y₀ + g₀·u + ½·r·u²                 ← closed-form QUADRATIC, exact, no special functions
   at segment end (u = L):  g_end = g₀ + r·L ,   y_end = y₀ + g₀·L + ½·r·L²
```

Contrast the horizontal clothoid: there the ramped quantity (`κ`) integrates to heading `θ(u) = θ₀ +
κ₀·u + ½c·u²` (also quadratic), but **position** then needs `∫sin θ(u) du`, i.e. `∫sin(quadratic)` —
the Fresnel integral, no elementary closed form (Foundations §3; `reference_commonroad_euler_spiral.md`
exists precisely to port a numerical Euler-spiral evaluator for it). **SlopeRamp has no such problem** —
that is why it is the right half of "ramps" to build first.

Worked example — round the demo crest where `Straight(100)@+0.08` meets `Arc(50)@−0.08`. Insert (or
retune) a transition of length `L` over which the slope eases `+0.08 → −0.08`:
`slope_rate r = (−0.08 − 0.08)/L`. Over `L = 40 m`: `r = −0.004 /m`. The crest is now a smooth parabola
`y(u) = y₀ + 0.08·u − 0.002·u²`, peaking where `g(u)=0` (at `u = −g₀/r = 20 m`) — a rounded top instead
of a roof-peak.

### 2. Tessellation — the cost, isolated to the ramped stretches

hills ST1 proved (its T5 comprehension) that the renderer's `lerp` between two samples reproduces only a
**linear** function exactly; a constant-slope `Straight` is therefore one sample + merge. A SlopeRamp's
`y` is **quadratic**, so two endpoints + `lerp` would cut the curve as a chord (the same reason an `Arc`
tessellates horizontally). So `integrate_track`'s `steps` rule extends:

```
   steps(seg) =  1                       if Straight AND slope_rate == 0   (merge survives — flat or constant-slope)
                 ⌈length / ds⌉            otherwise                          (Arc, OR any slope_rate ≠ 0)
```

The extra vertices fall **only** on ramped stretches; constant-slope straights and flats keep the merge.
This is the deliberate tradeoff named in the Summary.

### 3. The importer — where the real road's ramps come from

hills' importer derives a **constant** per-edge `slope = (elev[i+1] − elev[i]) / Lᵢ`; consecutive edges
have different slopes, hence the crease. To smooth, SlopeRamp must give each edge a `slope_rate` so the
slope is **continuous across boundaries** (C¹). Two candidate constructions (Open Question):

- **(A) Per-edge ramp from a smoothed slope.** Compute a vertex slope `ḡ_i` (e.g. the length-weighted
  mean of the two adjacent edge slopes — a Catmull-Rom / Fritsch-Carlson tangent), then set each edge's
  `slope`/`slope_rate` so it ramps `ḡ_i → ḡ_{i+1}` across the edge. C¹ by construction; degenerates to
  hills when the route is already smooth. Mirrors the slope↔curvature field structure (a field, not a
  new `SegmentKind`).
- **(B) Inserted transition segments.** Keep the per-edge constant slopes, splice a short SlopeRamp
  transition at each vertex easing slope between neighbours — the literal vertical-clothoid analog of
  how a horizontal clothoid eases straight→arc. More segments; closer to the OpenDRIVE primitive model.

Both must preserve the **telescoping net-rise** invariant hills ST4 proved
(`Σ slope_i·L_i = e_last − e_first`) — smoothing redistributes slope *within/around* a vertex but must
not change the integral.

### 4. What it does NOT touch

- **Projection / depth / cull** — unchanged. `slope_rate` only bends `center.y`; `forward.y = 0` stays,
  so `cz ⊥ elevation` (hills §3) and depth-test transparency hold. No shader change.
- **`vertex_buffer`** — walks whatever samples `integrate_track` produced; more samples on a ramp, same
  emit. (The Scope-A `surface_length` dash already reads per-sample, so it just works.)
- **Horizontal geometry** — `integrate_arc` (the `x,z,θ` integral) is **completely unchanged**;
  `slope_rate` is threaded only through the `y` / `surface_length` accumulators, exactly as hills' `slope`
  was.

---

## Implementation Plan — prerequisite sub-task DAG

```
   ST1 data model + quadratic integrate (Rust, invisible)
     │   slope_rate on TrackSegment; y = y₀+g₀·u+½r·u²; tessellate when slope_rate≠0; s_surf per step
     ├───────────────┐
     ▼               ▼
   ST2 demo crest   ST3 importer C¹-smoothing
     (round the      (derive slope_rate per edge so slope is continuous;
      MOCK crest)      preserve telescoping net-rise)
```

### ST1 — Data model + closed-form quadratic integration · prereq: none

1. Add `slope_rate: f32` to `TrackSegment`; update every construction site (`slope_rate: 0.0` — the
   compiler enumerates them, hills-style; `0.0` reproduces hills exactly).
2. `integrate_track`: thread a per-segment `r = seg.slope_rate`; emit `center.y = y0 + g0·u + ½·r·u²`
   and `g0_local = slope + r·u`; accumulate `surface_length += √(1+g0_local²)·du` per step; advance
   `y0 += slope·L + ½·r·L²`, `slope_carry`/`g0 += r·L` at segment end.
3. Extend the `steps` rule: `slope_rate ≠ 0 ⇒ ⌈length/ds⌉` (tessellate); else keep hills' `Straight ⇒ 1`.
4. **Test gate (objective):** `Straight(40)@slope=0.08,slope_rate=−0.004` → `y` matches the closed-form
   quadratic at several `u` (peak `y` at `u=20`, `y(40)` = the descending value); a `slope_rate=0`
   segment is **byte-identical** to hills (regression); `surface_length` monotonic. All own-fixture
   (`feedback_test_provides_own_fixture`).
5. **Comprehension gate.**

### ST2 — Demo crest (visual) · prereq: ST1

6. Retune `MOCK_SEGMENTS` so the climb→descent crest uses a `slope_rate` transition (rounded), not the
   abrupt `+0.08 → −0.08` boundary.
7. **Test gate (visual):** the demo crest is visibly **rounded**, no roof-peak; horizon stays level;
   dashes stay surface-spaced; occlusion still correct (depth-test).

### ST3 — Importer C¹-smoothing · prereq: ST1

8. In `xz_to_segments`: from the per-vertex elevations, derive a `slope_rate` per edge (OQ: construction
   A vs B) so the slope is continuous across boundaries; preserve `Σ slope_i·L_i = net rise`.
9. **Test gate (objective):** the real route (`tests/real_world_test.rs`) yields **C¹-continuous** slope
   (no jump > ε at boundaries) **and** the same telescoping net rise (**+207.6 m**) hills ST4 pinned; a
   synthetic already-smooth profile recovers near-zero `slope_rate`.
10. **Visual:** the real deployed road's creases are gone — smooth hills.

---

## Requirements

### Functional

- [ ] `slope_rate` ramps slope linearly within a segment; `y` follows the closed-form quadratic exactly.
- [ ] `slope_rate = 0` reproduces hills' constant-slope road **byte-for-byte** (backward compatible).
- [ ] Ramped segments tessellate so the quadratic `y` is captured (no chord-cut); constant-slope/flat
      segments keep the straight-merge.
- [ ] The importer produces C¹-continuous slope on the real route while preserving telescoping net rise.
- [ ] The demo crest and the real road both render as **smooth** hills (no visible creases).

### Non-functional

- [ ] No new JS/npm libraries; no new Rust deps. Closed-form integration only (no Fresnel/special-fn).
- [ ] No shader change; no projection/depth/cull change (`forward.y = 0`; `cz ⊥ elevation` preserved).
- [ ] Vertex-buffer stride unchanged (elevation still rides `center.y`; only sample *count* grows on ramps).
- [ ] `cargo test` stays green; new tests are **own-fixture** (no assertion against `MOCK_SEGMENTS`).
- [ ] Deterministic, `cargo test`-pinned integration (Core Principle 13).

---

## Non-goals

- **The horizontal clothoid (`CurvatureRamp`).** The Fresnel/Euler-spiral half is a **separate** RFC
  (`reference_commonroad_euler_spiral.md`); this RFC is the vertical axis only. (They *could* share a
  generic "ramp a per-segment rate" mechanism — an Open Question — but CurvatureRamp's numerical position
  integral is out of scope here.)
- **Full splines (cubic Hermite / Catmull-Rom curves) as the geometry primitive.** SlopeRamp keeps the
  segment/clothoid vocabulary (piecewise *quadratic* `y`), not a global spline. A smoothing *tangent* may
  borrow Catmull-Rom math (ST3 OQ) without making the curve a spline.
- **Road banking** (cross-section tilt / `up` = road normal) — a separate future axis (hills Non-goal).
- **Camera pitch** — `forward.y = 0` stays (keeps `cz ⊥ elevation`).

---

## Open Questions

- **Importer construction A vs B** (Architecture §3): per-edge ramp from a smoothed vertex-slope (field,
  mirrors slope↔curvature) **vs** inserted transition segments (OpenDRIVE-literal). *Lean: A* — fewer
  segments, C¹ by construction, no new `SegmentKind`. Tiger's call.
  - **A** — per-edge ramp from the smoothed vertex-slope (field). Real-road check (deployed Thai
    polyline): A's profile drifts from the survey by median 0.32 m, max 7 m (1 vertex of 4439), net
    rise exact; B's extra segments aren't worth it (Tiger, 2026-06-10).
- **Vertex-slope tangent rule** (if A): plain length-weighted mean vs a monotonicity-preserving
  (Fritsch–Carlson) tangent that won't overshoot into a fake dip on a monotone climb. *Lean:
  monotonicity-preserving* — a real road shouldn't invent valleys.
  - **plain length-weighted secant — NOT Fritsch–Carlson** (overrides the lean above). With quadratic
    ramps the secant already can't invent a valley on a climb (a straight line between two uphill
    vertex-slopes stays uphill), and FC's clamp *breaks* the exact telescoping net rise A depends on
    (under FC the `e=[0,1,100]` climb reaches only ~52 m of the real 100 m). Plain secant: simpler, net
    rise exact (Tiger, 2026-06-10).
- **Tessellation `ds` on ramps** — reuse `SEGMENT_LENGTH` (0.5 m, the arc density) or a coarser ramp
  density (a ramp is gentler than a tight arc)? Bounds the vertex-count cost.
  - reuse `SEGMENT_LENGTH` for simplicity.
- **`surface_length` on a ramp** — per-step accumulation (chosen, exact-at-`ds`) vs the closed-form
  `asinh` slant integral. Per-step is simpler and the segment tessellates anyway; confirm the `ds` error
  is sub-pixel.
  - **per-step** — the segment tessellates anyway, so the per-step `√(1+g²)·du` sum is exact-at-`ds`
    and sub-pixel (slopes are tiny, the dash re-anchors at the player each frame); the `asinh` closed
    form stays in reserve (Tiger, 2026-06-10).
- **Unify with `CurvatureRamp`?** Should `slope_rate` and a future `curvature_rate` share one "ramp a
  rate" abstraction in `TrackSegment`/`integrate_track`, or stay separate twins? Forward-pointer, not a
  blocker.
  - **stay separate** — no shared abstraction. `CurvatureRamp` (Fresnel/Euler-spiral) stays out of
    scope; don't couple this fully closed-form, line-by-line-traceable RFC to a future black-box
    (Tiger, 2026-06-10).

---

## Constraints

- **`evolves: hills` (HARD).** SlopeRamp extends hills' `slope` field, `integrate_track` `y`/`surface_length`
  accumulators, and the importer's per-edge slope — it cannot start until hills is `approved`.
- **`lerp`-exactness governs tessellation.** A ramped (quadratic-`y`) segment MUST tessellate; never emit
  a single merged sample for `slope_rate ≠ 0` (it would chord-cut the curve — the inverse of hills ST1's
  rule).
- **Preserve the telescoping invariant.** Any importer smoothing must keep `Σ slope_i·L_i = e_last − e_first`
  (hills ST4) — smoothing redistributes, never re-totals.
- **Closed-form only.** The vertical integral is a quadratic; do **not** import a Fresnel/special-function
  dependency (that's CurvatureRamp's problem, not this one).
- **Real 3-D, deterministic, `forward.y = 0`** — inherited from hills; `cz ⊥ elevation` must still hold
  (no projection/depth/shader change). `feedback_build_order_real_curve.md` (constant before ramps),
  `feedback_test_provides_own_fixture.md` (own-fixture tests), `feedback_ascii_visualization.md`.
- **T5 comprehension questions probe understanding, not arithmetic.** This RFC is unusually math-dense
  (the quadratic `y` integral, the telescoping net-rise invariant, the `asinh` slant), but each
  phase-boundary T5 question (CLAUDE.md § "SDLC & RFC Lifecycle", T5 dual gate, gate 2) MUST be
  answerable by *tracing the code and reasoning about the concept* — e.g. "why does a `slope_rate ≠ 0`
  segment tessellate while a constant-slope `Straight` still merges?" — and MUST NOT require Tiger to
  perform complex mathematics on the spot (mental calculus, multi-step numeric derivation) to resolve.
  The math is carried by the RFC's derivations and the *objective* test gate (gate 1); the comprehension
  gate verifies Core Principle 2 (trace every line), not on-demand math.

---

## References

| Topic | File / URL |
|-------|-----------|
| **Foundations §3 `C(s)` — its RFC hook *names* the within-segment-ramp primitive + the closed-form-vs-numerical OQ this answers for the vertical axis** | `.claude/ENGINE_FOUNDATIONS.md` §3 (· §4 road-relative DOF) |
| **Prerequisite — the constant-slope hills this smooths** (`slope`, `integrate_track` `y`/`surface_length`, the importer, the `lerp`-exact-only-for-linear result, OQ#7 deferral) | `.claude/tasks/hills.md` |
| Horizontal twin — the *deferred* `CurvatureRamp` (Fresnel/Euler spiral); the hard half of "ramps" | `memory/reference_commonroad_euler_spiral.md`, `memory/reference_asam_opendrive.md` |
| Build order: constant (arcs/slope) first, ramps (clothoid/SlopeRamp) later | `memory/feedback_build_order_real_curve.md` |
| Real-route coarseness + slope distribution motivating the smooth (creases visible) | `packages/wasm-engine/tests/real_world_test.rs` |
| Own-fixture tests (no assertion against `MOCK_SEGMENTS`) · ASCII for spatial explanation | `memory/feedback_test_provides_own_fixture.md`, `memory/feedback_ascii_visualization.md` |
