# Task: Scenery Rotation Origin (configurable pivot — especially for roll)

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> This is the **third iteration of the rotation lineage** — `scenery-object-rotation` (v1.1, yaw about
> world-up) → `scenery-object-animation` (v1.4, the full 3-axis `R = R_yaw·R_pitch·R_roll`, all animatable)
> → **this RFC** (the *pivot* the rotation turns about). It amends **`engine-scenery-objects`** additively,
> in place, with one optional `rotationOrigin` field.
>
> Today all three rotation axes pivot about a **single hardcoded point — the card's bottom-center foot**
> `C(s) + N(s)·lateral` (`engine.rs:1249`, guarantee 10). For **yaw** that is exactly right ("the post
> stays, the panel turns"). For **roll** it is usually wrong: a real object that rolls turns about its
> **hub** (a spinning wheel / windmill / fan), or **one end** (a clock hand, a level's needle), or its
> **top** (a hanging sign that swings) — *not* its foot. An animated `rollDeg` about the foot can only
> ever make an **inverted-pendulum metronome**; you cannot author a spinning wheel at all.
>
> `rotationOrigin` is a **2-D pivot in the card's own plane**, in the **CSS `transform-origin` convention** —
> `originX ∈ [0, 1]` (0 left edge, 0.5 center, 1 right edge) and `originY ∈ [0, 1]` (0 foot, 0.5 middle, 1
> top). The **whole** 3-axis rotation pivots about it (roll is the motivating case, but a shared origin also
> gives yaw a **hinge-edge "door" pivot** and pitch a top/bottom pivot for free). Default `[0.5, 0]` =
> bottom-center ⇒ **byte-identical to today** (guarantee 10 baseline preserved). The origin is **bounded
> to the card's own rectangle** — a load-bearing constraint, not a convenience: an off-foot pivot
> *translates* the rendered card away from its foot, and the `cz` sort / far-cull key on the foot, so the
> bound is what keeps that translation ≤ card-size (the small-window residual yaw already accepts).
> **Unbounded / external pivots are reserved** (§9) — they move the card arbitrarily far from its
> sort/cull anchor and need their own cull analysis. Roll's *semantics* (the `rotate()` composition + the
> foot pivot) are `scenery-object-animation`'s deliverable, currently **implemented + in-review, not
> approved** — this RFC builds on that emit *as it stands in-tree*, reconciling if its pivot/composition
> moves at that RFC's settle.

---

## Context

A scenery object is emitted by `Engine::emit_scenery_into` (`packages/wasm-engine/src/engine.rs:1115`).
Since **v1.4** (`scenery-object-animation.md`) each card carries three rotation angles — `rotationDeg`
(yaw about world-up ê_y), `pitchDeg` (about the card's right ê_x), `rollDeg` (about its facing normal
ê_z) — composed as `R = R_yaw · R_pitch · R_roll` and applied to the card's local frame. The emit builds
the rotated world axes and places the 4 corners (`engine.rs:1230–1256`):

```
right_w = R · ê_x ,  up_w = R · ê_y            (ê_x = right = N(s), ê_y = world-up, ê_z = tangent = T(s))
foot    = C(s) + N(s)·lateral ,  foot.y = sample(s).center.y + elevationM       (the PIVOT — hardcoded)
corner(lx, ly) = foot + lx·right_w + ly·up_w ,   lx ∈ {−half_w, +half_w} , ly ∈ {0, height}
```

So the card's local point `(lx, ly) = (0, 0)` — its **bottom-center** — always maps to `foot`, and the
whole card rotates about that one point. `foot` is the natural pivot for **yaw** (turning a roadside sign
about its supporting post) and it is what makes the §13 "stands on the ground" illusion hold for an
upright card.

**Why this is insufficient — the pivot is the wrong DOF for roll.** Roll spins the card **in its own
plane** (the face you see). About the *foot*, that plane-spin is an orbit around the bottom edge: the
card swings up sideways like a boom or a metronome. Nothing in a normal scene rolls that way. The things
an author actually wants to roll turn about a *different* point:

- a **windmill / pinwheel / fan / spinning wheel** rolls about its **hub** (center);
- a **clock hand / gauge needle / railway signal arm** rolls about **one end**;
- a **hanging sign / pub board / pendant** rolls (swings) about its **top edge**.

None of these is expressible today, because the pivot is welded to the foot. `rotationOrigin` adds the
missing lever — the point the rotation turns about — as a pure, static function of the object record
(determinism intact, §11). It is the direct analog of CSS `transform-origin`: a property that changes
*where* a transform pivots, with **no effect until the object is actually rotated**.

ASCII — a card **rolling** (spinning in its own plane), three origins, drawn face-on:

```
   origin [0.5, 0]  (foot, today)    origin [0.5, 0.5]  (center)     origin [0.5, 1]  (top)
   → metronome / boom               → wheel / windmill              → hanging pendant

    ┌───┐                              ┌───┐                          ┌─●─┐  ← pivot (fixed)
    │   │  card orbits                 │   │  ↺ spins about           │   │
    │   │  its bottom edge             │ ● │  its own center          │   │  card swings
    │   │                              │   │  (hub fixed)             │   │  below the pivot
    └─●─┘  ← pivot (foot)              └───┘                          └───┘
     ↺ swings up sideways             corners circle the hub           ↺
```

---

## Decision

Add an **optional `rotationOrigin: [number, number]` (default `[0.5, 0]`)** to `SceneryObject`, amending
`engine-scenery-objects` **in place** (additive, non-breaking; §9 "v1 additive-only"). It is a **2-D
pivot in the card's own plane**, expressed in the **CSS `transform-origin` convention**:

```
originX ∈ [0, 1]    0 = left edge , 0.5 = center , 1 = right edge      (CSS transform-origin convention)
originY ∈ [0, 1]    0 = foot/bottom , 0.5 = middle , 1 = top          (a fraction of height)
```

The **whole** 3-axis rotation `R = R_yaw·R_pitch·R_roll` pivots about this point instead of the fixed
bottom-center foot. Everything else — `elevationM`, `scale`, the UV/grid cell, the `cz` back-to-front
sort *key*, the depth test, the alpha-blend pass — is **untouched**.

**Bounded to the card's own rectangle — a load-bearing constraint.** `[0,1] × [0,1]` is exactly "the
pivot lies somewhere on the card." This is *not* a convenience clamp (contrast O6, where any finite
`rotationDeg` is legal because a rotated card never leaves its foot). An off-foot pivot **translates** the
rendered card away from the foot (derived below); the `cz` sort and the far-cull key on the foot, so the
bound is what keeps that translation ≤ card-size — the *same* small-window residual a yawed card already
lives with (`scenery-object-rotation` OQ3). An origin **outside** the card would move the body arbitrarily
far from its sort/cull anchor, so **external / unbounded pivots are reserved** (§9) pending their own cull
analysis (a widened far-cull / a projected bounding estimate). Out-of-range throws (new O-code below),
loud, at construction — a build-time author error (`feedback_build_time_input_not_untrusted`).

**Default `[0.5, 0]` ⇒ byte-identical to today.** Stronger, and load-bearing for the guarantee: **any origin
combined with zero rotation is also byte-identical** — the origin *cancels* at identity rotation (derived
below), so it perturbs **only a rotated card**. `rotationOrigin` on an un-rotated object is a no-op.

**Roll is the motivating case** (origin `[0.5, 0.5]` → a spinning wheel; `[0.5, 1]` → a swinging pendant), but
**one origin shared by all three axes** is the minimal and most general design: it also lets **yaw** hinge
about an edge (`originX ∈ {0, 1}` → a gate/door swinging open on its hinge) and **pitch** tip about the top or
bottom. Per-axis pivots are rejected as over-engineered (see the table).

---

## Architecture / Design

### The pivot math (derive before code — Core Principle 2)

A rotation about an arbitrary pivot `P` is "translate the pivot to the origin, rotate, translate back":
`x' = P + R·(x − P)`. Applied to a card corner, with the pivot expressed in the card's own local frame as
`(px, py)`:

```
px = (originX − 0.5)·2·half_w                       (fraction → local metres; half_w = worldSize[0]·scale·0.5,
                                                     so 2·half_w = full width; originX 0.5 ⇒ px 0 = center)
py = originY · height                               (height = worldSize[1]·scale; originY 0 ⇒ py 0 = foot)

pivot_world = foot + px·right_unrot + py·up_unrot   (UN-rotated axes: right_unrot = N(s), up_unrot = world-up)
corner(lx, ly) = pivot_world + (lx − px)·right_w + (ly − py)·up_w
```

`right_w`/`up_w` are the **rotated** card axes already built by the emit (`R·ê_x`, `R·ê_y`); `right_unrot`/
`up_unrot` are the **un-rotated** frame axes. The only new arithmetic is `pivot_world` (one scaled offset)
and the `(lx − px)`, `(ly − py)` shifts — 4 muls + 2 adds per visible object, no new allocation.

**Worked check 1 — default `[0.5, 0]` (byte-identical baseline):**
`px = (0.5 − 0.5)·2·half_w = 0`, `py = 0` ⇒ `pivot_world = foot` ⇒ `corner = foot + lx·right_w + ly·up_w`
= **the v1.4 formula, byte-for-byte** (guarantee 10 baseline; tested by `rotation_origin_default_is_byte_identical`).

**Worked check 2 — any origin, zero rotation (the origin cancels):**
At identity rotation `right_w = right_unrot`, `up_w = up_unrot`, so
`corner = foot + px·right + py·up + (lx − px)·right + (ly − py)·up = foot + lx·right + ly·up` — the `px`,
`py` terms cancel exactly ⇒ **v1.4 byte-for-byte again**. So `rotationOrigin` is a no-op on an un-rotated
card; it only ever moves a *rotated* one. (Tested by `origin_with_zero_rotation_is_byte_identical`.)

**Worked check 3 — roll about the center `[0.5, 0.5]` (the wheel):**
`px = (0.5 − 0.5)·2·half_w = 0`, `py = 0.5·height` ⇒ `pivot_world = foot + 0.5·height·world-up` = the card's **geometric
center**. Under pure roll (about ê_z, in-plane), the 4 corners rotate rigidly about that center, each
tracing a circle of radius `√(half_w² + (0.5·height)²)`. The center stays fixed → a spinning card = a
**wheel / windmill**. (Tested by `roll_about_center_holds_the_geometric_center_fixed`.)

### The cull / sort residual an off-foot pivot introduces (the discriminating detail)

A foot-welded `rotationDeg` never moved the card off its foot; a movable pivot **does**. The card's
displacement of local point `(lx, ly)` from where v1.4 put it is

```
Δ = px·(right_unrot − right_w) + py·(up_unrot − up_w) ,   |Δ| ≤ (|px| + |py|) · 2   ≈  card-size
```

bounded by the pivot offset — and the pivot offset is bounded by the origin bound (`|px| ≤ half_w`,
`|py| ≤ height`). The `cz` back-to-front sort keys on `base`/`foot` (`engine.rs:1176`), the far-cull on
that same `cz` (`CULL_MAX_CZ`), and the `s`-window on `obj.s`. **The sort *key* is unchanged** (the origin
never enters it) — but the rendered body of a rotated off-foot card no longer sits *at* its key, so the
sort's *correctness* degrades by ≤ card-size. This is exactly the residual class the yaw RFC's OQ3 already
accepts (a yawed card extends along `h`, so its near/far corner differs from the base-keyed estimate). The
**bound is what keeps it in that accepted regime**; an external pivot would blow past it. `max_s_displacement`
(the animation window-widening) covers the **s-axis** displacement of an *animated* position — it does
**not** cover this **world-space** translation, and does not need to: the translation is ≤ card-size and the
culls carry margin. Gate (e) below pins this; an external-pivot extension (§9) would have to widen the cull.

### Why one shared 2-D origin (and not the alternatives)

| Option | Verdict | Reason |
|---|---|---|
| **One `[originX, originY]` for all 3 axes, in-plane, bounded** (chosen) | ✅ | One pivot substitution in the corner formula; byte-identical at default *and* at zero-rotation; solves roll (the ask) and gives yaw a hinge / pitch a top-bottom pivot for free; the bound keeps the cull residual = yaw's accepted residual. |
| Roll-only pivot | ✗ | Arbitrary restriction. The same substitution serves all three axes at no extra cost; a hinged gate (yaw about an edge) is as real as a windmill. |
| Per-axis pivots (`rollOrigin`, `yawOrigin`, …) | ✗ | 3× the fields + 3 nested rotations about 3 points; over-engineered for a heading/tilt DOF. No use case needs distinct per-axis pivots. |
| 3-D origin (also along the facing ê_z) | ✗ reserve | A depth pivot only bites under yaw/pitch (out-of-plane) and describes a card *orbiting* a point in front of it — exotic. Flat billboards pivot in-plane; reserve the ê_z origin (§9). |
| Unbounded / external pivot (`originX = 5`) | ✗ reserve | Moves the card meters off its foot-keyed sort/cull anchor — genuinely stresses the culls (a Ferris-gondola-on-a-hub effect). Real, but needs its own cull-widening analysis; reserved (§9). |
| Absolute-metres origin | ✗ | Would drift relative to the card under an animated `scale`. Fractions are scale/worldSize-independent — a hub at `[0.5, 0.5]` stays centered at any size. |

### Interaction with the existing pass — what does NOT change

- **`cz` back-to-front sort** (`engine.rs:1176`, guarantee 6): keyed on `foot`, which `rotationOrigin`
  does not move → **sort key unchanged**. Correctness residual ≤ card-size (bounded, above) — the accepted
  yaw-OQ3 regime; gate (e).
- **Far-cull / near-"past"-cull / behind-camera cull** (`object-far-cull.md`): the 4-corner behind-camera
  cull projects the *moved* corners and works unchanged; the `s`-window and `CULL_MAX_CZ` key on the
  unchanged foot/anchor, residual bounded as above.
- **Depth / occlusion** (guarantee 3): each corner is projected individually by `Camera::project` with its
  own `a_scale = CAMERA_DEPTH/cz`; the pivot only moves corners in world space → depth test unaffected.
- **UV / grid / blend** (guarantees 6, 8, 11): per-corner and orientation/origin-free → untouched.
- **Rotation composition** (guarantee 10): `R = R_yaw·R_pitch·R_roll` is unchanged; the origin changes only
  *what point the corners are measured from*, not the rotation itself. v1.4's world-up-invariant surrender
  already happened — the origin does **not** re-open the §13 fixed-vector question.
- **Animation** (guarantee 12): `rotationOrigin` is **static** (not an animatable prop) — it is the frame
  the animated `rotationDeg`/`pitchDeg`/`rollDeg` pivot about. `resolve_prop` is untouched; the origin is
  read once per card in the build loop.
- **Determinism** (guarantee 6.2 / Core Principle 13): `pivot_world` is a pure function of the fixed origin
  and the resolved `scale`/`worldSize` → the `cargo test` emit seam stays FACT-gate-able.

### Dependency & sequencing — atop an unsettled foundation

This RFC's Decision is **contingent on the 3-axis rotation emit as it currently stands in-tree**
(`engine.rs:1220–1256`: the `rotate()` composition + the foot pivot). That emit is
`scenery-object-animation.md`'s deliverable — board status **`implemented`, in-review (→Tiger), not
`approved`**. Its pivot/composition could still move under Tiger's track-T; if it does, **reconcile this
RFC at that RFC's settle** (a soft, order-sensitive compose, not a write-write collision — both touch the
same `emit_scenery_into` corner block). The whole **v1.4–v1.7 scenery stack** (animation, keyframes, idle
oscillation, shape-equation) is likewise unshipped and in-review — a **Clearance/scheduling** fact for the
board, not a well-formedness blocker: the code these features add is in-tree and this RFC builds on it, the
same way `scenery-object-rotation` built on `roadside-objects`' committed-but-then-in-review tree.

The **compelling use case is a bundle**: `rotationOrigin` (static pivot) × an **animated or oscillated
`rollDeg`** (`animate.rollDeg` v1.3 / `oscillate.rollDeg` v1.5) = a windmill that actually turns. A static
rolled card about its center is just a tilted card; the motion comes from the (already in-tree) roll
animation. Worth naming so the value is evaluated against the whole unshipped stack, not this field alone.

### Contract amendment surface (additive; renumbers to the then-next version at its own landing)

- **§4 schema** — `SceneryObject` gains `rotationOrigin?: [number, number]` (TS) / `rotation_origin:
  [f32; 2]` (Rust), default `[0.5, 0]`. Decoded via `opt_f32_array::<2>` default `[0.5, 0.0]` — the
  `cellSpan` / `dividerColor` twin (a non-zero decode default is idiomatic here: `scale`=1, `cellSpan`=[1,1],
  `dividerColor`=[1,1,1]; serde is gone; `decode.rs` js-sys, §4 note). `EngineConfig` unchanged.
- **§5 errors** — new **O-code** (next free; table order): `rotationOrigin` non-finite **or**
  `originX ∉ [0, 1]` **or** `originY ∉ [0, 1]` ⇒ throw at `new Engine(...)`. The range check is the
  principled divergence from O6 (documented above: the bound is load-bearing for cull correctness, not a
  convenience). Code `SCENERY_ORIGIN`.
- **§6 guarantees** — **guarantee 10 (Rotation)** gains a clause: the 3-axis rotation pivots about
  `rotationOrigin` (CSS transform-origin convention, default `[0.5,0]` = bottom-center = the v1.4 foot pivot, byte-identical);
  bounded within the card; the origin cancels at zero rotation (perturbs only a rotated card).
- **§1 scope / §9 reserved** — note the pivot in scope; move **external/unbounded pivots** and the
  **facing-axis (ê_z) 3-D origin** into the reserved list.

---

## Implementation Plan

### Phase 1 — Engine: field + decode + O-code + pivoted emit + tests (the contract amendment, K-core)

1. Add `rotation_origin: [f32; 2]` to the Rust `SceneryObject` (`contract.rs`), decoded in `decode.rs`
   via `opt_f32_array::<2>(v, "rotationOrigin", [0.5, 0.0])` (the `cellSpan` twin) — default `[0.5, 0]`. Add
   `rotationOrigin?: [number, number]` to the TS `SceneryObject` (contract doc §4).
2. Add the **O-code** to `validate_scenery` (the `SceneryError` enum + `code()` `SCENERY_*` mapping, table
   order after the current last O): reject non-finite **or** `originX ∉ [0,1]` **or** `originY ∉ [0,1]`.
3. In `emit_scenery_into` replace the foot-pivot corner closure (`engine.rs:1249–1256`) with the **Δ-form**:
   compute `px = (originX−0.5)·2·half_w`, `py = originY·height`, then the per-card displacement `Δ =
   px·(N(s)−right_w) + py·(up−up_w)` (`right_unrot = N(s)`, `up_unrot = world-up`, distinct from the rotated
   `right_w`/`up_w`), and place corners `foot + lx·right_w + ly·up_w + Δ`. Adding `Δ` **last** keeps the v1.4
   sum untouched, so byte-identity holds at `[0.5,0]` (px=py=0) **and** at any origin with zero rotation
   (`N(s)−right_w = 0`, `up−up_w = 0` exactly). See the sub-task code below.
4. Amend the contract doc `engine-scenery-objects.v1.md` (§1/§4/§5/§6 guar. 10/§9 + the header amendment
   line + Appendix-A internal record).
5. **Test gate (objective):** `cargo test` green, with five new pins —
   (a) `rotation_origin_default_is_byte_identical` (`[0.5,0]` emit == pre-amendment baseline buffer);
   (b) `origin_with_zero_rotation_is_byte_identical` (any origin, all angles 0 ⇒ byte-identical — the
   cancellation);
   (c) `roll_about_center_holds_the_geometric_center_fixed` (origin `[0.5, 0.5]`, non-zero `rollDeg`; the
   card's center world-point is invariant, corners equidistant from it);
   (d) the O-code rejects `rotationOrigin = [NaN, 0]`, `[1.5, 0]`, `[0.5, 1.5]`;
   (e) **`an_off_foot_rolled_card_still_composites_back_to_front`** (OQ3) — a rolled card with an off-foot
   origin, verify the base-keyed `cz` order is still far→near correct over the small visible window, or
   document the residual the bound keeps ≤ card-size. Plus `clippy` clean and the existing GL-spy bun suite
   unchanged (emit-only — no renderer/shader edit).
6. **Comprehension gate (subjective):** AI asks one unpredictable ≤3-line question.

### Phase 2 — Studio: RoadForge origin control + round-trip (the consumer)

1. Thread `rotationOrigin` through `apps/studio/lib/objects.ts` (`SpritePlacement`/`SignPlacement` →
   `SceneryObject`), default `[0.5, 0]`; add an origin control to `ObjectsPanel` — a **3×3 anchor-grid**
   picker (the 9 natural corners/edges/center) **plus** optional fine numeric fields for the in-between
   points a clock hand needs (OQ4 resolved); pass through the engine adapter (`adapter.ts`) and the export/import
   JSON payload (round-trip).
2. **Test gate (objective):** `tsc --noEmit` 0, `bun test` green (extend the objects round-trip test to pin
   `rotationOrigin` through build + export/import), `eslint` on the changeset, `next build` ✓.
3. **Comprehension gate (subjective):** one ≤3-line question.

> One-phase-one-MVP: Phase 1 alone is a shippable contract amendment (any client can author a pivot);
> Phase 2 makes RoadForge author it. **Both phases ship in this RFC — K = 2** (mirrors the yaw RFC).

---

## Requirements

### Functional

- [ ] A `SceneryObject` may carry `rotationOrigin` (CSS transform-origin convention, default `[0.5, 0]`);
      the 3-axis rotation pivots about it.
- [ ] `rotationOrigin = [0.5, 0]` renders byte-identical to today; **any** origin with all rotation angles 0
      also renders byte-identical (the origin cancels at identity rotation).
- [ ] Roll about `[0.5, 0.5]` holds the card's geometric center fixed (a spinning wheel).
- [ ] Non-finite or out-of-`[0,1]×[0,1]` `rotationOrigin` throws `JsError` at construction, atomic,
      fail-loud.
- [ ] (P2) RoadForge can set, preview, and export/import an object's rotation origin.

### Non-functional

- [ ] Determinism preserved — the pivot is a pure fn of `(fixed origin, resolved scale, worldSize)`.
- [ ] No new per-frame allocation; emit cost is `+4 mul / +2 add` per visible object (negligible).
- [ ] No renderer / GLSL / shader change — geometry is emitted in Rust, the pass is unchanged.
- [ ] Additive, non-breaking — absent field reproduces the current contract exactly.
- [ ] The origin is **bounded within the card** so the off-foot translation stays ≤ card-size (the accepted
      cull residual).

---

## Non-goals

- **Carrying `rotationOrigin` on the X2 binary wire** (`config_wire.rs`) — the header byte is **saturated**
  (8/8 presence bits: animate/oscillate/shape/elevation/scale/rotation/pitch/roll), so wire-carriage needs a
  version bump (any scheme adds bytes to an existing rotated card ⇒ breaks byte-identity). The current wire
  **drops** the pivot to the `[0.5,0]` default on decode (pinned by `wire_does_not_carry_rotation_origin`).
  **Stale-number correction (2026-07-24):** this bullet originally said "`WIRE_VERSION 2→3`" — `WIRE_VERSION`
  has since moved to **3** for an unrelated reason (`config-wire-fields`'s v1.2 field-owned-atlas addendum,
  `ca214c7`), so the actual next bump is **3→4**, proposed as its own RFC: **`config-wire-rotation-
  origin.md`**. **Current-state boundary:** a windmill authored + previewed in studio (the JS-object `new
  Engine` path, `Preview.tsx`) does **not** reach the **resume's** binary-wire ship path until that RFC lands
  — the honest limit, since the resume is the production consumer.
- **External / unbounded pivots** (origin outside `[0,1]×[0,1]`) — reserved (§9); they translate the card
  off its foot-keyed sort/cull anchor and need their own cull-widening analysis.
- **A 3-D origin along the facing axis ê_z** — reserved (§9); flat billboards pivot in-plane.
- **Per-axis pivots** — one shared origin serves all three axes.
- **Animating the origin** — `rotationOrigin` is static construction data (like `lateral`); the *angles*
  animate, the pivot they turn about does not.
- **Rotating / origin on text labels** — the road-anchored `RoadLabel` (post road-only re-plan) carries
  **no** yaw/pitch/roll at all, so `rotationOrigin` has **no text surface**. (Contrast the yaw RFC's OQ5,
  which predated the text road-only re-plan that removed rotation from `RoadLabel`.)
- **Re-opening the §13 world-up "standing billboard" invariant** — v1.4 already surrendered it for
  pitch/roll; the origin does not touch that decision.

---

## Open Questions

- **~~OQ1 — Origin representation.~~ RESOLVED 2026-07-15 → CSS `transform-origin` convention.** `originX ∈
  [0,1]` / `originY ∈ [0,1]` (0.5 = center-x), default **`[0.5, 0]`** = foot-center — the convention the
  studio author already knows from CSS. The non-zero default is idiomatic here (`scale`=1, `cellSpan`=[1,1],
  `dividerColor`=[1,1,1] all decode to non-zero constants, so `[0.5,0]` is no special case). The declined
  alternative was a card-local fraction `[−1,1]×[0,1]` default `[0,0]` (an all-zeros default, at the cost of
  the CSS familiarity).
- **~~OQ2 — Bounded vs external pivots.~~ RESOLVED 2026-07-15 → bounded to the card** (`[0,1]×[0,1]`);
  external pivots **reserved** (§9), because the bound is what keeps the off-foot translation inside yaw's
  accepted cull residual. Un-reserving external pivots is a **later** follow-up RFC that must carry its own
  cull-widening analysis ("no external yet").
- **~~OQ3 — `cz`-sort residual under an off-foot rolled card.~~ RESOLVED 2026-07-15 → accept the bounded
  residual; verify in P1.** A **consequence of OQ2 = bounded**, not a separate fork: the bound holds the
  off-foot translation in the *same* regime the yaw RFC's OQ3 already accepted (≤ card-size), so the residual
  is **accepted by construction**. P1 **gate (e)** is the verifier — it proves the base-keyed sort stays
  far→near correct for a bounded off-foot rolled card (or documents the ≤ card-size residual). No behaviour
  choice remains; the test is implementation, not a design question.
- **~~OQ4 — Studio origin control.~~ RESOLVED 2026-07-15 → 3×3 anchor-grid picker + numeric fields.** The
  **3×3 anchor-grid** picker (9 corners/edges/center) for the common cases, **plus** optional numeric X/Y
  fields for arbitrary points (a clock hand at `[0.5, 0.1]`).
- **~~OQ5 — Naming.~~ RESOLVED 2026-07-15 → `rotationOrigin`** (mirrors CSS `transform-origin`, scoped to
  the rotation it governs; `pivot` / `rotationAnchor` declined).

> **~~OQ (text inheritance)~~ RESOLVED → Non-goal.** `RoadLabel` carries no rotation surface after the
> text road-only re-plan (`contract.rs:831`), so there is nothing for `rotationOrigin` to inherit.

**OQ = ∅ (all five resolved 2026-07-15)** — the T3 guard's Open-Question condition is met; the RFC is still
**`proposed`**, awaiting Tiger's **explicit `approve`** to reach `accepted` (resolving OQs is not approval;
T4 refuses `begin` until `accepted`).

---

## Constraints

- **Byte-identical baseline** (guarantee 10, Core Principle 13) — `rotationOrigin` absent/`[0.5,0]` ⇒ no
  change; *any* origin at zero rotation ⇒ no change (the cancellation).
- **Bounded origin is load-bearing** — the `[0,1]×[0,1]` range is a validity constraint (cull correctness),
  rejected loud, not clamped (the principled divergence from O6's range-free rule).
- **Fail-loud at the construction boundary** (Core Principle 3, §5) — non-finite / out-of-range ⇒ `JsError`.
- **No new accessor / no renderer touch** — reuse the frame axes already built in the emit; emit-only (Core
  Principle 1: keep the GL seam thin, geometry behind the pure `cargo test` emit fn — §1 "test behind a
  seam").
- **Deterministic by construction** (§11 calibration) — the pivot is a pure fn of `(origin, scale,
  worldSize)`.
- **Contingent on the in-tree 3-axis emit** — reconcile with `scenery-object-animation`'s settle if its
  `rotate()` composition or foot pivot moves.
- **Studio round-trip integrity** (P2) — export then import must preserve `rotationOrigin` exactly.

---

## Sub-tasks

**P1.3 — the pivoted corner closure** (`emit_scenery_into`, replacing the foot-pivot block at
`engine.rs:1249–1256`):

The pivot form `corner = P + (lx−px)·right_w + (ly−py)·up_w` is algebraically correct but **not
FP-byte-identical** to the v1.4 sum at a non-default origin (the `(px, py)` terms cancel only in *exact*
arithmetic). The shipped emit is its **algebraic rearrangement** — add the displacement `Δ` **last**, so
`corner_v14` stays the untouched v1.4 sum and, since `right_unrot − right_w = 0` and `up_unrot − up_w = 0`
**exactly** at zero rotation, `Δ = 0` bit-for-bit ⇒ byte-identical for **any** origin (and at `[0.5,0]`,
`px = py = 0` ⇒ `Δ = 0`):

```rust
// Pivot the 3-axis rotation about rotationOrigin (guar. 10): corner = corner_v14 + Δ, the corner's
// translation under a rotation about P. Δ = px·(N(s) − right_w) + py·(up − up_w) (the cull-section derivation).
let [origin_x, origin_y] = obj.rotation_origin;         // [0,1] × [0,1] (CSS transform-origin), validated (O11)
let px = (origin_x - 0.5) * 2.0 * half_w;              // originX 0.5 = center ⇒ px 0; 0/1 = ∓half_w (edges)
let py = origin_y * height;                             // originY 0 = foot ⇒ py 0; 1 = top
// right_unrot = N(s) = (rx, 0, rz); up_unrot = world-up = (0, 1, 0). Once per card (+6 mul / +6 add).
let dx = px * (rx - right_w.x) + py * (0.0 - up_w.x);
let dy = px * (0.0 - right_w.y) + py * (1.0 - up_w.y);
let dz = px * (rz - right_w.z) + py * (0.0 - up_w.z);
// v1.4 corner + Δ (Δ added LAST ⇒ corner_v14 is the untouched v1.4 sum; sum + 0.0 == sum at zero rotation).
let corner = |lx: f32, ly: f32| Vec3 {
    x: foot_x + lx * right_w.x + ly * up_w.x + dx,
    y: base_y + lx * right_w.y + ly * up_w.y + dy,
    z: foot_z + lx * right_w.z + ly * up_w.z + dz,
};
// corners then use ±half_w as lx and {0, height} as ly, exactly as today.
```

**P1.1/1.2 — schema + O-code** (`contract.rs` / `decode.rs` / `validate_scenery`):

```rust
pub struct SceneryObject {
    // … s, lateral, sprite, elevation_m, scale, rotation_deg, pitch_deg, roll_deg …
    rotation_origin: [f32; 2],   // [originX ∈ 0..=1, originY ∈ 0..=1] (CSS transform-origin); [0.5,0] = foot-center (today)
}
// decode.rs:  rotation_origin: opt_f32_array::<2>(v, "rotationOrigin", [0.5, 0.0])   // the cellSpan twin
// validate_scenery → new O-code:
//   let [ox, oy] = obj.rotation_origin;
//   if !ox.is_finite() || !oy.is_finite() || !(0.0..=1.0).contains(&ox) || !(0.0..=1.0).contains(&oy) {
//       return Err(SceneryError::OriginOutOfRange { i, ox, oy });   // code SCENERY_ORIGIN
//   }
```

```ts
// contract §4 — additive:
export interface SceneryObject { /* … */ rotationOrigin?: [number, number]; }  // default [0.5,0]; pivot, CSS transform-origin
```

---

## References

| Topic | File / URL |
|-------|-----------|
| Amended contract (the target) | `.claude/contracts/engine-scenery-objects.v1.md` §1/§4/§5/§6 guar. 10/§9 |
| The lineage this iterates (yaw → 3-axis → **origin**) | `.claude/tasks/scenery-object-rotation.md`; `.claude/tasks/scenery-object-animation.md` |
| Current 3-axis emit + the foot pivot (where the origin slots in) | `packages/wasm-engine/src/engine.rs:1220-1256` (`emit_scenery_into`) |
| `SceneryObject` schema + O-table | `packages/wasm-engine/src/contract.rs` (`SceneryObject`, `validate_scenery`) |
| Foundations — billboards; the fixed-vector RFC hook (world-up surrendered at v1.4, not re-opened) | `ENGINE_FOUNDATIONS.md` §13 (axial billboard) |
| Foundations — road frame `N(s)`/`T(s)`, `(s, lateral)`, `foot = C(s)+N·lateral` | `ENGINE_FOUNDATIONS.md` §3, §4 |
| Foundations — `Camera::project`, per-corner projection | `ENGINE_FOUNDATIONS.md` §1, §2 |
| Foundations — determinism (FACT gate) | `ENGINE_FOUNDATIONS.md` §11 |
| Cull anchors the off-foot translation stresses | `.claude/tasks/object-far-cull.md`; `engine.rs:1176` (cz sort key), `CULL_MAX_CZ`/`CULL_PAST_MARGIN_M` |
| Studio consumer (P2) | `apps/studio/lib/objects.ts`, `ObjectsPanel.tsx`, `adapter.ts`, the export/import payload |
| Text carries no rotation (Non-goal proof) | `packages/wasm-engine/src/contract.rs:831` (`RoadLabel` — no roll/pitch/yaw) |
| Build-time input ⇒ fail-loud, not untrusted; no runtime clamp | `memory/feedback_build_time_input_not_untrusted.md` |
| Deterministic, branchless geometry | `PRINCIPLES.md §11`; `memory/feedback_shader_branching.md` |
