# Task: benchmark-page — a `/benchmark/` page for the people who decide

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board), row 19. -->

## Status — latest (2026-12-02)

`implemented`, with no open question (OQ = ∅). Tiger answered OQ1–OQ4 on 2026-12-02 (a, b, b, a). With the first message
(a direct order to build), that fired T3 and T4 in one event, with a standing T5 deferral (R8, `CLAUDE.md` §4.3). Tiger
then gave a second executive order: "Skip the test gate. Run it once when you have done an implementation." So each
phase ran the build, the site tests and `check-types`, and the Chrome `check` ran once, at the end. The two
comprehension questions are D60 and D61 on the board. Nobody has answered them. T8 waits for Tiger. The work is
committed on `rfc/docs-site` (2026-12-02), without the home fact's link, which sits in Tiger's staged edit of
`apps/site/src/routes/+page.svelte`.

**Measured result.** `bun run --cwd apps/site test`: 84 tests, 79 pass, 5 fail. The 5 failures are the base failures
below, unchanged. The 5 tests of `tests/benchmark.test.mts` pass, and 2 mutations turn them red (two table columns
swapped; the home link pointed back to `/quick-start/`). `check-types`: 0 errors, 0 warnings. The one Chrome `check`
printed `showcase: ok`, `playground: ok`, `no WebGL: ok` and the other session's `analytics: 0 requests ok`.
`benchmark.json` is 2.9 kB.

**Where the build differs from the plan.**

- **No per-bar tooltip.** A concurrent session moved every page title into the layout, and its `tests/meta.test.mts`
  allows one `<title>` per page. An SVG `<title>` per bar counts as a second one. The bars have no tooltip. The
  figure's `aria-label` and the tables give the numbers.
- **The bar, after Tiger's review.** The chunks go from smallest to biggest: moveby, Chrome, free. Free is a segment
  of its own. The colours are the dataviz reference pair (blue, orange) and a neutral. The site's green read as gray
  beside the old gray chunk. A test checks the legend's order and values.
- **Times in microseconds, after Tiger's review.** The page and the histograms print each time as whole µs, with
  thousands separators (`us()` in `benchmark.ts`). Example: 0.815 ms prints as 815 µs. The snapshot stays in ms. It
  holds three decimals of a millisecond, so the rounding to 1 µs drops nothing. The home page's fact stays in ms.
  After this change, one Chrome `check` (58 s) printed `showcase: ok`, `playground: ok` and `no WebGL: ok`.
- **A harness defect, found by the snapshot.** `sanity()` read the canvas size before its first draw (300 × 150). A
  probe after the fix reads 1280 × 720 in all six scenes, so the timings stand. The research README records it.
- **Concurrent work in `apps/site`.** Another session added `meta.ts` (with a `/benchmark/` entry and a card), a
  Privacy page in `nav.ts`, and removed this page's `<svelte:head>`. This plan keeps those changes.

**Base, recorded before the first edit.** `bun run --cwd apps/site test`: 64 tests, 59 pass, 5 fail. The 5 failures
come from edits that were staged before this plan (the showcase samples, `variants.ts`, and the first home fact):
`launch-night builds with moveby build`, `launch-night: a drag out of a delta block and back restarts the block's clock
at 0`, `the facts row holds three facts`, `each curve row names the variant of its canvas`, `the formulas of a variant
equal the formulas of its production excerpt`. This plan does not touch them. `bun run --cwd apps/site check` prints
`showcase: ok`, `playground: ok` and `no WebGL: ok`. `packages/moveby/dist/index.d.ts` hashes to `852036ed…`.

## Summary

The home page states a frame-time fact ("< 1.5 ms per frame", p99 1.38 ms), but no page shows where the number
comes from. This plan adds a `/benchmark/` route to `apps/site`. The page gives the frame-time verdict first, then the
measured distributions, the method and the limits. It writes for a technical lead or an engineering manager, who must
decide whether the library fits a frame budget. The page reads one small snapshot file of the 2026-12-02 bench run. The
fact on the home page links to the new page. The cost: the numbers are a snapshot of one machine and one package
version, and nothing re-measures them when the package changes.

## Context

### What exists today

```
.claude/research/frame-bench-20261202/          (research, not part of the site)
  bench.mts, bench.js, bench.html   the harness: Chrome over DevTools, the npm build of the package
  analyze.mts                       statistics → summary.json, tables.md, report.html
  README.md                         method, results, limits (STE)
  results/run-20261202/
    raw.json      12 MB   every frame: 6 scenes × 4 passes × 5 launches × 3,000 frames
    trace.json   0.7 MB   busy time per frame of the renderer and of Chrome's GPU process
    summary.json   38 kB  the statistics

apps/site/src/routes/+page.svelte:72-81         the fact "< 1.5 ms per frame" (Tiger's text), and its
                                                link "Install it →" to /quick-start/ (line 80)
```

The bench measured `@i7r.tech/moveby` 0.0.21-ywc, the version that `apps/site` installs. That is the
README's Tier-3 source for every number in this plan.

### Why it is not enough

1. The home fact has no source on the site. A reader who doubts "1.38 ms" has nothing to open.
2. The research README answers an engineer who will run the bench again. A decision-maker needs other things first:
   the verdict, the headroom that the library leaves for the application, and the limits of the claim.
3. The home fact says "an 8.30 ms deadline". The bench's budget is 1000 / 120 Hz = 8.33 ms (`summary.json`
   `budgetMs` 8.333…). The two texts do not agree.

## Decision

Add the route `/benchmark/`. A new file `apps/site/src/lib/benchmark.json` holds a snapshot of the run: the statistics
and the histogram bins, no raw frames. The page renders every number from that file. The fact on the home page links to
`/benchmark/`, and the side navigation lists the page under "More". The fact's "8.30 ms" becomes "8.33 ms", and a test
checks the fact's numbers against the snapshot. The harness stays in `.claude/research/frame-bench-20261202/`. Its
`analyze.mts` writes the snapshot with `--site`. A new test file checks that the snapshot is consistent and that the
page shows its numbers. The cost: a
snapshot can go stale when the package changes. Only a manual run of the bench (about 60 minutes, Chrome) renews it.

## Architecture

### The page, top to bottom

```
/benchmark/
┌────────────────────────────────────────────────────────────────────┐
│ 1. Verdict     three numbers: whole frame p99 · library p99 · fps  │
│                one line: what the library leaves for your own code  │
├────────────────────────────────────────────────────────────────────┤
│ 2. Where a frame goes   one bar: library code │ WebGL calls │ Chrome│
├────────────────────────────────────────────────────────────────────┤
│ 3. Distributions        three histograms: library main thread,     │
│                         GPU, whole frame (p50 / p95 / p99, budget)  │
├────────────────────────────────────────────────────────────────────┤
│ 4. Per scene            one table: six scenes, p50 / p95 / p99      │
├────────────────────────────────────────────────────────────────────┤
│ 5. How it was measured  machine, browser, package, passes, repeats │
│ 6. What it does not show   one machine, one canvas size, …         │
└────────────────────────────────────────────────────────────────────┘
```

The headline numbers come from `summary.json`. Each one names its measure:

| Region | Number | Source field |
|--------|--------|--------------|
| Verdict | whole frame p99 5.13 ms (62 % of 8.33 ms) | `trace.rows.total.cpu.p99` |
| Verdict | library main thread p99 0.82 ms | `measures.cpu.rows.ALL.p99` |
| Verdict | 120.0 fps, 3 drops in 90,000 intervals | `measures.raf.rows.ALL.fps`, `.dropped` |
| Verdict | headroom on the main thread at 120 Hz: 8.33 − 0.82 = 7.5 ms | derived |
| Home fact | CPU + GPU p99 1.38 ms | `measures.paired.rows.ALL.p99` |

### Options for the data

| Option | Cost | Verdict |
|--------|------|---------|
| A. A snapshot JSON in `apps/site/src/lib/`, written by `analyze.mts` | one manual step per new run | **chosen** |
| B. Copy `raw.json` into the site, compute in the build | 12 MB in the repository and in each build | loses: size |
| C. Type the numbers into the Svelte file | no single home per number; a typo cannot be caught | loses: no test can tie the page to the run |
| D. Run the bench in the site build | 60 minutes and a GPU per build | loses: the build must stay fast and headless |

The snapshot holds, per measure: n, mean, sd, p50, p90, p95, p99, p99.9, max, the over-budget count, and the bins of
its histogram (0.1 ms wide, up to the axis end). It also holds the machine, the browser, the package version and the
date. Its expected size is below 20 kB.

### Options for the home link (line 80)

| Option | Verdict |
|--------|---------|
| A. Replace the link: `href="/benchmark/"`, text "See the benchmark →" | **chosen**. The fact's own source is the page a doubting reader wants. The next fact keeps "Install it →" |
| B. Add a second link beside "Install it →" | loses: two calls to action in one card |

## Implementation Plan

Record the base before the first edit: `bun run --cwd apps/site test` (count), `bun run --cwd apps/site check` output,
and the hash of `packages/moveby/dist/index.d.ts`. This plan writes nothing under `packages/`.

### Phase 1 — the snapshot and the page

- `analyze.mts` gains `--site <file>`: it writes the snapshot JSON.
- New `apps/site/src/lib/benchmark.json` (the snapshot of `run-20261202`).
- New route `apps/site/src/routes/benchmark/+page.svelte`: regions 1, 2, 4, 5 and 6, every number from the snapshot.
- New `apps/site/tests/benchmark.test.mts`.

**Test gate.** `bun run --cwd apps/site build && bun run --cwd apps/site test`. The 59 base tests that pass still pass,
and the 5 base failures are the only failures, plus, in
`tests/benchmark.test.mts`:
- `the snapshot is consistent`: every measure has n = 90,000 (the trace 7,200), p50 ≤ p90 ≤ p95 ≤ p99 ≤ p99.9 ≤ max,
  and `budgetMs` = 1000 / `hz`.
- `the page shows the snapshot`: the built `/benchmark/` holds each verdict number, formatted as the page formats it.
Then `bun run --cwd apps/site check` prints its three `ok` lines (it opens every route at phone width).

**Comprehension gate.** One question, three lines or fewer, asked at the phase boundary.

### Phase 2 — the histograms and the link from home

- New `apps/site/src/lib/FrameHistogram.svelte`: one SVG histogram from snapshot bins, with the p50 / p95 / p99 lines
  and the budget line (region 3).
- `+page.svelte:80`: the link per the Architecture's option A. In the same fact, "8.30 ms" becomes "8.33 ms" (OQ3 = b).
- `nav.ts`: `{ title: 'Benchmark', href: '/benchmark/' }` under "More" (OQ2 = b). This re-runs row 16's
  `links.test.mts`.

**Test gate.** `bun run --cwd apps/site build && bun run --cwd apps/site test`. Every test that passed after Phase 1
passes, and the 5 base failures are the only failures, plus:
- `each histogram holds its frames`: the bin counts plus the count past the axis end equal n.
- `the home fact links to /benchmark/ and quotes the snapshot`: the home page's first fact holds `href="/benchmark/"`,
  the snapshot's paired p99 (1.38), its frame count (90,000) and its budget (8.33).
- `the side navigation lists /benchmark/ under More`.
- `links.test.mts` stays green (no dead link).
Then `bun run --cwd apps/site check` prints its three `ok` lines.

**Comprehension gate.** One question, three lines or fewer, asked at the phase boundary.

## Requirements

### Functional

- [ ] `/benchmark/` exists in the built site and shows the verdict, the bar, three histograms, the per-scene table, the
      method and the limits.
- [ ] Every number on `/benchmark/` comes from `benchmark.json`.
- [ ] The home fact "< 1.5 ms per frame" links to `/benchmark/`.
- [ ] The page names the package version and the date of the run.

### Non-functional

- [ ] `benchmark.json` is smaller than 20 kB.
- [ ] The page has no client-side JavaScript of its own (static SVG).
- [ ] The page reads at 390 px with no horizontal scroll.

## Non-goals

- **No re-run in the build or in CI.** The bench needs a headed Chrome, a GPU and 60 minutes.
- **No other browser, machine or canvas size.** The page states these as limits.
- **No change to the harness's measurements.** Only `analyze.mts` gains an output.
- **The harness does not move into `apps/site`** (OQ4 = a). The page describes the method. It gives no command.
- **No fix of the 5 base failures.** They come from edits staged before this plan.

## Open Questions

None. Tiger answered OQ1–OQ4 on 2026-12-02. Each answer is folded into the Decision and the phases.

## Constraints

- **No commit, no deploy before row 17's OQ6 is answered** (board row 18 notes; `landing-page.md` Status).
- **The site reads only `apps/site/`** (`CLAUDE.md` §10, the `site` surface: "writes nothing outside `apps/site/`").
  So the snapshot lives in `apps/site/src/lib/`, not in `.claude/research/`.
- **Published copy follows the product voice, not STE-100** (`CLAUDE.md` §5.2).
- **One external link needs its own decision** (`tests/links.test.mts`, `ALLOWED_EXTERNAL`). This page adds none.

## References

- Tier 3: `.claude/research/frame-bench-20261202/README.md` (method, results, limits) and
  `results/run-20261202/summary.json` (every number above). Verified against the files on 2026-12-02.
- Tier 3: `apps/site/src/routes/+page.svelte:72-81` (the fact, Tiger's text), read on 2026-12-02.
- Tier 2: Hyndman, R. J. & Fan, Y. (1996), "Sample Quantiles in Statistical Packages", *The American Statistician*
  50(4) — the type-7 percentile that `analyze.mts` uses.
