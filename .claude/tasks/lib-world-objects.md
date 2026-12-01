# Task: lib-world-objects — objects and signs placed in world x, y, z, from values given each frame

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Status — latest (2026-11-29)

Still `proposed` at the build's start. The 2026-11-29 review reproduced one defect in the conversion
(the rotation pivot, fixed in "The conversion that proves equality", below) and listed four decisions.
Tiger answered them the same day: Q27 (b) one call that copies and checks · Q28 (a) one block · Q29 (b)
also `scale < 0` and `alpha` out of range · Q30 (a) placed objects draw past the track's end. `OQ = ∅`.
Tiger then gave the executive order (T3 + T4, standing T5 deferral): **all three phases are
`implemented`** (2026-11-29) — 349 tests green per flavor, `test:wasm` 56 green, clippy clean, the
`.d.ts` delta doc-only, the baseline re-blessed TEXT-only (Decision 2's 6-tuple; every other part
verified bit-identical line-by-line at the bless). Questions D21–D23 are booked (§ below) and the
review (T8) waits for Tiger. Note: the untracked research file
`.claude/research/asset-binding-design-20261129.md` proposes moving the asset table OUT of the
SCENERY section (page-declared assets, name-string placed entries); its forks are open — if Tiger
answers them toward that design, the re-plan touches Phase 3's section codecs and `loadTrack`, and
keeps the block layout, `check_values`, the one sort, and `emit_card` as built here.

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
  (`layers/scenery.rs:357-361`, the sort pass, and `:466-467` with `:435`, the foot, inside
  `SceneryLayer::emit`, `:297`).
- **The card's basis** is the road's: right = `N(s)`, up = world up, facing = `T(s)`. Yaw, pitch and roll
  turn the card inside that basis (`layers/scenery.rs:437-465`).
- **The values are the engine's own.** `resolve_prop` (`layers/scenery.rs:565`) evaluates each property:
  a spring chain, an oscillation or a shape equation, driven by `position` or `time`.
- **The culls.** A first cut keeps objects whose `s` is inside the road's visible window, plus a margin
  (`layers/scenery.rs:310-311`). A second drops an object whose rendered `s` has fallen more than
  `CULL_PAST_MARGIN_M` behind the player (`layers/scenery.rs:348`; `object-far-cull.md`). A third keeps
  `NEAR_PLANE ≤ cz ≤ CULL_MAX_CZ` (`layers/scenery.rs:370`). A fourth drops a card with any corner
  closer than `NEAR_PLANE` (`layers/scenery.rs:508`). The kept objects sort by `cz`, farthest first,
  because the pass blends (Foundations §13). A placed object has no `s`, so the first two culls cannot
  apply to it. The equality test uses only objects the road path admits.
- **Text** uses the same frame: each glyph line runs along `N(s)` and faces down the road
  (`layers/text.rs` `emit` at `:179`, `emit_label` at `:329`; `RoadLabel` at `layers/text/schema.rs:61`).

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
     (`layers/scenery/schema.rs:17-26`), with `world_size` filled each frame.
   - A placed object: static, in the SCENERY section, its asset. Values, one record of 9 `f32` each
     frame: `x, y, z, yaw, pitch, roll, scale, origin_x, origin_y`. `y` is the foot of the card. Its size
     is its asset's `width` and `height` times `scale`, as today's emit joins an object to its sprite.
     The pivot left the static row for the record (`scene-wasm-handoff`, decision 75).
2. **A placed label** has static data in the TEXT section (its text) and values each frame, one
   record of 9 `f32`: `x, y, z, yaw, height, alpha, color_r, color_g, color_b`. Its baseline runs along
   its own right vector, not `N(s)`. The colour left the static row for the record (decision 75).
3. **The basis is the world's.** For a placed object, right = (1, 0, 0) and facing = (0, 0, 1) before
   its own yaw. Yaw is positive clockwise, seen from above (decision 34): at +90° the card faces +X.
   Today's rotation (`layers/scenery.rs:444-465`) turns a +90° card to −X: its facing is
   `(−sin ψ, 0, cos ψ)`. So the placed path passes `−yaw` into it. Pitch and roll turn the card exactly
   as today. The road-frame path keeps its own sign and its bits. Note: the comment at
   `layers/scenery/schema.rs:45` calls today's yaw clockwise. The code turns it counter-clockwise.
   Trust the code.
4. **One sort.** Road-frame objects and placed objects go into one list, sorted by `cz`, farthest first.
   So the blend order stays right when both kinds are on screen.
5. **The cull** for a placed object is camera depth only: `NEAR_PLANE ≤ cz ≤ CULL_MAX_CZ`, plus the
   per-corner near-clip check in the shared tail. There is no `s` window and no "past" cull: a placed
   object has no `s`. The road-frame early return for a missing road window covers the road-frame parts
   only, so a placed object draws past the track's end (Q30 (a), 2026-11-29). The cost is a linear pass
   over the placed objects each frame. The tracks today have at most 193 objects (`lib-baseline-gate.md`
   and `scene-handoff-spike.md` both record the count).
6. **The values come in through one call.** `scene.draw` hands the frame's `Float32Array` to one engine
   method (Q27 (b), 2026-11-29). The method checks the block's length, copies it into the engine's
   memory, and reports the first bad value. The two `fill` methods keep their signatures. The export is
   `scene-wasm-handoff`'s: F1 is decided (decision 42), so the entry stays out of this RFC for
   ownership, not for an open choice. `lib-world-objects` owns the check as a pure Rust function that
   `tests/` call directly.
7. **One block.** The engine keeps one value block per frame (Q28 (a), 2026-11-29): 2 camera offsets,
   then the assets' sizes, then the objects' records, then the labels' records, in the track's order.
   Each layer reads its slice. The layout comes from the track's own sections, so a track with no TEXT
   section has no label slice. The block's size is fixed at construction, so a copy never allocates
   (rule 2, [07-one-frame.md](~/works/interactive-resume/docs/engine-library/07-one-frame.md)).
   Three checks enforce the expected layers against what the engine loaded: the layout is computed from
   the track at load; `loadTrack` ties the module to the track (`SCENE_EXPORT`, every function the
   track names exists, one `f32` in, one `f32` out); the entry checks the block's length each frame
   (`SCENE_VALUE`). `scene-grammar` lowers the values in the same order.
8. **A bad value fails loud** (decision 36, as Q29 (b) answers it). A value that is not finite, an asset
   size below 0, a `scale` below 0, or an `alpha` outside 0 to 1 returns `SCENE_VALUE` with its index;
   the library maps the index to the function's name. A block whose length is not the expected size
   returns `SCENE_VALUE` too, and writes nothing. A size of 0 and a `scale` of 0 are legal: they hide
   the card. The angles are degrees. The check returns a code. It never panics in the per-frame path.

### The conversion that proves equality

For a road-frame object with no animation, at `s` with lateral `l`, lift `e`, yaw `y`, width `w` and
scale `k`:

```
  px = (originX − 0.5) · w · k
  x = C(s).x + N(s).x · l + px · (N(s).x − 1.0)
  y = C(s).y + e
  z = C(s).z + N(s).z · l + px · N(s).z
  yaw_world = θ(s) − y           (clockwise world yaw, decision 34; y is today's counter-clockwise road yaw)
```

The `px · (N − X̂)` term is the pivot. The engine keeps each card's pivot point where it was before the
rotation (`layers/scenery.rs:481`). At rest the road card lies along `N(s)`, and the placed card lies
along +X. Without the term, the two paths turn the card around two different points. At
`originX = 0.5`, `px = 0`, and the term is zero. `originY` needs no term: up is world-up on both paths.

```
  TOP VIEW. 1 column = 0.5 m, 1 row = 1 m. The road runs along +X (heading 90°).
  z ▲   T = (+1, 0) ──►     N = (0, −1): the road's right side is −Z here
    │
  0 ┤         ██████F██████      ← placed path without the term: x −3 … +3, z = 0
    │
 −3 ┤ ████████████P              ← road path: x −6 … 0, z = −3.  P = the pivot at rest = F + 3·N
    │
    └───┬─────┬─────┬─────┬──► x
        −6    −3     0    +3
```

  Fig 1  A 6 m card at originX = 1, yaw 90°. Same foot F, same orientation, 4.24 m apart.

Worked check at θ = 30°, `C(s) = (10, 0, 50)`, `l = 4`, `y = 0`:
`x = 10 + 0.87·4 = 13.46`, `z = 50 − 0.50·4 = 48.00`, `yaw_world = 30° − 0 = +30°`. The card
faces `(sin 30°, cos 30°) = (0.50, 0.87) = T(s)`. That is the road-frame card's facing at yaw 0.
A second check, at `y = 90°`: today's road-frame card faces `−N(s) = (−0.87, 0.50)`, to the left of the
road. `yaw_world = 30° − 90° = −60°`, and `(sin(−60°), cos(−60°)) = (−0.87, 0.50)`. They agree.

A f32 sweep of 1 312 200 poses (9 headings × 9 yaws × 5 pitches × 5 rolls × 9 origins × 4 laterals ×
2 lifts × 3 sizes × 3 scales) gives, for the formula above: largest corner difference 1.5e-5 m,
largest NDC difference 2.6e-7. Without the `px` term, the same sweep differs by up to 11.94 m and
0.205 NDC at `originX = 0` or `1`, at every heading ≠ 0.

---

## Architecture / Design

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **A second, value-driven path beside the road-frame path (chosen)** | two paths until `resume-on-moveby` | the resume stays byte-identical; each step has a gate |
| Convert the road-frame path to world in place | the springs, keyframes and triggers are road-frame (`s`-driven); rewriting them is work that `scene.wasm` throws away | wasted work, and no byte-identical gate |
| Wait, and do the world frame inside `scene-wasm-handoff` | one very large RFC with three new parts at once | breaks "one phase, one MVP" |
| Add the JS entry in this RFC | it duplicates row 9's export | F1 is decided (decision 42, 2026-11-28): the entry is one call that copies and checks (Q27 (b)), and `scene-wasm-handoff` owns `scene.wasm` and the copy |

### The shared emit tail

Today's corner code (`layers/scenery.rs:437-527`; the resolve step is `resolve_prop`, `:565`) mixes three steps: resolve the values, build the basis, and
write the quad. Phase 1 pulls the last two steps out into one function that both paths call:

```rust
// basis: right and facing in world x/z; foot: the card's foot point; size: half width and height.
fn emit_card(buf: &mut Vec<f32>, cam: &Camera, basis: Basis, foot: Vec3, card: CardPose, uv: [f32; 4]);
```

The road-frame path passes `Basis::road(lp)`. The placed path passes `Basis::WORLD`.

---

## Implementation Plan

### The shared gate

Before the first edit, record on the base commit: the test count of both cargo flavors, the
`bun run --cwd packages/wasm-engine test:wasm` results, and both built `wasm_engine.d.ts` files.
Every phase passes:

1. `cargo test` and `cargo test --no-default-features`: 0 failures, the base count.
2. `cargo clippy`: no new warning.
3. `bun run --cwd packages/wasm-engine test:wasm`: the base results, in both flavors.
4. Type check green: `tsc --noEmit -p packages/engine-binding` against `build:stable`'s output. (The
   root `check-types` script also runs the nightly ship build, which this machine does not have; the
   base record of 2026-11-29 notes this.)
5. `lib-baseline-gate` green with **no bless** — EXCEPT Phase 3's sanctioned bless: Decision 2's
   6-tuple ranges change the TEXT digest **by design**, so Phase 3 re-blesses the TEXT goldens in
   its own commit. The bless is verified line-by-line: every OTHER part (road, field, fieldRanges,
   scenery, camera, backdrop, state, stores) must stay bit-identical — a change there is a defect,
   not a bless.
6. Both `wasm_engine.d.ts` files byte-identical to the base. This proves "no JS entry in this RFC".

### Phase 1 — one emit tail

1. Extract `emit_card` from `SceneryLayer::emit` (`layers/scenery.rs:437-527`), with no change in arithmetic order.
2. **Test gate (objective):** the shared gate.
3. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — placed objects

1. Add the asset table and `PlacedObject` (static), and the value store (2 per asset, then 7 per object),
   to `SceneryLayer`. Add the frame's value block to the engine: 2 camera offsets, then 2 per asset,
   then 7 per object, then 6 per label, in the track's order (Q28 (a)). Add `check_values`, the pure
   check, and the Rust setter that `tests/` call (Q27 (b)). The cost: 42 struct literals in `tests/`
   grow the new fields (22 `SceneryConfig`, 20 `TextConfig`, by `grep`).
2. Merge both kinds into the one `cz` sort. Cull placed objects by camera depth only.
3. Add `world_from_road(obj, sample) -> [f32; 7]`, test-only, for the conversion above. The object's
   sprite becomes its asset, with `world_size` as fixed `width` and `height`.
4. Tests:
   - `placed_object_matches_road_object`: for every object in `track.bin` with no `animate`, `oscillate`
     or `shape` that the road path admits (inside its `s` window, not past the player), convert it, draw
     it as a placed object alone, and compare its 4 corners, projected with `Camera::project`, with the
     road-frame draw at 20 frames. Tolerance 1e-4 in NDC.
   - `placed_pivot_keeps_the_road_card_in_place`: one object at `originX` 0 and one at `originX` 1, at a
     heading ≠ 0. Without the `px` term this test fails by 4.24 m for a 6 m card.
   - `placed_yaw_turns_the_card`: a card at yaw 90° faces +X (decision 34).
   - `a_bad_value_fails_loud`: a NaN `x` and an asset size of −1 each return `SCENE_VALUE`; a size of 0
     draws nothing and returns no error (decision 36). A `scale` of −1, an `alpha` of 2 on a label, and
     a block of the wrong length each return `SCENE_VALUE` too (Q29 (b)).
   - `placed_object_draws_past_the_track_end`: the player past the last sample; one placed object still
     emits one quad (Q30 (a)).
   - `placed_and_road_objects_sort_together`: two overlapping cards, one of each kind, draw far one first.
5. **Test gate (objective):** the six tests green, plus the shared gate.
6. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:2`.

### Phase 3 — placed labels and the track sections

1. Add `PlacedLabel` and its value store to `TextLayer`. The glyph line runs along the label's own right
   vector.
2. Add section version 2 of SCENERY and TEXT. It holds the road-frame part (version 1's bytes) and a list
   of placed entries (cell, span, origin; or text and colour). The reader accepts one version per
   section today (`config_wire.rs:75`, the check at `:212`), so version 2 adds a per-tag rule: tags 4
   and 5 accept versions 1 and 2; the other tags accept version 1 only. `alpha` reaches the pixels
   through the per-label `u_color` (`passes/text.ts:231`), so `TEXT_FLOATS_PER_VERTEX` stays 5 and the
   ranges tuple grows to `[start, count, r, g, b, a]`.
3. Tests: `placed_label_matches_road_label` (the Phase 2 test's twin, for labels with no animation) and a
   round-trip test for the version 2 sections.
4. **Test gate (objective):** both green; `lib-baseline-gate` green with no bless;
   `bun run --cwd packages/wasm-engine test:wasm` green (the project's command).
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

- [ ] `lib-baseline-gate` green after every phase — Phases 1–2 with no bless; Phase 3 re-blesses the
      TEXT digests only (Decision 2's 6-tuple ranges; every other part verified bit-identical).
- [ ] The placed path adds no allocation site: it shares the one per-frame `order` Vec with the
      road-frame path (`layers/scenery.rs:329`).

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
(decision 36). The value entry, the one block, the run-time rules and the past-the-end rule are
answered: Q27–Q30, 2026-11-29 (the Decision Queue, round 3).

---

## Deferred comprehension questions (debt D)

The executive order of 2026-11-29 defers the comprehension gate over every phase. Each question here
is posed at its phase boundary and stays until Tiger answers it at review (`approved` needs `D = ∅`).

- **D21 (Phase 1).** In `emit_card`, the per-corner near-clip cull drops the WHOLE card in Rust. Why
  can't the vertex shader's `step(u_nearPlane, cz)` do this check instead?
- **D22 (Phase 2).** `world_from_road` adds `px·(N(s) − X̂)` to x and z. Which part of the card stays
  in place because of the term, and at which `originX` values does the term vanish?
- **D23 (Phase 3).** The placed label's `alpha` rides the per-label ranges tuple, not a 6th vertex
  float. What would a 6th float change, and what would it cost?

---

## Constraints

- **Byte-identical road-frame path** (`lib-baseline-gate`, no bless).
- **The near-clip cull stays per corner** for any GLSL-projected card
  (`feedback_near_clip_cull_needs_per_corner.md`; Foundations §1, §2 hooks).
- **Verify axis signs in a picture before placing a point** (`feedback_ascii_visualization.md`); the
  yaw-sign test is the executable form of that rule.
- **LC1 does not park this RFC.** Waiver LW1 resolved it on 2026-11-28 (interactive-resume's board).
  **LC2** stays soft: project-in-shader's text port lives in interactive-resume; a port here comes as
  its own row.
- **`lib-split-by-owner` holds this row.** It is `implemented` and pushed (`edc3726`), not merged; by
  the clearance rule rows 5, 6, 9 and 10 wait until it is `approved`, unless Tiger overrides.

---

## Sub-tasks

**ST1 — the world basis.** Phase 2 passes
`(rx, rz, tx, tz) = (1, 0, 0, 1)` where the road path passes `(lp.right_x(), lp.right_z(),
lp.tangent_x(), lp.tangent_z())` (`layers/scenery.rs:455`). Decision 34 picked the clockwise yaw, so the placed path
negates `yaw` once, before `emit_card`.

---

## References

| Topic | File / URL |
|-------|-----------|
| Decisions 18, 19, 20 | `docs/engine-library/10-decisions.md` |
| Today's object frame | `docs/engine-library/technical/object-frame.md` |
| Scenery emit | `packages/wasm-engine/src/layers/scenery.rs:297-527` (`emit`); `resolve_prop` `:565` |
| Text emit | `packages/wasm-engine/src/layers/text.rs:179,329`; `RoadLabel` `layers/text/schema.rs:61` |
| `Sprite`, `SceneryObject` fields | `packages/wasm-engine/src/layers/scenery/schema.rs:17-26`, `:34-87` |
| Foundations | `.claude/ENGINE_FOUNDATIONS.md` §1, §2, §4, §13, §15 |
| The split it builds on | `.claude/tasks/lib-core-and-layers.md` |
