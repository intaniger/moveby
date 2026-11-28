# Task: Curved Road — Proof-of-Concept

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). RFC lifecycle FSM: CLAUDE.md § "SDLC & RFC Lifecycle". -->

## Summary

The renderer drew a straight corridor using a `worldZ − playerZ` depth approximation that breaks
past ~90° of heading change. This task replaced it with a real-geometry curve model: a centerline
`C(s)` precomputed in Rust, projection done in Rust using `dot(q, forward)` (Architecture B), and
a pass-through vertex shader. The key tradeoff: Rust owns all camera math, so JS passes no camera
uniforms and has no view/projection knowledge — correct layering at the cost of re-projecting every
visible corner on the CPU each frame (addressed by `project-in-shader.md`).

---

## Context

The current renderer draws a straight corridor: every road edge is hardcoded at `±GRASS_EXTENT`
world X. The vertex shader projects using `camRelZ = worldZ − playerZ`, which breaks once the
camera turns with a curve (depth goes non-monotonic past ~90°).

This task replaces that with a real-geometry curve model: a centerline `C(s)` in world space,
a precomputed sample table, and projection done in Rust rather than GLSL.

---

## Decision

Use Architecture B: project world-space corners to NDC in Rust each frame, emit NDC vertices, and
use a pass-through vertex shader. The vertex shader becomes `gl_Position = vec4(ndc, 0, 1)` with no
camera uniforms. Depth is `dot(q, cam.forward)` — correct at any heading. Rust owns `build_camera`
and `project`; JS owns nothing camera-related.

---

## Architecture B — Project in Rust, not in the Shader

Two architectures were considered:

```
Architecture A — project in shader          Architecture B — project in Rust  ◄ CHOSEN
────────────────────────────────            ──────────────────────────────────
WASM emits world-space 3D verts             WASM emits screen-space NDC verts
JS passes view/proj matrix as uniforms      JS passes nothing (no camera uniforms)
Shader: world → camera → NDC               Shader: gl_Position = vec4(ndc, 0, 1)
        (dot products + perspective divide)          pass-through only
```

**Why A fails on curves:**
The current shader computes depth as `camRelZ = worldZ − playerZ`. This is only correct
when the camera looks straight along world +Z. On a curve with κ=0.05 over 30 m,
the road turns Δθ = κ·L = 1.5 rad ≈ 86°. Past ~90°, `worldZ` stops increasing
monotonically — far strips get a *smaller* `worldZ − playerZ` than near strips,
depth inverts, and the road visually folds back on itself.

**Why B is correct:**
Real depth is `dot(q, cam.forward)` — the component of `q` along the camera's actual
look direction, regardless of heading. This stays correct at any angle. The camera basis
(`forward`, `right`, `up`) lives in Rust where it has access to the track sample table.
Moving it into a GLSL uniform matrix would work, but then JS owns camera math that
depends on Rust-side track data — wrong layering. Rust owns it all.

**The key consequence:** changes to the vertex buffer format and the vertex shader
are a matched pair and **must land in the same commit** (sub-tasks 3 + 4).

---

## Implementation Plan

Steps in dependency order. Each step has a concrete test gate before moving on.

### Phase 1 — Track table (Rust only, invisible)
1. Add `Vec2`, `Vec3`, `TrackSegment`, `SegmentKind`, `TrackSample` types to `lib.rs`
2. Implement `build_track_samples(segments, ds) -> Vec<TrackSample>` using exact closed-form
   arc formula (not numerical integration)
3. Implement `Engine::sample(s) -> &TrackSample` — linear interpolation between table entries
4. Wire `Engine::new()` to call `build_track_samples` with a pure-straight track
5. **Test gate:** unit test — quarter-circle `κ=0.1, L≈15.71 m` must end at `(10, 10)` ±0.01 m

### Phase 2 — Vertex buffer reads the table (old shader, small-angle arc)
6. Change `vertex_buffer()` to compute left/right edges from `sample.center ± sample.right × HALF_WIDTH`
   instead of hardcoded `±GRASS_EXTENT`; keep emitting `[worldX, worldZ, dashed]` unchanged
7. Set track to `[Straight(20 m), Arc{κ=0.01, L=10 m}, Straight(20 m)]` → Δθ ≈ 6°
8. **Test gate (visual):** road bends ~6° rightward; stripes and rumble pattern intact

### Phase 3 + 4 — Move projection to Rust + pass-through shader (one commit)
9.  Add `Camera` struct and `build_camera(track, s, height, back) -> Camera` to `lib.rs`
10. Add `project(world: Vec3, cam: &Camera, fov_y: f32) -> Option<(f32, f32)>` to `lib.rs`
11. Change `vertex_buffer()` to call `build_camera` once per frame, then `project` per corner;
    emit `[ndc_x, ndc_y, u, parity, depth]` — stride stays 5 floats
12. Update vertex shader to pass-through; drop all camera uniforms from JS;
    rebind attributes to new layout; fix fragment shader `if/else` → `step()/mix()`
13. **Test gate:** 6° arc must look visually identical to Phase 2
14. Switch to `Arc{κ=0.05, L=30 m}` (~86°) — must curve without depth inversion or folding

---

## Requirements

### Functional

- [ ] Road centerline follows a configurable arc in world space (not a screen-space shift).
- [ ] Road edges (`left = center − right × half_width`, `right = center + right × half_width`)
      are derived from the true tangent/normal at each sample point.
- [ ] Perspective projection is computed in Rust using a real camera basis
      (`forward`, `right`, `up`); depth = `dot(q, forward)`.
- [ ] The vertex shader becomes a pass-through (`gl_Position = vec4(ndc, 0, 1)`);
      no camera math in GLSL.
- [ ] A small-angle arc (~6°) renders without visual glitches using the old shader
      (validates data model before touching the shader).
- [ ] After the shader swap, the same 6° arc renders identically — confirms Arch B is correct.
- [ ] A large-angle arc (~86°, κ=0.05 over 30 m) renders without depth collapse or inversion.

### Non-functional

- [ ] No new JS/npm libraries. Raw WebGL only.
- [ ] No per-frame allocation in Rust (re-use `Vec` capacity between frames).
- [ ] Vertex buffer stride stays at 5 floats (20 bytes) — layout changes, size does not.

---

## Non-goals (PoC scope)

- Clothoid / `CurvatureRamp` transitions between straight and arc — deferred to a later sprint.
- Vehicle road-relative coordinates (`s`, `lateral`) — deferred.
- Roadside object placement — deferred.
- Hill geometry (non-zero Y on centerline) — deferred.
- Track editor or spline authoring — deferred indefinitely.

---

## PoC Limitations (intentional simplifications)

These are deliberate constraints that make the PoC simpler and faster to implement.
Remove them in a later sprint, not here.

- **Camera always rides on the road centerline** — `lateral = 0` at all times.
  Camera position is purely `C(s) + up × height − tangent × back_dist`.
  No lateral offset parameter in `build_camera`. This eliminates one degree of
  freedom and means the camera and the road share the same `s` position exactly.

- **No steering input** — the player advances along `s` at constant velocity.
  `Engine::update(dt)` just does `s += velocity * dt`. No left/right movement.

- **Camera heading = road tangent** — camera `forward` is locked to `tangent(s)`,
  not a lookahead direction. Simpler construction; may feel jerky on sharp curves,
  which is acceptable for PoC validation.

---

## Constraints

- **Architecture B only**: project in Rust, not in the shader. Never add a view/proj matrix
  uniform to GLSL. (See `docs/real-curved-road-plan.md`.)
- **Sub-tasks 3 and 4 must land in the same commit**: vertex buffer format and shader attribute
  declarations are a matched pair — splitting them produces a non-compiling intermediate.
- **GLSL fragment shader**: no `if/else` — use `step()`/`mix()` only.
  (See `feedback_shader_branching.md`.)
- **No stubs on removal**: when a uniform/attribute/field is dropped, remove every trace
  (declaration, binding, JS type, layout comment). (See `feedback_collaboration_session_20260604.md`.)

---

## Sub-tasks

### 1. Add `TrackSample` table to `Engine` — Rust only, no visual change

New types in `lib.rs`:
```rust
struct Vec2 { x: f32, z: f32 }
struct Vec3 { x: f32, y: f32, z: f32 }

enum SegmentKind {
    Straight,
    Arc { curvature: f32 },            // κ = 1/R; κ>0 = right turn
    // CurvatureRamp deferred
}
struct TrackSegment { length: f32, kind: SegmentKind }

struct TrackSample {
    s: f32, center: Vec3, heading: f32,
    tangent: Vec2, right: Vec2,
    curvature: f32, half_width: f32,
}
```

New function: `build_track_samples(segments, ds) -> Vec<TrackSample>`

Integration formulas (exact closed form for constant-κ arc):
```
Straight:  x(s) = x₀ + sin(θ₀)·s,   z(s) = z₀ + cos(θ₀)·s
Arc κ≠0:   θ(s) = θ₀ + κ·s
           x(s) = x₀ + (cos θ₀ − cos(θ₀+κs)) / κ
           z(s) = z₀ + (sin(θ₀+κs) − sin θ₀) / κ
```

`Engine::new()` builds a pure-straight track for now (zero visual change).

**Test gate:** unit test a quarter-circle.
`κ=0.1, length=π/(2·0.1)≈15.71 m`, start at origin → must end at `(10, 10)` within 0.01 m.

---

### 2. `vertex_buffer()` reads the sample table

Replace hardcoded `±GRASS_EXTENT` with sampled edge positions:
```rust
let near = self.sample(s_near);
let far  = self.sample(s_far);
let left_near  = near.center + Vec3{..} - near.right * HALF_WIDTH;
let right_near = near.center + Vec3{..} + near.right * HALF_WIDTH;
// ... emit [worldX, worldZ, dashed] as today (format unchanged)
```

Track for this step: `[Straight(20), Arc{κ=0.01, len=10}, Straight(20)]`
→ total turn Δθ = 0.1 rad ≈ 6°. Small enough that the old `worldZ−playerZ` shader
still approximates depth correctly.

**Test gate (visual):** road bends ~6° rightward on screen. Stripes and rumble pattern intact.

---

### 3 + 4. Move projection to Rust + pass-through shader (one commit)

**New Rust types:**
```rust
struct Camera { pos: Vec3, right: Vec3, up: Vec3, forward: Vec3 }
```

**New Rust functions:**
- `build_camera(track, s, lateral, height, back, lookahead) -> Camera`
- `project(world: Vec3, cam: &Camera, fov_y: f32) -> Option<(f32, f32)>`
  returns `(ndc_x, ndc_y)` or `None` if behind camera.

**New vertex buffer layout** (stride still 5 floats):
```
old: [worldX, worldZ, dashed, _, _]    (3 used, 2 padding... or check actual layout)
new: [ndc_x,  ndc_y,  u,      parity, depth]
```

**Vertex shader** becomes:
```glsl
attribute float a_ndcX;
attribute float a_ndcY;
attribute float a_u;
attribute float a_parity;
attribute float a_depth;
void main() {
    gl_Position = vec4(a_ndcX, a_ndcY, 0.0, 1.0);
    v_pos    = a_ndcX;
    v_parity = a_parity;
}
```

**JS cleanup** (same commit):
- Drop uniforms: `u_playerZ`, `u_cameraHeight`, `u_cameraDepth`.
- Rebind attributes to new layout.
- Fragment shader: replace `if/else` with `step()`/`mix()`.

**Test gate:** re-render the 6° arc from sub-task 2. Must be visually identical.
Then switch to `Arc{κ=0.05, len=30}` (~86°) — road must curve without depth inversion.

---

## Current vertex buffer layout (before this task)

```
FLOATS_PER_VERTEX = 3
layout: [worldX, worldZ, dashed]
stride: 12 bytes
```

Confirmed from `lib.rs:54` and `webgl.ts:295–320`.

---

## Open Questions

- **Clothoid transitions** — `CurvatureRamp` between straight and arc is deferred; how should the
  `SegmentKind` enum grow and when? See `feedback_build_order_real_curve.md`.
- **Vehicle road-relative coordinates** — `{ s, lateral, speed }` representation is deferred;
  where in the architecture does steering input enter?

---

## References

| Topic | File |
|-------|------|
| Full implementation plan with rationale | `docs/real-curved-road-plan.md` |
| Why project-in-Rust (Arch B), not in shader | `memory/project_road_curve_architecture.md` |
| Track data model, coordinate conventions | `memory/project_track_data_model.md` |
| Closed-form arc integral derivation | explained in session; see `reference_asam_opendrive.md` |
| Feedback: no if/else in GLSL | `memory/feedback_shader_branching.md` |
| Feedback: build order (arcs → clothoids) | `memory/feedback_build_order_real_curve.md` |
