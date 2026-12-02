# Task: showcase-page — a motion showcase page for the site

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board), row 17. -->

## Status — latest (2026-12-02)

`implemented`: all 3 phases pass the test gate. Tiger's standing order deferred every comprehension
question. Three are owed: D52 (Phase 1), D53 (Phase 2), D54 (Phase 3). T9 needs D = ∅, so the plan cannot
reach `approved` until Tiger answers them. T8 is Tiger's to ask for. Nothing is committed.

**Row 18 (`landing-page`) changed what `/` shows (2026-12-02).** `/` is a landing page now. Three cards (`log_1`,
`chaos`, `tiger_teaching`) are rows there, each with a variant and a canvas under `samples/showcase/<id>/`. The
other five cards and the scrubbing prose are on `/showcase/`. The three excerpts and their tests are unchanged.
OQ6 is wider: the three variants import both libraries, so the compiled libraries are also in three published
`scene.wasm` files.

**The tree breaks a Constraint as written.** The Constraint "Public code is limited to excerpts" says that
`lib/*.moveby` stays private. The tree ships both libraries whole in the site's JavaScript bundle (OQ6). No
commit and no deploy happen before Tiger answers OQ6. OQ7 is also open: it concerns one card, not a Constraint.

**Green (2026-12-02):**
- `bun run --cwd apps/site build`.
- `bun run --cwd apps/site test`: 44 pass (23 base, 5 Phase 1, 16 Phase 3).
- `bun run --cwd apps/site check-types`: 0 errors, 0 warnings.
- `bun run --cwd apps/site check`: `showcase: ok`, `playground: ok`, `no WebGL: ok`.
- Root `bun test`: 199 pass, as at the base.
- `packages/moveby/dist/index.d.ts` hash is `852036ed…`, as at the base.
- Nothing under `packages/wasm-engine`, `packages/engine-binding` or `packages/moveby` changed, so the 786
  Rust tests hold by construction. `packages/moveby-build/src/cli.ts` was modified before this plan
  started, by other work.

**What shipped (all uncommitted on `rfc/docs-site`):**
- Phase 1: `samples/showcase/launch-night/`, built by `moveby build`, with `tests/showcase.test.mts`.
- Phase 2: the home page (`src/routes/+page.svelte`) runs `<Playground variant="launch-night" compact />`.
  The page text states the `delta` limit next to the scrubbing claim.
- Phase 3: eight cards on the same page (`#curves`), from `samples/showcase/curves/`, `scripts/curves.mts`,
  `src/lib/curves.ts`, `src/lib/CurvePlot.svelte` and `src/lib/Curves.svelte`. `build-samples.mts` writes
  `src/lib/generated/curves.json`. Git ignores that file.

**Where the build differs from the plan:**
- The page is the home page, not `/showcase` (Tiger's render order). `nav.ts` and `links.test.mts` are
  untouched, so row 16's gate does not run again.
- The library's `checkScene` (run by `moveby build` and `loadTrack`) refuses the production dialect
  `cell(29) { s, lateral, elevationM, scale }` with `SCENE_KIND` (`scene-module.ts`, `readRows`). The
  language itself compiles it. Launch Night is therefore written in `image(<asset>) { x, y, z, yaw, pitch,
  roll, scale, origin_x, origin_y }`: `lateral` is `x`, `elevationM` is `y`, `s` is `z`. The formulas did
  not change. Launch Night is new code, not production code.
- The eight excerpts keep the production dialect and the production text (OQ5 = b). The sampler compiles
  them with the compiler that the package bundles, and draws them with the language's own `loadWasm`. They
  cannot build with `moveby build`, so they sit beside the built samples and are not named `scene.moveby`.
- `lib/fn.moveby` and `lib/engine.moveby` are copied whole (OQ6).
- `road.json` declares two dashed lanes and a grass field, and `scene.moveby` holds a `text("LAUNCH NIGHT")`
  sign. The variant check draws all six layers, and the library answers `LAYER_MISSING` when a listed layer
  holds no declared content.
- `scripts/check.mts` reads a 41 × 23 pixel grid and pauses the variant's clock before it reads. The road
  is straight, so only the parcel, its shadow and the comet move. A 25-point grid missed them.
- The card for `log_1` cites line 591 of `18.architecture.moveby`. That is the `motion_projectile` line.
  The `object log_1` line is 584.

**What a test found.** The seam test of `tiger_teaching` found a false sentence in a card. The prose said
that the two closed forms give the same height at the seam. At `T = 4.6408941376` the hop ends at 6.999 m
(`sqrt(2 · 9.8 · 30) · T − 4.9 · T²`), and `jump_game_right` starts at 6. That is a 1 m jump in
`6.TA-duty.taDuty.moveby`, in Tiger's production scene. The prose now says that the plot has a step. Whether
the step is intended is Tiger's to say (OQ7). Two more sentences changed for the same
reason: a test must back each claim. `log_1` said "hits it while moving"; it now says "goes through it",
and a test changes the constant to show both outcomes. `chaos` said "on every machine"; it now says "on
every reload and at every frame rate", because a test can show those two and cannot show the first.

**Self-review (2026-12-02, `CODE_REVIEW.md` Part III, on `curves.mts`, `curves.ts`, `CurvePlot.svelte`,
`Curves.svelte` and the tests).** The code is site code. It has no engine geometry and no untrusted input, so the
review is the triage, not the full playbook. Found and changed:
- `loadExcerpt` resolved imports with `new URL(importer).pathname`, which keeps percent-encoding. A path with a
  space would break it. It now uses `fileURLToPath`.
- Two typed numbers had no test behind them: "about a dozen" keys on the tiger card, and "the four phases" on the
  rust card. Both are reworded. The words "Eight" (the heading) and "Twelve" (a title) are now pinned by tests,
  and the digit guard covers `title`, `prose` and `without`. The guard does not catch a number spelled as a word.
- A mark label clipped at the right edge of the `minutes_hand` plot. `CurvePlot.svelte` now puts the label on the
  left of a mark that has less than `LABEL_ROOM` (90 px) to its right.
- Found, not changed: the keyed `{#each marks}` in `CurvePlot.svelte` throws `each_key_duplicate` when two marks
  fall on one point. No card has two marks, so no card triggers it.

**Mutation checks (2026-12-02).** One number changed in each excerpt: `light` (the second arc's start),
`parcel_1` (the peak call), `minutes_hand` (the end angle), `crossing` (the men's duration), `rust_lang`
(the orbit radius), `tiger_teaching` (the bounce base) and `log_1` (the spring constant). Each change turned
the named test red, and the stale-file test red. The files were restored byte for byte.

The prototype (private artifact https://claude.ai/artifact/6qumVdzsDz26p17eYPqgu3) and its inputs in
`.claude/research/showcase-page-20261202/` stay as research. The prototype is not a build. It draws
with a 2D canvas.

Row 16 is committed (`2f04982` on `rfc/docs-site`, pushed to `origin/rfc/docs-site`). Row 16 stays
`implemented`. Its T8 review is open.

**Kept out of any commit of this plan:** `apps/site/src/routes/quick-start/+page.svelte` and
`packages/moveby-build/src/cli.ts`. Both were modified before this plan started, by other work.

## Summary

The library's strongest feature is moveby-lang: one expression per motion. The site has no page that shows it.
This plan adds two things to the home page. One is a new scene (Launch Night) that runs on the real engine. The other
is eight cards that plot curves from the production ride, sampled from the compiled modules at build time. The accepted cost: the
page needs scene code copied from a private repository, and the site's `site` surface is shared with a plan that is
not yet approved.

## Context

`apps/site` has 9 pages and 11 sample folders (`apps/site/samples/`). Each sample folder builds with
`moveby build`. The playground draws one prebuilt variant with `createScene` (`apps/site/src/lib/Playground.svelte:86`).
The language page has three samples, among them `samples/language/when`. No page shows what the language is best at:
gravity, springs, spirals, bounces, seeded chaos and a firework armed by the road.

The production ride is 19 scene files in `~/works/ride/experiments/beats-corpus/scenes/`. Tiger wrote them.
Their shared formulas are in `lib/fn.moveby` and `lib/engine.moveby`.

```
 scene files ──moveby build──► scene.wasm + track.bin
 (.moveby)                       │                 │
                                 │                 └─► createScene ─► canvas        (the live scene)
                                 └─► Node sampler at build time ─► curves.json ─► SVG plots   (the 8 curves)
```

**Measured 2026-12-02** (probe scripts in the research folder, moveby-lang at `~/works/ride`):

| Claim | Result |
|-------|--------|
| Interpreter and wasm, 28 files, 2 101 frames each | 0 of 18 930 010 values differ |
| Launch Night bounce peaks, closed form 14 · 0.62^(2n) | 5.382, 2.069, 0.795, 0.306, 0.118 |
| `parcel_1` peak, `calc_projectile_v_to_peak_at(20)` from 12 m | 32.000 m |
| `ride.moveby` plus one `move` line | 305 objects, 803 210 B wasm, `toWasm` accepts |
| Scrub back after 3 000 frames, position-driven outputs | equal to a fresh instance |
| A `WHEN … delta time` block after history | not equal to a fresh instance. This is by design |

**Settled in Phase 1** (`bun` script against the installed package: `loadTrack`, then `Track.draw`, with the real engine):

| Question | Answer |
|----------|--------|
| Does `scene.draw` accept `time` beside `position`? | Yes. `Track.draw` reads every input that the module declares, by name. A missing one is `SCENE_DYNAMIC`. `LayeredScene.draw` passes `dynamic` to `Track.draw` unchanged (`packages/engine-binding/src/scene.ts`, `draw`). |
| What does a backward drag do to a `delta` clock? | The module owns the clock. When `position` leaves the `WHEN` condition, the block turns off and its snapshot goes. The next return starts `delta time` at 0 on the frame of the return. The engine's `seek` does not touch it. Only `scene.reset()` drops snapshots by hand. |
| Is a position-driven output the same after any history? | Yes. `parcel`, `parcel_shadow` and `comet` after 3 000 frames equal a fresh instance at the same inputs. |

The limit to show on the page: `delta time` counts from the frame where the reader lands in the block, not from the
road position where the block begins. The test drags from 100 to 160 (the block begins at 150). The clock is 0 at 160.

The check of these facts through a real canvas (`createScene` itself) is the Chrome check of Phase 2. The Node probe
does not draw.

## Decision

Build the showcase in three phases, on the home page. Phase 1 adds Launch Night as a built sample with numeric tests.
Phase 2 puts the live scene on the real engine under the intro copy. Phase 3 adds eight cards below it. Each card plots
a curve that the build samples from the compiled excerpt, with the package's bundled compiler and without `checkScene`.
The page draws with the package only. It never reads a copy of a number that a module can give.

## Architecture

**Live scene (OQ1 = a, Tiger 2026-12-02): the real engine.**
- **Chosen.** Launch Night gets a road file and an atlas, builds with `moveby build`, and `createScene` draws it.
  The page shows the real renderer. Cost: the scene must use the site's own sprite cells, not the résumé's cell
  numbers. This is more work than the prototype.
- Rejected: the prototype's 2D canvas. It is a second drawing path. It breaks the constraint "the site draws with
  the package only" of row 16. It would show a sketch, not the library.

**The eight curves (OQ2 = excerpts, Tiger 2026-12-02).** Tiger's first answer named whole scenes. Tiger's answer to
OQ3 limits public code to excerpts. The later pick, excerpts, settles the conflict in favour of OQ3.
- **Chosen: excerpts.** Copy the formulas and one object per curve into `samples/showcase/curves/`, compile each one
  with the package's bundled compiler, and sample at build time. Cost: a plot shows one object, not the whole ride.
- Rejected: whole scenes. It makes most of the résumé ride's code public. OQ3 forbids that.
- Rejected: commit `curves.json`, as the prototype did. A sampled copy is a second home for each number. It goes
  stale when a scene changes. Nothing tests it against the module.
- Rejected: write new small curves in the style of the corpus. It loses the claim "used in production", which is the
  point of the page.

**The dialect (OQ5 = b, Tiger 2026-12-02).** The library refuses the production dialect (`SCENE_KIND`).
- **Chosen: keep the production text, and sample it with the package's bundled compiler** (`compileSource`, `toWasm`,
  `loadWasm`, from `node_modules/@i7r.tech/moveby/bin/index.js`). Costs: that file is not in the package's `exports` map,
  so the path holds only for the exact version that the site pins (decision 107), and a test reads the file and the three
  functions. The excerpts cannot build with `moveby build` or draw with `loadTrack`, so they are plots, not scenes.
- Rejected: convert each excerpt to `image(<asset>)`. It turns "used in production" into "adapted from production".

**Page location (Tiger's render order, 2026-12-02): the home page.**
- **Chosen.** The scene sits under the intro copy, and the eight cards sit below it (`#curves`). Cost: the home page is
  longer, and its `site` write-set grows.
- Rejected: a route `/showcase` with an entry in `nav.ts`. It needs a `links.test.mts` change, which runs row 16's gate
  again.

## Implementation Plan

Record the base first, before the first edit: 786 Rust tests, 199 bun tests in 18 files, 23 site tests,
`packages/moveby/dist/index.d.ts` hash `852036ed…` (board row 16).

### Phase 1 — Launch Night as a built sample

`apps/site/samples/showcase/launch-night/` holds the scene in the site's object dialect, a road file (one straight
segment of 300 m, with a dashed lane and a grass field), an atlas file (sprites, fields and the font) and `variant.json`
(the five assets, cells 3 to 7, and the inputs). The tests build it
with `moveby build`, load it with `loadTrack` and read the engine's value block. They also pin the two probe results
above.

- **Test gate:** `bun run --cwd apps/site test`. File `apps/site/tests/showcase.test.mts`. Test names:
  `launch-night builds with moveby build`, `launch-night bounce peaks equal 14 * 0.62^(2n)`,
  `launch-night firework shell peaks at its height`. Two more pin the probe results. The base 23 tests stay green.
  **Result: 28 pass, 0 fail.** A mutation of each number (the restitution, a firework height, the order of two `move`
  lines) turned the named tests red.
- **Comprehension gate:** deferred by Tiger's order. Booked as D52 on the board.

### Phase 2 — the page and the live scene

Tiger's render order (2026-12-02) reshaped this phase: the live scene runs on the **home page**
(`apps/site/src/routes/+page.svelte`), as `<Playground variant="launch-night" compact />` under the
intro copy. The variant check of `scripts/check.mts` draws launch-night like any variant, and a
home-page step draws it at 90 / 130 / 170 m. The page text states the `delta` limit next to the scrubbing
claim.

- **Test gate:** `bun run --cwd apps/site check` prints `showcase: ok`. **Result: green, 2026-12-02.**
  `bun run --cwd apps/site test` stays green. **Result: 28 pass, 0 fail.**
- **Comprehension gate:** deferred by Tiger's order. Booked as D53 on the board: "The reader drags the slider from
  120 to 30. Which outputs return to their old values, which do not, and which line of the scene
  decides that?"

### Phase 3 — the eight curves

Copy the excerpts of the production scenes (OQ2 = excerpts) to `samples/showcase/curves/`. A build-time script
compiles each one with the package's bundled compiler (OQ5 = b), sweeps one input, and writes
`src/lib/generated/curves.json`. The page draws SVG plots from that file. Each card shows the lines of the excerpt
and the source `file:line`. The prose of a card holds no digit, and a test checks that.

- **Test gate:** `bun run --cwd apps/site test`. File `apps/site/tests/showcase.test.mts`. Test names:
  `showcase > curves: parcel_1 peaks at 32`, `showcase > curves: log_1 lands at 0 within 0.01 m`,
  `showcase > curves: every card names a file that exists` (the names as `bun test` prints them). Thirteen more pin each card's claim to a number that the
  test derives from the excerpt's own constants, and pin `curves.json` to the sampler's output.
  **Result: 44 pass, 0 fail.** The mutation checks are in Status.
- **Comprehension gate:** deferred by Tiger's order. Booked as D54 on the board: "`log_1` uses
  `motion_projectile(10, 0, spring(1.4285714286, 4, t))`. Why does it land with no speed, and what number
  would break that?"

## Requirements

### Functional

- [x] The home page shows Launch Night on the real engine, with a slider and play and pause. (Tiger's render order, 2026-12-02.)
- [x] The page shows the eight curves. Each card has its source `file:line`.
- [x] The page states the `delta` limit next to the claim about scrubbing.
- [x] Every number on the page comes from a built module or a test, not from a typed copy. Plot values: `curves.json` equals the sampler (test). Card text: no digit in `title`, `prose` or `without` (test). The words "Eight" and "Twelve": pinned by tests. The home page's "0" (the `delta` clock): pinned by the Phase 1 drag test.

### Non-functional

- [x] The page draws with the package only.
- [x] The site build stays static. No compile runs in a page.
- [x] The base counts hold: 786 Rust (by construction), 199 bun, 23 site tests (inside the 44), the `index.d.ts` hash.
- [x] The page has no horizontal scroll at 500 px.

## Non-goals

- No change to the engine, the binding, `moveby-build` or the package. `checkScene` keeps refusing the production dialect.
- No `/showcase` route and no change to `nav.ts`.
- No change to `~/works/ride`. The scenes are read and copied only.
- No deploy before `approved` (R6).
- No browser compile of moveby-lang (decision 105).
- No claim about Safari. The stack-depth check ran in Node only.

## Open Questions

**OQ6 — May the two production libraries ship whole in the page? (Tiger owes this before any commit.)**
Phase 3 copied `lib/fn.moveby` (39 lines, 8 functions) and `lib/engine.moveby` (49 lines, 12 functions) whole
and unchanged. The excerpts import from them, and the compiler resolves those imports. The eight excerpts reach
all 20 functions: they import 16, and 4 more are called inside the libraries. There is nothing to trim. The sample
loader (`src/lib/samples.ts`, a glob over `samples/**/*.moveby`) puts every `.moveby` file into the site's
JavaScript, so a deployed site would show both libraries. The Constraint (OQ3) says that `lib/*.moveby` stays
private. The tree breaks it today.
- **(a) Allow the two libraries, whole and public. This amends OQ3.** Cost: all 20 functions of the production
  formula library are public, 88 lines. The cards show only a part of them.
- **(b) Keep the libraries out of the page bundle.** One exclusion in `src/lib/samples.ts`. The build still reads
  them. Cost: the repository holds the full text. `origin` (`intaniger/moveby`) is private today, so the text is
  not public today. It becomes public if the repository does.

**OQ7 — Does the `tiger_teaching` card keep showing a step? (Tiger owes this before any commit.)**
The production text has a 1 m jump at the seam of the hop and the bounce (see Status). The card now says so.
- **(a) Keep the card as it is.** It shows the production text and tells the truth about it. Cost: a public card
  points at what may be a defect in Tiger's scene.
- **(b) Fix the seam in `~/works/ride`, then sample again.** Tiger does this. This plan forbids writing there.
  Cost: the card then differs from the ride that exists today, until the ride changes too.
- **(c) Replace the card with another curve.** Cost: the page loses its one bounce-envelope example.

Answered, 2026-12-02, and folded in:
- OQ1 = a. The live scene uses the real engine (Architecture).
- OQ2 = excerpts. The curves use excerpts of the production scenes (Architecture).
- OQ3 = excerpts only. Public code is limited to excerpts (Constraints).
- OQ4 = override. Row 17 is cleared to start, overriding the clearance rule. The board records the override.
- OQ5 = b. The excerpts keep the production text, and the package's bundled compiler samples them (Architecture).

## Constraints

- **Public code is limited to excerpts.** Tiger's answer to OQ3, 2026-12-02: "yes for excerpts only". The scene files
  and `lib/*.moveby` of the résumé ride stay private, except for the excerpts that Tiger's OQ2 pick names.
- **Clearance override for row 17.** Tiger's answer to OQ4, 2026-12-02: override. Row 16 stays `implemented` and holds
  `site`. This override is the only exception to the clearance rule for row 17. A change to `nav.ts` or
  `links.test.mts` means row 16's gate must run again.
- **The live scene uses the real engine.** Tiger's answer to OQ1, 2026-12-02: (a).
- **The site draws with the package only** (`CLAUDE.md` §10, commitment 1; `docs-site.md` Constraints).
- **The site uses the published package** (decision 107). A workspace link is a defect.
- **No work in `~/works/ride`; no moveby remote change without a yes** (`feedback_extraction_has_own_board.md`).
- **Samples are tested** (`docs-site.md` Constraints).
- **One home per fact** (`CLAUDE.md` §7.3).
- **The excerpts keep the production text** (Tiger's answer to OQ5, 2026-12-02: (b)). The sampler uses the compiler that the
  package bundles, at `node_modules/@i7r.tech/moveby/bin/index.js`. A test checks that the file and its three functions exist.
- **Never self-fire T3 or T4** (`CLAUDE.md` §2). R8 needed OQ = ∅ and a direct order to build. Tiger gave that order on
  2026-12-02, first for Phase 1, then for every phase. T8 and T9 stay Tiger's.
- **The clearance rule** (`CLAUDE.md` §10): a plan that writes `site` is parked while row 16 is in flight. Overridden for
  this row by Tiger (OQ4, 2026-12-02), and recorded on the board.

## References

| Topic | Tier | File / URL |
|-------|------|-----------|
| The prototype | 3 | https://claude.ai/artifact/6qumVdzsDz26p17eYPqgu3; `.claude/research/showcase-page-20261202/` |
| The production scenes | 3 | `~/works/ride/experiments/beats-corpus/scenes/` (read 2026-12-02) |
| `log_1`, `swerve_at_random`, `jump_game_right`, `rust_lang`, `light`, `parcel_1`, `minutes_hand`, `WHEN` block | 3 | `18.architecture.moveby:591`, `12.chaos.moveby:296`, `6.TA-duty.taDuty.moveby:228`, `10.languages-selection.moveby:121` and `:221`, `2.academy-objectives.moveby:107`, `19.impact.moveby:59`, `3.beat-iii.moveby:115` |
| Language rules: `delta`, `WHEN`, `move`, `interpolate` | 3 | `~/works/ride/docs/02-language.md` §02, §04 |
| The wasm host contract | 3 | `~/works/ride/guide/loading-the-module.md` |
| The playground's draw path | 3 | `apps/site/src/lib/Playground.svelte:86` |
| The library's refusal of the production dialect | 3 | `packages/engine-binding/src/scene-module.ts`, `readRows` (`SCENE_KIND`) |
| The bundled compiler: `compileSource`, `toWasm`, `loadWasm` | 3 | `apps/site/node_modules/@i7r.tech/moveby/bin/index.js`; used in `apps/site/scripts/curves.mts` |
| The Phase 3 tests | 3 | `apps/site/tests/showcase.test.mts` (describe `showcase`, tests `curves: …`) |
| The site's plan and clearance | 3 | `.claude/tasks/docs-site.md`; board row 16 |
| Row 16's commit | 3 | `2f04982` on `rfc/docs-site`, pushed to `origin/rfc/docs-site` (2026-12-02) |
