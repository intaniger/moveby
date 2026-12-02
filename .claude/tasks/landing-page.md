# Task: landing-page — the home page as a landing page

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board), row 18. -->

## Status — latest (2026-12-02)

`implemented`, with no open question (OQ = ∅). Tiger's executive order of 2026-12-02 was T3 `approve` and T4 `begin` in
one event, with a standing T5 deferral over all five phases (R8, `CLAUDE.md` §4.3). The order overrode the Constraint
that waited for row 17. Row 17 is `implemented`, and nothing of rows 16 to 18 is committed. Each phase advanced on its
test gate alone. The five comprehension questions are booked as D55 to D59 on the board, and nobody has answered them.
T8 (`open` review) waits for Tiger.

**Measured result.** `bun run --cwd apps/site test`: 64 tests, all green (44 at the base, 20 new in
`tests/landing.test.mts`). `bun run --cwd apps/site check` prints `showcase: ok`, `playground: ok` and `no WebGL: ok`.
`svelte-check` finds 0 errors and 0 warnings. The root `bun test` finds 199 tests in 18 files, as at the base. The hash
of `packages/moveby/dist/index.d.ts` is `852036ed…`, as at the base. The size fact is 78 kB gzipped
(23 814 B of JS and 54 473 B of engine, 78 287 B in all, for `0.0.21-ywc`).

**Where the build differs from the plan.**

- **Size method.** The build gzips with `Bun.gzipSync` at level 9, not with the system `gzip`. Level 9 gives different
  bytes in different deflate implementations: 77 824 B (system `gzip -9 -n`), 78 315 B (Node 24) and 78 287 B (Bun).
  All three round to 24 + 54 = 78 kB. The build uses Bun, which this repository pins. The plan's 77 853 B came from
  `gzip -9` with a file name in each header. A test measures again by the system `gzip` and accepts 1 % of difference.
- **One allowed link.** `tests/links.test.mts` (row 16's file) gains an allow-list of one external link: the
  bundlephobia page of the size fact.
- **No `npm ↗` link in the top bar.** The first diagram showed one. No Decision asks for it. The bar shows the package
  name as text.
- **Two props that drive a scene.** `Playground.svelte` already had `autoplay` from another session (the Quick Start
  uses it). The hero and the rows use the new `drive` prop. The two props overlap. `drive` sweeps a range in a loop,
  stops at the first touch, and waits while the canvas is off the screen. `autoplay` runs the clock forward and does
  none of that. A later plan can merge them. `Playground.svelte` also gains `data-variant`.
- **Hero range and speed.** The hero sweeps 0 to 300 m in 16 s. The rows sweep the range of their curve in 6 s
  (`log_1`), 10 s (`chaos`) and 9 s (`tiger_teaching`). These numbers are choices, not measurements.
- **The three variants.** Each variant is the production excerpt with three names changed: `x` for `lateral`, `y` for
  `elevationM`, `z` for `s`. A test compares the two modules over the whole sweep. The largest difference is 0. Four
  non-formula choices differ from the ride:
  1. The asset size is 1 × 1 for `log_1` (the ride has 0.5 × 0.5) and 6 × 6 for `tiger_teaching` (the ride has 3 × 3).
     At the engine's focal, the ride's size draws a speck.
  2. The sprites are reused cells: a post, a parcel and a ball. The ride's own art is not in the repository.
  3. Each scene has `dynamic { position }`. The ride's excerpts also declare `time`. No formula reads it.
  4. Each scene has a `text` sign, so that the scene holds content for every layer.
- **The libraries ship whole.** The variants import `../curves/lib/fn.moveby` and `../curves/lib/engine.moveby`.
  Each `scene.wasm` is 28 to 31 kB (10.7 to 13.1 kB gzipped). The home page loads three of them, 36.5 kB gzipped,
  on top of Launch Night. This is the cost that row 17's OQ6 named. OQ6 stays open, and this build widens it. Before,
  the libraries were public as source text in the site's bundle. Now they are also public as compiled code in
  three published `scene.wasm` files. No commit and no deploy happen before Tiger answers OQ6.
- **The dialect note.** The home page does not carry it any more, because the three rows build and run.
  `/showcase/` carries it. A test shows that `moveby build` refuses a production-dialect object with `SCENE_KIND`.
- **Row 17's tests on the three cards stay as they were.** The three excerpts, their `CURVES` entries and their
  sampled numbers still exist. They are the reference that the variants are compared with. The home page no longer
  shows those three cards. It shows the three rows.

---

## Summary

The home page (`apps/site/src/routes/+page.svelte`) is a documentation article. It does not tell a first
visitor what moveby is, why to use it, and where to start. This plan makes `/` a landing page. The page
keeps the live Launch Night scene and three of the eight curves from row 17, each as a row with a canvas of its own. The other five cards and
the scrubbing text move to a new route, `/showcase/`. The page adds a hero with a tagline, one primary call to action, an install line, three facts, and a three-step "how it works" built from
real sample files. The cost: the build touches the shared shell (`+layout.svelte`, `site.css`), so every page of
the site changes a little.

---

## Context

### What `/` shows today

Row 17 put Launch Night and the eight curves on `/`, at Tiger's render order (2026-12-02). That text is not
committed. The page sits inside the documentation shell, which is the same for every page.

```
 ┌ top bar ──────────────────────────────────────────────────────┐
 │ [logo] moveby                               @i7r.tech/moveby  │   no section links
 ├──────────────┬────────────────────────────────────────────────┤
 │ side nav     │ h1 "moveby"                                    │
 │ 250 px       │ intro: "A 3D road renderer. A Rust engine …"   │   stack first
 │ Get started  │ [ Launch Night canvas, compact ]               │
 │ Try it       │   position slider · time Run/Pause             │
 │ Learn        │ caption                                        │
 │ Reference    │ h2 "Scrub it, and the scene follows" — 2 ¶     │   ≈ 180 words
 │ More         │ h2 "Eight curves already in production"        │
 │              │ [ 8 cards: plot + excerpt + source ]           │   ≈ 8 screens
 │              │ last line: Quick Start · playground links      │   the only CTA
 └──────────────┴────────────────────────────────────────────────┘
```

### Why it is not enough

Krug's "Big Bang" chapter gives four questions that a home page must answer at a glance (Tier 2, ref 1):

| Question | Answer today | Gap |
|----------|--------------|-----|
| What is this? | The intro sentence names the stack. | It names how the engine is made. It does not say what a page gets. |
| What can I do here? | The canvas, with a slider. | The canvas does not move until the visitor drags. A still frame may read as a picture. No source backs this, and no test is planned. |
| Why here, and not somewhere else? | Not stated. | The facts exist (one package, no bundler settings, scrub both ways), but they are in the README and in prose below the canvas. |
| Where do I start? | One sentence at the end of the page, after eight cards. | The start point is about eight screens down. It does not look like a start point. |

Three more problems:

1. **The top bar has no section links.** On a phone, the sections are inside a closed "Menu" box. Krug's
   trunk test fails on a phone: a visitor cannot see the sections (ref 2).
2. **The curve excerpts do not build.** They keep the ride's own dialect. The library's `checkScene` refuses
   that dialect (`SCENE_KIND`, row 17 Status). A visitor who copies one gets an error. The page says this in
   one sentence. A canvas cannot run such an excerpt either. The Decision adapts the three excerpts that show on `/`.
3. **The scrubbing prose is dense.** It is correct, and a test backs it. It is also about 180 words before
   the first heading that a new visitor needs.

### What the site already has

These parts exist. The design reuses them and does not invent new ones.

| Part | File | Use on the landing page |
|------|------|-------------------------|
| `Playground` with `compact` | `apps/site/src/lib/Playground.svelte` | the hero scene |
| `Sample` (reads a real file) | `apps/site/src/lib/Sample.svelte` | the "how it works" code |
| `Curves` | `apps/site/src/lib/Curves.svelte` | the three rows on `/`, and the five cards on `/showcase/` |
| `Playground` with `compact` (again) | `apps/site/src/lib/Playground.svelte` | the canvas of each curve row, one instance per row |
| The colour and type tokens | `apps/site/src/lib/site.css` | every new block |

---

## Decision

Make `/` a landing page, in place. Answer Krug's four questions in the first screen: a tagline, a two-line
blurb, one primary call to action (Quick Start), a secondary one (Playground), the install line, and the
live scene beside them. Below the first screen, show three facts, then three steps from real sample files,
then three curves. Each curve is a row with its plot, one `moveby` code block, and its own canvas. The canvas
runs the code of that row.

Tiger decided these points (2026-12-02):

- **Shell:** the top bar shows four section links on every page. The side nav does not show on `/`. The cost: the
  change touches `+layout.svelte` and `nav.ts` for every page, and row 16's `links.test.mts` runs again.
- **Tagline:** "3D animation system in Rust, WebAssembly and WebGL." It has 8 words. It leads with the stack
  (`CLAUDE.md` §10, commitment 1). The blurb under it is a draft: "Write a scene in a small language, build it
  once, and draw it on any page along a 3D road. One npm package, no bundler settings."
- **Hero motion:** the road drives itself, and the first touch takes over. One prop in `Playground.svelte`
  moves `position` until the visitor touches the slider. It stays off under reduced motion. The cost: until
  the first touch, the visitor only watches. Laurel calls that a second-person experience (ref 4). One touch
  gives the agency back.
- **Three facts:** (1) "One package": the engine `.wasm` is prebuilt, and there is no Rust toolchain and no
  bundler setting. (2) The size: a number that the site's build measures from the installed package, with a link
  to bundlephobia (https://bundlephobia.com/package/%40i7r.tech%2Fmoveby). (3) "Raw WebGL. No 3D library in the
  bundle." The cost of fact 2: the bundlephobia headline counts the main JS file only (66 434 B, 21 046 B gzip for
  `0.0.21-ywc`, read 2026-12-02). The engine `.wasm` is a separate asset (142 835 B, 54 597 B gzip). The fact
  shows both parts, so a visitor who opens the link sees the same files. The page shows the gzip of the minified JS, the gzip of the engine, and their sum (see Size method).
- **Curves:** three, in today's order: `log_1`, `chaos` and `tiger_teaching`. Each row is the plot, one code
  block and its own canvas. The canvas runs the code of the row. Tiger's words: "each canvas render each
  curve's code. Not one." The library does not take the production dialect (`SCENE_KIND`, row 17 Status), so the
  three excerpts are adapted, as row 17 adapted Launch Night: `lateral` becomes `x`, `elevationM` becomes `y`,
  `s` becomes `z`. The formulas do not change. Each row gets its own variant under `samples/showcase/<id>/`. The plot
  of a row is sampled from the built module of that variant, so the plot, the code and the canvas come from one file. The costs:
  the shown text differs from the production text in the object lines. For example, `log_1` shows `y =` where the
  ride has `elevationM =`. The source line says "adapted from". The three variants also show in the playground
  list, and `check.mts` draws them. Row 17 chose the production text (its OQ5 = b). That choice no longer holds
  for these three cards. Row 17's tests on them read the excerpt files, so the build must keep them green or
  move them.
- **Row motion:** each canvas sweeps the range of its curve, in a loop. The first touch stops it. It draws only
  while it is on the screen. It stays off under reduced motion. The cost: three more frame loops.
- **The other five cards and the scrubbing text:** they move to a new route, `/showcase/`. Tiger put all eight
  on `/` (render order, 2026-12-02), and this answer reopens that order. The costs: a new page in `NAV`, a change
  to `nav.ts` that runs row 16's `links.test.mts` again, and a change to `check.mts`, which finds eight cards on
  `/` today. The five cards keep the ride's dialect, so the dialect note moves with them. The scrubbing claim and
  its `delta` limit move together (row 17, Phase 2). Row 17's OQ6 (the two libs in the bundle) stays open. This
  plan does not decide it.

- **Scope:** the full design, five phases, with no stop. Krug says to make the smallest change that fixes a
  problem that people were seen to have (ref 3). Nobody has watched a visitor use today's `/`. The design rests on
  Krug's four questions and on a reading of the page. Tiger chose this scope and chose no test (2026-12-02). The
  cost: the design may fix problems that visitors do not have, and it may miss problems that they do.
- **Size method:** the build minifies the JS with `Bun.build` (`minify`, target `browser`), gzips it at level 9 with
  `Bun.gzipSync`, and adds the gzip of the engine `.wasm`. For `0.0.21-ywc` the result is 78 287 B (23 814 + 54 473;
  measured 2026-12-02). Bundlephobia sums to 78 125 B (21 046 + 2 482 + 54 597), which is 162 B (0.21 %) less. The cost: one
  more build step, and a small gap to bundlephobia, because the minifier and the deflate implementation differ. Level 9
  gives different bytes in different implementations, so the build uses the one that this repository pins (bun
  1.3.10). Brotli is not measured. Most hosts send brotli, and bundlephobia shows gzip.


The cost of the whole change is a change to the shared shell, the new prop in `Playground.svelte`, a new
route, and three more canvases on the page. The page then holds four WebGL contexts.

---

## Architecture

### The page, top to bottom

This is the layout. No Open Question changes it any more.

```
 ┌ top bar ─────────────────────────────────────────────────────────────────┐
 │ [logo] moveby   Quick Start  Playground  Language  Reference  @i7r.tech/… │
 ├──────────────────────────────────────────────────────────────────────────┤
 │ HERO  (full width, no side nav on "/")                                   │
 │ ┌──────────────────────────────┐  ┌──────────────────────────────────┐   │
 │ │ h1  3D animation system in   │  │                                  │   │
 │ │     Rust, WebAssembly, WebGL │  │                                  │   │
 │ │ blurb: two lines             │  │   Launch Night (live)            │   │
 │ │ [ Start the Quick Start ]    │  │  (drives itself; touch takes     │   │
 │ │   Open the playground →      │  │   over)                          │   │
 │ │ $ npm install @i7r.tech/…  ⧉ │  │  position ━━━━●━━━━   ▶ / ❚❚     │   │
 │ └──────────────────────────────┘  └──────────────────────────────────┘   │
 ├──────────────────────────────────────────────────────────────────────────┤
 │ THREE FACTS     One package │ {N} KB gzipped (JS + engine) │ Raw WebGL    │
 │                               link: bundlephobia                         │
 ├──────────────────────────────────────────────────────────────────────────┤
 │ HOW IT WORKS    1 write  →  2 build  →  3 draw                            │
 │                 scene.moveby   npx moveby build   scene.draw({position})  │
 │                 (each: 4–8 lines from a real file in samples/)           │
 ├──────────────────────────────────────────────────────────────────────────┤
 │ THREE CURVES    each row: plot · code · its own canvas                   │
 │ ┌──────────────────────────────────────────────────────────────────────┐ │
 │ │ 1 Gravity on a spring-driven clock                                   │ │
 │ │   [plot]                                       ┌──────────────────┐  │ │
 │ │   [moveby code]                                │ canvas, runs the │  │ │
 │ │                                                │ code on the left │  │ │
 │ │                                                └──────────────────┘  │ │
 │ ├──────────────────────────────────────────────────────────────────────┤ │
 │ │ 2 Chaos you can reproduce          (same shape)                      │ │
 │ │ 3 One hop, a damped bounce, the drop  (same shape)                   │ │
 │ └──────────────────────────────────────────────────────────────────────┘ │
 │                 Five more curves, and how the scene follows the          │
 │                 slider →  (/showcase/)                                   │
 ├──────────────────────────────────────────────────────────────────────────┤
 │ NEXT            Quick Start · Playground · Reference · Planned            │
 └──────────────────────────────────────────────────────────────────────────┘
 phone (< 960 px): one column; the scene goes under the blurb; in a curve row the canvas goes above the plot; the top-bar links wrap to a row under the logo.
```

### How each region answers the four questions

| Region | Question | Source |
|--------|----------|--------|
| Tagline + blurb | What is this? | Krug: a tagline of 6–8 words that says what the thing is (ref 1) |
| Live scene | What can I do here? | Laurel: the visitor acts inside the representation and sees the effect (ref 4) |
| Three facts | Why here? | Krug: say the difference and the benefit (ref 1) |
| Primary button + install line | Where do I start? | Krug: make the entry point look like an entry point (ref 1) |
| Three curves, each with a canvas | How does the motion work? | Laurel: the visitor sees the form and the effect together (ref 4) |
| Top-bar links | Where am I, and what else is here? | Krug: persistent navigation, trunk test (ref 2) |

### Options for the overall change

| Option | What changes | Cost | Verdict |
|--------|--------------|------|---------|
| **A. Landing page in place** | `/` gets the layout above. The top bar gets section links on every page. The other five cards and the scrubbing text go to `/showcase/`. | Touches `+layout.svelte`, `site.css` and `nav.ts`, and adds one route. Row 16's `links.test.mts` runs again. | **Chosen** (Tiger 2026-12-02: "Redesign `/` in place") |
| B. A new route for the landing page, beside `/` | `/` stays. A new route holds the landing page. | Two front doors compete. A visitor who lands on `/` still sees the article. | Rejected by Tiger 2026-12-02 |
| C. The least change on `/` | New tagline, blurb and one button above the canvas. Nothing else moves. | Cheapest. It fixes "what is this" and "where do I start". It leaves the phone trunk-test gap and the dense prose. | Rejected by Tiger 2026-12-02 (OQ6 a) |

---

## Implementation Plan

Record the base first, before the first edit: the site test count, the root `bun test` count, the
`showcase: ok` and `playground: ok` lines of `check`, and the hash of `packages/moveby/dist/index.d.ts`.
This plan writes nothing under `packages/`.

The phase list holds for option A. All five phases run, with no stop for a test (OQ6 a, OQ7 d).

### Phase 1 — the shell: top-bar links, and no side nav on `/`

1. Add a `TOP` list to `apps/site/src/lib/nav.ts`: Quick Start, Playground, Language, Reference. Each entry
   points at a page that `NAV` already has.
2. `+layout.svelte`: show `TOP` in the top bar on every page. Show the side nav on every page except `/`.
3. `site.css`: on a phone, the top-bar links wrap to a second row. They never scroll sideways.

- **Test gate:** `bun run --cwd apps/site test`. New file `apps/site/tests/landing.test.mts`. Test names:
  `landing > the top bar links to four sections on every page`, `landing > the home page has no side
  navigation`. `links > no dead internal link` stays green. `bun run --cwd apps/site check` prints
  `showcase: ok`, and its phone step finds no sideways scroll at 500 px.
- **Comprehension gate:** Claude asks one question of three lines or fewer at the phase boundary. Example of the
  kind: "A visitor opens `/reference/cli/` on a 400 px phone. Which element of `+layout.svelte` shows the
  sections, and which CSS rule keeps it inside 400 px?"

### Phase 2 — the hero

1. Replace the `h1` and the intro of `+page.svelte` with the tagline and the blurb of the Decision, the primary
   button to `/quick-start/`, the secondary link to `/playground/`, and the install line with a copy button.
   The copy button reuses the `.copy` class of `site.css`.
2. Put the hero copy and `<Playground variant="launch-night" compact />` side by side above 960 px, and in one
   column below it.
3. Add one prop to `Playground.svelte`. The prop moves `position` by itself until the visitor touches the
   slider. The motion loops over the range that the prop names, and it runs only while the canvas is on the
   screen. It never moves when the browser asks for reduced motion.

- **Test gate:** `bun run --cwd apps/site test`. Test names: `landing > the hero holds one primary call to
  action, to /quick-start/`, `landing > the install line names @i7r.tech/moveby`. `bun run --cwd apps/site
  check` prints `showcase: ok`. `check.mts` stops the motion before it reads the 41 × 23 grid,
  as it pauses the clock today, and a new check step proves that `position` changes with no input.
- **Comprehension gate:** Claude asks one question of three lines or fewer. Example of the kind: "The visitor
  drags the slider once, then lets go. Which line of `Playground.svelte` decides whether the scene moves by
  itself again?"

### Phase 3 — the facts and the three steps

1. The size script. `apps/site/scripts/size.mts` reads the installed package. It minifies the JS with
   `Bun.build` and gzips the result with `Bun.gzipSync` at level 9. It gzips `dist/engine/wasm_engine_bg.wasm`. It
   writes the JS part, the engine part and the total to `src/lib/generated/size.json`. `build-samples.mts` runs it, like it runs `curves.mts`. Git ignores the
   file (`apps/site/.gitignore`, `src/lib/generated/`).
2. Three facts under the hero. Each fact is one short line with one link. Fact 2 shows the JS part, the engine
   part and the total, and links to the bundlephobia page of the installed version.
3. "How it works": three steps. Each step shows 4 to 8 lines from a real file under `apps/site/samples/` through
   `Sample`. A test builds those files already (`samples.test.mts`).

- **Test gate:** `bun run --cwd apps/site test`. Test names: `landing > the facts row holds three facts`,
  `landing > the size fact equals the minified, gzipped size of the installed package`, `landing > every code block on
  the home page comes from a sample file`. `bun run --cwd apps/site check` prints `showcase: ok`.
- **Comprehension gate:** Claude asks one question of three lines or fewer. Example of the kind: "The site
  installs a newer package version. Which file holds the old size, and which test turns red?"

### Phase 4 — the `/showcase/` route

1. `apps/site/src/routes/showcase/+page.svelte`: the scrubbing prose, with its `delta` limit, and the five cards
   (`rust_lang`, `light`, `parcel_1`, `minutes_hand`, `crossing`). The dialect note stands above the cards.
2. `Curves.svelte` takes a list of ids. `/showcase/` passes the five.
3. `nav.ts`: add `/showcase/` to `NAV`. `/` links to it under the three curve rows.
4. `check.mts`: find the five cards on `/showcase/`. Keep the plot and code checks.

- **Test gate:** `bun run --cwd apps/site test`. Test names: `landing > /showcase/ holds the five other cards
  and the scrubbing prose`, `landing > no curve card shows on both pages`, `landing > the delta limit stands next
  to the scrubbing claim`. `links > no dead internal link` stays green. `bun run --cwd apps/site check` prints
  `showcase: ok` (five cards on `/showcase/`, each with a plot of at least 300 points and its code).
- **Comprehension gate:** Claude asks one question of three lines or fewer. Example of the kind: "`Curves.svelte`
  takes a list of ids. Which line decides the five cards of `/showcase/`, and which test turns red if one card
  shows on both pages?"

### Phase 5 — the three curve rows

1. Three variants, `log_1`, `chaos` and `tiger_teaching`, each under `apps/site/samples/showcase/` with its
   road, its atlas, its scene (the excerpt adapted to the library dialect) and its `variant.json`.
2. The sampler (`scripts/curves.mts`) samples these three from their variants, so the plot, the code and the
   canvas of a row come from one file.
3. Three rows on `/`, under the steps. Each row holds its plot, its code block and a
   `<Playground variant="…" compact />` with the row motion. A link to `/showcase/` follows the rows.
4. Row 17's tests on these three cards follow the move, or they stay green as they are.

- **Test gate:** `bun run --cwd apps/site test`. Test names: `landing > the first three curve rows are log_1,
  chaos and tiger_teaching`, `landing > each curve row names the variant of its canvas`, `landing > a row's
  plot equals its variant at the sampled positions`, `landing > the formulas of a variant equal the formulas of
  its production excerpt`. The base tests of row 17 stay green. `bun run --cwd apps/site check` prints
  `showcase: ok` and draws the canvas of each row, like it draws every variant.
- **Comprehension gate:** Claude asks one question of three lines or fewer. Example of the kind: "`log_1` shows
  `y =` where the ride has `elevationM =`. Which formula stays the same, and which test turns red if someone
  changes its spring constant in the variant only?"

---

## Requirements

### Functional

- [x] At 1280 × 800, the first screen shows the tagline, the blurb, the primary button, the install line and
      the canvas, with no scroll.
- [x] At 390 × 844, the first screen shows the tagline, the blurb and the primary button.
- [x] The page has exactly one primary button. It links to `/quick-start/`.
- [x] The top bar shows four section links on every page of the site.
- [x] Every code block on `/` is read from a file under `apps/site/samples/`.
- [x] Three facts show under the hero: one package, the size, and raw WebGL.
- [x] The size fact shows the JS part, the engine part and the total. A test pins them to the installed files.
- [x] Three curve rows show on `/`. Each has a plot, one code block and its own canvas.
- [x] The canvas of a row runs the code that the row shows. The plot comes from the same file.
- [x] `/showcase/` holds the five other cards and the scrubbing text. The `delta` limit stands next to the
      scrubbing claim. The text above the cards says that they do not build with `moveby build`.
- [x] No curve card shows on both pages.

### Non-functional

- [x] No sideways scroll at 500 px (`check.mts`, phone step).
- [x] The hero never moves when `prefers-reduced-motion: reduce` is set.
- [x] The first touch of the hero slider stops the self-driving motion for good.
- [x] A canvas that is not on the screen does not draw. The page holds four canvases and four frame loops.
- [x] Each row canvas stays still under `prefers-reduced-motion: reduce`.
- [x] The page uses the tokens of `site.css`. It adds no font, no image library and no animation library.
- [x] Each fact on the page has a source in the repository or at a named URL, or the fact is not on the page.

---

## Non-goals

- **No new route for the landing page.** Tiger chose "in place" (2026-12-02). The one new route is `/showcase/`.
- **No change to the library.** `packages/` stays as it is. The hero uses the published package, like the rest
  of the site (decision 107).
- **No new hero scene.** Launch Night stays the hero scene. The three variants of the curve rows are not hero scenes.
- **No change to how the library reads the production dialect.** The three excerpts are adapted. Tiger did not choose to teach the library the production dialect.
- **No marketing copy outside the home page.** The other pages keep their text. Only their top bar changes.
- **No deploy.** Vercel deploy is a separate act (decision 108).
- **No test with people.** Tiger chose none (2026-12-02, OQ7 d). Two guesses stay guesses: a still frame reads as a
  picture, and the facts row answers "why here".

---

## Open Questions

*None.* Tiger answered every Open Question on 2026-12-02. The Decision holds the answers.

---

## Constraints

- **Row 17 held `+page.svelte`, `check.mts` and the `site` surface** (`CLAUDE.md` §10, scheduling rule). The build
  ran while row 17 was `implemented`, under Tiger's executive order. Row 17 is not `approved`.
- **A change to `nav.ts` runs row 16's gate again** (`links.test.mts`; board row 17 notes). Phase 1 and Phase 4 both change it.
- **`check.mts` reads the home render.** It pauses the clock, reads a 41 × 23 grid, finds three curve rows on `/` and
  five cards on `/showcase/`, and loads every page at 500 px (`apps/site/scripts/check.mts`). Any new motion must
  stop before the read. The hero is the first playground of `/`, and the unscoped reads of the hero rely on that.
- **No graphics library** (`CLAUDE.md` §10, commitment 1). The landing page may not add one for decoration.
- **No unverified number on the page.** A size or a frame time needs a measurement in the same build
  (`feedback_derived_number_inherits_its_premise.md`). The size fact comes from `size.mts` and a test pins it.
- **A fact that names a source names what the source counts.** The bundlephobia headline counts the main JS
  file only (`feedback_derived_number_inherits_its_premise.md`).
- **Row 17 chose the production text for the curve excerpts** (its OQ5 = b). Phase 5 changes it for three
  cards. Tiger decided this on 2026-12-02.
- **Reuse the site's parts and tokens** (`feedback_match_existing_precedent_before_placeholder_styling.md`).
- **Do not claim that moveby reads scroll** (`apps/site/src/routes/quick-start/+page.svelte`, "Driving the ride").

---

## References

| # | Tier | Source | Used for |
|---|------|--------|----------|
| 1 | 2 | Krug, *Don't Make Me Think, Revisited*, ch. 7 "The Big Bang Theory of Web Design" (skill summary: `~/.claude/skills/ux-designer/chapters/dmt07-home-page.md`) | the four questions; the tagline rule; entry points that look like entry points |
| 2 | 2 | Krug, *Don't Make Me Think, Revisited*, ch. 3 and ch. 6 (`dmt03-billboard-design.md`, `dmt06-navigation.md`) | conventions; persistent navigation; the trunk test |
| 3 | 2 | Krug, *Rocket Surgery Made Easy*, ch. 11 "The least you can do" (skill summary `rsme10-least-you-can-do.md` in `~/.claude/skills/ux-designer/chapters/`) | fix the problem that people were seen to have, with the smallest change (Decision, Scope) |
| 4 | 2 | Laurel, *Computers as Theatre*, 2nd ed., ch. 4 (`cat04-engagement-agency.md`) | agency: act, then see the effect (the hero motion) |
| 5 | 3 | `.claude/tasks/showcase-page.md`, Status | what `/` holds today; the dialect limit of the curve excerpts |
| 6 | 3 | `apps/site/src/routes/+page.svelte`, `+layout.svelte`, `src/lib/nav.ts`, `scripts/check.mts` (tree of 2026-12-02, uncommitted) | the current page, shell and check |
| 7 | 3 | `.claude/research/landing-page-20261202/landing-mockup.html` | the static mockup. A 2D placeholder road, not the engine. The size and the curve canvases show placeholders |
| 8 | 3 | `https://bundlephobia.com/api/size?package=%40i7r.tech%2Fmoveby` (read 2026-12-02, version `0.0.21-ywc`); `packages/moveby/package.json` (no `dependencies`, no `peerDependencies`); `apps/site/node_modules/@i7r.tech/moveby/dist/` (measured 2026-12-02) | the size fact and the raw-WebGL fact |

No `ENGINE_FOUNDATIONS.md` card applies. This plan touches only the site.
