# Task: Scenery Object Rotation (yaw, degrees)

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> Today a scenery object is a **fixed down-road-facing** card: its horizontal axis is locked to the
> road normal `N(s)`, so every billboard faces along the tangent `T(s)` and the author cannot turn it.
> This RFC amends **`engine-scenery-objects.v1`** (additively, in place → `1.1.0-draft`) with one
> optional `rotationDeg` field that **yaws the card about world-up**: the card's horizontal axis
> becomes `h(α) = right(s)·cos α + tangent(s)·sin α`, vertical stays world-up. `rotationDeg` defaults to
> `0` ⇒ **byte-identical to today** (guarantee 6.1 preserved). The accepted tradeoff: a yawed card is
> author-controlled but can read **edge-on** (at α≈90° it faces sideways) — the same edge-on state the
> contract already accepts on bends (guarantee 5), now reachable on purpose. **Roll (in-plane image
> tilt) and pitch are Non-goals** — yaw is the one DOF a roadside prop / angled sign needs.

---

## Context

A scenery object is emitted by `Engine::emit_scenery_into` (`packages/wasm-engine/src/engine.rs:660`).
For each visible object it builds **one world-space quad** on the road frame (Foundations §4):

```
base   = C(s) + N(s)·lateral ,  base.y = sample(s).center.y + elevationM
half_w = sprite.worldSize[0] · scale · 0.5
height = sprite.worldSize[1] · scale
```

The 4 corners (`engine.rs:718`) are placed by walking the **road normal** `N(s) = right(s) =
(cos θ, −sin θ)` for the horizontal axis and **world-up** `(0,1,0)` for the vertical:

```
corner(lat, y) = ( center.x + right_x·lat ,  y ,  center.z + right_z·lat )
lat ∈ { lateral − half_w , lateral + half_w } ,  y ∈ { base_y , top_y }
```

So the quad lies in the plane spanned by `N(s)` (horizontal) and world-up; its **normal is `±T(s)`**
(down-road). In Foundations §13's taxonomy this is the **axial billboard** (world-up fixed) — but with
a *fixed facing* (the road tangent), not a viewer-facing one (Decision 1 / guarantee 5: "faces along
`T(s)`, never the camera").

**Why this is insufficient.** Every card is welded to `T(s)`. An author building a scene in RoadForge
(`apps/studio`, the editable-objects branch) cannot:
- angle a sign **toward** the approaching driver where the road is straight (a billboard turned ~20°);
- run a fence / wall / guard sign **parallel** to the road (α≈90°, the card facing sideways);
- place a row of props at varied headings for visual interest.

The only orientation control today is `lateral` (slide across) and `scale` (size) — there is no heading
lever. `rotationDeg` adds exactly that, as a pure function of the object record (determinism intact).

ASCII — looking **down** from above (world +X right, +Z down-road), card drawn as its horizontal axis:

```
        rotationDeg = 0            rotationDeg = 45            rotationDeg = 90
        (today: faces driver)      (angled)                   (faces sideways: a fence)

   +Z ↑  ════════  ← card         +Z ↑     ╱  ← card         +Z ↑      ║  ← card
      │   (axis ∥ N(s),              │     ╱   (axis = h,        │      ║   (axis ∥ T(s),
      │    normal = T(s))            │    ╱     45° yaw)          │      ║    normal = N(s))
      └──────────► +X               └──────────► +X             └──────────► +X
```

---

## Decision

Add an **optional `rotationDeg: number` (default `0`)** to `SceneryObject`, amending
`engine-scenery-objects.v1` **in place** (additive, non-breaking → version `1.1.0-draft`; §9 "v1
additive-only"). `rotationDeg` is a **yaw about world-up**, in **degrees**, pivoting about the card's
**base foot-center** (`C(s) + N(s)·lateral`). The emit rotates only the **horizontal axis**:

```
α = rotationDeg · π/180
h(α) = right(s)·cos α + tangent(s)·sin α        (unit, in the xz-plane)
corner(off, y) = base + h(α)·off ,   off ∈ { −half_w , +half_w } ,  y ∈ { base_y , top_y }
```

**Sign convention (OQ4, confirmed):** positive `rotationDeg` is **clockwise-from-above** — `h` rotates
`right → tangent` (toward `+X` first). The vertical axis stays world-up; `elevationM`, `scale`, the
UV/grid, the `cz` back-to-front sort, the depth test, and the alpha-blend pass are **untouched**. `rotationDeg = 0` ⇒ `h = right(s)` ⇒ the exact
current emit (guarantee 6.1: byte-identical baseline). Roll and pitch are **Non-goals**.

---

## Architecture / Design

### The rotation math (derive before code — Core Principle 2)

`right(s) = (cos θ, −sin θ)` and `tangent(s) = (sin θ, cos θ)` are both **already exposed** on
`TrackPoint` (`track.rs:75`/`:84`: `tangent_x/z`, `right_x/z`) — no new accessor. Note `tangent =
(−right_z, right_x)`, a +90° in-plane rotation of `right`, so a yaw by α is the standard 2-D rotation of
the horizontal axis inside the road plane:

```
h.x = right_x·cos α + tangent_x·sin α
h.z = right_z·cos α + tangent_z·sin α
```

**Worked check at θ = 0** (heading +Z): `right=(1,0)`, `tangent=(0,1)`.
- α = 0°   → `h = (1·1 + 0·0, 0·1 + 1·0) = (1, 0) = right`  ✓ (today's axis, byte-identical)
- α = 90°  → `h = (1·0 + 0·1, 0·0 + 1·1) = (0, 1) = tangent`  ✓ (card axis ∥ road ⇒ faces sideways)
- α = 45°  → `h = (0.707, 0.707)`  ✓ (angled 45°)

Because the **pivot is `base`** (the foot-center), the card swings about the vertical line through its
placement point — the "post stays, the panel turns" model an editor expects. The corner formula changes
from `center + right·(lateral ± half_w)` to `base ± h·half_w` (mathematically identical at α=0, since
`base = center + right·lateral`).

### Why yaw-about-world-up (and not the alternatives)

| Option | Verdict | Reason |
|---|---|---|
| **Yaw about world-up** (chosen) | ✅ | One DOF, one angle, the heading lever a roadside prop/sign needs; keeps the card vertical (world-up unchanged) so the "stands on the ground" illusion (§13 failure mode) is preserved; minimal emit delta (one axis vector). |
| Roll (in-plane tilt about facing `T(s)`) | ✗ Non-goal | Tilts the *image* (a leaning sign). Rare for ground-planted props; would tilt the vertical axis off world-up, breaking the §13 bottom-anchored standing illusion. Reserve. |
| Pitch (about `N(s)`) | ✗ Non-goal | Lays the card toward/away from horizontal (a road-painted decal). Different primitive (the card no longer "stands"); out of scope. |
| Full 3-axis / rotation matrix | ✗ | Three angles + an orthonormal basis build per corner; over-engineered for the one heading DOF actually requested. The §13 hook (declare the billboard type by its *fixed* vector) wants the fixed vector kept — world-up. |
| Camera-facing billboard | ✗ | Already explicitly rejected by the contract (Decision 1: "never the camera"); orthogonal to this change. |

### Interaction with the existing pass — what does NOT change

- **`cz` back-to-front sort** (`engine.rs:683`, guarantee 6): keyed on `base` (the foot point), which is
  rotation-independent → sort key unchanged. A yawed card extends along `h` instead of `right`, so its
  near/far corner can differ slightly from the base-keyed estimate; the sort is already an approximation
  over the small visible window (the contract accepts s-order-vs-view-depth divergence) — **acceptable;
  flagged as OQ for a worst-case check.**
- **Depth / occlusion** (guarantee 3): each corner is projected by `Camera::project` and carries its own
  `a_scale = CAMERA_DEPTH/cz`; rotation only moves corners in world space → depth test unaffected.
- **UV / grid / blend** (guarantees 6, 8): the `÷scale` perspective UV and the `[u0,v0,u1,v1]` cell are
  per-corner and orientation-free → untouched.
- **Determinism** (guarantee 6.2 / Core Principle 13): `h(α)` is a pure function of the fixed record →
  the `cargo test` emit seam stays FACT-gate-able.

### Text-label inheritance (OQ5 — resolved yes)

`text-rendering`'s **road-anchored** label is, by its own design, the scenery roadside-object frame
(track `N(s)`, world-up, no backface flip). So the *same* `h(α) = right·cos α + tangent·sin α` swap
applies verbatim to the road group of its glyph emit — `rotationDeg` is added to the road-anchored
`TextLabel` (`engine-text.v1`), default 0, byte-identical baseline, identical O-style finite check.
The **camera-anchored** label is view-frame (NDC `x,y`, `z` = size, always-on-top) — it has no road
frame, so world-up yaw is undefined there and it does **not** inherit (Non-goal).

**Sequencing.** `text-rendering` is `accepted` but **unbuilt** (no road-label emit exists yet), so this
RFC does **not** hard-depend on it. The rotation *semantics* are defined once here; the text-label half
is a **W3-style hand-off** — specified into `engine-text.v1`, adopted when text-rendering builds (it
already declares a "mirror the scenery module surface, reconcile at settle" soft-dep) — unless
text-rendering lands first, in which case a Phase 3 here adds it as the same one-axis swap. Either way
the `text` sector touch is **soft** (additive field + the road-group axis), never a renderer/GLSL edit.

### Contract amendment surface (v1 → 1.1.0-draft, additive)

- **§4 schema** — `SceneryObject` gains `rotationDeg?: number` (TS) / `#[serde(default)] rotation_deg:
  f32` (Rust, `camelCase`); `EngineConfig` unchanged. Appendix-A internal `Object` gains `rotation_deg`.
- **§5 errors** — new **O6**: `rotationDeg` non-finite (`NaN`/`±∞`) ⇒ throw at `new Engine(...)`. Any
  finite degree is legal (heading wraps mod 360; no range clamp — a build-time author value,
  `feedback_build_time_input_not_untrusted`).
- **§6 guarantees** — new **guarantee 10 (Rotation)**: `rotationDeg` yaws the horizontal axis about
  world-up; default 0 reproduces guarantee 6.1 byte-for-byte; vertical axis stays world-up.
- **§1 scope / §9 reserved** — move roll/pitch into the reserved list; note yaw is **in** v1.1.

---

## Implementation Plan

### Phase 1 — Engine: field + emit + tests (the contract amendment, K-core)

1. Add `rotation_deg` to the Rust `SceneryObject` (`contract.rs`) with `#[serde(default)]` and the TS
   `SceneryObject` (the contract doc §4) — default `0`.
2. Add **O6** to `validate_scenery` (the `SceneryError` enum + `code()` `SCENERY_*` mapping) — reject
   non-finite `rotationDeg`; add to the O-table in table order.
3. In `emit_scenery_into` replace the `right`-only `corner(lat, y)` closure with the rotated axis: compute
   `α`, `h.x/h.z` from `right_x/z` + `tangent_x/z`, set `base = center + right·lateral`, and place corners
   `base ± h·half_w`. (At α=0 this is provably the current emit.)
4. Amend the contract doc `engine-scenery-objects.v1.md` (§1/§4/§5/§6/§9 + version line → `1.1.0-draft`).
5. **Test gate (objective):** `cargo test` green, with four new pins —
   (a) `rotation_zero_is_byte_identical_to_unrotated` (α=0 emit == pre-amendment baseline buffer);
   (b) `rotation_90_makes_the_card_axis_parallel_to_the_tangent` (a non-axis-aligned `s` so `h ≈ tangent`,
   corners verified along `T(s)`); (c) O6 rejects `rotationDeg = NaN`;
   (d) **`a_yawed_card_still_composites_back_to_front`** (OQ3) — a card swung far along `h` (a wide
   sprite at α≈90°), verify the emitted vert order is still far→near correct under the base-keyed `cz`
   sort, or document the residual the small-window approximation accepts. Plus `clippy` clean and the
   existing GL-spy bun suite unchanged (no renderer/shader edit — emit-only).
6. **Comprehension gate (subjective):** AI asks one unpredictable ≤3-line question.

### Phase 2 — Studio: RoadForge rotation control + round-trip (the consumer)

1. Thread `rotationDeg` through `apps/studio/lib/objects.ts` (`SpritePlacement`/`SignPlacement` →
   `SceneryObject`), default `0`; add a rotation input to `ObjectsPanel`; pass through the engine adapter
   and the export/import JSON payload (round-trip).
2. **Test gate (objective):** `tsc --noEmit` 0, `bun test` green (extend the objects round-trip test to
   pin `rotationDeg` through build + export/import), `eslint` on the changeset, `next build` ✓.
3. **Comprehension gate (subjective):** one ≤3-line question.

> One-phase-one-MVP: Phase 1 alone is a shippable contract amendment (any client can author rotated
> objects); Phase 2 makes RoadForge author them. **Both phases ship in this RFC — K = 2** (OQ1 resolved
> 2026-06-21).

---

## Requirements

### Functional

- [ ] A `SceneryObject` may carry `rotationDeg` (degrees, default 0); the card yaws about world-up.
- [ ] `rotationDeg = 0` renders byte-identical to today (no `rotationDeg`).
- [ ] Non-finite `rotationDeg` throws `JsError` at construction (O6), atomic, fail-loud.
- [ ] (P2) RoadForge can set, preview, and export/import an object's rotation.

### Non-functional

- [ ] Determinism preserved — emit is a pure function of the fixed object list (FACT-gate-able).
- [ ] No new per-frame allocation; emit cost is `+1 sincos` + 2 muls per visible object (negligible).
- [ ] No renderer / GLSL / shader change — geometry is emitted in Rust, the pass is unchanged.
- [ ] Additive, non-breaking — absent field reproduces v1 exactly.

---

## Non-goals

- **Roll** (in-plane image tilt about `T(s)`) and **pitch** (about `N(s)`) — reserved (§9). Yaw only.
- **Camera-facing billboards** — explicitly rejected by the contract Decision 1; unrelated.
- **A rotation animation / per-frame spin** — `rotationDeg` is static construction data, like `lateral`.
- **Rotating the *camera-anchored* text labels** — those are view-frame (NDC `x,y`, no road frame), so
  yaw about world-up is undefined for them. (Road-anchored labels **do** inherit yaw — OQ5 resolved yes;
  see Design + the text-rotation note below.)
- **Re-deriving `r = u × n`** for a pitching camera — `forward.y = 0` is load-bearing (§13); not touched.

---

## Open Questions

- **~~OQ1 — Phase 2 in scope?~~ RESOLVED 2026-06-21 → K = 2.** This RFC ships the RoadForge studio
  wiring (Phase 2) as well as the engine amendment (Phase 1).
- **~~OQ2 — Roll too?~~ RESOLVED 2026-06-21 → yaw only.** Roll/pitch stay Non-goals (reserved §9); the
  Decision (yaw about world-up) stands.
- **~~OQ3 — `cz`-sort worst case.~~ RESOLVED 2026-06-21 → add the test.** P1 gate (d) proves a yawed
  card still composites back-to-front under the base-keyed sort (or documents the accepted residual).
- **~~OQ4 — Sign convention.~~ CONFIRMED 2026-06-21.** Positive `rotationDeg` = clockwise-from-above:
  `h` rotates `right → tangent` (toward `+X` first). Locked — matches the RoadForge editor's sense.

**`OQ = ∅`** (all five resolved 2026-06-21) — the T3 guard is met; awaiting Tiger's **explicit `approve`**
to reach `accepted` (answering OQs is not approval; T4 still refuses until `accepted`).
- **~~OQ5 — Should `text-rendering`'s road labels inherit `rotationDeg`?~~ RESOLVED 2026-06-21 → yes.**
  The road-anchored label mirrors the scenery road frame (`engine-text.v1`: track `N(s)`, world-up, no
  flip), so it inherits the identical yaw. **Ownership / sequencing** (see Design): `text-rendering` is
  `accepted` but **unbuilt** — so the text-label half is implemented **wherever the ordering lands**:
  if text-rendering is still unbuilt when this RFC reaches `in-progress`, the field + `h(α)` semantics
  are specified into `engine-text.v1` and text-rendering **adopts them at its own build** (its already-
  declared "mirror roadside-objects' module surface, reconcile at settle" soft-dep — a W3-style hand-off,
  not a new phase here); if text-rendering **has landed** first, a Phase 3 adds `rotationDeg` to its
  road-label emit (the same one-axis swap as P1). Camera-anchored labels do **not** inherit (Non-goal).

---

## Constraints

- **Byte-identical baseline** (guarantee 6.1, Core Principle 13) — `rotationDeg` absent/0 ⇒ no change.
- **Fail-loud at the construction boundary** (Core Principle 3, §5) — non-finite ⇒ `JsError`, never a
  silent default or a `NaN` that renders garbage.
- **No new accessor / no renderer touch** — reuse `tangent_x/z` + `right_x/z`; emit-only (Core Principle
  1: keep the GL seam thin, geometry behind the pure `cargo test` emit fn — §1 "test behind a seam").
- **Deterministic by construction** (§13 calibration) — `h(α)` is a pure fn of `(track, object)`.
- **Studio round-trip integrity** (P2) — export then import must preserve `rotationDeg` exactly.

---

## Sub-tasks

**P1.3 — the rotated corner closure** (`emit_scenery_into`, replacing `engine.rs:718`):

```rust
// Yaw the horizontal axis about world-up by rotationDeg (engine-scenery-objects.v1.1 guar. 10).
// h(α) = right·cos α + tangent·sin α — a 2-D rotation of the in-plane horizontal axis. α=0 ⇒ h=right
// ⇒ the byte-identical baseline. tangent = (−right_z, right_x); both already on TrackPoint, no new accessor.
let (sin_a, cos_a) = (obj.rotation_deg.to_radians()).sin_cos();
let h_x = lp.right_x() * cos_a + lp.tangent_x() * sin_a;
let h_z = lp.right_z() * cos_a + lp.tangent_z() * sin_a;
let base_x = lp.center.x + lp.right_x() * obj.lateral;
let base_z = lp.center.z + lp.right_z() * obj.lateral;
// A corner at signed offset `off` (m from base along h) and height `y`. Vertical stays WORLD up.
let corner = |off: f32, y: f32| Vec3 { x: base_x + h_x * off, y, z: base_z + h_z * off };
// corners then use ±half_w as `off` (was lateral ± half_w along `right`):
//   corner(-half_w, base_y), corner(half_w, base_y), corner(-half_w, top_y), corner(half_w, top_y)
```

**P1.1/1.2 — schema + O6** (`contract.rs`):

```rust
pub struct SceneryObject {
    s: f32, lateral: f32, sprite: u16,
    #[serde(default)]         elevation_m: f32,
    #[serde(default = "one")] scale:       f32,
    #[serde(default)]         rotation_deg: f32,   // 0.0 = down-road facing (today)
}
// validate_scenery → O6: if !obj.rotation_deg.is_finite() { return Err(SceneryError::RotationNotFinite{..}) }
```

```ts
// contract §4 — additive:
export interface SceneryObject { /* … */ rotationDeg?: number; }  // default 0 — yaw about world-up, degrees
```

---

## References

| Topic | File / URL |
|-------|-----------|
| Amended contract (the target) | `.claude/contracts/engine-scenery-objects.v1.md` §1/§4/§5/§6/§9 |
| Foundations — billboards/sprites; the fixed-vector RFC hook | `ENGINE_FOUNDATIONS.md` §13 (axial billboard, world-up fixed) |
| Foundations — texturing / atlas (unchanged here) | `ENGINE_FOUNDATIONS.md` §12 |
| Foundations — road frame `N(s)`/`T(s)`, `(s, lateral)` model | `ENGINE_FOUNDATIONS.md` §3, §4 |
| Foundations — `Camera::project`, the M/V/P chain | `ENGINE_FOUNDATIONS.md` §1, §2 |
| Foundations — determinism (FACT gate) | `ENGINE_FOUNDATIONS.md` §11 |
| Current emit (where rotation slots in) | `packages/wasm-engine/src/engine.rs:660-756` (`emit_scenery_into`) |
| `right`/`tangent` accessors (reused, no new code) | `packages/wasm-engine/src/track.rs:75, 84` |
| Owner RFC of the base feature | `.claude/tasks/roadside-objects.md` |
| Studio consumer (P2) | `apps/studio/lib/objects.ts`, `ObjectsPanel`, the export/import payload |
| Build-time input ⇒ ADVISORY/fail-loud, not untrusted | `memory/feedback_build_time_input_not_untrusted.md` |
| Deterministic, branchless geometry | `memory/feedback_shader_branching.md`; `PRINCIPLES.md §11` |
