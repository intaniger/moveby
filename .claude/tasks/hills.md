# Task: Hills — Real-3D Elevation on the Road

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). RFC lifecycle FSM: CLAUDE.md § "SDLC & RFC Lifecycle". -->

## Summary

The road is flat: `TrackPoint.center.y ≡ 0` everywhere. This task gives it elevation. Unlike
Jake Gordon's pseudo-3D (which fakes hills with a screen-space *y-shift*, the vertical twin of his
screen-shift curves), this engine already projects **real 3-D** points — `camera.rs` computes
`cy = ray·up` and `ndc_y = scale·cy` — so a non-zero `center.y` *already* projects correctly. Hills
therefore reduce to a data-model change: add a per-segment **slope** `g` (the vertical analog of
curvature `κ`), integrate `y` alongside `x,z,θ`, and let the camera ride at `road_y + CAMERA_HEIGHT`.
Real-world elevation enters through a **separate optional encoded channel** parallel to the lat/lng
polyline (`from_polyline(encoded, encodedElevation?)`), mirroring how Google's Elevation API is
shaped (polyline in → elevation array out). The key tradeoff accepted: constant-slope segments give
piecewise-linear hills with a crease at each segment boundary (smooth crest curves — the vertical
clothoid — are deferred, exactly as `CurvatureRamp` is deferred for horizontal curves).

The load-bearing result: hills rebase onto the **depth-tested** engine (`depth-test.md`, the
prerequisite), where occlusion is per-pixel nearest-wins — so elevation needs **no draw-order reasoning
at all**. Because the camera's `forward.y = 0`, depth `cz = ray·forward` is **provably independent of
elevation** (§3) — so `a_scale = CAMERA_DEPTH/cz`, hence the `gl_Position.z` depth-test writes and the
behind-camera cull, is **byte-identical** flat-vs-hilly at the same `(x,z)`: hills move geometry only
vertically on screen (`ndc_y`) and perturb the depth buffer and the cull **not at all**. The
painter's-order machinery earlier drafts had to dance around — `FACT A`, `FACT B`, the
`cz`-monotonic-in-`s` hazard, the `planar_road_needs_no_depth_buffer` module — is **already deleted by
`depth-test` Phase 2** before hills starts, so this task simply consumes the simplified engine.

---

## Context

**Foundations.** This RFC builds on `ENGINE_FOUNDATIONS.md` **§3** (road geometry as `C(s)` — hills
extends the reference line's `y(s)` channel; the §3 RFC hook names hills as its template), **§2**
(perspective projection — `cy = ray.y`, `ndc_y = scale·cy`, the reason a non-zero `center.y` already
projects correctly), **§9** (depth — **as rewritten by `depth-test.md`**: the engine is now
**depth-tested** (per-pixel nearest-wins), so elevation needs no draw-order argument; §3 below shows
hills leave the depth field untouched), and **§4** (road-relative model — the camera inherits `y` by
reading `sample(s)`, never storing a world `y`); **§1** (every vertex is a world point) underlies the
"`center.y` is a real world coordinate, not a screen offset" stance.

**Prerequisite — `depth-test.md` (prio 0, in-flight).** It converts occlusion to a depth buffer and
**deletes** the painter's machinery (`FACT A/B`, the `planar_road_needs_no_depth_buffer` module, the
far→near emit) that earlier drafts of this RFC spent their §3/ST2 working around. hills is **parked
behind it** (shares the `projection` sector) and rebases onto the result — a strictly *simpler* engine.
This is a **hard** ordering dependency (depth-test deletes code hills would otherwise have edited), not a
soft compose; re-read `depth-test.md` + the tree once it lands (§Current state).

### What exists — and why hills are nearly free here

`curved-road.md` (done) made projection real 3-D and put it in Rust (Architecture B). The relevant
line is `camera.rs:70` (the `Camera` struct is now `{ pos, forward }` — world-up is implicit, *not* a
stored `up` field; `wasm-engine-cleanup` dropped it):

```rust
let cy = ray.y;                     // height above camera ≡ dot(ray, world-up (0,1,0))
// ...
Some((scale * cx, scale * cy, scale))   // ndc_y = scale · cy
```

`cy` already reads the point's world `y`. The *only* reason the road looks flat is that every
producer hardcodes `y = 0`:

| Site | Current | Hills |
|---|---|---|
| `track.rs` `integrate_track` | `center: Vec3 { x, y: 0.0, z }` (per-step **and** final endpoint) | `y` from slope integration |
| `lib.rs` `sample()` | `y: 0.0` in the lerped `Vec3` | `lerp(a.center.y, b.center.y, t)` |
| `track.rs` `TrackPoint::edge(sign)` (single corner site since `wasm-engine-cleanup`, board C5) | `y: 0.0` | `y: self.center.y` |
| `camera.rs` `Camera::at` | `pos.y: CAMERA_HEIGHT` (absolute) | `pos.y: point.center.y + CAMERA_HEIGHT` |

Four producer edits (the `integrate_track` row covers both its per-step emit and its final-endpoint
push). Projection, cull, dash, stripe — all untouched. **Note:** `camera.rs` `forward.y` and `right.y`
stay `0.0` *deliberately* — a `grep "y: 0.0"` will hit them, but those are basis-vector components, not
road elevation (see §Architecture 2). The FACT-A test body also has a `y: 0.0` corner; it is retired in
ST2.

### Jake Gordon's hills are screen-shift — ours are not

Jake's [v3 hills](https://jakesgordon.com/writing/javascript-racer-v3-hills/) store a per-segment
`y` and project it with `screenY = (worldY / worldZ) · scale`. His render "just magically works"
because his projection is a single divide; his curves are likewise a screen-space `x` accumulation,
not geometry (`reference_jake_gordon_racer.md`, `reference_lou_pseudo3d.md`). **We keep his data
model** (per-segment elevation, easing toward a future `SlopeRamp`) **but reject his rendering model**:
our `center.y` is a true world-space coordinate run through a real camera basis, not a screen offset.
This is the same stance `curved-road.md` took for curves, applied to the vertical axis.

```
 SIDE VIEW (Y up, s = horizontal arc-length ≈ forward):

   Y↑                         crest
    │                        ╱▔▔▔▔╲
    │                 climb ╱        ╲ descent
    │   ●cam ───────●─────╱            ╲──────────   road surface y(s)
    │   ▲ rides at y(sₚ)+CAMERA_HEIGHT
    │
    └──────────────────────────────────────────────► s
        A point at higher y → larger cy = y−cam.y → higher ndc_y on screen.
        Camera forward stays HORIZONTAL (forward.y = 0): the horizon is level,
        the road rises and falls *within* the frame (the Outrun / Jake look).
```

### Current state (re-read before implementing — AND after `depth-test` lands)

This RFC is written against the engine **as `depth-test.md` will leave it** — but depth-test is still
**in-flight (Phase 1/2)**, so its Phase-2 deletions have **not landed yet**. Two re-reads are mandatory:
the tree at implementation start (it keeps moving), **and** `depth-test.md` + the tree **once depth-test
is `approved`** — this rebase assumes its *current* Phase-2 plan (delete `FACT A`, `FACT B`, the
`planar_road_needs_no_depth_buffer` module, flip the far→near `.rev()` to near→far). If that plan moved,
re-derive.

What hills can assume **once depth-test has landed**:

- **Occlusion is depth-tested.** `gl.enable(DEPTH_TEST)`, depth cleared each frame, `gl_Position.z`
  written from `a_scale` (depth-test Decision 2/3). Visibility is per-pixel nearest-wins — **no draw
  order to preserve**.
- **The painter's machinery is gone.** `FACT A` (`screen_row_pins_camera_depth`), `FACT B`
  (`visible_window_stays_a_simple_arc`), and the whole `planar_road_needs_no_depth_buffer` module are
  **deleted by depth-test Phase 2** (it *owns* that removal — hills' earlier draft did it, now it must
  not). The far→near `.rev()` in `vertex_buffer()` is flipped to **near→far**. So hills lands on a
  `vertex_buffer` loop with no `.rev()` and a `tests/lib_test.rs` with no FACT-A/B module.
- **`cargo test` count.** Was **30/30** at the 2026-06-09 audit; depth-test moves the baseline (−`FACT A`,
  −`FACT B`, +the `depth_ndc` test). **Re-verify the live count after depth-test lands** — don't trust
  any snapshot here.

Constants keep moving too (`VIEW_DISTANCE = 185.0`, `CAMERA_HEIGHT = 3.0`; `RUMBLE_LENGTH` removed by
`adjustable-dash`) — re-read `consts.rs` at implementation start.

> **The `cz`-non-monotonic-in-`s` hazard earlier drafts agonised over is moot.** On the flat road the
> demo's `cz` already peaks at the `κ=−0.02` arc/straight boundary then declines (non-monotonic in `s`) —
> harmless under painter's order only via a fragile `FACT A` row-lock, and a real overpaint hazard the
> moment hills broke that lock. **depth-test resolves it per-pixel for the whole engine**, so hills
> neither inherits nor exposes it. It is no longer hills' concern (§3).

---

## Decision

1. **Elevation = a per-segment `slope: f32`** (dy/ds in the horizontal plane) on `TrackSegment`, the
   vertical analog of `curvature`. `integrate_track` accumulates `y` linearly within each segment
   (`y(u) = y₀ + g·u`) exactly as it accumulates heading (`θ(u) = θ₀ + κ·u`).
2. **Camera rides the road:** `pos.y = road_y(player) + CAMERA_HEIGHT`. Keep `forward.y = 0`
   (horizontal) and `up = (0,1,0)` (no banking, no pitch) — this is what keeps `cz ⊥ elevation`.
3. **Hills are transparent to the depth-tested engine.** Because `cz ⊥ elevation` (proven, §3),
   elevation moves a corner only in `ndc_y`; `a_scale = CAMERA_DEPTH/cz` — and hence the `gl_Position.z`
   depth-test writes and the behind-camera cull (`cz < CULL_MIN_CZ`) — is **byte-identical flat-vs-hilly**
   at the same `(x,z)`. So hills touch **no** depth-test or cull code (their only shader touch is the
   cross-task stride-5→7 path, not occlusion): occlusion is already correct per-pixel. The one test hills
   adds is a `cz ⊥ y` transparency guard (OQ → KEEP); the `FACT A/B` dance is gone (deleted by depth-test,
   not by hills).
4. **Real-world elevation = a separate optional encoded channel:**
   `from_polyline(encoded, encodedElevation?)`. The 2-D polyline stays a valid Google polyline;
   elevation is its own 1-varint-per-point delta stream, with a matching encoder. Omitting it = today's
   flat road.
5. **Constant slope per segment for v1.** Smooth crests (a `SlopeRamp` / vertical clothoid) are
   deferred, mirroring the arcs-before-clothoids build order.

---

## Architecture / Design

### 1. Slope is curvature's vertical twin

Horizontal shape and vertical shape are **independent** channels of the same arc-length parameter
`s`: a straight can climb, an arc can climb. So `slope` is orthogonal to `SegmentKind` and lives
beside it:

```rust
pub struct TrackSegment {
    pub length: f32,    // HORIZONTAL arc length (XZ plane), meters
    pub kind: SegmentKind,
    pub slope: f32,     // NEW: dy/ds_horizontal (rise per horizontal metre); 0.0 = level
}
```

Integration is the same shape as heading. Within one segment, with `y₀` the elevation at its start:

```
   horizontal:  θ(u) = θ₀ + κ·u      (already in integrate_arc)
   vertical:    y(u) = y₀ + g·u       (NEW — a separate accumulator)
   at segment end:  y₀ ← y₀ + g·length
```

`integrate_arc` stays **purely horizontal** (returns `(x, z, θ)`); `y` is threaded by a new `y0`
accumulator in `integrate_track`, alongside `x0, z0, th0`. Worked example — a `Straight(50 m)` at
`slope = 0.08`:

```
   rise = g·length = 0.08 × 50 = 4.0 m.
   start sample:        y = y₀
   next segment start:  y = y₀ + 4.0   (supplies the straight's far edge — the merge)
   sample(s) lerps y linearly between them → exact (y is linear in s on a constant-slope segment).
```

`length` is the **horizontal** arc length, so `slope = rise/run` is the standard road-slope
definition and the κ integral (which assumes `length` is in-plane) is unchanged. The 3-D slant
length is `length·√(1+g²)` (e.g. +1.1% at `g=0.15`, up to +4.24% on the real route — Steep-slope OQ).
`arc_length` (the geometry ruler) stays horizontal `s`; the **dash** instead reads a *derived*
`surface_length` — a twin accumulator `s_surf += √(1+slope²)·u` (Scope A) — so stripes stay correctly
spaced along a climb. The two rulers never mix: `sample()` carries both; geometry/window/κ read
`arc_length`, the dash reads `surface_length` (see ST1 + the Steep-slope OQ).

### 2. Camera rides the road; forward stays horizontal — and that is load-bearing

```rust
// camera.rs — Camera::at(point).  Camera is { pos, forward }; world-up is implicit (0,1,0),
// not a stored field — projection reads cy = ray.y (≡ dot with world-up). So ONLY pos.y changes.
pos: Vec3 { x: point.center.x, y: point.center.y + CAMERA_HEIGHT, z: point.center.z },
forward: Vec3 { x: point.tangent_x(), y: 0.0, z: point.tangent_z() },   // UNCHANGED — horizontal
// (no `up` field to set — it was never stored; world-up stays (0,1,0) by construction)
```

Only `pos.y` changes (absolute `CAMERA_HEIGHT` → road-relative `center.y + CAMERA_HEIGHT`). Keeping
`forward.y = 0` is not laziness — it is what makes `cz` independent of elevation (next section), so
hills leave the depth field and the behind-camera cull untouched. A pitched camera that looked *down the
slope* would fold elevation into `cz` — perturbing that depth field and risking GPU z-clip of elevated
road outside depth-test's range bracket (§3). Horizontal forward keeps the vertical and horizontal
problems separable. Pitch/lookahead and banking (`up` = road normal) are deferred (Non-goals).

### 3. Occlusion: hills are transparent to the depth-tested engine (`cz ⊥ elevation`)

`feedback_verify_review_finding_before_fixing.md` demands a proof, not a screenshot. Post-`depth-test`
the proof is short, and it is the *whole* occlusion story for hills — there is no longer a painter's-order
caveat to chase (depth-test deleted it).

**Elevation cannot enter the depth axis.** `cz = ray·forward` with `forward = (fx, 0, fz)`, so the dot
product annihilates the `y` term of `ray` (and of the eye):

```
   cz = ray.x·fx + ray.y·0 + ray.z·fz
   ⇒  cz(corner at any y) == cz(same x,z, y=0)        (verified numerically: residual 0.0)
```

Two consequences, both load-bearing for "hills add no depth-test or cull code":

- **Depth is byte-identical flat-vs-hilly.** depth-test writes `gl_Position.z` as a fixed map of
  `a_scale = CAMERA_DEPTH/cz` (`depth-test.md` Decision 2/3). Since `cz ⊥ elevation`, `a_scale` is a
  function of `(x,z)` only — so a hill quad's depth field equals the flat road's at the same `(x,z)`, and
  depth-test's per-triangle exactness argument applies unchanged (its §1 already accounts for the
  non-planar hill quad: each of its two triangles is planar, with a sub-pixel depth crease along the
  shared diagonal). Elevation slides a corner up/down on screen (`ndc_y = scale·cy`, `cy = ray.y`), never
  along the view axis. So whatever the depth buffer resolved on the flat road it resolves identically with
  hills — **occlusion is automatically correct**, with zero work in this RFC.
- **The behind-camera cull is elevation-blind.** The `cz < CULL_MIN_CZ` cull (`camera.rs:75`) keys on
  `cz`, which `⊥ elevation` — so the culled vertex set is identical flat-vs-hilly. Adding `cornerY` cannot
  make an in-front vertex cull, nor vice versa.

This invariant — `cz(corner.with_y(h)) == cz(corner.with_y(0))` for any `h` — is exactly what ST2's
`cz⊥y` transparency guard asserts (OQ → KEEP). It is *why* `forward.y = 0` is a hard constraint
(§2): a pitched camera would fold elevation into `cz`, perturb the depth field, and break this
transparency. Pitch/banking stay deferred (Non-goals) precisely to keep it clean.

**Scope.** The depth-⊥-elevation result holds because the road *ribbon* is single-valued in `s`. Roadside
objects with height (future `roadside-objects`) leave that regime — but their occlusion is handled by the
same depth buffer (they write depth like the road), which depth-test made the engine default, so it is not
a new hazard here either.

> **Jake's `maxy`, dispositioned.** Jake Gordon's racer uses a `maxy` screen-y clip for hill occlusion —
> a *correctness* patch his *near→far* draw order needs (without it a far, occluded segment paints over a
> near one). The **depth buffer makes `maxy` unnecessary for correctness** outright (per-pixel nearest
> wins regardless of draw order); a `maxy`-style early-out survives only as an *optional* future
> overdraw-reduction (perf), never a need.

### 4. Elevation channel — consume `decode_elevation` (codec owned by `encoded-elevation.md`)

The wire format, the `decode_elevation` / `read_varint` / `zigzag` codec, and the TypeScript producer
all live in **`encoded-elevation.md`** (board prio 1 — implemented, `cargo test` / `bun test` green) —
read it for the byte format, the conformance vector, and the producer. hills does **not** re-spell any
of it; it **consumes** the decoded `Vec<f32>` (absolute metres, one per polyline vertex) and does the
**importer integration** that RFC explicitly hands off (its §"Handoff to hills.md"):

```
   from_polyline(encoded: &str, encoded_elevation: Option<String>) -> Result<Engine, JsError>
                 │ Google polyline (lat/lng)          │ decode_elevation → Vec<f32> (abs. metres)
                 └───────────────► importer ◄──────────┘
                      slope_i = (elev[i+1] − elev[i]) / L_i   per edge   (rise / run)
```

- **Slope derivation** (in `xz_to_segments`, which already computes `L_i` and `κ_i`): it gains the
  elevation array and emits `slope_i = (elev[i+1] − elev[i]) / L_i` on each `TrackSegment`. The sum
  telescopes to net rise like the heading sum, so the **absolute** offset `decode_elevation` carries
  cancels — which is exactly why "absolute out" is harmless (`encoded-elevation.md` §Handoff).
- **Dedupe-alignment — the consumer's chief hazard.** `decode_elevation` yields one elevation per
  *pre-dedupe* vertex (`N`); `dedupe(project_enu(...))` collapses coincident points to `M ≤ N`.
  Elevations are indexed by *original* vertex, so **dedupe must drop `elev[i]` in lockstep when it drops
  `point[i]`** (dedupe over zipped `(point, elev)` pairs). Misalign them and slopes attach to the wrong
  edges. This is the load-bearing reason the integration lives in the importer, not the pure codec.
  *(Real-data check, `tests/real_world_test.rs`: the deployed 4439-vertex polyline + elevation channel
  align exactly, `N = 4439 ↔ 4439`; that route has 0 coincident points, so the lockstep-drop path stays
  unit-tested, not yet real-data-exercised.)*
- **Signature.** `from_polyline(encoded, encoded_elevation: Option<String>)`. `Option<String>` exports
  more cleanly through wasm-bindgen than `Option<&str>`; a one-arg JS call passes `undefined → None →`
  flat road, byte-identical to today. (`from_polyline` already returns `Result<Engine, JsError>` —
  `from_polyline-hardening` landed that.)
- **Backward compatible.** `encoded_elevation = None` → all slopes `0.0` → today's flat road.

### Cross-task interaction with `project-in-shader.md` + `static-track-buffer.md`

**On today's codebase, hills need no stride change.** The Rust `vertex_buffer()` projects in Rust and
emits NDC — the corner simply carries `y` into `Camera::project`, whose output is unchanged in shape.
So hills has **no dependency on the renderer-rework chain** and can ship on the current Architecture B.

**But `project-in-shader.md` moves `project()` into GLSL**, where it hardcodes `vec3(xz.x, 0.0,
xz.y)` — the `y≡0` assumption now lives in the shader and the buffer carries world-space corners
`[cornerX, cornerZ, ctrX, ctrZ, s]` (no `y`). Once that lands, hills must flip that hardcoded `0.0` to
a real `cornerY` attribute → the vertex grows to `[cornerX, cornerY, cornerZ, ctrX, ctrY, ctrZ, s]`
(stride **5→7**) and the GLSL `project()` builds a full `vec3`. `static-track-buffer.md`'s static VRAM
buffer carries the same wider vertex. **The explicit edge:** whichever of {hills, project-in-shader,
static-track-buffer} lands last reconciles the stride.

**The per-vertex shader cull is elevation-transparent.** `project-in-shader.md` moves the behind-camera
cull into GLSL (`step(1e-4, cz)`). Because hills keep `forward.y = 0` (§2 / §3), `cz = dot(q,
forward)` annihilates `q.y`, so the cull fires on the identical vertex set flat or hilly — adding
`cornerY` cannot make an in-front vertex cull. No conflict (analyzed 2026-06-07; see
`project-in-shader.md` §Cross-task).

---

## Implementation Plan — prerequisite sub-task DAG

```
                ┌─────────────────────────────┐
                │ ST1  Elevation data model    │  (foundation — no prereq)
                │  slope on TrackSegment;       │
                │  integrate y; sample() lerps y│
                └───────┬───────────────┬───────┘
                        │               │
              ┌─────────▼──────┐  ┌─────▼──────────────────┐
              │ ST2 Camera ride │  │ ST4 Importer integ.    │
              │  pos.y += road_y│  │  consume decode_elev;  │
              │  edge(sign).y   │  │  dedupe-align;         │
              │  + cz⊥y guard   │  │  slope in xz_to_seg.   │
              └───┬─────────┬───┘  └────────────┬───────────┘
                  │         │                    │
         ┌────────▼───┐  ┌──▼────────────────────▼────────┐
         │ ST3 Demo    │  │ ST5 Real-world hills end-to-end │
         │  hills      │  │  page.tsx wires encElev; a real │
         │ (ST1+ST2)   │  │  hilly road renders (ST2+ST4)   │
         └────────────┘  └─────────────────────────────────┘
```

ST2 and ST4 are independent once ST1 lands — they can proceed in parallel.

### ST1 — Elevation data model (Rust only, invisible) · prereq: none

1. Add `slope: f32` to `TrackSegment`. `#[derive(Default)]` does not help (the struct has no Default
   and the other fields are required), so update **every** construction site explicitly with
   `slope: 0.0`. As of this 2026-06-09 audit the literal `TrackSegment {` sites total **21** (re-grep
   at implementation — the count moves): the two *functional* producers — `consts.rs` `MOCK_SEGMENTS`
   (8; the demo track moved here out of `Engine::new`) and `polyline.rs` `xz_to_segments` (1) — plus
   the test literals in `tests/track_test.rs` (5) and `tests/polyline_test.rs` (7, including the
   test-only `stage_4b_run_merge`/`make_seg`, which live in `tests/`, not `src/`). Miss a test site and
   the crate won't compile. Enumerate all of them so the diff is honest.
2. In `integrate_track`: add a `y0` accumulator; emit `center.y = y0 + slope·u` per step; advance
   `y0 += slope·seg.length` at each segment end; carry `y0` into the explicit final endpoint. **Scope A:**
   in the same loop add a true-distance accumulator `s_surf` — emit `surface_length = s_surf +
   √(1+slope²)·u` per step, advance `s_surf += √(1+slope²)·seg.length` — and add a `surface_length: f32`
   field to `TrackPoint` (the `arc_length` twin; the geometry keeps `arc_length`).
3. In `sample()`: replace `y: 0.0` with `lerp(a.center.y, b.center.y, t)`; lerp `surface_length` by the
   same `t` (linear within a segment ⇒ exact).
4. **Test gate:** `Straight(50 m)` at `slope = 0.08` → final sample `y = 4.0 ± 1e-4` and
   `surface_length = 50·√(1.0064) ≈ 50.16 m`; a level segment (`slope = 0.0`) keeps `y = 0` and
   `surface_length ≡ arc_length`. A two-segment climb-then-descend returns to a known `y` at the crest
   and base.

### ST2 — Camera rides elevation · prereq: ST1 (+ depth-test landed)

5. `Camera::at`: only `pos.y` becomes `point.center.y + CAMERA_HEIGHT`; `forward` stays horizontal
   (`forward.y = 0` — load-bearing, §2/§3) and world-up stays implicit `(0,1,0)` (there is no `up` field
   to touch).
6. `track.rs` `TrackPoint::edge(sign)`: carry `y: self.center.y` (was hardcoded `0.0`). Since
   `wasm-engine-cleanup` landed `edge()` (board C5), the four corners are single-sourced through it —
   so this is **one** edit, not four in `vertex_buffer()` (which builds corners via
   `bottom.edge(±1.0)` / `top.edge(±1.0)`).
7. **No FACT-A/B work — depth-test already deleted it.** depth-test Phase 2 removed `FACT A`, `FACT B`,
   and the `planar_road_needs_no_depth_buffer` module, so there is **nothing here to retire, re-home, or
   stub**. **Add a fresh standalone `depth_is_independent_of_elevation` test** (cz⊥y OQ → **KEEP**, Tiger
   2026-06-09): for a set of `(x,z)` corners assert `cz(corner.with_y(h)) == cz(corner.with_y(0))` for
   several `h`. It lives in a **new** test file/module (its old home is gone), guards the
   depth-transparency property (§3), and tripwires a future camera-pitch→z-clip regression.
8. **Test gate:** the new `depth_is_independent_of_elevation` (cz⊥y) test is green; camera `pos.y` tracks
   `road_y + CAMERA_HEIGHT` along a sloped track; `cargo test` stays fully green. **Re-verify the live
   count after depth-test lands** — it moved the baseline (−FACT A/B, +`depth_ndc`); ST2 then adds one
   (the cz⊥y test).

### ST3 — Demo-track hills (visual) · prereq: ST1, ST2

9. Author `slope` on the `Engine::new` demo segments — e.g. give the long `Straight(100)` a climb
   (`slope = +0.08`) and the trailing `Straight(1000)` a gentle descent (`slope = −0.02`). Keep it
   piecewise-linear for v1 (crease at boundaries is acceptable; smooth crest is deferred). **Scope A:**
   in `vertex_buffer()`, feed the dash channel `bottom.surface_length` / `top.surface_length` (was the
   horizontal `s_bottom` / `s_top`) and anchor on the player's `surface_length`
   (`sample(position).surface_length`) — both ends in the same ruler, so the stripe phase stays pinned
   to the true surface.
10. **Test gate (visual):** driving the demo, the road visibly climbs then descends; cresting a climb,
    the road beyond the crest is correctly hidden until you come over it (depth test); the
    horizon stays level (no camera tilt); **dashes stay correctly spaced along the climb/descent**
    (surface distance, not horizontally foreshortened).

### ST4 — Importer integration: consume `decode_elevation`, derive `slope` (Rust) · prereq: ST1

> The **codec** — `decode_elevation` / `read_varint` / `zigzag` and the TypeScript producer — is **owned
> by `encoded-elevation.md`** and already landed + green. ST4 does **not** re-spell it; it is purely the
> *importer integration* that RFC hands off (its §"Handoff to hills.md").

11. Thread the decoded elevation through the importer pipeline: `decode_elevation(encoded_elevation)`
    yields one elevation per *pre-dedupe* vertex; `project_enu` carries it; `dedupe` drops it in lockstep
    with the point it drops (zip `(point, elev)`); `xz_to_segments(pts, elevs)` emits
    `slope_i = (elev[i+1] − elev[i]) / L_i` on each `TrackSegment`.
12. `Engine::from_polyline(encoded, encoded_elevation: Option<String>)`; `None` → all-zero slopes → flat
    road (backward compat). (`from_polyline` already returns `Result<Engine, JsError>`; `Option<String>`
    exports more cleanly through wasm-bindgen than `Option<&str>`, and a one-arg JS call passes
    `undefined → None`.)
13. **Test gate:** a synthetic constant-slope polyline recovers `slope` to `< 1%`; the Highway-101
    polyline (242 pts / 241 edges) + a synthetic elevation channel produces finite slopes and a net rise
    = `elev[last] − elev[0]` (telescoping, like heading); dedupe-alignment holds (a duplicated vertex
    drops its elevation in lockstep). The decimetre round-trip is `encoded-elevation.md`'s gate (already
    green) — not re-tested here.

### ST5 — Real-world hills end-to-end · prereq: ST2, ST4

15. `page.tsx`: pass a second `atob(...)` elevation string into
    `wasm.Engine.from_polyline(enc2d, encElev)`. (Source: Google Elevation API
    `locations=enc:<polyline>` → the `encoded-elevation.mts` producer (`encodeElevation`) → base64;
    vertex-aligned elevations. The whole producer chain is owned by `encoded-elevation.md`.)
16. **Test gate:** a real road with known terrain renders with visible, correctly-occluded hills; the
    flat baseline (no `encElev`) is byte-identical to today.

---

## Requirements

### Functional

- [ ] `TrackPoint.center.y` follows a real world-space elevation profile (not a screen-space shift).
- [ ] A per-segment `slope` integrates to `y(u) = y₀ + g·u`; level segments stay at `y = 0`.
- [ ] The camera rides at `road_y(player) + CAMERA_HEIGHT`; `forward` stays horizontal, `up` world-up.
- [ ] Elevation changes draw-order *not at all* (`cz ⊥ elevation`), guarded by a `cz`-independence test.
- [ ] `from_polyline(encoded, encodedElevation?)` consumes `encoded-elevation`'s `decode_elevation` and
      derives per-edge `slope`; omitting the channel reproduces today's flat road byte-for-byte.
- [ ] A hand-authored demo hill and a real imported hilly road both render visibly and correctly.

### Non-functional

- [ ] No new JS/npm libraries; raw WebGL only. No new Rust deps.
- [ ] No per-frame allocation added in Rust (the `y` accumulator is O(1) in `integrate_track`, run
      once at construction).
- [ ] Vertex buffer stride unchanged on the current Arch B path (5 floats — corners gain `y` *before*
      projection; the emitted NDC layout is unchanged).
- [ ] Vertex `y` is **absolute world-space** — never camera-relative (the camera uniform owns the
      relative transform). `feedback_vertex_z_absolute.md` extends to Y.
- [ ] GLSL fragment shader untouched; no shader change on the Arch B path at all.
- [ ] `cargo test` stays green (**30/30** at this 2026-06-09 audit; re-verify the live count at implementation).

---

## Non-goals

- **Smooth crest curves (vertical clothoid / `SlopeRamp`).** Constant slope per segment gives a crease
  at boundaries; smoothing them is the vertical analog of `CurvatureRamp` and is deferred behind the
  same "arcs (constant) first, clothoids (ramps) later" rule (`feedback_build_order_real_curve.md`).
  **Owned by a future `slope-ramp` RFC (`evolves: hills`)** — not a hills sub-task (OQ #7, 2026-06-09);
  authored when scheduled, after the v1 facets are on screen.
- **Road banking** (`up` = road surface normal, tilting the cross-section). Cross-section stays
  horizontal (`right` in the XZ plane). Banking is a separate future axis.
- **Camera pitch / lookahead** down the slope — `forward.y = 0` is deliberate (keeps `cz ⊥ elevation`).
  Revisit only if the level-horizon look is unsatisfying.
- **True 3-D arc length for the *geometry*** (`arc_length`, the view window, κ) — kept **horizontal**
  (Scope A keeps geometry on the horizontal ruler). The **dash** *does* read true surface distance
  (`surface_length`, **in scope** — Steep-slope OQ); only the geometric parameter stays horizontal. Slant
  factor `√(1+g²)` ≈ +1.1% at `g=0.15`, up to +4.24% measured on the real route.
- **The `cz`-non-monotonic-in-`s` ordering hazard** — **resolved upstream by `depth-test.md`** (per-pixel
  depth), not by this RFC. Earlier drafts treated it as a hills concern; it never was (it pre-dates hills,
  is elevation-independent, and depth-test now fixes it for the whole engine). Out of scope here.
- **Depth buffer / Z-test mechanics** — owned by `depth-test.md` (the prerequisite), not built here. hills
  consumes the depth-tested engine and adds no depth code (§3 proves it doesn't need to).

---

## Open Questions

The 2026-06-09 OQ review (Tiger) resolved the original seven (kept below, on the record). **This pass
re-engaged three** (per Tiger's "I haven't paid attention to OQs enough"): one **new** question the
`depth-test` rebase creates (🆕 cz⊥y transparency test), and two prior answers **re-opened for re-confirm**
(🔄 #6 steep-slope `surface_length`; 🔄 #7 crease tolerance). **All three are now resolved** (Tiger,
2026-06-09): #6 **Scope A HELD** · 🆕 cz⊥y **KEEP** · 🔄 #7 **ACCEPT v1 creases** (SlopeRamp → its own
future `slope-ramp` RFC). The cz-monotonicity answer is also updated from "deferred" to "fixed upstream".
**`OQ = None` ⇒ T3 cleared. Tiger APPROVED hills → `accepted` (T3, 2026-06-09).** T3 needs only
`OQ = None` + explicit approval (both met) — it does **not** require depth-test approved. **Beginning ST1
(T4) does:** hills holds at `accepted` until depth-test reaches `approved` (the HARD `evolves` prereq) and
releases its `projection`/`shader` locks; then T4 → ST1, **after a re-read of the final tree** (depth-test
was `implemented` at approval time — confirm its Phase-2 deletions survived its own review before ST1).

- **🆕 cz⊥y transparency test — KEEP (resolved).** (opened by the `depth-test` rebase.) Pre-depth-test this
  test was the *replacement* for the retired `FACT A` and load-bearing for occlusion correctness.
  Post-depth-test, occlusion is per-pixel regardless, so `cz(corner.with_y(h)) == cz(corner.with_y(0))`
  is no longer correctness-critical — it only documents that hills leave the depth field untouched (§3)
  and tripwires a future camera-pitch regression (which a Non-goal forbids today). Its old home (the
  `planar_road_needs_no_depth_buffer` module) is deleted by depth-test, so "keep" means a **new
  standalone** test, not a module edit.
  - **Tradeoff.** KEEP = one cheap, true, by-construction invariant + a pitch tripwire, at the cost of
    guarding a now-non-critical property (mild over-testing). DROP = leaner suite, but the
    `forward.y=0 ⇒ depth⊥elevation` reasoning lives only in prose, ungated.
  - **Recommendation (Claude): KEEP, reframed.** Beyond the abstract invariant there is a *concrete*
    failure it tripwires: depth-test brackets the depth range to `[SCALE_NEAR, SCALE_FAR]` (uniforms); a
    future pitched camera (`forward.y ≠ 0`) would fold elevation into `cz`, which can push elevated road
    *outside* that bracket → the GPU z-clips it → road visibly **disappears**. The test catches exactly
    that regression, not just an abstract identity. It is still a legitimate calibration call (§1
    test-behind-a-seam vs over-testing) — **Tiger's to settle.**
  - **→ Resolved: KEEP** (Tiger, 2026-06-09). ST2 adds the standalone `depth_is_independent_of_elevation`
    test as a **required** item (no longer optional). **Resolved.**
- **Elevation field placement + name.** → **On `TrackSegment`, named `slope`** (`dy/ds`, the per-segment
  vertical twin of `curvature`, 1:1 with importer edges) — *not* a separate vertical profile (deferred;
  only needed for hand-authored crests that don't align to curves) and *not* `grade` (reads as "grade
  level" ≈ elevation; the slope is the *rate*, `y` is the integrated *state*). Tiger, 2026-06-09.
- **§4/ST4 codec scope.** → **Trim** (Tiger, 2026-06-09) — applied this pass: §4 + ST4 now *consume*
  `decode_elevation` (codec owned by `encoded-elevation.md`), keeping only the importer integration
  (slope derivation · dedupe-align · `from_polyline`). Resolves `encoded-elevation.md` OQ #1's sub-part.
- **Foundation citations (well-formedness for T3).** → **Add** (Tiger, 2026-06-09) — applied this pass:
  the §Context "Foundations" callout cites §2/§3/§9/§4/§1 + a References row. The RFC is now well-formed.
- **Horizontal `cz`-monotonicity guard.** → **Fixed upstream by `depth-test.md`** (2026-06-09; was
  "deferred", then "resolved by D2", now concretely owned by the in-flight depth-test RFC). `FACT B`
  guarded only no-self-cross (`< 2π`), strictly weaker than `cz`-monotonic-in-`s`, which the demo already
  violates. A *pre-existing, elevation-independent* hazard hills only *exposed* (a Non-goal). depth-test
  (prio 0) fixes it per-pixel and Phase-2-deletes the painter's machinery (`FACT A/B`, the module, the
  far→near emit) — hills rebases onto the depth-tested engine and adds at most the optional cz⊥y
  transparency test above. (Foundations §9, as rewritten by depth-test.)
- **Elevation source sampling.** → **Resolved by `encoded-elevation.md`** (Mode-1 positional /
  vertex-aligned `locations=enc:`); a `path=…&samples=N` resample, if ever needed, is producer-side.
  Non-issue here.
- **🔄 Steep-slope slant length — RE-OPENED for re-confirm (quantify-before-microoptimizing).** *Prior
  answer (Tiger, 2026-06-09, with the real-data test in hand): **Scope A** — a derived `surface_length`
  accumulator (`+= √(1+slope²)·u`, the `y`-accumulator's twin) feeds the dash so stripes stay
  surface-spaced on a climb; the geometry ruler (`arc_length`, the view window, κ) stays horizontal.* The
  RFC body (§1, ST1, ST3, Non-goals) still describes Scope A — but per Tiger's "pay more attention to OQs"
  invitation and `feedback_quantify_before_microoptimizing.md`, the payoff deserves bounding before ST1:
  - **The error Scope A corrects.** Horizontal-spaced vs surface-spaced dash drifts by `√(1+g²)−1`:
    **0.005%** at the median 1% grade, **0.32%** at p95 8%, **4.24%** only at the max 29.4% edge
    (`tests/real_world_test.rs`, 658 km route). The dash anchor re-pins to the player every frame, so the
    near-field dashes are always correct; drift only accumulates toward the *far, sub-pixel* end of the
    185 m window (~0.6 m ≈ 5% of a 12 m period at p95).
  - **The cost of Scope A.** A second accumulator in `integrate_track`, a new `TrackPoint.surface_length`
    field (sample-table surface), a lerp in `sample()`, and emit re-plumbing in `vertex_buffer` (ST1 + ST3).
  - **Tradeoff.** SCOPE A = dash provably correct on any grade, at the cost of a parallel ruler for a
    barely-perceptible error. DEFER = ship v1 on the horizontal dash (imperceptible at typical grades),
    add `surface_length` only if ST3/ST5 shows visible drift on the real road's steep edges — mirroring
    how `SlopeRamp` itself is deferred.
  - **Recommendation (Claude): lean DEFER** — sub-pixel at typical grades, self-correcting near the player.
  - **→ Re-confirmed: Scope A HELD** (Tiger, 2026-06-09). The body (§1, ST1, ST3, Non-goals) stands as
    written — `surface_length` is in scope; the dash reads true surface distance, on any grade. (true-speed
    / odometer stays a one-line opt-in.) **Resolved.**
- **🔄 Crease tolerance — re-surfaced for Tiger's eyes.** → **v1 piecewise-linear** (prior answer) — a
  boundary crease is accepted; the `SlopeRamp` (vertical clothoid) stays deferred behind the arcs-first
  rule. *Worth a second look because the real road makes it a product-quality call, not a non-issue:*
  `tests/real_world_test.rs` shows the deployed route is **coarse (~148 m/edge) and mountainous (24 edges
  >15%)**, so v1 will ship **visibly faceted** hills on the actual résumé road. **Recommendation (Claude):
  still ship v1 piecewise-linear** (consistent with the arcs-first build order; correctness first, then
  smoothing), but treat `SlopeRamp` as the **most-likely-first follow-up**, not a distant Non-goal —
  decide at ST3/ST5 once the facets are on screen. **Tiger's call whether visible creases are acceptable
  for v1.**
  - **→ Resolved: ACCEPT visible creases for v1** (Tiger, 2026-06-09). `SlopeRamp` (vertical clothoid)
    smoothing is **deferred to its own future RFC** — `slope-ramp`, `evolves: hills` — *not* a hills
    sub-task: it is real new geometry (the slope itself ramps ⇒ `y` integrates **quadratically**, a new
    kernel + segment parameter + tests), and mirroring the horizontal `CurvatureRamp` (also a deferred
    standalone, never a `curved-road` sub-task) keeps hills a clean shippable MVP. Author + schedule it
    after the facets are on screen (ST3/ST5). **Resolved.**

---

## Constraints

- **Real 3-D, never screen-shift.** `center.y` is a world coordinate projected through the camera
  basis — never a screen-space `ndc_y` offset (the curve stance applied to the vertical axis;
  `reference_jake_gordon_racer.md`, `reference_lou_pseudo3d.md`).
- **`forward.y = 0`.** Do not pitch the camera — it is what makes `cz ⊥ elevation` (§3), which keeps
  hills transparent to depth-test's depth field and cull.
- **Vertex Y absolute world-space.** `feedback_vertex_z_absolute.md` applies to Y as well as Z.
- **No `if/else` in GLSL.** No shader change is needed on the Arch B path, but the rule stands for any
  later Arch C shader work (`feedback_shader_branching.md`).
- **No FACT-A/B removal in this RFC.** depth-test owns the deletion of `FACT A`, `FACT B`, and the
  `planar_road_needs_no_depth_buffer` module (its Phase 2). hills must **not** re-do or stub that removal
  — it lands on the already-deleted state. hills' only test addition is the *optional* cz⊥y guard, a fresh
  standalone test — and if dropped, no dead stub is left behind either
  (`feedback_collaboration_session_20260604.md`).
- **Re-read after Tiger edits — AND after `depth-test` lands.** The tree has moved repeatedly
  (`encoded-elevation` landed the codec; constants bumped; `#[test]`s migrated to `tests/`; **30/30 green**
  at the 2026-06-09 audit) and **will move again when depth-test lands its Phase-2 deletions** (`FACT A`,
  `FACT B`, the module, the far→near `.rev()`) — the exact code this rebase assumes. Re-read
  `depth-test.md`, `consts.rs`/`track.rs`/`camera.rs`/`lib.rs`/`polyline.rs`, `webgl.ts`, and
  `tests/lib_test.rs` at implementation start and describe the *actual* state, not this snapshot.
- **Backward compatibility.** `from_polyline(encoded)` (no elevation) must stay valid and flat.

---

## References

| Topic | File / URL |
|-------|-----------|
| **Engine Foundations cards hills builds on** — §2 projection · §3 `C(s)` · §9 depth (depth-tested per `depth-test.md`) · §4 road-relative · §1 world-point | `.claude/ENGINE_FOUNDATIONS.md` |
| **Prerequisite — depth-tested engine** (deletes `FACT A/B` + the module + far→near; hills rebases onto it) | `.claude/tasks/depth-test.md` |
| Jake Gordon v3 hills (data model borrowed, rendering + `maxy` rejected) | https://jakesgordon.com/writing/javascript-racer-v3-hills/ |
| Why screen-shift hills/curves are wrong here | `memory/reference_jake_gordon_racer.md`, `memory/reference_lou_pseudo3d.md` |
| Real-3-D projection, Architecture B, `Camera::project` | `.claude/tasks/curved-road.md`, `packages/wasm-engine/src/camera.rs` |
| Track data model, coordinate + κ sign conventions | `memory/project_track_data_model.md`, `packages/wasm-engine/src/track.rs` |
| Polyline importer (pipeline `slope` threads through) | `.claude/tasks/polyline-to-track.md`, `packages/wasm-engine/src/polyline.rs` |
| **Elevation codec — wire format, `decode_elevation`, TS producer (now owns §4/ST4's codec)** | `.claude/tasks/encoded-elevation.md` |
| Stride 5→7 cross-task edge (GLSL project + static buffer) | `.claude/tasks/project-in-shader.md`, `.claude/tasks/static-track-buffer.md` |
| Google Elevation API (vertex-aligned `locations=enc:`) | https://developers.google.com/maps/documentation/elevation/start |
| Build order: constant (arcs/slope) first, ramps (clothoid) later | `memory/feedback_build_order_real_curve.md` |
| Proof-not-screenshot discipline for the `cz ⊥ elevation` claim | `memory/feedback_verify_review_finding_before_fixing.md` |
| Vertex Y absolute world-space | `memory/feedback_vertex_z_absolute.md` |
| ASCII diagram requirement for spatial explanations | `memory/feedback_ascii_visualization.md` |
