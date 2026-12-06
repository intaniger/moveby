# Task: site-view-distance — the site teaches `viewDistance` in `road.json` and in `loadTrack`

<!--
  RFC LIFECYCLE — a guarded finite automaton M = (Q, Σ, δ, q₀, F). Formal model + binding rules
  in CLAUDE.md §4 (δ is partial: an undefined (state, event) pair is a REFUSAL).
  States (8):  proposed → answered → accepted → in-progress:N → verified:N → implemented → in-review → approved
-->

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the board). -->

<!-- Authorship register: ASD-STE100 for the plan prose (CLAUDE.md §5). Identifiers, paths and
     file:line citations stay exact. The site's own page copy follows the site's voice (§5.2). -->

## Status — latest (2026-12-07)

`implemented` on the branch, delivered as **PR #11** (`rfc/site-view-distance`), not merged. The
merge and T8 are Tiger's.

The gate this row waited on — view-distance `approved` + published — cleared when Tiger published
and the pin moved to `0.21.4-ywc` (`a720a37`). Two facts of the Context section are stale, both
corrected by probe before the build:

- The installed CLI **accepts** `"viewDistance": 250`. The `ROAD_SCHEMA` refusal of 2026-12-05 was
  probed against a pre-view-distance install. The `0.21.4-ywc` CLI builds the sample with the key.
- The installed `.d.ts` **has** `viewDistance` in `LoadInputs`. The ahead-of-pin comment above the
  `LoadInputs` sentence is deleted; the sentence itself stays (it shipped on `main` as `a6d0125`).

**Built here:** the sample key (appended last in `road.json`, so the landing page's pinned lines
[4,10] window holds), the Quick Start bullet, the `CORE_ERRORS` sentence, and
`tests/view-distance.test.mts`. The far edge was probed before the assertion was pinned: actual
`0.0010707260…`, expected `CAMERA_DEPTH / 250.25 = 0.0010707259…` (the f32 of the same number; the
200 m default sits 25 % away, so the test bites).

**Gate:** `bun run --cwd apps/site build` green; `test` **96 = 95 + 1, 89 pass / the 7 documented
base fails, fail set identical to the baseline**; `check-types` 0/0; `check` once —
`playground: ok`, `no WebGL: ok`, `consent: ok`.

**Comprehension question, asked on PR #11** (this row holds no standing T5 waiver), awaits Tiger:
which file does each page's `viewDistance` text come from at build time, and which of the two did
this PR change?

## Summary

`view-distance` makes the view distance a setting of the track and of the page. The site installs the
package from npm at one exact version, so it still documents a library that has no such setting. This
plan moves the site to the first published version with `view-distance`. In the same commit it corrects
two sentences of the API page. It adds the setting to the road-file page, to the Quick Start and to one
sample. It adds one test that reads the far edge from the built sample. The cost: that test sees the
value the installed engine holds. It cannot see how a page's value wins over a track's. The version pin
carries that part.

---

## Context

This section describes the base commit, `5c39ccf`.

**The site pins the package.** `apps/site/package.json:18` names `"@i7r.tech/moveby": "0.21.2-ywc"`.
The site installs the package from npm and never from the workspace (decisions 107, 112). So a change
in `packages/` reaches the site's samples only through a published version and a new pin.

**The order of the two plans.**

```
view-distance ──approved──► Tiger publishes the package ──► site-view-distance
 (engine, track file, page)        (version V)                 pin = V, two sentences, one sample, one test
```

**Two things are stale until this plan lands.**

1. **Two sentences of the API page.** `apps/site/src/lib/api.ts` holds one hand-written sentence for
   each export. Today they say:
   - `LoadInputs`: "The third argument of `loadTrack`: the asset records, and each `using` input that is
     not an asset."
   - `CORE_ERRORS`: "The codes of the route and of the track file."

   Version V gives `LoadInputs` a third member, `viewDistance`, and `CORE_ERRORS` a new code,
   `VIEW_DISTANCE`. `tests/api.test.mts` cannot see that a sentence became wrong. It compares names
   only (`apps/site/tests/api.test.mts:42-43`).
2. **The road-file page runs ahead of the package.** That page builds its table from the schema file of
   the workspace (`apps/site/src/routes/reference/road-file/+page.svelte:13-16`), and a site test checks
   that every key of the schema has one row (`apps/site/tests/reference.test.mts:66-79`). So the page
   shows the `viewDistance` row as soon as Phase 3 of `view-distance` is on `main`. The installed package
   then still refuses that property with `ROAD_SCHEMA`, because its `moveby build` is the old one. In
   that gap the site documents a key that its own samples cannot use.

**Where the site teaches `road.json`.** The Quick Start explains the file at
`apps/site/src/routes/quick-start/+page.svelte:164-210`, with the sample
`apps/site/samples/quick-start/road.json`. The sample has `version`, `route`, `lanes` and `fields`. The
road-file page shows the same sample (`+page.svelte:18`).

**A site test can read the engine.** `tests/showcase.test.mts:36-50` loads a built sample with the
installed `loadTrack` and reads `track.engine.value_view()`. `depth_bounds()` is readable the same way.

**No page states 160 m.** A search of `apps/site/src` and `apps/site/samples` for "160 m",
`VIEW_DISTANCE` and "view distance" on 2026-12-05 found nothing to remove.

---

## Decision

Bump the pin to the first published version with `view-distance`. In the same commit:

1. Correct the two sentences in `apps/site/src/lib/api.ts`.
2. State the setting on the road-file page and in the Quick Start: what `viewDistance` is, its three
   sources, and their order.
3. Give the Quick Start sample a view distance: `"viewDistance": 250`.
4. Add one test. It loads the built Quick Start sample with the installed `loadTrack` and reads
   `track.engine.depth_bounds()`. The far edge must be that of 250 m.

---

## Architecture

### Fork 1 — which sample carries the key

| Option | Cost | Verdict |
|--------|------|---------|
| **The Quick Start sample** | The Quick Start's demos draw to 250 m instead of 200 m. One file changes. | **chosen** |
| A new sample folder | One more built sample, one more link, one more page section. | lost |
| The reference table only | No file that a reader can copy shows the key. The new test has no sample to read. | lost |

### Fork 2 — what the new test asserts

| Option | What it sees | Verdict |
|--------|--------------|---------|
| **The far edge of the built sample's engine** | The track's own value, through the installed engine | **chosen** |
| A page value winning over the track's | The order rule | lost |

The second option loses because the site has no page for it. The package's own tests cover the order
(`view-distance.md`, Phase 4).

---

## Implementation Plan

K = 1.

### Phase 1 — the pin, the sentences, the sample, the test

0. **Record the base** before the first edit: the count of `bun run --cwd apps/site test`, with the
   tests that fail at the base.
1. **Red first.** Add `apps/site/tests/view-distance.test.mts`. It loads the built Quick Start sample
   with the installed `loadTrack`. It reads `track.engine.depth_bounds()[1]`. It expects `CAMERA_DEPTH /
   250.25`, with `CAMERA_DEPTH = 1 / 3.732051`. At the base it fails: the sample has no view distance.
2. `apps/site/samples/quick-start/road.json`: add `"viewDistance": 250`. With the pin at the base, the
   installed `moveby build` refuses it with `ROAD_SCHEMA`.
3. `apps/site/package.json:18`: the pin to version V. Run `bun install` in `apps/site`, so `bun.lock`
   follows.
4. `apps/site/src/lib/api.ts`: the two sentences. `LoadInputs` names `viewDistance`. `CORE_ERRORS` names
   the view distance.
5. `apps/site/src/routes/reference/road-file/+page.svelte:13-16`: one sentence. The table row is there
   already, from the schema. `apps/site/src/routes/quick-start/+page.svelte` (`:164-210`): one bullet
   on `viewDistance`.
6. **Test gate (objective).** All of these, in order:
   - `bun run --cwd apps/site build`: green. Every sample builds with the installed package.
   - `bun run --cwd apps/site test`: the count of the base plus one test, and no new failure.
   - `bun run --cwd apps/site check-types`: 0 errors.
   - `bun run --cwd apps/site check`: `playground: ok`. Run it once, at the end.
7. **Comprehension gate (subjective).** One question of three lines or fewer, for example: "Before
   this plan lands, the road-file page shows the `viewDistance` row. Which file does that row come
   from, and why does the installed package refuse the key until step 3?"

---

## Requirements

### Functional

- [ ] The sentence for `LoadInputs` names `viewDistance` (`tests/api.test.mts` stays green).
- [ ] The road-file page and the Quick Start state the three sources and their order.
- [ ] The built Quick Start sample gives its engine a far edge of 250.25 m
      (`tests/view-distance.test.mts`).
- [ ] `ERROR_MESSAGES` of the installed package has `VIEW_DISTANCE` (the same test).

### Non-functional

- [ ] No sample fails to build with the installed package.
- [ ] No new failure in `bun run --cwd apps/site test`.
- [ ] Nothing under `packages/` changes.

---

## Non-goals

- **A control in the playground.** The playground is a place to try layers. A view-distance control is
  a design of its own.
- **A page where the page's value wins over the track's** (Fork 2).
- **A deploy.** Shipping comes after `approved` (R6) and stays Tiger's call.
- **The gap between `main` and the pin.** This plan cannot close it. Tiger closes it when he publishes
  before the next deploy.

---

## Open Questions

*None.* The number of version V is Tiger's when he publishes.

---

## Constraints

- **The site installs the package from npm** (decisions 107, 112). Never link the workspace copy.
- **The sample and the pin land in one commit.** The site's tests build against the installed version.
  A sample that uses the new key fails to build with the old pin. The sample is step 2 and the pin is
  step 3. Run the gate only after both.
- **The version pin carries what the test cannot see** (`site-radians.md`, the same constraint).
- **Publish before the next deploy** (Context, the second stale thing).
- **Page copy follows the site's voice.** Plan prose follows ASD-STE100 (`CLAUDE.md` §5.2).
- **The site's Chrome check runs once, at the end** (memory `feedback_site_chrome_check_once_at_end`).

---

## References

| Topic | Source | Tier |
|-------|--------|------|
| The pin | `apps/site/package.json:18` | 3 |
| The two sentences, and the test that cannot see a wrong one | `apps/site/src/lib/api.ts`; `apps/site/tests/api.test.mts:42-43` | 3 |
| The road-file page reads the schema of the workspace | `apps/site/src/routes/reference/road-file/+page.svelte:13-18`; `apps/site/tests/reference.test.mts:66-79` | 3 |
| The Quick Start teaches `road.json` | `apps/site/src/routes/quick-start/+page.svelte:164-210`; `apps/site/samples/quick-start/road.json` | 3 |
| A site test reads the engine | `apps/site/tests/showcase.test.mts:36-50` | 3 |
| The plan this one follows | `.claude/tasks/view-distance.md`; `.claude/tasks/site-radians.md` | 3 |
| The decisions of the site's install | `~/works/interactive-resume/docs/engine-library/10-decisions.md`, decisions 107, 112 | 3 |
