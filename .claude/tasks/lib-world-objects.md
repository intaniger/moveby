# Task: lib-world-objects — objects and signs placed in world x, y, z, from values given each frame

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Summary

Tiger decided that the road is fully independent of the scenery (decision 18). Objects and signs use
world `x`, `y`, `z` in metres: +X right, +Y up, +Z forward, yaw 0 faces +Z (decision 20). Today every
object is placed in the road frame: `C(s) + N(s)·lateral`, with its yaw turned by the road's heading at
`s`. The engine also computes each object's animated values itself, from springs and equations. This
RFC adds a second kind of object, a **placed object**. A placed object's values come in from outside,
once per frame, in the world frame. The engine only culls, sorts and draws it. The road-frame path stays
as it is, so the resume does not change and `lib-baseline-gate` stays green with no bless. A test proves
that a fixed road-frame object, converted once to world values, draws the same card within 1e-4 NDC.
`scene-wasm-handoff` later connects `scene.wasm` to the values, and `resume-on-moveby` deletes the
road-frame path. The cost: for a time, the scenery and text layers carry two object paths.

---

## Context

**Today's object frame** ([technical/object-frame.md](~/works/interactive-resume/docs/engine-library/technical/object-frame.md),
checked against the code on 2026-11-27):

```
  TOP VIEW   at s: heading θ = 30°                        world axes: +X right, +Z forward
  z ▲          ↗ T(s) = (sin θ, cos θ) = (0.50, 0.87)     the card faces T(s) at yaw 0
    │        ╱
    │   C(s) ●                                            base = C(s) + N(s)·lateral
    │          ╲ N(s) = (cos θ, −sin θ) = (0.87, −0.50)    base.y = C(s).y + elevationM
    │           ■ object at lateral 4 = (13.46, 0, 48.00)
    └─────────────────► x
```

- **The position** is `base = C(s) + N(s)·lateral` with `base.y = C(s).y + elevationM`
  (`engine.rs:1291-1295`, inside `emit_scenery_into`, `engine.rs:1232`).
- **The card's basis** is the road's: right = `N(s)`, up = world up, facing = `T(s)`. Yaw, pitch and roll
  turn the card inside that basis (`engine.rs:1375-1394`).
- **The values are the engine's own.** `resolve_prop` (`engine.rs:1493`) evaluates each property:
  a spring chain, an oscillation or a shape equation, driven by `position` or `time`.
- **The cull.** A first cut keeps objects whose `s` is inside the road's visible window, plus a margin
  (`engine.rs:1246-1248`). Then a camera-depth filter keeps `NEAR_PLANE ≤ cz ≤ CULL_MAX_CZ`
  (`engine.rs:1311`). The kept objects sort by `cz`, farthest first, because the pass blends
  (Foundations §13).
- **Text** uses the same frame: each glyph line runs along `N(s)` and faces down the road
  (`layers/text.rs` `emit` at `:179`, `emit_label` at `:330`; `RoadLabel` at `layers/text/schema.rs:60`).

**The sign of yaw today.** The card's facing after a yaw `y` is `−sin y · N(s) + cos y · T(s)`. At θ = 0
and y = 90°, the card faces −X, to the left. So a positive object yaw turns **counter-clockwise** seen
from above. The road file's `turn` is positive **clockwise** (decision 11), as is the route heading θ
(`lib.rs` notation, "θ measured +Z→+X"). Decision 34 makes the world yaw clockwise, like `turn`.

**Foundations.** §1, §2: the card's corners are world points that the camera projects. This RFC changes
where the world point comes from, not the projection. §4: today's model derives world position from
`(s, lateral)`; placed objects leave that model. §13: the pass blends, so both kinds of object must sort
together in one back-to-front order. §15: the cull is camera depth only, and it stays conservative.

---

## Decision

1. **An asset and a placed object** (decision 30) each have static data in the track and values each frame.
   - An asset: static, in the SCENERY section, its atlas cell and its cell span. Values, 2 `f32` each
     frame: `width, height`, in metres before `scale`. This is today's `Sprite`
     (`layers/scenery/schema.rs:34-87`), with `world_size` filled each frame.
   - A placed object: static, in the SCENERY section, its asset and its rotation origin. Values, one
     record of 7 `f32` each frame: `x, y, z, yaw, pitch, roll, scale`. `y` is the foot of the card. Its size
     is its asset's `width` and `height` times `scale`, as today's emit joins an object to its sprite.
2. **A placed label** has static data in the TEXT section (its text and colour) and values each frame,
   one record of 6 `f32`: `x, y, z, yaw, height, alpha`. Its baseline runs along its own right vector,
   not `N(s)`.
3. **The basis is the world's.** For a placed object, right = (1, 0, 0) and facing = (0, 0, 1) before
   its own yaw. Yaw is positive clockwise, seen from above (decision 34): at +90° the card faces +X.
   Today's rotation (`engine.rs:1375-1394`) turns a +90° card to −X: its facing is `(−sin ψ, 0, cos ψ)`.
   So the placed path passes `−yaw` into it. Pitch and roll turn the card exactly as today. The
   road-frame path keeps its own sign and its bits. Note: the comment at `layers/scenery/schema.rs:53` calls today's
   yaw clockwise. The code turns it counter-clockwise. Trust the code.
4. **One sort.** Road-frame objects and placed objects go into one list, sorted by `cz`, farthest first.
   So the blend order stays right when both kinds are on screen.
5. **The cull** for a placed object is camera depth only: `NEAR_PLANE ≤ cz ≤ CULL_MAX_CZ`, the same filter
   as today. There is no `s` window. The cost is a linear pass over the placed objects each frame. The
   tracks today have at most 193 objects.
6. **The values come in through Rust.** `SceneryLayer::set_values(&[f32])` and
   `TextLayer::set_values(&[f32])`. The JS entry is not in this RFC: `scene-handoff-spike` measures the
   options, and `scene-wasm-handoff` adds the one Tiger picks (F1). Tests call the Rust entry.
7. **Every store keeps its full size from construction.** The track gives the count of placed objects and
   labels, so the value store and the vertex store are sized once. A fill never allocates (rule 2,
   [07-one-frame.md](~/works/interactive-resume/docs/engine-library/07-one-frame.md)).
8. **A bad value fails loud** (decision 36). `set_values` checks each value. A value that is not finite,
   or an asset size below 0, returns `SCENE_VALUE` with its index; the library maps the index to the
   function's name. A size of 0 is legal: it hides the card. The check returns a code. It never panics in
   the per-frame path.

### The conversion that proves equality

For a road-frame object with no animation, at `s` with lateral `l`, lift `e` and yaw `y`:

```
  x = C(s).x + N(s).x · l        y = C(s).y + e        z = C(s).z + N(s).z · l
  yaw_world = θ(s) − y           (clockwise world yaw, decision 34; y is today's counter-clockwise road yaw)
```

Worked check at θ = 30°, `C(s) = (10, 0, 50)`, `l = 4`, `y = 0`:
`x = 10 + 0.87·4 = 13.46`, `z = 50 − 0.50·4 = 48.00`, `yaw_world = 30° − 0 = +30°`. The card
faces `(sin 30°, cos 30°) = (0.50, 0.87) = T(s)`. That is the road-frame card's facing at yaw 0.
A second check, at `y = 90°`: today's road-frame card faces `−N(s) = (−0.87, 0.50)`, to the left of the
road. `yaw_world = 30° − 90° = −60°`, and `(sin(−60°), cos(−60°)) = (−0.87, 0.50)`. They agree.

---

## Architecture / Design

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **A second, value-driven path beside the road-frame path (chosen)** | two paths until `resume-on-moveby` | the resume stays byte-identical; each step has a gate |
| Convert the road-frame path to world in place | the springs, keyframes and triggers are road-frame (`s`-driven); rewriting them is work that `scene.wasm` throws away | wasted work, and no byte-identical gate |
| Wait, and do the world frame inside `scene-wasm-handoff` | one very large RFC with three new parts at once | breaks "one phase, one MVP" |
| Add the JS entry now (`set_scenery_values(Float32Array)`) | fixes F1 before the spike measures it | F1 is Tiger's call after `scene-handoff-spike` |

### The shared emit tail

Today's corner code (`engine.rs:1314-1430`) mixes three steps: resolve the values, build the basis, and
write the quad. Phase 1 pulls the last two steps out into one function that both paths call:

```rust
// basis: right and facing in world x/z; foot: the card's foot point; size: half width and height.
fn emit_card(buf: &mut Vec<f32>, cam: &Camera, basis: Basis, foot: Vec3, card: CardPose, uv: [f32; 4]);
```

The road-frame path passes `Basis::road(lp)`. The placed path passes `Basis::WORLD`.

---

## Implementation Plan

### Phase 1 — one emit tail

1. Extract `emit_card` from `emit_scenery_into`, with no change in arithmetic order.
2. **Test gate (objective):** `lib-baseline-gate` green with **no bless**. `cargo test` and
   `cargo test --no-default-features` green.
3. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — placed objects

1. Add the asset table and `PlacedObject` (static), and the value store (2 per asset, then 7 per object),
   to `SceneryLayer`. Add `set_values`.
2. Merge both kinds into the one `cz` sort. Cull placed objects by camera depth only.
3. Add `world_from_road(obj, sample) -> [f32; 7]`, test-only, for the conversion above. The object's
   sprite becomes its asset, with `world_size` as fixed `width` and `height`.
4. Tests:
   - `placed_object_matches_road_object`: for every object in `track.bin` with no `animate`, `oscillate`
     or `shape`, convert it, draw it as a placed object alone, and compare its 4 corners with the
     road-frame draw at 20 frames. Tolerance 1e-4 in NDC.
   - `placed_yaw_turns_the_card`: a card at yaw 90° faces +X (decision 34).
   - `a_bad_value_fails_loud`: a NaN `x` and an asset size of −1 each return `SCENE_VALUE`; a size of 0
     draws nothing and returns no error (decision 36).
   - `placed_and_road_objects_sort_together`: two overlapping cards, one of each kind, draw far one first.
5. **Test gate (objective):** the four tests green; `lib-baseline-gate` green with no bless.
6. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:2`.

### Phase 3 — placed labels and the track sections

1. Add `PlacedLabel` and its value store to `TextLayer`. The glyph line runs along the label's own right
   vector.
2. Add section version 2 of SCENERY and TEXT. It holds the road-frame part (version 1's bytes) and a list
   of placed entries (cell, span, origin; or text and colour).
3. Tests: `placed_label_matches_road_label` (the Phase 2 test's twin, for labels with no animation) and a
   round-trip test for the version 2 sections.
4. **Test gate (objective):** both green; `lib-baseline-gate` green with no bless; `wasm-pack test --node`
   green in both flavors.
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:3`.

---

## Requirements

### Functional

- [ ] A track can declare placed objects and placed labels. Each one draws from the values given that
      frame.
- [ ] A placed card and a road-frame card that mean the same pose draw within 1e-4 NDC.
- [ ] Both kinds sort together, farthest first.

### Non-functional

- [ ] `lib-baseline-gate` green with no bless after every phase.
- [ ] No allocation in a fill.

---

## Non-goals

- **The camera.** It stays on the route (decision 25); `lib-route-camera` adds its side and height offsets.
- **The JS value entry** (F1). `scene-wasm-handoff` adds it.
- **Deleting the road-frame path, springs or `expr.rs`.** `resume-on-moveby` deletes them, after the
  content moves.
- **Defaults for left-out properties.** None exist (decision 39): every property is required, so the
  record is always complete.

---

## Open Questions

*None.* Yaw is clockwise (decision 34). Signs get a yaw (decision 35). A bad value fails loud
(decision 36).

---

## Constraints

- **Byte-identical road-frame path** (`lib-baseline-gate`, no bless).
- **The near-clip cull stays per corner** for any GLSL-projected card
  (`feedback_near_clip_cull_needs_per_corner.md`; Foundations §1, §2 hooks).
- **Verify axis signs in a picture before placing a point** (`feedback_ascii_visualization.md`); the
  yaw-sign test is the executable form of that rule.
- **LC1** parks this RFC; **LC2** soft-composes with the project-in-shader text port.

---

## Sub-tasks

**ST1 — the world basis.** Phase 2 passes
`(rx, rz, tx, tz) = (1, 0, 0, 1)` where the road path passes `(lp.right_x(), lp.right_z(),
lp.tangent_x(), lp.tangent_z())` (`engine.rs:1383`). Decision 34 picked the clockwise yaw, so the placed path
negates `yaw` once, before `emit_card`.

---

## References

| Topic | File / URL |
|-------|-----------|
| Decisions 18, 19, 20 | `docs/engine-library/10-decisions.md` |
| Today's object frame | `docs/engine-library/technical/object-frame.md` |
| Scenery emit | `packages/wasm-engine/src/engine.rs:1232-1420`; `resolve_prop` `:1493` |
| Text emit | `packages/wasm-engine/src/layers/text.rs:179,330`; `RoadLabel` `layers/text/schema.rs:60` |
| `SceneryObject` fields | `packages/wasm-engine/src/layers/scenery/schema.rs:34-87` |
| Foundations | `.claude/ENGINE_FOUNDATIONS.md` §1, §2, §4, §13, §15 |
| The split it builds on | `.claude/tasks/lib-core-and-layers.md` |
