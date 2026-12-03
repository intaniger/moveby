# Task: atlas-pack — `moveby build` packs the atlas image from `atlas.json`

<!-- Scheduling state (status · priority · phase · deps · writes): the board,
     .claude/tasks/_library-extraction.md (CLAUDE.md §10). This repository has no _index.md. -->

<!-- Authorship register: ASD-STE100 for the plan prose (CLAUDE.md §5). Identifiers, paths and
     file:line citations stay exact. -->

## Status — latest (2026-12-03)

All three phases are built. Each phase passed its test gate. Review (T8) is not open. The code is on
`main` before review, by the owner's order of 2026-12-03 (an override of R6 and of commitment 2). The owner gave an executive order with a standing deferral of T5, so three comprehension
questions are owed: D69, D70 and D71 on the board. The Summary and the Context describe the state
before this plan.

**Measured.**

| Gate | Result |
|---|---|
| `bun run test` | 786 Rust and 287 bun tests pass, in 20 files. The base was 786 Rust and 206 bun, in 18 files. |
| `png` · `pack` · `build` · `watch` test files | 30 · 32 · 20 · 17 pass |
| `bun test packages/moveby` (it also matches `moveby-build`) | 156 pass, after `bun run --cwd packages/moveby build` |
| The 36 outputs of the 12 site samples | byte-identical to the base |
| 64 images into an 8 × 8 sheet of 2048 px, shipped command, Node 24 | 1.35 s, about 250 MB at the peak |

**Two gate lines are not met as written.** Both were red before this plan.

- `bun run check-types` reports one error: `packages/moveby-build/src/scene.ts(173,37)`, TS2345. It
  reports no new error.
- `bun run --cwd apps/site test` gives 82 pass and 7 fail. The same 7 fail with the old
  `atlas.schema.json`. `bun run --cwd apps/site build` is green. No file under `apps/site/` changed.

**Where the build differs from the plan.** The owner can reverse each one.

- **A bound on the sheet size, added.** A side of `pxWidth` or `pxHeight` past 16384 gives
  `ATLAS_CELLS`, for a grid with `cells`. Without it, a typo of `20480000` made the system stop the
  command with no line of output. At 16384 × 16384, one sheet builds in 12 s and peaks at 3.3 GB. A
  bound of 8192 would cost about a quarter of that (an estimate, not measured).
- **The build does not read a file that it writes.** A cell that names `sprites.png` or `fields.png`
  in the output folder gives `ATLAS_IMAGE`. This holds also when the grid that writes the file has an
  empty `cells` list. `--watch` ignores the same output names as before.
- `packGrid(name, grid, images)` replaces `packGrid(grid, cells, images)`. The grid holds its cells,
  and the name gives the JSON path of a fault.
- `fitRect` gives each side at least 1 px.
- The core reports an image that the caller did not give: `ATLAS_IMAGE`, "was not read".
- The reader honours `tRNS` for colour types 0 and 2 also.
- The reader does not check the CRC of a chunk. The writer has its own CRC32, because `zlib.crc32`
  needs Node 22.2.
- ImageMagick wrote filter 0 for each `-quality` value. So `zopflipng --filters=N` makes the filter
  fixtures, and the test reads the filter byte of each row. A `paeth-tie` fixture pins the order of a
  tie.
- A grid with an empty `cells` list writes a transparent sheet, and does not get the whole-cell check.

**A limit to know.** The reader takes 8-bit files only. An indexed PNG of 1, 2 or 4 bits is refused.
Some pixel-art tools write such files.

---

## Summary

Today the author makes the sprite sheet by hand: one image of `cols` × `rows` cells, such as
`deployment-service-story.webp` (8 × 8 cells, 2048 × 2048 px). `atlas.json` gives only the four numbers
of the grid. This plan adds one optional key, `cells`, to a grid of `atlas.json`. Each entry puts one
source PNG into one cell. `moveby build` then writes the sheet itself (`sprites.png`, `fields.png`)
beside `track.bin`. The grid numbers and the sheet come from one file, so they cannot disagree. The
build gets no new dependency: a small PNG reader and writer on `node:zlib` does the work. The cost:
the build reads and writes PNG only. A page that wants WebP converts the sheet after the build.

---

## Context

### What exists today

```
  hand-made sheet (any tool) ──────────────────────────────► sprites.png / .webp ──► scenery({ atlas })
                                                                  ▲ must match ▼
  atlas.json  { sprites: { cols, rows, pxWidth, pxHeight } } ─► moveby build ─► track.bin (SCENERY grid)
  page        asset("tiger", { cell: 5, width: 6, height: 6 })  ─────────────────► the cell to draw
```

- `atlas.json` holds a grid per atlas: `sprites` and `fields` (`packages/moveby-build/atlas.schema.json`,
  `$defs/grid`). The reader is `readAtlas` (`packages/moveby-build/src/atlas.ts`).
- The build core is pure. It takes texts and gives `track.bin`, `scene.wasm` and `track.d.ts`
  (`packages/moveby-build/src/build.ts`). The shell reads the files and writes the outputs by rename
  (`packages/moveby-build/src/shell.ts`, `writeAtomically`).
- The engine cuts the sheet into equal cells. A cell is `pxWidth / cols` by `pxHeight / rows` whole
  texels (`packages/wasm-engine/src/base/atlas.rs:58`, `grid_cell_uv`). It samples with `NEAREST`
  (`packages/engine-binding/src/utils.ts:177`).
- The page names the cell of an asset with a number (`asset("tree", { cell: 0, … })`,
  `apps/site/samples/quick-start/main.ts`).

### Why it is not enough

The sheet and `atlas.json` are two homes for one fact: the size of the image. A sheet of 2048 px with
`pxWidth: 1024` in `atlas.json` draws the wrong texels, and no tool says so. The author also needs an
image editor to move one sprite into one cell. The sheet in the request has 64 cells. Each change of
one sprite is a manual edit of a 2048 × 2048 image.

---

## Decision

Add an optional `cells` list to `$defs/grid` of `atlas.json`. Each entry is
`{ "cell": <index>, "image": "<path to a PNG, relative to atlas.json>" }`. When a grid has `cells`,
`moveby build` writes a PNG of exactly `pxWidth` × `pxHeight`: `sprites.png` for `sprites`,
`fields.png` for `fields`, in the output folder. Each source image scales to fit its cell, keeps its
aspect, and sits at the bottom centre of the cell. Empty cells stay transparent. A `fields` image must
have the aspect of its cell, because the field pass is opaque. A grid with no `cells` gives the same
outputs as today, byte for byte. The output names are fixed. The cost: a page that wants another name
renames the file after the build.

---

## Architecture

### The data flow

```
  atlas.json ─► readAtlas ─► grid + cells ─┐
  art/*.png  ─► (shell reads bytes) ───────┼─► packGrid ─► RGBA ─► encodePng ─► sprites.png
                                           │     │ per cell: decodePng → fitRect → resample → place
                                           └─► encodeTrack (the 4 grid numbers only) ─► track.bin
```

`packGrid` is a pure function of the grid, the cells and the image bytes. The shell reads the bytes
and writes the result, as it does for the other outputs.

### The fit rule, with numbers

A cell of 256 × 256 px. A source image of 300 × 200 px.

```
  scale = min(256 / 300, 256 / 200) = min(0.853, 1.28) = 0.853
  placed size = round(300 · 0.853) × round(200 · 0.853) = 256 × 171
  placed at x = (256 − 256) / 2 = 0,  y = 256 − 171 = 85      (bottom centre)

  ┌──────── 256 ────────┐
  │     transparent     │ 85
  ├─────────────────────┤
  │   the image, 256×171│ 171
  └─────────────────────┘
```

- **Bottom centre.** The engine draws a sprite as a quad that stands on its base, bottom centre
  (`.claude/ENGINE_FOUNDATIONS.md` §13). An image at the cell bottom stands on the ground in the
  world. The scene sets `y` for an object that floats.
- **Downscale (scale < 1): area average in premultiplied alpha.** A plain average mixes the colour of
  transparent texels into the edge and gives a dark fringe (§12, RTR 4e pp. 207–208). The packer
  multiplies colour by alpha, averages, then divides again.
- **Upscale (scale > 1): nearest texel.** The atlas is sampled with `NEAREST` for the retro look (§12,
  RTR 4e p. 178). Nearest keeps hard pixel edges. The cost: a factor that is not whole gives pixels of
  two widths.
- **A field tile fills its cell.** The field shaders write alpha 1 and keep only `rgb`
  (`packages/engine-binding/src/shaders/field-atlas.frag.glsl:18`). A transparent band in a field cell
  draws black. So the reader refuses a `fields` image whose aspect differs from its cell. The cost: the
  author crops the tile first.

### Options considered

**Where the configuration lives**

| Option | Verdict |
|---|---|
| **A. `cells` in each grid of `atlas.json`** ✅ | One file holds the grid numbers and the cells. The written image has exactly `pxWidth` × `pxHeight`, so the two cannot disagree. Cost: the schema grows, and the site's reference page shows the new keys at its next build. |
| B. A separate `sprites.json` and a new `moveby atlas` command | Lost: two files hold `pxWidth`. They can drift, which is the defect this plan removes. A second command also needs its own watch. |

**How an entry names its place**

| Option | Verdict |
|---|---|
| **A. An explicit `cell` per entry** ✅ | It is the number that the page already writes in `asset(…, { cell })`. Gaps are allowed. Cost: the author picks each number. |
| B. The list order is the cell | Lost: an empty cell needs a placeholder entry, and one insertion moves every later cell. |
| C. Automatic packing | Lost: the page must then learn each cell from a generated map. That is a new output for no gain on a fixed grid. |

**The image codec**

| Option | Verdict |
|---|---|
| **A. A PNG reader and writer on `node:zlib`, in `packages/moveby-build`** ✅ | No dependency. The shell bundles into `bin/moveby.js` as today. Cost: about 300 lines to own and test. Input is 8-bit, not interlaced, colour types 0, 2, 3, 4, 6. Output is PNG only. |
| B. `sharp` | Lost: it is a native module, so the bundle cannot hold it. It becomes the first runtime dependency of `@i7r.tech/moveby`, and each consumer installs libvips even with no `cells`. It also writes `packages/moveby/package.json` (the `packaging` surface). No project in this repository or in interactive-resume uses it. |
| C. WASM codecs (`@jsquash/png`, `@jsquash/webp`) | Lost: several new packages and a WASM start-up under both Node and bun, for the WebP output that the page can get from `cwebp` after the build. |
| D. The Rust `image` crate in the `tooling` flavor | Lost: it grows the one crate (commitment 4) and the tooling export for a build-time job that TypeScript does in a few lines. |

### New codes

| Code | When | Exit |
|---|---|---|
| `ATLAS_CELLS` | A `cell` is outside `cols · rows`. Two entries name one cell. `pxWidth` is not a multiple of `cols`, or `pxHeight` of `rows`. A grid with `cells` has a side past 16384 px (`MAX_SHEET_SIDE`). | 1 |
| `ATLAS_IMAGE` | A named image cannot be read, is not a PNG, or is a PNG form outside option A (16-bit, interlaced). A `fields` image has another aspect than its cell. A cell names a sheet that this build writes. The message says which. | 1 |

A missing image exits `1`, not `2`. The command line does not name it, so it is a fault of the data.
The font file has the same rule (`shell.ts`, `readInputs`, the `FONT_SCHEMA` branch).

---

## Implementation Plan

Record the base first: the `bun test` count, and the three outputs of each site sample. Each phase
compares against that record.

### Phase 1 — the PNG reader and writer

New `packages/moveby-build/src/png.ts`:

- `decodePng(bytes): { width, height, rgba }`. It checks the signature, reads `IHDR`, joins the `IDAT`
  chunks, inflates them with `inflateSync`, and undoes the five row filters. It expands colour types
  0, 2, 3 (with `PLTE` and `tRNS`), 4 and 6 to RGBA. Any other form throws `ATLAS_IMAGE` with the
  reason.
- `encodePng(width, height, rgba): Uint8Array`. It writes `IHDR`, one `IDAT` and `IEND` only: no
  time chunk and no text chunk. Each row has filter 0. Deflate level is 9. The same pixels give the
  same bytes. The cost of filter 0: the sheet is larger than the output of a PNG optimiser. Run one,
  or `cwebp`, after the build when size matters.

Fixtures: small PNGs in `packages/moveby-build/tests/fixtures/png/`, one per colour type and one per
filter, a 16-bit one and an interlaced one. ImageMagick 7, `zopflipng` and ffmpeg make them, and the
head of the test file keeps each command. The test pins their pixel values. The writer never makes
the reader's fixtures.

- **Test gate:** `bun test packages/moveby-build/tests/png.test.mts`. The tests:
  - Each colour-type fixture decodes to its pinned pixels.
  - Each filter fixture decodes to its pinned pixels.
  - `decodePng(encodePng(x))` equals `x`.
  - Two calls of `encodePng` give equal bytes.
  - The 16-bit fixture, the interlaced fixture and a non-PNG file each throw `ATLAS_IMAGE`.
- **Comprehension gate:** "A row has filter byte 4 (Paeth). For the first pixel of that row, which
  three neighbour bytes does `decodePng` read, and which of them are 0?"

### Phase 2 — the schema, the reader checks and the packer

- `atlas.schema.json`: `$defs/grid` gains `cells`, an array of `{ cell, image }` with
  `additionalProperties: false`.
- `readAtlas` checks what the schema cannot: the cell range, a duplicate cell, whole cells. It throws
  `AtlasError("ATLAS_CELLS", path, …)` with the JSON path of the entry.
- New `packages/moveby-build/src/pack.ts`: `fitRect(cellW, cellH, imageW, imageH)` gives the placed
  rectangle. `packGrid(name, grid, images)` gives the RGBA of the sheet. `images` maps each `image`
  path to its bytes.

- **Test gate:** `bun test packages/moveby-build/tests/pack.test.mts`. The tests, on a 2 × 2 grid of
  64 px cells:
  - A 32 × 64 image fills columns 16–47 of its cell.
  - A 128 × 64 image becomes 64 × 32 at the cell bottom.
  - One opaque red texel and one transparent black texel, downscaled by 2, give red (255, 0, 0) with
    alpha 128. A plain average would give (128, 0, 0).
  - A 16 × 16 image upscales by 4 with hard edges.
  - Cell 4, a repeated cell, and `pxWidth: 100` with `cols: 3` each throw `ATLAS_CELLS` at the
    entry's path.
  - A `fields` image of 64 × 32 in a 64 × 64 cell throws `ATLAS_IMAGE`.
  - Empty cells are transparent.
  - `bun test packages/moveby-build` stays green at the base count plus the new tests.
- **Comprehension gate:** "A 64 × 128 image goes into a 256 × 256 sprite cell. Which rectangle does
  `fitRect` return, and which branch of `packGrid` resamples it?"

### Phase 3 — the build writes the sheet

- `build.ts`: `BuildInputs` gains `images`, the bytes of each named image. `BuiltFiles` gains
  `sprites.png` and `fields.png`, each only when its grid has `cells`. `encodeTrack` still gets the
  four grid numbers only.
- `shell.ts`: `readInputs` reads each `image` path, relative to the folder of `atlas.json`. A file it
  cannot read gives `ATLAS_IMAGE` and exit `1`. Each image path joins the `read` list, so `--watch`
  rebuilds when an image changes. The shell writes each sheet with `writeAtomically`, after the
  three outputs of today.
- `diagnostics.ts`: the comment that lists the codes names the two new codes.
- `packages/moveby/README.md` is not changed (Non-goals).

- **Test gate:** `bun test packages/moveby-build/tests/build.test.mts packages/moveby-build/tests/watch.test.mts`.
  The new tests:
  - A build with `cells` writes `sprites.png` at `pxWidth` × `pxHeight`.
  - Two builds give equal bytes.
  - `track.bin` equals the `track.bin` of the same `atlas.json` with no `cells`.
  - A missing image exits `1` with `ATLAS_IMAGE`. The last good `sprites.png` stays.
  - Under `--watch`, a save of one image starts one build.
  - Under `--watch`, a missing image that appears starts one build.

  Then the full gate:
  - `bun run test` is green at the base count plus the new tests.
  - `bun run check-types` is green.
  - `bun run --cwd packages/moveby build` and the package's `bun test` are green. The bin bundles the
    new files and still has no dependency.
  - `bun run --cwd apps/site build` and `bun run --cwd apps/site test` are green, and no file under
    `apps/site/` changed. The reference page reads the schema (decision 113).
- **Comprehension gate:** "`atlas.json` names `art/tiger.png`, and the file is gone. Which function
  stops the build, with which code and exit code, and which `sprites.png` stays on disk?"

---

## Requirements

### Functional

- [x] A grid with `cells` makes `moveby build` write `sprites.png` or `fields.png` in the output folder.
- [x] The sheet is exactly `pxWidth` × `pxHeight` px, RGBA, 8 bits per channel.
- [x] Each image fits its cell, keeps its aspect, and sits at the bottom centre.
- [x] A downscale averages in premultiplied alpha. An upscale takes the nearest texel.
- [x] A cell with no entry is transparent (RGBA 0, 0, 0, 0).
- [x] A bad cell gives `ATLAS_CELLS` at the entry's JSON path. A bad image gives `ATLAS_IMAGE`. Both exit `1`.
- [x] A `fields` image with another aspect than its cell gives `ATLAS_IMAGE`.
- [x] `--watch` rebuilds when a named image changes or appears.
- [x] A grid with no `cells` gives the outputs of today, byte for byte.

### Non-functional

- [x] The same inputs give the same sheet bytes on one runtime.
- [x] No new dependency in any `package.json`.
- [x] The core stays pure: `build` and `packGrid` read no file and write no file.

---

## Non-goals

- **WebP or JPEG.** No reader and no writer. Convert the sheet after the build (`cwebp sprites.png`).
  A WebP codec costs a dependency (Architecture, codec option C).
- **Multi-cell blocks (`cellSpan`).** The engine draws a block of cells for one asset (decision 41).
  This plan puts one image in one cell only. The sheet in the request uses one cell per sprite. A
  later row can add `span` to an entry.
- **A map from asset name to cell.** The page still writes `cell: N`. The `cell` in `atlas.json` is
  the same number.
- **The font atlas.** BMFont tools make the glyph sheet and its JSON together.
- **Per-entry alignment or padding.** Bottom centre is the one rule. An author who wants a margin puts
  it in the source image.
- **Site pages and samples.** The site's reference page shows the new keys by itself (decision 113). A
  guide page or a sample that uses `cells` is a site row. `site` is locked by other rows.
- **The shipped README.** It does not list the keys of `atlas.json`, so it needs no change.

---

## Open Questions

*None.*

---

## Constraints

- **The build core reads and writes no file** (`packages/moveby-build/src/build.ts`, the head
  comment; decision 3). The shell reads the image bytes.
- **Outputs are written by rename** (`shell.ts`, `writeAtomically`; decision 6). A dev server never
  reads half a sheet.
- **No library at run time, and none for convenience** (`CLAUDE.md` §10, commitment 1). This plan adds
  build-time code only, and no dependency.
- **A grid with no `cells` stays byte-identical** (`CLAUDE.md` §10, "Never bless a golden in a plan
  that says byte-identical").
- **The cells are whole texels** (`packages/wasm-engine/src/base/atlas.rs:61`, `grid_cell_uv`).
  `ATLAS_CELLS` refuses a grid with at least one entry that the engine would cut unevenly. An empty
  `cells` list does not get this check, as a grid with no `cells` does not.
- **Build-time input is trusted** (`.claude/ENGINE_FOUNDATIONS.md` §12, "build-time,
  developer-authored input"). A bad image is a diagnostic, not a security fault.
- **Publish the package before the site deploys this schema.** The site's reference page reads the
  workspace `atlas.schema.json`. The site's samples build with the pinned npm `moveby build`. Its
  `$defs/grid` has `additionalProperties: false`, so it refuses `cells`. A deploy before the publish
  documents a key that the site's own command refuses.

---

## References

| Claim | Source | Tier |
|---|---|---|
| The field pass is opaque: it keeps `rgb` and writes alpha 1 | `packages/engine-binding/src/shaders/field-atlas.frag.glsl:18`, `field.frag.glsl:14` | 3 |
| Each filter fixture has its filter byte on every row | `packages/moveby-build/tests/png.test.mts`, `rowFilters` | 3 |
| A sprite is a quad anchored bottom centre that stands on the ground | `.claude/ENGINE_FOUNDATIONS.md` §13 ("anchored bottom-center"); RTR 4e §13.6, pp. 559–560 | 1 (card), 3 (code) |
| Averaging non-premultiplied texels gives a dark fringe | `.claude/ENGINE_FOUNDATIONS.md` §12; RTR 4e §6.6, pp. 207–208 | 1 |
| `NEAREST` gives the intended blocky look | `.claude/ENGINE_FOUNDATIONS.md` §12; RTR 4e p. 178; `packages/engine-binding/src/utils.ts:177` | 1, 3 |
| Cells are whole texels; the UV rect has a ½-texel inset | `packages/wasm-engine/src/base/atlas.rs:58–71` | 3 |
| PNG chunk layout, `IHDR` fields, colour types, the five filters, Paeth | W3C, *Portable Network Graphics (PNG) Specification (Second Edition)*, §5 (datastream), §11.2.2 (`IHDR`), §9 (filtering), §9.4 (Paeth) | 2 |
| The `IDAT` stream is zlib | IETF RFC 1950 (zlib format), RFC 1951 (deflate) | 2 |
| The site's reference page lists every key of the schemas | `apps/site/src/lib/server/schema.ts:1–3`; `apps/site/tests/reference.test.mts`, "every schema key has one row"; decision 113 | 3 |
| A missing file that `atlas.json` names exits `1` | `packages/moveby-build/src/shell.ts`, `readInputs` (the font branch); D43 | 3 |
