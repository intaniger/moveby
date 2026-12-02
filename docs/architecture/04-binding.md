# 4. The binding

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 3. The engine: structs and methods](03-engine-structs.md) · [5. Class diagrams →](05-class-diagrams.md)

## In short

The binding (`packages/engine-binding/src`) turns the engine's numbers into WebGL calls. `scene.ts`
checks the page's layer list and builds one pass for each listed layer. Each pass owns one or two GL
programs and their buffers. It calls only its own layer's engine methods. `errors.ts` and the pass files
hold every error message, because the `.wasm` carries codes only.

## The files

| File | Lines | Problem it solves |
|---|---|---|
| `scene.ts` | 253 | Build one scene from a layer list, and fix the draw order |
| `passes/road.ts` | 225 | Draw the road, its lanes and its dashes |
| `passes/field.ts` | 372 | Draw the ground: tiles per `texture_id`, and cells of the field atlas |
| `passes/scenery.ts` | 248 | Draw the billboards from one sprite sheet |
| `passes/text.ts` | 243 | Draw the labels, one draw call per label for its colour and alpha |
| `passes/sky.ts` | 101 | Draw the clouds above the horizon, in screen space |
| `passes/backdrop.ts` | 43 | Paint the ground colour and the sky colour, with two clears |
| `passes/index.ts` | 5 | Export the five passes that have shaders |
| `utils.ts` | 160 | Shared GL helpers, the index cap and the image-size check |
| `errors.ts` | 32 | `MovebyError`, and the codes of no single layer |
| `client.ts` | 32 | A React hook that loads the `.wasm` |
| `glsl.d.ts` | 6 | The type of a `.glsl` import (a string) |
| `shaders/*.glsl` | 11 files | One vertex and one fragment shader per program |

## `scene.ts`

- **Problem it solves.** A page must say **which** layers it wants, but not **how** to order them.
  A wrong order gives wrong pixels: a blended billboard before the road would lose its depth test.
- **A comparison.** A build tool with fixed steps. The page picks steps. The tool runs them in its order.
- **in → fn → out**
  ```text
  in:   canvas, engine (layers() = [1, 2, 3, 4]),
        [backdrop(), road(), field({ atlas }), sky(), scenery({ atlas })]
  fn:   createScene(canvas, engine, layers)
  out:  a Scene. Or MovebyError("LAYER_UNLISTED") when field() is missing from the list.
  ```

| Function | in → out |
|---|---|
| `backdrop`, `road`, `field`, `sky`, `scenery`, `text` | options → a plain `Layer` object `{ kind, … }`. Nothing runs yet |
| `listByKind(layers)` | the list → one entry per kind, or `LAYER_DUPLICATE` |
| `checkDeclared(listed, declared)` | tag 2–5 with no listed layer → `LAYER_UNLISTED`. A listed field, scenery or text with no tag → `LAYER_MISSING` |
| `checkImages(listed)` | a listed field, scenery or text with no image → `FIELD_IMAGE_MISSING`, `SCENERY_IMAGE_MISSING`, `TEXT_IMAGE_MISSING` |
| `createScene` | the three checks, then `getContext("webgl", { alpha: false })`, then `new LayeredScene` |
| `LayeredScene.draw()` | resize the canvas, `set_aspect`, `viewport`, the horizon row, clear, then the passes in order |

`scene.ts` did not change after `878ceca`. The scene never calls `set_camera_offset` and never writes the
value block.

The listed ⇔ declared check. The first loop gives `LAYER_UNLISTED`, and the second loop gives `LAYER_MISSING`. From [`scene.ts:116-129`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L116-L129):

```ts
function checkDeclared(listed: Listed, declared: Uint8Array): void {
  for (const tag of declared) {
    if (tag === ROUTE_TAG) continue;
    const kind = SECTION_LAYER[tag];
    if (!kind || !listed[kind]) {
      throw sceneError("LAYER_UNLISTED", kind ? `list ${kind}()` : `unknown section ${tag}`);
    }
  }
  for (const [tag, kind] of Object.entries(SECTION_LAYER)) {
    if (kind !== "road" && listed[kind] && !declared.includes(Number(tag))) {
      throw sceneError("LAYER_MISSING", `${kind}()`);
    }
  }
}
```

- **`road()` is never "missing".** It draws the route with lanes or without, and every track has a route.
  So `road()` on a track with no `LANES` section is legal ([`scene.ts:113-129`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L113-L129)).
- **Limit.** The image check sees only whether `field()` has some image. It cannot see which image the
  track needs. A track file always needs the field atlas, but `field({ textures })` passes the check.
  The first frame with field ground then throws ([`field.ts:329`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/field.ts#L329)). See [10. Errors](10-errors.md).

## The passes

All five shader passes have the same life:

```text
constructor(gl, engine)
  compile the program(s) · look up the attribute and uniform slots
  set the static uniforms once: depth_bounds(), camera_depth(), the sampler unit
  bufferData(max_*_draw_bytes)     ← the GL store, sized once, empty
  the index cap check (road, scenery, text)
  bufferData(buildQuadIndices(n))  ← the index pattern, uploaded once
set…Atlas(image) / setFieldTexture(id, image)   ← called by LayeredScene, once; the mipmapped ones check the size
draw()
  fill_*_and_view() → bufferSubData(view)        ← this frame's vertices
  enable + point the attribute arrays
  set the per-frame uniforms: the camera (written once by the scene: fill_camera()), aspect(), …
  drawElements(…) once, or once per draw range (the field checks each range against the index cap)
  disableAttributes(…)                            ← leave no array on for the next pass
```

| Pass | Programs | Per-frame uniforms | Draw calls per frame | GL switches it turns on, then off again |
|---|---|---|---|---|
| `RoadPass` | 1 | camera, aspect, `dash_anchor()` | 1 | none |
| `FieldPass` | 2 (tiles, atlas cells) | camera, aspect, `u_cellRect` per bucket | 1 per bucket | none |
| `SkyPass` | 1 | aspect, `sky_parallax()` | 1 | scissor, blend, depth mask |
| `SceneryPass` | 1 | camera, aspect | 1 | blend, depth mask |
| `TextPass` | 1 | `u_color` (r, g, b, a) per label | 1 per label | blend, depth mask |
| `BackdropPass` | none | — | 2 clears | scissor (for the sky band) |

- **Problem they solve.** WebGL 1 needs a program, attribute layouts, uniforms and buffers for each kind
  of shape. Each pass keeps all of these for one layer, so a scene builds only what it lists.
- **A comparison.** Pub/sub. The engine publishes one view per layer each frame. Each pass subscribes
  to its own layer and forwards it to the GPU.
- **in → fn → out (`RoadPass.draw`, `track.bin` at `s = 0`)**
  ```text
  in:   fill_and_view() → a view of 15,408 floats (321 quads × 4 corners × 12 floats)
  fn:   bufferSubData(ARRAY_BUFFER, 0, view); drawElements(TRIANGLES, 321 × 6, UNSIGNED_SHORT, 0)
  out:  1,926 indices → 642 triangles on the GPU
  ```
- **Who calls them.** Only `LayeredScene`. The tests also build them directly.
- **Limit.** `SkyPass.draw` takes the engine and the horizon row as arguments. The other passes keep
  the engine from their constructor. `BackdropPass` has two methods and no `draw`. So the passes have
  no common interface.

## `errors.ts` and the message tables

- **Problem it solves.** The `.wasm` carries only codes such as `LANE_COUNT`, to stay small and free of
  English. A person needs a sentence.
- **in → fn → out**
  ```text
  in:   an Error from the engine, message "LANE_COUNT"
  fn:   ERROR_MESSAGES[error.message]
  out:  "A lane span's lane count must be from 1 to 8."
  ```
- **Where the messages live.** `CORE_ERRORS` (`errors.ts`), `SCENE_ERRORS` (`scene.ts`), and one table in
  each pass file (`ROAD_ERRORS` … `TEXT_ERRORS`). `ERROR_MESSAGES` joins them ([`scene.ts:84-91`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L84-L91)).
- **`MovebyError`** carries `code` and `message`. The binding's own checks throw it. An engine error is
  a plain `Error` whose message is the code.

## `utils.ts`

| Helper | in → out |
|---|---|
| `buildQuadIndices(n)` | `n` quads → `Uint16Array` of `n × 6`: `[0,1,2,0,2,3]`, then `[4,5,6,4,6,7]`, … |
| `UINT16_INDEX_QUAD_CAP` | ⌊65,535 / 4⌋ = 16,383 quads: the most that one `Uint16` index buffer can address |
| `assertQuadCapacity(pass, n, code, message)` | more than 16,383 quads → `MovebyError(code)`. The road, scenery and text constructors call it |
| `assertMipmapable(code, message, what, image)` | an image whose sides are not powers of two (or not loaded: 0 × 0) → `MovebyError(code)`. The field tile and the text atlas call it |
| `drawQuadRange(gl, start, count)` | a vertex range → one `drawElements` call of `quads × 6` indices from byte offset `quads × 12`. A range that is not whole quads throws |
| `uploadGridAtlas(gl, image)` | an image → an RGBA texture with `NEAREST` and `CLAMP_TO_EDGE`, no mipmaps. Any size is legal |
| `createProgram(gl, vs, fs)` | two GLSL strings → a linked program, or a plain `Error` with the GL log |
| `disableAttributes(gl, slots)` | each slot ≥ 0 of a list → `disableVertexAttribArray`. The pass builds the list once, in its constructor |

## `client.ts`

`useWasmEngine()` is a React hook that imports `@repo/wasm-engine` and returns `{ wasm, error, ready }`.
`scene.ts` does not use it. It is the reason that the binding depends on React (`package.json`).

Sources: `wc -l packages/engine-binding/src/**`; `git diff 878ceca 1dc9e10 -- packages/engine-binding/src`;
the files named; `track.bin` sizes from a scratch test at `1dc9e10`.
