# Task: Encoded Polyline → TrackSegment Import

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). RFC lifecycle FSM: CLAUDE.md § "SDLC & RFC Lifecycle". -->

## Summary

To drive a real-world road, the engine needs a way to ingest external geometry. This task
converts a Google encoded polyline (lat/lng point sequence) into the engine's `TrackSegment`
list by extracting `(length, curvature)` per segment. The key insight: `integrate_track`
re-integrates from `(length, κ)` alone, so the importer never needs to hand the engine absolute
positions — only curvature-vs-arc-length. Proven on a real ~12.1 km northern-Thailand highway
(the Highway-101 fixture, lat ~18.36); `round_trips_engine_track` asserts max reconstruction error
< 0.2 m at ds = 0.05 m on a synthetic two-arc track. (No current test measures end-to-end
reconstruction error on the real polyline.) Code lives in `src/polyline.rs`; public entry is
`Engine::from_polyline(encoded: &str)`.

---

## Decision

Per-edge import (Stage 4a): compute `κ_edge_i = (Δθ_i + Δθ_{i+1}) / (2 · L_i)` — one
`TrackSegment` per polyline edge. The half-and-half split telescopes so heading is conserved
exactly across any threshold. Run-merge (Stage 4b) is implemented but kept `#[cfg(test)]` — it
requires a tunable `kappa_straight_max` that depends on road class, so it stays out of the default
path until there is a concrete consumer. The pipeline runs in `f64` throughout and casts to `f32`
only at the `TrackSegment` boundary.

---

## The one insight that shapes everything

`integrate_track` (track.rs) **re-integrates** the whole centreline from
`TrackSegment { length, curvature }` alone — it starts at the origin with heading 0
and walks forward. So the importer never has to hand absolute world positions to the
engine. It only has to produce a sequence of **(length, curvature)** pairs.

This is a theorem, not a convenience — the **fundamental theorem of plane curves**:
a curve is fully determined by its curvature-vs-arc-length function `κ(s)`, *up to a
rigid motion* (rotation + translation).

```
   encoded polyline ──► (length, κ) per segment ──► integrate_track ──► road
   ▲ lat/lng on a sphere      ▲ all the importer produces      ▲ engine re-integrates
```

**What survives:** the road's *shape* — every bend, in order, at the right radius.
**What's discarded:** the absolute lat/lng **and the initial bearing**. Because the
engine forces `th0 = 0`, the rendered road always launches straight up +Z, not
"north." Shape-faithful, not orientation-faithful — correct for a driving demo.
**Lever** if orientation ever matters: seed the integrator's `th0` with the first
edge's bearing instead of `0`.

---

## The coordinate gift

Map the geographic frame onto the engine frame as:

```
   Z (engine forward)  ←→  North
   X (engine right)    ←→  East
```

The engine measures `θ` clockwise from `+Z` toward `+X`, viewed from above
(lib.rs coordinate convention). Under the mapping above that is **exactly compass
bearing**. So `heading θ ≡ geographic bearing`, with no conversion — and the sign
convention lines up for free:

> bearing increasing (N→E) = turning **right** = `κ > 0`, which is precisely what the
> engine's `θ(u) = θ0 + k·u` encodes.

---

## Pipeline

```
 Stage 0  decode      encoded string ───────────► [(lat,lng), …]        (242 pts)
 Stage 1  project     lat/lng ──equirectangular──► (x=East, z=North) m
          dedupe      drop coincident points (no zero-length edge)
 Stage 2  edges       per leg: θ = atan2(Δx,Δz),  L = hypot(Δx,Δz)
 Stage 3  curvature   per vertex: Δθ = wrap(θ_i − θ_{i-1});  κ from turn/length
 Stage 4a per-edge    one TrackSegment per edge  (faithful, threshold-free) ◄ default
 Stage 4b run-merge   group same-class edges into Straight/Arc runs (compact, lossy)
```

### Stage 0 — decode

Inverse of the [polyline algorithm](https://developers.google.com/maps/documentation/utilities/polylinealgorithm):
deltas (lat then lng), zig-zag signed, 5-bit groups + 63 → ASCII, `0x20` =
continuation, scale `1e-5°`. Note the input quantises to `1e-5° ≈ 1.1 m` — that is
the noise floor; anything finer is below it.

### Stage 1 — project (local ENU, equirectangular)

Lat/lng live on a sphere; the engine lives on a flat XZ plane in metres. **ENU** =
East-North-Up, a local tangent plane. **Equirectangular** = treat the local patch as
flat, scaling longitude by `cos(lat0)` because meridians converge away from the equator.

```
   x_east  = R · cos(lat0) · (lng − lng0)      R = 6_371_000 m,  angles in radians
   z_north = R · (lat − lat0)
```

Sanity at lat 18.36° (the Highway-101 fixture origin): `0.0001°` lat → ~11.1 m; longitude →
`× cos(18.36°) ≈ 10.6 m`. Sub-metre accurate over a few km — below the 1.1 m input floor.

> **Route B (alternative):** skip projection, get length + bearing straight from
> lat/lng with the **haversine** distance and great-circle **bearing** formulas. More
> accurate over long spans, no origin to pick, but loses the easy planar frame for
> validation. At road scale the two agree to well under a metre, so the planar route
> is the default.

The whole pipeline runs in `f64` (geodesy subtracts nearby large angles) and casts to
`f32` only at the `TrackSegment` boundary.

### Stage 2 — bearing + length

```
   θ_i = atan2(Δx, Δz)     // atan2(east, north) = bearing from north
   L_i = hypot(Δx, Δz)     // metres
```

Argument order is `atan2(Δx, Δz)`, not the usual `atan2(y, x)`. Check: due north
`(0,10)`→`0`; due east `(10,0)`→`π/2`.

### Stage 3 — turn angle → curvature

Curvature is a **vertex** quantity: a polyline goes straight along each edge and does
all its turning at the corners.

```
   Δθ_j = wrap_to_pi(θ_j − θ_{j-1})     // turn at vertex j, wrapped into (−π, π]
   wrap_to_pi(a) = atan2(sin a, cos a)  // 350°→10° reads +20°, not −340°
```

**Worked example** (east-right, north-up):

```
 north (+Z)
   ^
   |              C (10, 20)
   |             /
   |            /   edge BC: Δ=(10,10),  θ_BC = atan2(10,10) = +45°
   |           B (0, 10)
   |           |
   |           |    edge AB: Δ=(0,10),   θ_AB = atan2(0,10) = 0° (due north)
   |           A (0, 0)
   +---------------------------> east (+X)
```

- Turn at B: `Δθ_B = 45° − 0° = +45°` → positive → **right turn** → `κ > 0`.
  (Driving north, then steering toward east = turning right. ✓)
- Cross-product cross-check: `u=(0,10)`, `v=(10,10)`, `u×v = 0·10 − 10·10 = −100 < 0`;
  in east-right/north-up a negative cross is clockwise = right turn = `κ > 0`. Agrees
  with the `Δθ` sign. (Code uses `Δθ` directly; the cross product is only a mental check.)

### Stage 4a — one arc per edge (default, faithful)

Co-locate the vertex turns onto edges, half to each endpoint:

```
   κ_edge_i = (Δθ_i + Δθ_{i+1}) / (2 · L_i)
```

The half-and-half split **telescopes**: `Σ κ_edge_i · L_i = Σ Δθ_j` = total heading
change — heading is conserved exactly. Each edge → `Arc{κ}` (or `Straight` when
`|κ| < 1e-6`, matching `integrate_arc`'s own threshold). Threshold-free, so feeding the
result back through `integrate_track` reproduces the road shape.

> **Note:** Open Questions proposes a coarser **R > 1000 m** (`|κ| < 1e-3`) straight threshold so
> gentle near-straight edges become real `Straight`s and merge to one quad in `merge-straight-quads.md`.
> That trade is lossy (it drops sub-threshold heading) — see the caveat there.

### Stage 4b — run-merge (compact, lossy)

Group consecutive edges of the same class — straight / left-arc / right-arc — into one
segment. Run length = Σ edge lengths; run curvature = total-turn / total-length (which
conserves heading for **any** threshold). `kappa_straight_max` (the |κ| below which an
edge is "straight") must be tuned to the road class — a gentle highway needs a small
value, a kart track a large one. The faithful per-edge form needs no such knob, which
is why run-merge is the optional readability pass (test-gated, not the default import).

---

## Proof — the verification polyline

242 GPS points, 241 edges, total ~12 125 m.
Clean (no truncation): all 484 varints decode without error.

`cargo test`:

```
242 GPS points → 241 faithful segments, total ~12125 m
run-merged at R > 500 m = straight: 85 segments
length conserved by merge (orig == merged to within 0.1 m)
```

Bounding box: lat [18.3589, 18.3783], lng [100.3356, 100.4269].

### Reconstruction drift scales with sample spacing

> **Superseded — not reproduced by current tests.** The figures in this subsection (the
> 19 m / 0.15% / max-23 m endpoint drift and the `5 → 2 → 0.5 m` ds-error table below) are
> from the original analysis of a now-deleted polyline fixture. No current test measures
> end-to-end reconstruction error on a real polyline, and the ds-table describes a 145 m
> synthetic track that no longer exists (the current `round_trips_engine_track` is a 60 m
> two-arc track run only at ds = 0.05 m, asserting max error < 0.2 m). The single number the
> suite produces today is the < 0.2 m bound from that test. Kept as historical record; do not
> cite these figures as live measurements.

Integrating Stage 4a and comparing to the original GPS vertices: **endpoint 19 m over
12.6 km (0.15%)**, max 23 m. This is *not* a bug — it is **discretization error that
scales with input sample spacing**: the round-trip table below shrinks it
`1.03 m → 0.17 m → 0.011 m` as ds tightens `5 → 2 → 0.5 m`, and at the original trace's ~200 m
edge spacing ~19 m is exactly what to expect. (An arc-length integration correction
moved it < 1 m, ruling out chord-vs-arclength as the cause — it is the sampling density.)
Finer input, or a resampling front-end, shrinks it.

The reason the *real* polyline can't do better here: a ~200 m-spaced trace is a coarse
sample of a smooth road, so its straight-chord vertices don't lie on any single smooth
curve. To isolate pipeline **correctness** from that coarseness, the round-trip test
uses a *known* smooth track sampled densely:

| sampling ds | net heading | total length | κ recovered | max reconstruction err |
|-------------|-------------|--------------|-------------|------------------------|
| 0.5 m       | −0.90000 (exact) | 144.997 / 145.0 | 0.0500 / −0.0800 | **0.011 m** |
| 2.0 m       | −0.90000 (exact) | 144.956 | 0.0500 / −0.0801 | 0.17 m |
| 5.0 m       | −0.90000 (exact) | 144.722 | 0.0501 / −0.0805 | 1.03 m |

At dense sampling the pipeline recovers the known `(length, κ)` to **11 mm** and exact
sign — the thing that catches a flipped sign a hand-derived test would miss.

---

## Validation strategy (test inventory)

`packages/wasm-engine/src/polyline.rs` `#[cfg(test)]`:

| Test | Proves |
|------|--------|
| `decodes_polyline_algorithm_example` | Google's published example → exactly 3 pts, lat/lng correct (decoder sanity) |
| `decodes_known_highway_101_points` | decode → 242 pts, first/last lat/lng correct |
| `bearing_is_compass_from_north` | N/E/S/W legs → `0, π/2, π, −π/2` |
| `curvature_recovers_circle_radius` | synthetic circle → `κ ≈ +1/R` |
| `round_trips_engine_track` | **known arcs → engine integrator → recover (L, κ) + reconstruct < 0.2 m**; exercises the engine's exact sign/atan2/unit conventions |
| `run_merge_groups_same_class_and_conserves_heading` | S+S+Arc+S → 3 runs; total turn `Σ κ·L` conserved |
| `imports_real_highway_101_polyline` | 242 pts → 241 finite driveable segments, ~12125 m; run-merge conserves length & cuts count |

The round-trip routes through the engine's own `centerline_xz` /`integrate_arc_f64`
via the test-only `crate::centerline_xz` helper (lib.rs), so a convention drift in the
engine *or* the importer fails the test.

---

## Code map

| Thing | Location |
|-------|----------|
| Whole pipeline (decode→project→edges→curvature→segments) | `src/polyline.rs` |
| Public entry | `polyline::encoded_to_segments(&str) -> Vec<TrackSegment>` |
| Engine integration | `Engine::from_polyline(encoded: &str)` (lib.rs) → TS: `Engine.from_polyline(string)` |
| Round-trip bridge (test-only) | `crate::centerline_xz(&[TrackSegment], ds)` (lib.rs, `#[cfg(test)]`) |
| Exposed for the importer | `TrackSegment`, `SegmentKind` are now `pub` |

---

## Robustness / edge cases

- **Dedupe** coincident points first (done) — else `atan2(0,0)` / divide-by-zero.
- **Simplify / resample** before Stage 3 *(future)* — the 1.1 m quantisation makes
  short edges produce noisy κ; Douglas–Peucker or uniform resampling conditions it.
- **Clamp κ** to a min radius *(future)* — a near-U-turn vertex (`|Δθ|→π`) shouldn't
  emit an un-driveable spike.
- **Endpoints** have one edge → turn 0 → treated as straight (done).
- **Out of scope:** elevation/grade (road is `y=0`), antimeridian/pole wrap
  (equirectangular breaks — irrelevant for a local road).

---

## Open Questions

- **Resampling / denoising** — at ~200 m GPS spacing, per-edge κ is noisy. Douglas–Peucker or
  uniform resampling before Stage 3 would condition it. What's the right threshold, and does it
  belong inside `encoded_to_segments` or as a separate preprocessing step?
- **Run-merge in production** — `stage_4b_run_merge` is `#[cfg(test)]`. The right
  `kappa_straight_max` varies by road class (highway vs kart track). Should the public API expose
  both faithful + compact variants, or always faithful with a separate simplify pass?
- **Classify `Straight` at R > 1000 m (`|κ| < 1e-3`) for the merge.** `merge-straight-quads.md`
  collapses a straight to a single quad — but only for *exact* `SegmentKind::Straight`; a tiny-κ `Arc`
  from this importer never merges. Per that task's Q1 (the decoder owns this, by SRP), consider raising
  the per-edge straight threshold from the numeric-zero `1e-6` to **R > 1000 m**: across the 48 m view a
  R = 1000 m bend turns only `κ·48 ≈ 0.048 rad ≈ 2.7°` — sub-perceptible — so a gentle highway's
  near-straight edges become real `Straight`s and each collapse to one quad. **Caveat — lossy:** per-edge
  zeroing drops `κ·L` of heading (up to ~0.2 rad on a 200 m edge at the threshold), breaking Stage 4a's
  exact heading conservation. If that drift matters, apply the threshold via Stage 4b run-merge (run
  `κ = total-turn / total-length` conserves heading at *any* threshold) instead of per-edge zeroing.
  This is the concrete value for the `kappa_straight_max` question above: R > 1000 m ⟺ `kappa_straight_max = 1e-3`.
- **Curvature spike clamping** — a near-U-turn vertex (`|Δθ| → π`) emits an un-driveable κ spike.
  What minimum radius should be enforced, and should violations warn or silently clamp?
- **Initial bearing** — the integrator forces `th0 = 0`, so the rendered road always launches
  straight up +Z regardless of real-world orientation. If a map overlay or compass is ever added,
  seed `th0` with the first edge's compass bearing instead.

---

## Roadmap fit & next steps

This pipeline's natural output is `Straight + Arc` runs — exactly the *current*
two-variant `SegmentKind`, i.e. the "arcs first" stage of the build order. Nothing here
forces the enum to grow.

1. **Resampling / Douglas–Peucker** front-end to denoise per-edge κ on jagged input.
2. **Wire run-merge into production** (currently `#[cfg(test)]`) behind a chosen
   `kappa_straight_max`, or expose both faithful + compact imports.
3. **Clothoid fit** between arc runs for smooth κ transitions → the future
   `CurvatureRamp`/`SegmentKind::CurvatureRamp` variant (port
   `reference_commonroad_euler_spiral.md`). Build-order rule: arcs are proven first;
   clothoids only when smooth transitions are actually needed.
4. **Per-segment `half_width`** from road class if the importer ever carries width.
