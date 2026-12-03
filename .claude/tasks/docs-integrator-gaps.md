# Task: Close the documentation gaps that a first app integration finds

<!-- Scheduling state (status · priority · phase · deps · writes): the board,
     .claude/tasks/_library-extraction.md (CLAUDE.md §10). This repository has no _index.md. -->

<!-- Authorship register: ASD-STE100 for the plan prose (CLAUDE.md §5). Identifiers, paths and
     file:line citations stay exact. The site's own page copy follows the product voice (§5.2). -->

## Status — latest (2026-12-03)

All three phases are built. Each passed its test gate. The three comprehension questions are on the
board as D76–D78 and are not answered. The owner ordered the commit before review. The work is on
the branch `rfc/docs-integrator-gaps`, in a pull request to `main`. It is not merged. The same branch
holds a rewrite of the `/language/` page that this plan does not cover.

**The installed package.** The site pins `0.21.2-ywc`, not `0.0.21-ywc`. The pages read the installed
package, so they describe `0.21.2-ywc`. G4 and G5 were checked again on it, and both still hold.

**Test record.** Base: 82 pass, 7 fail, `check-types` 0 errors. After Phase 3: 87 pass, 7 fail,
`check-types` 0 errors. The 7 failures have the same messages as at the base:
`showcase.test.mts` (2, Launch Night) and `landing.test.mts` (5).
The final Chrome check (`bun run --cwd apps/site check`, run once) ended with exit 0.

**Where the build differs from the plan.**

- The Vite sample builds its outputs beside the scene, not with `--out`. The sample harness builds
  each scene folder in place. The page names `--out` in one sentence.
- Vite puts `track.bin` and `scene.wasm` inside the JavaScript as `data:` URLs, because each is under
  4 KiB. The page says so.
- The plan's trial ran only `moveby build` on the new font pair. `loadTrack` refused that form: the
  space had an empty rectangle (`TEXT_GLYPH`, `layers/text/schema.rs`). The space now has a
  transparent 1 × 1 rectangle. The atlas page states the rule.
- The last row of the new sheet ends at y = 93, not 92.
- The face's source and license are plain text with no link. `links: the site names no external page`
  allows no new external link without a decision.
- `make-font.mts` also writes the served copy `static/kenpixel_square_fnt.json` and the 9 sample copies.
- Only three share cards changed (`quick-start`, `atlas-file`, `language`), plus the two new cards.

**Found during the build, not fixed.** See Findings F6–F8.

---

## Summary

A reader who puts moveby into a real app stalls at four places on the site. The site has no page for
the JavaScript API. It does not say how an app bundler serves the build outputs. It names image files
that it does not link. It does not show the fault that an old Node gives. This plan adds three site
phases: an API page, an app-integration page, and the assets with a troubleshooting section. The last
phase also replaces the site's Minecraft font pair, which has no known license. The plan changes only
`apps/site`. The same integration also found five code defects in the library. This plan
does not fix them. Four go to two new rows, `build-outputs` and `scene-canvas`. The fifth is documented
only. The cost: the site documents the current behaviour of the installed release, including two weak spots (the
canvas pixel ratio, no dispose), until a code row changes that behaviour.

---

## Context

### The evidence

The evidence comes from one first integration on 2026-12-03. The app was a SvelteKit app with Vite
8.4.1 and Storybook 11.0.1, in `~/exploring/ywc-21/gacha`. It installed `@i7r.tech/moveby@0.0.21-ywc`
from npm. The shell's `node` was 18.17.1 (nvm). The integration read `/`, `/quick-start/`,
`/reference/cli/` and `/reference/atlas-file/`. It did not read `/language/`, `/reference/road-file/`,
`/reference/errors/` or `/playground/` closely. Claims about those pages are not in this plan.

In this document, a **gap** is a fact that a reader needs and the site does not give. A **finding** is a
defect in the library code. A gap goes to this plan. A finding goes where the owner sent it (Findings).
A **face** is one TTF file. The **glyph sheet** is the image `glyphs.png`. The **font file** is the BMFont
JSON file. The glyph sheet and the font file together are the **font pair**.

### Where the reader stalls

```
  the reader's path                          what the site gives        gap
  ─────────────────────────────────────────  ─────────────────────────  ────
  1 install, run `moveby build`               Quick Start, CLI page      G5  (old Node: a misleading fault)
  2 put track.bin / scene.wasm / track.d.ts   "Serve track.bin and       G2  (which folder? how does the
    somewhere the app can use                  scene.wasm at URLs"             bundler serve them? SSR?)
  3 call loadTrack / createScene / draw       samples only               G1  (no API page)
  4 size the canvas, mount and unmount        nothing                    G4  (canvas size, one context,
                                                                               no dispose)
  5 add sprites and signs                     names 4 files, no links    G3  (where are they? how do I
                                                                               make a font?)
  6 ask "which version do these docs show?"   nothing                    G6
```

### The gaps, with their sources

| Gap | What is missing | Source (Tier 3, checked 2026-12-03) |
|-----|-----------------|-------------------------------------|
| G1 | No page lists the exports of the package. The site shows the API only through samples. A sample calls `track.engine.track_length()`, and no page says what `engine` is. | `apps/site/src/routes/reference/` has `atlas-file`, `cli`, `errors`, `road-file` only. `apps/site/samples/quick-start/smallest-road/driving.ts:7`. The Planned page says "A generated API reference … is a later plan". `docs-site.md:431-433` |
| G2 | No page says where the three outputs go in an app. `--out` writes all three into one folder. `track.bin` and `scene.wasm` must be served by URL. `track.d.ts` must be importable from the source tree. No page says that the library needs the browser (WebGL), so a server render must not call it. | `/reference/cli/` ("--out <dir> writes the three outputs into a folder"). `packages/engine-binding/src/scene.ts:349` (`canvas.getContext("webgl", …)`) |
| G3 | The Quick Start names `sprites.png`, `fields.png`, `glyphs.png` and `minecraft_fnt.json`. The files exist, but the page does not link them. No page says how to make a BMFont file whose atlas sides are powers of two. | `apps/site/static/{sprites,fields,glyphs}.png`, `apps/site/samples/quick-start/minecraft_fnt.json`. No `BMFont` match in `apps/site/src` outside the schema-driven atlas page |
| G4 | No page says that `draw()` sets the canvas pixel size to its CSS size on each frame. So the device pixel ratio is not used. No page says that a canvas keeps the context of its first `getContext` call. No page says that a scene has no dispose method. | `packages/engine-binding/src/scene.ts:274-277`, `:347-348`, `:179` and `:316` (`reset()` only) |
| G5 | On Node 18.17.1, `moveby build` prints `scene.moveby  SCENE_INTERNAL  compileSource threw: Object.groupBy is not a function` and exits 1. The CLI page says that exit 1 means "the build found at least one fault in a file". The reader then looks for a fault in the scene. | Observed in the integration. The bin starts `#!/usr/bin/env node` (the packed `bin/moveby.js:1`). `packages/moveby-build/src/cli.ts:1-18` has no version check. `packages/moveby-build/src/scene.ts:263` maps a compiler throw to `SCENE_INTERNAL` |
| G6 | The site shows no package version. The site pins `0.0.21-ywc`. The tree is at `0.21.1-ywc`. Decision 107 says that the docs trail each change by one release. The reader cannot see which release that is. | `apps/site/package.json:18`, `packages/moveby/package.json:3`, decision 107 |

### The findings (code, not docs)

| Finding | What happens | Source | Where it goes |
|---------|--------------|--------|---------------|
| F1 | The CLI does not check the Node version (see G5). The package declares `"engines": { "node": ">=22" }`, and the CLI still runs on Node 18. | `packages/moveby-build/src/cli.ts:1-18` | Row `build-outputs`. The check lives in the generated bin, which `packages/moveby/scripts/build.ts:219-226` already edits |
| F2 | `track.d.ts` holds `export interface SceneUsing {\n}` when the scene has no `using` input. typescript-eslint's recommended config reports `@typescript-eslint/no-empty-object-type` on it. The integration saw this on 2026-12-03, before it git-ignored the folder. | `packages/engine-binding/src/scene-module.ts:784-786` | Row `build-outputs`. Fix: emit `export type SceneUsing = Record<string, never>` when the list is empty |
| F3 | `draw()` ignores `devicePixelRatio`. The comment at `:274` says the CSS size prevents a blurry picture. On a screen with a ratio of 2, a backing store at CSS size is blurry. A canvas of 800 × 450 CSS pixels has 360,000 pixels at ratio 1 and 1,440,000 at ratio 2. The frame time is not measured. | `packages/engine-binding/src/scene.ts:274-277` | Row `scene-canvas` |
| F4 | A scene has no dispose method. An app that mounts and unmounts a component calls `createScene` again on the same canvas. Each call compiles new GL programs. Nobody has measured what this leaks. The site's playground works around it (`apps/site/src/lib/Playground.svelte:121`). | `packages/engine-binding/src/scene.ts:179`, `:206` | Row `scene-canvas` |
| F6 | A fault that the engine finds reaches the page as a plain `Error` whose message is the code. It is not a `MovebyError`. Reproduced on `0.21.2-ywc`: a `track.bin` cut to 20 bytes gives `Error`, `WIRE_TRUNCATED`. So `samples/quick-start/errors.ts` prints nothing for the case that it shows. `/reference/errors/` says that every run-time fault is a `MovebyError` | `apps/site/samples/quick-start/errors.ts`, `apps/site/src/routes/reference/errors/+page.svelte`, the package `dist/index.js` (`loadTrack`) | Not decided. The API page states the true behaviour. This plan changes neither file |
| F7 | `moveby build` accepts a glyph with an empty rectangle. `loadTrack` then refuses the track (`TEXT_GLYPH`) | `packages/moveby-build/src/atlas.ts`, `packages/wasm-engine/src/layers/text/schema.rs` | Not decided. Documented on the atlas page |
| F8 | The Quick Start says to make the context with `preserveDrawingBuffer: true`, and does not say `alpha: false`. A context made that way has alpha | `apps/site/src/routes/quick-start/+page.svelte` (Choosing layers), `packages/engine-binding/src/scene.ts` (`createScene`) | Not decided. The API page states `alpha: false` |
| F5 | The track knows which layers it needs. A wrong layer list fails only at run time (`LAYER_UNLISTED`, `LAYER_MISSING`), and the message names the layer. `track.d.ts` does not export the list. | `packages/engine-binding/src/scene.ts:122-143`, `:342`, `scene-module.ts:773-788` | Documented only (Phase 2). No code row |

The code that writes `SceneUsing` also writes `SceneDynamic` (`scene-module.ts:779-786`). By its text, a
scene with no `dynamic` input gets the same empty interface. This was not run. The `build-outputs` plan
must check it.

One concern from the integration is **not** a gap. The engine loads its `.wasm` with
`new URL('wasm_engine_bg.wasm', import.meta.url)`. A Vite dev server pre-bundles the package. The
integration tested this on 2026-12-03: Vite 8.4.1 dev, `--force`, the package pre-bundled into
`node_modules/.vite/deps/`. The road drew, and the console had no error. The site needs no note about
it.

---

## Decision

Add three phases to `apps/site`. Phase 1 adds an API reference page, the runtime behaviour of G4, and a
site-wide version line. The page reads each signature from the installed package, and the site holds one
hand-written sentence for each export. Phase 2 adds a page about the use of moveby in a Vite app with
plain TypeScript. Phase 3 replaces the site's Minecraft font pair with a pair made from `kenpixel_square`, a CC0 face
from Kenney. It also links the asset files, explains the font file, and adds a troubleshooting section to the CLI page. The plan
changes no library code. The cost: the pages document the installed release as it is, and they must change again
when a code row fixes F1–F4. Each sample sign gets a new look.

---

## Architecture

### Where the new text lives

| Option | Cost | Verdict |
|--------|------|---------|
| **A. New reference and guide pages, small additions to existing pages** | Two new routes. The Quick Start keeps its small first scene. | **Chosen** |
| B. Add everything to the Quick Start | The Quick Start grows past its job. The owner asked to keep its first scene small, and to move reference detail to reference pages (memory: `feedback_quick_start_scene_beside_canvas`). | Lost: breaks that feedback |
| C. Extend the package `README.md` | `packages/moveby/**` is the `packaging` surface, and the site's README section is not the reader's first stop. | Lost: wrong surface, and docs-site says the site changes no package code (`docs-site.md:435-436`) |

### How the API page gets its text

`dist/index.d.ts` is one line, `export * from "./scene.js"`. It leads to 25 exports. Only 6 of them have
a doc comment: `asset`, `loadTrack`, `trackTypes`, `Asset`, `LoadInputs`, `Track`. Those comments cite
internal decision numbers.

| Option | Cost | Verdict |
|--------|------|---------|
| **Read the export list and the signatures from the installed `.d.ts` at build time. Write one sentence for each export by hand, in the site** | A small reader to write and test. A sentence can go stale. The test finds a missing sentence, not a wrong one. | **Chosen** |
| Write all of it by hand from the typed samples, as `docs-site` planned | A second copy of each signature | Lost: it breaks "No fact is typed twice" (decision 113). A test can not catch a wrong signature |
| Generate it with `typedoc` | A new tool and a new dependency. 19 exports have no sentence to show | Lost: `docs-site` rejected the tool for that cost |
| Read the signatures and the doc comments from the `.d.ts` | 19 exports stay without a sentence until a binding change and a publish | Lost: the page is not complete without a library release |

The reader follows the error page: a server module in `apps/site/src/lib/server/` and a
`+page.server.ts` (`routes/reference/errors/+page.server.ts`). It uses `typescript`, which is already a
dev dependency (`apps/site/package.json:28`).

### Which bundlers the integration page covers

| Option | Cost | Verdict |
|--------|------|---------|
| **Vite with plain TypeScript** | A SvelteKit reader must translate it | **Chosen** |
| Vite, plus one SvelteKit section | A new check step, because no current check reads a `.svelte` sample | Lost: the owner did not take that cost |
| Vite, SvelteKit and Next | Three sample setups. Next is not Vite, so `?url` does not apply. Nobody has tried moveby in Next | Lost: cost, and no evidence for Next |

### Where the findings go

| Option | Cost | Verdict |
|--------|------|---------|
| **Two new rows: `build-outputs` (F1, F2) and `scene-canvas` (F3, F4). F5 documented only** | Two approval waits. Each review mixes two findings. Both rows write `caller`, so they can not run at the same time. A wrong layer list is still found only at run time | **Chosen** |
| One row for each finding | Up to four approval waits | Lost: cost |
| One row for all | The small fixes wait for the two design questions | Lost: cost |
| A Phase 0 in this plan | A site plan then writes library code, and one review mixes code and docs | Lost: this plan stays docs-only |

### Where the asset files come from

The files are in two groups. `sprites.png` and `fields.png` come from the site's own
`apps/site/scripts/make-atlases.mts`, so no license question applies to them. The font pair is
`glyphs.png` and `minecraft_fnt.json`. Its face name is `Minecraft`. `glyphs.png` has the same bytes as
`apps/resume/static/minecraft_atlas.png` in `interactive-resume`, and the JSON has the same bytes as
`apps/studio/public/minecraft_fnt.json` there. `packages/moveby/docs/attribution.md` does not name the
font. `make-atlases.mts:159` copies the sheet from `packages/moveby/fixtures/`.

| Option | Cost | Verdict |
|--------|------|---------|
| **Link the two sheets. Replace the font pair with a pair made from a face that has an open license, then link it** | A new glyph sheet and font file. Each sample sign gets a new look. The fixture copy stays in the repository, so the license question stays open there | **Chosen** |
| Link all four files as they are | The owner must confirm that the font's license allows it | Lost: no source here gives that license |
| One starter zip with new images and a new font pair | Someone makes all the assets | Lost: the two sheets have no license question |
| Link nothing. Explain how to make each file | A reader can not run the image samples before they make files | Lost: that cost |
| Link the two sheets only | The text samples stay hard to run, and the site keeps the font pair | Lost: it keeps both faults |

The new face comes from the Kenney Fonts pack:

| Option | Cost | Verdict |
|--------|------|---------|
| **A pixel face from the Kenney Fonts pack (CC0)** | The signs lose the Minecraft look. The faces draw each small letter as a capital | **Chosen** |
| Pixelify Sans (OFL 1.1) | The site must serve the copyright notice and the license with the files | Lost: that duty |
| Monocraft (OFL 1.1) | The same duty. Its author says that the Minecraft typeface inspired it | Lost: a doubt about the license can remain |
| Our own pixel glyphs in `make-atlases.mts` | Someone draws each glyph. The glyphs look plain | Lost: that work |

The pack holds 9 pixel faces and 2 vector faces. Each face has all 95 characters of the old font file.
Each pixel face draws a small letter as a capital. The sample signs use capital letters only.

| Face | Difference | Verdict |
|------|------------|---------|
| **`kenpixel_square`** | Medium width, square corners | **Chosen** |
| `kenpixel` | The same width, without the square corners | Lost: the owner picked square corners |
| `kenpixel_mini`, `kenpixel_mini_square` | Shorter letters. A sign is smaller at the same size | Lost: the smaller sign |
| `kenpixel_high`, `kenpixel_high_square` | Narrow letters | Lost: harder to read far down the road |
| `kenpixel_future`, `kenpixel_future_square` | Wide letters | Lost: a long word makes a wider sign |
| `kenpixel_blocks` | Each letter sits in a block | Lost: harder to read at a small size |

### Phase order

The site documents the published release that it installs (decision 107). So a page can describe only what that
release does. Every phase here is docs-only. A page that describes a fix for F1–F4 waits for a code row
and a publish. That page is not in this plan.

---

## Implementation Plan

**Record the base first.** Before the first edit, run `bun run --cwd apps/site build` and
`bun run --cwd apps/site test`. Record the pass count and the fail count. Each phase compares against
that record. The board records 5 tests that already failed at the base of `benchmark-page`. Check that
number again. Do not trust it.

### Phase 1 — the API reference page, the runtime behaviour, and the version line

1. Add `/reference/api/`. It has one entry for each export of the installed package's `dist/index.d.ts`:
   the signature, one sentence, and a link to a sample that uses it, where a sample does. A new reader in
   `apps/site/src/lib/server/` gets the export list and the signatures with the TypeScript checker at
   build time. The site holds the sentences, one for each export name.
2. Add a section "The scene and its canvas" on that page. It states G4 as the current behaviour: the
   canvas pixel size, the one context per canvas, and that a scene has no dispose method. The text
   describes. It does not promise a fix.
3. Describe `Track.engine` as far as the samples use it (`track_length()`).
4. Add one line to the site layout: "These pages document `@i7r.tech/moveby` `<version>`." Read the
   version from `apps/site/node_modules/@i7r.tech/moveby/package.json` at build time. Do not type it.
5. Add the page to the reference navigation (`apps/site/src/lib/nav.ts`). Give it a `META` entry and a
   share card (`src/lib/meta.ts`, `scripts/og.mts`). `tests/meta.test.mts` fails for a page without them.
6. **Test gate:** `bun run --cwd apps/site build && bun run --cwd apps/site test`, then
   `bun run --cwd apps/site check-types`. New file `apps/site/tests/api.test.mts` with two tests:
   `api: every export of index.d.ts has one entry` and `api: the version line names the installed version`.
   The first test also fails for an export with no sentence, and for a sentence that names no export.
   `links: no dead internal link` stays green. Every test that passed at the base still passes.
   `check-types` reports 0 errors.
7. **Comprehension gate:** one question, three lines or shorter. For example: "A release adds a new
   export `dispose`. Which test turns red, and which file do you edit to make it green?"

### Phase 2 — the app-integration page

1. Add one guide page at `/vite/`, "moveby in a Vite app", under "Get started" in `nav.ts`. Give it a
   `META` entry and a share card. It covers these points, in this order:
   - Where the three outputs go: the source sits in the source tree, `track.d.ts` sits where the code
     imports it, and `track.bin` and `scene.wasm` sit where the bundler serves them.
   - How a Vite app gets a URL for a binary file (`?url`). The integration did this.
   - That the library runs only in the browser, so a server render must not call it.
   - That the layer list of `createScene` must match the track. A wrong list fails at run time with
     `LAYER_UNLISTED` or `LAYER_MISSING`, and the message names the layer. `track.d.ts` does not hold the
     list (F5).
   - How `--watch` and the app's dev server work together.
2. Every code block on the page is a file under `apps/site/samples/app/`. The samples test builds and
   type-checks it, as for every other sample (CLAUDE.md §10, the `apps/site/` row).
3. Link the page from the Quick Start section "Showing a track", in one sentence.
4. **Test gate:** `bun run --cwd apps/site build && bun run --cwd apps/site test`, then
   `check-types`. The `samples:` tests build and type-check `samples/app/`. New file
   `apps/site/tests/app.test.mts` with `app: every code block on the page comes from a sample file`.
   Every test that passed after Phase 1 still passes.
5. **Comprehension gate:** one question, three lines or shorter. For example: "The page's sample imports
   `track.bin?url`. The reader moves `track.bin` to `static/` and keeps the import. What breaks, and
   when: at build or in the browser?"

### Phase 3 — the assets and the troubleshooting section

1. Make a new font pair from the face `kenpixel_square.ttf` of the Kenney Fonts pack (see References).
   - Write a script, `apps/site/scripts/make-font.mts`. Run it once and commit its two outputs. It reads
     each glyph's metrics with `hb-shape` and draws each glyph with ImageMagick. It needs both tools and the
     TTF file, so no test runs it. Chrome refuses the TTF files of this pack
     (`cmap: Range glyph reference too high`), so a browser canvas can not draw them.
   - Use these numbers: the 95 characters of the old font file, 16 px, no smoothing, a 256 × 256 sheet,
     and 3 empty pixels between two glyphs, as today.
   - Set `lineHeight` to 20 and `base` to 14. A sign's `height` is the size of one line
     (`layers/text/layout.rs:25`). A capital of the old pair has 12 px of a 17 px line. A capital of the new
     face has 14 px. So a line of 20 px keeps each capital near its old size. The line height of the face
     itself is 24 px, and it makes each sign smaller.
   - Commit the new sheet as `apps/site/static/glyphs.png`. The name stays, so `main.ts:17` and
     `Playground.svelte:114` stay. Keep the form of today's sheet: white glyphs on a transparent
     background.
   - Remove the fixture copy at `make-atlases.mts:159`, and its comment at `:2`.
   - Replace the 9 copies of `minecraft_fnt.json` under `samples/` with the new font file,
     `kenpixel_square_fnt.json`. Change the `font` key of the 9 `atlas.json` files and the name in `tests/landing.test.mts:226`.
   - Draw the share cards again (`scripts/og.mts`). Add the face's source and license to the atlas page.
2. On the Quick Start, link each file that the page names: `sprites.png`, `fields.png`, `glyphs.png` and
   the new font file. Serve a copy of the font file.
3. On `/reference/atlas-file/`, add a short section about how to make the font file: the BMFont JSON
   form, one page, sides that are powers of two (`WIRE_GLYPH_METRIC`).
4. On `/reference/cli/`, add "Troubleshooting". Show the G5 output from Node 18 and the cause. Say to run
   Node 22 or later. Say that the CLI exits 1 for this fault, and that the cause is not in the scene.
5. **Test gate:** `bun run --cwd apps/site build && bun run --cwd apps/site test`, then
   `check-types`. New file `apps/site/tests/assets.test.mts` with two tests:
   `assets: every file the Quick Start names has a link that the built site serves` and
   `assets: the site holds no copy of the Minecraft font`. The second test fails when
   `static/glyphs.png` has the bytes of the fixture sheet, or a file under `samples/` or `static/` has
   `minecraft`, in any letter case, in its path or its text. `links: no dead internal link` stays green. Every test that passed after Phase 2 still
   passes.
6. **Comprehension gate:** one question, three lines or shorter. For example: "A reader's font atlas is
   512 × 300 px. Which step fails, `moveby build` or `loadTrack`, and with which code?"

### The final gate, once

After Phase 3, run `bun run --cwd apps/site check` (the Chrome check) once, in the background. Before it
starts, say that it takes minutes, and check `pgrep -f 'scripts/check\.mts'` for a concurrent run on port
9334 (memory: `feedback_site_chrome_check_once_at_end`).

---

## Requirements

### Functional

- [x] `/reference/api/` lists every export of the installed `dist/index.d.ts`, once.
- [x] The API page states the canvas size rule, the one-context rule and the missing dispose as current behaviour.
- [x] Every page shows the installed package version, read at build time.
- [x] One page tells an app where each of the three outputs goes, and how a Vite app serves the two binary files.
- [x] That page says that the library runs only in the browser.
- [x] That page says that a wrong layer list fails at run time, and names the two error codes.
- [x] Each file that the Quick Start names has a working link.
- [x] No file of the site holds the Minecraft font pair. The atlas page names the new face's source and license.
- [x] The atlas page explains the font file's power-of-two rule before the reader meets `WIRE_GLYPH_METRIC`.
- [x] The CLI page shows the Node 18 fault and its cause.

### Non-functional

- [x] Every code block on a new page comes from a sample file that the site's tests build and type-check.
- [x] No version number is typed into a page.
- [x] The Quick Start's `scene.moveby` and `road.json` do not change. For its first scene, only the `font`
  key of `atlas.json`, the font file and the glyph sheet change.
- [x] No new dependency in `apps/site/package.json`.

---

## Non-goals

- **No library code change.** The site uses the published package as it is (`docs-site.md:435-436`).
  F1–F4 belong to the rows `build-outputs` and `scene-canvas`.
- **No layer list in `track.d.ts`.** F5 is documented only.
- **No page that describes a fix before the fix is published** (decision 107).
- **No starter template and no `moveby init` command.** Both are package work, outside `site`.
- **No note about the engine `.wasm` URL under Vite.** The integration tested Vite 8.4.1 dev with the
  package pre-bundled, and the engine loaded (Context).
- **No framework section** (SvelteKit, React, Vue, Next). The integration page uses plain TypeScript.
- **No change to the text of the language, road-file, errors or playground pages.** The integration did
  not read them closely, so it has no evidence about them. The new font pair changes how their signs look.
- **No change to `packages/moveby/fixtures/`.** The fixture copy of the Minecraft font pair stays there
  (`packaging`).
- **No translation.** The site is in English (`docs-site.md`, Non-goals).

---

## Open Questions

*None.*

---

## Constraints

- The site installs `@i7r.tech/moveby` from npm at one exact version, outside the root workspace
  (decisions 107 and 112, CLAUDE.md §10 `apps/site/` row).
- A sample is a real file that the site's tests build and type-check (CLAUDE.md §10, `apps/site/` row).
- The reference pages read their facts from the package or the schemas at build time. No fact is typed
  twice (decision 113, `docs-site.md` Phase 2 steps 1–2).
- The Quick Start's first scene stays small. Reference detail goes to reference pages
  (`feedback_quick_start_scene_beside_canvas`).
- No page calls a layer "required" (`feedback_composable_means_every_layer_optional`).
- Run the Chrome check once, at the end (`feedback_site_chrome_check_once_at_end`).
- Page copy follows the product voice, not STE-100 (CLAUDE.md §5.2).
- No deploy before `approved` (R6).

---

## References

| Topic | Source |
|-------|--------|
| The integration: what it read and what it observed (Node 18.17.1 fault, the `SceneUsing` lint report, the Vite 8.4.1 dev test) | Tier 3: `~/exploring/ywc-21/gacha` on 2026-12-03, `@i7r.tech/moveby@0.0.21-ywc` from npm |
| The site's scope, its API non-goal and its no-code rule | Tier 3: `.claude/tasks/docs-site.md:431-436` |
| Docs trail the code by one release. The site is outside the workspace. Reference pages read the schemas | Tier 3: `~/works/interactive-resume/docs/engine-library/10-decisions.md` rows 107, 112, 113 |
| Canvas sizing, the context rule, `reset()` | Tier 3: `packages/engine-binding/src/scene.ts:179`, `:274-277`, `:316`, `:342`, `:347-349` |
| The generated `track.d.ts` | Tier 3: `packages/engine-binding/src/scene-module.ts:773-788` |
| The CLI entry and the `SCENE_INTERNAL` mapping | Tier 3: `packages/moveby-build/src/cli.ts:1-18`, `packages/moveby-build/src/scene.ts:263` |
| Versions | Tier 3: `apps/site/package.json:18`, `packages/moveby/package.json:3` |
| The assets | Tier 3: `apps/site/static/`, `apps/site/samples/quick-start/`, `apps/site/scripts/make-atlases.mts`, `packages/moveby/docs/attribution.md`. Byte compare (`md5`) with `interactive-resume`, 2026-12-03 |
| The exports and their doc comments | Tier 3: `apps/site/node_modules/@i7r.tech/moveby/dist/*.d.ts` (`0.0.21-ywc`), counted with the TypeScript checker, 2026-12-03 |
| The Node 18 fault | Tier 3: run again on 2026-12-03, Node 18.17.1, the installed `bin/moveby.js` |
| The owner's picks for OQ1–OQ11 | Tier 3: the owner's messages of 2026-12-03. OQ1–OQ9 follow the decision page `https://claude.ai/artifact/4zdVF21vc1rJe5FMjxPsms`; OQ10 and OQ11 follow the chat |
| The Kenney Fonts pack: faces, characters, license | Tier 1: `license.txt` in `ken_fonts.zip` (CC0, credit not mandatory), from `https://opengameart.org/sites/default/files/ken_fonts.zip`, read 2026-12-03, SHA-256 `dbbfbe27de7682ba9ce8f4642b7cc6a88bc3e2c998618c82ef922ae228e66505`. The `cmap` tables and an ImageMagick drawing gave the characters. A headless browser preview gave the Chrome refusal |
| Sign size, and a trial of the new font pair | Tier 3: `packages/wasm-engine/src/layers/text/layout.rs:25`. The old capital `H` has 12 px of ink (`static/glyphs.png`). Trial of 2026-12-03 in a scratch folder: 95 glyphs from `hb-shape` and ImageMagick 7, each ink box equal to its metrics, the last row ends at y = 92 of 256, and the published `moveby build` accepts the font file (exit 0). The build of 2026-12-03 showed that exit 0 is not enough (Status). The signs were seen on the share cards |
| Pixelify Sans license | Tier 2: `https://fontsource.org/fonts/pixelify-sans/about` (search result, 2026-12-03). Read `OFL.txt` before use |
| Monocraft license and origin | Tier 2: `https://github.com/IdreesInc/Monocraft` README (search result, 2026-12-03). Read the license file before use |
| The reference-page reader and the share cards | Tier 3: `apps/site/src/routes/reference/errors/+page.server.ts`, `apps/site/src/lib/meta.ts`, `apps/site/tests/meta.test.mts` |
| Foundations | `.claude/ENGINE_FOUNDATIONS.md` has no card on the canvas, the bundler or the docs. No card applies |
