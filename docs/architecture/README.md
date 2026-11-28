# moveby: how the code works today

These documents explain the code of **moveby** as it is now: the Rust engine (`packages/wasm-engine`)
and its WebGL binding (`packages/engine-binding`). They show what each module does, how the modules
work together, and where they are tied to each other.

The text uses ASD-STE100 Simplified Technical English: short sentences, active voice, one meaning for
each word. Code names, file paths and `file:line` references stay exact.

**Status.** The facts were read on 2026-11-28 at `878ceca`, which is `main`. That commit holds rows 3
and 4 of the board (`lib-tagged-track`, `lib-layer-composer`), and neither row has had a review yet.
Line numbers change when the review changes the code.

**These documents describe built code only.** The plan for the library (`road.json`, `scene.moveby`,
`scene.wasm`, `scene.draw(state)`) lives in
[`~/works/interactive-resume/docs/engine-library/`](../../../interactive-resume/docs/engine-library/README.md).
None of it is built yet.

## In short

A page loads one **track file** into the engine. The engine checks it and builds one **core** and one
struct for each layer that the track has. The page then makes a **scene** from a list of layers. Each
frame, the page moves the engine (`seek` or `update`) and calls `scene.draw()`. For each listed layer,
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
| **Section** | One tagged part of the track file. | the `LANES` section |
| **Tag** | The byte that names a section: 1 ROUTE, 2 LANES, 3 FIELD, 4 SCENERY, 5 TEXT. | `engine.layers()` → `[1, 2, 3, 4]` |
| **Engine** | The Rust struct `Engine`, and the JS class that wasm-bindgen makes from it. | `Engine.from_config_bytes(bytes)` |
| **Flavor** | One of the two builds of the engine. `dist/` (studio) also reads a JS object. `dist-core/` reads bytes only. | `@repo/wasm-engine/core` |
| **Route** | The line that the road follows. Every track has one. | 2 GPS points, 2,699 m |
| **`s`** | The distance along the route, in horizontal metres. | `position = 120` |
| **Sample table** | The route, sampled along `s`. Each sample is one `TrackPoint`. | `core.samples` |
| **Core** | The state that every layer reads: the sample table, `position`, `time`, velocity, pause and aspect. | `Core` (`core.rs`) |
| **Layer** | One thing that the library can draw: backdrop, road, field, sky, scenery or text. | `scenery()` |
| **Layer struct** | The Rust half of a layer: `RoadLayer`, `FieldLayer`, `SceneryLayer`, `TextLayer`. Backdrop and sky have none. | `engine.field` |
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

## Read the documents in this order

| Step | Document | What you learn | Your topic |
|---|---|---|---|
| 1 | [How it works](01-how-it-works.md) | The inputs, the three stages, and how the modules work together | 3, 3.1 |
| 2 | [The engine: modules](02-engine-modules.md) | Each Rust module: its problem, its in → fn → out | 1.1, 1.2 |
| 3 | [The engine: structs and methods](03-engine-structs.md) | `Engine`, `Core`, `Camera` and the four layer structs | 1.1, 1.2 |
| 4 | [The binding](04-binding.md) | `createScene`, the passes, the errors, the helpers | 1.1, 1.2 |
| 5 | [Class diagrams](05-class-diagrams.md) | The structs and classes, and what holds what | 2 |
| 6 | [Coupling](06-coupling.md) | How tightly each part is tied, with evidence and an opinion | 2.1 |
| 7 | [The track file, byte by byte](07-track-file.md) | `home.bin` cut into its sections | added |
| 8 | [From WebAssembly to the GPU](08-wasm-to-gpu.md) | The stores, the views and one frame's bytes | added |
| 9 | [From a point to a pixel](09-point-to-pixel.md) | The camera and the projection, with real numbers | added |
| 10 | [Errors](10-errors.md) | Which check runs at load, at `createScene` and at draw | added |
| 11 | [How it is tested](11-testing.md) | Each test layer: what it runs and what it can catch | added |
| 12 | [How to add a layer](12-adding-a-layer.md) | Every place that a new layer touches | added |
| 13 | [Known gaps and open decisions](13-known-gaps.md) | What does not work as a reader expects, and what waits for Tiger | added |

**How to read a document.** Each document starts with **In short**. Each one ends with a **Sources** line:
the files and the commands that its facts come from.

**Not in these documents.** The build flavors get one paragraph in [1. How it works](01-how-it-works.md)
and no page of their own. The shaders' fragment math (the dash pattern, the cloud shape) is not
explained.

Sources: `git log -1` at `878ceca`; `packages/wasm-engine/src/*.rs`; `packages/engine-binding/src/**`;
the built `dist-core/wasm_engine.d.ts`.
