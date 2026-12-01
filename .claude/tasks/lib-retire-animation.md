# Task: lib-retire-animation — delete the engine's animation: springs, oscillators, shape equations and the clock

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

## Status — latest (2026-12-01)

**Implemented, all 4 phases.** Built on branch `rfc/lib-retire-animation` off `138a995`, 9 commits. Merged
to `main` by fast-forward (`138a995..f9e5dd0`) at Tiger's order, before review. Pushed to
`origin/main` on 2026-12-01. Tiger ordered every phase built without a T5 stop. Four comprehension questions are
owed (D26–D29, below). Review (T8) waits for Tiger.

**Base record.** `138a995` is the commit that the oracle copies from (`ENGINE=`).

| What | Base `138a995` | Now |
|------|----------------|-----|
| Rust tests (both flavors) | 702 | 456 |
| `test:wasm` | 56 | 44 |
| binding tests | 37 | 37 |
| clippy, three forms | 0 warnings | 0 warnings |
| core `.wasm`, `build:stable` | 190645 bytes | 167876 bytes (−12 %) |
| full `.wasm`, `build:stable` | 284021 bytes | 214187 bytes (−25 %) |

**Measured results.**

- Re-base A: 2278 shared frames on `home`, 2116 on `track`. Only `scenery`, `text` and `state` changed.
- Phases 2 and 3 changed no golden. Phase 1 changed no engine code, so the new emit draws the stripped
  fixtures bit for bit as the base engine does.
- Re-base B: 1192 shared frames on `home`, 1030 on `track`. Only `state` changed.
- Both fixtures of `138a995` now fail to load with `WIRE_ANIM`. No one-byte corruption of the new
  fixtures and no truncation of them made the decoder panic.
- `.d.ts`, both flavors, comments removed: only `update` and `time` leave. Three doc comments also
  changed, from `update → fill` to `seek → fill`.

**Where the build differs from the plan.**

- **The "past" cull went too, with `CULL_PAST_MARGIN_M`.** Without animation the `s` window admits only
  cards ahead of the player, so the check could never be true. Phases 2 and 3 changed no golden.
- **`bun run check-types` needs a `nightly` toolchain that this machine does not have.** It passed with
  a temporary `rustup` wrapper, for that one run, that resolved `nightly` to `nightly-2025-10-27`. No
  toolchain was installed or linked.
- **Tests added.** Two rules lost their only test, so a static one replaces each: a `scale = 0` object
  draws nothing, and a `heightM = 0` label draws nothing. The `WIRE_ANIM` and JSON-key tests have one
  twin for objects and one for labels.
- **The phase steps changed from the first text.** As first written, a phase deleted or refused
  something that a test of a later phase still read. Phase 1 changed the dwell guards. Phase 2 deleted
  the strip check and added the `WIRE_ANIM` message. Phase 3 made the harness edits that the removed
  fields force. Phase 4 listed more clock callers. Every gate also ran `test:wasm` and clippy in three
  forms.

**A cost that the first text did not state.** In `track.bin`, 107 of 193 objects rest at `scale = 0`, and
58 of 82 labels rest at `heightM = 0`. Their animation made them visible. After the strip they do not
draw, so the baseline goldens cover fewer cards.

**Comprehension debt.**

- **D26 (Phase 1).** Phase 1 changed no engine code. Which test-harness function made the `track` dwells
  240 and 576 frames long, and why did both fall to 180 after the strip?
- **D27 (Phase 2).** A label header byte is `0b010`. If `read_road_label` ignored the bit, which bytes
  would the reader take for the next thing, and why?
- **D28 (Phase 3).** `road_order` now admits `s > position + NEAR_PLANE`. Why could the removed check
  `s < position − CULL_PAST_MARGIN_M` never be true now, and what made it true before?
- **D29 (Phase 4).** The app called `update` every frame before. Why did re-base B change no `road`,
  `scenery` or `text` digest, and which one value does the `state` part still hold?

**Still stale, outside this plan's write-set.** `docs/architecture/` (measured at `1dc9e10`) and the
contracts `.claude/contracts/engine-scenery-objects.v1.md` and `engine-text.v1.md` still describe
animation.

## Summary

The engine animates road-frame objects and labels with its own code: a closed-form spring, an
oscillator, an equation parser and evaluator, an arm clock (`update`, `time`), and the codecs and rules
for each. moveby-lang now computes every animated value in its own module (`wasm-backend`, `delta`,
`interpolate`, `import`, `move` are committed in `~/works/ride`). This plan deletes the engine's
animation. A road-frame object and a label keep their static values. The placed path of
`lib-world-objects` takes animated values from the scene module (`scene-wasm-handoff`). The cost: the
committed fixtures lose their animation, so the baseline goldens change twice, by design, in two phases
that say which parts may change. A second cost: the corpus's road-relative animated channels (105 of
them move an object along `s`) have no engine path after this plan until Fork F5 (road values) is
answered. The copy in interactive-resume still runs them.

---

## Context

**What the engine did at `138a995`, before this plan** (paths in `packages/wasm-engine/src/`):

```
 update(dt) ─► Core::advance (time += dt) ─► SceneryLayer::arm        the arm store: PropTriggers
 seek(m)    ─► Core::seek                 ─► SceneryLayer::reconcile
 emit       ─► resolve_prop / resolve_text_prop ─► eval_chain │ eval_oscillation │ eval_expr ─► vertices
 construct  ─► the wire / JSON decoders ─► O8–O10, T7–T8 ─► max_s_displacement (the cull margin)
```

| Part | Where | What goes |
|------|-------|-----------|
| the animation owner | `anim.rs`, `anim/schema.rs` (416), `anim/spring.rs` (344), `anim/wire.rs` (258), `base/expr.rs` (696) | all of it |
| scenery consumer | `layers/scenery.rs`: `triggers` :40, `max_s_displacement` :45, `PropTriggers` :59, the precompute :145–214, `arm` :226, `reconcile` :262, the cull margin :428, `resolve_shape_t` :607, `resolve_prop` :635 | the animation part. The static emit stays. |
| scenery schema and wire | `layers/scenery/schema.rs` (`SceneryError::Anim` :130, O8–O10, `osc_bad`, `shape_bad`, the `expr` import :11); `layers/scenery/wire.rs` (header bits 0–2 :92–94, `write_animate` :141, `write_oscillate` :162, `write_shape`, the read side from :316) | the three channels |
| text consumer, schema, wire | `layers/text.rs` (:9–18 imports, `max_s_displacement` :83, :161, the margin :306, `resolve_text_shape_t` :393, `resolve_text_prop` :413); `layers/text/schema.rs` (`TextError::{Anim, Shape}` :110–111, T7 :271, T8 :282); `layers/text/wire.rs` (header bits 0–1, read :297–302) | the two channels |
| the clock | `engine.rs`: `update` :226, `time` :238, the `reconcile` call in `seek` :245; `core.rs`: `time` :23, `advance` :83 | all of it. `seek` stays, as a plain setter. |
| the JSON decoder (studio flavor) | `decode.rs`: imports :14, :20; the anim, oscillation and shape decoders (`expr::parse` :478) | the decoders |
| re-exports and errors | `lib.rs` :51 (`mod anim`), :61 (comment), the `anim::schema` re-export and `expr` in `pub use base::{…}`; `base.rs:7`; `base/wire.rs` `WireError::BadProgram` | all of it |
| the binding | `errors.ts:17` (`expr`), `:29` (`WIRE_PROGRAM`); `passes/scenery.ts:49–53` (`SCENERY_ANIM`, `SCENERY_OSC`, `SCENERY_SHAPE`); `passes/text.ts:44–45` (`TEXT_ANIM`, `TEXT_SHAPE`) | messages only. The binding has no animation logic. |
| tests | `spring_test.rs` (17), `expr_test.rs` (45), `shape_test.rs` (18); the animation tests in `scenery_test.rs`, `text_test.rs`, `config_wire_test.rs`, `decode_wasm_test.rs` (:569, :826–851); `core_flavor_wasm_test.rs:131` (`update`); `engine-binding/tests/errors.test.mts:41`, `fake-engine.mts:65` | the animation tests |
| the baseline gate | `tests/baseline_test.rs`: `has_time_animations` :59, the dwells (`dwell_frames` :130, `armed_durations` :143), `update(DT)` in `step` :192–195, the `state` part :244, `every_dwell_starts_its_time_animations_at_zero` :539 | the time logic. The goldens re-base. |
| fixtures | `tests/fixtures/track.bin`, `home.bin` (they hold springs, oscillators, time channels and shapes); `tests/fixtures/v4/home.bin` (read by `config_wire_test.rs:1606`) | re-encoded without animation |

**What replaces it.** The moveby-lang module computes each value from `position` and `time`. A spring is
a library of language functions (`import`). A time-armed channel is `WHEN … delta time`. The ride's
corpus compiles whole, and the module agrees with `evaluate` bit for bit on 283,520 values
(`~/works/ride/.claude/docs/animation-language-gap-20261201.md` §1). The module's values reach the
engine through the placed path, not the road-frame path.

**Who still reads this code outside this repository.** `~/works/ride/experiments/beats-corpus/oracle/copy.sh`
copies `anim/schema.rs`, `anim/spring.rs` and `base/expr.rs` from
`$HOME/works/moveby/packages/wasm-engine/src` by default. Its copies are already in the oracle's own
`src/`. After this plan, a new copy must name the base commit of this plan (`ENGINE=` a checkout of it).

**Foundations.** `ENGINE_FOUNDATIONS.md` has no animation card. One sentence in the build-flavors part of
§6 names the `expr` string parser and its evaluator. It becomes false.

---

## Decision

1. **Delete the animation only.** The road-frame object and label paths stay, with static values. The
   placed path stays. `seek` stays, as a plain setter of the playhead.
2. **Re-encode the fixtures first,** while the codecs still exist: decode, drop `animate`, `oscillate`
   and `shape`, encode. Then re-base the goldens once for that change (re-base A).
3. **A file that still holds animation fails loud.** On the wire, a set animation bit in an object or a
   label header gives the new code `WIRE_ANIM`. The section versions do not change. In the JSON decoder
   (studio flavor), an `animate`, `oscillate` or `shape` key gives `SCENERY_ANIM` or `TEXT_ANIM`, with a
   new message: "animation moved to the scene module".
4. **Delete the clock last,** with the baseline harness change: no `update`, no `time`, no dwells. Then
   re-base the goldens once more, for the `state` part only (re-base B).

---

## Architecture / Design

| Option | Cost | Verdict |
|--------|------|---------|
| **Reserve the header bits; a set bit is `WIRE_ANIM` (chosen)** | three dead bits in the scenery header byte, two in the text header byte | a version-1 or version-2 file with no animation loads unchanged |
| Bump the SCENERY and TEXT section versions | a third reader branch per section | every file re-encodes for no gain |
| Ignore the animation bits and skip their bytes | — | rejected: the file loads without its animation and no error says so (Core Principle 3) |
| **Re-base in two phases, each with a stated part set (chosen)** | two blesses | each diff is small and checked by a rule |
| One re-base at the end | one bless | rejected: the diff mixes the fixture change and the harness change |
| Delete the road-frame object and label paths too | — | rejected here: the resume's 399 road-value channels (Fork F5 in `scene-wasm-handoff`) depend on that answer |
| Run this plan after `scene-wasm-handoff` | the integration must keep the old frame form beside the new one | rejected: this plan needs nothing from the language, and the integration gets simpler after it |

**The two re-bases.** A frame is keyed by its aspect, its script segment and its `s`. Re-base A: the
dwells get shorter, because no time animation is armed, so some dwell frames disappear. For every frame
that is in both runs, the `road`, `field`, `fieldRanges`, `camera` and `backdrop` parts stay bit-equal.
Only the `scenery`, `text` and `state` parts may change (`state` holds `time`, which the shorter dwells
change). Re-base B: the harness has no dwells, so the dwell frames disappear. For every frame that is in
both runs, only the `state` part may change: it loses `time`.

---

## Implementation Plan

Record the base first (`CLAUDE.md` §10): the test counts of `bun run test`, the `.d.ts` files of both
flavors, and the commit hash. Name that commit in the board row: the oracle copies from it later.

### Phase 1 — the fixtures without animation, re-base A

1. Copy the base fixtures and goldens to `tests/fixtures/pre-retire/` (`track.bin`, `home.bin`,
   `baseline/*.txt`). The temporary tests below read these copies, not `git show`, so a shallow clone
   works.
2. Add a migration in `tests/config_wire_test.rs`, gated by `FIXTURE_STRIP_ANIM=1` (as `BASELINE_BLESS`
   gates the goldens): decode, set every `animate`, `oscillate` and `shape` to `None`, encode, write the
   fixture. Without the variable it does nothing. Run it once.
3. Add the check `stripped_fixture_equals_base_minus_animation`: the new fixture decodes to the
   `pre-retire/` config with the three channels set to `None`. Phase 2 deletes this check (see the status
   section).
4. `v4/home.bin`: the encoder writes only version 5. Delete the v4 fixture and its migration test
   (`config_wire_test.rs:1606`). That migration shipped in `lib-tagged-track`, and a v4 file now fails
   at the frame version check. The evidence for D10 then lives at the base commit only.
5. Change the baseline harness for the stripped fixtures. `TRACK.has_time_animations` is false. A dwell
   must hold one scenery picture. The moved-object test picks an object with a scale above 0.
6. Bless the goldens (`BASELINE_BLESS=1`), in a commit of its own. Add the test
   `rebase_a_changes_only_animated_parts`: it compares the blessed file with `pre-retire/baseline/` by
   frame key, with the rule above. It does not decode the old fixtures. It holds their dwell lengths as
   constants. Phase 4 replaces it.
7. **Test gate (objective):** `bun run test` green; `test:wasm` green; the re-base rule test green;
   clippy 0 warnings in its three forms.
8. **Comprehension gate (subjective):** one unpredictable question of 3 lines or less. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — labels lose `animate` and `shape`

1. `layers/text/schema.rs`, `text.rs`, `text/wire.rs`: delete the two channels, T7, T8, the margin and
   the resolve functions. The reader gives `WIRE_ANIM` for a set bit 0 or 1.
2. `decode.rs`: an `animate` or `shape` key on a label gives `TEXT_ANIM`. `passes/text.ts`: delete
   `TEXT_SHAPE`, change the `TEXT_ANIM` message. `errors.ts`: add `WIRE_ANIM`.
3. Tests: a label header with bit 0 set gives `WIRE_ANIM`; a JSON label with `shape` gives `TEXT_ANIM`.
   Delete the label animation tests and the strip check of Phase 1.
4. **Test gate (objective):** `bun run test` green; `test:wasm` green; `baseline_test` green with **no
   bless**; clippy 0 in its three forms.
5. **Comprehension gate (subjective):** as above, to reach `verified:2`.

### Phase 3 — objects lose `animate`, `oscillate` and `shape`; `anim/` and `expr.rs` go

1. `layers/scenery/schema.rs`, `scenery.rs`, `scenery/wire.rs`: delete the three channels, O8–O10,
   `PropTriggers`, `arm`, `reconcile`, the margin, `resolve_prop` and `resolve_shape_t`. The reader gives
   `WIRE_ANIM` for a set bit 0, 1 or 2. The `seek` and `update` bodies lose their layer calls.
2. Delete `anim.rs`, `anim/`, `base/expr.rs`, `WireError::BadProgram`, and their re-exports in `lib.rs`
   and `base.rs`. `decode.rs`: the three keys on an object give `SCENERY_ANIM`.
3. The binding: delete `expr`, `WIRE_PROGRAM`, `SCENERY_OSC`, `SCENERY_SHAPE`; change the
   `SCENERY_ANIM` message. Correct the known codes and the `expr` expectation in `errors.test.mts`.
4. Delete `spring_test.rs`, `expr_test.rs`, `shape_test.rs` and the object animation tests. Add the two
   fail-loud tests (wire bit, JSON key).
5. `baseline_test.rs` reads the removed fields. Delete `armed_durations` and
   `every_dwell_starts_its_time_animations_at_zero`. A dwell holds `MIN_DWELL_FRAMES`, which is the
   length it already has after the strip. The goldens stay.
6. **Test gate (objective):** `bun run test` green; `test:wasm` green; `baseline_test` green with **no
   bless**; clippy 0 in its three forms; `grep -rn "anim::\|expr::" packages/wasm-engine/src` gives no
   hit.
7. **Comprehension gate (subjective):** as above, to reach `verified:3`.

### Phase 4 — the clock, re-base B

1. Delete `Engine::update`, `Engine::time`, `Core::time` and `Core::advance`. `seek` calls only
   `Core::seek`.
2. `baseline_test.rs`: delete `has_time_animations`, the dwells and `update(DT)`. The `state` part
   holds `position` only. Rewrite
   the header comment and `:51`. Bless, in a commit of its own. Replace the re-base A test with
   `rebase_b_changes_only_state`, which compares against the Phase 1 goldens (copy them to
   `pre-retire/` first). After the gate is green, delete `pre-retire/` and the rule test: the new
   goldens are the baseline.
3. `core_flavor_wasm_test.rs:131`, `fake-engine.mts:65`, `lib_test.rs` (the clock tests and the
   `core.time` write) and `absent_layer_test.rs:13`: remove the clock calls.
4. Correct the comments that become false: `lib.rs:61`, `config_wire.rs:34`, `base/consts.rs:91`, the
   `baseline_test.rs` header, and the build-flavors sentence in `ENGINE_FOUNDATIONS.md` §6.
5. Diff `dist/wasm_engine.d.ts` and `dist-core/wasm_engine.d.ts` against the base: only `update` and
   `time` leave.
6. **Test gate (objective):** `bun run test` green; `test:wasm` green; the re-base B rule test green;
   clippy 0 in its three forms; `bun run check-types` green; the `.d.ts` diff is exactly the two removed methods in both flavors.
7. **Comprehension gate (subjective):** as above, to reach `verified:4`.

---

## Requirements

### Functional

- [x] No engine code computes an animated value. `grep` for `eval_chain`, `eval_oscillation`,
      `eval_expr` and `PropTriggers` in `packages/` gives no hit.
- [x] A track file or a JSON config that holds animation fails at construction, with a code.
- [x] A static road-frame object or label draws as before (re-base A rule: only animated values change).

### Non-functional

- [x] The `road`, `field`, `fieldRanges`, `camera` and `backdrop` parts stay bit-equal through all four
      phases, for every frame key in both runs.
- [x] The core `.wasm` gets smaller. Record the size of `dist-core` before and after.

---

## Non-goals

- **The road-frame object and label paths.** They stay. Their fate waits for Fork F5 (road values) in
  `scene-wasm-handoff`.
- **The scene module.** `lib-value-entry` and `scene-wasm-handoff` join the language to the engine.
- **The copy in interactive-resume.** Its engine keeps its animation until `resume-on-moveby` switches
  (decision 54).
- **The language's oracle.** It lives in `~/works/ride`. Write nothing there.

---

## Open Questions

*None.*

---

## Constraints

- **Fail loud** (Core Principle 3): a removed feature in an input is an error, never a silent drop.
- **Bless only in Phases 1 and 4**, each with its rule test. A red baseline in Phase 2 or 3 is a defect
  (`baseline_test.rs` header; `CLAUDE.md` §10).
- **Prove the JS surface** (`CLAUDE.md` §10; `.claude/DO_AND_DONTS.md`): diff both `.d.ts` files.
- **Correct a comment that becomes false** (`PRINCIPLES.md` §21).
- **Keep the debt.** D1, D7 and D25 ask about code that this plan deletes. D10 asks about the v4
  migration test that Phase 1 deletes. They stay on the board until Tiger answers or voids them. Their
  evidence lives at the base commit.
- **Write nothing in `~/works/ride`** (`feedback_extraction_has_own_board.md`).

---

## References

| Topic | File / URL |
|-------|-----------|
| The code to delete, first list | `.claude/research/animation-language-gap-20261129.md` §3 (line numbers from 2026-11-29; this plan's Context is current) |
| What the language now covers | `~/works/ride/.claude/docs/animation-language-gap-20261201.md` §1, §2 |
| The engine's behaviours B1–B11 | `.claude/research/animation-language-gap-20261129.md` §4 |
| The baseline gate | `.claude/tasks/lib-baseline-gate.md`; `packages/wasm-engine/tests/baseline_test.rs` |
| The oracle's copy | `~/works/ride/experiments/beats-corpus/oracle/copy.sh` |
| The plans that built the animation (history) | `_history.md`: `scenery-object-animation`, `scenery-animation-keyframes`, `scenery-idle-oscillation`, `scenery-shape-equation`, `expr-multiarg-functions`, `expr-select-function` |
