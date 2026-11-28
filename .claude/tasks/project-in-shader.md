# Task: Project in the Shader — Move the Camera Dot-Product from WASM to GLSL

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). RFC lifecycle FSM: CLAUDE.md § "SDLC & RFC Lifecycle". -->

## Status (2026-07-19 — road + field RE-APPLIED with a near-clip fix; all 4 passes now GLSL-projected, uncommitted)

**Update (same day, later):** road + field were re-applied on top of the committed scenery-only slice
(`5e02de5`), this time WITH the root cause of the two bug reports (s≈522/523, s≈1018/1048-1055) fixed.
Investigated in an isolated worktree against the ORIGINAL 4-pass stash (the exact state Tiger tested
when he found the bugs) rather than the reverted CPU-projected tree — the s≈522 "torn paper" report
turned out to be the sprite's own art silhouette + normal off-screen clipping (not a bug; unaffected by
road/field's projection location). The s≈1018/1048-1055 wedge WAS a real regression: converting road
(and field) to GLSL projection lost the CPU-side all-or-nothing quad cull `projects!` used to give for
free — a GLSL vertex invocation can't see its quad's siblings, so on a sharp bend (where the fixed
per-frame `cam.forward` doesn't track the curve) one side's `cz` can swing deeply negative while its
quad-mate stays positive, and the shader's per-vertex `step(1e-4, cz)` only culls the one bad vertex,
rasterizing a wedge from it to the surviving corner instead of the whole quad vanishing (verified live:
`cz` as low as **-60.87** on one edge vs ≳0 on the other, same `s`). This is the exact bug class
`feedback_near_clip_cull_needs_per_corner.md` already named for scenery — road/field just never got the
Rust-side backfill. **Fix:** added the same authoritative per-corner cull to `emit_into` (road) and
`emit_field_trapezoid` (field), dropping the whole quad if any of its 4 corners has `cam.depth(c) <
CULL_MIN_CZ` — deliberately `CULL_MIN_CZ` (1e-4), **not** `NEAR_PLANE` (0.25): road's near edge sits
exactly at `w_lo = position + NEAR_PLANE` by construction, so a strict `NEAR_PLANE` threshold flickers on
float noise right at that boundary (confirmed — it first dropped the merged-straight-quad window
wholesale before the threshold was corrected to `CULL_MIN_CZ`, matching the GLSL safety net's own
threshold). All gates green in the isolated worktree (20/20 cargo suites, clippy baseline unchanged,
160/160 bun, tsc/svelte-check clean) and re-verified after porting into the main tree the same way. Live
re-verified on the real project file that reproduced the bug (`roadproject (69).json`): the wedge is
gone at every previously-broken position (s=1040/1048/1050/1052/1055), zero console errors across a
full-track sweep, scenery/text unaffected. **Not committed** — Tiger's call on when to ship.

### Prior status (superseded by the above; kept for history)

A full 4-pass (road/field/scenery/text) implementation was built 2026-07-18 under an explicit
executive order and reached `implemented` with every objective gate green. Tiger reviewed the
result and **stashed the entire diff** (`stash@{0}` at the time, "project-in-shader rollback"),
citing insignificant perf gain (this RFC's own § Summary already conceded the win here is
architectural/prerequisite, not frame-time) and a bug not worth the tokens to chase.

Tiger then asked to `git stash apply` that diff (preserving the original stash entry, not popping
it) and cut it down to **only the scenery-object slice**. That cut-down result was itself
re-stashed to get a clean tree for an unrelated same-day bug investigation (a scenery/text
near-clip wedge, see `feedback_near_clip_cull_needs_per_corner.md`) — and never popped back, so it
sat invisible to Tiger until he asked why he didn't see it. Reconciling required more than a plain
pop: the bug fix touched the exact same `emit_scenery_into` code this slice rewrites, and the
slice's own vertex shader had the identical near-clip gap the bug report was about (`step(1e-4,
cz)`, not `NEAR_PLANE`). Resolved by keeping the near-clip **decision** in Rust (a GLSL vertex
invocation sees one vertex, not its quad's siblings, so it structurally cannot express "drop the
whole card if any corner is unsafe" — only Rust, which builds all 4 corners together, can):
`emit_scenery_into` checks all 4 world-space corners' `cam.depth(...)` against `NEAR_PLANE` before
emitting, and the shader gained a `u_nearPlane` uniform (`Engine::near_plane()`) so its own
per-vertex safety net moved from `1e-4` to `NEAR_PLANE` too, as defense-in-depth.

**Widened to road + field the same day (Tiger's direct ask), after checking the fix doesn't
generalize blindly.** Before touching road, I probed whether road's near edge shares scenery's
near-clip vulnerability — it doesn't, and mirroring the scenery cull onto it would have been
*wrong*: road's near breakpoint sits at `s = w_lo = position + NEAR_PLANE`, and its corner offset
(`half_width · dot(right, forward)`) LEGITIMATELY pushes a corner's cz to ~0.152 (below
`NEAR_PLANE = 0.25`) on any ordinary curve — an all-or-nothing cull there would flash the near
strip every curved frame (the exact regression `feedback_merge_quad_cull_flash.md` warns about).
No severe far-breakpoint wedge is reachable within road's domain bounds either (probed the demo's
bend at max half-width, 8 lanes × `LANE_WIDTH`; nothing dipped inside `NEAR_PLANE` while the
centerline stayed clear). Field's outer corner was *already* better-protected than scenery ever
was: `clip_lambda`'s `lambda_near = (cz_e − NEAR_PLANE) / (−dot_f)` gracefully narrows the outward
extension to keep `cz ≥ NEAR_PLANE`, rather than a hard drop. See
`feedback_dont_mirror_fix_across_asymmetric_passes.md`.

What DID need porting was the **GLSL projection** itself — Tiger's actual ask, re-clarified after
an initial misread. Recovered road's and field's halves of the original 4-pass diff (`road.ts`,
`road.vert.glsl`, `field.ts`, `field.vert.glsl`, `geometry.rs`, `lib_test.rs`, `lanes_test.rs` —
untouched by the scenery/near-clip work, applied cleanly) and manually merged the shared files
(`engine.rs`'s `emit_into` road rewrite + a restored `dash_anchor()` getter, `consts.rs`'s stride
docs, `aspect_test.rs`'s road/field aspect-invariance tests) onto the already-diverged
scenery+near-clip tree. `emit_field_trapezoid`'s `clip_lambda` call needed no change in substance —
it already used `cam.depth()` (added for a different reason, then dead code until this) instead of
a full projection to get `cz`, so its near-clip protection carried over exactly. Text stayed
CPU-projected — Tiger asked for road and field only. All gates were green and it was live-verified
end-to-end (road curves, dashes, dividers, field/grass, roadside scenery/text all correct, zero
console errors) before two fresh bug reports arrived (a scenery "torn-paper" object showing an
invisible-triangle cutoff at s≈522, and a field/ground wedge at s≈1018).

**Reverted back to scenery-only the same day, before those new bugs were investigated.** Tiger:
"commit only *scenery object* you did previously, leave road/field as uncommitted" then "by undo I
mean undo road and field only" — protecting the already-verified scenery+near-clip work with a
commit while pulling road/field back out, rather than layering a new (possibly expensive)
investigation onto an uncommitted, ever-growing diff. Reverted cleanly: `road.ts`/`road.vert.glsl`/
`field.ts`/`field.vert.glsl`/`geometry.rs`/`lib_test.rs`/`lanes_test.rs` fully to `HEAD` (untouched
by the scenery/near-clip work, so a plain revert); `engine.rs`'s `emit_into` back to its
CPU-projected form + `dash_anchor()` getter removed; `consts.rs`'s road/field stride docs and
`aspect_test.rs`'s road/field tests back to their pre-port wording; the GL-spy's `dash_anchor` stub
removed. All gates re-confirmed green post-revert (`cargo test` 20/20 suites unchanged, clippy
baseline unchanged, `bun test` 160/160, `tsc`/`svelte-check` clean), `dist`/`dist-core` rebuilt.

The original 4-pass diff remains preserved, untouched, in the stash (`project-in-shader rollback`)
for the road/field/text portions, all still unattempted-and-committed. This scenery-only form is
**about to be committed** on Tiger's explicit request — the road/field GLSL-projection work is
NOT lost (it lived correctly for one review cycle) but is deliberately not part of this commit.

The RFC body below is the **original, pre-attempt** proposal (road-only in scope) and remains
historically accurate for that original scope; it has not been rewritten to describe the current
road+field+scenery slice specifically.

## Summary

The current renderer (Architecture B + the straight-quad merge) projects the visible road window in
Rust every frame — `vertex_buffer()` runs `Camera::project` (the `dot(q, forward)` math) on every
corner (`lib.rs:278-292`) and emits NDC, which JS re-uploads via `DYNAMIC_DRAW` (`webgl.ts:217`).

**This task moves the projection dot-products from Rust into the vertex shader.** `vertex_buffer()`
stops projecting and instead emits the window's **absolute world-space** corners (+ centerline +
arc-length); the vertex shader does `dot(q, forward)` against a Rust-computed camera basis passed as
uniforms. The depth-fix (`dot(q, forward)`, not `worldZ − playerZ`) is **kept verbatim** — only the
*location* of the arithmetic moves, CPU → GPU.

**What stays exactly as today** (this is the whole point of the narrowed scope):
- The **per-frame window walk** — `vertex_buffer()` still walks `[w_lo, w_hi]` with
  `w_lo = position + NEAR_PLANE`, still emits far→near via the `.rev()` loop, still uploads only the
  visible window via `bufferData(DYNAMIC_DRAW)`.
- So the **mid-strip near-clip survives** (the merge's flash-fix), **painter's order survives**
  (Rust still orders far→near), and **no `STATIC_DRAW` buffer, no batched streaming, no D1.** **(D2
  DECIDED 2026-06-09: depth-tested via the `depth-test` RFC — the far→near reliance is now **mooted**;
  this RFC no longer leans on draw order once depth-test lands.)**

**Honest accounting (Core Principle 1 — name the tradeoff).** This is an **architectural** change,
not a frame-time win. The dot-products it offloads are ~1 536 f32 dots on a worst-case arc window
(~8 k FLOPs/frame) — trivial on any CPU. The same 5-float stride is uploaded either way, so the
per-frame `Vec` alloc + WASM→JS copy + `DYNAMIC_DRAW` are **unchanged**. The real time-per-frame win
(eliminating the per-frame upload) lives in the follow-up **`static-track-buffer.md`** (pin the track
in VRAM). The value here is: projection on the GPU, world-space vertices in the buffer, and the
prerequisite that *makes* that static buffer possible. If the motivation is perf, a profile of the
current upload should gate the VRAM follow-up — formalized in **§ Profile Gate** (this RFC's gate is
*inherited* from `static-track-buffer`; there is nothing to measure here).

---

## Expected Impact

> What this RFC rewrites in the **existing** renderer — it relocates projection CPU→GPU; it does not add a
> feature. Named seams + invariants, **not line numbers** (`feedback_renumber_grep_all_refs`) — re-confirm
> against the live tree at pickup, especially if `hills` lands first and widens the stride.

- **Surfaces written** (= board *Writes*): `projection`, `shader`.
- **Transformation per surface**
  - `projection` (`lib.rs`): `vertex_buffer()` stops calling `Camera::project` and emits **world-space**
    `[cornerX, cornerZ, ctrX, ctrZ, s]`; **add** `camera_basis()` (12 f32) + a `dash_anchor()` wrapper. The
    window walk (`w_lo = position + NEAR_PLANE`, `partition_point`, `.rev()`) is **unchanged**.
  - `shader` (`webgl.ts`): the vertex shader gains `dot(q, forward)` projection + a manual perspective
    divide (`w = 1`) + a per-vertex branchless cull; 5 camera uniforms added; the per-frame
    `bufferData(DYNAMIC_DRAW)` is **kept**.
- **Behavior held invariant** — the regression contract: the 6° arc is **identical** to current `main`;
  the depth fix `dot(q, forward)` is the **same math, only relocated** CPU→GPU; `w = 1` ⇒ affine varyings
  ⇒ the stripe `offset` isoline stays straight (the `<`/`>`-kink fix); **fragment shader byte-for-byte
  unchanged**; FACT A occlusion unchanged; painter's order via the existing `.rev()` walk unchanged; the
  mid-strip near-clip (the merge's flash-fix) survives.
- **Code retired:** the 5 NDC attributes `a_ndcX/a_ndcY/a_sScaled/a_offset/a_scale` + the 5-entry
  `this.loc` map in `webgl.ts`.

## Profile Gate

> **Inherited — this RFC has *no* standalone perf gate.** Its own *Honest accounting* (Summary) already
> fixes the verdict: it offloads ~8 k trivial FLOPs/frame and uploads the **same** 5-float stride either
> way — an **architectural** change (projection on the GPU, world-space vertices, and the prerequisite that
> *makes* the VRAM buffer possible), **not** a frame-time win.

- **No measurement to run here.** Profiling project-in-shader *in isolation* would find ≈ 0 benefit — and
  then wrongly kill the prerequisite of a possibly-worthwhile optimization. Avoiding exactly that error is
  why this gate is *inherited*, not measured.
- **Inherited from `static-track-buffer.md`.** The only downstream perf payoff is that RFC eliminating the
  per-frame upload; this enabler's perf justification *is* that gate's verdict. **Do not build this for
  perf speculatively** — build it when **(a)** static-track-buffer's gate clears, **or (b)** for stated
  **architectural / learning** value (own the GLSL projection; unblock the VRAM chain), reason recorded.
- **Verdict axis (anti-theater):** the gate stops you *calling this a perf win*; it does not forbid the
  build. (b) is a legitimate recorded non-perf reason, not a gate failure — which is the whole point of
  separating `perf-justified?` from `should-we-build?`.

---

## Scope decision (2026-06-07) — what "Architecture C" bundled, and what we kept

The original `static-track-buffer.md` fused two separable optimizations under "Architecture C".
Tiger's call (2026-06-07) splits them into two RFCs:

| | Change | This RFC? | Where |
|---|---|---|---|
| **(a) Project in the shader** | emit world-space corners, do `dot(q, forward)` in GLSL | **YES** | here — the stated objective; does not depend on (b) |
| **(b) Pin the whole track in VRAM** | upload once `STATIC_DRAW`, no per-frame upload | No | **`static-track-buffer.md`** — `evolves_from` this; carries decision **D1** |

**Why (a) does not need D1.** D1 ("dense-uniform vs sparse-merged bake") was a property of baking the
**whole track once**: a baked 1 000 m straight quad keeps its near corners at the segment start, so
once the player drives into it those corners fall behind the eye → the merge's flash returns. That
hazard is born entirely from (b). Keeping the **per-frame window walk** (we do) means the near edge is
re-clipped to `position + NEAR_PLANE` every frame exactly as today — there is no whole-strip bake to
straddle the camera, so **D1 never arises here**. It lives with the VRAM RFC.

---

## What moves vs what stays — the depth-fix is NOT being undone

Architecture B bundled two separable things; only the second moves:

| Decision | Status here |
|---|---|
| Depth = `dot(q, forward)`, **not** `worldZ − playerZ` (the curve-correctness fix) | **Kept verbatim** — the shader computes the identical dot product. |
| That dot product **runs on the CPU** (a layering preference) | **The only thing that moves** (CPU → GPU). |

`curved-road.md` conceded the GPU version *"would work"*; its sole objection was *"then JS owns camera
math that depends on Rust-side track data — wrong layering."* That objection **does not apply**:
**Rust still owns the camera** (`Camera::at`, `camera.rs:30`, called per frame). JS computes nothing —
it forwards the Rust-computed basis `{pos, forward, right, up}` as an opaque uniform, exactly as it
already forwards opaque pre-projected vertices today. We separate *"correct depth math"* from *"runs
on the CPU"* — only the latter changes.

---

## Architecture — project in the shader, keep the per-frame window

```
Architecture B + merge (current)                       This task — project in shader
──────────────────────────────────────────────────    ──────────────────────────────────────────────────
WASM projects the visible window, every frame          WASM emits the window's WORLD-SPACE corners
WASM emits NDC verts → fresh Vec each frame             WASM emits world-space verts → fresh Vec each frame
Camera math baked into the verts                        Camera::at(...) → 12-float uniform each frame
JS: bufferData(DYNAMIC_DRAW) the window  ◄── KEPT       JS: bufferData(DYNAMIC_DRAW) the window  ◄── KEPT
Shader: gl_Position = vec4(ndc, 0, 1)  (pass-through)   Shader: world → camera → NDC (dot products, w=1)
depth fix: dot(q, forward) computed in Rust             depth fix: dot(q, forward) computed in GLSL — SAME MATH
dash: sScaled baked in Rust per vertex                  dash: vertex shader forms sScaled = (s−anchor)·scale
cull: whole-strip in Rust (`_ => continue`)             cull: per-vertex in GLSL (step/mix) — see Edge cases
order: far→near, Rust `.rev()` loop  ◄── KEPT           order: far→near, Rust `.rev()` loop  ◄── KEPT
```

**The `w = 1` invariant — do NOT break the stripe fix.**
Today `gl_Position.w = 1.0`, which makes the GPU interpolate varyings **affinely in screen space** —
exactly what keeps the center-stripe `offset` isoline straight (the `<`/`>`-kink fix; see
`feedback_dash_stripe_projection.md`, `feedback_quad_diagonal_artifact.md`). The "real" GPU divide
(`gl_Position.w = cz`) would switch varyings to perspective-correct interpolation and re-introduce the
kink, and WebGL1/GLSL ES 1.00 has no `noperspective` qualifier to opt out. **So: keep `w = 1` and do
the perspective divide manually in the vertex shader.** `offset` is still computed in NDC,
post-projection → the fragment shader needs **zero** changes.

The vertex buffer stores **absolute world-space** corners (honors `feedback_vertex_z_absolute.md`);
the per-frame camera uniform owns the camera-relative transform.

**Painter's order is unchanged — Rust still emits far→near.**
The renderer uses painter's algorithm (draw far→near, depth test disabled — `webgl.ts:203`). Because
we keep the per-frame window walk, `vertex_buffer()` still iterates `qi` from far to near (the
existing `for qi in (0..=interior).rev()` loop, `lib.rs:234`), so the buffer is already back-to-front
and a plain `drawArrays(0, le/5)` draws it in painter's order — **no descending-`s` static layout
trick needed** (that is a `static-track-buffer.md` device for a buffer that can't be re-ordered per
frame).

**Painter's-order correctness rests on FACT A.**
Occlusion correctness is **FACT A** (`lib.rs:368-397` + the `screen_row_pins_camera_depth` test):
every road corner is at `y = 0`, so `cy = −CAMERA_HEIGHT` is constant and `ndc_y = −CAMERA_HEIGHT ·
scale` — a given screen row maps to exactly one `cz`. Two strips can share a pixel only where they
share a ground point (a self-crossing), where their `cz` is *equal* and a depth buffer would z-fight
rather than order them. So far→near is a provable no-op and a depth buffer is not the fix. Moving the
projection into the shader does not touch this — the shader computes the **identical** `cz`.

> **Heads-up (working tree):** suite was green (17/17) at last check; FACT A is height-agnostic
> (`screen_row_pins_camera_depth` asserts `ndc_y == −CAMERA_HEIGHT·scale` with the constant on both
> sides), and the demo no longer self-crosses (`κ=−0.02`, so FACT B passes at ≈147°). The one residual
> staleness is the FACT A *comment* (`lib.rs:376-378` still says "camera at y=2 … −2·scale") — a code
> cleanup, not a doc issue. **Re-verify with `cargo test` at implementation start** (Tiger edits the
> tree concurrently).

---

## Decision

Move the projection dot-products from Rust into the vertex shader, on the **existing per-frame
window**:

1. `vertex_buffer()` stops calling `Camera::project`; it emits the window's absolute world-space
   corners `[cornerX, cornerZ, ctrX, ctrZ, s]`, far→near, via the existing `.rev()` walk.
2. Rust exposes the per-frame camera basis (`camera_basis()`, 12 f32) and dash anchor
   (`dash_anchor()`, 1 f32) as uniform getters.
3. The vertex shader projects with `dot(q, forward)`, manual perspective divide (`w = 1`), branchless
   per-vertex behind-camera cull, and forms `sScaled = (s − u_dashAnchor)·scale`.
4. JS keeps the per-frame `bufferData(DYNAMIC_DRAW)` of the window; it additionally sets the 5 camera
   uniforms. The fragment shader is **byte-for-byte unchanged**.

**Follow-up (own RFC):** pinning the track in VRAM (`STATIC_DRAW`, eliminating the per-frame upload)
and everything it needs — D1, descending-`s` layout, batched streaming — is `static-track-buffer.md`,
which `evolves_from` this task.

---

## Implementation Plan

Steps in dependency order; each has a concrete test gate. **No D1 gate** — Phase 1 starts immediately.

### Phase 1 — Rust, additive (old path still compiles)
1. Change `vertex_buffer()`'s `emit` closure to push **world-space** `[cornerX, cornerZ, ctrX, ctrZ,
   s]` instead of the projected `[ndc_x, ndc_y, sScaled, offset, scale]`. Drop the `Camera::project`
   calls and the whole-strip `_ => continue` cull from this fn (the shader culls per-vertex now). The
   window walk (`w_lo = position + NEAR_PLANE`, `partition_point`, `.rev()`) is **unchanged**.
2. Add `Engine::camera_basis() -> Vec<f32>` — `Camera::at(&self.sample(self.position))` flattened to
   `[posXYZ, forwardXYZ, rightXYZ, upXYZ]` (12 floats).
3. **Expose** the per-frame dash anchor (do **not** re-derive it): the free `dash_anchor(pos)`
   **already exists** at `lib.rs:46` (landed by `adjustable-dash`) as
   `floor(pos / DASH_FULL_PERIOD) · DASH_FULL_PERIOD` (multiples of 12). Wrap it —
   `Engine::dash_anchor(&self) -> f32 { dash_anchor(self.position) }`.
4. **Test gate:** `cargo test` green. New unit test: a window's vertex 0 carries the **far** corner's
   world `(x, z)` (far→near order preserved), and the buffer length is `strips · 6 · 5`. Because
   projection moved out, the existing `straight_merge` tests still hold (they assert quad *count* via
   `vertex_buffer().len()` / `.is_empty()`, not NDC values — verified `lib.rs:489/506/520`) — keep them.

### Phase 2 + 3 — Vertex shader projection + JS uniforms (ONE commit)
5. Rewrite the vertex shader: declare `u_camPos/u_camR/u_camU/u_camF` + `u_dashAnchor`; project
   `a_corner` and `a_ctr` (`precision highp float`); emit `v_sScaled = (a_s − u_dashAnchor)·scaleC`,
   `v_offset = ndcCorner.x − ndcCtr.x`, `v_scale = scaleC`; `gl_Position.w = 1.0`; branchless
   behind-camera cull. **Fragment shader unchanged.**
6. `RoadRenderer` constructor: look up the 5 uniform locations + the new attribute locations
   (`a_corner`/`a_ctr`/`a_s`). The vertex buffer is created here as today.
7. `RoadRenderer.render()`: keep `bufferData(DYNAMIC_DRAW)` of `engine.vertex_buffer()`; additionally
   set the camera uniforms from `engine.camera_basis()` + `u_dashAnchor` from `engine.dash_anchor()`;
   `gl.drawArrays(TRIANGLES, 0, le/5)` (unchanged draw call).
8. **Test gate:** the 6° arc renders **identically** to current `main` (the shader runs the *same*
   `Camera::project` math against the *same* `Camera::at(sample(position))`, to `f32`-vs-`highp`
   precision). Then the 86° arc — curves without depth inversion; the nearest strip stays stable.

### Phase 4 — Cleanup
9. Remove the old NDC attributes `a_ndcX, a_ndcY, a_sScaled, a_offset, a_scale` and the 5-entry
   `this.loc` map (`webgl.ts:170-176`), superseded by `a_corner`/`a_ctr`/`a_s` + `this.uniforms`.
10. **Test gate:** `cargo build` + `cargo test` green; no dead-code warnings; app runs.

> **Note:** `vertex_buffer()` is **kept** (its emit changed) — it is *not* removed. The VRAM follow-up
> (`static-track-buffer.md`) is what would eventually replace it with a once-built `track_vertices()`.

---

## Sub-tasks

### 1. Rust — change `vertex_buffer()` emit + add `camera_basis()`, `dash_anchor()` (additive)

The window walk is unchanged; only the `emit` closure and the removed projection differ. World-space
corners (`bottom_left` … `top_left`) and centerlines (`bottom.center`, `top.center`) are **already
computed in world space** in the current loop (`lib.rs:256-275`, `lib.rs:291` reads `bottom.center`),
so the change is to emit them raw instead of projecting:

```rust
// REMOVE: the 4× cam.project(...) match (`_ => continue`) and the two cam.project(center) lines.
// The shader now projects + culls per-vertex. `vertex_buffer` becomes pure world-space geometry.

// Emit one vertex: [cornerX, cornerZ, ctrX, ctrZ, s] — absolute world space + arc-length,
// NO projection, NO baked dash. s is per CORNER (near corners → s_bottom, far → s_top).
let mut emit = |corner: Vec3, ctr: Vec3, s: f32| {
    buf.extend_from_slice(&[corner.x, corner.z, ctr.x, ctr.z, s]);
};
// Same winding / far→near `.rev()` walk as today:
//   T1: bottom_left, bottom_right, top_right     T2: bottom_left, top_right, top_left
emit(bottom_left,  bottom.center, s_bottom);
emit(bottom_right, bottom.center, s_bottom);
emit(top_right,    top.center,    s_top);
emit(bottom_left,  bottom.center, s_bottom);
emit(top_right,    top.center,    s_top);
emit(top_left,     top.center,    s_top);
```

```rust
/// Camera basis at the current position, forwarded to the shader as uniforms.
/// [posX,posY,posZ, fX,fY,fZ, rX,rY,rZ, uX,uY,uZ] — order matches the JS uploader.
pub fn camera_basis(&self) -> Vec<f32> {
    let c = Camera::at(&self.sample(self.position));
    vec![
        c.pos.x, c.pos.y, c.pos.z,
        c.forward.x, c.forward.y, c.forward.z,
        c.right.x, c.right.y, c.right.z,
        c.up.x, c.up.y, c.up.z,
    ]
}

/// Per-frame dash anchor — largest whole number of FULL dash periods at or below the player,
/// so the shader's (s − anchor) stays mediump-exact. The free `dash_anchor(pos)` ALREADY EXISTS
/// (lib.rs:46, landed by adjustable-dash); this is only a thin per-frame wrapper. The anchor MUST
/// be a multiple of DASH_FULL_PERIOD (= DASH_ON_LENGTH + DASH_GAP_LENGTH = 12) or
/// mod(s − anchor, period) ≠ mod(s, period) and the asymmetric 3/9 dash mis-phases (lib.rs:44).
/// The old RUMBLE_LENGTH form gave multiples of 6 ≠ 12 — do NOT reintroduce it.
pub fn dash_anchor(&self) -> f32 {
    dash_anchor(self.position)   // landed free fn (lib.rs:46): floor(pos/DASH_FULL_PERIOD)·DASH_FULL_PERIOD
}
```

**Notes:**
- *No `draw_window()`, no `track_vertices()`.* Those are the VRAM RFC's window-by-index and
  whole-track-bake helpers (`static-track-buffer.md`). We keep `vertex_buffer()` + `le/5`.
- *Layering / `Vec` allocs.* `camera_basis`/`dash_anchor` return fresh values each frame (~52 B). For
  true zero-copy, store `[f32; 12]` on `Engine` and expose a `*const` pointer read in JS as
  `new Float32Array(wasm.memory.buffer, ptr, 12)` (the inskru `Module.get…Ptr()` pattern). Optional;
  the alloc is negligible.
- *`u_camU` is constant for a flat road* (`(0,1,0)`): kept as a uniform so `Camera::at` stays the
  single source of truth and banking (`y ≠ 0`) stays a one-line change later.

### 2 + 3. Vertex shader projection + JS uniforms (one commit)

```glsl
precision highp float;        // NOT mediump — projection in mediump visibly wobbles at depth

attribute vec2 a_corner;      // (worldX, worldZ) of this quad corner; y ≡ 0 (until hills — see Cross-task)
attribute vec2 a_ctr;         // (worldX, worldZ) of the centerline at this corner's depth
attribute float a_s;          // arc-length s (metres) at this corner — for the shader-side dash

uniform vec3 u_camPos;        // camera eye (world)   ┐ from engine.camera_basis(),
uniform vec3 u_camR;          // camera right (unit)  │ built in Rust (Camera::at), forwarded
uniform vec3 u_camU;          // camera up    (unit)  │ opaquely by JS — JS computes no camera math
uniform vec3 u_camF;          // camera forward(unit) ┘
uniform float u_dashAnchor;   // per-frame dash anchor from engine.dash_anchor()

varying float v_sScaled;      // (s − anchor)·scale ∝ s/cz — frag divides by v_scale to recover s
varying float v_offset;       // ndc_x_corner − ndc_x_centerline (NDC space → no diagonal kink)
varying float v_scale;        // CAMERA_DEPTH / cz at the corner

const float CAMERA_DEPTH = 0.2679491924;   // = 1/tan(75°) — matches consts.rs CAMERA_DEPTH

vec2 project(vec2 xz, out float cz, out float scale) {
    vec3 q = vec3(xz.x, 0.0, xz.y) - u_camPos;   // the 0.0 is the y≡0 assumption — hills flips it (Cross-task)
    cz = dot(q, u_camF);                    // SAME depth fix as Rust: dot(q, forward)
    scale = CAMERA_DEPTH / max(cz, 1e-4);   // manual perspective divide (keeps w=1).
                                            // max() keeps `scale` finite when cz≤0 so the cull `mix`
                                            // below can't yield NaN (Inf·0 = NaN); unchanged for cz>1e-4.
    return scale * vec2(dot(q, u_camR), dot(q, u_camU));
}

void main() {
    float czC, scaleC, czK, scaleK;
    vec2 ndcCorner = project(a_corner, czC, scaleC);
    vec2 ndcCtr    = project(a_ctr,    czK, scaleK);

    // Behind-camera cull — per-vertex equivalent of the old Rust `_ => continue`.
    // Push offscreen branchlessly so the triangle is clipped (no if/else).
    float visible = step(1e-4, czC);
    vec2 ndc = mix(vec2(2.0, 2.0), ndcCorner, visible);

    gl_Position = vec4(ndc, 0.0, 1.0);      // w=1 → affine varyings → stripe fix intact

    v_sScaled = (a_s - u_dashAnchor) * scaleC;  // same value the Rust emit() bakes today
    v_offset  = ndcCorner.x - ndcCtr.x;         // offset in NDC, post-projection
    v_scale   = scaleC;
}
```

JS (`webgl.ts`) — the buffer is still uploaded **per frame** (`DYNAMIC_DRAW`), the window is the same;
only the attribute layout changes and the camera uniforms are added:
```js
// ── constructor — look up new attrib + uniform locations ──────────────────
this.uniforms = {
  camPos: gl.getUniformLocation(this.program, "u_camPos"),
  camF:   gl.getUniformLocation(this.program, "u_camF"),
  camR:   gl.getUniformLocation(this.program, "u_camR"),
  camU:   gl.getUniformLocation(this.program, "u_camU"),
  dashAnchor: gl.getUniformLocation(this.program, "u_dashAnchor"),
};

// ── render() — KEEP the per-frame upload; ADD the uniforms ───────────────
const vertices = engine.vertex_buffer();      // now world-space [cornerX,cornerZ,ctrX,ctrZ,s]
const le = vertices.length;
gl.bindBuffer(gl.ARRAY_BUFFER, this.vertexBuffer);
gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.DYNAMIC_DRAW);   // ◄── unchanged

const FLOAT = 4, STRIDE = 5 * FLOAT;
bind("a_corner", 2, 0);            // floats 0..1
bind("a_ctr",    2, 2 * FLOAT);    // floats 2..3
bind("a_s",      1, 4 * FLOAT);    // float 4

const cam = engine.camera_basis();
gl.uniform3f(this.uniforms.camPos, cam[0], cam[1], cam[2]);
gl.uniform3f(this.uniforms.camF,   cam[3], cam[4], cam[5]);
gl.uniform3f(this.uniforms.camR,   cam[6], cam[7], cam[8]);
gl.uniform3f(this.uniforms.camU,   cam[9], cam[10], cam[11]);
gl.uniform1f(this.uniforms.dashAnchor, engine.dash_anchor());
gl.drawArrays(gl.TRIANGLES, 0, le / 5);       // ◄── unchanged draw call
```

**No `page.tsx` change** — the constructor signature is untouched (the engine is still passed to
`render()` per frame, not to the constructor; constructor-injection was a static-buffer need, deferred
to `static-track-buffer.md`).

**Test gate:** 6° arc identical to current build; 86° arc curves cleanly; nearest strip stable.

### 4. Remove the old NDC attributes

Delete `a_ndcX`, `a_ndcY`, `a_sScaled`, `a_offset`, `a_scale` from the vertex shader and the 5-entry
`this.loc` map (`webgl.ts:170-176`), superseded by `a_corner`/`a_ctr`/`a_s` + `this.uniforms`. The
fragment shader is untouched.

---

## New vertex buffer layout

```
FLOATS_PER_VERTEX = 5   (stride 20 bytes — unchanged)
index 0  cornerX   world-space X of this quad corner
index 1  cornerZ   world-space Z of this quad corner          (y ≡ 0, not stored — until hills)
index 2  ctrX      world-space X of the centerline at this corner's depth
index 3  ctrZ      world-space Z of the centerline at this corner's depth
index 4  s         arc-length (metres) at this corner — drives the shader-side dash
```

Projection (`ndc_x`, `ndc_y`, `scale`) and the dash signal (`sScaled`) are now produced by the vertex
shader, not stored. There is **no baked `dashed` 0/1 flag** (the merge already moved the dash into the
shader). The stride is unchanged at 5 floats — the *layout* changes, the *size* does not.

> **⚠ STALE (2026-07-18) — this section predates `adjustable-dash` and must be re-derived at pickup.**
> The live road stride is now **12 floats / 48 B** (`consts.rs:221`, `road.vert.glsl:1`,
> `road.ts:119`), not 5: `adjustable-dash` re-baked per-vertex `half` (1) + `a_divider` vec3 (3) +
> `a_color` vec3 (3) into the buffer — 7 floats of dash/color/lane data that are *unrelated to
> projection* and would carry through this rewrite unchanged. So the three size claims here — "same
> 5-float stride either way" (also §Summary L28 / L63), "unchanged at 5 floats" (also §Requirements
> L425), and "no baked dash flag" — are all **false against the live tree**. What survives: the
> `~8k FLOPs/frame` figure (a corner-*count* × dot-product count, stride-independent) and the CPU→GPU
> relocation thesis. What must be re-derived before implement: the actual new layout (≈ the 5
> world-space/arc floats here **plus** the 7 dash/color/half floats `adjustable-dash` added ⇒ ~12,
> not 5) and the "size does not change" claim (the projection floats are *swapped* raw-for-projected,
> but whether the total stays 12 needs an explicit float-by-float re-count). Line 42's pickup hedge
> anticipated hills' 5→7 but not this already-landed 5→12 — this callout supersedes it.

---

## Requirements

### Functional
- [ ] Per frame, JS uploads the **world-space** window via `bufferData(DYNAMIC_DRAW)` (unchanged
      cadence), sets the camera basis (4 × `uniform3f`) + `u_dashAnchor`, and issues
      `drawArrays(0, le/5)`.
- [ ] Perspective projection runs in the **vertex shader**, depth = `dot(q, forward)` from the camera
      uniforms — the identical math in `Camera::project` (`camera.rs:69`).
- [ ] The dash is unchanged: the vertex shader forms `sScaled = (s − u_dashAnchor)·scale`; the
      **fragment shader is byte-for-byte unchanged**.
- [ ] Strips are emitted far→near (the existing `.rev()` walk) so the window draws in painter's order
      with no depth buffer.
- [ ] The 6° arc renders identically to the current build.
- [ ] The 86° arc (`κ=0.05` over 30 m) curves without depth inversion; the near strip stays stable
      (the existing `NEAR_PLANE` clip is untouched, so no flash).

### Non-functional
- [ ] No new JS/npm libraries. Raw WebGL only.
- [ ] Vertex buffer stride stays 5 floats (20 bytes) — layout changes, size does not.
- [ ] `gl_Position.w = 1.0` preserved (affine varyings → stripe `offset` fix intact).
- [ ] Fragment shader byte-for-byte unchanged.
- [ ] Vertex shader uses `precision highp float` (mediump projection visibly wobbles at depth).
- [ ] `DEPTH_TEST` stays disabled and face culling stays off — occlusion is by painter's order via the
      far→near emit, exactly as today.
- [ ] Per-frame Rust allocation: the existing window `Vec` (unchanged) + the tiny `camera_basis` (12
      f32) / `dash_anchor` (1 f32). No new per-frame allocation beyond the two small uniform vecs.

---

## Non-goals (this task)

- **Pinning the track in VRAM / eliminating the per-frame upload** — that is `static-track-buffer.md`
  (the VRAM RFC); it is the only thing that needs D1, the descending-`s` layout, and batched streaming.
- Index buffer / `drawElements` — the per-frame far→near `drawArrays` window needs none *from
  this task's own windowing motivation*. **`quad-index-buffer.md` (2026-07-18) does this anyway**,
  and it's not just a smaller RFC riding along: this task's own vertex shader is currently a
  pass-through (`gl_Position = vec4(a_ndcX, a_ndcY, depthNdc(a_scale), 1.0)`,
  `road.vert.glsl:47`) — trivial, so indexing alone buys upload bandwidth only. Once **this task**
  moves real projection math (~8k FLOPs/frame, this doc's own budget) into that shader, indexed
  drawing's post-transform vertex-cache reuse starts mattering too — `drawElements` runs the
  (now non-trivial) vertex shader on ~4 unique corners/quad instead of re-running it on all 6, a
  ~33% *relative* cut in *this task's own* per-vertex GPU cost that only exists once projection
  lives here. **Bounded honestly:** this doc's own §Profile Gate already calls that projection
  math "trivial on any CPU" at ~8k FLOPs/frame — microseconds — so 33% of it is still trivial;
  the vertex-cache saving is real and directional, not a measured speedup (same sub-perceptual
  regime as this task's own no-standalone-frame-time-win verdict). The pairing's worth is
  sequencing (this saving isn't stranded on the old 6-vertex form) and architectural correctness
  ("project each vertex once"), not a number to expect on a profiler. Tiger decided (2026-07-18)
  the two RFCs build as a **pair** for exactly this reason:
  `quad-index-buffer`'s road Phase 1+2 (dedupe the emit to 4 corners + wire `drawElements`) land
  *first* — the enabler — so this task's vertex-content rewrite starts from the already-deduped
  4-corner form and gets the cache-reuse payoff from day one, instead of shipping on the old
  6-vertex form and leaving that saving stranded until a later cleanup. Foundations §16's RFC
  hook ("an RFC whose Decision invokes a hardware behavior must name the unit and its disabler")
  applies here — this task's own Decision should name the post-transform vertex cache + confirm
  its RTR4 page when it formally invokes this claim (not yet verified against this project's
  cited Tier-1 excerpts — see `quad-index-buffer.md` § Decision's citation note). See
  `quad-index-buffer.md` § Decision.
- Depth buffer / Z-test — painter's order via emit order is sufficient (FACT A).
- WebGL2 / VAOs — stay on WebGL1; attribute binding per frame is cheap.
- Steering, vehicle road-coords, roadside objects, hills, clothoids — unchanged from `curved-road.md`
  deferrals. (Hills *interacts* — see Cross-task.)

---

## Edge cases & known limitations

- **Behind-camera cull becomes per-vertex.** `step(1e-4, czC)` pushes a single corner offscreen, but a
  triangle that *straddles* the camera plane (some corners in front, some behind) is clipped to a thin
  wedge rather than vanishing whole — a per-vertex shader can't see its siblings, and the correct tool
  (GPU near-plane clip via `w = cz`) is off-limits (it breaks the `w = 1` invariant). **In practice
  nothing straddles:** the window starts `NEAR_PLANE` (0.25 m) *ahead* of the player, so every vertex
  in the window has `cz ≳ 0.25 > 1e-4`. The cull is a safety net for the **far tail of a sharp curve**
  (`cz` declines once the road bends past 90° relative to camera-forward — the §3-B hazard in
  `hills.md`, pre-existing and elevation-independent), where it degrades a vanish into a wedge. This is
  the one behavior change vs today's whole-strip cull; it is bounded and was the reason the
  whole-track bake (the VRAM RFC) was even riskier.

- **Centerline projection falls back when behind.** Today `cam.project(center).map(...).unwrap_or(0.0)`
  (`lib.rs:291`) keeps the centerline NDC finite when `cz < 1e-4`. The shader reproduces this with
  `scale = CAMERA_DEPTH / max(cz, 1e-4)` so `Inf·0 = NaN` can't leak into the cull `mix`. `v_offset` is
  geometrically wrong only on a vertex whose centerline is behind the eye — the same straddling edge as
  above, where the corner is culled anyway.

- **Near the track end the window shrinks, it does not over-draw.** `vertex_buffer()` already clamps
  `w_hi = (w_lo + VIEW_DISTANCE).min(track_end)` and returns empty if `w_hi ≤ w_lo` — unchanged here.

- **Precision.** Rust `f32` and GLSL `highp` are both IEEE-754 single on desktop GPUs, so the
  projection is bit-comparable in practice; `mediump` is **not** (hence the `highp` requirement).

---

## Cross-task interaction with `hills.md`

`hills.md` puts road corners off the `y = 0` plane (`center.y ≠ 0`). Two consequences for **this**
task — analyzed 2026-06-07:

1. **The per-vertex cull is elevation-transparent — no conflict.** The cull tests `czC = dot(q,
   u_camF)`, and hills keeps `forward.y = 0` (its load-bearing invariant, `hills.md` §2 / §3-A). So the
   `y` term of `q` is annihilated in `cz`:
   ```
      cz = q.x·camF.x + q.y·camF.y + q.z·camF.z      camF.y = 0  ⇒  cz never sees q.y
      flat  corner (2, 0,50): q=(2,−3,50) → cz=50 → cull step→1     cy=−3 → ndc_y=−3·scale
      hilly corner (2,10,50): q=(2, 7,50) → cz=50 → cull step→1     cy= 7 → ndc_y= 7·scale  (slides up)
   ```
   Elevation flows only into `cy → ndc_y` (the hill); it is ×0 in `cz`, so the cull fires on the
   **identical** vertex set flat or hilly. Adding `cornerY` cannot make an in-front vertex cull. **The
   cull does not break with hills.**

2. **But this task pulls hills.md's stride-widening edge onto the shader path.** Before this task,
   hills shipped on pure Arch B with **no stride change** (Rust projected; `y` just flowed into
   `Camera::project`). Now that `project()` lives in **GLSL** and hardcodes `vec3(x, 0.0, z)`, hills
   must flip that `0.0` to a real `cornerY` attribute → buffer grows `cornerY`/`ctrY` (**stride 5→7**)
   and `project()` builds a full `vec3`. This is the edge `hills.md` §"Cross-task interaction" assigned
   to Architecture C — **it now applies to the project-in-shader path too** (and likewise to
   `static-track-buffer.md`, whose static buffer carries the same vertices). Whichever of {this task,
   hills} lands second owns the widening; it is mechanical and non-breaking.

---

## Open Questions

- **Self-overlapping track painter's order — covered by FACT A.** The demo no longer self-crosses
  (`κ=−0.02`); for any flat road FACT A (`ndc_y = −CAMERA_HEIGHT·scale`, tested) proves a shared pixel
  ⇒ shared ground point ⇒ equal `cz`, so far→near never visibly mis-orders. A depth buffer is not the
  fix (z-fight at equal `cz`) and is blocked by `w = 1`. **Reconciled with `hills.md` §3(B):** the
  flat road's far→near order is sound; the demo's `cz` is non-monotonic in `s`, but FACT A's row-lock
  plus `y=0`-plane injectivity make equal-`cz` strips land at different `ndc_x`, so they never
  overpaint. Hills only **break** that shield once corners leave the `y=0` plane. The `cz`-monotonic-in-`s`
  guard is a **shared open question** that whichever of {hills, this task, `static-track-buffer.md`}
  needs first owns.

- **Working-tree state (re-verify with `cargo test`).** Suite green (17/17) at last check; FACT A is
  height-agnostic; the demo's self-crossing arc is gone. Only stale artifact is the FACT A *comment*
  (`lib.rs:376-378`: "camera at y=2", "−2·scale"). Tiger edits `lib.rs`/`polyline.rs`/`page.tsx`
  concurrently — confirm the tree at implementation start.

- **D1 is not in scope.** It was a property of the VRAM bake — it lives in `static-track-buffer.md`.

- **`CAMERA_DEPTH` is duplicated Rust↔GLSL.** The vertex shader hardcodes `const float CAMERA_DEPTH
  = 0.2679491924` (`= 1/tan(75°)`, matching `consts.rs:52`); nothing enforces the coupling, so a FOV
  change in `consts.rs` silently desyncs the GLSL literal. Mirror `batched-track-streaming.md`'s
  `VRAM_BUDGET_BYTES` Open Question: expose it from WASM, or keep the `const` with the comment-coupling
  (the project already comment-couples `DASH_ON/GAP_LENGTH`, `consts.rs:18–19`). A comment is
  acceptable; a runtime `uniform` for a compile-time constant is the worse pattern.

---

## Current state (before this task)

```
lib.rs:    Engine::vertex_buffer() (lib.rs:183) walks an arc-length window [w_lo, w_hi]
           (w_lo = position + NEAR_PLANE; w_hi = (w_lo+VIEW_DISTANCE).min(track_end)),
           tessellating consecutive sparse sample pairs into quads (ONE merged quad per straight),
           far→near. Projects each corner via Camera::at + Camera::project (camera.rs) and emits
           [ndc_x, ndc_y, sScaled, offset, scale]. Whole-strip cull via `_ => continue`.
webgl.ts:  vertex shader is a pass-through; render() calls vertex_buffer() (webgl.ts:213) then
           bufferData(DYNAMIC_DRAW) every frame (webgl.ts:217). getContext("webgl") → WebGL1 /
           GLSL ES 1.00 (no `noperspective`). DEPTH_TEST disabled (webgl.ts:203);
           drawArrays(..., le/5) (webgl.ts:255).
page.tsx:  Engine.from_polyline(atob(...)) (page.tsx:17-21) — the DEPLOYED track is an imported
           polyline, NOT Engine::new().
consts.rs: VIEW_DISTANCE=185.0, SEGMENT_LENGTH=0.5, NEAR_PLANE=0.25, DASH_ON_LENGTH=3.0,
           DASH_GAP_LENGTH=9.0, DASH_FULL_PERIOD=12.0 (RUMBLE_LENGTH removed by adjustable-dash),
           CAMERA_HEIGHT=3.0, CAMERA_DEPTH=1.0/TAN_75_DEG.
```

Confirmed from `lib.rs:183-324`, `camera.rs:30-82`, `webgl.ts:180-256`, `consts.rs`, `page.tsx:17-22`.

---

## References

| Topic | File |
|-------|------|
| Architecture B (project-in-Rust) — the decision this task evolves | `.claude/tasks/curved-road.md`, `memory/project_road_curve_architecture.md` |
| The straight-quad merge (sparse table, shader dash) — the baseline this builds on | `memory/session_log_20260606_straight_quad_merge.md`, `memory/feedback_merge_in_data_not_renderer.md` |
| `w=1` / affine interpolation keeps the stripe isoline straight | `memory/feedback_dash_stripe_projection.md`, `memory/feedback_quad_diagonal_artifact.md` |
| Vertex Z (and Y, with hills) must be absolute world-space | `memory/feedback_vertex_z_absolute.md` |
| No `if/else` in GLSL — branchless cull via step()/mix() | `memory/feedback_shader_branching.md` |
| Track data model, coordinate conventions, `Camera::at` | `memory/project_track_data_model.md` |
| Hills cross-task (cull elevation-transparent; stride 5→7 edge) | `.claude/tasks/hills.md` |
| VRAM follow-up — pin the track, decision D1, descending-`s`, inskru static pattern | `.claude/tasks/static-track-buffer.md` |
| VRAM follow-up — batched streaming for oversized tracks | `.claude/tasks/batched-track-streaming.md` |
| Imported polyline → track (the deployed `from_polyline` source) | `.claude/tasks/polyline-to-track.md` |
