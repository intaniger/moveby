# lib-world-objects — diff plan, 2026-11-29

Four groups. **Nothing is applied yet.** Apply on Tiger's go-ahead.

Base: `.claude/tasks/lib-world-objects.md` as at HEAD `7d26962` of `rfc/lib-split-by-owner` (the file is
unmodified in the tree). The citations in ③ already point at the post-split paths, so the split's
Phase 5 step 3 then only verifies them.

Timing, Tiger's pick: (1) on go-ahead, apply now and leave the edits uncommitted for the split's
Phase 5 step 3 to carry; or (2) apply now and commit scoped on this branch; or (3) hold the file until
Phase 5. Groups ① and ② are independent of the timing.

Answers folded here: **Q27 (b)** one call that copies and checks · **Q28 (a)** one block, with the
expected-layers enforcement · **Q29 (b)** also `scale < 0` and `alpha` out of range · **Q30 (a)**
placed objects draw past the track's end.

---

## ① The four answers, folded into the RFC

```diff
--- .claude/tasks/lib-world-objects.md
+++ .claude/tasks/lib-world-objects.md
@@ Decision section, items 5–8 (was lines 84–96)
 5. **The cull** for a placed object is camera depth only: `NEAR_PLANE ≤ cz ≤ CULL_MAX_CZ`, plus the
    per-corner near-clip check in the shared tail. There is no `s` window and no "past" cull: a placed
    object has no `s`. The road-frame early return for a missing road window covers the road-frame parts
    only, so a placed object draws past the track's end (Q30 (a), 2026-11-29). The cost is a linear pass
    over the placed objects each frame. The tracks today have at most 193 objects (`lib-baseline-gate.md`
    and `scene-handoff-spike.md` both record the count).
-6. **The values come in through Rust.** `SceneryLayer::set_values(&[f32])` and
-   `TextLayer::set_values(&[f32])`. The JS entry is not in this RFC: `scene-handoff-spike` measures the
-   options, and `scene-wasm-handoff` adds the one Tiger picks (F1). Tests call the Rust entry.
-7. **Every store keeps its full size from construction.** The track gives the count of placed objects and
-   labels, so the value store and the vertex store are sized once. A fill never allocates (rule 2,
-   [07-one-frame.md](~/works/interactive-resume/docs/engine-library/07-one-frame.md)).
-8. **A bad value fails loud** (decision 36). `set_values` checks each value. A value that is not finite,
-   or an asset size below 0, returns `SCENE_VALUE` with its index; the library maps the index to the
-   function's name. A size of 0 is legal: it hides the card. The check returns a code. It never panics in
-   the per-frame path.
+6. **The values come in through one call.** `scene.draw` hands the frame's `Float32Array` to one engine
+   method (Q27 (b), 2026-11-29). The method checks the block's length, copies it into the engine's
+   memory, and reports the first bad value. The two `fill` methods keep their signatures. The export is
+   `scene-wasm-handoff`'s: F1 is decided (decision 42), so the entry stays out of this RFC for
+   ownership, not for an open choice. `lib-world-objects` owns the check as a pure Rust function that
+   `tests/` call directly.
+7. **One block.** The engine keeps one value block per frame (Q28 (a), 2026-11-29): 2 camera offsets,
+   then the assets' sizes, then the objects' records, then the labels' records, in the track's order.
+   Each layer reads its slice. The layout comes from the track's own sections, so a track with no TEXT
+   section has no label slice. The block's size is fixed at construction, so a copy never allocates
+   (rule 2, [07-one-frame.md](~/works/interactive-resume/docs/engine-library/07-one-frame.md)).
+   Three checks enforce the expected layers against what the engine loaded: the layout is computed from
+   the track at load; `loadTrack` ties the module to the track (`SCENE_EXPORT`, every function the
+   track names exists, one `f32` in, one `f32` out); the entry checks the block's length each frame
+   (`SCENE_VALUE`). `scene-grammar` lowers the values in the same order.
+8. **A bad value fails loud** (decision 36, as Q29 (b) answers it). A value that is not finite, an asset
+   size below 0, a `scale` below 0, or an `alpha` outside 0 to 1 returns `SCENE_VALUE` with its index;
+   the library maps the index to the function's name. A block whose length is not the expected size
+   returns `SCENE_VALUE` too, and writes nothing. A size of 0 and a `scale` of 0 are legal: they hide
+   the card. The angles are degrees. The check returns a code. It never panics in the per-frame path.
@@ Architecture / Design, options table, last row (was line 124)
-| Add the JS entry now (`set_scenery_values(Float32Array)`) | fixes F1 before the spike measures it | F1 is Tiger's call after `scene-handoff-spike` |
+| Add the JS entry in this RFC | it duplicates row 9's export | F1 is decided (decision 42, 2026-11-28): the entry is one call that copies and checks (Q27 (b)), and `scene-wasm-handoff` owns `scene.wasm` and the copy |
@@ Implementation Plan, before "### Phase 1"
+### The shared gate
+
+Before the first edit, record on the base commit: the test count of both cargo flavors, the
+`bun run --cwd packages/wasm-engine test:wasm` results, and both built `wasm_engine.d.ts` files.
+Every phase passes:
+
+1. `cargo test` and `cargo test --no-default-features`: 0 failures, the base count.
+2. `cargo clippy`: no new warning.
+3. `bun run --cwd packages/wasm-engine test:wasm`: the base results, in both flavors.
+4. `bun run check-types`: green.
+5. `lib-baseline-gate` green with **no bless**.
+6. Both `wasm_engine.d.ts` files byte-identical to the base. This proves "no JS entry in this RFC".
+
 ### Phase 1 — one emit tail
@@ Open Questions (was lines 211–214)
 *None.* Yaw is clockwise (decision 34). Signs get a yaw (decision 35). A bad value fails loud
-(decision 36).
+(decision 36). The value entry, the one block, the run-time rules and the past-the-end rule are
+answered: Q27–Q30, 2026-11-29 (the Decision Queue, round 3).
@@ after the paths blockquote, before "## Summary"
+## Status — latest (2026-11-29)
+
+Still `proposed`. The 2026-11-29 review reproduced one defect in the conversion (the rotation pivot,
+group ②) and listed four decisions; Tiger answered them the same day: Q27 (b), Q28 (a), Q29 (b),
+Q30 (a). `OQ = ∅`. The row waits for `lib-split-by-owner` (in flight), then for T3.
```

And in `scene-wasm-handoff.md` (its Decision 3 and 4 name the old seam):

```diff
--- .claude/tasks/scene-wasm-handoff.md
+++ .claude/tasks/scene-wasm-handoff.md
@@ Decision 3
-... A value from `scene.wasm` that is not finite, or a size below 0, gives `SCENE_VALUE`
-(decision 36; the check is in `lib-world-objects`).
+... A value from `scene.wasm` that is not finite, a size below 0, a `scale` below 0, an `alpha`
+outside 0 to 1, or a block of the wrong length gives `SCENE_VALUE` (decision 36, as Q29 (b) answers
+it; the check is `lib-world-objects`'s pure function, and the entry calls it).
@@ Decision 4
-... The library then copies that block into the engine's value store with one `TypedArray.set`.
+... The library then hands the block to the engine with one call, which checks its length, copies it,
+and checks the values (Q27 (b), Q28 (a); decision 42's "one `TypedArray.set`" narrows to this call —
+the same one copy, now inside the engine's boundary).
```

---

## ② The pivot fix (the review's reproduced defect)

```diff
--- .claude/tasks/lib-world-objects.md
+++ .claude/tasks/lib-world-objects.md
@@ "The conversion that proves equality" (was lines 98–111)
 ### The conversion that proves equality
 
 For a road-frame object with no animation, at `s` with lateral `l`, lift `e`, yaw `y`, width `w` and
 scale `k`:
 
-  x = C(s).x + N(s).x · l        y = C(s).y + e        z = C(s).z + N(s).z · l
-  yaw_world = θ(s) − y           (clockwise world yaw, decision 34; y is today's counter-clockwise road yaw)
+  px = (originX − 0.5) · w · k
+  x = C(s).x + N(s).x · l + px · (N(s).x − 1.0)
+  y = C(s).y + e
+  z = C(s).z + N(s).z · l + px · N(s).z
+  yaw_world = θ(s) − y           (clockwise world yaw, decision 34; y is today's counter-clockwise road yaw)
+
+The `px · (N − X̂)` term is the pivot. The engine keeps each card's pivot point where it was before the
+rotation (`layers/scenery.rs:474`). At rest the road card lies along `N(s)`, and the placed card lies
+along +X. Without the term, the two paths turn the card around two different points. At
+`originX = 0.5`, `px = 0`, and the term is zero. `originY` needs no term: up is world-up on both paths.
+
+  TOP VIEW. 1 column = 0.5 m, 1 row = 1 m. The road runs along +X (heading 90°).
+  z ▲   T = (+1, 0) ──►     N = (0, −1): the road's right side is −Z here
+    │
+  0 ┤         ██████F██████      ← placed path without the term: x −3 … +3, z = 0
+    │
+ −3 ┤ ████████████P              ← road path: x −6 … 0, z = −3.  P = the pivot at rest = F + 3·N
+    │
+    └───┬─────┬─────┬─────┬──► x
+        −6    −3     0    +3
+
+  Fig 1  A 6 m card at originX = 1, yaw 90°. Same foot F, same orientation, 4.24 m apart.
 
 Worked check at θ = 30°, `C(s) = (10, 0, 50)`, `l = 4`, `y = 0`:
 `x = 10 + 0.87·4 = 13.46`, `z = 50 − 0.50·4 = 48.00`, `yaw_world = 30° − 0 = +30°`. The card
 faces `(sin 30°, cos 30°) = (0.50, 0.87) = T(s)`. That is the road-frame card's facing at yaw 0.
 A second check, at `y = 90°`: today's road-frame card faces `−N(s) = (−0.87, 0.50)`, to the left of the
 road. `yaw_world = 30° − 90° = −60°`, and `(sin(−60°), cos(−60°)) = (−0.87, 0.50)`. They agree.
+
+A f32 sweep of 1 312 200 poses (9 headings × 9 yaws × 5 pitches × 5 rolls × 9 origins × 4 laterals ×
+2 lifts × 3 sizes × 3 scales) gives, for the formula above: largest corner difference 1.5e-5 m,
+largest NDC difference 2.6e-7. Without the `px` term, the same sweep differs by up to 11.94 m and
+0.205 NDC at `originX = 0` or `1`, at every heading ≠ 0.
@@ Phase 2 (steps 1–4; the answers and the fix share this hunk)
 1. Add the asset table and `PlacedObject` (static), and the value store (2 per asset, then 7 per object),
-   to `SceneryLayer`. Add `set_values`.
+   to `SceneryLayer`, and the frame's value block to the engine: 2 camera offsets, then 2 per asset,
+   then 7 per object, then 6 per label, in the track's order (Q28 (a)). Add `check_values`, the pure
+   check, and the Rust setter that `tests/` call (Q27 (b)). The cost: 42 struct literals in `tests/`
+   grow the new fields (22 `SceneryConfig`, 20 `TextConfig`, by `grep`).
 2. Merge both kinds into the one `cz` sort. Cull placed objects by camera depth only.
 3. Add `world_from_road(obj, sample) -> [f32; 7]`, test-only, for the conversion above. The object's
    sprite becomes its asset, with `world_size` as fixed `width` and `height`.
 4. Tests:
    - `placed_object_matches_road_object`: for every object in `track.bin` with no `animate`, `oscillate`
-     or `shape`, convert it, draw it as a placed object alone, and compare its 4 corners with the
-     road-frame draw at 20 frames. Tolerance 1e-4 in NDC.
+     or `shape` that the road path admits (inside its `s` window, not past the player), convert it, draw
+     it as a placed object alone, and compare its 4 corners, projected with `Camera::project`, with the
+     road-frame draw at 20 frames. Tolerance 1e-4 in NDC.
+   - `placed_pivot_keeps_the_road_card_in_place`: one object at `originX` 0 and one at `originX` 1, at a
+     heading ≠ 0. Without the `px` term this test fails by 4.24 m for a 6 m card.
    - `placed_yaw_turns_the_card`: a card at yaw 90° faces +X (decision 34).
    - `a_bad_value_fails_loud`: a NaN `x` and an asset size of −1 each return `SCENE_VALUE`; a size of 0
-     draws nothing and returns no error (decision 36).
+     draws nothing and returns no error (decision 36). A `scale` of −1, an `alpha` of 2 on a label, and
+     a block of the wrong length each return `SCENE_VALUE` too (Q29 (b)).
+   - `placed_object_draws_past_the_track_end`: the player past the last sample; one placed object still
+     emits one quad (Q30 (a)).
    - `placed_and_road_objects_sort_together`: two overlapping cards, one of each kind, draw far one first.
 5. **Test gate (objective):** the four tests green; `lib-baseline-gate` green with no bless.
+   Now: the six tests green, plus the shared gate.
```

---

## ③ Stale lines, gates and citations

```diff
--- .claude/tasks/lib-world-objects.md
+++ .claude/tasks/lib-world-objects.md
@@ Context, the object-frame bullets (was lines 39–50)
-- **The position** is `base = C(s) + N(s)·lateral` with `base.y = C(s).y + elevationM`
-  (`engine.rs:1291-1295`, inside `emit_scenery_into`, `engine.rs:1232`).
-...
+- **The position** is `base = C(s) + N(s)·lateral` with `base.y = C(s).y + elevationM`
+  (`layers/scenery.rs:349-353`, the sort pass, and `:458-459`, the foot, inside `SceneryLayer::emit`,
+  `:293`).
 (full replacement in the applied edit: the cull bullet grows the "past" cull and the per-corner cull,
  with `layers/scenery.rs:305-307`, `:341`, `:363`, `:501`; the text bullet points at
  `layers/text.rs:175-262` and `layers/text/schema.rs:60`)
@@ Decision 3 (was lines 78–81)
-   Today's rotation (`engine.rs:1375-1394`) turns a +90° card to −X: its facing is `(−sin ψ, 0, cos ψ)`.
+   Today's rotation (`layers/scenery.rs:436-457`) turns a +90° card to −X: its facing is `(−sin ψ, 0, cos ψ)`.
-   road-frame path keeps its own sign and its bits. Note: the comment at `contract.rs:175` calls today's
+   road-frame path keeps its own sign and its bits. Note: the comment at `layers/scenery/schema.rs:45` calls today's
@@ Constraints (was line 225)
-- **LC1** parks this RFC; **LC2** soft-composes with the project-in-shader text port.
+- **LC1 does not park this RFC.** Waiver LW1 resolved it on 2026-11-28 (interactive-resume's board).
+  **LC2** stays soft: project-in-shader's text port lives in interactive-resume; a port here comes as
+  its own row.
+- **`lib-split-by-owner` holds this row until it lands** (its OQ4 (b) set the order: the split first,
+  rows 5 and 10 after).
@@ Requirements, non-functional (was line 196)
-- [ ] No allocation in a fill.
+- [ ] The placed path adds no allocation site: it shares the one per-frame `order` Vec with the
+      road-frame path (`layers/scenery.rs:322`).
@@ Phase 3, step 4 (was line 177)
-4. **Test gate (objective):** both green; `lib-baseline-gate` green with no bless; `wasm-pack test --node`
-   green in both flavors.
+4. **Test gate (objective):** both green; `lib-baseline-gate` green with no bless;
+   `bun run --cwd packages/wasm-engine test:wasm` green (the project's command).
@@ Phase 3, after step 2
+   The reader accepts one version per section today (`config_wire.rs:79`, `:936`), so version 2 adds a
+   per-tag rule: tags 4 and 5 accept versions 1 and 2; the other tags accept version 1 only.
+   `alpha` reaches the pixels through the per-label `u_color` (`passes/text.ts:220`), so
+   `TEXT_FLOATS_PER_VERTEX` stays 5 and the ranges tuple grows to `[start, count, r, g, b, a]`.
@@ References (was lines 244–247)
-| Scenery emit | `packages/wasm-engine/src/engine.rs:1232-1420`; `resolve_prop` `:1493` |
-| Text emit | `packages/wasm-engine/src/engine.rs:1603-1696`; `RoadLabel` `contract.rs:886` |
-| `SceneryObject` fields | `packages/wasm-engine/src/contract.rs:164-201` |
+| Scenery emit | `packages/wasm-engine/src/layers/scenery.rs:293-519` (`emit`); `resolve_prop` `:558` |
+| Text emit | `packages/wasm-engine/src/layers/text.rs:178-396` (`emit`, `emit_label`) |
+| `SceneryObject` fields | `packages/wasm-engine/src/layers/scenery/schema.rs:34` |
+| The value seam | decisions 36 and 42; Q27–Q30 (2026-11-29) |
@@ Sub-tasks, ST1 (was line 233)
-...(engine.rs:1383)...
+...(layers/scenery.rs:447)...
```

---

## ④ The board row (`_library-extraction.md` — Writes and Notes only; status and phase stay Tiger's)

```diff
--- .claude/tasks/_library-extraction.md
+++ .claude/tasks/_library-extraction.md
@@ row "lib-world-objects" (line 43), Writes column
-| scenery, text, projection —
+| scenery, text, projection, caller — (caller: `decode.rs` builds the new config literals, and `tests/` reach the check)
@@ same row, Notes column, append
+Q27–Q30 answered 2026-11-29 (round 3): the entry is one call that copies and checks; one block;
+`SCENE_VALUE` also covers `scale < 0`, `alpha` out of range and a wrong block length; placed objects
+draw past the track's end. The review's pivot defect is fixed in the RFC.
```

Sources: the review at HEAD `7d26962`; `layers/scenery.rs`, `layers/text.rs`, `layers/scenery/schema.rs`,
`route/track.rs`, `camera.rs`, `config_wire.rs`, `decode.rs`; `scene.ts`, `passes/text.ts`;
decisions 18–57; `10-decisions.md`; the Decision Queue, round 3. Line numbers are as read on
2026-11-29 while the split's Phase 4 was in flight. **Names and rules are stable. Line numbers move.**
A recommendation is Claude's. Every decision is Tiger's.
