# Task: angle-radians — a scene writes `yaw`, `pitch` and `roll` in radians

<!-- Scheduling state (status · priority · phase · deps · writes): the board,
     .claude/tasks/_library-extraction.md (CLAUDE.md §10). This repository has no _index.md. -->

<!-- Authorship register: ASD-STE100 for the plan prose (CLAUDE.md §5). Identifiers, paths and
     file:line citations stay exact. -->

## Status — latest (2026-12-05)

**`implemented`** (T3 + T4 by Tiger's executive order, with the T5 WAIVER — both phases advanced on
their test gates alone; D79 and D80 booked on the board; T8 not fired). Built in the worktree
`.claude/worktrees/angle-radians`, branch `rfc/angle-radians` off `5c39ccf`; committed there, not
pushed. The merge, the version bump, the publish and `site-radians` wait for Tiger.

What shipped: the engine reads a scene's `yaw`, `pitch` and `roll` in radians, with the names
unchanged. `CardPose` holds radians. The placed paths of images and texts pass the record through.
The road-frame path converts its degree fields at its call site. `world_from_road` returns radians.
The guide scene ends its spring at `tau/4` in all three workspace copies, and the fixtures are
regenerated from ride `d694e20`.

Measured: the base and the final gate are the same numbers — 262 Rust tests in each of the three
flavors, 307 bun tests / 21 files, `cargo clippy` 0 in all three flavors. `baseline_test` passes
6/6 with no bless: the road path is byte-identical, as Architecture Fork 1 claims. Both page
`.d.ts` files are byte-identical to the base (`811c8bf0…` full, `a7aecb8a…` lean). The
`scene-draw.test.mts` suite is 27/27, the named gate test included. The regenerated guide spring
ends at ≈1.5757 rad — `tau/4` plus the gentle spring's overshoot, the same shape the old fixture
showed past 90°.

Departures from the plan's letter, three:

1. **`packages/moveby/fixtures/main.moveby:22` joins Phase 2.** It is a fifth `0..90` copy of the
   guide scene that the Context table missed. The smoke builds it and pins none of its values, so
   nothing forced it red — but Phase 2's claim ("the workspace's scenes write radians") covers it.
2. **`scene-modules.json`'s `commit` stamp moved `89a7840` → `d694e20`.** The regen writes the ride
   commit it reads. Ride moved since the last regen, and `d694e20` is the commit that moveby-build's
   lock pins, so the fixtures now come from the pinned compiler. No other entry changed: the
   corpus and deep module bytes are stable across the two commits.
3. **Before the base record, the stray `max_windokw_floats` typo in `base/consts.rs` was reverted
   by Tiger's word** ("Revert it"). The edit belonged to the concurrent view-distance session, which
   had flagged it as stray and was waiting for this answer.

Also at T3: decision 115 recorded in interactive-resume's `10-decisions.md`, with rows 34 and 60
amended. It sits uncommitted in that tree, beside other sessions' edits.

---

## Summary

A scene gives each object its angles: `yaw`, `pitch` and `roll` for an image, and `yaw` for a text.
Today the engine reads these angles in degrees. The language reads angles in radians: `sin` and `cos`
take radians, and `pi` and `tau` are constants. So an author who computes a heading must convert it
by hand. This plan makes the engine read the scene's angles in radians. The names stay the same. The
cost: a scene written for `0.21` keeps its numbers and turns to a different angle, with no error. For
example, `yaw = 90` turns 90 rad, which is 116.6° after the wrap.

---

## Context

This section describes the base commit, `5c39ccf` (moveby), with moveby-lang at `d694e20` (`~/works/ride`).

**Two paths make a card.** Both paths end in one shared tail, `emit_card`. Today `emit_card` converts
degrees to radians for the two paths.

```
 PLACED PATH (a scene)                              ROAD PATH (a road-frame object)
 scene.moveby: yaw = 90                             SceneryObject.rotation_deg (degrees)
      │ compile; $fill writes the value block            ▲ track wire: 0.1° steps
      ▼                                                  │ (scenery/wire.rs:105)
 value block [x, y, z, yaw, pitch, roll, …]              │
      │ scenery.rs:142  destructure yaw_deg, …           │
      ▼                                                  │
 CardPose { yaw_deg: -yaw_deg, pitch_deg, roll_deg }  CardPose { yaw_deg: obj.rotation_deg, … }
      scenery.rs:170-174                                 scenery.rs:285-287
      └──────────────────────┬───────────────────────────┘
                             ▼
             emit_card  scenery.rs:420-422
               yaw_deg.to_radians().sin_cos()   ← the one conversion, today
```

A text has the same split. The placed path reads the record's `yaw_deg` and converts it at
`layers/text.rs:202`. A road-frame text has no yaw of its own. It follows the road heading θ(s).

**The record's unit is a decision.** Decision 60 says: "The record's angles are degrees." Decision 34
says: "a card at +90° faces +X". Both are rows of
`~/works/interactive-resume/docs/engine-library/10-decisions.md`.

**The language works in radians.** moveby-lang has no units. `guide/concepts.md:65` says: "`sin` and
`cos` take radians." `guide/language-tour.md:22` lists `pi` and `tau` as constants. The site says the
same: "Numbers have no units" (`apps/site/src/routes/language/+page.svelte:136`).

**The road path is not on the build's path.** `moveby build` writes a SCENERY section with no
road-frame object. `scenery_from_grid` sets `objects: Vec::new()` (`config_wire.rs:263`). Road-frame
objects come from two places only: the old track files of the goldens, and the studio flavor's
JS-object decoder (`decode.rs:280-282`, keys `rotationDeg`, `pitchDeg`, `rollDeg`).

**The goldens hold a rotated road card and no placed data.** `home.bin` holds a road card with a
rotation of 180°. Its bytes `3000000000e80700004040901c` are in the file, and
`docs/architecture/07-track-file.md:62-70` decodes them. `home.bin` has no placed data
(`07-track-file.md:58-59`). So `lib-baseline-gate` runs the road path with a non-zero yaw. It does not
run the placed path.

**The binding's two GL goldens draw no rotated card.** `scene-gl-calls.golden.json` records a fake
engine. `scene-gl-60-frames.golden.json` records a real engine with three road-frame cards and two
road-frame labels (`scene-gl.test.mts:465-490`). The cards have no rotation, and the track has no
placed data. So neither golden changes.

**Where a scene writes a non-zero angle today.**

| File | Line | Value |
|------|------|-------|
| `packages/wasm-engine/tests/placed_test.rs` | 296, 421 | yaw `90.0` in a placed record |
| `packages/wasm-engine/tests/text_test.rs` | 777 | `lp.heading.to_degrees()` into a placed label |
| `packages/wasm-engine/src/test_ext.rs` | 338-340 | `world_from_road`: radians → degrees for the record |
| `packages/engine-binding/scripts/rebuild-scene-fixtures.ts` | 200 | the `guide` scene: `0..90` |
| `packages/engine-binding/tests/scene-draw.test.mts` | 342, 352 | `> 1`, a bound that the `0..90` range sets |
| `packages/moveby-build/tests/fixtures/build/main.moveby` | 22 | the same `0..90` line |
| `apps/site/samples/language/when/scene.moveby` | 16 | the same `0..90` line |
| `apps/site/samples/language/objects/scene.moveby` | 10 | the comment `// degrees` |
| `apps/site/src/routes/language/+page.svelte` | 128 | "`yaw` is positive clockwise" (no unit) |

The corpus fixture `scene-corpus.moveby` also writes `yaw = 7`, `14`, … Its test compares the values
that the module writes, not a drawing. So its numbers stay legal and its test stays true.

**No consumer scene writes a non-zero angle.** A search of `~/works/interactive-resume` at `8680f4b`
for `yaw`, `pitch` or `roll` set to a non-zero value in a `.moveby` file finds none.

---

## Decision

The value block's angles become radians. `CardPose` holds radians, and `emit_card` reads them with no
conversion. The placed paths of images and texts pass the record's angles through as found. The road
path keeps its degree fields and converts at its call site. The names `yaw`, `pitch` and `roll` do not
change. This plan does not touch the site. A later plan, `site-radians`, changes the site after this
plan is `approved` and the package is published.

---

## Architecture

### Fork 1 — where the conversion lives

- **(a) The engine. Chosen.** `CardPose` takes radians. The placed path reads the record directly. The
  road path calls the same `f32::to_radians()` that `emit_card` calls today, one step earlier.
- **(b) The binding.** The binding multiplies each angle by π/180 before each frame. Lost: the module
  writes the value block in place (`value_view`, `engine.rs:58-63`), and the binding does not touch the
  values. This option adds a pass over the block for each frame. It also keeps degrees in the engine.
- **(c) The build.** `moveby build` rewrites each angle expression into degrees. Lost: the language
  has no units, and the build does not rewrite expressions today. The build would need to know which
  outputs are angles.

The cost of (a): two units live in the engine. The record and `CardPose` use radians. The road-frame
`SceneryObject` uses degrees. Each name says its unit: `rotation_deg`, `pitch_deg`, `roll_deg` and
`rotationDeg` keep the suffix, and `CardPose` loses it.

**Byte-identical on the road path, by construction.** Today `emit_card` computes
`r = obj.rotation_deg.to_radians()`. After the change, `emit_road_card` computes the same
`obj.rotation_deg.to_radians()` and `emit_card` reads `r`. The function is the same, and its input is
the same `f32`. So `r` has the same bits. The `sin_cos` that follows also gets the same input. The
golden of `home.bin` holds a road card at 180°, so `lib-baseline-gate` checks this claim with a real
value (Context).

**The placed path changes by design.** Today the engine computes `(-90.0_f32).to_radians()` from a
record of `90.0`. After the change, a record of `FRAC_PI_2` gives `-FRAC_PI_2`. The negation is exact.
These two `f32` values can differ in the last bit. No golden holds placed data, so no golden changes.
The placed tests change their inputs to radians.

### Fork 2 — the text's `yaw`

- **(a) The text's `yaw` is radians too. Chosen.** One word has one meaning: an image's `yaw` and a
  text's `yaw` use the same unit.
- **(b) Only images change.** Lost: `yaw` would mean degrees on a text and radians on an image.

Cost of (a): none beyond the image change. `layers/text.rs:202` loses one `.to_radians()`.

### Fork 3 — the names

- **(a) Keep `yaw`, `pitch`, `roll`. Chosen.** The language has no units. A unit in a name would be
  the only one in the language. Decision 39 fixes the property list.
- **(b) Rename to `yaw_rad`, `pitch_rad`, `roll_rad`.** An old scene then fails to build, so the
  change is loud. Lost: every scene changes its names, and the names carry a unit that no other
  property carries (`x` is not `x_m`).

Cost of (a): an old scene builds and runs. Its angles mean radians now. `yaw = 90` turns 90 rad, and
90 rad = 14.32 turns. The part after the 14 whole turns is 0.3239 × 360° = 116.6°. No check can catch
this. Any finite angle is legal, because a spinning card counts up past 2π. Decision 36 rejects only a value that is not finite,
and `check_values` has no angle bound (`layers/scenery.rs:320-324`). The
mitigations: the package version changes (Non-goals), and no consumer scene writes a non-zero angle
today (Context).

### Fork 4 — the site

The site installs `@i7r.tech/moveby` from npm at one exact version (decisions 107, 112). A sample
rewritten to radians builds and type-checks with the old package. It draws a wrong angle, and no site
test sees it today. So the site cannot change in the same step as the engine.

- **(a) A later plan, `site-radians`. Chosen (Tiger, 2026-12-05).** It starts after this plan is
  `approved` and the package is published. It bumps the site's pin and changes the site's samples
  and page in one commit. It also adds a test that reads the sample's angle. Cost: one more plan and
  one more approval wait. Until then, the site documents its pinned version, and that version still
  reads degrees. So the site stays correct.
- **(b) A Phase 3 in this plan.** Lost: Tiger must publish before review, which overrides R6. The plan
  would also write the `site` surface, which site-analytics (`in-progress:3`) holds.

---

## Implementation Plan

Two phases. Phase 1 changes the engine. Phase 2 changes the scenes of the workspace's tests. Each phase
ends with the whole test command green.

### Phase 1 — the engine reads radians

1. **Record the base.** Run `bun run test` and write down the Rust count and the bun count. Hash
   `packages/wasm-engine/dist/wasm_engine.d.ts` and `dist-core/wasm_engine.d.ts`. Run `cargo clippy`
   and write down the warnings.
2. **`CardPose`** (`layers/scenery.rs:376-378`): rename `yaw_deg`, `pitch_deg`, `roll_deg` to `yaw`,
   `pitch`, `roll`. The doc comment says "radians".
3. **`emit_card`** (`layers/scenery.rs:420-422`): `yaw.sin_cos()`, `pitch.sin_cos()`,
   `roll.sin_cos()`. Remove the three `.to_radians()`.
4. **The placed path** (`layers/scenery.rs:142`, `:170-174`): destructure `yaw, pitch, roll`. Write
   `yaw: -yaw`. Correct the decision 34 comment to "+π/2 faces +X".
5. **The road path** (`layers/scenery.rs:285-287`): `yaw: obj.rotation_deg.to_radians()`, and the same
   for `pitch_deg` and `roll_deg`.
6. **The placed text** (`layers/text.rs:186`, `:200-202`): destructure `yaw`. Remove
   `let yaw = yaw_deg.to_radians();`. Correct the comments at `:161` and `:200`.
7. **`world_from_road`** (`test_ext.rs:338-340`): `lp.heading - object.rotation_deg.to_radians()`,
   `object.pitch_deg.to_radians()`, `object.roll_deg.to_radians()`. The round trip through degrees goes.
8. **The tests.** `placed_test.rs:296` and `:421`: `FRAC_PI_2` in place of `90.0`. Correct their
   comments ("yaw 90°" → "yaw π/2"). `text_test.rs:777`: `lp.heading`. Search the Rust tests for every
   other placed record or placed label with a non-zero angle. Change each one the same way.
9. **The doc comments** of `value_len` and of the record in `layers/scenery.rs` and `layers/text.rs`
   say "radians" where they name the angles.
10. **Test gate (objective):**
    - `cargo test --test placed_test placed_yaw_turns_the_card` passes (in `packages/wasm-engine/`).
    - `cargo test --test baseline_test` passes with no `BASELINE_BLESS`. A red golden is a defect.
    - `bun run test` passes at the root. Its Rust and bun counts equal the base counts.
    - `cargo clippy` has no new warning.
    - After `bun run --cwd packages/wasm-engine build:stable`, the two `.d.ts` files equal the base.
11. **Comprehension gate (subjective):** the agent asks one unpredictable question of three lines or
    fewer. Example of the kind: "A scene writes `yaw = pi`. What does `CardPose.yaw` hold after
    step 4, and which world axis does the card face?"

### Phase 2 — the workspace's scenes write radians

1. **The `guide` scene** (`rebuild-scene-fixtures.ts:200`): `0..90` becomes `0..tau/4`. Each bound of
   `interpolate` is an `Additive` expression (`~/works/ride/src/moveby-lang.langium:156-159`), so
   `tau/4` is legal.
2. **Rebuild the fixtures:** `bun run packages/engine-binding/scripts/rebuild-scene-fixtures.ts`. Only
   the `guide` entry of `scene-modules.json` may change. Report any other diff as a finding.
3. **`scene-draw.test.mts:342`, `:352`:** the bound `> 1` came from the `0..90` range. Assert the rule
   in its place: one second on, the spring has moved the card, so the value is not 0.
4. **`packages/moveby-build/tests/fixtures/build/main.moveby:22`:** the same `0..tau/4`.
5. **Test gate (objective):**
    - `bun test packages/engine-binding/tests/scene-draw.test.mts` passes, with the test "scene.reset
      drops every delta snapshot: the next frame the block holds is a rising edge again".
    - `bun run test` passes at the root. Its counts equal the base counts.
6. **Comprehension gate (subjective):** the agent asks one unpredictable question of three lines or
   fewer. Example of the kind: "One second into the `guide` spring, about what value does `yawOf`
   read now, and why did `> 1` have to go?"

---

## Requirements

### Functional

- [x] A placed image with a record yaw of `FRAC_PI_2` faces +X (`placed_yaw_turns_the_card`).
- [x] A placed image reads `pitch` and `roll` in radians. A placed text reads `yaw` in radians.
- [x] A road-frame object reads `rotationDeg`, `pitchDeg` and `rollDeg` in degrees, as today.
- [x] The `guide` scene's spring ends at `tau/4`.

### Non-functional

- [x] Every golden of `lib-baseline-gate` passes with no bless.
- [x] The JS surface does not change: both `.d.ts` files equal the base.
- [x] No new `cargo clippy` warning.
- [x] No new conversion runs per frame. The placed path loses three multiplies per card and one per
      text. The road path keeps its three.

---

## Non-goals

- **The road-frame object stays in degrees.** This covers `SceneryObject.rotation_deg`, `pitch_deg`,
  `roll_deg`, the JS keys `rotationDeg`, `pitchDeg`, `rollDeg`, the wire's 0.1° step, and the contract
  `engine-scenery-objects.v1.md`. Why: the build never writes such an object (Context). A change would
  need a new wire version, new fixture files and a golden bless. Cost: two units in one engine. The
  `_deg` suffix names the old unit.
- **The road file's `turn` stays in degrees.** The request names `yaw`, `pitch` and `roll` only. Cost:
  the site's sentence "`yaw` is positive clockwise, like `turn`" compares a value in radians with a
  value in degrees. `site-radians` names both units on that page.
- **No check catches an angle written in degrees.** Any finite angle stays legal (decision 36; `layers/scenery.rs:320-324`).
- **The package version and the publish come after `approved`** (R6). The change breaks a scene that
  writes a non-zero angle, so the next version must say so.
- **`apps/site/samples/showcase/curves/*.moveby`** keep `rollDeg` and `deg`. The site samples these
  curves with the compiler for a chart (`apps/site/scripts/curves.mts`). The engine never reads them.
- **The dated research documents and the old plans** keep their degrees. They are history.

---

## Open Questions

*None.*

---

## Constraints

- **Do not bless a golden.** The road path is byte-identical by construction (Architecture, Fork 1).
  A red `baseline_test` is a defect (`CLAUDE.md` §10, "Never bless a golden").
- **The output stays deterministic.** The change removes a multiply. It adds no clock and no
  iteration order (`CLAUDE.md` §10, commitment 3; `PRINCIPLES.md` §11).
- **One word, one meaning.** `yaw` means one unit on an image and on a text
  (`feedback_one_word_per_meaning.md`).
- **A comment that the change makes false is part of the change.** This covers each "+90°", each
  "degrees" and each `yaw_deg` in a comment of the touched files (`CLAUDE.md` §10, craft rules;
  `PRINCIPLES.md` §21).
- **A test asserts the rule, not a number that a range set** (`feedback_test_derives_from_constants.md`).
- **The decision list changes at T3.** This plan changes decision 60's last sentence and the example
  of decision 34. At T3, record one new decision row in
  `~/works/interactive-resume/docs/engine-library/10-decisions.md`. It says that the record's angles
  are radians and that a card at +π/2 faces +X.

---

## Sub-tasks

The diff of Phase 1, steps 3–5, in `layers/scenery.rs`:

```rust
// emit_card — today
let (sy, cy) = yaw_deg.to_radians().sin_cos();
// emit_card — after
let (sy, cy) = yaw.sin_cos();

// placed path — today                       // placed path — after
yaw_deg: -yaw_deg,                           yaw: -yaw,

// road path — today                         // road path — after
yaw_deg: obj.rotation_deg,                   yaw: obj.rotation_deg.to_radians(),
```

A small check of the placed path, at yaw = π/2. The record holds `1.5707964` (`FRAC_PI_2` as `f32`).
`CardPose.yaw` is `-1.5707964`. `sin_cos` gives `(-1.0, ≈0)`. So the card's right axis turns from +X
toward −Z, and the card faces +X. Today a record of `90.0` gives the same result through
`(-90.0).to_radians()`.

---

## References

| Topic | Tier | Source |
|-------|------|--------|
| `sin` and `cos` take radians | 3 | `~/works/ride/guide/concepts.md:65` @ `d694e20` |
| `pi`, `tau` are constants | 3 | `~/works/ride/guide/language-tour.md:22` @ `d694e20` |
| `interpolate` bounds are expressions | 3 | `~/works/ride/src/moveby-lang.langium:156-159` @ `d694e20` |
| The record's angles are degrees; +90° faces +X | 3 | decisions 60 and 34, `~/works/interactive-resume/docs/engine-library/10-decisions.md` @ `8680f4b` |
| The value block is written in place | 3 | `packages/wasm-engine/src/engine.rs:58-63` (lib-value-entry) |
| A value that is not finite fails loud; no angle bound | 3 | decision 36; `layers/scenery.rs:320-324` |
| The GL goldens draw no rotated card | 3 | `packages/engine-binding/tests/scene-gl.test.mts:465-490` |
| The site pins the npm package | 3 | decisions 107 and 112 |
| `home.bin` holds a road card at 180°, no placed data | 3 | `docs/architecture/07-track-file.md:58-70`; the bytes in `tests/fixtures/home.bin` |
| The build writes no road-frame object | 3 | `packages/wasm-engine/src/config_wire.rs:263` |
| Sprites and billboards (the card's basis) | 3 | `.claude/ENGINE_FOUNDATIONS.md` §13 |
| `f32::to_radians` is a pure function of its input | 2 | Rust core library, `f32::to_radians` |
