# moveby: how the code works today

[The topics](#the-topics) · [Word list](#the-words-in-these-documents) · [Reading order](#read-the-documents-in-this-order) · [Start: 1. How it works →](01-how-it-works.md)

These documents explain the code of **moveby** as it is now: the Rust engine (`packages/wasm-engine`)
and its WebGL binding (`packages/engine-binding`). They show what each module does, how the modules
work together, and where they are tied to each other.

The text uses ASD-STE100 Simplified Technical English: short sentences, active voice, one meaning for
each word. Code names, file paths and `file:line` references stay exact.

**Status.** The facts were read on 2026-11-30 at `1dc9e10`, which is `main` and `origin/main`. The first
version of these pages described `878ceca`. Since then, three rows of the board landed on `main`, and
none is `approved`:
- `lib-split-by-owner` (each owner in its own folder) is `in-review`. Its review ran as the whole-codebase
  review with Tiger's own track waived (`t_skip`), and that review's fixes are in. T9 waits on the debt
  D16–D20 and Tiger's word.
- `lib-world-objects` (the placed objects and labels, and the value block) is `implemented`. Its review
  (T8) waits for Tiger.
- `lib-route-camera` (the camera seat, and no more integrator) is `implemented`. Its review (T8) waits for
  Tiger.

Line numbers change when a review changes the code. Every permalink points at `1dc9e10`.

**These documents describe built code only.** The plan for the library (`road.json`, `scene.moveby`,
`scene.wasm`, `scene.draw(state)`) lives in
[`~/works/interactive-resume/docs/engine-library/`](../../../interactive-resume/docs/engine-library/README.md).
Two engine parts of that plan are built: the placed objects and labels with their value block, and the
camera's seat (`set_camera_offset`). The parts that would use them are not built: no road file, no scene
language, no `scene.wasm`, no `scene.draw(state)`, and no JS entry for the value block.

## In short

A page loads one **track file** into the engine. The engine checks it and builds one **core** and one
struct for each layer that the track has. The page then makes a **scene** from a list of layers. Each
frame, the page moves the engine (`seek` for the playhead, `update` for the clock) and calls `scene.draw()`. For each listed layer,
Rust writes that frame's vertices into a fixed store in WebAssembly memory. JavaScript hands that store
to the GPU with no copy and draws it, in an order that the library fixes.

## Read this first: a kitchen and its waiters

Think of a restaurant kitchen.

- The **track file** is the recipe book. It tells the kitchen which dishes (layers) it can make.
- The **engine** is the kitchen. It prepares each plate (the vertices of one layer) for this moment of
  the ride.
- The **counter** is WebAssembly memory. The kitchen puts each plate there.
- The **binding** is the waiters. They carry each plate from the counter to the table (the GPU). They do
  not put the food onto a new plate (no copy).
- The **page** is the guest. The guest orders dishes (the layer list), but the house fixes the order in
  which the courses come (the draw order).

The house refuses an order that does not match the recipe book. A dish that the guest orders but the
book does not have is `LAYER_MISSING`. A dish in the book that the guest does not order is
`LAYER_UNLISTED`. The house checks this before it lays the table (before it asks the canvas for WebGL).

## The words in these documents

Each word has one meaning in all documents.

| Word | Meaning | Example |
|---|---|---|
| **Track file** | The binary file that a page loads into the engine. Format 5. | `home.bin`, 343 B |
| **Section** | One tagged part of the track file. It has a layout version: 1, or 2 for SCENERY and TEXT with placed data. | the `LANES` section |
| **Tag** | The byte that names a section: 1 ROUTE, 2 LANES, 3 FIELD, 4 SCENERY, 5 TEXT. | `engine.layers()` → `[1, 2, 3, 4]` |
| **Engine** | The Rust struct `Engine`, and the JS class that wasm-bindgen makes from it. | `Engine.from_config_bytes(bytes)` |
| **Flavor** | One of the two builds of the engine. `dist/` (studio) also reads a JS object. `dist-core/` reads bytes only. | `@repo/wasm-engine/core` |
| **Route** | The line that the road follows. Every track has one. | 2 GPS points, 2,699 m |
| **`s`** | The distance along the route, in horizontal metres. | `position = 120` |
| **Sample table** | The route, sampled along `s`. Each sample is one `TrackPoint`. | `core.samples` |
| **Core** | The state that every layer reads: the sample table, `position`, `time`, the aspect and the two camera offsets. | `Core` (`core.rs`) |
| **Seat** | Where the camera rides: `x` metres to the right of the road centre, `y` metres above the road. It never turns the camera. | `set_camera_offset(0, 2)` is the default |
| **Layer** | One thing that the library can draw: backdrop, road, field, sky, scenery or text. | `scenery()` |
| **Layer struct** | The Rust half of a layer: `RoadLayer`, `FieldLayer`, `SceneryLayer`, `TextLayer`. Backdrop and sky have none. | `engine.field` |
| **Owner** | A folder of the engine that holds one part with its schema, rules and codec: `base/`, `route/`, `anim/`, `layers/<name>/`. | `layers/text/` |
| **Placed** | A scenery card or a label with no `s`. The track names its look. Its position comes each frame from the value block. | `PlacedObject` |
| **Value block** | One flat `f32` array, sized at load, that holds each frame's values of the placed entries. | `engine.values` |
| **Pass** | The JS half of a layer: its GL program, its buffers and its draw call. | `RoadPass` |
| **Declared** | The track has the section of this layer. | `engine.layers()` |
| **Listed** | The page put this layer in the layer list. | `[road(), sky()]` |
| **Scene** | What `createScene` returns. It draws one frame each time the page calls `draw()`. | `scene.draw()` |
| **Emit** | The Rust function that writes one layer's vertices for this frame. | `RoadLayer::emit` |
| **Store** | A buffer with a size fixed at load. There is one in Rust (`vbuf`) and one in GL for each layer. | `max_draw_bytes()` |
| **View** | A `Float32Array` over WebAssembly memory. It is not a copy. | `fill_and_view()` |
| **Record** | The floats of one vertex: 12 for the road, 5 for field, scenery and text. | `[cornerX, cornerY, cornerZ, u, v]` |
| **Quad** | Four corners, drawn as two triangles with the index pattern `[0,1,2,0,2,3]`. | one road strip |
| **Draw range** | A part of the store that one `drawElements` call draws. | `field_draw_ranges()` |
| **Visible window** | The part of the route that a frame draws: from `position + 0.25` to 160 m further. | `Core::visible_window` |
| **`cz`** | The depth of a point along the camera's forward direction, in metres. | `Camera::depth` |
| **NDC** | Screen coordinates from −1 to 1 on each axis. | `ndc_y = −0.054` |
| **Code** | A short, fixed error string that crosses from Rust to JS. | `WIRE_SECTION` |
| **Golden** | A committed file that a test compares with, bit for bit. | `baseline/home.txt` |

## The big picture

```mermaid
flowchart LR
  subgraph IN["Inputs"]
    direction TB
    T["track file<br/>bytes"]
    I["images<br/>atlas sheets"]
    C["canvas"]
  end
  subgraph R["Rust engine (.wasm)"]
    direction TB
    D["config_wire::decode<br/>bytes → EngineConfig"]
    B["Engine::from_parts<br/>checks, then builds"]
    E["Core + layer structs<br/>emit each frame"]
  end
  subgraph J["JS binding"]
    direction TB
    S["createScene<br/>checks the layer list"]
    P["passes<br/>upload + draw"]
  end
  G[("GPU<br/>WebGL 1")]
  T --> D --> B --> E
  E -->|"layers()"| S
  I --> S
  C --> S
  S --> P
  E -->|"views (no copy)"| P
  P --> G
```

1. **Load.** `Engine.from_config_bytes` reads the track file, checks every rule and builds the core and
   the layer structs. A fault stops here with a code. See [1. How it works](01-how-it-works.md).
2. **Compose.** `createScene` compares the layer list with `engine.layers()`. Then it asks the canvas for
   WebGL and builds one pass for each listed layer.
3. **Frame.** The page moves the engine. `scene.draw()` asks each pass to draw. Each pass asks Rust to
   emit, uploads the view, and draws.

## The topics

These documents cover eleven topics. Each topic has one document, except responsibilities, which has
three.

| Topic | What it covers | Example | Read |
|---|---|---|---|
| **Overview** | The inputs that the library receives, the three stages (load, compose, frame), and how the modules call each other. | A page loads `home.bin` once. It calls `createScene(canvas, engine, [backdrop(), road(), field({ atlas }), scenery({ atlas })])` once, then `scene.draw()` each frame. | [1](01-how-it-works.md) |
| **Responsibilities** | What each module, struct and method does: the problem that it solves, its input and its output. | `read_svarint` and the metre grain: the bytes `d0 ac 20` → 2,650.0 m, the end of the lane span in `home.bin`. | [2](02-engine-modules.md), [3](03-engine-structs.md), [4](04-binding.md) |
| **Structure** | Which struct or class holds which one, and which one reads or calls which one, as class diagrams. | `Engine` holds one `Core` and up to four layer structs. Each layer reads `Core`. No layer reads another layer. | [5](05-class-diagrams.md) |
| **Coupling** | How tightly two parts are tied, on a fixed scale from data coupling to content coupling, with evidence, the cost and an opinion. | The road record is 12 floats in Rust ([`base/consts.rs:180`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/consts.rs#L180)) and in [`road.ts:32`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/road.ts#L32). No test compares the two values: external coupling. | [6](06-coupling.md) |
| **Track file format** | The bytes of a track file, its two layouts, and what the reader checks at each step. | `02 01 0e` starts the LANES section: tag 2, layout 1, 14 bytes of payload. | [7](07-track-file.md) |
| **Data path** | How the vertices go from WebAssembly memory to the GPU with no copy, and how big each store is. | At `s = 0`, one frame of `track.bin` uploads 113,952 bytes. One frame of `home.bin` uploads 1,552 bytes. | [8](08-wasm-to-gpu.md) |
| **Projection** | How a point in the world becomes a pixel and a depth, and where the camera's seat enters. | The road edge 10 m ahead and 3.25 m to the right goes to pixel (839, 474) of a 1,600 × 900 canvas. | [9](09-point-to-pixel.md) |
| **Errors** | Which check runs at load, at compose and at draw, and how a code becomes a sentence. | A lane span with 9 lanes stops the load with `Error("LANE_COUNT")`. `ERROR_MESSAGES["LANE_COUNT"]` gives the sentence. | [10](10-errors.md) |
| **Testing** | The test layers: what each one runs, what it can catch, and what no test covers. | The baseline gate fails when one bit of one frame of `home.bin` or `track.bin` changes. | [11](11-testing.md) |
| **Extension** | Every step that a new layer takes, in the order of the work. | A layer with its own track data takes 48 steps in 29 files. 25 of the steps are in `engine.rs`, `config_wire.rs` and `scene.ts`. | [12](12-adding-a-layer.md) |
| **Gaps and decisions** | What does not work as a reader expects, the comments that no longer match the code, and the decisions that wait for Tiger. | The first 24 bytes of `home.bin` load as a valid track with a route only. A placed-only scenery track reports a scenery store of 0 bytes. | [13](13-known-gaps.md) |

## Read the documents in this order

| Step | Document | What you learn |
|---|---|---|
| 1 | [How it works](01-how-it-works.md) | The inputs, the three stages, and how the modules work together |
| 2 | [The engine: modules](02-engine-modules.md) | Each Rust module and owner folder: its problem, its in → fn → out |
| 3 | [The engine: structs and methods](03-engine-structs.md) | `Engine`, the value block, `Core`, `Camera` and the four layer structs |
| 4 | [The binding](04-binding.md) | `createScene`, the passes, the errors, the helpers |
| 5 | [Class diagrams](05-class-diagrams.md) | The structs and classes, and what holds what |
| 6 | [Coupling](06-coupling.md) | How tightly each part is tied, with evidence and an opinion |
| 7 | [The track file, byte by byte](07-track-file.md) | `home.bin` cut into its sections |
| 8 | [From WebAssembly to the GPU](08-wasm-to-gpu.md) | The stores, the views and one frame's bytes |
| 9 | [From a point to a pixel](09-point-to-pixel.md) | The camera and the projection, with real numbers |
| 10 | [Errors](10-errors.md) | Which check runs at load, at `createScene` and at draw |
| 11 | [How it is tested](11-testing.md) | Each test layer: what it runs and what it can catch |
| 12 | [How to add a layer](12-adding-a-layer.md) | Every place that a new layer touches |
| 13 | [Known gaps and open decisions](13-known-gaps.md) | What does not work as a reader expects, and what waits for Tiger |

**How to read a document.** Each document starts with **In short**. Each one ends with a **Sources** line:
the files and the commands that its facts come from.

**Not in these documents.** The build flavors get one paragraph in [1. How it works](01-how-it-works.md)
and no page of their own. The shaders' fragment math (the dash pattern, the cloud shape) is not
explained.

Sources: `git log -1` at `1dc9e10`; `git log 878ceca..1dc9e10`; `packages/wasm-engine/src/**/*.rs`;
`packages/engine-binding/src/**`; the built `dist-core/wasm_engine.d.ts`; the board,
`.claude/tasks/_library-extraction.md`.
