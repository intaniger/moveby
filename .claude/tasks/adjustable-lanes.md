# Task: Adjustable Lanes — per-segment lane count + smooth lane-taper (lane spans + dashed dividers)

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). -->

## Summary

> Make the road's **lane count vary along the track**, authored as **lane spans** (distance ranges,
> the lateral sibling of `fields`), with **smooth C¹ tapers** where the count changes — a lane is
> *added or dropped* over a controlled distance, never a hard step. This is the **lateral/width twin
> of hills (`slope`) + slope-ramp (`slope_rate`)**: width becomes a **per-sample DOF**
> (`TrackPoint.half_width`) instead of the global `TRACK_HALF_WIDTH` constant, the taper is a
> **smoothstep ramp tessellated in the data** (Foundations §5 — merge/tessellate in the producer,
> never the renderer), and the painted markings gain a **dashed divider at every interior lane
> boundary** (today's lone centre stripe is the `laneCount = 2` case). Lane width is held constant at
> `LANE_WIDTH = 4.0`, so a road with no lane spans is a uniform 2-lane / 8 m road that **renders
> identically to today** — geometry **byte-identical through the width phases** (P1–P2, stride
> unchanged), then **position-identical** once P3 changes the vertex layout (stride 5→6); markings
> **numerically identical** (the divider shader changes mechanism from a centre-relative NDC offset to
> a perspective-correct world-lateral coordinate, proven by a FACT-style gate, not a byte diff).

---

## Context

> **This RFC was authored 2026-06-15 against a uniform-width design and was substantially
> re-architected 2026-06-21** (Tiger): per-segment lane count + smooth taper, replacing the original
> single global `laneCount`. The code sites below are verified against the **current tree** (the
> `engineconfig-decoder` serde→js-sys migration `529e462`, the `roadside-field` module decomposition
> `190bfce`, and depth-test `da340ad` have all landed since the original authoring).

Road width is a single global constant and there is exactly **one** painted marking — a dashed
stripe down the road centre.

**Width — one constant, one chokepoint.** Every road-geometry corner flows through
`TrackPoint::lateral_point(sign, magnitude)` (`track.rs:95`), with `edge(sign)` (`track.rs:105`)
being the `magnitude = TRACK_HALF_WIDTH` case:

```rust
// track.rs:16
/// Half road width (meters). Placeholder — will become a per-segment field.
pub const TRACK_HALF_WIDTH: f32 = 4.0;   // HEAD value (Tiger's working tree carries an uncommitted 3.0 dev-toggle)

// track.rs:105
pub fn edge(&self, sign: f32) -> Vec3 { self.lateral_point(sign, TRACK_HALF_WIDTH) }
```

`edge()` has **three caller groups** today (all read the one constant):
- the road quad corners in `emit_into` (`engine.rs:397-400` — `bottom.edge(±1)`, `top.edge(±1)`);
- the **horizon backstop** `horizon_ndc_y` (`engine.rs:299` — `p.edge(±1)`, added by roadside-field F3);
- the **field apron** inner edge (`geometry.rs:144` — `bottom.edge(sign)`, `top.edge(sign)`), whose
  outer corner extends `TRACK_HALF_WIDTH + λ` (`geometry.rs:162-163`, `:170-172`).

Plus the FACT-style field-UV tests read it (`tests/lib_test.rs:287,369,530,648`). So width has **one
producer** (the constant) and a handful of consumers — Foundations **§3** (`edge(s) = C(s) ±
right(s)·halfWidth`) and **§4** (the road-relative lateral DOF) are the cards this builds on.

**Markings — one centre stripe.** The road fragment shader (`shaders/road.frag.glsl`, raw-imported
by `passes/road.ts`) paints white where the fragment is within a fixed world-space band of the
centreline, using the per-vertex attribute `offset = ndc_x_vertex − ndc_x_centre` (the `emit_into`
`vert` closure, `engine.rs:438`) and `scale = CAMERA_DEPTH/cz`:

```glsl
// shaders/road.frag.glsl — the single centre stripe
float dashOn    = 1.0 - step(DASH_ON_LENGTH, mod(s, DASH_PERIOD)); // s = v_sScaled / v_scale
float halfWidth = 0.1 * v_scale;                                   // ~0.2 m world stripe
float inStripe  = 1.0 - smoothstep(0.75 * halfWidth, halfWidth, abs(v_offset));
gl_FragColor    = mix(gl_FragColor, vec4(1.0), dashOn * inStripe);
```

`offset` is **centre-relative** — `0` at the centreline by construction, which is why the single
stripe is exact. There is no notion of *where in the road's cross-section* a fragment sits, so there
is no way to place a stripe at a lane boundary. That cross-section coordinate is exactly what multiple
dividers need.

**The road shader is no longer uniform-free.** depth-test added `u_scaleNear`/`u_scaleFar` (the
depth-map bounds, `passes/road.ts:60-63`, fed from `Engine::depth_bounds()`), so a new
`u_*`/varying joins existing uniforms — **not "the first uniform"** (the original RFC's claim, now
stale; Foundations §7's "uniform-free" prose is likewise stale post-depth-test — flag it, fix at the
deferred Foundations reconcile, not here).

**Construction config.** serde is **gone** — the engine decodes the live JS config by hand
(`decode.rs`, the js-sys inverse of the removed serde derives; `engineconfig-decoder` `529e462`).
The config struct is `contract::EngineConfig`, decoded by `EngineConfig::decode` (`decode.rs:306`):

```rust
// contract.rs — EngineConfig { polyline, elevation, fields, scenery, text }
// decode.rs:306 — EngineConfig::decode reads each field via typed js-sys getters:
//   polyline: req_string · elevation: opt_string · fields: decode_each(opt_array, FieldSpan::decode)
//   scenery/text: opt_object → decode
```

There is no `laneSpans` field today. The decoder already has every helper a new optional array needs:
`opt_array` + `decode_each` (the `fields` path, `decode.rs:137,160,313`), `opt_u32`/`req_f32` for the
span scalars, and `int_in_range` for the bounded `laneCount` (`decode.rs:61`).

```
ASCII — the cross-section (looking down the road, +X = right):

   2 lanes (today / default)             3 lanes (a wider span)
   half_width = 4 m, LANE_WIDTH = 4 m    half_width = 6 m, LANE_WIDTH = 4 m

   edge        divider       edge        edge   div    div   edge
    │            ┊            │            │      ┊      ┊      │
    ▼            ▼            ▼            ▼      ▼      ▼      ▼
    ├────────────┼───────────┤            ├──────┼──────┼──────┤
   -4    lane0   0   lane1   +4          -6  l0 -2  l1  +2 l2 +6
                ↑                               ↑      ↑
           1 interior divider              2 interior dividers
        (== the current centre stripe)    (laneCount − 1 = 2)

   lateral L (metres from centreline) is the coordinate a divider lives at:
     boundaries at  L = −half_width + k·LANE_WIDTH,  k = 0 .. laneCount
     INTERIOR dividers are k = 1 .. laneCount−1  (k=0, k=laneCount are EDGES, not painted)

ASCII — along the road (a lane added, smooth taper):

   laneSpans: [{0, 400, 2}, {430, 900, 3}]      (taper auto-inserted s = 400..430)

   right edge ───────────────╮▁▁▁▁▁▁▁▁▁▁▁▁▁▁
                2 lanes      │ taper │   3 lanes
   left  edge  ▔▔▔▔▔▔▔▔▔▔▔▔▔▔╯▔▔▔▔▔▔▔▔▔▔▔▔▔▔
   half_width:  4 ─────────╮_╯───────── 6   (smoothstep, C¹ — no edge corners)
                           └ tessellated in the data (LANE_TAPER_M wide)
```

---

## Decision

Lane count varies along the track, authored as **lane spans** in the construction config and resolved
to a **per-sample half-width** with **smooth C¹ tapers**:

1. **Config** gains an optional `laneSpans: [{ start, end, laneCount }]` (mirrors `fields` — same
   `opt_array` + `decode_each` path in `decode.rs`). `laneCount ∈ [1, 8]` (Tiger 2026-06-21);
   absent / empty ⇒ the whole road is `LANE_WIDTH`-per-lane × 2 lanes = today.
2. **Width is a per-sample DOF.** Introduce `LANE_WIDTH: f32 = 4.0` (the held-constant lane width) and
   a per-`TrackPoint` field **`half_width`**, replacing the global `TRACK_HALF_WIDTH` constant.
   `edge(sign)` reads `self.half_width` — **no parameter threading** (the per-sample field carries the
   width to every corner site for free).
3. **The taper is smooth and data-side.** Where adjacent spans differ, `half_width` follows a
   **smoothstep** over `LANE_TAPER_M = 30 m` (Tiger 2026-06-21), **tessellated by the sample-table
   producer** (the `slope_rate`-on-a-straight mechanism, generalized) — never special-cased in the emit
   (Foundations §5). A **width-profile enum** (Constant | Ramped) mirrors `VerticalProfile`
   (`track.rs:142`).
4. **Markings: a dashed divider at every interior lane boundary.** The road fragment shader replaces
   the centre-relative `offset` attribute with a **perspective-correct world-lateral coordinate** and
   a **per-vertex `half_width` varying** (`v_half`), painting a divider at every interior boundary; the
   dash pattern and stripe width are unchanged. **Road stride 5 → 6** (the new `v_half` float).
5. **The default reproduces today.** No lane spans ⇒ uniform `half_width = LANE_WIDTH = 4.0`, no
   tapers ⇒ the default road **renders identically to today** — **geometry byte-identical through
   P1–P2** (stride 5 unchanged), then **position-identical** once P3 bumps the stride to 6 (the
   projected `ndc_x/y` are unchanged, only the buffer's attribute set differs); the lone surviving
   divider at `L = 0` is **numerically identical** to today's centre stripe.
6. **RoadForge studio** gains a lane-spans editor (a real, previewable control) — the lane half of the
   parked `roadforge-segments` RFC, now backed by engine support.

---

## Architecture / Design

### A. Width is a per-sample DOF, authored as lane spans

The `track.rs:15` placeholder comment anticipates a per-segment field; we realize it — width becomes a
**per-sample `half_width`** (the integrated quantity), **authored as lane spans** (distance ranges) and
**resolved into per-segment width** by splitting segments at span boundaries (§B). Spans are the
authoring unit because the polyline's segments are GPS edges, misaligned with lane regions; the
per-segment width is the *internal* resolved form. This is the **§4 pattern** (a DOF derived from the
parameterization) + the **`fields` pattern** for authoring (distance ranges resolved + validated at
construction):

```rust
// contract.rs — the new config member + its span struct (mirrors FieldSpan)
struct LaneSpan { start: f32, end: f32, lane_count: u32 }
struct EngineConfig { polyline, elevation, fields, lane_spans: Vec<LaneSpan>, scenery, text }

// track.rs — the resolver SPLITS segments at span/taper boundaries + assigns per-segment width
// (constant, or a taper ramp); integrate_track carries it to each sample (the slope→center.y twin)
struct TrackSegment { length, kind, slope, slope_rate, half_width: f32, half_width_rate: f32 }
struct TrackPoint   { arc_length, center, heading, curvature, surface_length, half_width: f32 }
pub fn edge(&self, sign: f32) -> Vec3 { self.lateral_point(sign, self.half_width) }
```

> **As built (the `(b'')` realization, 2026-06-21):** `half_width` lands on **`TrackPoint` only** —
> `TrackSegment` is **unchanged** (no `half_width`/`half_width_rate`, no `WidthProfile` enum). The split
> plants the boundary dots; a post-pass `assign_lane_widths` writes the **step + centered-`LANE_TAPER_M`
> smoothstep** profile per sample, and `lane_breakpoints` fine-grids each taper zone so the cubic edge
> tessellates. Observably identical to the per-segment sketch above, at far lower churn (0 `TrackSegment`
> test literal touched). `integrate_track` stays span-decoupled. Contract Appendix A reconciled to match.

A new **`resolve_and_validate_lanes(spans, segments, Σ seg.length)`** (the `resolve_and_validate_fields`
twin) runs **before `integrate_track`** — it is the *one* validator that rewrites the segment list, so
it cannot wait for the post-integration `track_length` the field/scenery/text validators use; but the
horizontal track length is `Σ seg.length` (the split is length-preserving), available up front. It
validates the spans (fail-loud, short stable codes per the WASM-seam rule: `L1` count ∉ [1,8] · `L2`
start/end out of order or out of `[0, Σ seg.length]` · `L3` spans overlap · `L4` two boundaries closer
than `LANE_TAPER_M`, so tapers would collide) and **splits the segment list at each span (and taper)
boundary** (the chosen mechanism — **(b) segment-split**, Tiger 2026-06-21), assigning each sub-segment a
single width state — so a boundary that falls mid-straight gets its own sample, which a merged straight
(one sample at its start) cannot otherwise place. `integrate_track` then carries the per-segment width to each
`TrackPoint.half_width` exactly as it carries `slope`→`center.y`, staying **decoupled from lane spans**
(it never sees a span). Per-`TrackSegment` width is an
*internal resolved form* (Tiger's per-segment instinct, fed by spans), **not** authored per-GPS-edge.

### B. The smooth taper — the lateral twin of slope-ramp (split sub-segments)

The resolver's split (§A) gives each sub-segment a single width state, so a taper is just a sub-segment
whose width **ramps** — `half_width(u)` smoothsteps `h0 → h1` over `LANE_TAPER_M`, a **C¹ edge** (no
corners). Because `edge(u) = center(u) + right(u)·half_width(u)` is **cubic** when `half_width`
smoothsteps, a single quad can't render it — the taper sub-segment must be **tessellated in the data**,
exactly as `slope_rate ≠ 0` forces `steps = ⌈length/ds⌉` even on a straight (`track.rs:247`). A
per-segment **`WidthProfile`** mirrors `VerticalProfile` (`track.rs:142`), chosen by the same
`is_ramped`-style test:

```rust
enum WidthProfile {                  // the lateral twin of VerticalProfile (per split sub-segment)
    Constant { half_width: f32 },    // a span interior — keeps the merge (a straight stays 1 quad)
    Ramped   { h0, h1, … },          // a taper sub-segment — smoothstep half_width, tessellated 1 sample/ds
}
```

**Constant-width sub-segments keep the merge** (a straight in a single span stays one quad); **taper
sub-segments tessellate** via the *existing* ramp machinery. **The split is needed from P1, not just
here:** even a *hard* step at a span boundary mid-straight has no sample to step at until the resolver
splits the segment there — so boundary insertion lands in **P1** (hard steps), and **P2** only flips the
inserted taper sub-segments from `Constant` to `Ramped` (no new sampling plumbing).

This is the **hills → slope-ramp arc applied to width**: hills shipped per-segment `slope` with hard
creases, then slope-ramp added `slope_rate` to smooth them (Tiger saw the creases on the deployed
route). Here we take the smooth taper directly (Tiger 2026-06-21), so the data-side tessellation +
profile enum land in this RFC, not a follow-up.

### C. The divider shader — per-vertex half-width + perspective-correct lateral (a gated spike)

To paint dividers at `L = −half_width + k·LANE_WIDTH`, the fragment shader needs (1) each fragment's
**world-lateral coordinate `L`** and (2) the **local `half_width`** (it varies along the track, so it
is a per-vertex **varying**, not a uniform):

**Primary — emit `lateralScaled = L·scale`, recover `lat = v_lateralScaled / v_scale`.** Each road
corner's true lateral is `L = sign · half_width`. This mirrors the **dash's proven `sScaled` recovery**
(`s = v_sScaled / v_scale`, exact because `L·scale ∝ L/cz` and `scale ∝ 1/cz` are both screen-affine,
so their ratio is perspective-correct — Foundations §2). `v_half = half_width` is a second new varying
(interpolated; near the taper it tracks the cubic edge).

> ⚠ **This textually resembles a rejected form — and must be proven, not asserted.**
> [[feedback-dash-stripe-projection]] / [[feedback-quad-diagonal-artifact]] reject
> `v_pos = sign(worldX)·scale` for the stripe. **The distinction is the divide:** the rejected form
> was used **un-divided** (`abs(v_pos) < thresh`), so its linear screen interpolation of `±scale` bent
> the isoline into a `<`/`>` kink. The primary mechanism here **divides by `v_scale`**, which *is* the
> perspective-correct recovery (identical in form to the dash `s`-recovery that already ships) — so it
> should escape the scar, **but the Self-Review Policy requires reproducing it numerically.** Hence
> Phase 3 is a **spike with a FACT-style gate**, not a settled claim.

**Fallback (if the primary kinks) — keep the proven `offset` NDC attribute, recover
`lat ≈ offset / v_scale`** (camera-space lateral = `L · (road_right · cam_right)`, foreshortened by
the road-vs-camera cosine; exact on a straight, sub-pixel-off on curves). The Phase-3 gate decides
primary-vs-fallback empirically.

The divider test (branchless, GLSL ES 1.00):

```glsl
// new per-vertex varying: v_half (the local half_width). LANE_WIDTH is a GLSL const mirroring Rust.
const float LANE_WIDTH = 4.0;
float lat      = v_lateralScaled / v_scale;            // (or offset/scale fallback)
float m        = mod(lat + v_half, LANE_WIDTH);        // 0 at any boundary (incl. edges)
float dist     = min(m, LANE_WIDTH - m);               // world metres to nearest boundary
float onDiv    = 1.0 - smoothstep(0.75 * (0.1 * v_scale), 0.1 * v_scale, dist * v_scale); // same band/AA as today
float interior = step(0.1, v_half - abs(lat));         // kill the two road EDGES (k=0, k=laneCount)
gl_FragColor   = mix(gl_FragColor, vec4(1.0), dashOn * onDiv * interior);
```

For the default (`half_width ≡ 4`): boundaries at `L = −4, 0, +4`; `interior` kills `±4`; only `L = 0`
survives — **the current centre stripe**, same dash, same width. **Through a taper** `v_half`
interpolates, so dividers migrate and a new one **enters at the edge** as `half_width` grows past a
`LANE_WIDTH` multiple (the edge-anchored `mod`) — a **gated visual** (P3 OQ: edge- vs centre-anchored
grid), reproduced, not asserted clean. The duplicated `LANE_WIDTH` (Rust const + GLSL const) follows
the existing DASH-const duplication idiom; flag it at review.

### D. The field apron tapers automatically

`emit_field_trapezoid` (`geometry.rs`) re-emits the road edge for its inner corner
(`bottom.edge(sign)`) and `bottom.lateral_point(sign, TRACK_HALF_WIDTH + λ)` for its outer. With a
per-sample `half_width`, the inner edge follows for free (`edge()` reads `self.half_width`); the outer
and the `inner_lat`/`outer_lat` UV math swap the constant for `self.half_width` (`geometry.rs:162-172`).
So the grass butts the real road edge through a taper with **no road/field gap** — a correctness
requirement, a one-symbol swap at each site.

---

## Implementation Plan

### Phase 1 — Per-sample width + lane spans + resolver (geometry + config) · `sample-table` `consts` `projection` `caller`

1. Add `LANE_WIDTH: f32 = 4.0` (`consts.rs`); add `half_width: f32` to `TrackPoint` **and**
   `TrackSegment` (`track.rs`; `half_width_rate` is P2); `edge(sign)` reads `self.half_width`; remove
   `TRACK_HALF_WIDTH` (chase all consumers: `engine.rs:299/391-400`, `geometry.rs:15/162-172`,
   `tests/lib_test.rs:287,369,530,648`).
2. Add `LaneSpan` to `contract.rs` + `lane_spans` to `EngineConfig`; `LaneSpan::decode` +
   `EngineConfig::decode` wiring in `decode.rs` (the `fields` `opt_array`/`decode_each` twin).
3. `resolve_and_validate_lanes(spans, segments, Σ seg.length)` in `from_parts`, **run before
   `integrate_track`** (the one validator that rewrites the segment list, so it uses the up-front
   horizontal length `Σ seg.length`, not the post-integration `track_length` the field/scenery
   validators use). Fail-loud `L1`–`L4` short stable codes; **splits** segments at each span boundary +
   assigns each sub-segment a constant `half_width`.
4. `integrate_track` carries each (split) segment's `half_width` to `TrackPoint.half_width`. **Hard
   boundaries this phase** (a step at each span edge — the split gave the boundary its own sample; the
   taper is P2). Default (no spans) ⇒ one width state, no split ⇒ `half_width ≡ LANE_WIDTH`,
   byte-identical (stride still 5).
5. **Test gate (objective):** `cargo test` — (a) **regression:** default emits geometry
   **byte-identical** to the old `TRACK_HALF_WIDTH = 4.0` (snapshot the pre-change corners);
   (b) **new (the representability check):** a 2-then-3-lane span whose boundary falls **mid-straight**
   still yields a boundary sample (the split), `half_width 4 → 6`, edge corners at `±6` in the 3-lane
   zone; (c) `laneCount = 0` / `9` / overlapping spans rejected (`L1`–`L4`).
   Markings unchanged this phase (single centre stripe — visually wrong on multi-span until P3; the
   expected intermediate, like hills' creases before slope-ramp).
6. **Comprehension gate:** one unpredictable ≤3-line question — e.g. *why `half_width` lives on
   `TrackPoint` and not as an `edge()` parameter, traced through one corner site*.

### Phase 2 — The smooth taper (data-side tessellation) · `sample-table` `consts`

1. Add `LANE_TAPER_M = 30.0` (`consts.rs`, Tiger 2026-06-21) + `half_width_rate` to `TrackSegment`; a
   `WidthProfile` enum (Constant | Ramped, the `VerticalProfile` twin). The resolver turns each
   boundary's split into a **taper sub-segment** (`Ramped`, smoothstep `h0→h1` over `LANE_TAPER_M`)
   instead of a hard step.
2. The `Ramped` arm tessellates via the **existing `is_ramped` machinery** (the taper sub-segment forces
   `steps = ⌈length/ds⌉`). The split already lands in P1, so this is the `Constant → Ramped` swap, not
   new sampling plumbing.
3. **Test gate (objective):** `cargo test` — (a) byte-identical default (no taper); (b) a taper is C¹
   (the edge-tangent jump across the boundary < ε, the slope-ramp smoothness-test analog); (c) a
   constant-width straight still emits **one** quad (the merge survives outside tapers); (d) a taper
   overlapping a straight tessellates (sample count > 1 there).
4. **Comprehension gate:** e.g. *which condition forces a straight in a taper zone to stop emitting one
   quad, and why the merge must still hold one span away*.

### Phase 3 — Lane dividers (shader spike, gated numerical proof) · `shader` `projection`

1. Bump road `FLOATS_PER_VERTEX 5 → 6` (`consts.rs`; the zero-copy `max_floats`/`max_draw_bytes` sizing
   derives from it — no hardcoded stride, C3). Emit `lateralScaled = sign · half_width · scale` and
   `v_half = half_width` in `emit_into` (`engine.rs:437`); add the attributes/varyings to
   `shaders/road.{vert,frag}.glsl` + `passes/road.ts`; rewrite the stripe test as the §C divider logic.
2. **FACT-style numerical gate (the spike's pass/fail):**
   - default: the `L = 0` divider lands at **exact screen centre** at every depth, **numerically
     equivalent** to today's centre stripe on a straight (sample the fragment-equivalent isoline in a
     `cargo test` against the emitted vertices — not a byte diff, the mechanism changed).
   - **No diagonal kink:** the `L = 0` isoline is straight across the near-left→far-right triangle seam
     ([[feedback-quad-diagonal-artifact]]) — reproduce it.
   - a 3-lane span: dividers at `L = ±2`, edges (`±6`) unpainted; **through a taper**, dividers migrate
     without a hard pop (the edge- vs centre-anchored grid OQ, decided by this gate).
3. **If the primary kinks → fall back** to the `offset` NDC attribute + `offset/scale` recovery (§C),
   re-run the gate, accept the documented curve-foreshortening.
4. **Comprehension gate:** e.g. *why dividing `lateralScaled` by `v_scale` escapes the `sign*scale` scar
   the un-divided form hit*.

### Phase 4 — RoadForge studio lane-spans editor · `apps/studio`

1. A lane-spans control (distance ranges + `laneCount`), undo-tracked in `store.ts`; thread `lane_spans`
   through `lib/adapter.ts` (`EngineConfig` type + `roadProjectToEngineConfig`, the `fields` precedent)
   into the live Preview; export/import round-trip (`lib/project.ts`); the `L1`–`L4` error translations
   (`lib/errors.ts`); a **Timeline lane-count marker** (`Timeline.tsx` `LanesTrack`, the `ObjectsTrack`
   twin — one block per span labelled with its lane count, click-to-select; arc-length not covered by a span
   reads as the 2-lane default). Absorbs the lane half of the parked `roadforge-segments` RFC.
2. **Test gate (objective):** `bun test` / `tsc` — adapter threads `lane_spans`; round-trip
   (`RoadProject` ↔ config) preserves spans; an invalid span surfaces the engine's `L*` code.
3. **Test gate (visual — Tiger's eyes):** a multi-span road previews with correct widths, smooth tapers,
   and per-lane dividers (can't be automated; deferred to review like the other studio phases).

---

## Requirements

### Functional

- [ ] `new Engine({ polyline, laneSpans })` builds a road whose width follows the spans, with
      `laneCount − 1` interior dashed dividers per span and a smooth taper at each boundary.
- [ ] `laneSpans` omitted ⇒ uniform 2-lane / 8 m road + single centre stripe, unchanged.
- [ ] `laneCount ∉ [1, 8]`, out-of-order / overlapping spans, or colliding tapers ⇒ a clear `JsError`
      (`L1`–`L4`) at construction.
- [ ] Dividers are dashed with the existing pattern; the two road **edges** are **not** painted.
- [ ] The grass field butts the road edge through a taper (no gap).

### Non-functional

- [ ] Geometry stays a pure deterministic fn of `(track, laneSpans)` (Principle §13).
- [ ] The taper is **tessellated in the data**, not the renderer (Foundations §5, [[feedback-merge-in-data-not-renderer]]).
- [ ] Road vertex stride derives from `FLOATS_PER_VERTEX` (now 6, no hardcode — C3); shader stays
      GLSL ES 1.00 + branchless (§7).
- [ ] Width/taper math behind the pure-fn seam (`edge`, `resolve_and_validate_lanes`, the resolver),
      testable by `cargo test` (Principle §1).

---

## Non-goals

- **Per-`TrackSegment` lane fields as the AUTHORING unit** — lanes are authored as **spans**; the
  resolver *does* assign per-segment width internally (the split, §A/§B), but the user never edits
  GPS-edge segments directly.
- **Configurable lane width** — `LANE_WIDTH` is a held constant (Tiger's spec); not a config field.
- **Speed-scaled / per-boundary taper length** — `LANE_TAPER_M` is one const (real tapers scale with
  speed, MUTCD `L = W·S`; a per-boundary override is a follow-up, OQ).
- **Solid edge lines / rumble strips / coloured markings** — only interior dashed dividers; edges stay
  unpainted asphalt.
- **A steerable vehicle / lateral DOF / lane-keeping** — the camera stays on the centreline
  (`lateral = 0`); this RFC is geometry + markings only (Foundations §4 forward-points the DOF;
  `camera-turn-in` C9 reads `half_width` for its corridor clamp if it lands after this).
- **`drawElements` / index buffer** — none needed (Foundations §5/§8 stay dormant).

---

## Open Questions

- **Divider grid anchor (spike-decided — NOT a T3 blocker).** The edge-anchored `mod(lat + v_half,
  LANE_WIDTH)` makes a new divider **enter at the edge** through a widening taper; a centre-anchored grid
  migrates more symmetrically but may not align edges to boundaries. **Resolved empirically by the P3
  FACT spike** (like its primary-vs-fallback choice), not pre-T3. *(Visual, gated.)*

> **No plan-blocking OQ remains — the RFC is T3-ready.** The lead OQ (the span→segment hook) is
> **decided: (b) segment-split** (Tiger 2026-06-21, Architecture §A/§B) — the resolver splits segments at
> span/taper boundaries, taper sub-segments ride the **existing `is_ramped` tessellation**,
> `integrate_track` stays span-decoupled (width becomes the twin of hills' `slope_rate`; verified
> studio-invisible — internal `TrackSegment` fields, no contract change). The only remaining item (the
> divider grid anchor) resolves inside the P3 spike by design. So plan-blocking **`OQ = ∅`** — awaiting
> Tiger's explicit **`approve`** → `accepted` (T3) → `begin` (T4).

*(Resolved 2026-06-21: span→segment hook = **(b) segment-split** · `LANE_TAPER_M = 30 m` · the original
uniform-width OQs — `laneCount` lever vs `roadWidth` float, the cap (1–8), studio exposure (now P4) — all
settled by the re-architecture.)*

## Constraints

- The lane-position attribute MUST be proven kink-free before shipping —
  [[feedback-quad-diagonal-artifact]] / [[feedback-dash-stripe-projection]] (the primary mechanism
  resembles their rejected form; the divide is the distinction, a **hypothesis until reproduced**).
- Fail loud on a bad lane span across the WASM→JS seam — short STABLE codes (`L1`–`L4`), no `format!`
  prose in the `.wasm`, the JS binding translates (Principle §7, Foundations §6,
  [[feedback-wasm-seam-error-codes]]).
- New fragment-shader logic stays `step()`/`mod()`/`smoothstep()`/`mix()` arithmetic — no `if`/`else`
  (Foundations §7, [[feedback-shader-branching]]).
- The new shader `v_half` / `u_*` declared GLSL ES 1.00; the road shader already carries depth-test's
  `u_scaleNear`/`u_scaleFar` (it is **not** uniform-free — Foundations §7's "uniform-free" prose is
  stale post-depth-test; flag it, fix at the Foundations reconcile, not here).
- Road stride 5 → 6: bump `FLOATS_PER_VERTEX`, never hardcode 20/24 bytes (C3).
- Build on the **landed** trees of depth-test (`da340ad`), roadside-field (`190bfce`), and
  engineconfig-decoder (`529e462`); the `contract.rs`/`decode.rs` `lane_spans` add is **additive** (the
  scenery-rotation `rotationDeg` precedent on the same decoder) — soft-reconcile only if
  engineconfig-decoder's T8 restructures `decode.rs`.

---

## Sub-tasks

Key code sites (verified against the current tree):

| Site | File | Change |
|------|------|--------|
| `TRACK_HALF_WIDTH` → `LANE_WIDTH` | `track.rs:16` → `consts.rs` | remove const; add `LANE_WIDTH = 4.0` (+ `LANE_TAPER_M`, P2) |
| `half_width` field | `track.rs` `TrackPoint` | new per-sample field; `edge(sign)` reads `self.half_width` |
| per-segment width + `WidthProfile` | `track.rs` (`TrackSegment` fields + `VerticalProfile` twin) + `integrate_track` | `half_width`/`half_width_rate`; `WidthProfile` Constant\|Ramped per split sub-segment; `Ramped` reuses `is_ramped` tessellation (P2) |
| `LaneSpan` + config member | `contract.rs` `EngineConfig` | new struct + `lane_spans: Vec<LaneSpan>` |
| span decode | `decode.rs` (`fields` twin) | `LaneSpan::decode` + `EngineConfig::decode` wiring (`opt_array`/`decode_each`) |
| resolve + split + validate | `engine.rs` `from_parts` | `resolve_and_validate_lanes` → `L1`–`L4`; **splits segments** at span/taper boundaries + assigns per-segment width |
| road quad corners | `engine.rs:397-400` `emit_into` | corners follow `half_width`; emit `lateralScaled` + `v_half` (P3) |
| horizon backstop | `engine.rs:299` `horizon_ndc_y` | `p.edge(±1)` now reads per-sample `half_width` (free) |
| field apron | `geometry.rs:144,162-172` | inner edge free via `edge()`; outer + UV swap `TRACK_HALF_WIDTH`→`half_width` |
| field-UV tests | `tests/lib_test.rs:287,369,530,648` | read `LANE_WIDTH`/`half_width`, not the removed const |
| stripe → divider logic | `shaders/road.{vert,frag}.glsl` + `passes/road.ts` | §C; `v_half` varying, stride 5→6 (P3) |
| studio lane-spans editor + Timeline marker | `apps/studio` `store.ts`/`adapter.ts`/`project.ts`/`errors.ts` + `LanesPanel` + `Timeline.tsx` (`LanesTrack`) | P4 (absorbs `roadforge-segments` lane half) |

---

## References

| Topic | File / URL |
|-------|-----------|
| `edge(s) = C(s) ± right·halfWidth` (the lateral formula) | `.claude/ENGINE_FOUNDATIONS.md` §3 |
| road-relative lateral DOF | `.claude/ENGINE_FOUNDATIONS.md` §4 |
| merge/tessellate in the data producer, not the renderer | `.claude/ENGINE_FOUNDATIONS.md` §5, [[feedback-merge-in-data-not-renderer]] |
| GLSL ES 1.00 + branchless shader (uniform-free prose stale post-depth-test) | `.claude/ENGINE_FOUNDATIONS.md` §7 |
| perspective-correct varying recovery (`s = sScaled/scale`) | `.claude/ENGINE_FOUNDATIONS.md` §2 |
| stripe-position varying must be kink-free | [[feedback-dash-stripe-projection]], [[feedback-quad-diagonal-artifact]] |
| the slope/slope-ramp twin this mirrors (`VerticalProfile`, data-side tessellation, C¹) | `packages/wasm-engine/src/track.rs:142` (`VerticalProfile`), `.claude/tasks/slope-ramp.md` |
| width constant + `edge()` + per-sample `half_width` | `packages/wasm-engine/src/track.rs:16,95,105` |
| road emit / stripe attribute (stride 5) | `packages/wasm-engine/src/engine.rs:353-449` (`emit_into`), `packages/engine-binding/src/shaders/road.frag.glsl`, `passes/road.ts` |
| field apron (re-emits the road edge) | `packages/wasm-engine/src/geometry.rs:135-192` (`emit_field_trapezoid`) |
| construction config + hand-rolled decoder | `packages/wasm-engine/src/contract.rs` (`EngineConfig`), `decode.rs:306` (`EngineConfig::decode`) |
| studio adapter (`RoadProject → EngineConfig`) | `apps/studio/lib/adapter.ts` |
