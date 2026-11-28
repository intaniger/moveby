# Task: Sky Cloud — an analytic cloud on the sky band

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). RFC lifecycle FSM: CLAUDE.md § "SDLC & RFC Lifecycle". Add a row there for this RFC. -->

<!-- This RFC is written in ASD-STE100 Simplified Technical English, at Tiger's request (2026-08-02).
     Keep this style if you edit the file: short sentences, one idea per sentence, active voice,
     present tense, numbered steps for procedures, and a definition in parentheses at the first use
     of a technical word. -->

## Summary

Today the sky is one flat colour. `webgl.ts:147-153` paints it with a scissored
`gl.clearColor(0.53, 0.81, 0.98, 1.0)`. The band starts at the horizon of the current frame. There is
**no geometry in the band at all**.

This RFC draws a cloud in that band. The method is **additive**. It does not rewrite the sky:

1. The sky-blue clear stays exactly as it is. Nothing that works today changes.
2. One new pass draws on top of the clear. The pass draws a screen-space quad (a rectangle given
   directly in screen coordinates). The same scissor rectangle keeps it inside the sky band.
3. The fragment shader computes the cloud shape. It adds soft-white `smoothstep` lobes together. It
   uses no `if` statement.
4. The pass sets `depthMask(false)`. It writes no depth values. The sprites keep the depth data they
   need.

The cloud does not follow the road. It is **not** a roadside billboard. The vertex buffer carries
screen-space NDC directly, and the pass **does not project** through the camera. This is a deliberate
simplification of the world-oriented cloud billboard in the book (Foundations §13).

**The tradeoff.** A screen-space cloud is cheap. It needs no image asset. It is also correct for the
eye, because clouds do not rush past the viewer like trees do. The cost is real: the cloud has no true
perspective. It moves sideways with the camera **yaw** (heading) through one scalar uniform, and it
does nothing more than that.

---

## Context

### Words this document uses

| Word | What it means here |
|------|--------------------|
| **NDC** | Normalized device coordinates. The screen space after the perspective divide. `x` and `y` are in `[-1, 1]`. `-1` is the left (or bottom) edge, `+1` is the right (or top) edge. |
| **pass** | One draw step. It owns a shader program, its own vertex buffer, and its own GL state. `passes/road.ts` is one. |
| **scissor** | A rectangle that limits where WebGL writes pixels. Pixels outside the rectangle do not change. |
| **`depthMask(false)`** | The draw writes colour but writes **no** depth value. The depth buffer keeps what it had. |
| **blend / the `over` operator** | The new colour mixes into the colour already on screen, in proportion to alpha. |
| **branchless** | The shader has no `if`/`else`. Every pixel does the same arithmetic. GPU threads run in groups, so a branch makes some threads wait. |
| **lobe** | One round blob with a soft edge. A few lobes together make one cloud silhouette. |
| **parallax** | Near things move more than far things when the camera moves. |
| **fill / overdraw** | The count of pixels the GPU must shade. This is the honest cost of a large quad. |
| **`s`** | The position along the road, in metres. |

### Foundations this RFC builds on

This RFC builds on `ENGINE_FOUNDATIONS.md`:

- **§1 / §2 (projection).** The RFC hook asks each pass to declare *which coordinate space the vertex
  buffer carries at the seam*. The answer here is the sharpest one possible: **screen-space NDC
  directly, `w = 1`, no `Camera::project`, and no camera basis for the geometry**. The quad is a fixed
  full-screen rectangle in NDC. The fragment shader computes the cloud shape. This puts the sky pass
  on the same side of the split as **text**, which also does not project in the vertex stage. The sky
  pass is simpler than text: text carries NDC that `Camera::project` already divided, but the sky
  carries a static `[-1,1]²` rectangle that never changes.
- **§7 (shader — GLSL ES 1.00, branchless).** The cloud shape uses `smoothstep`, `max`, and `mix`
  arithmetic. There is no `if`/`else` colour branch. The shader uses `attribute`, `varying`, and
  `gl_FragColor`, and it declares `precision`.
- **§9 (depth test).** This pass is a **background layer**. It sets `depthMask(false)`, so it writes
  no depth. It draws into the sky band, where the depth is still at the far-clear value. It leaves
  `DEPTH_TEST` enabled. Scenery and text then occlude against the road and the field, exactly as they
  do today. The pass reuses the existing `horizon_ndc_y()` seam for its scissor.
- **§13 (sprites and billboards).** This is the **concept citation**. Real-Time Rendering 4e §13.6
  (p. 554) names **clouds** as the standard *world-oriented* (or viewpoint-oriented) billboard: the
  quad faces the viewer and keeps its up-vector from the world. This RFC cites that concept and then
  **declines it on purpose**. Architecture §2 gives the reason: the road-anchored scenery pass is the
  wrong home for a cloud.
- **§10 / §14 (draw calls and optimization).** This adds one draw call. A program switch is the
  **cheap tier** in the ranking on p. 795. The honest cost variable is **fill / overdraw** over the
  sky band (§14). This RFC is a *feature*, not an optimization, so it needs no Profile Gate.

### What exists today — a flat colour band, with no geometry

The background is a backstop in two parts, inside `render()` (`webgl.ts`):

```
webgl.ts:114   const horizonNdcY = engine.horizon_ndc_y();   // top of the visible road ribbon, ndc_y ∈ [-1,1]
webgl.ts:116   const groundRows  = round(((horizonNdcY+1)/2) * canvas.height);   // rows [0, groundRows] = ground
webgl.ts:123   gl.clearColor(0.6, 0.584, 0.165, 1.0);        // ground (mean grass colour) — the WHOLE canvas
webgl.ts:124   gl.clear(COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT);
webgl.ts:133   this.road.draw();                             // road pass
webgl.ts:138   this.field?.draw();                           // field pass
webgl.ts:147   if (groundRows < canvas.height) {             // ── sky overpaint (the flat blue band) ──
webgl.ts:149     gl.scissor(0, groundRows, canvas.width, canvas.height - groundRows);
webgl.ts:150     gl.clearColor(0.53, 0.81, 0.98, 1.0);       // sky blue
webgl.ts:151     gl.clear(COLOR_BUFFER_BIT);                 // COLOUR ONLY — the depth buffer stays untouched
webgl.ts:152   }
webgl.ts:157   this.scenery?.draw();                         // scenery draws LAST (onto fresh sky; the depth survives)
webgl.ts:162   this.text?.draw();                            // text draws after scenery
```

The sky band at lines 150–151 is a **colour-only scissored clear**. There is no shader, no quad, and
no way to put a cloud in it.

The depth in that band stays at the far-clear value, because nothing above the horizon writes depth.
That fact is what lets scenery draw *after* the overpaint and still reject a sprite that stands behind
a crest, pixel by pixel.

**How the band maps to screen rows — with real numbers.** On this climbing route
`horizon_ndc_y()` returns about `+0.024`. Take a canvas 800 pixels high:

```
groundRows = round(((0.024 + 1) / 2) × 800) = round(0.512 × 800) = round(409.6) = 410
```

So rows 0…410 are ground, and rows 410…800 are sky. The sky band is 390 rows tall in this frame. The
number changes every frame, because the horizon moves with the road.

### The frame region a cloud lives in

```
   ndc_y = +1  ┌────────────────────────────────────────────┐  screen row = canvas.height
               │                                            │
               │             S K Y   B A N D                │  ← the cloud draws HERE
               │      (scissor = rows groundRows..height)   │     (blended over the blue)
               │               __                           │
               │      .-~~-.__.-'  '-.                      │  ← analytic cloud: overlapping smoothstep lobes
               │     (   soft white cloud   )               │
   ndc_y ≈ 0   ├────────────  horizon_ndc_y()  ─────────────┤  ← groundRows (per frame; NOT a fixed line)
               │                                            │
               │          G R O U N D   +   R O A D         │  ← this RFC does not touch these
               │                                            │
   ndc_y = -1  └────────────────────────────────────────────┘  screen row = 0
```

### How a pass is built today

Each pass is one self-contained class in `passes/`. It holds a shader program, its own vertex buffer
(VBO), and a static index buffer. It compiles the program at construction. `webgl.ts:render()` draws
the passes in a fixed order. `passes/road.ts` and `passes/scenary.ts` are the two examples to copy.

A cloud is a new sibling of those files:

- `passes/sky.ts`
- `shaders/sky.vert.glsl`
- `shaders/sky.frag.glsl`

`render()` calls it **between the sky-blue clear (line 152) and scenery (line 157)**.

---

## Decision

1. **An additive pass, not a rewrite.** The sky-blue scissored clear (`webgl.ts:147-153`) stays
   **exactly as it is**. It remains the sky background. A `SkyPass` draws immediately after it, and
   **before** scenery. Nothing touches the clear, so the working sky has **zero regression surface**.
2. **A screen-space quad — it does NOT project.** The pass uploads a static 4-corner `[-1,1]²` NDC
   rectangle one time, in the `push_quad` style with an indexed draw. The vertex shader emits
   `gl_Position = vec4(a_ndc, FAR_Z, 1.0)`. It uses **`w = 1`**, no `Camera::project`, and no camera
   basis for the geometry (the §1/§2 hook). The **fragment shader** computes the whole cloud shape,
   from the interpolated screen coordinate.
3. **The cloud is analytic and branchless** (§7). It is a small union of overlapping circular lobes.
   Each lobe gives `alpha = smoothstep(...)`, and `max` combines the lobes. The colour is a flat
   cloud-white, and the edges are soft. This gives the retro flat-colour look with **zero texture
   asset** (Core Principle 1: a small footprint, and no atlas). The result blends over the blue with
   the standard `over` operator, with `BLEND` on and `depthMask(false)`.
4. **The pass is depth-safe** (§9). It sets `depthMask(false)`, so it writes no depth. It draws into
   the far-cleared sky band. It leaves `DEPTH_TEST` enabled when it exits, so scenery and text occlude
   as before. The pass enables `BLEND` and `depthMask` itself, and it restores both itself.
5. **The parallax is horizontal, and the camera YAW drives it** — not the wall clock (Core Principle
   13). `forward` is the road tangent at `s`. When the road bends, the heading yaws, and the cloud
   sweeps sideways. On a straight road the cloud holds still. One scalar uniform `u_skyOffset` shifts
   the horizontal sampling coordinate of the cloud. A **pure Rust function** computes that value, in
   the pattern of the `horizon_ndc_y()` seam, so `cargo test` can pin it. A `time`-driven shader is
   not acceptable. The vertical placement is **static**, because the camera has no pitch today
   (`forward.y ≡ 0`).
6. **The shape is aspect-corrected** with `u_aspect`, which other passes already send each frame. A
   round lobe then stays round on a wide canvas, instead of becoming a wide oval.

---

## Architecture / Design

### 1. Options considered

| # | Approach | Projects? | New sectors | Asset | Verdict |
|---|----------|-----------|-------------|-------|---------|
| **A** | **A screen-space sky pass with an analytic cloud shader, blended over the existing clear** | No (screen-space NDC) | `shader`, `vram-buffer`, `caller` (+ a proposed `sky`) | none (procedural) | **CHOSEN** |
| B | Replace the sky-blue clear with a full shaded sky quad | No | same | none | Rejected. It adds risk to code that works today. It also needs a plumbing phase that shows no pixel, only to cover that risk. It gains nothing, because the additive path never touches the clear. |
| C | A road-anchored **scenery billboard** (the §13 world-oriented cloud) | Yes (the GPU projects it) | reuses `scenery` | atlas PNG | Rejected — see §2 |
| D | A **textured** sky quad (a cloud PNG that scrolls) | No | opens `texture` (§12) | atlas PNG | Rejected for v1. It opens the whole §12 texture sector: atlas geometry, filtering, premultiplied alpha, and the y-flip. It also needs an authored image, for a decoration that a procedural shape can draw. |

Option **A** is the smallest step that Tiger can trace (Core Principle 2). It needs no asset (Core
Principle 1). It is also correct in meaning, because a cloud has no connection to the road.

The advisor improved the first idea (Option B, "replace the clear") into Option A. That change is what
makes the build **2 phases, not 3**: the pass is *additive*, so there is no risky plumbing phase that
draws nothing. Phase 1 **is** the visible cloud.

### 2. Why this RFC does not use a scenery billboard (Option C)

Real-Time Rendering 4e §13.6 (p. 554) names clouds as the *world-oriented* billboard. So the built
scenery pass (§13) looks like the obvious home. It is the wrong home, for three reasons:

- **Scenery is anchored to the road.** Every scenery instance sits at `C(s) + N(s)·lateral` (the §4
  frame). The draw is also **s-windowed**: each frame does a binary search over instances sorted by
  `s`, and draws one slice (`ENGINE_FOUNDATIONS.md §15`). A cloud has **no `s`**. If you give it one,
  the cloud **moves past the camera as fast as a tree**. That is exactly wrong. A real cloud sits
  almost at infinity and hardly moves.
- **A cloud is at effectively infinite depth**, behind everything else. The scenery pass depth-tests
  each instance into the scene, so a hill can hide a tree. A cloud must simply be the far backdrop.
- **It would need an atlas** (§12): an authored PNG, plus decisions about premultiplied alpha, the
  y-flip, and filtering. One `smoothstep` already draws the shape.

So this RFC cites §13 for the concept, and then declares the **screen-space** simplification on
purpose. A true world-space cloud, which reacts to a camera that *pitches*, is a **Non-goal**. It
becomes interesting only if the camera ever pitches (`forward.y ≠ 0`), which it never does today.

### 3. Frame order and state (the one change to `render()`)

```
   clear(ground + DEPTH)                       webgl.ts:124     (unchanged)
   road.draw()                                 webgl.ts:133     (unchanged)
   field?.draw()                               webgl.ts:138     (unchanged)
   sky-blue scissored clear (COLOUR only)      webgl.ts:147-153 (unchanged — it stays the background)
 ▶ sky.draw()   ◀── NEW                        BLEND on, depthMask(false), the same horizon scissor
   scenery?.draw()                             webgl.ts:157     (unchanged — still onto the sky; the depth survives)
   text?.draw()                                webgl.ts:162     (unchanged)
```

`sky.draw()` does these steps, in this order:

1. Call `gl.enable(SCISSOR_TEST)`, then `gl.scissor(0, groundRows, width, height - groundRows)`. This
   is the **same band** the blue clear uses. The cloud can never paint below the horizon. It stops at
   the horizon line with a hard cut — see the placement Open Question.
2. Call `gl.enable(BLEND)`, then `gl.blendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)`. This is the `over`
   operator (§13 / §5.5).
3. Call `gl.depthMask(false)`. The pass writes no depth. `DEPTH_TEST` keeps its current state
   (enabled).
4. Call `useProgram`. Bind the VBO and the attributes. Set `u_skyOffset` (from the Rust parallax
   function), `u_aspect`, and the cloud-layout uniforms. Then call
   `drawElements(TRIANGLES, 6, UNSIGNED_SHORT, 0)`.
5. Restore the state: `depthMask(true)`, `disable(BLEND)`, `disable(SCISSOR_TEST)`. Leave
   `DEPTH_TEST` **enabled**, because scenery needs it to hide sprites behind hills. The pass saves and
   restores its full state, in the pattern that the scenery and text passes already use.

### 4. The cloud shape (branchless, §7)

This is a **sketch**. The final tuning is a spike. This document does not assert the final numbers.

```glsl
// v_uv is about [-1,1]², and aspect-corrected. u_skyOffset shifts x, for the yaw parallax.
float lobe(vec2 p, vec2 c, float r) {
  return smoothstep(r, r * 0.7, length((p - c) * vec2(u_aspect, 1.0)));  // 1 at the centre → 0 at the edge
}
vec2  p = v_uv - vec2(u_skyOffset, 0.0);
float a = lobe(p, C0, R0);
a = max(a, lobe(p, C1, R1));      // the union of a few lobes → a puffy silhouette
a = max(a, lobe(p, C2, R2));
gl_FragColor = vec4(CLOUD_WHITE, a * CLOUD_OPACITY);   // blended over the blue
```

**How one lobe makes a soft edge — with small numbers.** `smoothstep(edge0, edge1, x)` computes
`t = clamp((x - edge0) / (edge1 - edge0), 0, 1)` and then returns `3t² − 2t³`. Here `edge0 = r` and
`edge1 = 0.7r`, so `edge0` is **larger** than `edge1`. That order is what makes alpha `1` *inside* the
lobe. Take `r = 0.30`, and let `d` be the distance from the lobe centre:

| `d` | `t` | alpha |
|-----|-----|-------|
| 0.00 | clamped to 1 | **1.00** — solid cloud |
| 0.21 (`= 0.7r`) | 1 | **1.00** — the last solid ring |
| 0.255 (the midpoint) | 0.5 | **0.50** — half transparent |
| 0.30 (`= r`) | 0 | **0.00** — fully clear |

So the lobe is solid inside a radius of `0.21`, and it fades to nothing between `0.21` and `0.30`.
That fade band is the soft edge.

**Why the aspect correction is needed — with small numbers.** NDC is `[-1,1]` on both axes, but the
canvas is not square. Take a canvas of 1600 × 800 pixels, so `u_aspect = 2.0`. The `lobe` function
multiplies the `x` distance by `u_aspect`. A point is on the lobe edge when
`(2·dx)² + dy² = r²`. With `r = 0.30`:

- Half-width in NDC: `dx = r / 2 = 0.15` → on screen: `0.15 × (1600 / 2) = 120` pixels.
- Half-height in NDC: `dy = r = 0.30` → on screen: `0.30 × (800 / 2) = 120` pixels.

120 by 120: the lobe is round on screen. Without the `u_aspect` factor, the same lobe would be 240
pixels wide and 120 pixels tall — a flat oval.

The `max` union with `smoothstep` is fully branchless. No thread group has to wait for another (§7 /
§16). The shader uses no `discard`: this pass **blends**, it does not cut pixels out. So the early-z
argument does not apply, and this is a background layer in any case.

### 5. What this RFC does not touch

- **The road, field, scenery, and text passes.** They do not change. The sky pass goes between two
  existing steps, and it owns its own state.
- **`Camera::project` and the projection split.** The sky does not project. So the state of
  `project-in-shader` (road, field, and scenery projected on the GPU; text projected on the CPU) is
  **independent** of this RFC, either way.
- **The sample table, `C(s)`, and the integration.** A cloud is not track geometry.
- **The sky-blue clear.** It stays word for word (Decision 1).

---

## Implementation Plan — sub-task DAG

```
   Phase 1  the sky pass + a static analytic cloud (the visible MVP)
     │   a new SkyPass (program + a static NDC quad VBO + an index buffer); sky.vert/frag.glsl;
     │   wire it into render() after the blue clear; BLEND + depthMask(false) + scissor + restore
     ▼
   Phase 2  the parallax (camera yaw) + polish of the cloud count and layout
         u_skyOffset from a pure Rust parallax function (pinned by cargo test); ≥1 cloud swept by the heading
```

### Phase 1 — The sky pass and a static cloud · prerequisite: none

1. Write `passes/sky.ts` (`SkyPass`). Compile the program from `shaders/sky.vert.glsl` and
   `shaders/sky.frag.glsl`. Upload the static 4-corner `[-1,1]²` NDC quad VBO and the shared
   `[0,1,2,0,2,3]` index buffer (`buildQuadIndices(1)`) **one time** at construction. Always build the
   pass, like `road`. Do not gate it on an atlas.
2. Write `sky.vert.glsl`. It passes the data through: `gl_Position = vec4(a_ndc, FAR_Z, 1.0)`, with
   `w = 1`. Add a `varying v_uv` for the fragment stage. Declare `precision highp float;`.
3. Write `sky.frag.glsl`. Declare `precision mediump float;`. Compute the branchless lobe-union cloud
   (§4). Output `gl_FragColor = vec4(white, alpha)`. Keep `u_skyOffset = 0.0` in this phase, so the
   cloud is static.
4. Edit `webgl.ts:render()`. After line 153, call `this.sky.draw()`. The call scissors to the horizon
   band, enables `BLEND`, sets `depthMask(false)`, draws, and then restores the state. It leaves
   `DEPTH_TEST` enabled. Register `SkyPass` in `passes/index.ts` and in the constructor.
5. **Test gate (objective, seam-aware).** `bun test`, `tsc`, and `svelte-check` are green. The `dist`
   and `dist-core` builds are clean. The cloud **shape is GLSL only**. So its gate is a **visual or
   GL-spy** check (`feedback_enumerate_what_gates_execute_vs_read`,
   `feedback_ground_visual_bug_in_exact_frame`). Check all of these:
   - A white cloud region appears in the sky band, above the horizon.
   - The ground, road, field, scenery, and text pixels do not change. Show a side-by-side capture.
   - There are no console errors during a full sweep of the track.
   - The cloud never paints below the horizon. The scissor holds.
   - At a steep-climb position, where `groundRows == height`, the pass does nothing. There is no sky
     band.
6. **Comprehension gate.**

### Phase 2 — Yaw parallax and cloud layout · prerequisite: Phase 1

7. Add a **pure Rust** parallax function on `Engine`, for example `sky_parallax() -> f32`. It computes
   one horizontal offset value from the camera **heading (yaw)** — the `forward` tangent at the
   player's `s`. It is the tested twin of `horizon_ndc_y()`. `webgl.ts` sends the value to
   `u_skyOffset` each frame. The physical sign: when the camera turns to the right, a distant cloud
   moves to the **left** on screen. The test in step 9 pins that direction.
8. Edit `sky.frag.glsl`. Shift the horizontal sampling of the cloud by `u_skyOffset`. Add at least one
   more lobe cluster, for a fuller sky. The final count and placement follow the Open Question.
9. **Test gate (objective).** `cargo test` pins `sky_parallax()` as a **deterministic function of the
   heading**:
   - A straight road holds one constant heading, so the offset is constant.
   - A bend makes the offset move in one direction only (a monotonic sweep), in the direction step 7
     states.
   - The value does **not** depend on time (Core Principle 13).

   The visual part of the gate: clouds sweep sideways when the road bends, and hold still on a
   straight road; lobes stay round on a wide canvas (the aspect correction); clouds stay above the
   horizon.
10. **Comprehension gate.**

---

## Requirements

### Functional

- [ ] A soft-white cloud is visible in the sky band, above the horizon, blended over the existing
      sky-blue.
- [ ] The cloud parallaxes **sideways with the camera yaw**. It sweeps when the road bends, and it
      holds still on a straight road. A deterministic Rust mapping drives it, pinned by `cargo test`.
      The wall clock does not drive it.
- [ ] The cloud never paints below the horizon. It reuses the `horizon_ndc_y()` scissor. When a climb
      fills the screen, the pass does nothing.
- [ ] Lobes stay round on a wide canvas (the shape is aspect-corrected).

### Non-functional

- [ ] **No new libraries, and no texture asset.** The cloud is procedural GLSL (Core Principle 1).
- [ ] **The pass does not project.** It uses screen-space NDC and `w = 1`. It calls no
      `Camera::project`, and it uses no camera basis for the geometry (the §1/§2 hook). It is
      independent of `project-in-shader`.
- [ ] **The fragment shader is branchless.** It uses `smoothstep`, `max`, and `mix`. It has no
      `if`/`else`, and no `discard` (§7).
- [ ] **The pass is depth-safe.** It sets `depthMask(false)`, and it leaves `DEPTH_TEST` enabled when
      it exits. Scenery and text occlusion do not change. The sky-blue clear stays byte-identical
      (Decision 1).
- [ ] One extra draw call, in the cheap tier: a program switch plus a few uniform sets (§10 / §14).
      The honest cost is the fill over the sky band.
- [ ] `cargo test`, `bun test`, `tsc`, and `svelte-check` stay green. Each new Rust test builds its own
      fixture.

---

## Non-goals

- **Replacing the sky-blue clear.** It stays word for word. The cloud is additive (Decision 1; Option
  B rejected).
- **A road-anchored cloud billboard** (Option C). The scenery pass is the wrong home (Architecture
  §2).
- **A textured cloud atlas, and the `texture` sector (§12), for the sky.** v1 is procedural (Option
  D).
- **A true world-space cloud dome, with perspective.** That waits for a camera that pitches
  (`forward.y ≠ 0`). Today the camera is level by construction. So a screen-space cloud with yaw
  parallax is the faithful model. This RFC cites the §13 world-oriented billboard, and does not build
  it, on purpose.
- **Vertical parallax, and any coupling to the hills.** The camera has no pitch today. So the vertical
  placement of the cloud is static.
- **Animated clouds, morphing clouds, volumetric clouds, a day-night sky gradient, weather (rain), and
  dynamic cloud spawning.** All of these are out of scope. This RFC draws *a* cloud.
- **Drift driven by wind or time.** The camera yaw drives the parallax, not the wall clock (Core
  Principle 13, `feedback_animation_driver_vs_target_axis`).

---

## Open Questions

**All 7 items RESOLVED — Tiger, 2026-08-02 (`OQ=∅`).** Each item below records Tiger's decision, and
whether it followed or overrode the RFC's own lead.

- **Cloud style — RESOLVED, Tiger 2026-08-02: analytic cartoon lobes**, per the RFC's own lean
  (Decision 3: the retro flat look, no asset, branchless). FBM / value-noise puffs and a textured PNG
  (Option D) are declined.
- **Cloud count and placement — RESOLVED, Tiger 2026-08-02: a few clouds, pseudo-random scatter.**
  Not one cloud, and not a fixed hand-made layout. The **horizon hard cut still constrains the
  scatter**: the scissor slices any lobe that goes below the horizon and leaves a flat edge, so the
  scatter must keep clouds **high** in the band (or accept a flat-bottomed cloud near the horizon, on
  the ones that land low). The exact seed / count / distribution is a tuning spike (§ Sub-tasks), not
  asserted here.
- **Parallax driver — RESOLVED, Tiger 2026-08-02: the camera yaw.** Not the player distance `s`, and
  not wall-clock time (`feedback_animation_driver_vs_target_axis` — the driver is now named). This is
  safe for Core Principle 13, and `cargo test` can pin it.
- **Where the parallax mapping lives — RESOLVED, Tiger 2026-08-02: a pure Rust `sky_parallax()`
  function**, the tested twin of the `horizon_ndc_y()` seam. Not a shader-side computation from
  `u_camForward` — that would be a trivial pass-through, but `cargo test` could not pin it.
- **Board sector — RESOLVED, Tiger 2026-08-02: reuse the existing `scenery` sector label** for the
  board bookkeeping row, instead of declaring a new `sky` sector or folding the writes across
  `shader`/`vram-buffer`/`caller`. **This is a legend label only.** The sky pass's own code stays
  exactly as Architecture §2 decided: it is not a scenery billboard, it has no `s`-position, and it
  does not project — `scenery.ts` itself is untouched by this RFC. This overrides the RFC's own
  `sky`-sector lean; Tiger's board-economy call replaces it.
- **Priority — RESOLVED (RFC's own recommendation, no override): rank it with the visual extras**
  (near `camera-turn-in`, close to last). It is decorative and discretionary, not a correctness bug,
  and it does not go ahead of the feature or VRAM backlog.
- **The `FAR_Z` value — RESOLVED (RFC's own recommendation, no override): `z = +1`, the far plane.**
  This passes the `LEQUAL` depth test against the far-cleared sky band. No later primitive shares that
  band before a blend: scenery and text draw after the sky pass, and they blend on top, so there is no
  z-fight to guard against.

---

## Constraints

- **Screen-space — the pass does not project** (the §1/§2 hook). The buffer carries a static `[-1,1]²`
  NDC rectangle with `w = 1`, and there is no `Camera::project`. State this fact in the code. It is
  the sharpest form of §1/§2 compliance.
- **Branchless GLSL ES 1.00** (§7, `feedback_shader_branching`). Use `smoothstep`, `max`, and `mix`.
  Use no `if`/`else` for colour. Declare `precision`. Use `attribute`, `varying`, and `gl_FragColor`.
  Never use the WebGL-2 `in`/`out` keywords.
- **`depthMask(false)`, a full save and restore of the state, and `DEPTH_TEST` left enabled** (§9).
  Scenery needs the depth test to hide sprites behind hills. This pass must not leave it disabled.
  Follow the scenery and text passes.
- **The camera yaw drives the parallax, not the wall clock** (Core Principle 13,
  `feedback_animation_driver_vs_target_axis`). A time driver breaks determinism, and no test can pin
  it.
- **Correct the shape for the aspect ratio** with `u_aspect`, so a lobe does not become a wide oval on
  a wide canvas.
- **Reuse the horizon scissor, and the `groundRows < height` guard.** There is no cloud when the climb
  fills the screen. The cloud can never paint below the horizon.
- **No asset, and no libraries** (Core Principle 1). The cloud is procedural. There is no PNG, no
  atlas, and no `texture` sector.
- **Be honest about the gates** (`feedback_enumerate_what_gates_execute_vs_read`). The cloud **shape**
  is GLSL only, so a **visual / GL-spy** gate covers it (`feedback_ground_visual_bug_in_exact_frame` —
  pin the exact frame, and capture a side-by-side image). The **parallax mapping** has a `cargo test`
  gate. Name which gate covers which claim. Never report a GLSL visual result as a `cargo test` pass.
- **The T5 question tests tracing, not arithmetic** (`feedback_t5_comprehension_no_complex_math`).
- **Draw ASCII first for any spatial explanation** (`feedback_ascii_visualization.md`). The sky-band
  and frame diagrams above are the required form for all further discussion.

---

## Sub-tasks

Phase 1 and Phase 2 above are the sub-task breakdown. The code sketches for the cloud shape (§4) and
for the frame-order edit (§3) are inside those phases.

The final lobe count, the lobe positions, the opacity, and the exact scale of `sky_parallax()` are a
**tuning spike**. The implementation asserts them, not this plan
(`feedback_gather_requirements_before_guessing` covers the FEEL knobs; the Open Questions carry the
leads).

---

## References

| Topic | File / URL |
|-------|-----------|
| **Foundations §1/§2 (the projection hook — declare the space the buffer carries at the seam; here: screen-space NDC, does not project)** | `.claude/ENGINE_FOUNDATIONS.md` §1, §2 |
| **Foundations §7 (GLSL ES 1.00, branchless — the cloud shader)** | `.claude/ENGINE_FOUNDATIONS.md` §7 |
| **Foundations §9 (depth test — a background layer, `depthMask(false)`, keeps the scenery/text contract)** | `.claude/ENGINE_FOUNDATIONS.md` §9 |
| **Foundations §13 (sprites and billboards — clouds as the *world-oriented* billboard, RTR 4e p. 554; cited, then declined on purpose for screen-space)** | `.claude/ENGINE_FOUNDATIONS.md` §13 |
| Foundations §10/§14 (one extra draw call, the cheap tier; fill and overdraw are the honest cost) | `.claude/ENGINE_FOUNDATIONS.md` §10, §14 |
| The flat-colour sky band today (the two-part backstop; the insertion point) | `packages/engine-binding/src/webgl.ts:106-162` |
| The per-frame horizon seam this pass reuses (the scissor and the `groundRows` guard) | `packages/wasm-engine/src/engine.rs:481-522` (`horizon_ndc_y()`) |
| The pass-module pattern to copy (program + VBO + index buffer + state save and restore) | `packages/engine-binding/src/passes/scenary.ts`, `passes/road.ts`, `passes/index.ts` |
| `project-in-shader` — the projection split this RFC is independent of (the sky does not project) | `.claude/tasks/project-in-shader.md`, `.claude/ENGINE_FOUNDATIONS.md` orientation |
| The animation driver is not the target axis (the parallax driver is yaw, not time) | `memory/feedback_animation_driver_vs_target_axis.md` |
| No `if`/`else` in GLSL — use `step`, `smoothstep`, and `mix` | `memory/feedback_shader_branching.md` |
| Name which gate executes and which gate only reads (the GLSL shape needs a visual gate; the parallax needs `cargo test`) | `memory/feedback_enumerate_what_gates_execute_vs_read.md` |
| Ground a visual claim in the exact frame (the Phase-1 visual gate discipline) | `memory/feedback_ground_visual_bug_in_exact_frame.md` |
| Gather the FEEL requirements before you guess (the cloud style, count, and placement are Tiger's) | `memory/feedback_gather_requirements_before_guessing.md` |
| ASCII first for a spatial explanation | `memory/feedback_ascii_visualization.md` |
| Raw WASM and WebGL, zero libraries; a small footprint (procedural, no asset) | `memory/feedback_architecture_performance_goal.md` (Core Principle 1) |
