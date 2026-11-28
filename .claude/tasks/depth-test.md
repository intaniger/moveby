# Task: Depth-Test Conversion — painter's-order → a depth buffer

<!--
  RFC LIFECYCLE — a guarded finite automaton M = (Q, Σ, δ, q₀, F). Formal model + binding rules in
  CLAUDE.md § "SDLC & RFC Lifecycle". States (8): proposed → answered → accepted → in-progress:N →
  verified:N → implemented → in-review → approved.
-->

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Resolves decision D2. Add a row there. -->

## Summary

Convert the engine's hidden-surface removal from **painter's-order** (depth test disabled, every vertex
`z = 0`, strips drawn far→near) to a **depth buffer** (per-pixel nearest-wins). The default WebGL
framebuffer **already carries a depth buffer** (`depth: true` is the `getContext` default and the engine
passes no attributes), so this is near-free in memory and frame-time: *enable* the test, *clear* it each
frame, and write a real `gl_Position.z` derived from the `a_scale` the vertex **already** carries —
keeping **`w = 1`** so the affine dash/stripe varyings are undisturbed. This deletes the fragile
painter's-order invariant web (far→near emit, `FACT A`/`FACT B`, `cz`-monotonic-in-`s`, the y=0
injectivity argument, `static-track-buffer`'s descending-`s` layout, `project-in-shader`'s far→near
reliance) and **fixes hills' `cz`-monotonicity hazard outright**. Tradeoff accepted: a *foundational*
visibility-model change that rebases several RFCs, in exchange for replacing a pile of draw-order
cleverness with one robust GPU primitive. **Resolves board decision D2** (Tiger chose depth-tested,
2026-06-09).

---

## Context

**Foundations.** This RFC builds on `ENGINE_FOUNDATIONS.md` **§9** (Depth / painter's order — depth test
disabled, draw order is the only visibility rule), whose **RFC hook names this exact conversion**:
*"…'enable the depth test (`gl.enable(gl.DEPTH_TEST)`) and ensure a depth buffer is present and cleared
each frame' is the alternative the RFC must name as a likely Open Question, with its cost."* It also
touches **§2** (perspective projection — `cz`, `scale = CAMERA_DEPTH/cz`), **§7** (WebGL-1 / GLSL ES 1.00
— `gl_Position`, `w=1`, branchless `mediump`), and **§1** (coordinate spaces — the NDC `[−1,1]` clip
range, the `w`-divide that `w=1` makes a no-op).

### What exists today — painter's-order

The engine reaches visibility by **disabling the depth test** and relying on submission order:

- `gl.disable(gl.DEPTH_TEST)` with the comment *"we rely on draw order (painter's algorithm) because our
  segments have no meaningful Z in clip space (z=0 always)"* (`webgl.ts:203–205`).
- Every vertex emits clip `z = 0`: `gl_Position = vec4(a_ndcX, a_ndcY, 0.0, 1.0)` (`webgl.ts:42`).
- The frame clears **color only**: `gl.clear(gl.COLOR_BUFFER_BIT)` (`webgl.ts:201`) — the depth buffer
  (allocated by default) is never cleared because it's never used.
- `vertex_buffer()` emits strips **far→near** (`for qi in (0..=interior).rev()`, `lib.rs:177`) so the
  nearest paints last and wins.
- Correctness rests on a web of invariants proven for the *planar* road: `FACT A`
  (`screen_row_pins_camera_depth`), `FACT B` (`visible_window_stays_a_simple_arc`), and the
  `planar_road_needs_no_depth_buffer` module (`tests/lib_test.rs:45/49/90`), plus the y=0-plane
  injectivity argument (Foundations §9 "This project").

### Why convert — the painter's web is fragile and multiplying

Every new geometry feature must *re-derive* that it doesn't break draw-order:

- **hills** breaks `FACT A` (elevation unhooks screen-row from depth), exposing a `cz`-non-monotonic
  overpaint hazard on a >90° curve-plus-hill (hills §3-B) — currently logged as a **Non-goal**.
- **`static-track-buffer`** must bake the whole track in descending-`s` so a windowed `drawArrays` stays
  back-to-front.
- **`project-in-shader`** relies on the far→near emit order.
- **`roadside-objects`** (né roadside-scenery) Option A (a hill occluding a tree) *needs* a depth buffer anyway.

Depth-testing replaces all of it with one fixed-function mechanism: per-pixel nearest-wins, order-free.

### The cost is near-nil (quantified — see the board D2 cost analysis)

- **Memory ≈ 0 marginal.** `WebGLContextAttributes.depth` **defaults to `true`** and the engine creates
  its context with **no attributes** (`canvas.getContext("webgl")`, `webgl.ts:159`) — so the default
  framebuffer **already has a depth buffer** (~4–33 MB VRAM by resolution/DPR). We just stop ignoring it.
  Pure GPU/VRAM — nothing on the JS heap or in the bundle.
- **Time-per-frame ≈ wash.** The depth test is fixed-function hardware; the per-frame depth clear is a
  hardware fast-clear; `+`a few ALU/vertex for `gl_Position.z`. (Early-Z would *reduce* overdraw **only**
  if the emit is *also* flipped to **near→far** — front-to-back; the current far→near forgoes it. So it's
  a wash, not a win, unless draw order is deliberately flipped — a lever **Phase 2 takes** (it removes
  the `.rev()`, flipping to near→far).)
- **No stride growth.** `cz` is already in the vertex as `a_scale = CAMERA_DEPTH/cz` (`lib.rs` layout,
  bound at `webgl.ts:248`), so the depth is computed shader-side from an existing attribute.

---

## Decision

1. **Enable the depth test + clear depth each frame:** `gl.enable(gl.DEPTH_TEST)`,
   `gl.clear(COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT)`, `gl.depthFunc(gl.LEQUAL)` (`webgl.ts`).
2. **Write a real `gl_Position.z`** = a **monotonic map of depth `cz`**, computed in the vertex shader
   from the **existing** `a_scale` attribute — keeping **`w = 1`**. This is *why D2 is not blocked by
   `w=1`*: `z` does not affect varying interpolation, so the affine dash/stripe survive (the
   `[[feedback-dash-stripe-projection]]` / `[[feedback-quad-diagonal-artifact]]` fix is untouched).
3. **Depth map = linear-in-`a_scale`** — the **only** map exact under `w=1` (a linear-in-`cz` map is
   broken for window-spanning quads, §2); cheap (two coefficients, no divide):
   `z_ndc = −1 + 2·(SCALE_NEAR − a_scale)/(SCALE_NEAR − SCALE_FAR)`, bracketing the **view-window** `cz`
   range so the drawn road maps inside `[−1, 1]` (no unwanted GPU z-clip). `SCALE_NEAR = CAMERA_DEPTH /
   NEAR_PLANE`, `SCALE_FAR = CAMERA_DEPTH / (NEAR_PLANE + VIEW_DISTANCE)`.
4. **Opaque road ⇒ no transparency sorting** (that is `roadside-objects`' concern). **Stays
   WebGL-1 / GLSL ES 1.00.**
5. **The painter's-order machinery becomes vestigial — and this RFC removes it (OQ).** Phase 1 *enables*
   depth; **Phase 2 deletes** the far→near `.rev()`, `FACT A`, `FACT B`, and the
   `planar_road_needs_no_depth_buffer` module — *here*, not in hills, so two RFCs don't edit the same
   module. hills' rebase then just consumes the simplified engine.

---

## Architecture / Design

### 1. Why `a_scale`, why `w=1`, and why the depth is *exact* (not an approximation)

`cz` (camera-space depth) is already per-vertex: `a_scale = CAMERA_DEPTH / cz` (`webgl.ts:32`). We keep
**`w = 1`**, so `z` never enters the varying `w`-divide — the affine dash/stripe survive — and
`gl_Position.z` interpolates **screen-linearly**.

The elegant part: **with `w=1`, a linear-in-`a_scale` depth is the *exact* perspective depth, not an
approximation.** Two facts compose:

- `a_scale ∝ 1/cz`, and `1/cz` is **exactly linear in screen space** — this is the very fact
  perspective-correct interpolation exploits. So the GPU's screen-linear interpolation of `a_scale`
  reproduces the **exact** per-fragment `a_scale = CAMERA_DEPTH / cz_fragment` (no mid-triangle error).
- `z_ndc` is a **linear** function of `a_scale`, and a linear map *commutes* with screen-linear
  interpolation. So the interpolated `gl_Position.z` equals `map(exact a_scale)` — the true perspective
  depth at that pixel.

This is exactly the `1/cz`-hyperbolic depth a real projection matrix (`w=cz`) would produce — but
computed with `w=1` so the stripe varyings stay affine. The road's overlapping `cz`-non-monotonic strips
(hills §3-B) are distinct quads at distinct depths, so the test orders them correctly per pixel:

```
   pixel where strip A (near in s, FAR in cz≈19) overlaps strip B (far in s, NEAR in cz≈12):
       z(A) = map(19)  >  z(B) = map(12)   →   B passes depthFunc LEQUAL →   B wins (correct: B nearer)
```

Z-fighting would need **near-coplanar / interpenetrating** geometry — which a road ribbon has none of.
Exactness is **per triangle** (each is planar by construction); a non-planar hill/curve quad's two
triangles are each exact, with a sub-pixel depth crease along their **shared diagonal** — harmless, and
the same diagonal the stripe varying already lives on. *(A linear-in-`cz` map, by contrast, is **broken**
under `w=1` — the straight chord mis-depths a window-spanning merged straight; §2.)*

### 2. Linear-in-`a_scale` (the viable map) vs linear-in-`cz` (broken under `w=1`)

| map | `z_ndc` | under `w=1` interp | precision | cost |
|---|---|---|---|---|
| **linear-in-`a_scale`** ✅ | `−1 + 2·(SCALE_NEAR−a_scale)/(SCALE_NEAR−SCALE_FAR)` | **exact** (linear map of the screen-linear `a_scale`) | perspective: finer **near** (where overlaps happen) | 2 coeffs, no divide |
| linear-in-`cz` | `−1 + 2·(cz−NEAR)/(FAR−NEAR)`, `cz = CAMERA_DEPTH/a_scale` | **broken for big triangles** (below) | uniform | 3 coeffs + a divide |

**Why `cz` is not merely "approximate" but broken.** The GPU fills a triangle by interpolating the
vertex `z` **screen-linearly** (`w=1`). `a_scale ∝ 1/cz` *is* screen-linear, so a *linear* map of it
fills exactly. `cz` is a screen-**curve** (foreshortening), so a linear map of it fills along a **chord**.
On a **merged-straight quad** — one quad spanning the whole window, `cz` 0.25 → 185 m, *the common case* —
the screen-middle is truly at `cz ≈ 0.5 m`, but the chord stores depth ≈ 0.5, claiming the near road sits
at `cz ≈ 92 m` → occlusion collapses. Making `cz` correct would need per-pixel `gl_FragDepth` (a WebGL-1
extension the engine doesn't use). So this is **not a 50/50** — `a_scale` is the only map that works with
`w=1`; `cz` is listed only to rule it out.

### 3. The new GPU z-clip — a backstop, not a new cull

Writing a real `z_ndc` activates the GPU's near/far **z-clip** (today `z=0` is never clipped). The road
in the buffer is **already** inside the `cz` window — Rust does the behind-camera cull
(`cz < CULL_MIN_CZ`, `camera.rs:75`), the `NEAR_PLANE` start, and the `VIEW_DISTANCE` window
(`lib.rs:156–157`) — so mapping `[NEAR_PLANE, NEAR_PLANE+VIEW_DISTANCE]` → `[−1+ε, 1−ε]` keeps all drawn
road visible. No road is lost; the GPU z-clip is a harmless backstop, not a replacement for the existing
culls (which stay — Non-goal).

### 4. What it deletes (Phase 2 removes the now-dead machinery — here, per OQ)

```
  painter's-order machinery  ──depth-test──►  Phase-2 disposition
  ─────────────────────────                   ───────────────────
  far→near emit (lib.rs:177)                   removed → flip to near→far (also buys the early-Z win)
  FACT A  (screen_row_pins_camera_depth)       deleted (with its module)
  FACT B  (visible_window_stays_a_simple_arc)  retired (was no-self-cross; moot for occlusion)
  planar_road_needs_no_depth_buffer (module)   deleted — the road now USES a depth buffer
  hills §3-B cz-monotonic OQ                    RESOLVED
  static descending-s layout · project-in-shader far→near   moot (those RFCs simplify)
```

The deletion lands **here** (Phase 2), not in hills (OQ resolved) — so hills' ST2 rebase finds `FACT A/B`
already gone, rather than two RFCs editing the same module.

---

## Implementation Plan

### Phase 1 — Enable depth + write `z`; flat road renders identically · prereq: none

1. `webgl.ts`: `gl.disable(DEPTH_TEST)` → `gl.enable(DEPTH_TEST)`; `gl.clear(COLOR_BUFFER_BIT)` →
   `gl.clear(COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT)`; add `gl.depthFunc(gl.LEQUAL)` (OQ). Update the stale
   "no meaningful Z … z=0 always" comment.
2. Vertex shader: `gl_Position = vec4(a_ndcX, a_ndcY, depthFromScale(a_scale), 1.0)` with the
   linear-in-`a_scale` map. `SCALE_NEAR`/`SCALE_FAR` are **uniforms** (OQ) set per-draw from the single
   Rust source — so, unlike the `DASH_*` consts, **no GLSL↔Rust sync-comment can drift**. `w` stays `1.0`.
3. A pure Rust `depth_ndc(scale: f32) -> f32` (the GLSL's mirror) in `consts.rs`/`camera.rs`,
   **`cargo test`-pinned**: strictly **monotonic increasing** as `cz` goes `NEAR_PLANE → NEAR+VIEW`, and
   output in `[−1, 1]` across that window.
4. **Test gate (objective):** the `depth_ndc` cargo test (monotonic + in-range over the window);
   existing suite stays green (Phase 1 touches no Rust geometry, only adds the pure map fn).
5. **Comprehension gate (subjective).** Plus a **manual visual** gate: the flat road renders **visually
   identical** to today — and with `LEQUAL` (+ Phase 1's still-far→near order) a shared-edge depth-tie
   resolves *last-wins*, exactly painter's semantics, so it's pixel-identical there. The demo's
   `cz`-non-monotonic arc, once hilly, occludes correctly (deferred to hills' demo).

### Phase 2 — Retire the vestigial painter's machinery (here, per OQ) · prereq: Phase 1

6. **Delete:** the far→near `.rev()` (flip to **near→far**, which also buys the early-Z overdraw win),
   `FACT A`, `FACT B`, and the whole `planar_road_needs_no_depth_buffer` module. *(At hills' rebase,
   decide whether the `cz⊥y` invariant still wants a home — depth-test makes it non-load-bearing.)*
7. **Test gate:** suite green after the removals; the cz-non-monotonic demo occludes correctly.

---

## Requirements

### Functional

- [ ] Depth-tested visibility: per-pixel nearest-wins, draw-order-independent.
- [ ] The flat road renders **visually identical** to the painter's-order build (shared-edge depth-ties
      are color-continuous, so pixel-indistinguishable — not necessarily byte-identical).
- [ ] A `cz`-non-monotonic overlap (>90° curve + hill) **occludes correctly** (the bug painter's-order
      couldn't fix without the stricter monotonicity).
- [ ] `w = 1` preserved ⇒ the dash/stripe varyings are byte-identical (no diagonal-artifact regression).

### Non-functional

- [ ] **No new heap/bundle memory** — the depth buffer is the already-allocated default framebuffer's.
- [ ] **No measurable frame-time regression** (fixed-function test + cheap clear; a small early-Z win once Phase 2 flips to near→far).
- [ ] **No vertex stride growth** — depth derives from the existing `a_scale`.
- [ ] WebGL-1 / GLSL ES 1.00; no new runtime libraries.
- [ ] The depth map is a **deterministic, `cargo test`-pinned pure fn**; its `SCALE_NEAR/FAR` reach the
      shader as **uniforms** from the single Rust source (no GLSL↔Rust sync-comment to drift).

---

## Non-goals

- **Transparency / alpha-sprite depth handling** — opaque road only; alpha-cutout `discard` or sorted
  blending for sprites is `roadside-objects`' concern.
- **Perspective-correct (hyperbolic) `w=cz` depth** — we keep `w=1` (affine `z`, sufficient for the
  road). `w=cz` would re-break the stripe affine varying (`culling-strategy` A3) and is rejected.
- **Removing the Rust-side culls** (`CULL_MIN_CZ`, `NEAR_PLANE`, `VIEW_DISTANCE` window) — they stay; the
  GPU z-clip is a backstop, not a replacement.
- **Re-baking `static-track-buffer` / `project-in-shader`** — those simplify *because* of this RFC, but
  their edits live in their own RFCs.

---

## Open Questions

- **Depth distribution — confirm `a_scale`** (not a real fork). `linear-in-a_scale` is the *only* map
  correct under `w=1` (exact); `linear-in-cz` is **broken** for window-spanning straights (the chord-cut
  mis-depths the near road to ~92 m) and would need `gl_FragDepth`. The genuine sub-choice is cosmetic:
  push the depth-map's near value past the 0.25 m clip plane if 16-bit depth ever z-fights far (24-bit,
  the usual default, has room).
  - **Answer**: linear-in-`a_scale` (forced — `cz` is broken under `w=1`, §2).
- **Shader bounds** — hardcode `SCALE_NEAR`/`SCALE_FAR` as GLSL consts (the `DASH_*` sync-comment idiom,
  keeps Arch B's *no-uniform* purity) vs pass them as **uniforms** (the first uniforms since project-in-Rust)?
  - **Answer** Uniforms as it yield a better customization.
- **Where the painter's-machinery removal lands** — Phase 2 here, or folded into **hills' ST2 rebase**
  (which already rewrites `FACT A/B`)? (Avoids two RFCs editing the same module.)
  - **Answer**: Removal should be done in this RFC.
- **`planar_road_needs_no_depth_buffer` module** — rename to its inverse / delete? Tiger's call (don't
  decide module placement unilaterally — `CLAUDE.md`).
  - **Answer**: removes, since it's no need anymore?
- **`FACT B` disposition** — moot for *occlusion*, but it's still a cheap no-self-cross sanity check;
  keep it (re-purposed) or retire it with `FACT A`?
  - **Answer**: retire
- **`depthFunc` — `LESS` vs `LEQUAL`** — at a shared strip edge (equal depth) `LESS` keeps the
  *first*-drawn, `LEQUAL` the *last* (matching painter's last-wins). Color-continuous either way, so
  cosmetic — but pick deliberately. Clear depth to the default `1.0` (far).
  - **Answer**: LEQUAL. Since it's possible to render text along with its background billboard.

---

## Constraints

- **`w = 1` is load-bearing — keep it.** Writing `gl_Position.z` must not touch `w`, or the affine
  dash/stripe varyings break (`[[feedback-dash-stripe-projection]]`, `[[feedback-quad-diagonal-artifact]]`).
- **WebGL-1 / GLSL ES 1.00** (Foundations §7) — `gl_Position`, no `in`/`out`, no new precision pitfalls.
- **No `if/else` in GLSL** — the depth map is pure arithmetic (`[[feedback-shader-branching]]`).
- **Deterministic + behind a seam** — the `cz → z_ndc` map is a pure, `cargo test`-pinned fn; the GLSL
  duplicate is a sync-comment mirror (the `DASH_*` precedent).
- **No new runtime libraries** (`[[feedback-architecture-performance-goal]]`).
- **Verify-before-assert** — the "flat road renders identically" claim is a hypothesis; check actual
  pixels / depth values, don't assume (`[[feedback-verify-review-finding-before-fixing]]`).

---

## Sub-tasks

<!-- Phase 1 carries the full change (webgl.ts GL state + shader z, the Rust depth_ndc mirror + test).
     Phase 2's painter's-machinery removal is coordinated with hills' ST2 rebase (see OQ). -->

The load-bearing code is small and lives in two files: `webgl.ts` (3 GL-state lines + the vertex-shader
`z` + two consts) and a pure Rust `depth_ndc` mirror with its `cargo test`. The vestigial-machinery
removal (Phase 2) is a coordinated deletion, sized by the OQ on where it lands.

---

## References

| Topic | File / URL |
|-------|-----------|
| **Foundations §9 — depth / painter's order (its RFC hook *names* this conversion)** | `.claude/ENGINE_FOUNDATIONS.md` §9 |
| Foundations §2 projection (`cz`, `scale = CAMERA_DEPTH/cz`) · §7 GLSL ES 1.00 (`gl_Position`, `w=1`) · §1 NDC clip | `.claude/ENGINE_FOUNDATIONS.md` §1/§2/§7 |
| Current painter's-order state — `disable(DEPTH_TEST)`, `z=0`, color-only clear, the `a_scale` attribute | `packages/engine-binding/src/webgl.ts:42,159,201,205,248` |
| Far→near emit + the planar invariants this moots (`FACT A/B`, the module) | `packages/wasm-engine/src/lib.rs:177`, `packages/wasm-engine/tests/lib_test.rs:45/49/90` |
| The board decision this resolves | `.claude/tasks/_index.md` decision **D2** |
| The RFC that rebases simpler onto this (occlusion slice §3/ST2) | `.claude/tasks/hills.md` |
| The downstream consumers that simplify | `.claude/tasks/static-track-buffer.md`, `.claude/tasks/project-in-shader.md`, `.claude/tasks/roadside-field.md` + `.claude/tasks/roadside-objects.md` (the 2026-06-11 split of roadside-scenery) |
| `w=1` keeps affine varyings · no GLSL branching · perf goal · verify-before-assert | `memory/feedback_dash_stripe_projection.md`, `memory/feedback_quad_diagonal_artifact.md`, `memory/feedback_shader_branching.md`, `memory/feedback_architecture_performance_goal.md`, `memory/feedback_verify_review_finding_before_fixing.md` |
