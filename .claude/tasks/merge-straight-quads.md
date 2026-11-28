# Task: Merge Straight Segments into a Single Quad — Shader-Side Dash Pattern

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). RFC lifecycle FSM: CLAUDE.md § "SDLC & RFC Lifecycle". -->

> **Post-ship constant changes (after the 2026-06-06 ship).** Tiger later bumped four constants; the
> body below records the **as-shipped 2026-06-06** state, so read these deltas as current truth:
> - `CAMERA_HEIGHT` 2 → **3** ⇒ the FACT-A guard is now `ndc_y = −CAMERA_HEIGHT·scale = −3·scale` (every
>   `cy ≡ −2` / `−2·scale` below is the old height).
> - `RUMBLE_LENGTH` 2 → **6** ⇒ dash period `RUMBLE·SEGMENT = 3.0 m` (3 m on / 3 m off), not 1.0 m. The
>   parity proof generalises unchanged — `⌊⌊s/0.5⌋/6⌋ = ⌊s/3⌋`, so `dashOn ⟺ mod(⌊s/3⌋, 2) == 0`;
>   `webgl.ts` `DASH_PERIOD = 3.0` already matches.
> - `VIEW_DISTANCE` 48 → **128** ⇒ the arc window is now **161 quads** (was 62 at 48 m — verified by
>   `arc_window_is_not_merged`); the FACT-B window is `128/0.5 = 256` indices; the self-cross bound is
>   `2π/κ ≈ 314 m` at the demo's `κ = 0.02`, and `128 < 314`, so **FACT B still holds**. The straight
>   window is still **1 quad / 30 floats**.
> - demo steepest arc `κ` 0.1 → **−0.02** (R = 50 m) ⇒ the sharp-arc inner-corner estimate is
>   `cz ≈ NEAR_PLANE − HALF_WIDTH·sin(κ·NEAR_PLANE) ≈ 0.23` (not 0.15).
> - the suite is now **17/17** (the doc's "10/10" was the merge-task scope; later tasks added tests).
>
> **⚠ Phase 3 needs a decision:** `VIEW_DISTANCE` was raised to 128 **without** the distance-adaptive arc
> LOD that Phase 3 names as its gate — arcs now tessellate to 161 quads in view. Is Phase 3 **closed**
> (LOD abandoned, arc cost accepted) or still **open** (128 provisional until LOD lands)? Tiger's call.

> **Consolidated 2026-06-06 — ready to implement.** The core technique (move the dash to the fragment
> shader so a straight needs only one quad) is verified, and the merge mechanics are now decided:
> constant split (`VIEW_DISTANCE` + `SEGMENT_LENGTH`), sparse-sample merge via `integrate_track` (Q2),
> near/far clip via `sample()` (Q3 + far-extent), and painter's order proven a no-op (friend, FACT A).
> Two **non-blocking** items remain open: horizon dash aliasing (PoC-accept) and whether the Phase-1
> shader is authored Arch-C-ready. **Phase 1 can start now.**

## Summary

A `SegmentKind::Straight` is geometrically two triangles, no matter how long it is — yet
`vertex_buffer` tessellates it into one quad **every `SEGMENT_LENGTH` (0.5 m)**. The *only* reason
for that tessellation is to toggle the centre-line dash per strip (`Dashed::from(s_bottom)`, baked
into the `dashed` vertex attribute). This task moves the dash from a baked per-strip flag to a
**per-pixel computation in the fragment shader**, which lets a straight run collapse to **one quad
of any length** while the dash stays `dashed–gap–dashed`, world-anchored, and perspective-correct.

The load-bearing insight is a **correctness theorem, not a quality tradeoff**: for a *true* straight
the single-quad render is **exact**. The lateral stripe (`offset`, `scale`) is bit-exact under the
existing `w = 1` affine interpolation, and the longitudinal arc-length `s` (which the dash needs) is
recovered **exactly** per pixel by the standard "interpolate `s/cz` and `1/cz`, then divide" trick —
buying back the per-varying perspective control that WebGL1 denies us (no `noperspective`). Key
tradeoffs accepted: the dash becomes a per-pixel `floor`/`mod` instead of baked geometry, and only
**exact** straights (`curvature == 0`) merge — a tiny-κ "straight" from a polyline import does not.

Targets the **current Architecture B** (project-in-Rust, pass-through shader). **Conflicts with**
`static-track-buffer.md` (Architecture C) under **Decision D1**: a static whole-strip VRAM buffer cannot
reproduce this merge's mid-strip near-clip, so the per-frame CPU merge and Arch C's upload-once bake are
**alternatives, not composable** — Arch C drops the merge for a dense uniform bake (see
`static-track-buffer.md` → ⚠ Decision D1).

---

## Context

### What exists today

`vertex_buffer` (`lib.rs:166`) emits a fixed `DRAW_DISTANCE = 96` strips ahead of the player. Each
strip is one `SEGMENT_LENGTH = 0.5 m` quad = 2 triangles = 6 vertices = 30 floats. Per vertex
(`lib.rs:30`, stride 5 floats / 20 bytes):

```
index 0  ndc_x    pre-projected screen X
index 1  ndc_y    pre-projected screen Y
index 2  dashed   0.0 = solid, 1.0 = dashed   ← baked per strip by Dashed::from(s_bottom)
index 3  offset   ndc_x_vertex − ndc_x_centre  (NDC space → straight stripe isoline)
index 4  scale    CAMERA_DEPTH / cz             (perspective scale at this vertex)
```

The dash is decided **per strip, on the CPU** (`lib.rs:40`):

```rust
// Dashed::Yes when ((s / SEG) as usize / RUMBLE) % 2 == 0  →  period = RUMBLE·SEG = 1.0 m
```

and painted **per pixel** by the fragment shader (`webgl.ts:63`) only where the strip is dashed
**and** the pixel is near the road centre:

```glsl
float isDashed = step(1.0, v_dashed);              // strip-level flag
float inStripe = step(abs(v_offset), 0.1*v_scale); // near centre, world-constant width
gl_FragColor   = mix(asphalt, white, isDashed*inStripe);
```

So today a straight is chopped into 0.5 m quads **purely to carry the dash flag** — the geometry of
a straight needs none of it:

```
Straight road today (side view, screen)          What a straight actually needs
────────────────────────────────────────         ──────────────────────────────
 ┌──┬──┬──┬──┬──┬──┬──┬──┬──┬──┐  horizon          ┌──────────────────────────┐ horizon
 │  │  │  │  │  │  │  │  │  │  │  ← 96 quads,       │                          │ ← 1 quad,
 │  │  │  │  │  │  │  │  │  │  │    each 0.5 m,     │                          │   2 triangles,
 └──┴──┴──┴──┴──┴──┴──┴──┴──┴──┘    dash baked     └──────────────────────────┘   dash in shader
   one quad PER dash toggle                          dash computed per pixel
```

### Why this is insufficient — three distinct wins

| # | Win | Where it applies |
|---|-----|------------------|
| 1 | A straight collapses ~96 strip-quads in the visible window to **~2 triangles** → far fewer Rust projections and a smaller per-frame WASM→JS upload. | **Arch B, today** |
| 2 | Straight **view distance decouples from vertex count**: a straight draws to the horizon for 6 vertices, so `DRAW_DISTANCE` only has to be large enough to tessellate *curves*. | feature enablement |
| 3 | Under Arch C the whole track is resident in VRAM; the demo's final `Straight(1000 m)` is **~2000 strips → one quad** (≈ 240 KB → 120 B). | **Arch C** (`static-track-buffer.md`) |

Tiger's framing — "a number of vertices every `SEGMENT_LENGTH`… overwhelming if distance is higher" —
is wins **1 + 2**. Win 3 is the future multiplier.

---

## Decision

The merge lives in the **sample table**, not run-detection (Q2): `integrate_track` pushes **one
`TrackPoint` per `Straight` segment**, so `vertex_buffer` — walking consecutive sample pairs — emits
one quad per straight and per-strip quads for arcs automatically. Move the centre dash from the baked
`dashed` attribute to a per-pixel fragment computation driven by a **perspective-correct arc-length
varying** (`v_sScaled = s · scale`, divided by `v_scale` in the fragment shader). **Keep
`gl_Position.w = 1.0`** so the lateral stripe stays exact. Land the shader change first (Phase 1,
geometry untouched), then the sparse-sample merge (Phase 2). Near/far clip via `sample()`; painter's
order is a proven no-op (FACT A).

### Decided 2026-06-06 — split `DRAW_DISTANCE` into `VIEW_DISTANCE` + `SEGMENT_LENGTH`

The single welded `DRAW_DISTANCE` (a strip *count* that meant both "how far we see" and "how finely
we tessellate") is replaced by two domain constants:

| Constant | Unit | Means | Applies to |
|----------|------|-------|------------|
| `VIEW_DISTANCE`  | metres | how far ahead the road is drawn (far-extent of all emitted geometry) | straights **and** arcs |
| `SEGMENT_LENGTH` | metres | arc tessellation granularity (unchanged: 0.5 m) | **arcs only** |

- `DRAW_DISTANCE` (the strip count) is **retired as an independent constant**; the max arc strips in
  view is now *derived*, `⌈VIEW_DISTANCE / SEGMENT_LENGTH⌉` (per "don't store derived data" — name it
  as a derived intermediate, don't hand-pick 96).
- **Far-extent policy for a straight (resolves the Open Question below):** its far edge sits at
  `min(run_end_s, player_s + VIEW_DISTANCE)` — one quad reaching the view distance (or the run end,
  whichever is nearer); any remaining view past a short straight is filled by the next segment.
- **Initial value `VIEW_DISTANCE = 48 m`** (= today's `96 × 0.5`) so look and cost are unchanged at
  adoption. It is now a **free knob to raise on straights** (1 quad regardless of distance).
- **Caveat — raising it far is gated on arc LOD.** Arc cost is `∝ VIEW_DISTANCE` (still tessellated at
  `SEGMENT_LENGTH`), and distant arcs become sub-pixel, so a large `VIEW_DISTANCE` over-tessellates far
  curves until distance-adaptive arc tessellation lands (a deferred non-goal). The split is sound at
  any value; **straights** exploit a long view for free, **arcs** do not yet.

---

## Architecture / Design

### The tension this resolves

The road needs two interpolation behaviours **on the same primitive**:

| Quantity | Used for | Needs | Why |
|----------|----------|-------|-----|
| `offset`, `scale` (lateral) | centre-stripe isoline | **affine** (screen-linear) | the `<`/`>`-kink fix — `feedback_quad_diagonal_artifact.md` |
| `s` (longitudinal) | **dash phase** | **perspective-correct** | dashes must compress toward the horizon |

WebGL1 / GLSL ES 1.00 gives **one `w` for all varyings** and has **no `noperspective`** qualifier.
With per-strip quads we never hit this: each 0.5 m strip is so short that the dash boundary just
lands at a quad edge, which is already perspective-projected. Collapse a straight to one quad and
only the 4 corners are projected — the interior `s` must be reconstructed.

### The resolution — interpolate `(s/cz, 1/cz)`, divide

Standard perspective-correct interpolation: for a quantity `f` that is **affine in eye space**, both
`f/cz` and `1/cz` are **affine in screen space**, so interpolating both linearly (which `w = 1`
already does) and dividing recovers `f` exactly:

```
            interp( s / cz )
   s  =  ───────────────────        (the CAMERA_DEPTH factors cancel)
            interp( 1 / cz )
```

We already pass `v_scale = CAMERA_DEPTH/cz ∝ 1/cz`. Add **one** varying `v_sScaled = s · scale
∝ s/cz`. The fragment shader divides:

```glsl
float s = v_sScaled / v_scale;   // perspective-correct arc length, EXACT for a straight
```

**Why it's affine — the proof for *this* projection.** The road is the plane `y = 0`. Project an
eye-space point `(cx, cy, cz)` to `X = CD·cx/cz`, `Y = CD·cy/cz` (`CD = CAMERA_DEPTH`, `w = 1`). For
any plane `a·cx + b·cy + c·cz = d`, substituting `cx = X·cz/CD`, `cy = Y·cz/CD` and solving gives

```
   1/cz = (a/(d·CD))·X + (b/(d·CD))·Y + c/d      → affine in screen (X, Y), exactly.
```

On a straight, `s` is linear along the road and world→eye is a rigid motion, so `s` is affine in eye
space ⇒ `s/cz` is affine in screen space too. Affine functions survive barycentric interpolation, so
the division is **exact at every pixel** — not an approximation.

### Worked example (concrete numbers — verified)

Camera on the centreline at arc-length `s_cam = 5 m`, height 2 m, looking +Z; `CD = 1/tan 75° =
0.26795`. A straight spans a near corner at depth `cz = 10` (`s = 15`) and a far corner at `cz = 40`
(`s = 45`):

```
 corner   cz   s     ndc_y      scale = CD/cz (=B)   s·scale (=A)
 near     10   15   −0.05359      0.026795             0.401924
 far      40   45   −0.01340      0.006699             0.301443
```

Take the pixel at the **screen midpoint** (affine average of the corners), `ndc_y = −0.03349`:

```
 interp B = (0.026795 + 0.006699)/2 = 0.016747   →  cz = CD/B = 16.0   (NOT 25 = world avg!)
 interp A = (0.401924 + 0.301443)/2 = 0.351683
 reconstructed  s = A / B = 21.0 m   ✓   (true s = s_cam + cz = 5 + 16 = 21.0)

 NAIVE affine s = (15 + 45)/2 = 30.0 m   ✗   — off by 9 m at one pixel
```

The screen middle of a 10→40 m span sits at depth **16**, not 25 — that *is* the perspective
compression. The division nails `s = 21`; interpolating `s` directly would misplace the dash by 9 m.

### The lateral stripe is *also* exact (no regression)

A straight's centreline and edges are straight lines in 3D → straight lines on screen. So
`offset = ndc_x_vertex − ndc_x_centre` is the difference of two screen-linear functions ⇒ **affine ⇒
exact** under `w = 1` interpolation. And `scale = CD/cz` is affine in screen space (shown above) ⇒
exact. The stripe isoline `|offset| = 0.1·scale` is then an exact linear relation between two exact
affine varyings — **the fragment shader is unchanged for the stripe and stays kink-free.** For a
straight, `offset = ±TRACK_HALF_WIDTH · scale` at the edges (`offset/scale ≡ 4`, constant), confirming
the geometry.

### Why not `w = cz` (rejected)

The "real" GPU divide (`gl_Position.w = cz`) would interpolate **everything** perspective-correctly,
giving `s` for free — but it would force `offset` and `scale` to perspective-correct interpolation
too, **re-introducing the `<`/`>` kink** the codebase already fixed, and a single long quad makes the
diagonal seam span the *entire* straight (worst case). Blocked by the `w = 1` invariant
(`feedback_dash_stripe_projection.md`, `feedback_quad_diagonal_artifact.md`). The division trick
gives perspective-correct `s` *while keeping* affine `offset` — the best of both.

### The merge (proposed shape)

```
Visible region, player → forward:   [ arc ][ ─────── straight run ─────── ][ arc ]…
emit:                                per-strip quads │  ONE quad (2 tris)  │ per-strip quads
                                                     ▲ near edge = player  ▲ far edge = run end
draw order (painter's): farthest-START segment first, then nearer — same far→near rule as today.
```

A straight run = a contiguous span of samples with `curvature == 0`. The arc portions keep today's
per-strip tessellation (they genuinely curve). Clip, far-extent, and ordering are now **decided** —
near-clip via `sample()` (Q3), far-extent = `VIEW_DISTANCE`, draw order = a no-op for the planar road
(kept far→near as a hedge). See the Decision block and the resolved Open Questions.

---

## Implementation Plan

Phased so the **shader change is validated against ground truth before the geometry changes** —
matching the build-order rule (each step independently testable).

### Phase 1 — Shader-side dash, geometry UNCHANGED

Keep per-strip quads. Replace the baked `dashed` attribute with the perspective-correct `s` varying
and compute the dash per pixel. Because the per-strip geometry is already perspective-correct, the
shader-reconstructed `s` must agree with each strip's arc-length **at the vertices** — this is the
ground-truth test of the reconstruction in isolation.

1. `vertex_buffer`: drop `dashed`; emit `s · scale` in its slot (stride stays 5 floats — see layout).
2. Vertex shader: replace `a_dashed`/`v_dashed` with `a_sScaled`/`v_sScaled`; pass through.
3. Fragment shader: `float s = v_sScaled / v_scale;` then branchless dash phase (below). Keep the
   `inStripe` line byte-for-byte.
4. **Test gate ✓ PASSED (2026-06-06):** centre line reads `dash–gap–dash`, 1 m on / 1 m off,
   world-anchored, perspective-compressed toward the horizon — visually equivalent to the baked
   version. The `s = sScaled/scale` reconstruction matches grid-point arc-lengths (FACT A residual 0).

### Phase 2 — Merge straight runs into single quads

> **Mechanism (shipped 2026-06-06): the merge lives in the *sample table*, not in run-detection.**
> `integrate_track` pushes **one `TrackPoint` per `Straight` segment** (arcs still step), so
> `vertex_buffer` walking consecutive sample *pairs* draws a straight as one quad and an arc as many —
> no `curvature == 0` scan. Built in three increments, render-identical until the last: (1) `sample()`
> arc-length binary search, (2) `vertex_buffer` pair-walk + `VIEW_DISTANCE` (`DRAW_DISTANCE` retired,
> dead `vertex_count()` removed), (3) sparse `integrate_track`. A follow-up `NEAR_PLANE` fix removed a
> near-edge-cull flash — see "Shipped" below.

5. **Constant split (decided):** add `VIEW_DISTANCE: f32` m (init `48.0`); retire `DRAW_DISTANCE`
   (derive `⌈VIEW_DISTANCE / SEGMENT_LENGTH⌉`).
6. **`integrate_track`:** one `TrackPoint` per straight segment, **plus an explicit final track-end
   sample** — without it the demo's closing `Straight(1000 m)` emits a start with no closing sample and
   **the road the player drives disappears**. Arc stepping unchanged.
7. **`sample(s)` rewrite (Q2/Q3):** the table is non-uniform, so the O(1) `s / SEGMENT_LENGTH` index is
   invalid — look up by `arc_length` (binary search), interpolate
   `t = (s − a.arc_length)/(b.arc_length − a.arc_length)` (exact on straights). `sample()` also serves
   the near/far clip (Q3).
8. **`vertex_buffer`:** walk consecutive pairs overlapping `[player, player + VIEW_DISTANCE]`, clamping
   the boundary pairs via `sample()` (near → `player`; far → `min(run_end, player + VIEW_DISTANCE)`).
   Emit **far→near** (occlusion no-op today per the painter proof, kept as a zero-cost hedge). Carry
   per-corner `s`/`scale` so `s·scale` is exact at the 4 corners. Edge-alignment is now free (adjacent
   quads share a boundary sample).
9. **Rewrite the FACT B painter test** (`visible_window_stays_a_simple_arc`) over an arc-length window —
   it currently assumes uniform sampling. (The FACT A test survives the `sample()` rewrite.)
10. **Test gate ✓ PASSED (2026-06-06):** straights render as **one quad**
    (`straight_window_emits_a_single_quad` → 1 quad / 30 floats; arc → 62 quads), joins clean, dash
    perspective-correct; `cargo test` 10/10, `tsc` clean, visual cleared. A near-edge-cull flash
    surfaced here and was fixed — see "Shipped".

### Phase 3 — Raise `VIEW_DISTANCE` (deferred — needs arc LOD)

The split makes a long view **free on straights** but `∝ VIEW_DISTANCE` on arcs (still tessellated at
`SEGMENT_LENGTH`), so raising it far is gated on distance-adaptive arc tessellation (a non-goal here).

9. Once arc LOD exists, raise `VIEW_DISTANCE`; straights extend toward the horizon at no vertex cost
   while distant arcs coarsen instead of exploding.
10. **Test gate:** a long straight (the demo's `Straight(1000 m)`) draws to the vanishing point with
    one quad; raising `VIEW_DISTANCE` adds **zero** vertices on straights and only LOD-bounded
    vertices on arcs.

---

## Shipped (2026-06-06)

Phases 1 & 2 are **done and verified** (10/10 `cargo test`, `tsc` clean, visual cleared). Phase 3
remains deferred (gated on arc LOD). What landed: shader-side dash via the perspective-correct
`s = sScaled/scale` varying (Phase 1); `VIEW_DISTANCE`/`SEGMENT_LENGTH` split with `DRAW_DISTANCE`
retired and dead `vertex_count()` removed; arc-length `sample()`; sparse `integrate_track`; the
pair-walk in `vertex_buffer`. Empirical merge: straight window = **1 quad (30 floats)** vs the old 96
quads; arc window = 62 quads.

**The near-edge-cull flash (post-merge fix).** The merge made the per-quad cull catastrophic: per-strip
it dropped a 0.5 m sliver, but a merged straight is **one quad**, so when its near edge's depth fell
below the `cz < 1e-4` cull threshold the whole road vanished for that frame — a flash ~1 in 5000 frames
(≈ once per 80 s). Trigger: `w_lo` at the first grid point ahead had `cz = 0.5 − (position mod 0.5)`,
which collapses to ~0 just before each 0.5 m boundary. **Fix:** start drawing at a `NEAR_PLANE = 0.25 m`
clip (`w_lo = position + NEAR_PLANE`); on a straight `Δθ = 0`, so the near corner's `cz ≡ NEAR_PLANE`
exactly — position-independent, structurally un-cullable. Regression guard:
`no_empty_frames_while_on_track` drives the whole track at 60 fps and asserts the buffer is never empty
mid-track (it deterministically re-hits the pre-fix failure frames at 542.0 / 1036.5).

**Edge cases / known limitations.**
- *All-or-nothing per-quad cull.* A quad is skipped if **any** corner has `cz < 1e-4`. Harmless on the
  planar straight (all corners `cz > 0`), but it is why a merged quad needs the near-plane guard.
- *Sharp-arc inner near-corner.* On an arc the inner near corner has
  `cz ≈ NEAR_PLANE − HALF_WIDTH · sin(κ · NEAR_PLANE)` (≈ 0.15 at the demo's κ = 0.1 — fine). A very
  sharp imported-polyline arc (large κ) could push it under the cull threshold, but arcs are
  **per-strip**, so that drops a sub-screen 0.25 m sliver, never the whole road — graceful, not a flash.
  Revisit only if sharp tracks are imported.

---

## Requirements

### Functional

- [ ] The centre dash renders `dashed–gap–dash`, **1 m on / 1 m off**, identical period to today
      (`RUMBLE_LENGTH · SEGMENT_LENGTH`).
- [ ] The dash is **world-anchored** — it does not slide as the player advances (matches the current
      `Dashed::from(absolute s)` behaviour).
- [ ] The dash is **perspective-correct** — dashes compress toward the horizon.
- [ ] A `SegmentKind::Straight` run within the visible region renders as **one quad** (2 triangles).
- [ ] Arcs are unchanged (per-strip tessellation).
- [ ] The lateral centre stripe stays centred and straight (no `<`/`>` kink) on the merged quad.

### Non-functional

- [ ] No new JS/npm libraries. Raw WebGL1 only.
- [ ] **`gl_Position.w = 1.0` preserved** — affine varyings → stripe fix intact.
- [ ] No `if/else` in the fragment shader — `step`/`mix`/`floor`/`mod` only.
- [ ] Vertex stride stays **5 floats / 20 bytes** (the `dashed` slot becomes `s·scale`).
- [ ] No per-frame Rust allocation beyond the existing `vertex_buffer` `Vec` (re-use capacity).
- [ ] **`VIEW_DISTANCE` (metres) and `SEGMENT_LENGTH` (metres) are the two independent knobs**; the
      strip count is derived `⌈VIEW_DISTANCE / SEGMENT_LENGTH⌉`, not a hand-picked `DRAW_DISTANCE`.
      Init `VIEW_DISTANCE = 48 m` → zero behaviour change at adoption.

---

## Non-goals

- Merging **near-straight arcs** (tiny κ from a polyline import). Only exact `curvature == 0` merges;
  see Open Questions.
- Merging **arcs** into fewer quads (e.g. adaptive tessellation by screen-space error). Separate task.
- Changing the camera, steering, vehicle road-coords, or roadside objects.
- Touching the lateral stripe maths — it is already exact and stays untouched.
- Anti-aliasing the dash at the horizon beyond what Phase 1 needs (see Open Questions).

---

## Open Questions

> These are the points to consolidate **before** implementation — the reason this RFC exists.

- **Exact-straights only.** Run detection is `curvature == 0`. A polyline-imported "straight" is
  `Arc{tiny κ}` (`polyline-to-track.md`), so it will **not** merge. Acceptable for the hand-authored
  demo (explicit `Straight`s). Do we want a `|κ| < ε` merge threshold later, and where does it live?
  - **Answer:** For `polyline-to-track.md`, it should be polyline decoder's responsibility (SOLID) that a tiny `|k|` shall be round down to `Straight` if under certain threshold.

- **Detect-from-samples vs. retain-segment-spans.** The sample table (`Vec<TrackPoint>`) has lost the
  segment structure; Phase 2 recovers runs by scanning `curvature == 0`. The alternative is for
  `Engine` to keep the original `TrackSegment` spans and merge from those. Which is cleaner?
  - **Answer:**: Instead of for-loop access via `Engine::sample()` method. It's better to changes existing function, `integrate_track`, that decides whether to stepping (`for step in 0..steps`) or just push a larger `TrackPoint`. It will be simpler.
  - Also don't forget to fixes `sample` accordingly.
- **~~Far extent of a straight quad / `DRAW_DISTANCE` redefinition.~~ RESOLVED 2026-06-06 (Tiger).**
  Split into `VIEW_DISTANCE` (metres, far-extent) + `SEGMENT_LENGTH` (arc granularity, unchanged); a
  straight's far edge = `min(run_end_s, player_s + VIEW_DISTANCE)`; `DRAW_DISTANCE` retired (derived).
  See **Decision → Decided 2026-06-06**.
  - *Deferred sub-question:* distance-adaptive arc tessellation (LOD) — needed before `VIEW_DISTANCE`
    can be raised far without over-tessellating distant (sub-pixel) arcs.
- **Near clip.** The first quad's near edge starts just ahead of the player (today: `first_idx =
  ⌊s/SEG⌋ + 1`). A merged straight whose run starts *behind* the player must clip its near edge to the
  player, not the segment start. Confirm the rule. 
  - **Answer:**: Sure, I think `sample` should does this job. 
- **~~Painter's order with mixed quad sizes.~~ RESOLVED 2026-06-06 (friend).** Proven a **non-issue**:
  every road corner is at `y = 0`, so `cy ≡ −2` and `ndc_y = −2·scale` — one screen row ↔ one `cz`
  (the planar road projects injectively). Two strips can share a pixel **only** at a true ground
  self-crossing, where their `cz` is *equal* — unorderable by painter's order *or* a depth buffer (it
  would z-fight). So draw order never affects occlusion, **independent of quad size** — mixed
  straight/arc quads are fine. Regression guard: `planar_road_needs_no_depth_buffer` in `lib.rs`
  (FACT A, general; FACT B, window-specific: sweep `κ·VIEW_DISTANCE < 2π`). Both pass on the current build.
  - **Keep emitting far→near anyway** — zero cost, and a forward-compatible hedge for when height
    geometry (roadside objects, hills) leaves `y = 0` and makes occlusion real (the proof then expires).
  - *Test caveat under Q2:* the **FACT B** test indexes the table (`96 indices = 48 m`) → breaks on the
    non-uniform table; rewrite it over an arc-length window. The **FACT A** test probes by continuous
    `sample(s)` → survives once `sample()` is rewritten. The *conclusion* is sampling-agnostic regardless.
  - *Phase 3 note:* raising `VIEW_DISTANCE` past `2π/κ ≈ 63 m` voids FACT B's bound (the window can self-
    cross); FACT A is unaffected, so the conclusion still holds — only FACT B's test needs a new bound.
- **Precision of `floor(s)` at large `s`.** The fragment shader is `mediump`. `floor(s/PERIOD)` for
  `s` in the hundreds of metres loses integer precision in mediump. **Mitigation (recommended):** pass
  `s` relative to an origin that is a whole number of **full dash periods** (`2·PERIOD`) below the
  quad's near `s`; subtracting an even number of half-periods preserves the dash parity, so the
  fragment can `mod(floor(s_rel/PERIOD), 2.0)` with a small, bounded numerator — no add-back needed.
  Otherwise promote the dash maths to `highp`. Which?
  - **Answer:**: As per your recommendation.
- **Horizon aliasing.** Sub-pixel `floor(s)` dashes shimmer near the vanishing point (procedural
  moiré). Options: `fwidth`-based `smoothstep` AA, fade the dash to solid/grey beyond a screen-space
  threshold, or accept it for the PoC. *(This is the one genuinely under-researched corner — leave it
  open rather than over-solve.)*
- **Composition with Arch C.** Under `static-track-buffer.md` the dash maths is **identical** (the
  vertex shader computes `scale` there too), so this technique is a prerequisite for merging in either
  architecture. Should Phase 1's shader land in a form that drops straight into the Arch C shader?
  - **Answer:**: Not yet, let's not worries about Arch C. `static-track-buffer.md` will be started after this task is success.

---

## Constraints

- **Keep `gl_Position.w = 1.0`.** Never switch to `w = cz` — it breaks the stripe `offset`
  interpolation and WebGL1 has no `noperspective` escape hatch.
  (`feedback_dash_stripe_projection.md`, `feedback_quad_diagonal_artifact.md`.)
- **No `if/else` in the fragment shader** — `step`/`mix`/`floor`/`mod` only.
  (`feedback_shader_branching.md`.)
- **`offset` stays in NDC space** — the merged quad must keep `v_offset = ndc_x − ndc_x_centre`, not
  raw world X. (`feedback_dash_stripe_projection.md`.)
- **Vertex Z / `s` stays absolute world-space** in the buffer; the relative-origin precision trick (if
  used) is a *fragment-shader* convenience, not a buffer change. (`feedback_vertex_z_absolute.md`.)
- **No stubs on removal.** Dropping the `dashed` attribute removes every trace — Rust emit, the
  `a_dashed`/`v_dashed` GLSL declarations, the JS `bindAttr` + `this.loc.a_dashed`, and the layout
  comments. (`feedback_collaboration_session_20260604.md`.)
- **Module placement** of any new run-detection helper is Tiger's call — ask before writing it.
  (CLAUDE.md "Ask before deciding module placement".)

---

## Sub-tasks

### 1. Fragment shader — dash from perspective-correct `s` (Phase 1)

```glsl
precision mediump float;            // see Open Questions: may need highp, or relative-s trick

varying float v_sScaled;            // s · scale  (∝ s/cz)  — affine in screen space
varying float v_offset;             // ndc_x − ndc_x_centre — unchanged
varying float v_scale;              // CAMERA_DEPTH / cz (∝ 1/cz) — unchanged

const float DASH_PERIOD = 1.0;      // = RUMBLE_LENGTH(2) · SEGMENT_LENGTH(0.5) m — keep in sync

void main() {
    gl_FragColor = vec4(0.43, 0.43, 0.43, 1.0);              // asphalt

    float s = v_sScaled / v_scale;                          // perspective-correct, EXACT on a straight
    // Parity matches today's Dashed::Yes ⟺ floor(s/PERIOD) even (derivation below).
    float dashOn  = 1.0 - mod(floor(s / DASH_PERIOD), 2.0); // 1.0 on a dash, 0.0 in a gap
    float inStripe = step(abs(v_offset), 0.1 * v_scale);    // unchanged
    gl_FragColor = mix(gl_FragColor, vec4(1.0), dashOn * inStripe);
}
```

**Parity derivation** (must match the current baked flag, `lib.rs:42`):
today `Dashed::Yes ⟺ (⌊s/SEG⌋ / RUMBLE) % 2 == 0`. With `SEG = 0.5`, `RUMBLE = 2`,
`⌊⌊s/0.5⌋/2⌋ = ⌊s⌋` (checked: `s=0.7→0`, `s=1.2→1`, `s=0.9→0`), so `Dashed::Yes ⟺ ⌊s/1.0⌋ even`
⟺ `mod(floor(s/PERIOD),2.0) == 0` ⟺ `dashOn == 1.0`. ✓

### 2. Vertex buffer layout (Phase 1 — stride unchanged)

```
FLOATS_PER_VERTEX = 5   (stride 20 bytes — unchanged)
index 0  ndc_x      pre-projected screen X            (unchanged)
index 1  ndc_y      pre-projected screen Y            (unchanged)
index 2  sScaled    s · scale  (∝ s/cz)               ← was `dashed`
index 3  offset     ndc_x − ndc_x_centre              (unchanged)
index 4  scale      CAMERA_DEPTH / cz                 (unchanged)
```

Rust `emit` (sketch — Phase 1, per existing strip):

```rust
// `scale` is already returned by cam.project(); `s_vertex` is s_bottom for the near
// corners and s_top for the far corners (today's Dashed::from(s_bottom) used one value
// per strip; per-vertex s is strictly more correct and required for the merge).
let mut emit = |(x, y, scale): (f32, f32, f32), center_x: f32, s_vertex: f32| {
    buf.extend_from_slice(&[x, y, s_vertex * scale, x - center_x, scale]);
};
```

### 3. JS binding (`webgl.ts`) — rename one attribute (Phase 1)

Replace the `a_dashed` attribute (declaration, `this.loc.a_dashed`, `bindAttr(this.loc.a_dashed, 2)`)
with `a_sScaled` at the **same** field index 2. Stride, all other binds, and the draw call are
unchanged. Per "no stubs on removal," delete every `dashed`-named trace.

### 4. Merge via sparse samples + pair-walk (Phase 2 — my read of Tiger's Q2/Q3, confirm)

```rust
// integrate_track: one TrackPoint per Straight segment + an explicit FINAL track-end sample
//                  (else a trailing straight has no closing sample). Arcs still step. Sparse table = merge.
// sample(s):       look up by arc_length (binary search), NOT s/SEGMENT_LENGTH; interpolate
//                  t = (s − a.arc_length)/(b.arc_length − a.arc_length). Exact on straights. Serves clip (Q3).
// vertex_buffer:   walk consecutive sample pairs (a,b) overlapping [player, player+VIEW_DISTANCE]:
//   near_s = max(a.arc_length, player)                 // Q3 near-clip via sample()
//   far_s  = min(b.arc_length, player + VIEW_DISTANCE)
//   emit quad( sample(near_s), sample(far_s) )         // straight → 1 big quad; arc → many small
//   carry per-corner (s, scale) so s·scale is exact at the 4 corners.
//   emit far→near — occlusion no-op today (planar proof), kept as a hedge for future height geometry.
```

---

## Current state (before this task)

```
lib.rs:    vertex_buffer() emits DRAW_DISTANCE=96 per-strip quads/frame, layout
           [ndc_x, ndc_y, dashed, offset, scale]; dash baked via Dashed::from(s_bottom).
webgl.ts:  pass-through vertex shader; fragment paints white where v_dashed && near-centre.
           getContext("webgl") → WebGL1 / GLSL ES 1.00 (no `noperspective`).
```

Confirmed from `lib.rs:30–255` and `webgl.ts:22–243`.

---

## References

| Topic | File / URL |
|-------|-----------|
| Architecture B (project-in-Rust), pass-through shader — the base this builds on | `.claude/tasks/curved-road.md` |
| Architecture C (static VRAM + project in shader) — composes with this; win #3 | `.claude/tasks/static-track-buffer.md` |
| Polyline import emits tiny-κ "straights" → why merge is exact-only | `.claude/tasks/polyline-to-track.md` |
| `w=1` / affine interpolation keeps the stripe isoline straight | `memory/feedback_dash_stripe_projection.md`, `memory/feedback_quad_diagonal_artifact.md` |
| No `if/else` in GLSL — `step`/`mix`/`floor`/`mod` only | `memory/feedback_shader_branching.md` |
| `s` / vertex Z stays absolute world-space in the buffer | `memory/feedback_vertex_z_absolute.md` |
| Track data model, coordinate conventions, `Dashed::from`, projection math | `track.rs`, `camera.rs`, `consts.rs` |
| Perspective-correct interpolation (interpolate `f/w`, `1/w`, divide) | standard rasterisation result; worked above for this projection |
