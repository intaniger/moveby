# Library extraction board — moveby

> **This repository's board (decision 54, Tiger 2026-11-28):** "target for extractions are at
> ~/works/moveby entirely". The engine and the binding were copied here from interactive-resume at
> `663e262` (this repository's `59fcd30`), with fresh history and the same paths. All extraction work
> happens here. This file is the **single source of truth for the scheduling state of the RFCs below**:
> status · priority · phase · dependencies · write-sets. Their RFC docs hold prose only.
>
> **The rules are in this repository** (`CLAUDE.md` names each file): the lifecycle FSM
> (`.claude/RFC_LIFECYCLE.md`), the surface legend and the clearance rule (`CLAUDE.md` §10). The decision
> list stays in `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## 1. The epic

Extract the engine and the binding, with the scene language, into one library: **moveby**, published as
`@i7r/moveby` from this repository (decision 54).

**The shape: reshape the copy first, package last.**
- **Stage 0** makes the copy build and test on its own (`moveby-bootstrap`).
- **Stage A** keeps every frame byte-identical to interactive-resume at `663e262`. Row 1 builds the gate
  that proves it.
- **Stage B** moves objects and signs to world `x`, `y`, `z` (decisions 18–20, 30, 34–36), and gives the
  camera its side and height offsets on the route (decisions 25–27).
- **Stage C** adds the scene language and its `scene.wasm`.
- **Stage D** adds the road file, the build command and the package. Then the two consumers in
  interactive-resume, `studio-preview` and `resume-on-moveby`, switch to the package.

Two rows are outside this repository: ride's many-export change (`~/works/ride`), and the two consumers.

## 2. The board

`Prio` orders this epic only (0 = first). `OQ` lists the Open Questions that block T3. Each one is a row in
`10-decisions.md`, and a card on the Decision Queue (https://claude.ai/artifact/LXBAhm3hJMU1hm1SQxJWHd).

| RFC | Status | Prio | Phase | Writes | Depends-on | OQ (blocks T3) |
|-----|--------|------|-------|--------|-----------|----------------|
| moveby-bootstrap | **implemented** | 0 | 2 of 2 | **tooling, no engine sector:** root `package.json` (bun workspace, `bun@1.3.10`) + `bun.lock`; `packages/engine-binding/tsconfig.json`; root `bunfig.toml` (`.glsl` as text); the GL spy copied to `packages/engine-binding/tests/` and made green again (red at `663e262`: 4 pass, 10 fail) | — | **None** — built 2026-11-28, both phases test-gated; questions D3, D4 owed (§5). Review (T8) waits for Tiger |
| lib-baseline-gate | **implemented** | 1 | 2 of 2 | **test files only, no engine sector:** `packages/wasm-engine/tests/baseline_test.rs` (new) + `tests/fixtures/{home,track}.bin` (copies) + `tests/fixtures/baseline/*.txt` (golden digests) | — | **None** — built 2026-11-28, both phases test-gated; questions D1, D2 owed (§5). Review (T8) waits for Tiger |
| lib-core-and-layers | **implemented** | 2 | 4 of 4 | projection, scenery, text, vram-buffer, caller — `engine.rs` → new `core.rs` + `road_layer.rs` + `field_layer.rs` + `scenery_layer.rs` + `text_layer.rs`; `macros.rs` (`$layer` arg); `tests/` field paths. Byte-identical, no bless. | lib-baseline-gate · moveby-bootstrap | **None** (decision 31) — built 2026-11-28, four phases test-gated, before rows 0 and 1 are `approved` (§4); questions D5–D8 owed (§5). Review (T8) waits for Tiger |
| lib-tagged-track | **implemented** | 3 | 3 of 3 | decode, caller — `config_wire.rs` (v5 `[tag][ver][len][payload]` sections, ascending), `WIRE_SECTION`/`WIRE_ROUTE`; migrates the test fixture copies (the resume's two files stay v4 in interactive-resume, decision 54); 2 messages for the binding's table. Same frames, no bless. | lib-core-and-layers | **None** — built 2026-11-28, three phases test-gated, before row 2 is `approved` (§4); questions D9–D11 owed (§5). Review (T8) waits for Tiger. **One format question for Tiger:** a file cut between two sections loads with fewer layers |
| lib-layer-composer | **implemented** | 4 | 4 of 4 | caller, vram-buffer, texture — new `engine-binding/src/scene.ts` (`createScene` + 6 factories incl. `backdrop()` (decision 32), fixed slots, listed ⇔ declared; the frame keeps the depth clear), `Engine.layers()` getter, passes disable their attribs, `scenary.ts`→`scenery.ts`, `MovebyError` + per-layer messages (incl. `SCENE_VALUE`); GL-spy golden (the two app callers switch in interactive-resume's consumer RFCs, decision 54) | lib-core-and-layers · lib-tagged-track | **None** (decisions 32, 33) — T3, T4 ✓ by Tiger's order; built 2026-11-28, four phases test-gated, before rows 2 and 3 are `approved` (§4); questions D12–D15 owed (§5). Review (T8) waits for Tiger |
| lib-split-by-owner | **in-review** | next (OQ4 = b) | 5 of 5 | **every engine sector, move only, no bless** — `packages/wasm-engine/src/`: `geometry.rs`, `contract.rs`, `config_wire.rs` split by owner (chosen: `layers/`, `anim/`, `route/`, `base/`); `engine-binding/tests/errors.test.mts` (recursive read) | lib-core-and-layers · lib-tagged-track · lib-layer-composer (none is `approved`; OQ4 = b overrides, §4) | **None** — Tiger answered all six on 2026-11-28 (OQ1 c · OQ2 a · OQ3 Route · OQ4 b · OQ5 a · OQ6 a), folded into the RFC. T3 + T4 by Tiger's executive order 2026-11-28 (§4); standing T5 deferral — each phase's Q goes into D. **T8 by Tiger's order 2026-11-29** ("review the whole codebase within the current branch… fix by your own") with **t_skip** — his own review waived (an explicit override of the Tier-3 no-waiver rule, recorded here by his word). Track C filed + settle applied: `.claude/reviews/whole-codebase-063e3a5-…-20261129.md`. T9 still needs D = ∅ (D16–D20) + Tiger's word. While in flight it parks rows 5, 6, 9 and 10 (§4) |
| lib-split-by-owner | **implemented** | — | 5 of 5 | **every engine sector, move only, no bless** — `packages/wasm-engine/src/`: `geometry.rs`, `contract.rs`, `config_wire.rs` split by owner (chosen: `layers/`, `anim/`, `route/`, `base/`); `engine-binding/tests/errors.test.mts` (recursive read) | lib-core-and-layers · lib-tagged-track · lib-layer-composer (none is `approved`; OQ4 = b overrides, §4) | **None** — Tiger answered all six on 2026-11-28 (OQ1 c · OQ2 a · OQ3 Route · OQ4 b · OQ5 a · OQ6 a), folded into the RFC. T3 + T4 by Tiger's executive order 2026-11-28 (§4); standing T5 deferral — each phase's Q goes into D. Built through Phase 5; merged to `main` (fast-forward, §3); pushed; D16–D20 owed (§5). Review (T8) waits for Tiger |
| lib-world-objects | **implemented** | — | 3 of 3 — T8 awaits Tiger | scenery, text, projection, caller, vram-buffer — a value-driven **placed object/label** path beside the road-frame path (world basis, `cz`-only cull, one shared `cz` sort, shared `emit_card` tail), SCENERY/TEXT section v2; the frame's one value block + `check_values` (decisions 58–59; the JS entry is row 9's); yaw clockwise (decision 34); the `SCENE_VALUE` rules (decisions 36, 60). Road-frame path byte-identical, no bless. (caller: `decode.rs` builds the new config literals) | lib-core-and-layers · lib-tagged-track · lib-layer-composer · lib-split-by-owner (implemented; the lock, §4) | **None** (decisions 34–36, 58–61) — Q27–Q30 answered 2026-11-29; the review's pivot defect fixed in the RFC. **T3 + T4 by Tiger's executive order 2026-11-29 (§4)**; standing T5 deferral — each phase's Q goes into D (D21–D23, §5) |
| lib-route-camera | **implemented** | 6 | 2 of 2 — T8 awaits Tiger | projection, caller — two camera offsets in `Core` (`camera_x` = 0, `camera_y` = `CAMERA_HEIGHT` by default) + `set_camera_offset(x, y)`; eye = `C(s) + N(s)·x + (0, y, 0)` at `s = position`, forward = `T(s)` (decisions 25–27); integrator removed (velocity/paused). The apps change when they switch (decision 54). Defaults = today's camera: **no bless**. Both phases: 351×2 green, goldens unblessed, clippy 0, bun 37, tsc green, `.d.ts` proven both flavors. | lib-core-and-layers | **None** — T3 ✓ 2026-11-28; **T4 by Tiger's executive order 2026-11-29** (§4), standing T5 deferral — D24, D25 booked (§5). **Scope changed by decision 54** (the app steps left): Tiger confirms the T3 holds |
| scene-grammar | proposed | 7 | — (K=4) | **no engine sector:** `packages/moveby-scene` (decision 54): Langium `Moveby` grammar importing ride's rules, checks (`SCENE_CAMERA/KIND/ASSET/PROPERTY/NAME/POSITION`), lowering to plain ride, `track.d.ts` + STATE section + SCENERY/TEXT v2 placed entries | ext: ride grammar (read only) · lib-world-objects (record shape) | **None** (decisions 38–41, 54) — ready for T3 |
| scene-handoff-spike | **accepted** | 8 | — (K=2) | **no engine sector:** `.claude/research/scene-handoff-spike/` (hand-written `.wat` modules + page + harness) + `.claude/research/scene-handoff-spike-<date>.md`. Measures per-property calls vs one batch vs shared memory, and imported vs in-module `sin`. | — | **None** — T3 ✓ 2026-11-28. F1 was chosen before it ran (decision 42): keep, narrow or drop is Tiger's call |
| scene-wasm-handoff | proposed | 9 | — (K=4) | scenery, text, caller — compile lowered ride → `scene.wasm` (one export per lowered fn); `loadTrack(trackBytes, sceneBytes)` + `SCENE_EXPORT`; `createScene<SceneState>` + `scene.draw(state)` + `STATE_FIELD`; `seek(state.position)` + `set_camera_offset`; F1 = (2): `fill` + one copy (decision 42); `SCENE_VALUE` | lib-world-objects · lib-route-camera · lib-layer-composer · scene-grammar · scene-handoff-spike · ext: ride-many-exports | **None** (decision 57) — ready for T3 |
| road-file | proposed | 10 | — (K=4) | decode, sample-table — `road.schema.json` + reader (7 codes) + the Rust encoder as build-only WASM (G2, decision 44); ROUTE section v2 (form 1 points as numbers, form 2 segments → `TrackSegment` + the shared vertical smoothing); change lists → `LaneSpan`/`FieldSpan`; one-time extraction of the 2 committed roads (same frames, no bless) | lib-tagged-track | **None** (decisions 44, 45) — ready for T3 |
| moveby-build | proposed | 11 | — (K=3) | **no engine sector:** the `moveby build <scene.moveby> <road.json> [atlas.json] [--out] [--watch]` command (scene + road required, decision 28; `atlas.json` only when used, decisions 46, 55) + a pure `build()` core, beside the scene compiler; diagnostics `file:line:col CODE message`, exit 1/2, atomic writes, `fs.watch` + 50 ms debounce | scene-grammar · scene-wasm-handoff · road-file | **None** (decision 55) — ready for T3 |
| lib-package | proposed | 13 | — (K=4) | **packaging, no engine sector** (comments only, Phase 3): `@i7r/moveby`, from this repository (decision 54) — prebuilt core `.wasm` (M1), shaders inlined, compiled JS + `.d.ts`, `bin: moveby`, no React, atlas by URL, ride's compiler bundled into `bin: moveby` (decision 56); smoke projects (Vite + plain HTML) from the packed tarball; stops at `npm publish --dry-run` | lib-layer-composer · scene-wasm-handoff · moveby-build | **None** (decision 56) — ready for T3 |
| *external:* ride-many-exports | *outside this repository (`~/works/ride`)* | — | — | — (no write here) | — | also emits `fill` (decision 57) |
| *external:* the consumers — `studio-preview` (12), `resume-on-moveby` (14) | *`~/works/interactive-resume`, its own board* | — | — | — (no write here) | lib-package | — |

## 3. Dependency picture

```
 STAGE 0   0 moveby-bootstrap (the copy builds and tests here; the GL spy green again)

 STAGE A   1 lib-baseline-gate ─► 2 lib-core-and-layers (also 0) ─┬─► 3 lib-tagged-track ─► 4 lib-layer-composer (also 2)
 STAGE B                                                         ├─► 5 lib-world-objects
                                                                 └─► 6 lib-route-camera

 STAGE C   5 ─► 7 scene-grammar ◄── ext: ride grammar (read only)
           8 scene-handoff-spike (no deps; measurement only)
           4, 5, 6, 7, 8 + ext: ride-many-exports ─► 9 scene-wasm-handoff

 STAGE D   3 ─► 10 road-file
           7, 9, 10 ─► 11 moveby-build
           4, 9, 11 ─► 13 lib-package ─► interactive-resume: 12 studio-preview, 14 resume-on-moveby
```

**Accepted (T3, Tiger 2026-11-28):** rows 6 `lib-route-camera` and 8 `scene-handoff-spike`. Row 8 begins
(T4) when Tiger says so. Decision 54 took the app steps out of row 6, so Tiger confirms that its T3 holds.

**Ordered (Tiger, 2026-11-28):** build rows 0 and 2, every phase, without a T5 stop. Each phase advances
on its test gate, and its comprehension question goes into `D` (§5). Rows 0 and 2 are `implemented`.

**Merged (Tiger, 2026-11-28):** rows 1, 0 and 2 are on `main`, by fast-forward, before review. Ship ran ahead
of `approved`. A merge changes no status: each row stays `implemented`, and T8 and `D` are still owed. Review
in this order: row 1 `4898a3d..08fe5ac`, row 0 `08fe5ac..c4288c6`, row 2 `c4288c6..a8a351a`.

**Ordered (Tiger, 2026-11-28, second order):** build rows 3 and 4. Tiger wrote: "start your works on both
`lib-tagged-track` and `lib-layer-composer` EVERY Phases CONTINUOUSLY WITHOUT T5 gates interruption".
The order confirms the T3 of row 3. Row 4 had no Open Question, so Claude reads the order as its T3 and
T4. Each phase advances on its test gate. Its comprehension question goes into `D` (§5). Row 2 is not
`approved`, so the order also overrides the clearance rule (`CLAUDE.md` §10) for rows 3 and 4.

**Ready for T3 (no Open Question):** rows 5 `lib-world-objects`, 7
`scene-grammar`, 9 `scene-wasm-handoff`, 10 `road-file`, 11 `moveby-build`, 13 `lib-package`.

**Implemented (2026-11-28):** rows 0, 1, 2, 3 and 4. Tiger ordered every phase built without a stop. Each
phase advances on its test gate, and its comprehension question goes into the debt `D` (§5, D1–D15).
`approved` needs `D = ∅`. Review (T8) waits for Tiger.

**Whole-codebase review (Tiger's order, 2026-11-29).** Tiger: "Review the whole codebase within the
current branch. I (owner) waived my right to add my opinion. Please do a whole review and fix by your
own." That is T8 for row 5 (its branch), scope widened to the whole codebase, with **t_skip** — his
review waived by his own word, an explicit override of the Tier-3 no-waiver rule. Track C ran over
every `.rs`/`.ts`/`.glsl` file on the branch; every finding was reproduced before it was written; the
settle applied 11 fixes (6 fail-loud defects, 5 craft) with their killing tests. Rows 0–4's code was in
scope and in the findings; whether this review is also **their** T8 is Tiger's call — their status stays
`implemented`. Artifacts: `.claude/reviews/whole-codebase-063e3a5-claude-20261129.md` (the report) and
`…-diff-plan-20261129.md` (the applied plan + the gate record). T9 still needs `D = ∅` (D1–D20) and
Tiger's word. **Pushed, then merged to `main` by fast-forward (`0a860de..c7d7b05`) and pushed, by
Tiger's order ("commit and push", then "rebase and merge to main without PR", 2026-11-29) — before
`approved`, with D1–D20 still owed. The merge changes no status** (the rows 1, 0 and 2 precedent).

**Merged (Tiger, 2026-11-29):** `rfc/lib-split-by-owner` is on `main`, by fast-forward
`0a860de..c7d7b05`, without a PR. The range holds row 5's five build phases, the whole-codebase review
(track C, `t_skip`) and its 11 fixes, the two parallel sessions' docs (the animation-language-gap
inventory; the lib-world-objects diff plan — nothing applied), and the lib-world-objects answer fold.
A merge changes no status: row 5 stays `in-review`, rows 0–4 stay `implemented`, and T8/T9 and the debt
`D` (D1–D20) are still owed. The review's fixes touch rows 0–4's code too; they were gated against the
whole tree (339/339 both flavors, goldens unblessed, clippy 0, bun 37, wasm 56, `.wasm` byte-identical)
and re-run green on `main` after the merge. The branch and its remote stay for history.

**Rows 3 and 4 are on `main`.** `main` = `origin/main` = `0a860de`, a docs-only commit on `878ceca`, and
`878ceca` holds both rows. Review ranges:
- row 3: `7952fa5..b37c438`. The range also holds `7a58dde` (the board entries) and `8b4e38c` (a repair of
  a test that was already red, outside the row's Writes).
- row 4: `b37c438..878ceca`. The range also holds `a7e1fd4` (a golden-bless test removed) and `878ceca`
  (a docs fix).

**Waiting for an answer:** row 8's purpose (Q26). Row 9 also waits for `ride-many-exports`, outside this
repository.

## 4. Collisions, drift and unowned work

**Collisions with interactive-resume's feature board: none.** The two repositories share no files
(decision 54). The history (LC1–LC3, waiver LW1) stays in interactive-resume's
`.claude/tasks/_library-extraction.md`.

**Drift, accepted with decision 54.** Engine and binding fixes that land in interactive-resume after
`663e262` are not in this copy. Known: `project-in-shader` (in progress); the in-review rows
`roadside-objects`, `adjustable-lanes`, `scenery-object-rotation`, `object-far-cull`; LC2's text port. A fix
that matters is ported here by its own row, or dropped.

**Order of Tiger, 2026-11-28 (row 2 before its prerequisites are `approved`).** The clearance rule
(`CLAUDE.md` §10) holds row 2 until rows 0 and 1 are `approved`. Tiger ordered rows 0 and 2 built after
reading that. So row 2 was built on rows 1 and 0 before their review. All three are now on `main` (§3).
**The risk that stays:** a review fix to row 0 or row 1 is a new commit on top of row 2, and must be checked
against row 2.

**Order of Tiger, 2026-11-28 (rows 3 and 4).** They are built on rows 0–2, which are not reviewed, and row 4
is built on row 3. A review fix to a lower row is a new commit under or on top of the later rows, and must
be checked against them.

**Decisions that wait for Tiger (from the build of rows 3 and 4):**
- Row 3: a track file cut between two sections loads with fewer layers (a section count would close it).
- Row 4: a missing field image can show at the first frame, not at `createScene` (a getter would close it).
- Row 4: Decision 2 says the last frame stays without `backdrop()`. With a default context it does not.

**`lib-split-by-owner` (proposed 2026-11-28, Tiger asked for it).** It moves code that rows 2, 3 and 4 wrote. It also writes files that rows 5, 9 and 10 write. Row 6 overlaps in `use` lines only. **Override of Tiger, 2026-11-28 (its OQ4 = b):** run it now, before rows 2, 3 and 4 are `approved`. The six answers are folded into the RFC. While it is in flight it holds every engine sector: rows 5, 6, 9 and 10 wait until it is `approved`. PR #1 must merge before its Phase 5 step 4. The six answers are not yet in `10-decisions.md` or on the Decision Queue.

**T3 + T4 by executive order, 2026-11-28.** Tiger's "TAKE OFF CLEARANCE … EVERY Phases CONTINUOUSLY
WITHOUT T5 gates interruption" (citing `CLAUDE.md:167`) is the R8 order on an `OQ = ∅` row: T3 `approve`
+ T4 `begin` compressed, with a standing T5 deferral over all five phases — the same shape as rows 3 and 4.
Each phase advances on its test gate alone; the AI still poses the ≤3-line question at the boundary and
books it into `D` (below). `test ✓` is never deferred. The build runs on branch `rfc/lib-split-by-owner`
off `main` `0a860de`; the row stops at `implemented` (T8 is Tiger's to ask for).

**T3 + T4 by executive order, 2026-11-29 (row 5, `lib-world-objects`).** Tiger's "TAKE OFF CLEARANCE
with an EXECUTIVE ORDER to start your works on `lib-world-objects.md` EVERY Phases CONTINUOUSLY
WITHOUT T5 gates interruption" is the R8 order on an `OQ = ∅` row: T3 `approve` + T4 `begin`
compressed, with a standing T5 deferral over all three phases — the same shape as rows 3, 4 and the
split. Each phase advances on its test gate alone; the AI still poses the ≤3-line question at the
boundary and books it into `D` (D21–D23, §5). `test ✓` is never deferred. The build runs on `main`
(the split merged here, §3); the row stops at `implemented` (T8 is Tiger's to ask for).

**Base repair (Tiger's pick, 2026-11-29, before row 6 begins).** World-objects phase 3 (`429a326`) moved
the label alpha into the ranges 6-tuple (`uniform3f` → `uniform4f`) but left the binding-side tests at
v1: `bun test` stood red at the base, 32/37 — three GL-spy goldens, the attribute-draw test, the text
store test; the stride-6 loop read the v1 5-float fixture, so the second label's `start` leaked in as
alpha 4 and the second draw vanished. Repaired test-only at `8261e00`: the fake engine's `TEXT_RANGES`
to the v2 6-tuple, the text test's uniform pin to `uniform4fCalls`, one `GL_GOLDEN_BLESS` (the golden's
diff is exactly the two uniform lines). 37/37 green; no engine file touched; outside every row's Writes
(precedent `8b4e38c`). **Row 6's base, recorded at `d9658e2`:** `cargo test` 349×2, clippy 0, test:wasm
56, `tsc` green, `.d.ts`/`.wasm` digests taken. The ship build (`bun run build`) is blocked on the
missing nightly toolchain; no gate of rows 6–13 needs it.

**T3 + T4 by executive order, 2026-11-29 (row 6, `lib-route-camera`).** Tiger's "TAKE OFF CLEARANCE
with an EXECUTIVE ORDER … EVERY Phases CONTINUOUSLY WITHOUT T5 gates interruption" is the R8 order on
an `OQ = ∅` row already `accepted`: T4 `begin`, standing T5 deferral over both phases — the same shape
as rows 3, 4, 5 and world-objects. Each phase advances on its test gate alone; the AI still poses the
≤3-line question at the boundary and books it into `D`. `test ✓` is never deferred. The row stops at
`implemented` (T8 is Tiger's to ask for).

**Work with no row yet:**
- `route_point(s)` (decision 51): an engine query that `resume-on-moveby` calls. It is engine code, so it
  belongs here.
- The library-side cleanup after the resume switches: the road-frame object and label paths, the springs,
  `expr.rs`'s evaluator and parser, `decode.rs`, ROUTE v1, `seek`, `update` and `time`. Until decision 54,
  `resume-on-moveby` Decision 7 deleted them.

## 5. Comprehension debt (D)

Questions that Tiger deferred. Each RFC holds the full text. `approved` needs this list empty.

| # | RFC | Phase | About |
|---|-----|-------|-------|
| D1 | lib-baseline-gate | 1 | which call arms a time animation, and with which clock |
| D2 | lib-baseline-gate | 2 | what the moved-object test's control protects against |
| D3 | moveby-bootstrap | 1 | what the type check needs before it can pass |
| D4 | moveby-bootstrap | 2 | for which horizon values the sky draw stops in the spy |
| D5 | lib-core-and-layers | 1 | why the pause check is in the façade, not in `Core` |
| D6 | lib-core-and-layers | 2 | where the field atlas check lives, and why |
| D7 | lib-core-and-layers | 3 | who decides a trigger slot after a paused seek |
| D8 | lib-core-and-layers | 4 | which of two faults is reported, and why |
| D9 | lib-tagged-track | 1 | what a v5 file cut at and just after a section end returns |
| D10 | lib-tagged-track | 2 | why the migrated track is 1 payload byte shorter and still equal |
| D11 | lib-tagged-track | 3 | which code one appended zero byte gives, and why |
| D12 | lib-layer-composer | 1 | which attribute arrays are still on during the sky draw, and who set them |
| D13 | lib-layer-composer | 2 | which code a list with two faults gets, and before or after the context |
| D14 | lib-layer-composer | 3 | which test sees a disable that comes before its draw |
| D15 | lib-layer-composer | 4 | when a missing field image shows, and with which code |
| D21 | lib-world-objects | 1 | why the per-corner near-clip cull stays in Rust and not in the vertex shader |
| D22 | lib-world-objects | 2 | which part of the card the pivot term `px·(N − X̂)` keeps in place, and when it vanishes |
| D23 | lib-world-objects | 3 | why `alpha` rides the per-label ranges tuple and not a 6th vertex float |
| D24 | lib-route-camera | 1 | at θ = 30° with `set_camera_offset(1.5, 2.0)`: which branch of `Camera::at` runs, and how far does the eye's z move |
| D25 | lib-route-camera | 2 | after the integrator removal: what two things does `engine.update(dt)` still do each frame |
| D16 | lib-split-by-owner | 1 | which `use` line died together with `MOCK_SEGMENTS`, and which wrong-way edge it closes |
| D17 | lib-split-by-owner | 2 | which item the contract split widens, and which two callers force it |
| D18 | lib-split-by-owner | 3 | which item the geometry split widens, and which two stores it sizes |
| D19 | lib-split-by-owner | 4 | why the owner codecs call the reader's methods, and where the impl must stay |
| D20 | lib-split-by-owner | 5 | which ROUTE codec stayed in the frame, and which cycle its placement avoids |

