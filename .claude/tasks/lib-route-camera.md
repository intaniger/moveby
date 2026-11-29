# Task: lib-route-camera — the camera rides the route; the scene sets only its side and height offsets

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Status — implemented (2026-11-29)

Both phases shipped. T3 ✓ 2026-11-28; T4 by Tiger's executive order 2026-11-29, standing T5 deferral —
the two comprehension questions are booked as D24, D25 (§5 of the board). Commits: Phase 1 `944f61a`,
Phase 2 `bbad886`. Gates at every phase: `cargo test` 351×2 (349 base + 3 new − 1 deleted),
`lib-baseline-gate` green with **no bless**, clippy 0, `bun test` 37, `tsc` green, and the `.d.ts`
delta proven against a rebuilt base in BOTH flavors (Phase 1: +`set_camera_offset`; Phase 2:
−`set_paused` −`set_velocity` −`velocity()`, plus the corrected `seek`/`update` docs).

Where the build diverged from the plan: Phase 2's test migration had one straggler the plan did not
name — `lib_test.rs`'s flash-walk `no_empty_frames_while_on_track` drove the playhead through the MOCK's
*default* velocity and never called `set_velocity`, so neither the grep nor the compiler flagged it; it
hung as an infinite `while position < end` loop until re-driven via `seek`. Phase 2's `shape_test`
migrations also learned that `seek` reconciles and arms at the *current* clock, so a seek-placed
playhead arms at τ = 0 — the faithful migration sets `core.position` directly and lets the playing tick
arm at its own τ.

## Summary

Tiger decided: "Camera path and heading MUST be predetermined as route.segments as road.json. Camera's
heading is fixed to the road heading and not to be dynamic per state." The camera block allows only `x`
and `y` (decision 25). The camera's place along the route is the state field `position` (decision 26).
`x` is the offset to the side along the road's right vector, and `y` is the height above the route's
surface (decision 27). Every page has a route (decision 28). Today's camera is the case `x = 0, y = 2`,
so the camera keeps its frame, and `lib-baseline-gate` stays green with **no bless**. This RFC gives
the core two camera offsets that the host sets each frame. It also removes the engine's own velocity,
pause flag and position step, which both apps bypass. The road's draw window, the horizon and the sky
offset stay as they are, because the camera stays on the route. The cost is small: two floats in the
core and one method. The two apps change their per-frame calls when they switch to
moveby (decision 54).

---

## Context

**Today's camera** (`camera.rs:52-72`, through `camera_at`, `core.rs:128-129`):

```
  SIDE VIEW                                        TOP VIEW
     eye ● = C(position) + (0, CAMERA_HEIGHT, 0)      z ▲   forward = T(position) = (sin θ, 0, cos θ)
         │   CAMERA_HEIGHT = 2.0 (base/consts.rs:65)         │  ↗
   ──────●──────── road (it rides the hills)            │ ● eye on the centreline
       C(position)                                      └──────► x
```

**After this RFC**, with the scene's `camera { x = 1.5, y = 2 }` (illustrative numbers):

```
  TOP VIEW at s = position, θ = 30°           C(s) = (10, 0, 50)
     z ▲     ↗ T(s) = (0.50, 0.87)            N(s) = (cos θ, −sin θ) = (0.87, −0.50)
       │   ●  C(s)                             eye.x = 10 + 0.87·1.5 = 11.30
       │     ╲                                 eye.z = 50 − 0.50·1.5 = 49.25
       │      ● eye, 1.5 m to the right        eye.y = C(s).y + 2 = 2
       └──────────► x                          forward = T(s): the road's heading, not the state's
```

- **forward.y = 0 is load-bearing** (`camera.rs:54-61`). The camera stays level: the block has no
  `pitch`. So the depth window analysis of Foundations §9 holds.
- **The road's draw window** is along the route from `position` (`layers/road.rs:60-65`). It stays.
- **The horizon** is the top of the road ribbon seen from the camera (`horizon_ndc_y`, `core.rs:188`).
  It reads the camera through `camera_at`, so a side offset enters by itself.
- **The sky offset** is `−sin θ(position) · SKY_PARALLAX_STRENGTH` (`core.rs:226`). The heading does not
  change with the offsets, so this stays.
- **The clock.** `update(dt)` adds `dt` to `time` and runs the scenery trigger arming — that is all
  (the integrator was removed in Phase 2). `seek` is the ONE way the playhead moves
  (`engine.rs:226`, through `Core::advance`, `core.rs:83`). The apps drive the playhead with `seek`
  today and keep doing so when they switch to moveby (decision 54). This was coupling f in
  [03-coupling.md](~/works/interactive-resume/docs/engine-library/03-coupling.md) — resolved.
- **A similar RFC exists:** `camera-turn-in` (feature board `_index.md` §2, `proposed`, prio 8) moves the eye sideways inside
  `Camera::at`. The scene's `x` now expresses that offset. Extraction-board LC3 asks Tiger what happens to that row.

**Foundations.** §1, §2: the eye moves; the projection does not change. §4: the camera is a road-relative
vehicle again: its state is `(s, x)`, and its world position comes from `sample(s)`, exactly the model
that card describes. §9: the camera stays level. §15: the road's cull window does not change.

---

## Decision

1. **Two offsets in the core.** `Core` holds `camera_x` and `camera_y`, with the defaults `0.0` and
   `CAMERA_HEIGHT`. So a host that never sets them gets today's camera.
2. **One method.** `Engine.set_camera_offset(x, y)`, called each frame by the library with the values
   from `scene.wasm` (`scene-wasm-handoff`). In Stage A and B the apps do not call it.
3. **The eye.** `eye = C(s) + N(s)·x + (0, y, 0)` and `forward = T(s)`, with `s = position`. The side term
   is added only when `x ≠ 0`. So with `x = 0` the eye's `x` and `z` are `C(s)` untouched, bit for bit,
   including the sign of a zero (`feedback_prefer_the_form_that_touches_the_value_least.md`).
4. **No integrator.** Remove `velocity`, `paused`, `set_velocity`, `set_paused` and `velocity()`.
   `update(dt)` keeps only `time += dt` and the trigger arming, for the road-frame object path. The
   studio's pause becomes `update(0)` while paused, so `time` holds, as today.
5. **`seek(s)` stays** as the one way to set `position`. `scene-wasm-handoff` calls it with the state's
   `position` each frame.
6. **The route stays required.** `lib-tagged-track`'s `WIRE_ROUTE` rule stays (decision 28).

---

## Architecture / Design

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **Offsets in the core, eye built in `Camera::at` (chosen)** | two floats | decisions 25–27; today's camera is the default |
| A free pose `(x, y, z, yaw)` from the scene | the road window, the horizon and the sky must follow a free camera | rejected by decision 25 |
| The offsets as a per-sample route field (camera-turn-in's `TrackPoint.offset`) | an authored offset per sample, not per state | the scene's `x` is a ride expression over the state, so it belongs in the core, not in the sample table |
| `y` as a world height | the camera can go under a rising road | rejected by decision 27 |

---

## Implementation Plan

### Phase 1 — the offsets

1. Add `camera_x`, `camera_y` to `Core` with their defaults, and `set_camera_offset(x, y)` (both
   flavors).
2. `Camera::at(point, x, y)` builds the eye as in Decision 3. `camera_at` passes the core's offsets.
   The 14 direct test callers pass `0.0, CAMERA_HEIGHT`: `elevation_test.rs` (1), `scenery_test.rs`
   (5), `text_test.rs` (4), `placed_test.rs` (3), `aspect_test.rs` (1).
3. Tests:
   - `default_offsets_are_todays_camera`: for 1 000 values of `s`, `Camera::at(p, 0.0, CAMERA_HEIGHT)`
     equals today's camera bit for bit.
   - `side_offset_moves_the_eye_along_n`: at θ = 30°, `x = 1.5` moves the eye by `(1.30, 0, −0.75)` within
     1e-6; `forward` is unchanged.
   - `height_offset_rides_the_hill`: on a 10 % slope, the eye is `y` above `C(s).y`.
4. **Test gate (objective):** the three tests green; `lib-baseline-gate` green with **no bless**;
   `cargo test` and `cargo test --no-default-features` green.
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — remove the integrator

1. Remove `velocity`, `paused` and their methods. `update(dt)` keeps `time` and the arming. The
   tests that drove `time` with `set_velocity(0)` drop those calls (`scenery_test.rs`, about 15
   sites). The transport test in `lib_test.rs` dies with its subject.
2. (Changed 2026-11-28, decision 54.) The apps keep interactive-resume's engine until they switch, so they
   do not change here. When they switch (`resume-on-moveby`, `studio-preview`), they call
   `scene.draw(state)`, and the studio's pause holds `time`.
3. Remove those two calls from the baseline script. The digests must not change.
4. **Test gate (objective):** `lib-baseline-gate` green with no bless; `cargo test` (both flavors),
   `bun test` and `tsc --noEmit` green.
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:2`.

---

## Requirements

### Functional

- [x] The camera sits at `C(position) + N(position)·x + (0, y, 0)` and looks along `T(position)`.
- [x] With no offsets set, the camera is today's camera, bit for bit.
- [x] The engine has no velocity, no pause flag and no position step.

### Non-functional

- [x] No bless of the baseline digests in either phase.

---

## Non-goals

- **A pitch or a yaw** for the camera (decision 25).
- **Objects that ride the road**, such as the motorbike. `resume-on-moveby` handles them.
- **Removing `seek` and `time`.** The road-frame object path needs them until `resume-on-moveby`.
- **Who owns the backdrop.** A layer, `backdrop()` (decision 32; `lib-layer-composer`).
- **Limits on `x`.** A scene can put the camera off the road. camera-turn-in's clamp
  (`half_width − VEHICLE_HALF_WIDTH`) is a content rule, not a library rule.

---

## Open Questions

*None.*

---

## Constraints

- **The camera stays level** (Foundations §9 hook, item 1).
- **Touch the value least** (`feedback_prefer_the_form_that_touches_the_value_least.md`): the `x ≠ 0`
  guard keeps `x = 0` bit-exact.
- **LC1** parks this RFC. **LC3**: camera-turn-in moves the eye in the same function; Tiger rules on it.

---

## Sub-tasks

**ST1 — the eye.**

```rust
pub fn at(point: &TrackPoint, x: f32, y: f32) -> Camera {
    let (mut ex, mut ez) = (point.center.x, point.center.z);
    if x != 0.0 {                                   // x = 0 leaves C(s) untouched, bit for bit
        ex += point.right_x() * x;
        ez += point.right_z() * x;
    }
    Camera {
        pos: Vec3 { x: ex, y: point.center.y + y, z: ez },   // y = CAMERA_HEIGHT gives today's bits
        forward: Vec3 { x: point.tangent_x(), y: 0.0, z: point.tangent_z() },
        aspect: 1.0,
    }
}
```

---

## References

| Topic | File / URL |
|-------|-----------|
| Decisions 25–28 | `docs/engine-library/10-decisions.md` |
| The camera | `packages/wasm-engine/src/camera.rs:52-72`; `core.rs:128-129` |
| The window, the horizon, the sky | `core.rs:188, 226`; `layers/road.rs:60-65` |
| The clock, and the apps' per-frame calls | `engine.rs:212-231`; `core.rs:83-95`; `apps/resume/src/lib/engine/EngineCanvas.svelte:624-626`; `apps/studio/components/Preview.tsx:251-253, 268` |
| The tangent and right vectors | `packages/wasm-engine/src/route/track.rs:87-100` |
| A similar offset | `.claude/tasks/camera-turn-in.md`; `_index.md` C9; `_library-extraction.md` LC3 |
| Foundations | `.claude/ENGINE_FOUNDATIONS.md` §1, §2, §4, §9, §15 |
