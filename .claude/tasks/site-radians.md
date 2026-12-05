# Task: site-radians — the site teaches `yaw`, `pitch` and `roll` in radians

<!-- Scheduling state (status · priority · phase · deps · writes): the board,
     .claude/tasks/_library-extraction.md (CLAUDE.md §10). This repository has no _index.md. -->

<!-- Authorship register: ASD-STE100 for the plan prose (CLAUDE.md §5). Identifiers, paths and
     file:line citations stay exact. The site's own page copy follows the site's voice (§5.2). -->

## Status — latest (2026-12-05)

**`in-progress:1`.** T3 + T4 fired by Tiger's executive order + T5 WAIVER (R8; OQ = ∅). The order
overrides the plan's start precondition (angle-radians `approved` + its npm version) as a scheduling
park — the rows 9–13 precedent. It does not create the npm fact. **Phase-1 step 2 (the pin) is
blocked**: npm has no version with `angle-radians` (checked 2026-12-05; latest `0.21.2-ywc` reads
degrees). The publish is Tiger's act.

Work lives in the worktree `.claude/worktrees/site-radians`, branch `rfc/site-radians` off `5c39ccf`.
Steps 3–6 are done: the `when` sample writes `0..tau/4`, the `objects` comment says radians, the
language page names both units, and the new test reads `tree_1.yaw`. The four changes sit
**uncommitted**: the one-commit rule holds pin + samples + page + test together.

Measured. Base: `build` exits 0; `test` 87 pass / 7 fail (94 tests; the 7 fails are the base's own);
`check-types` 0 errors. On the edited tree: `build` exits 0 — the pinned compiler proves `tau`;
`test` 88 pass / 7 fail (95 tests; the added test is the +1); the named test
`language/when: tree_1 ends its turn at tau/4` passes alone; `check-types` 0 errors; the Chrome
`check` prints `playground: ok`, run once. D87 is booked on the board (renumbered from D81:
view-distance's concurrent session booked D81–D86 on its own board copy while this one flew).

One step completes the row after Tiger publishes: set the pin to the new version, run `bun install`
in `apps/site`, re-run the three gates, and commit once.

---

## Status — latest (2026-12-05)

**`in-progress:1`.** T3 + T4 fired by Tiger's executive order + T5 WAIVER (R8; OQ = ∅). The engine
half of the dependency has landed: Tiger resolved PR #8's conflicts (`ab25aac`) and squash-merged it
to `main` as `1e7e866` on 2026-12-05 — no T9, D79–D80 still owed. The npm fact is unchanged:
**Phase-1 step 2 (the pin) is blocked** — no published version carries `angle-radians` (checked
2026-12-05; latest `0.21.2-ywc` reads degrees). The publish is Tiger's act; the recommended version
is `0.22.0-ywc`.

Work lives in the worktree `.claude/worktrees/site-radians`, branch `rfc/site-radians`, rebased onto
`main` (`1e7e866`). Steps 3–6 are done: the `when` sample writes `0..tau/4`, the `objects` comment
says radians, the language page names both units, and the new test reads `tree_1.yaw`. The four
changes sit **uncommitted**: the one-commit rule holds pin + samples + page + test together.

Measured. Base: `build` exits 0; `test` 87 pass / 7 fail (94 tests; the 7 fails are the base's own);
`check-types` 0 errors. On the edited tree: `build` exits 0 — the pinned compiler proves `tau`;
`test` 88 pass / 7 fail (95 tests; the added test is the +1); the named test
`language/when: tree_1 ends its turn at tau/4` passes alone; `check-types` 0 errors; the Chrome
`check` prints `playground: ok`, run once. D87 is booked on the board.

One step completes the row after Tiger publishes: set the pin to the new version, run `bun install`
in `apps/site`, re-run the three gates, and commit once.

---

## Summary

`angle-radians` makes the engine read a scene's angles in radians. The site installs the package from
npm at one exact version, so the site still teaches degrees. This plan moves the site to the first
published version with `angle-radians`. In the same commit, it changes the one sample that turns an
object, a comment, and one sentence of the language page. It also adds a test that reads the sample's
angle from the engine. The cost: the new test reads the value that the scene writes. It cannot see
how the installed engine reads that value. The version pin carries that part.

---

## Context

This section describes the base commit, `5c39ccf`.

**The site pins the package.** `apps/site/package.json:18` names `"@i7r.tech/moveby": "0.21.2-ywc"`.
The site installs the package from npm and never from the workspace (decisions 107, 112). So a change
in `packages/` reaches the site only through a published version and a new pin.

**The order of the two plans.**

```
angle-radians ──approved──► Tiger publishes the package ──► site-radians
 (engine: radians)            (version V, radians)           pin = V, samples in radians, one test
```

Until `site-radians` lands, the site pins `0.21.2-ywc`. That version reads degrees, and the site
teaches degrees. So the site stays correct in the gap.

**Where the site writes or explains an angle of an object.**

| File | Line | Today |
|------|------|-------|
| `apps/site/samples/language/when/scene.moveby` | 15-16 | comment "turns 90° over 2 s"; `0..2 -> 0..90` |
| `apps/site/samples/language/objects/scene.moveby` | 10 | comment `// degrees; yaw is positive clockwise, like turn` |
| `apps/site/src/routes/language/+page.svelte` | 128 | "`yaw` is positive clockwise, as `turn` is in the road file." |

Every other site sample sets `yaw`, `pitch` and `roll` to 0. A search of `apps/site/samples` for these
three names finds no other non-zero value. A 0 is the same angle in both units.

**Why the site's tests do not see a wrong angle today.** `tests/samples.test.mts` builds each sample
and type-checks it. A sample with `0..90` builds with either version. The Chrome check
(`scripts/check.mts`) draws the pages and does not measure an angle.

**A site test can read the engine's values.** `tests/showcase.test.mts:37-50` loads a built sample with
the installed `loadTrack`, calls `track.draw`, and reads `track.engine.value_view()`.

---

## Decision

Bump the pin to the first published version with `angle-radians`. In the same commit, write the `when`
sample's turn as `0..tau/4`, correct the two comments, and name both units on the language page. Add
one site test. It draws the `when` sample past the end of its turn and reads `tree_1.yaw` from the
value block. The value must be `tau/4`.

---

## Architecture

### Fork 1 — how the sample writes a quarter turn

- **(a) `0..tau/4`. Chosen.** The language page lists `tau` as a constant. A reader sees a quarter of
  a full turn. Cost: a reader who thinks in degrees must know that `tau` is 360°. The page says so.
- **(b) `0..pi/2`.** The same value. Lost: one constant per idea is enough on this page, and `tau` is a
  full turn in one word.
- **(c) `0..1.5708`.** Lost: a bare number hides the intent.

### Fork 2 — what the new test asserts

- **(a) The value that the scene writes. Chosen.** After the turn ends, `tree_1.yaw` in the value
  block is `tau/4`. A sample left at `0..90` gives 90, and the test goes red. Cost: the test does not
  prove that the installed engine reads radians. The pin proves that, and `angle-radians` tests the
  engine.
- **(b) The drawn card.** Read the scenery buffer and check that the card faces +X. Lost: the `when`
  sample's tree stands at z = 30, and the turn starts at position > 40. So the camera has passed the
  tree when the turn ends, and the engine does not draw it. The test would need a new sample, and the
  page would then teach a scene that exists only for a test.

---

## Implementation Plan

One phase. It starts only when `angle-radians` is `approved` and Tiger has published its version.

### Phase 1 — pin, samples, page, test

1. **Record the base.** Run `bun run --cwd apps/site build`, then `bun run --cwd apps/site test`
   (write down the pass and fail counts; the last record is 87 pass, 7 fail), then
   `bun run --cwd apps/site check-types`.
2. **The pin** (`apps/site/package.json:18`): the published version with `angle-radians`. Run
   `bun install` in `apps/site`, which updates `apps/site/bun.lock`.
3. **The `when` sample** (`samples/language/when/scene.moveby:15-16`): `0..2 -> 0..tau/4`. The
   comment says "a quarter turn (tau/4) over 2 s".
4. **The `objects` sample** (`samples/language/objects/scene.moveby:10`): the comment says
   `// radians; yaw is positive clockwise, like turn`.
5. **The language page** (`src/routes/language/+page.svelte:128`): say that `yaw`, `pitch` and `roll`
   are radians, and that `tau` is one full turn. Keep "positive clockwise, as `turn` is in the road
   file", and say that `turn` is in degrees.
6. **The test** (`tests/samples.test.mts`): build the `when` sample. Load it as
   `showcase.test.mts:37-38` does. Draw `{ position: 45, time: 1 }`, then
   `{ position: 45, time: 4 }`: the turn started at time 1 and lasts 2 s, so at time 4 it holds its
   end (`interpolate` "holds at each end", `~/works/ride/src/moveby-lang.langium:150`). Read `tree_1.yaw` from `value_view()` and expect it to be close to `Math.PI / 2`.
7. **Test gate (objective):**
    - `bun run --cwd apps/site build` exits 0.
    - `bun run --cwd apps/site test` passes the new test, named "language/when: tree_1 ends its turn
      at tau/4". The other results equal the base.
    - `bun run --cwd apps/site check-types` has the base error count.
    - Once, at the end: `bun run --cwd apps/site check` prints `playground: ok`. This is the slow
      Chrome check (`feedback_site_chrome_check_once_at_end.md`).
8. **Comprehension gate (subjective):** the agent asks one unpredictable question of three lines or
   fewer. Example of the kind: "Keep `0..90` in the `when` sample but bump the pin. Where does the
   tree end, in degrees, and which test goes red?"

---

## Requirements

### Functional

- [ ] The site pins the first published version with `angle-radians`.
- [ ] The `when` sample turns its tree by `tau/4`.
- [ ] The language page names the unit of `yaw`, `pitch` and `roll` (radians) and of `turn` (degrees).
- [ ] A site test reads `tree_1.yaw = tau/4` at the end of the `when` sample's turn.

### Non-functional

- [ ] The pin, the samples, the page and the test land in one commit. A commit with only one of them
      makes the site teach one unit and run the other.
- [ ] No file outside `apps/site/` changes.

---

## Non-goals

- **`turn` stays in degrees** (`angle-radians`, Non-goals). The quick start page keeps "`turn` by an
  angle in degrees" (`src/routes/quick-start/+page.svelte:184-194`).
- **`src/lib/curves.ts` and `samples/showcase/curves/*.moveby`** keep `rollDeg` and their degrees. They
  feed a chart of the compiler's values (`scripts/curves.mts`). The engine never reads them.
- **The landing page's "metres and degrees"** (`src/lib/landing.ts:22`) describes the road file. It
  stays true.
- **No test for every sample's angles.** Every other sample writes 0. A rule over all samples has no
  second case today.

---

## Open Questions

*None.*

---

## Constraints

- **Start after `angle-radians` is `approved` and its version is on npm** (`CLAUDE.md` §4.3, R6;
  decisions 107, 112). The site reads only the published package.
- **Write only `apps/site/`** (`CLAUDE.md` §10, the `site` surface).
- **A test asserts the rule.** The test expects the sample's own end value, `tau/4`. It does not
  expect a number that another range sets (`feedback_test_derives_from_constants.md`).
- **The Chrome check runs once, at the end.** Check `pgrep -f 'scripts/check\.mts'` first. Port 9334
  allows one check at a time (`feedback_site_chrome_check_once_at_end.md`).

---

## References

| Topic | Tier | Source |
|-------|------|--------|
| The engine reads the scene's angles in radians | 3 | `.claude/tasks/angle-radians.md` |
| The site installs the package from npm at one exact version | 3 | decisions 107, 112; `apps/site/package.json:18` |
| `tau` is a constant of the language | 3 | `~/works/ride/guide/language-tour.md:22` @ `d694e20` |
| `interpolate` bounds are expressions | 3 | `~/works/ride/src/moveby-lang.langium:156-159` @ `d694e20` |
| A site test reads the engine's value block | 3 | `apps/site/tests/showcase.test.mts:37-50` |
| The last site base: 87 pass, 7 fail | 3 | `session_log_20261203_docs_integrator_gaps_built.md` (memory) |
