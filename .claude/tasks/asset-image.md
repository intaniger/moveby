# Task: asset-image — an asset takes its image while the page runs

<!-- Scheduling state (status · priority · phase · deps · writes): the board,
     .claude/tasks/_library-extraction.md (CLAUDE.md §10). This repository has no _index.md. -->

<!-- Authorship register: ASD-STE100 for the plan prose (CLAUDE.md §5). Identifiers, paths and
     file:line citations stay exact. -->

## Status — latest (2026-12-07)

**Implemented. All three phases built and test-gated in the worktree `.claude/worktrees/asset-image`,
branch `rfc/asset-image` off `main` `4c08bea` (commits `8982986`, `d83eb3d`, `59bbb65`).** T3 + T4 by
Tiger's executive order + T5 WAIVER of 2026-12-07 (§4, R8, citing `CLAUDE.md:167`; OQ = ∅, decision
118). Standing T5 deferral: every phase advanced on its test gate alone, and its comprehension
question is booked into the debt `D` (D90–D92, the board). T8 not fired. The row stops here.

Base, recorded before the first edit: 810 Rust (270 × 3), 315 bun / 0 fail, clippy 0 × 3 flavors,
`.d.ts` `d642230b…` / `06974cae…` / `846e3d93…`, GL goldens `7786fde0…` / `ab914b2f…`, Rust goldens
`9bc980f9…`, shipped core `.wasm` 144 065 B — all equal to the lib-ci record.

**Phase 1 — the engine answers where a block is.** `SceneryAsset::cell_rect` beside
`block_fits_grid`, and `Engine::asset_cell_rect` after `first_asset_outside_grid`. Tests: the two
native ones in `rows_test.rs`, the seam one in `rows_wasm_test.rs`. Gate: `cargo test --test
rows_test cell_rect` 2/2 with this plan's exact numbers; 272 Rust × 3 flavors (270 + 2);
`baseline_test` 6/6, the goldens byte-identical, no bless; clippy 0 × 3 flavors, forced-fresh
verified; both page flavors' `.d.ts` gain exactly the method and its doc, and
`dist-tooling/wasm_engine.d.ts` is byte-identical (`846e3d93…`); `test:wasm` 80 (77 + 1 per leg),
the seam test green in each.

**Phase 2 — the binding writes the cell.** `scaleToSize` in `utils.ts`; `setSceneryAtlas` keeps the
sheet's pixel size; `setCellImage` in `passes/scenery.ts`; `Track.assetIndex` (`@internal`); the code
`SCENE_ASSET_IMAGE`; `Scene.setAssetImage` / `LayeredScene.setAssetImage`. Tests: `asset-image.test.mts`
(9 tests), `texSubImage2D` in the spy's plain calls, the fake engine's `asset_cell_rect`, the new code
in `NOT_FROM_THE_ENGINE`. Gate: `bun test packages/engine-binding` 164 / 0 (155 + 9); the two GL
goldens byte-identical; `check-types` green. The gate caught one defect of mine before it shipped:
under `noUncheckedIndexedAccess`, the rect's destructure typed `number | undefined` — the parts are
now named one by one, each justified by the length guard above.

**Phase 3 — the page's contract.** `stripInternal` in `tsconfig.build.json`; the README section after
the sky image; the type page's three lines (the write type-checks, a number does not, `assetIndex` is
stripped); the smoke's sheet follows its description (8 × 8 cells of 2 px = the 16 × 16 px
`atlas.json` names) and writes the tree's cell from a 2 × 2 pad (magenta top row, cyan bottom row) at
`{ position: 0, time: 0 }`; the `asset()` doc names the new way to change a cell's image. Gate:
`bun run --cwd packages/moveby build`, then `bun test packages/moveby` 160 / 0 (= base). The
declarations against the base: `scene.d.ts` gains `SCENE_ASSET_IMAGE` and `setAssetImage(name:
string, image: TexImageSource): void` (the interface's `///` style emits no JSDoc, as its existing
members); `index.d.ts` byte-identical; `engine/wasm_engine.d.ts` gains exactly Phase 1's method. The
smoke: `vite: ok`, `plain: ok`, `publish: dry-run ok`. Root `bun run test` 324 / 0 (315 + 9, 22
files). `check-types` green. Mutation: the `texSubImage2D` line removed from the binding source and
rebuilt — the smoke failed at the after counts (`magenta: 0, cyan: 0`); restored and rebuilt clean.

**Measured:** the smoke's counts, both projects: before 0 / 0, after 138 / 138, the pad's top row 298
above its bottom row 297 (GL rows, 0 at the bottom).

**Departures, each the plan's own words against the tree:**
1. The query's type is `Uint32Array`, not `number[]`: wasm-bindgen maps `Vec<u32>` to `Uint32Array`,
   as it maps `layers()`'s `Vec<u8>` to `Uint8Array` and `depth_bounds()`'s `Vec<f32>` to
   `Float32Array`. The binding consumes it the same way.
2. `dist/scene-module.d.ts` is not byte-identical: Phase 3's own item 5 corrects the `asset()` doc,
   and tsc emits doc comments. The file gains exactly that one hunk.
3. The two real-engine tests encode the guide track by the fixture's recipe with `pxWidth: 128` —
   8 × 8 cells of 16 px, the geometry the gates name ("through a sheet of 128 × 128"; the sweep's
   `≤ 128`). The committed fixture's own grid describes a 16 px sheet, against which a 128 × 128
   sheet would be refused.

---

## Summary

Today a page gives an asset its cell at the load. After that nothing changes the cell's pixels. A page
that has an image only while it runs, like a drawing a visitor makes on a canvas, cannot show it. This
plan adds `scene.setAssetImage(name, image)`. It writes the image into the cell block of the asset
`name`, on the scenery sheet the GPU already holds. The scene declares the asset and its objects at the
build, as today. The costs: the engine gains one query, the image is true on screen only when its shape
is the card's shape, and the scene must name each such asset before the page runs.

---

## Context

### The words in this plan

| Word | Meaning here |
|------|--------------|
| asset | one look the page gives a scene: a name, a cell block of the scenery sheet, a size |
| record | the object `asset()` returns: `cell`, `cols`, `rows`, `width`, `height` |
| sheet | the scenery atlas image, one WebGL texture (`scenery({ atlas })`) |
| cell | one square of the sheet's grid |
| block | the cells one asset covers: `cols × rows` from its `cell` |
| card | the billboard the engine draws for an object |
| image | what the page gives at run time: a `TexImageSource` |
| write | `texSubImage2D`: new texels into a part of the sheet |
| upload | `texImage2D`: a whole image into a texture |

### What exists today

An asset has three parts, and each one is fixed before the first frame:

```
  BUILD                      LOAD  (loadTrack)                       THE ENGINE, after construction
  ─────                      ────────────────                       ──────────────────────────────
  scene.moveby               asset("drawing", {                     the asset table: cell + block span
    using { moveby {           cell: 9, cols: 2, rows: 1,           (SceneryAsset, decision 77)
      asset { drawing } } }    width: 4, height: 2 })  ──► Rows ──► the value block: width, height
    object board =                                                 (read once from the record)
      image(moveby.asset.drawing)                               the atlas grid of the track (AtlasGrid)
      { x, y, z, yaw, pitch, roll, scale, origin_x, origin_y }
```

`loadTrack` checks the records and fills a `Rows` object (`scene-module.ts:524-548`, `:720-736`). The
engine keeps each asset as its cell and its block span (`rows.rs:34-39`), and the grid of the sheet
(`layers/scenery/schema.rs:103-112`).

The page then uploads **one** sheet: `scenery({ atlas })` (`scene.ts:93-97`). The scenery pass draws
every card from that one texture, in one draw call (`passes/scenery.ts:191-193`, `:223-231`). The
engine finds a block's place on the sheet with `grid_cell_uv` (`layers/scenery.rs:165-167`,
`base/atlas.rs:58-72`):

```
  the sheet: 8 × 8 cells of 256 px, so 2048 × 2048 px     texels: x to the right, y DOWN from the top

    x 0       256      512      768      2048
   y 0 ┌───────┬───────┬───────┬───────┬─────  ─┐
       │   0   │   1   │   2   │   3   │   …    │   cell numbers: row by row, from the top left
       ├───────┼───────┼───────┼───────┼─────  ─┤
   256 │   8   │███████│███████│  11   │   …    │   asset "drawing": cell 9, a block of 2 × 1
       │       │███████│███████│       │        │   it covers cells 9 and 10
       ├───────┼───────┼───────┼───────┼─────  ─┤ 512   its rectangle: x 256, y 256, 512 × 256 texels
       │  16   │  17   │  18   │  19   │   …    │
       …
  2048 └───────┴───────┴───────┴───────┴─────  ─┘
```

`LayeredScene` gives a page three things after its construction: `draw`, `reset` and `ready`
(`scene.ts:230-246`). The passes are private (`scene.ts:251-261`). An image reaches a pass at two times
only: in the constructor, and when a URL arrives (`scene.ts:301-310`, `:329-337`). `uploadGridAtlas`
uploads a whole image (`utils.ts:167-180`). No code of the binding writes into a texture: `grep -rn
texSubImage2D packages/` gives zero hits.

### The decisions that hold an asset still

Decision 77: "An asset's `cell`, `cols` and `rows` are read once, at construction. No method changes them
later." The design study of 2026-11-29 named its first objective "let an asset programmable and dynamic
at runtime" (`.claude/research/asset-binding-design-20261129.md`). After decision 77 an asset is fully
fixed after the load. Its pixels are fixed too. They are the sheet's.

### A cell can wait for the page

`atlas.schema.json` says of a cell: "A cell with no entry is transparent." (`atlas.schema.json:37`).
The build asks only that `atlas.json` holds `sprites` when the scene binds an asset
(`packages/moveby-build/src/build.ts:186-200`). So a scene can bind an asset whose cell no build-time
image fills. An image that arrives later needs no change to the build. A cell stays transparent, so its
object draws nothing until the first write: the fragment shader has no `discard`, and the blend is
`SRC_ALPHA, ONE_MINUS_SRC_ALPHA` (`shaders/scenery.frag.glsl`, `passes/scenery.ts:219-221`).

### Found while reading

The smoke builds a sheet of 8 × 8 cells of 16 px, so 128 × 128 px
(`packages/moveby/scripts/smoke.mts:279`). Its `atlas.json` says `"pxWidth": 16, "pxHeight": 16`
(`packages/moveby/fixtures/atlas.json`). So that sheet is not the pixel size its grid names. Nothing
refuses this today. Only the half-texel inset reads the described size (`base/atlas.rs:61-70`). This
plan does not change that for a page. Its write refuses such a sheet (Decision).

### Why it is not enough

A page can compose the sheet before `createScene`. It draws the base sheet and the drawing into one
canvas, and gives that canvas. That fails in three ways:

1. After `createScene` no path reaches the sheet. The page cannot show a drawing that a visitor makes
   later.
2. A URL sheet is not the page's pixels. The library fetched it. The page must fetch it and decode it
   again to compose it.
3. Each change uploads the whole sheet again. A 2048 × 2048 RGBA sheet is 2048 × 2048 × 4 B, 16 MiB.
   `setSceneryAtlas` makes a new texture at each call, and no code deletes one: `grep -rn deleteTexture
   packages/` gives zero hits. A second upload leaks the first texture.

---

## Decision

```ts
scene.setAssetImage(name: string, image: TexImageSource): void
```

`setAssetImage` writes `image` into the cell block of the asset `name`, on the scenery sheet the GPU
already holds. The write makes three GL calls. Two name the texture. `texSubImage2D` writes the texels.
The next `scene.draw` shows the image on every object that binds the asset. The scene declares the asset
and its objects at the build, as today. The page gives the record at the load, as today. The page gives
the image at any time after the sheet is uploaded. The engine gains one query: where a block is on the
sheet. No shader changes. No draw call is added. No record changes, so decision 77 holds.

The page's code:

```ts
// scene.moveby — the scene declares the asset and the object that shows it
// using { moveby { asset { drawing } } }
// object board = image(moveby.asset.drawing) { x = -6, y = 1, z = 25, … }

const track = await loadTrack(trackBytes, sceneBytes, {
  assets: [asset("drawing", { cell: 9, cols: 2, rows: 1, width: 4, height: 2 })],
});
const scene = createScene(canvas, track, [backdrop(), road(), scenery({ atlas: "/sprites.png" })]);
await scene.ready; // a URL sheet: the write needs the sheet

const pad = document.querySelector<HTMLCanvasElement>("canvas.pad")!;
pad.addEventListener("pointerup", () => scene.setAssetImage("drawing", pad));
```

### The choices this plan makes itself

The owner can reverse each one.

| Choice | Cost | The option that lost, and why |
|--------|------|-------------------------------|
| **The scene declares the asset and its objects. The page gives the image.** | The scene names each one before the page runs. The build fixes their count. The load fixes the cell (decision 77). | Page-placed objects at run time lost: the owner picked (a) on 2026-12-07 (decision 118). They need a larger plan. |
| **Write into the sheet the GPU holds.** | The sheet must be the pixel size of its grid. | A second texture needs a sheet id on each vertex: the stride grows from 5 floats, the emit, the shader and every golden change. The page-composed sheet loses for the three reasons in Context. |
| **The page names the asset.** | The binding finds the name's index before it asks the engine. | A cell index or a record makes a typo silent: the write lands in another asset's block. The name is the scene's binding key (decision 65), and an unknown name is loud everywhere else (`SCENE_ASSET`). |
| **The image fills the block. The library scales it to the block's pixel size.** | The block stretches onto the card, as every block does. So the image is true on screen only when its shape is the record's `width:height`. | *Fit, keep the shape, sit at the bottom* is the build's rule for a sprite, so a sprite stands on its card's foot (`packages/moveby-build/src/pack.ts:19-21`). A page's image is the whole look of its card. *Refuse another size* makes the page scale and know the block's pixel size. |
| **One code: `SCENE_ASSET_IMAGE`.** | Six refusals share one code. The message names the case. | One code per reason adds five codes. A page cannot recover from any of the six. It corrects its call. |
| **Refuse before the sheet is uploaded. Do not buffer.** | A page with a URL sheet awaits `scene.ready` first. | A buffered write must run after the sheet's own upload, or that upload erases it. That is an order to keep, for a case `scene.ready` already names (decision 102). |
| **The sheet must be the pixel size of its grid.** | The write refuses the smoke's own sheet, so the smoke changes (Phase 3). | *Compute in the real sheet's texels* gives a block two rectangles: the engine's inset uses the described size, the write would use the real one. |
| **Synchronous. An image only.** | A page with a PNG `Blob` makes an image first: `createImageBitmap(blob)`. | A URL or a `Blob` needs a decode, and a decode is asynchronous. The library reads texels. It needs no PNG. |
| **The name `setAssetImage`.** | Four words. | `paint` is the verb beside it on a drawing page: a page paints on a pad, and two names of one idiom read alike at a glance (`feedback_api_name_must_not_echo_caller_idiom`). `setAsset` says it sets the record. |
| **An `ImageData` must have the block's own pixel size.** | A page with a larger `ImageData` draws it into a canvas first. | `drawImage` takes no `ImageData` (HTML §4.12.5.1, `CanvasImageSource`). TS's `TexImageSource` has one (`lib.dom.d.ts:39229`). |
| **Smoothing quality `"high"` on the scale.** | It is a hint. The browser picks the algorithm. Not measured. | The default is `"low"` (HTML §4.12.5.1, `CanvasImageSmoothing`). A thin stroke loses less with `"high"`. |
| **The binding's seam `assetIndex` is not the package's.** | One flag in the package's build: `stripInternal`. | A public `track.assetIndex(name)` is one more method that no page calls. |

---

## Architecture

### Where the write goes, and why no frame changes

The write changes texels of a texture that exists. It makes no texture, no program and no buffer. The
frame path does not know about it: the card samples the same UV rect as before, and reads new texels.
So the two GL goldens stay byte for byte, and no Rust golden moves.

```
  page                       LayeredScene                        SceneryPass                       GL
  ────                       ────────────                        ───────────                       ──
  scene.setAssetImage(   →   no track? ───────────────────────────────────────────────────────────►  SCENE_ASSET_IMAGE
    "drawing", pad)          index = track.assetIndex("drawing")   (−1 → the same code)
                            scenery.setCellImage(index, pad)  →   no sheet yet? ───────────────────►  the same code
                                                                  rect = engine.asset_cell_rect(index)
                                                                  sheet ≠ the grid's pixel size? ───►  the same code
                                                                  image 0 × 0? ImageData of another size? ►  the same code
                                                                  source = scaleToSize(image, w, h)
                                                                  activeTexture(TEXTURE0)
                                                                  bindTexture(TEXTURE_2D, the sheet)
                                                                  texSubImage2D(…, 0, x, y, RGBA, UNSIGNED_BYTE, source)
  scene.draw({ … })       →   as today: the card samples the new texels
```

### The options considered

| Option | Verdict | Why |
|--------|---------|-----|
| **A. Write into the scenery sheet the GPU holds** | **chosen** | No new texture, shader, vertex layout or draw call. The GL goldens stay. The engine's geometry is untouched. |
| B. A texture for each run-time image, on a second sampler unit | rejected | Each vertex must say which sheet it samples. The scenery stride grows from 5 floats (`passes/scenery.ts:29-33`). The emit, the shader and the Rust goldens change. |
| C. Two draws: the sheet, then the run-time textures | rejected | The engine must group the cards by sheet, as the field groups its spans. One draw call for each run-time image. |
| D. The page composes the whole sheet | rejected | Context: no path after `createScene`, a URL sheet is not the page's, and each change is a whole upload. |
| E. The page places new objects at run time | rejected (OQ1 (a), 2026-12-07) | The owner picked (a): the scene declares the asset and its object. A guestbook, where each note is a new card, is its own plan. |
| F. The image in the track file | rejected | The track file is built before the page runs. The page gives images (decision 102). |

### The rectangle, as the engine computes it

The engine owns the grid. So the engine answers where a block is. The binding does not compute it, and
the page does not give it. One home, beside `block_fits_grid` (`layers/scenery/schema.rs:65-84`):

```rust
// SceneryAsset::cell_rect(&self, atlas) -> [x, y, width, height], in texels of the grid's own sheet
let col = u32::from(self.cell) % atlas.cols;
let row = u32::from(self.cell) / atlas.cols;
let cell_px_x = atlas.px_width / atlas.cols;
let cell_px_y = atlas.px_height / atlas.rows;
[col * cell_px_x, row * cell_px_y, self.cell_span[0] * cell_px_x, self.cell_span[1] * cell_px_y]
```

Small numbers, the test grid of `rows_test.rs`: 2 × 2 cells on a 64 px sheet (`tests/rows_test.rs:18-23`):

```
  cell 1, a block of 1 × 2        col = 1 % 2 = 1      row = 1 / 2 = 0      cell = 64 / 2 = 32 px
                                  x = 1 × 32 = 32      y = 0 × 32 = 0       32 × 64 texels
```

The engine's query is this plan's Phase 1. It is not a row of its own: this plan is its only caller
(`feedback_consumer_row_owns_its_engine_change`).

```rust
// Engine::asset_cell_rect(&self, asset: u32) -> Vec<u32>
// [x, y, width, height, px_width, px_height]: the block's rectangle, then the pixel size of the grid.
// Empty when the track has no scenery layer, or `asset` is past the asset table.
```

**Why the query returns the grid's pixel size.** The binding holds the real sheet's size, from the
image (`pixelSize`, `utils.ts:46-51`). Only the engine holds the described size. The write is right only
when the two are equal. So the binding compares them, and names both in its refusal.

**Why the write cannot run over a neighbour.** The rectangle comes from an engine that was built. O1
made each cell a whole number of texels, and O12 made each block fit the grid
(`layers/scenery/schema.rs:163-168`, `:237-244`). So `x + width ≤ px_width` and `y + height ≤ px_height`
hold by construction. The binding refuses a sheet of another size before the write. A test sweeps every
block that fits a grid and pins the two inequalities.

**Why the write needs `scaleToSize`.** `texSubImage2D` takes the source's own width and height (WebGL
1.0, "Texture Upload Width and Height"). A 600 × 400 canvas written at a 16 × 16 block's corner is a
600 × 400-texel write. It runs over the block and over the cells beside it, with no error. So the source
is always a canvas of the block's own size, or the image itself when its size already is the block's.

### The texture contract (Foundations §12 RFC hook)

| §12 item | This plan |
|----------|-----------|
| (1) geometry | No change. One sheet, the grid of `atlas.json`. The write covers whole cells of it. |
| (2) mipmaps | None, as the sheet. The write accepts the sheet's minification aliasing for its block too. |
| (3) filter pair | No change: `NEAREST` for `MAG` and `MIN` (`utils.ts:177-178`). |
| (4) premultiplication | Straight, as the sheet. The write sets `UNPACK_PREMULTIPLY_ALPHA_WEBGL` to nothing. Its initial value is false (WebGL 1.0, "Pixel Storage Parameters"). The blend stays `SRC_ALPHA, ONE_MINUS_SRC_ALPHA` (`passes/scenery.ts:220`). An `ImageBitmap` ignores the three parameters (the same section). |
| (5) y-flip | None. The source's first pixel is its upper-left corner (WebGL 1.0, `texSubImage2D`). The engine's `v = 0` is the sheet's top row (`base/atlas.rs:47`), and the card's top corners carry it (`layers/scenery.rs:494-500`). So an upright drawing stays upright. |

Two more facts of the same spec section, because they are easy to get wrong:

- **The type must match.** "`type` passed to `texSubImage2D` must match the type used to originally
  define the texture" (WebGL 1.0, "Texture Type in TexSubImage2D Calls"). `uploadGridAtlas` uses
  `RGBA` and `UNSIGNED_BYTE` (`utils.ts:174`). The write uses the same two.
- **The colour space conversion is the browser's default.** The initial value of
  `UNPACK_COLORSPACE_CONVERSION_WEBGL` is `BROWSER_DEFAULT_WEBGL`. The write sets no parameter, so the
  browser's default conversion applies to it, as it applies to the sheet's own upload.

The spec names this use of the call: a resource made "to reserve space for a texture … which is then
modified using texSubImage" (WebGL 1.0, "Resource Restrictions").

### The GL state the write touches

The write makes texture unit 0 active and binds the sheet there. It leaves both so. This is safe inside
the library: each pass that samples a texture makes unit 0 active and binds its own texture before it
draws (`passes/scenery.ts:223-224`, `passes/text.ts:215-216`, `passes/field.ts:318-351`,
`passes/backdrop.ts:183-184`). The road pass and the sky pass sample no texture. A page that draws with
its own passes states its unit the same way. The write sets no pixel-store parameter. The backdrop pass
resets the one it sets (`passes/backdrop.ts:101-105`).

A fault the browser throws crosses as itself, not as a `MovebyError`. One case: a canvas that is not
origin-clean. WebGL throws a `SECURITY_ERR` for it (WebGL 1.0, "Origin Restrictions").

---

## Implementation Plan

Record the base first: the counts of root `bun run test` (the Rust tests in three flavors, then the bun
tests), clippy in three flavors, the two `.d.ts` digests, the two GL goldens' digests, and the Rust
goldens' digests. Each phase compares against that record. No phase blesses a golden.

### Phase 1 — the engine answers where a block is

1. `layers/scenery/schema.rs`: add `cell_rect` to `impl SceneryAsset`, beside `block_fits_grid`
   (`:65-84`). It is a pure function of `(self, atlas)`. Its preconditions are those of `grid_cell_uv`
   (`base/atlas.rs:54-57`): O1 and O12 ran.
2. `engine.rs`: add `asset_cell_rect` to the `#[wasm_bindgen] impl Engine`, after
   `first_asset_outside_grid` (`:233-242`). It reads the scenery layer's config and returns six
   numbers, or an empty list. The method lands in the full flavor and the lean flavor, as every
   render/ride export does (Foundations §6 RFC hook). The tooling flavor exports `encode_track_bytes`
   only, so its `.d.ts` does not change. The method is not on the frame path: a `Vec` is the `layers()`
   idiom for a query a page makes once (`engine.rs:247-261`).
3. `tests/rows_test.rs`: the two tests below, on the 2 × 2 grid of 64 px.
4. `tests/rows_wasm_test.rs`: the query across the seam.

- **Test gate (objective):**
  - `cargo test --test rows_test cell_rect` (in `packages/wasm-engine`) ›
    `cell_rect_is_the_block_in_texels_of_the_sheet`: cell 1 with a block of 1 × 1 gives `[32, 0, 32,
    32]`. Cell 0 with a block of 2 × 2 gives `[0, 0, 64, 64]`. Cell 1 with a block of 1 × 2 gives
    `[32, 0, 32, 64]`.
  - The same command › `asset_cell_rect_is_empty_past_the_table_and_without_a_scenery_layer`: an
    engine with one asset answers six numbers for index 0 and an empty list for index 1. An engine with
    no SCENERY section answers an empty list.
  - `cargo test`, `cargo test --no-default-features` and `cargo test --no-default-features --features
    tooling` (in `packages/wasm-engine`): green, base count plus the new tests.
  - `cargo test --test baseline_test` (in `packages/wasm-engine`): green, and the golden files are
    byte-identical to the base. No bless.
  - `cargo clippy` in the three flavors: no new warning.
  - `bun run --cwd packages/wasm-engine build:stable`, then `diff` of `dist/wasm_engine.d.ts` and of
    `dist-core/wasm_engine.d.ts` against the base: each gains exactly `asset_cell_rect(asset: number):
    number[]` and its doc comment. `dist-tooling/wasm_engine.d.ts` is byte-identical to the base.
  - `bun run --cwd packages/wasm-engine test:wasm` › `asset_cell_rect_crosses_the_seam_as_numbers_or_an_empty_list`:
    green in the full flavor and the lean flavor. The other tests of the three legs stay at the base count.
- **Comprehension gate (subjective):** "The grid is 2 × 2 cells of 32 px. The asset is cell 1 with a
  block of 1 × 2. Which four numbers does `cell_rect` return, and which line puts the block in the
  second column?"

### Phase 2 — the binding writes the cell

1. `utils.ts`: `scaleToSize(image, width, height)`. It returns `image` when its pixel size already is
   `width × height`. If not, it makes a canvas of that size, sets `imageSmoothingQuality` to `"high"`,
   draws the image over the whole canvas, and returns the canvas.
2. `passes/scenery.ts`: `setSceneryAtlas` keeps the sheet's pixel size. `setCellImage(asset, image,
   code, message)` does the steps of the Architecture diagram. It tells an `ImageData` by its `data`
   array. It throws `MovebyError(code, …)` with the case in the parentheses. The scene gives the code
   and the message, as it does for the sky image (`scene.ts:277-278`): the pass cannot import
   `SCENE_ERRORS` without a cycle.
3. `scene-module.ts`: `Track.assetIndex(name)` gives the name's index in the engine's asset table
   (`GatherPlan.assets`, `:234-236`), or −1. Its JSDoc says `@internal`.
4. `scene.ts`: `SCENE_ERRORS.SCENE_ASSET_IMAGE`, with the message "An asset's image was not written into
   the scenery sheet." `Scene` gains `setAssetImage` (`:230-246`). `LayeredScene.setAssetImage` refuses
   a scene over an engine alone, finds the index, refuses −1, and calls the pass.
5. Tests. `tests/recording-gl.mts`: `texSubImage2D` joins `PLAIN_CALLS` (`:46-51`).
   `tests/fake-engine.mts`: the fake engine gains `asset_cell_rect`. A new `tests/asset-image.test.mts`
   holds the tests below. The scale test gives bun a stand-in `document`: its canvas records the
   `drawImage` call. `tests/errors.test.mts`: the new code joins `NOT_FROM_THE_ENGINE` (`:19-26`).

- **Test gate (objective):** `bun test packages/engine-binding`, after `build:stable` once. Base count
  plus these tests, all in `asset-image.test.mts` unless named:
  - "writes the image into the block of the asset, on the sheet the pass holds": the spy's lines for the
    write are exactly `activeTexture(33984)`, then `bindTexture(3553, texture<scenery-atlas>)`, then
    `texSubImage2D(3553, 0, 256, 256, 6408, 5121, handwriting)`.
  - "makes no other GL call": no `texImage2D`, `texParameteri`, `pixelStorei` or `drawElements` comes
    from the write.
  - "an image of the block's own size is the source GL receives": the source of the recorded call is the
    same object the page gave.
  - "an image of another size reaches GL through a canvas of the block's size": a 600 × 400 image and a
    256 × 256 block. The source is 256 × 256, and the stand-in context got one `drawImage` with that
    rectangle.
  - "an ImageData of another size than the block is refused. One of the block's size is written as it
    is."
  - "a frame after the write makes the calls of a frame before it": two frames at one position, the
    write between them. The second frame's lines equal the first frame's lines.
  - "refuses before any GL call, each with SCENE_ASSET_IMAGE and its case": a scene over an engine alone.
    An unknown name. A URL sheet before it arrives (the `stubNetwork` of `scene-atlas.test.mts:36-52`).
    An image of 0 × 0. An `ImageData` of another size. A sheet of 128 × 128 against a grid of 2048 × 2048:
    the message names both sizes. The spy holds no call from the write in each case.
  - "the rectangle comes from the engine": the real engine, the guide track (8 × 8 cells of 16 px,
    `tests/scene-fixtures.mts:58-68`) and its tree (cell 0). The write is `texSubImage2D(3553, 0, 0, 0,
    6408, 5121, …)` through a sheet of 128 × 128. Through a sheet of 256 × 256 it gets `SCENE_ASSET_IMAGE`.
  - "the rectangle of every block that fits the grid lies inside the sheet": the real engine, built by
    `Engine.from_config_bytes_with_rows` over the guide track. It holds one asset for each block of the
    8 × 8 grid that fits: each cell 0 to 63, with each span of 1 × 1, 2 × 1, 1 × 2 and 2 × 2 that stays
    inside the grid. For every one: `x + width ≤ 128` and `y + height ≤ 128`.
  - `scene-gl.test.mts` › "GL golden: every layer" and "equals the log of the base commit": green, the
    golden files unchanged.
  - `scene-draw.test.mts` › "a thousand frames create no GL store, texture or program, and the glue never
    calls `__wbindgen_malloc`": green.
  - `errors.test.mts`: green with the new code.
  - `bun run check-types`: green at the base's state.
- **Comprehension gate (subjective):** "The drawing canvas is 600 × 400 and the block is 16 × 16 texels.
  Which object does `texSubImage2D` get as its source? What runs over the block's edge if
  `scaleToSize` returns the canvas as it is?"

### Phase 3 — the page's contract: the docs, the types, the smoke

1. `packages/moveby/tsconfig.build.json`: `"stripInternal": true`. Then the package's declarations do
   not carry `Track.assetIndex`.
2. `packages/moveby/README.md`: a section "An image for an asset while the page runs", after the sky
   image. It shows the page's code of the Decision. It says: the scene declares the asset and its
   objects. The cell is transparent until the first write. Await `scene.ready` before the write when the
   sheet is a URL. The image fills the block, so give the record the image's shape. The cell samples
   `NEAREST`, so a small cell draws blocky when its card is large on the canvas.
3. `packages/moveby/tests/types/page.ts`: `scene.setAssetImage("tree", sheet)` type-checks. A number
   for the name does not (`@ts-expect-error`). `track.assetIndex` is not in the package
   (`@ts-expect-error`).
4. `packages/moveby/scripts/smoke.mts`:
   - The sheet follows its description. `spritesSheet` builds from the `sprites` it copies: `cols`
     cells across, `pxWidth / cols` pixels each. So the sheet is the 16 × 16 px its grid names.
   - The page writes the tree's cell from a canvas. The canvas is 2 × 2 px: its top row magenta
     `[255, 0, 255]`, its bottom row cyan `[0, 255, 255]`. Then it draws at `{ position: 0, time: 0 }`,
     where the tree stands 20 m ahead of the eye (`tests/scene-draw.test.mts:318`), and the sign is
     still transparent (`packages/moveby/fixtures/main.moveby:16`, `:21`).
   - The page reads the whole canvas in the same task as that draw. It posts four counts: magenta and
     cyan before the write, and after it.
   - `accept` needs: 0 before, and at least 100 of each after. And the lowest magenta row is above the
     highest cyan row.
5. Correct the comments the change makes incomplete: the doc of `asset()` (`scene-module.ts:444-448`)
   names the new way to change a cell's image. The doc of `setSceneryAtlas`
   (`passes/scenery.ts:171-174`) says it keeps the sheet's size.

- **Test gate (objective):**
  - `bun run --cwd packages/moveby build`, then `bun test packages/moveby`: green. `types.test.mts` ›
    "the tarball's types check a page that imports every export" is green with the new lines.
  - `diff` of the package's declarations against the base: `dist/scene.d.ts` (the `Scene` interface)
    gains exactly `setAssetImage(name: string, image: TexImageSource): void` and its doc comment.
    `dist/index.d.ts` and `dist/scene-module.d.ts` are byte-identical to the base.
    `dist/engine/wasm_engine.d.ts` gains exactly the method of Phase 1.
  - `bun run packages/moveby/scripts/smoke.mts`: `vite: ok`, `plain: ok`, `publish: dry-run ok`. The
    build records the two measured counts in this section.
  - Root `bun run test`: green, base count plus the new tests. `bun run check-types`: green.
  - Mutation check, not committed: remove the `texSubImage2D` line from the built bundle's source and
    build again. The smoke fails at the after counts.
- **Comprehension gate (subjective):** "The canvas's top row is magenta and its bottom row is cyan.
  Which colour is higher on the scene's canvas? Name the two facts that make it so."

---

## Requirements

### Functional

- [ ] `scene.setAssetImage(name, image)` writes `image` into the cell block of the asset `name`. The
      next `scene.draw` shows it on every object that binds the asset.
- [ ] An image of the block's own pixel size is the source GL receives.
- [ ] An image of another size reaches GL through a canvas of the block's pixel size.
- [ ] The write refuses an `ImageData` of another size than the block.
- [ ] The write refuses an image of 0 × 0.
- [ ] The write makes exactly three GL calls: `activeTexture(TEXTURE0)`, `bindTexture(TEXTURE_2D,
      <the sheet>)`, `texSubImage2D(TEXTURE_2D, 0, x, y, RGBA, UNSIGNED_BYTE, source)`.
- [ ] The write sets no pixel-store parameter and no texture parameter.
- [ ] A frame after a write makes the same GL calls as a frame before it.
- [ ] The top row of the image is the top row of the block, and the top of the card.
- [ ] A second write to one asset replaces the first.
- [ ] Six refusals, each a `MovebyError` with the code `SCENE_ASSET_IMAGE`, each before any GL call of
      the write, each naming its case: a scene over an engine alone, an unknown name, a sheet not
      uploaded, an image of 0 × 0, an `ImageData` of another size, a sheet of another pixel size than
      its grid.

### Non-functional

- [ ] No new texture, program, buffer or draw call.
- [ ] `scene.draw` allocates no JS memory per frame, as before (`frame-static-memory`).
- [ ] The write is not on the frame path. It makes one engine query and, when the sizes differ, one
      canvas. This plan makes no frame-time claim. Nothing is measured.
- [ ] The write sends `width × height × 4` bytes to the GPU.
- [ ] The page flavors' `.d.ts` gain exactly one engine member. The tooling flavor's `.d.ts` does not
      change.
- [ ] The package's declarations gain exactly one member: `Scene.setAssetImage`.

---

## Non-goals

- **The page does not place new objects at run time.** OQ1 (b) lost on 2026-12-07 (decision 118). The
  engine sizes its stores at construction, and one `$fill` a frame carries every value. A guestbook
  needs its own plan.
- **No change to a record.** `cell`, `cols`, `rows`, `width` and `height` stay read once (decision 77).
- **No URL or `Blob` form.** A decode is asynchronous. The page makes an image with `createImageBitmap`.
- **No field atlas and no glyph sheet.** They are not assets. The field atlas has no page record, and
  the glyph sheet is the font's.
- **No sky image at run time.** `BackdropPass.setSkyImage` is the same seam. It waits for a page that
  asks.
- **No change to the build.** A cell with no entry is already transparent (`atlas.schema.json:37`).
- **No change for a page that never writes a cell.** A sheet of another pixel size than its grid stays
  accepted, as today (Context, "Found while reading").
- **No site page.** The site pins a published version. The site's API test lists the package's exports,
  not the members of a class (`apps/site/tests/api.test.mts:34-47`), so no site test changes.
- **No frame-time or quality claim.** The scale quality is a hint. Nothing is measured.

---

## Open Questions

*None.* OQ1 was the one open question. The owner answered it on 2026-12-07: **(a)**, the shape this plan
already has. The answer is in the Decision (the first row) and in the Non-goals. Decision 118 records
it.

---

## Constraints

- Decision 77 holds: no method changes a record.
- The output stays a function of the track, the player state and the sheet's texels. The write is
  outside the frame, and no clock enters it (`PRINCIPLES.md` §11; CLAUDE.md §10, commitment 3).
- Raw WebGL, no graphics library (CLAUDE.md §10, commitment 1).
- A refusal makes no GL call. `createScene` checks every input before it touches the canvas
  (`scene.ts:106`), and the write checks before its first call.
- A GL fault is never silent (`PRINCIPLES.md` §7). The write checks every case that GL would answer
  with an error flag or with a wrong texel.
- `scene-gl.test.mts` › "GL golden: every layer" and "equals the log of the base commit" stay green
  with no new fixture. The Rust goldens of `lib-baseline-gate` stay byte-identical, with no bless.
- After a change to `#[wasm_bindgen]`-exported code, diff both page flavors' `.d.ts` against the base
  (`.claude/DO_AND_DONTS.md`).
- `scene.draw` allocates no JS memory per frame (`frame-static-memory`).
- A texture claim in this plan follows Foundations §12. No claim comes from memory.
- No write in `~/works/ride`. No site file changes.
- `scenery()` stays optional (`feedback_composable_means_every_layer_optional`).

---

## References

| Topic | Source |
|-------|--------|
| The asset record, `asset()`, read once at load | Tier 3: `packages/engine-binding/src/scene-module.ts:431-461`; `~/works/interactive-resume/docs/engine-library/10-decisions.md` rows 41, 65, 77 |
| One `$fill` a frame carries every value | Tier 3: same file, row 42 |
| A URL image uploads when it arrives, and `scene.ready` | Tier 3: same file, row 102; `packages/engine-binding/src/scene.ts:321-337` |
| The design study's first objective | Tier 3: `.claude/research/asset-binding-design-20261129.md`, "The requirements, Tiger's words" |
| The asset table, the grid, O1 and O12 | Tier 3: `packages/wasm-engine/src/layers/scenery/schema.rs:56-84`, `:103-112`, `:163-168`, `:237-244`; `packages/wasm-engine/src/rows.rs:34-39` |
| The placed card's UV rect, and which corner carries the top | Tier 3: `packages/wasm-engine/src/layers/scenery.rs:165-167`, `:494-500`; `packages/wasm-engine/src/base/atlas.rs:46-72` |
| The stores sized at construction | Tier 3: `packages/wasm-engine/src/engine.rs:51-58`; `packages/wasm-engine/src/layers/scenery.rs:16-28` |
| The scenery pass: one texture, one draw, the blend | Tier 3: `packages/engine-binding/src/passes/scenery.ts:175-239`; `packages/engine-binding/src/shaders/scenery.frag.glsl` |
| The sheet's upload recipe | Tier 3: `packages/engine-binding/src/utils.ts:46-51`, `:167-180` |
| A cell with no entry is transparent. The build's fit rule for a sprite | Tier 3: `packages/moveby-build/atlas.schema.json:37`; `packages/moveby-build/src/build.ts:186-200`; `packages/moveby-build/src/pack.ts:19-21` |
| The smoke's sheet and its description | Tier 3: `packages/moveby/scripts/smoke.mts:73-81`, `:279`; `packages/moveby/fixtures/atlas.json` |
| The scene's syntax the pinned compiler takes | Tier 3: `packages/moveby/fixtures/main.moveby:2`, `:9-13`; `apps/site/samples/quick-start/scene.moveby:6`, `:13-17` |
| The frame's allocation gate | Tier 3: `packages/engine-binding/tests/scene-draw.test.mts:427-468` |
| The texture contract and the RFC hook | Tier 3: `.claude/ENGINE_FOUNDATIONS.md` §12; the flavor rule of §6 |
| `texSubImage2D` updates a sub-rectangle of the bound texture. Its first source pixel is the upper-left corner. Its `type` must match the upload's | Tier 2: WebGL 1.0 Specification, editor's draft of 2026-06-30, section "DOM Interfaces", `texSubImage2D` (the overload with a `TexImageSource`); "Texture Type in TexSubImage2D Calls" |
| The sub-rectangle's size is the source's size. The pixel-store initial values. An `ImageBitmap` ignores the three | Tier 2: same document, "Texture Upload Width and Height"; "Pixel Storage Parameters" |
| Reserving a texture, then modifying it with `texSubImage`. The `SECURITY_ERR` of a canvas that is not origin-clean | Tier 2: same document, "Resource Restrictions"; "Origin Restrictions" |
| `glTexSubImage2D` needs a fully specified texture, and the sub-image inside its bounds | Tier 1: OpenGL ES 2.0 Programming Guide, `glTexSubImage2D` reference, pp. 202–203 |
| The book's caution on modifying textures names framebuffer attachments. The scenery sheet is sampled, never attached | Tier 1: same book, "Performance Tips and Tricks", p. 277 |
| `drawImage` takes no `ImageData`. The smoothing defaults. The 2D canvas origin is top-left, y down | Tier 2: HTML Standard (updated 2026-12-05), §4.12.5.1 "The 2D rendering context": `CanvasImageSource`, `CanvasDrawImage`, `CanvasImageSmoothing`, `ImageSmoothingQuality` |
| TS's `TexImageSource` has `ImageData` | Tier 3: `node_modules/typescript/lib/lib.dom.d.ts:39229` |
