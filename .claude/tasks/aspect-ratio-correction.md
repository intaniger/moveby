# Task: Aspect-Ratio Correction — the missing perspective aspect term

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

> **Status (2026-06-22).** **IMPLEMENTED (T7)** — executive order (Tiger, 2026-06-22): T3 approve + T4
> begin + a T5 waiver (both phases built continuously; comprehension Qs booked to debt `D = {P1, P2}`,
> discharged at the T8 review). **D1 (global)** built: the aspect term `ndc_x ← ndc_x / aspect` lives in
> the shared `Camera::project`, threaded through an `Engine::camera_at` chokepoint (all 5 sites) +
> `Engine::set_aspect`; the binding feeds the live `canvasW/canvasH`. Self-review caught + fixed one
> regression the global term introduced: the camera-anchored HUD-text inverse-projection (`camera_anchor`)
> now pre-multiplies by `aspect` so HUD anchors stay pinned — it **does** route through `project`
> (correcting this RFC's earlier wrong assumption; see Non-goals). **The road un-stretches** (accepted; a
> `CAMERA_DEPTH` re-tune is the noted follow-up). Gates GREEN: **cargo 128** (all 4 passes — road/field/
> scenery/text — pinned at aspect≠1, plus the `camera_anchor` tripwire + the fail-soft guard, mutation-
> checked), clippy changeset-clean, wasm `.d.ts` += `set_aspect`, tsc 0, **bun 70**, next build 0. A 4-lens
> adversarial workflow returned **0 blocking** (its advisories are folded in). Awaiting the **T8 review**
> (discharge `D`) → `approved`.

---

## Summary

The engine's perspective projection divides screen scale by depth (`scale = CAMERA_DEPTH/cz`) and
applies that **same scale to both axes** (`ndc_x = scale·cx`, `ndc_y = scale·cy`, `camera.rs:94`) —
there is **no aspect-ratio term** in `Camera::project`, in either vertex shader, or in the viewport
setup. NDC `[-1,1]²` is a *square* space; `gl.viewport` then stretches it onto the (landscape) canvas,
so on-screen a quad's shape is `screen_aspect = (worldW/worldH)·(canvasW/canvasH)`. The road absorbed
this silently (a road has no reference aspect), but a sprite carries a known shape — so it is the first
geometry to **expose** the latent distortion, and it makes authoring object `worldSize` unpredictable.
**Decision (D1, Tiger's "global"):** add the standard aspect term to the shared `Camera::project` —
`ndc_x ← ndc_x / aspect` (`aspect = canvasW/canvasH`), vertical and `cz` depth untouched — so a sprite
of `worldSize [w,h]` displays at aspect `w:h`. Because every pass funnels through `Camera::project`,
this corrects road + field + scenery + road-text **consistently** in one place, is `cargo`-testable
behind the pure projection seam (Principle 1), produces **byte-identical OUTPUT at `aspect = 1.0`** (the
default — every existing assertion passes; 3 struct-literal `Camera` test sites + the JS mock take a
mechanical, behaviour-neutral `aspect:1.0` / no-op edit), and is exactly the term `project-in-shader`
would later carry into GLSL. The accepted tradeoff: the road also un-stretches (horizontally narrower) — correct,
but visible; a `CAMERA_DEPTH` re-tune for feel is a noted follow-up, not part of this RFC.

---

## Context

### What exists — and the root cause, verified in code

`Camera::project` collapses camera→clip→NDC into one Rust step (Arch B, Foundations §1–§2) and emits
post-divide NDC with `w = 1`:

```rust
// camera.rs:83-95 — the projection chokepoint EVERY pass funnels through
let scale = CAMERA_DEPTH / cz;            // perspective scale; cz = dot(ray, forward)
Some((scale * cx, scale * cy, scale))     // ndc_x = scale·cx,  ndc_y = scale·cy  — SAME scale, no aspect
```

The same `scale` multiplies the horizontal (`cx`) and vertical (`cy`) camera-space extents. A standard
perspective projection divides the horizontal by the aspect ratio — `ndc_x = (focal/aspect)·cx/cz`,
`ndc_y = focal·cy/cz` — so that a non-square viewport does not distort. **That `/aspect` is absent.**
`CAMERA_DEPTH` cannot rescue it: it is one scalar applied to both axes (`scale`), and Foundations §2
already records it as `1/tan(75°)`, "diverging from textbook `1/tan(FOV/2)` … not corrected here."

Nothing downstream re-introduces aspect:

| Stage | Code | Aspect term? |
|---|---|---|
| Projection (Rust) | `camera.rs:94` — `scale*cx, scale*cy` | **none** |
| Scenery vertex shader | `scenery.vert.glsl:22` — `gl_Position = vec4(a_ndcX, a_ndcY, depthNdc(a_scale), 1.0)` | **none** (pass-through) |
| Road vertex shader | `road.vert.glsl:47` — same pass-through | **none** |
| Viewport (NDC→screen) | `webgl.ts:85-86` `canvas.width=clientWidth; height=clientHeight`, `:99` `gl.viewport(0,0,w,h)` | **none** (maps NDC `[-1,1]²` onto full W×H) |

So the NDC→screen map (Foundations §1, "NDC scaled into the output window", 3D Math Primer Eq. 10.8/10.9
p. 378) scales `1 ndc-x unit → W/2 px` and `1 ndc-y unit → H/2 px`. With `W > H`, an x-unit is more
pixels than a y-unit.

### The distortion, derived

```
WORLD: a SQUARE sprite (9×9 m)     NDC: same scale x&y → still SQUARE     CANVAS 1000×500 (W/H=2)
  ┌─────────┐                         ┌─────────┐                         ┌─────────────────────────┐
  │  9 × 9  │  ──project──►           │  □ = □  │  ──viewport──►          │  ┌───────────────────┐  │
  │ (square)│   ndc_x=scale·cx        │ 9:9 keep│   x-unit=W/2 px         │  │  WIDE — 2:1 box   │  │
  └─────────┘   ndc_y=scale·cy        └─────────┘   y-unit=H/2 px         │  └───────────────────┘  │
                                                                          └─────────────────────────┘
```

**`screen_aspect (px w/h) = (worldW / worldH) × (canvasW / canvasH)`.** A square sprite on a 2:1 pane
renders 2:1. The studio default sprite is `worldSize 3×9` (`ObjectsPanel.tsx:42-43`); on a 2:1 pane it
renders `(3/9)·2 = 0.67` — stubbier than the authored 1:3, and a wider/squarer authored value
(`12×4`, `10×8` — see `scenery_test.rs`) flips fully to landscape. Either way the on-screen shape ≠
the authored `worldSize` shape, which is what makes object dimensions hard to author.

### Every pass projects through `Camera::project` — which is why "global" is one change in one place

`Camera::project` is reached by every emit path via `cam.project(..)` / the `projects!` macro
(`camera.rs:17`): road `vertex_buffer` (`engine.rs:360`), field (`engine.rs:639` → `geometry.rs:144,159`),
scenery (`engine.rs:730,793`), road-anchored text (`engine.rs:831,1016`), and the horizon probe
(`engine.rs:296`). The aspect term added *there* corrects the whole scene at once — one term, one
chokepoint. (This same sharing is why an object-pass-only fix was the *other* option, D2 below; Tiger
chose global.)

### Foundations grounding (reference-attachment)

- **§1** (coordinate spaces / the M/V/P chain) owns the **NDC→screen** stage — "NDC scaled into the
  output window" (3D Math Primer §10.3, Eq. 10.8/10.9 p. 378). The W:H asymmetry of `gl.viewport` is
  exactly this stage; aspect is the term that compensates it.
- **§2** (perspective projection) owns the **focal/FOV** parameterization — `scale = CAMERA_DEPTH/cz`,
  `CAMERA_DEPTH = 1/tan(75°)` (3D Math Primer §6.5; the `focal = 1/tan(FOV/2)` and the aspect divide
  ride Source B / the Scratchapixel projection lesson, named in §2). The aspect term is the standard
  complement to the focal — its **§2 RFC hook**: "declare which space the divide runs in (Arch B Rust
  vs Arch C shader) and preserve `dot(q, forward)` as depth." D1 keeps the divide in Rust (Arch B) and
  preserves `cz = dot(ray, forward)` untouched — only the horizontal extent changes.
- **§13** (sprites & billboards) is the object pass's sector — a sprite "always faces the viewer, with
  per-texel alpha … a real location in the scene" (RTR 4e p. 550). The distortion is *not* a §13
  billboard-orientation defect; it is the §1/§2 projection gap, which §13 geometry merely reveals.

Aspect ratio appears **nowhere** in the foundations cards — confirming this is a genuine gap in the
modeled projection, not a documented idiom. (On settle, add an aspect note to §1/§2.)

---

## Decision

**D1 — add the aspect term to the shared `Camera::project`** (Tiger's "global", 2026-06-22). `Camera`
carries an `aspect` field (default `1.0`); `project` returns `(scale·cx / aspect, scale·cy, scale)` —
the horizontal NDC shrinks by `aspect = canvasW/canvasH`, the vertical and `cz = dot(ray, forward)`
depth (Foundations §2 hook) unchanged. A new `Engine::set_aspect(f32)` stores the live canvas aspect;
`Camera::at` keeps its signature and a `with_aspect` wither applies it at the 5 construction sites, so
existing direct callers are untouched and output is **byte-identical at `aspect = 1.0`**. This corrects
road + field + scenery + road-text consistently (all share `project`), is `cargo`-testable, and is the
term `project-in-shader` will carry into GLSL when it relocates the divide. **Accepted consequence:**
the road un-stretches (horizontally narrower) — the correct rendering; a `CAMERA_DEPTH` re-tune for
feel is a separate follow-up if the narrower road reads wrong.

---

## Architecture / Design

### The fix, and the axis convention

The horizontal NDC is currently `ndc_x = scale·cx`. The aspect term shrinks it by the canvas aspect,
leaving the vertical fixed (the standard convention — correct horizontal; don't change how far ahead
you see):

```
   aspect = canvasW / canvasH                 (≈ 2.0 on a typical landscape pane; 1.0 on a square)
   ndc_x' = (scale · cx) / aspect             (vertical ndc_y = scale·cy UNCHANGED)
   ⇒ screen_aspect = (worldW/worldH)·(1/aspect)·(canvasW/canvasH) = worldW/worldH   ✓ authored shape
```

The pre-existing `CAMERA_DEPTH = 1/tan(75°)` full-angle focal quirk (§2) is **out of scope** — a
separate focal concern; this RFC adds only the aspect term and keeps the vertical focal as built.

### D1 (chosen) — aspect in `Camera::project`: global, testable, byte-identical at 1.0

`Camera { pos, forward, aspect }`; `project` divides `ndc_x` by `self.aspect`; the 5 `Camera::at` sites
(`engine.rs:296/360/639/730/831`) build `Camera::at(&p).with_aspect(self.aspect)`; `Engine::set_aspect`
stores the live aspect, called from the binding's canvas-size sync.

- **Corrects everything consistently** — road, field, scenery, road-text in one regime; a sprite and
  the road it sits beside are projected identically, so objects stay glued *and* a road-spanning gantry
  still spans — no registration concern, no per-card cost.
- **`cargo`-testable** (Principle 1, BLOCKING): a pure-Rust projection fn. `aspect = 2.0` halves
  `ndc_x` for a known point; a card of `worldSize [w,h]` projects to ndc extents in ratio `(w/h)/aspect`.
- **Byte-identical OUTPUT at `aspect = 1.0`** (the default): `Camera::at` keeps its signature (builds
  `aspect = 1.0`); `with_aspect` only changes output when the engine sets a non-1.0 value ⇒ every existing
  assertion passes and any consumer that never calls `set_aspect` is pixel-unchanged. (The 3 struct-literal
  `Camera` test sites + the JS GL-spy mock take a mechanical `aspect:1.0` / no-op compile edit — behaviour
  is unchanged, the *files* are not literally untouched.)
- **Cross-cutting upside:** one term fixes the latent whole-scene distortion and is exactly what
  `project-in-shader` carries when it moves the divide to GLSL — D1 saves that RFC from re-deriving it.
- **Accepted cost:** the road un-stretches (horizontally narrower) — the *correct* rendering, but a
  visible change; `CAMERA_DEPTH` may be re-tuned for feel as a follow-up (out of scope here).

### D2 (considered, not taken) — object pass only

The alternative answer to "apply to object first": correct only the scenery card (pre-scale its world
width by `1/aspect` in `emit_scenery_into`, base-registered so it stays glued to the still-stretched
road), leaving the road untouched. Ruled out by Tiger's "global" choice. Its decisive drawback was
**fundamental to any object-only fix**: with the road stretched, a road-spanning overhead gantry can be
correctly-proportioned (→ narrower than the road ⇒ **under-spans**) *or* span the road, not both — an
object↔road inconsistency only correcting the road (D1) removes. D2 also could not be staged
"objects-first" in the sense of preceding the road fix permanently without that inconsistency. Kept
here as the record of the alternative; D1 is the build.

---

## Implementation Plan

### Phase 1 — aspect in the projection (Rust only)

1. `Camera { pos, forward, aspect }`; `Camera::at(point)` keeps its signature (builds `aspect = 1.0`);
   add `with_aspect(self, a) -> Self`. `project` returns `(scale*cx / self.aspect, scale*cy, scale)`.
2. `Engine::set_aspect(f32)` stores `aspect` on the engine (validate finite & `> 0`, else keep prior —
   fail-soft, viewport input; construction default `1.0`). Apply `.with_aspect(self.aspect)` at the 5
   `Camera::at` sites (`engine.rs:296/360/639/730/831`).
3. **Test gate (objective):** `cargo test` — (a) **byte-identical baseline**: the whole existing suite
   passes unmodified at the default `aspect = 1.0` (and a projection/emit pin byte-for-byte at 1.0);
   (b) `project` at `aspect = 2.0` halves `ndc_x` for a known `cx ≠ 0` point and leaves `ndc_y`
   unchanged; (c) a scenery card of `worldSize [w,h]` emits ndc extents in ratio `(w/h)/aspect` (the
   "displays at authored shape" pin).
4. **Comprehension gate:** AI asks one unpredictable ≤3-line question (trace, not arithmetic).

### Phase 2 — binding wiring + visual verification

5. `SceneRenderer.render` calls `engine.set_aspect(canvas.width / canvas.height)` at the canvas-size
   sync (`webgl.ts:81-87`).
6. Visual verify (headless-Chrome capture against the live studio, the prior-session pattern): a sprite
   of known `worldSize` renders at that on-screen aspect; the whole scene is consistent; measure the
   road-width change and surface the `CAMERA_DEPTH` re-tune question to Tiger.
7. **Test gate (objective):** the studio renders without GL error; the no-aspect-set path (or forced
   `aspect = 1.0`) is pixel-unchanged from today; a placed sprite's captured pixel box matches
   `worldSize` ratio within tolerance.
8. **Comprehension gate:** AI asks one unpredictable ≤3-line question.

---

## Requirements

### Functional
- [ ] A sprite of `worldSize [w,h]` displays on-screen at aspect `w:h`, independent of canvas shape.
- [ ] The aspect is sourced from the live canvas (`canvasW/canvasH`) and updates on resize.
- [ ] Road + field + scenery + road-anchored text are all corrected consistently — objects stay
      registered to the road; a road-spanning gantry still spans.

### Non-functional
- [ ] **Backward-compatible / byte-identical OUTPUT** at `aspect = 1.0` (the default) — every existing
      `cargo` assertion passes (`Camera::at` signature kept via `with_aspect`; 3 struct-literal `Camera`
      test sites + the JS mock take a mechanical no-op edit); a consumer that never sets aspect is
      pixel-unchanged (the `roadside-field`/`scenery` byte-identical-baseline idiom).
- [ ] **Tested behind a pure-fn seam** — the aspect math is `cargo`-verified in `Camera::project`,
      not only on the GPU (Principle 1, BLOCKING; `PRINCIPLES.md §8`).
- [ ] `cz = dot(ray, forward)` depth and `w = 1` are untouched (Foundations §2/§9 hooks); only the
      horizontal extent changes — the dash/divider/UV affine varyings stay correct.
- [ ] No new JS/npm libraries; raw WASM + raw WebGL (Core Principle 1).

---

## Non-goals

- **The `CAMERA_DEPTH = 1/tan(75°)` full-angle focal quirk** (Foundations §2) — a separate focal/FOV
  concern; this RFC adds only the aspect term and keeps the vertical focal as built.
- **Re-tuning `CAMERA_DEPTH` for road feel** — surfaced at Phase 2 as a decision; a follow-up if Tiger
  wants the road's apparent width restored after un-stretching.
- **A configurable FOV / per-axis focal** — `aspect` is the one new projection parameter.
- ~~**Camera-anchored (HUD) text aspect.**~~ **HANDLED HERE (not deferred) — the earlier assumption was
  wrong.** Camera-anchored labels DO route through `Camera::project`: `camera_anchor` inverse-projects the
  view-frame NDC `(x, y)` into a world point that `emit_label` projects back — an exact round-trip the
  global `/aspect` would otherwise break (the anchor would drift to `x/aspect`). The fix lives in this RFC:
  `camera_anchor` pre-multiplies `cx` by `aspect` so the HUD anchor stays at its requested NDC, while the
  glyph extents aspect-correct (un-stretch) like all geometry — pinned by
  `camera_label_anchor_is_aspect_invariant`. **⚠ `text-rendering` must NOT re-apply aspect to HUD labels**
  — they are already corrected here; a second divide would aspect-*squared* the HUD. (Closes the prior
  "soft reconcile point.")

---

## Open Questions

- ~~**Scope: D2 (object-pass only) vs D1 (global, `Camera::project`)?**~~ **RESOLVED → D1 (global),
  Tiger 2026-06-22.** The term goes in the shared `Camera::project`, correcting the whole scene; the
  road un-stretching is accepted (correct rendering). D2 (object-only) is the recorded alternative
  (Architecture/Design) — ruled out because its road-spanning-gantry under-span is fundamental to any
  object-only fix. **`OQ = ∅`.**

---

## Constraints

- **Raw WASM + raw WebGL, zero libraries** (Core Principle 1; `feedback_architecture_performance_goal.md`).
- **Test behind a pure-fn seam** (Principle 1, BLOCKING; `PRINCIPLES.md §8`) — the aspect math is
  `cargo`-tested in `Camera::project`.
- **Deterministic by construction** (Core Principle 13) — output stays a pure function of
  `(track, state, aspect)`; `aspect` is an explicit projection input, not time/iteration-dependent.
- **Backward compatibility** — `aspect = 1.0` ⇒ byte-identical OUTPUT to today; `Camera::at`'s signature
  is kept via a `with_aspect` wither, so direct *function*-callers are untouched; the 3 struct-literal
  `Camera` test sites + the JS mock take a mechanical `aspect:1.0` / no-op edit (the `roadside-field`/
  `scenery` baseline idiom).
- **A correctness claim is a hypothesis until reproduced** (`feedback_verify_review_finding_before_fixing.md`)
  — the "displays at authored shape" claim is pinned numerically (Phase 1 test c) before reliance; the
  road un-stretch is captured (Phase 2), not asserted from a screenshot.
- **ASCII for spatial explanations; derive before code** (`feedback_ascii_visualization.md`,
  `feedback_line_by_line_understanding.md`).
- **Preserve `dot(q, forward)` as depth and `w = 1`** (Foundations §2/§9 hooks) — only `ndc_x` changes.
- **Re-read after Tiger edits** — confirm `camera.rs` / `engine.rs` `Camera::at` sites / `webgl.ts`
  canvas sync at implementation start (the tree is moving — `roadside-objects`, `adjustable-lanes`,
  `scenery-object-rotation` in-review touch the projection/scenery area).

---

## Sub-tasks

### Phase 1 — `Camera::project` (the chokepoint)

```rust
// camera.rs — Camera gains aspect; `at` keeps its signature (existing callers unchanged), a wither sets it:
pub struct Camera { pub pos: Vec3, pub forward: Vec3, pub aspect: f32 }

pub fn at(point: &TrackPoint) -> Camera {
    Camera { /* …pos, forward as today… */ aspect: 1.0 }     // default 1.0 ⇒ byte-identical
}
pub fn with_aspect(mut self, a: f32) -> Self { self.aspect = a; self }

pub fn project(&self, world: Vec3) -> Option<(f32, f32, f32)> {
    // …ray, cx, cy, cz, cull, scale exactly as today…
    Some((scale * cx / self.aspect, scale * cy, scale))      // ← the one new term: /aspect on x only
}
```

```rust
// engine.rs — Engine gains `aspect: f32` (default 1.0) + a setter; the 5 sites carry it:
pub fn set_aspect(&mut self, a: f32) { if a.is_finite() && a > 0.0 { self.aspect = a; } }
// each site: let cam = Camera::at(&player).with_aspect(self.aspect);
```

- Tests (provide their own fixtures — DIP): byte-identical-at-1.0 (the existing emit unchanged);
  `aspect=2` halves `ndc_x`, `ndc_y` equal; a `worldSize [6,9]` card's emitted half-width:height ndc
  ratio = `(6/9)/aspect`.

### Phase 2 — binding

- `webgl.ts` (`SceneRenderer.render`), right after the `canvas.width/height` sync (`:85-86`):
  `this.engine.set_aspect(canvas.width / canvas.height);`
- Headless-Chrome capture: a placed sprite's pixel box ≈ `worldSize` ratio; whole-scene consistency;
  road-width delta → re-tune question.

---

## References

| Topic | File / URL |
|-------|-----------|
| Coordinate spaces / NDC→screen scaling (the aspect compensation point) | `ENGINE_FOUNDATIONS.md` §1 (3D Math Primer 2e §10.3, Eq. 10.8/10.9 p. 378) |
| Perspective projection / focal / `CAMERA_DEPTH=1/tan(75°)` divergence; the aspect term | `ENGINE_FOUNDATIONS.md` §2 (3D Math Primer 2e §6.5; Source B / Scratchapixel for `focal=1/tan(FOV/2)` + aspect) |
| Sprites & billboards — the object pass's sector | `ENGINE_FOUNDATIONS.md` §13 (RTR 4e §13.5–13.6) |
| The projection chokepoint (the one new term, shared by all passes) | `packages/wasm-engine/src/camera.rs:83-95` (`project`), `:42-58` (`at`), `:34-37` (`Camera`) |
| Every pass projects through it | `engine.rs:296/360/639/730/831` (`Camera::at`), `:793/1016` + `geometry.rs:144/159` (`projects!`) |
| Object `worldSize` consumed (the visible distortion) | `engine.rs:763-764` (`half_w`/`height`); `apps/studio/lib/objects.ts`; `ObjectsPanel.tsx:42-43` (default 3×9) |
| Vertex shaders pass NDC straight through (no aspect) | `packages/engine-binding/src/shaders/scenery.vert.glsl:22`, `road.vert.glsl:47` |
| Viewport maps NDC→full canvas (no aspect) | `packages/engine-binding/src/webgl.ts:85-86` (canvas sync), `:99` (`gl.viewport`) |
| §2 hook — preserve `dot(q,forward)`; depth `w=1` | `ENGINE_FOUNDATIONS.md` §2, §9 |
| Cross-cutting upside / collision — `project-in-shader` moves the divide to GLSL (carries aspect) | `.claude/tasks/project-in-shader.md` |
| Collision — `camera-turn-in` extends `Camera::at` (`TrackPoint.offset`) | `.claude/tasks/camera-turn-in.md` |
| Test behind a seam (Principle 1) | `PRINCIPLES.md §8` |
| Byte-identical baseline idiom | `.claude/tasks/roadside-field.md`, `.claude/tasks/roadside-objects.md` (contract 6.1) |
| Reproduce-before-assert | `memory/feedback_verify_review_finding_before_fixing.md` |
