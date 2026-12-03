# Task: backdrop-image — `backdrop()` takes a PNG as its sky

<!-- Scheduling state (status · priority · phase · deps · writes): the board,
     .claude/tasks/_library-extraction.md (CLAUDE.md §10). This repository has no _index.md. -->

<!-- Authorship register: ASD-STE100 for the plan prose (CLAUDE.md §5). Identifiers, paths and
     file:line citations stay exact. -->

## Status — latest (2026-12-03)

**Implemented.** The owner ordered the build with a T5 waiver. All three phases passed their test gates. The
comprehension questions are owed (D73, D74, D75 on the board). Review (T8) is the owner's to ask for. The owner
ordered a commit and a pull request before review. The branch is `rfc/backdrop-image`, on `main` (`332c93f`).

The Context section describes the base, commit `0022b13`. `332c93f` on `main` holds the same files. Its `scene.ts` line numbers are those of `bd0cb6a`.

**Test gates.**

| Command | Base | Now |
|---|---|---|
| `bun run test` | not run at the base | 786 Rust, 307 bun, 0 fail |
| root `bun test` | 290 | 307, 0 fail |
| `bun run check-types` | red at `moveby-build/src/scene.ts(173,37)` | the same one error |
| `bun run packages/moveby/scripts/smoke.mts` | not run | `vite: ok`, `plain: ok`, `publish: dry-run ok` |
| the two GL golden files | `318943e7…`, `1fdce179…` | the same bytes |

The smoke fails when the image draw is removed from the built bundle. It then reads the colour under the image.
17 mutants of the new code each turn at least one test red. No file in `packages/wasm-engine/` changed.

**Checks outside the gates** (headless Chrome with Metal, the built package, not committed):

- An opaque image of the sky colour gives the same frame as the colour: 0 pixels differ over 726 frames of the
  six site scenes, and over 461 frames of a road made with tight bends. All the layers are listed.
- On that road the road and field paint above the horizon at 377 of the 461 positions. The image covers all of
  those pixels. With `disable(DEPTH_TEST)` removed, 43,280,601 pixels differ.
- The image stands upright. Half-transparent and transparent texels blend as premultiplied for `ImageData`, a
  canvas, an `<img>`, a URL and a premultiplied `ImageBitmap`.
- A transparent edge shows no dark rim. A white opaque half and a transparent black half over white read 255
  in every channel across the edge. With the blend changed to straight alpha, the same place reads 191.
- The centre of the image is within 0.3 px of `500 + parallax × 500` on a 1000 px canvas.
- Allocation, `bench.mts --alloc` on `quick-start` with an image sky: the bytes of `skyImageRect` stay near
  65 kB in total for 700 to 15,000 frames. So they are a warm-up cost, and no cost of each frame.
  `engine.sky_parallax()` in `scene.draw` behaves the same (about 6 kB in total).

**Where the build differs from the plan.**

- `decodeAtlas` is now `decodeImage`, and `lateAtlas` is now `lateImage`. Both now load an image that is not an
  atlas. Both are private to the binding.
- The quad is at the far plane (`FAR_Z = 1.0` in `backdrop.vert.glsl`), as the cloud quad. The plan did not
  name a depth. At a nearer depth the quad covers most slivers even with the depth test on.
- `setSkyImage(image, code, message)` takes its code from the scene. `backdrop.ts` cannot import
  `SCENE_ERRORS` without a cycle.
- A bare `""` or `null` sky also throws `SCENE_IMAGE_MISSING`.
- `errors.test.mts` changed in Phase 1, because Phase 1 raises the three new codes.
- Tests that the plan does not name: the GL state after the draw, the parallax that `scene.draw` passes, no draw
  at `horizonRow >= H`, and the white colour under a bare image.
- The smoke reads the image's texel in the Vite page and in the plain page. The two share one module.

**Not covered. The owner decides.**

- A page image of size 0 × 0 (an `<img>` that is not loaded) draws nothing and raises no error. The colour
  shows. The atlas layers also accept such an image.
- A `Float32Array` as a sky colour from untyped JavaScript worked before. It now reads as an image, and
  `texImage2D` throws. The type `Rgb` does not allow it.
- The fragment shader is `mediump`, as every fragment shader here. On a device with 16-bit `mediump`, a wide
  image can lose texel precision. Not measured on such a device.
- No frame-time claim. Not measured.
- `docs/architecture/` still says that `BackdropPass` makes two clears and no draw (`04-binding.md`,
  `05-class-diagrams.md`, `01-how-it-works.md`). Those pages are pinned to `1dc9e10`. This plan did not change
  them.
- The packed `0.21.1-ywc` tarball does not hold this feature. A new version is the owner's act.

---

## Summary

Today `backdrop()` paints two flat colours: the ground colour below the horizon and the sky colour above
it. A page cannot show a painted sky, a skyline or a mountain range behind the road. This plan lets the
`sky` input of `backdrop()` be an image as well as a colour. The library draws the image as a textured
screen-space quad in the band above the horizon, before the clouds. The image moves with the heading, as
the clouds do. The engine does not change. The cost: one more program, one texture bind and one draw call
per frame for a page that gives an image. The image's height is a share of the canvas height. The page can
set the share, and the default is 0.5. A narrow image shows an edge on some canvases. A page that gives a
colour makes exactly the GL calls of today.

---

## Context

### What exists today

`backdrop()` (`packages/engine-binding/src/scene.ts:41-46`) takes two `Rgb` colours. `BackdropPass`
(`packages/engine-binding/src/passes/backdrop.ts`) has no shader and no geometry. It makes two clears at
two places in the frame (`scene.ts:296`, `:310`):

```
 frame order (scene.ts:263-314)

 1  clearToGround   colour = ground, AND depth cleared        whole canvas
 2  road            opaque, writes depth
 3  field           opaque, writes depth
 4  fillSky         scissored clear, colour = sky             rows above horizonRow
 5  sky()           analytic clouds, blended over             rows above horizonRow
 6  scenery         blended, depth test on
 7  text            blended, depth test on
```

```
 canvas (rows count from the bottom, as GL does)

 row H ┌──────────────────────────────────┐
       │  sky colour   ← fillSky (4)      │   the "sky band"
       │        clouds ← sky() (5)        │
 horizonRow ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ┤   = round((horizon_ndc_y + 1) / 2 · H), clamped to [0, H]
       │      road + field (2, 3)         │
       │  ground colour in the gaps (1)   │
 row 0 └──────────────────────────────────┘
```

`fillSky` is a **clear**, not a draw. A clear ignores the depth test. So it also paints over the thin field
slivers that a sharp bend folds open above the horizon (`backdrop.ts:7-9`). Those slivers already wrote
depth in step 3.

`sky()` (`packages/engine-binding/src/passes/sky.ts`) is the one screen-space quad in the library today. It
uploads a static NDC quad once, scissors to the sky band, blends, and sets `depthMask(false)`. Its
horizontal offset comes from `engine.sky_parallax()` (`packages/wasm-engine/src/core.rs:202-204`), a pure
function of the heading, bounded by `SKY_PARALLAX_STRENGTH = 0.25` (`packages/wasm-engine/src/base/consts.rs:213`).

The three atlas layers take an image or a URL (`scene.ts:33-36`). A URL goes through `decodeAtlas`
(`packages/engine-binding/src/utils.ts:186-195`) and joins `scene.ready`. A failed fetch or decode rejects
`scene.ready` with `SCENE_ATLAS` (decision 102, `scene.ts:257-261`). No upload in the binding sets
`UNPACK_FLIP_Y_WEBGL`: `grep -rn UNPACK_FLIP_Y packages/engine-binding/src` gives zero hits.

### How far the horizon moves

Measured on the `switchbacks` sample (770 m), one reading for each metre, on a 1000 × 600 canvas:

| Position | `horizonRow` (rows from the bottom) |
|---|---|
| 0 m, flat | 300 |
| 0 to 750 m, the lowest and the highest | 292 and 322 |
| 10 m before the end | 284 |
| 1 m before the end | 139 |
| 0.5 m before the end | 0 (clamped) |
| 770 m, the end | 300 |

On a 390 × 700 canvas the range from 0 to 750 m is 340 to 359. The largest `sky_parallax()` on this road is
0.2165. Near the end of a road the horizon row falls to 0. `fillSky` then clears the whole canvas. This
comes from the code and the measured value. It was not seen in a browser, and this plan does not change it.

### Why it is not enough

A flat sky colour is the only background a page can have. A page that wants a skyline must draw a second
canvas behind the scene and make the WebGL canvas transparent. `createScene` refuses that: it asks for
`{ alpha: false }` (`scene.ts:349`). So a page has no supported way to show a picture behind the road.

---

## Decision

The `sky` input of `backdrop()` takes four forms (OQ7, OQ9):

```ts
sky: Rgb | TexImageSource | string | { image: TexImageSource | string; color?: Rgb; share?: number }
```

The image covers the sky band only, and the ground stays a colour (OQ1). `BackdropPass` gets a second step,
`drawSkyImage`, that runs right after `fillSky` and before `sky()`. It draws one screen-space textured quad,
scissored to the sky band, with the depth test off and depth writes off, and it restores the GL state after
it. A page that gives a colour skips the step, so its GL call log does not change. The engine does not
change.

- **Size (OQ3).** The drawn height is a share of the canvas height. The drawn width follows the image's
  aspect.
- **Share (OQ10).** The page sets it in the sky object: `{ image, color, share }`. The default is 0.5. A bare
  image, and a sky object with no `share`, get the default. The key is not `height`, because an image's `height`
  is in pixels.
- **Position (OQ2).** The bottom edge of the image is on the horizon row.
- **Movement (OQ4).** The image moves by `engine.sky_parallax()`. No edge shows while the drawn width is at
  least 1.25 times the canvas width. The library does not widen a narrower image. The colour under it shows
  beside it.
- **Filter (OQ5).** `LINEAR`.
- **Alpha (OQ6).** The image blends over the colour under it. The upload premultiplies, and the blend is
  `ONE, ONE_MINUS_SRC_ALPHA`.
- **Colour under the image (OQ9).** The page gives it with `{ image, color }`. A bare image gets white, the
  default of `backdrop()` (decision 33).
- **URL fault (OQ8).** A failed URL rejects `scene.ready` with `SCENE_ATLAS`, whose message now says
  "image".

The costs of the answers:

- **OQ1.** A page cannot texture the gaps below the horizon.
- **OQ2.** The image falls with the horizon near the end of a road (Context).
- **OQ3.** A narrow image shows an edge. The same image can fill one canvas and not another (Architecture).
  A wide image on a tall canvas loses its sides: no bend shows them.
- **OQ4.** The motion is tied to `SKY_PARALLAX_STRENGTH`, a constant that was tuned for the clouds
  (`consts.rs:205-213`).
- **OQ5.** Pixel art goes soft.
- **OQ6.** The upload differs from the atlas upload. `UNPACK_PREMULTIPLY_ALPHA_WEBGL` belongs to the whole
  context, so the upload must reset it. A missed reset darkens each image sheet that a later layer
  uploads. The flag does not apply to an `ImageBitmap`, so a page that gives its own `ImageBitmap` must
  premultiply it.
- **OQ7 and OQ9.** One word, `sky`, has four forms.
- **OQ8.** The code name says "atlas" for an image that is not an atlas.
- **OQ10.** The sky object has a third key, with a check of its own. A page with a bare image must change to the
  sky object to set the share. With the default of 0.5, on the `switchbacks` sample at 1000 × 600, from 0 to
  750 m, up to 22 rows of the image leave the canvas top when the horizon is above the middle row. Up to 8
  rows of colour show above the image when the horizon is below it.

The texture contract (Foundations §12 RFC hook):

| §12 item | This plan |
|---|---|
| (1) geometry | One texture, any size up to `MAX_TEXTURE_SIZE`. Non-power-of-two is allowed, so the wrap is `CLAMP_TO_EDGE` on both axes (ES 2.0 PG p. 214). |
| (2) mipmaps | None. This plan accepts minification aliasing (RTR p. 182). A 2048 px tall image with a share of 0.5 on a 600 px canvas is drawn 300 px tall, about 7 texels per pixel. It then shimmers when it moves. The page can avoid it with an image near its drawn size. |
| (3) filter pair | `LINEAR` for `MAG` and `MIN` (OQ5). |
| (4) premultiplication | Premultiplied (OQ6, RTR pp. 207-208). A URL decodes with `premultiplyAlpha: "premultiply"`. For another image, the upload sets `UNPACK_PREMULTIPLY_ALPHA_WEBGL` and then resets it. |
| (5) y-flip | No `UNPACK_FLIP_Y_WEBGL`, as every other upload here. Texel row 0 is the image's top row. The shader maps the top of the drawn rectangle to `v = 0`. An `ImageBitmap` and an `HTMLImageElement` then read the same way. |

A failed upload is loud. Before the upload, the pass compares the image size with
`gl.getParameter(gl.MAX_TEXTURE_SIZE)`. A larger image throws a `MovebyError`. This check needs a context,
so it cannot run before `getContext`:

- **An image the page gives now.** The check throws inside `createScene`, after the context exists. The
  constructor builds `BackdropPass` first (`scene.ts:212`), so no other pass exists yet.
- **A URL image.** The check runs when the image arrives. `lateAtlas` catches only a fetch or decode fault
  (`scene.ts:258`). So a size fault rejects `scene.ready` with `SCENE_IMAGE_SIZE`, not with `SCENE_ATLAS`.

### Choices this plan made itself

The owner can reverse each one.

- The size check has its own code, `SCENE_IMAGE_SIZE`. `SCENE_ATLAS` names a fetch or decode fault.
- The new message of `SCENE_ATLAS` is "An image the scene names as a URL could not be fetched or decoded."
- `fillSky` still runs under the image (Architecture).
- The binding tells the forms apart in this order. `Array.isArray` gives a colour. `typeof … === "string"`
  gives a URL. An object with an `image` key gives the sky object, and the same rules then read `image`.
  Everything else is an image.
- In the sky object, `image` is required. `color` and `share` are optional. Without `color`, the colour is white.
- A `share` is a finite number, more than 0 and at most 1. `checkImages` rejects another value with
  `SCENE_IMAGE_SHARE`, before the context exists. The code lives in `SCENE_ERRORS`.
- `checkImages` rejects a plain object that has no `image`, for example `{ img: … }`. It also rejects a
  sky object whose `image` is empty. A browser image is never a plain object. The check runs before the context
  exists.
- The code of that check is `SCENE_IMAGE_MISSING`. It lives in `SCENE_ERRORS`, beside `SCENE_IMAGE_SIZE`.
  So the package exports no new error table.
- The image is centred on the canvas when the parallax is 0.

---

## Architecture

### Where the draw goes, and why it is not a second clear

The image cannot be a clear: a clear paints one colour. It must be a quad. A quad in step 4 meets the
slivers that the clear used to cover:

```
 sky band, one column, on a sharp bend

            clear (today)                quad, depth test ON           quad, depth test OFF (chosen)
 row 410    sky colour                   sky image                     sky image
 row 405    sky colour  ← over sliver    GRASS  ← sliver wins (LEQUAL) sky image
 row 400    sky colour                   sky image                     sky image
 horizonRow ───────────────────────      ───────────────────────       ───────────────────────
```

So the image draw disables `DEPTH_TEST` and sets `depthMask(false)`. It keeps the depth that the road and
the field wrote, so scenery behind a crest stays hidden. This is the same depth rule as `fillSky`
(`backdrop.ts:33-35`).

The draw keeps `fillSky` in front of it. The clear gives a known colour under the image. Then a
transparent texel, the band above or beside the image, or a frame before a URL image arrives shows a
colour, never the last frame and never black. The cost is one scissored clear that the image then partly
covers. That cost is not measured.
RTR p. 805 says a whole-buffer clear is cheap. It does not say this for a scissored clear.

### Options considered

| Option | Verdict | Why |
|---|---|---|
| **A. `sky` takes an image, drawn by `BackdropPass`** | **chosen** (OQ7) | The backdrop already owns the sky band. It needs no new layer kind, no new field and no change to `checkDeclared`. Cost: see OQ7 in the Decision. |
| B. A second field, `skyImage` | rejected (OQ7, OQ9) | It needs no test of forms. The owner picked one input, `sky`, over two fields, and kept it when OQ9 gave the colour back through the sky object. |
| C. A new layer kind, e.g. `panorama()` | rejected (OQ7) | A seventh layer kind, and two listed layers for one background. |
| D. The image as a `sky()` input | rejected | `sky()` is the cloud layer, and it can be listed without a backdrop. With no backdrop nothing clears the band. It also gives `sky()` two jobs. |
| E. A CSS background behind a transparent canvas | rejected | It needs `alpha: true`. Blended layers then leak the page through (`scene.ts:345-347`). |
| F. The image in the track file, through `moveby build` | rejected for this plan | It touches the engine (`decode`) and the build. The other atlases also arrive from the page. See Non-goals. |

### The draw, as data

```
 page                     scene.ts                        BackdropPass                        GPU
 ────                     ────────                        ────────────                        ───
 backdrop({ sky })      → colour            ───────────→  as today
                          image             ───────────→  setSkyImage(img): size check, upload
                          URL               → decode ──→  setSkyImage(bitmap) when it arrives
                          { image, color,   → color is the clear colour, share sizes the quad,
                            share }            image takes a path above
 scene.draw()           → fillSky(horizonRow, W, H)    → scissored clear (unchanged call)
                        → drawSkyImage(horizonRow,     → no texture or zero band: return
                             W, H, parallax)             → scissor band, depth off, blend on
                                                         → uniforms: rect
                                                         → drawElements(6) → restore state
```

The placement math is a pure function in TypeScript, `skyImageRect(horizonRow, W, H, imageW, imageH,
share, parallax)`. It returns the rectangle in NDC. A unit test pins it with numbers (`PRINCIPLES.md` §8:
test behind a seam). The draw only copies its result into uniforms. The function returns a fixed scratch
array, not a new one, so the frame allocates nothing (`frame-static-memory`).

```
 h = share × H        w = h × imageW / imageH        bottom edge = horizonRow
```

The parallax moves the image by the same sign and the same size as the clouds: `sky.frag.glsl` draws a
shape at `centre + u_skyOffset`. A parallax of 0.25 moves the image by 0.125 of the canvas width. So the
image needs that much spare width on each side, which is a drawn width of at least 1.25 × W.

Two images on a 1000 × 600 canvas, with the default share of 0.5, at a parallax of +0.25:

```
 canvas pixels          0                                    1000
                        ├──────────────── canvas ──────────────┤
 2500 × 600 image       ├──────── drawn 1250 px, from 0 ──────────────┤     no gap
 2000 × 500 image          ├───── drawn 1200 px, from 25 ───────────┤       25 px of colour at the left
```

The shape that avoids a gap depends on the canvas and on the share: `imageW / imageH` must be at least
`1.25 × W / (share × H)`.

| Canvas | share 0.5 (default) | share 0.3 |
|---|---|---|
| 1000 × 600 | 4.17 : 1 | 6.94 : 1 |
| 1920 × 1080 | 4.44 : 1 | 7.41 : 1 |
| 390 × 700 | 1.39 : 1 | 2.32 : 1 |

---

## Implementation Plan

Record the base first: root `bun test` count, `bun run check-types` errors, and the `scene-gl.test.mts`
60-frame log fixture. Each phase compares against that record. The base is the tree after `road-asphalt`
lands, because that plan changes both GL goldens. No phase touches `packages/wasm-engine/`.

### Phase 1 — upload and a still draw, from an image the page gives

1. `scene.ts`: the `sky` type of the `backdrop` layer and of `backdrop()` becomes
   `Rgb | TexImageSource | { image: TexImageSource; color?: Rgb; share?: number }`. `BackdropPass` gets
   the sky object's `color`, or white, and its `share`, or 0.5. `checkImages` rejects a bad object with
   `SCENE_IMAGE_MISSING` and a bad share with `SCENE_IMAGE_SHARE`.
2. `passes/backdrop.ts`: `setSkyImage(image)` checks the size against `MAX_TEXTURE_SIZE` and uploads with
   the §12 recipe of the Decision. It resets `UNPACK_PREMULTIPLY_ALPHA_WEBGL` after the upload.
   `drawSkyImage(horizonRow, W, H)` draws the quad. It returns at once with no texture, or when
   `horizonRow >= H` (the same no-op as `fillSky`).
3. New `shaders/backdrop.vert.glsl` and `shaders/backdrop.frag.glsl`. The vertex shader places the static
   quad from a rect uniform. The fragment shader samples the image.
4. `skyImageRect` in `passes/backdrop.ts`, exported for the test only. The offset is 0 in this phase.
5. `scene.ts` `draw`: one line after `fillSky`.
6. `tests/recording-gl.mts`: the spy gains `getParameter` (it returns a maximum that the test chooses),
   `pixelStorei`, the new constants and the two new shader files. Its `image()` fake is a plain object, so
   `checkImages` rejects it as a sky. Add a fake sky image that is a class instance. A colour backdrop
   calls none of the new spy methods.

- **Test gate:** `bun test packages/engine-binding` green at the base count plus the new tests:
  - `backdrop-image.test.mts` › "skyImageRect stands the image on the horizon at its share of the height":
    a 1000 × 600 canvas, `horizonRow` 300, a 2000 × 500 image, a share of 0.4, a parallax of 0. The image
    is 960 × 240 px. The expected rect is x −0.96 to 0.96 and y 0 to 0.8, in NDC (`toBeCloseTo`).
  - `scene-gl.test.mts` › "a backdrop image draws after the sky fill and before the clouds, with depth off".
    It also finds `blendFunc(ONE, ONE_MINUS_SRC_ALPHA)` before that draw.
  - `scene-gl.test.mts` › "a backdrop image sets the premultiply flag for its upload and resets it": the
    flag is `true` before `texImage2D` and `false` after it. A colour backdrop sets neither.
  - `scene-gl.test.mts` › "a backdrop image above MAX_TEXTURE_SIZE throws before the upload".
  - `scene-gl.test.mts` › "createScene rejects a list before it touches the canvas" › "a sky object with
    no image" and "a sky share out of range" (0, 1.5, `NaN` and `"0.5"`).
  - `scene-gl.test.mts` › "a sky image with no share is drawn at half the canvas height": the rect that the
    draw sets is 1.0 tall in NDC. With `share: 0.3` it is 0.6 tall.
  - Unchanged: `scene-gl.test.mts` › "GL golden: every layer" and "the GL call log of 60 frames equals the
    log of the base commit". A colour backdrop makes the calls of the base.
  - `bun run check-types`: no new error.
- **Comprehension gate (draft):** "On a sharp bend the field wrote a grass sliver at row 405, above
  `horizonRow` 400. Which call in `drawSkyImage` keeps the image on top of it, and what shows at row 405
  if that call is removed?"

### Phase 2 — the image moves with the heading

1. `scene.ts` `draw` gives `engine.sky_parallax()` to `drawSkyImage`.
2. `skyImageRect` adds it to the horizontal position, in NDC.
- **Test gate:**
  - `backdrop-image.test.mts` › "an image 1.25 canvases wide leaves no column uncovered at the largest
    parallax": a 1000 × 600 canvas, a share of 0.5, a 2600 × 600 image, a parallax of ±0.25. The covered
    NDC range includes [-1, 1]. The image is a little wider than the minimum, so rounding cannot decide
    the result.
  - `backdrop-image.test.mts` › "a narrower image keeps its aspect and shows its edge": the same canvas and
    share, a 2000 × 500 image, a parallax of +0.25. The left edge is at −0.95 in NDC (`toBeCloseTo`).
  - `backdrop-image.test.mts` › "the engine's parallax stays within the margin": the real engine, on a
    track that turns 90°, returns no `sky_parallax()` above 0.25. The binding cannot read
    `SKY_PARALLAX_STRENGTH`. This test goes red when someone raises it.
  - Phase 1 tests and the unchanged golden logs stay green.
- **Comprehension gate (draft):** "On a right bend `sky_parallax()` returns −0.2. Which way does the image
  move on screen, and how many pixels on a 1000 px canvas?"

### Phase 3 — the URL form, the error code, and the docs

1. `scene.ts`: `sky`, and the sky object's `image`, also take a `string`. `utils.ts` `decodeAtlas` takes the
   premultiply option, and `lateAtlas` passes it. The atlas layers keep `"none"`. The sky passes
   `"premultiply"`. The URL joins `scene.ready`. A fault rejects `scene.ready` with `SCENE_ATLAS`. Change
   that code's message in `SCENE_ERRORS`. Until the image arrives, the colour under it shows.
2. `packages/moveby/README.md`: one example of `backdrop()` with an image. Say that a page's own
   `ImageBitmap` must be premultiplied, what `share` does and its default, and how wide an image must be to
   show no edge.
   `packages/moveby/tests/types/page.ts`: each of the four forms of `sky` type-checks. A sky object with no
   `image`, and a `share` that is a string, do not.
3. Correct every comment that the change makes false: the header of `backdrop.ts`, `scene.ts:40`, and
   `sky.ts:2-4`.
- **Test gate:**
  - `scene-atlas.test.mts` › "a backdrop image URL resolves ready and uploads when it arrives",
    "rejects ready with SCENE_ATLAS when the fetch fails", and "rejects ready with SCENE_IMAGE_SIZE when
    the image is larger than MAX_TEXTURE_SIZE".
  - `scene-atlas.test.mts` › "a backdrop URL decodes premultiplied and an atlas URL does not".
  - `errors.test.mts` is green with the new `SCENE_ATLAS` message and the codes `SCENE_IMAGE_SIZE`,
    `SCENE_IMAGE_MISSING` and `SCENE_IMAGE_SHARE` in `ERROR_MESSAGES`.
  - `bun run --cwd packages/moveby build`, then root `bun test`: base count plus the new tests.
  - `bun run packages/moveby/scripts/smoke.mts`: the Vite page reads one pixel above the horizon after
    `await scene.ready` and finds the image's texel, not the colour under it. The read runs in the same task
    as `scene.draw()`: the scene sets no `preserveDrawingBuffer`, so the browser clears the buffer after it
    shows the frame.
- **Comprehension gate (draft):** "The image URL returns 404 and the page never awaits `scene.ready`. What
  is drawn above the horizon frame after frame, and which line decides it?"

---

## Requirements

### Functional

- [x] `backdrop({ sky: image })` draws that image in the sky band, below the clouds, scenery and text.
- [x] The image's height is its share of the canvas height, its width follows its aspect, and its bottom
      edge is on the horizon row.
- [x] The image moves with `sky_parallax()`. An image with a drawn width of at least 1.25 × the canvas
      width shows no edge.
- [x] Beside a narrower image, above the image and through its transparent texels, the colour under it
      shows.
- [x] `{ image, color }` clears the band to `color`. A bare image clears it to white.
- [x] `{ image, share }` draws the image at `share` × the canvas height. With no `share`, it is 0.5.
- [x] A `share` that is not a finite number in (0, 1] throws `SCENE_IMAGE_SHARE` before the context exists.
- [x] A sky object with no image throws `SCENE_IMAGE_MISSING` before the context exists.
- [x] A transparent edge shows no dark rim.
- [x] A `backdrop()` with a colour makes the same GL calls as the base commit.
- [x] Until a URL image arrives, the band shows the colour under the image.
- [x] A URL image that cannot be fetched or decoded rejects `scene.ready` with `SCENE_ATLAS`.
- [x] An image larger than `MAX_TEXTURE_SIZE` throws `SCENE_IMAGE_SIZE` before `texImage2D`. A page
      image throws from `createScene`. A URL image rejects `scene.ready` with it.
- [x] A field sliver above the horizon does not show through the image.
- [x] Scenery behind a crest stays hidden: the image draw writes no depth.
- [x] With `horizonRow >= H` the image draw does nothing.

### Non-functional

- [x] One extra program, one texture bind and one draw call per frame, only with an image (RTR p. 795:
      the cheap tier).
- [x] The frame allocates no JS memory in `drawSkyImage` in steady state (`frame-static-memory`).
- [x] The texture is uploaded once, not per frame.
- [x] The depth test, the depth mask, blend, scissor and the attribute arrays are restored before `sky()`
      runs. The blend function, the program and the bindings stay: each later pass sets its own.

---

## Non-goals

- **`moveby build` does not pack the backdrop image.** The image is one file with no cells. The page can
  serve it as it is. A build step adds a schema change and a second write path for no gain.
- **No image in the track file.** It would touch `decode` and the engine, and break the rule that the page
  gives images (decision 102).
- **No ground image** (OQ1). The road and the field cover the ground band. The ground colour only fills
  gaps.
- **No several parallax layers.** One image, one depth. A second layer is a later plan if a page asks.
- **No strength of its own for the image.** It moves as the clouds do (OQ4).
- **No change at the end of a road.** The horizon row falls to 0 there (Context). That is today's
  behaviour.
- **No animation of the image by time.** The output stays a function of the track and the player state
  (`PRINCIPLES.md` §11).
- **No change to `sky()`.** The clouds blend over the image as they blend over the colour today.
- **No site page.** The `site` surface is held by other rows. The reference pages follow in a later plan.
- **No compressed textures.** They need extensions in WebGL 1 (Foundations §12).

---

## Open Questions

*None.*

---

## Constraints

- A colour `backdrop()` makes the calls of the base. `scene-gl.test.mts` › "GL golden: every layer"
  and "the GL call log of 60 frames equals the log of the base commit" stay green with no new fixture.
- Raw WebGL, no graphics library (CLAUDE.md §10, commitment 1).
- The output is a function of the track and the player state. No clock enters the draw (`PRINCIPLES.md`
  §11; CLAUDE.md §10, commitment 3).
- The depth clear of `clearToGround` stays. Scenery and text depend on it (`backdrop.ts:24-30`).
- A URL image uploads when it arrives, and its fault rejects `scene.ready` (decision 102).
- `createScene` checks every layer input before it touches the canvas (`scene.ts:81`). The one exception
  is the `MAX_TEXTURE_SIZE` check, which needs a context (Decision).
- `scene.draw` allocates no JS memory per frame (`frame-static-memory`).
- A texture claim in this plan follows Foundations §12. No claim from memory.
- `backdrop()` stays optional. No doc calls it required (`feedback_composable_means_every_layer_optional`).

---

## References

| Topic | Source |
|---|---|
| Backdrop as a layer, its two colours, neutral defaults | Tier 3: `~/works/interactive-resume/docs/engine-library/10-decisions.md` rows 32, 33 |
| URL images, `scene.ready`, `SCENE_ATLAS`, the decode options | Tier 3: same file, row 102; `packages/engine-binding/src/utils.ts:186-195` |
| The frame order and the horizon row | Tier 3: `packages/engine-binding/src/scene.ts:263-314` |
| The clear covers the field slivers | Tier 3: `packages/engine-binding/src/passes/backdrop.ts:1-9`, `:33-46` |
| A screen-space quad, its scissor and its state restore | Tier 3: `packages/engine-binding/src/passes/sky.ts:71-104` |
| The parallax and its bound | Tier 3: `packages/wasm-engine/src/core.rs:202-204`, `src/base/consts.rs:205-213` |
| The sign of the cloud offset | Tier 3: `packages/engine-binding/src/shaders/sky.frag.glsl` `main` |
| Horizon rows on `switchbacks` | Tier 3: measured 2026-12-03 with the engine's `dist/` build on `apps/site/samples/playground/switchbacks/track.bin` |
| The unpack flags do not apply to an `ImageBitmap` | Tier 3: `.claude/ENGINE_FOUNDATIONS.md`, research row `texture-delivery-pipeline-20260611.md` |
| The texture contract and the RFC hook | Tier 3: `.claude/ENGINE_FOUNDATIONS.md` §12 |
| NPOT is legal only with `CLAMP_TO_EDGE` and no mipmaps | Tier 1: OpenGL ES 2.0 Programming Guide, Ch. 9, p. 214 (via Foundations §12) |
| Wrap modes; minification and Nyquist | Tier 1: Real-Time Rendering 4e, §6.1 pp. 174-175, §6.2 p. 182 |
| Straight alpha under bilinear filtering gives dark fringes | Tier 1: Real-Time Rendering 4e, pp. 207-208 |
| State-change cost ranking; fast clear | Tier 1: Real-Time Rendering 4e, p. 795, p. 805 |
| The per-frame allocation gate | Tier 3: `.claude/tasks/frame-static-memory.md`, Phase 1 step 7 |
