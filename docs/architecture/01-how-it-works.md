# 1. How it works

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [2. The engine: modules →](02-engine-modules.md)

## In short

moveby has two packages. The Rust engine knows the route, the camera and the shapes. The JS binding
knows WebGL. A page gives the engine one track file, and gives the binding a canvas, a layer list and
the images. Then three stages run: **load** once, **compose** once, and **frame** many times.

## The two packages

| Package | Language | Ships as | Holds |
|---|---|---|---|
| `packages/wasm-engine` | Rust | a `.wasm` file plus wasm-bindgen glue (`dist/`, `dist-core/`) | the track file codec, the checks, the route, the camera, every layer's vertex emit |
| `packages/engine-binding` | TypeScript + GLSL | TS source (`./scene`, `./client`) | `createScene`, one pass for each layer, the shaders, the error messages |

The binding imports only the engine's **type** (`import type { Engine }`, [`scene.ts:9`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L9)). The page loads
the `.wasm` and gives the engine object to `createScene`.

**Two flavors.** One crate builds two `.wasm` files (`Cargo.toml` `[features]`). `dist/` (the default
`studio` feature) adds `new Engine(jsObject)` and `encode_config_bytes`, which the studio needs to build
a track. `dist-core/` (`--no-default-features`) reads only bytes: its one constructor is
`Engine.from_config_bytes`. Both flavors run the same checks and the same emit, so one track gives the same
frames on both. Sizes at `878ceca`: `dist-core` 146,723 B, `dist` 230,680 B.

## The inputs

| Input | Its shape | Who receives it | When |
|---|---|---|---|
| Track file | `Uint8Array`, format 5 (see [7. The track file](07-track-file.md)) | `Engine.from_config_bytes(bytes)` | load |
| A JS object (studio flavor only) | `{ polyline, elevation?, laneSpans?, fields?, fieldsAtlas?, scenery?, text? }` | `new Engine(config)` | load |
| Layer list | `Layer[]`, made by `backdrop()`, `road()`, `field()`, `sky()`, `scenery()`, `text()` | `createScene(canvas, engine, layers)` | compose |
| Images | `TexImageSource`: `field({ atlas, textures })`, `scenery({ atlas })`, `text({ atlas })` | the layer factories | compose |
| Canvas | `HTMLCanvasElement` | `createScene` | compose |
| Movement | `seek(metres)`, or `update(dt)` with `set_velocity` and `set_paused` | the engine | each frame, before `draw()` |

The engine owns the movement state: `position`, `time`, `velocity` and `paused` live in `Core`
([`core.rs:13-36`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/core.rs#L13-L36)). `update(dt)` adds `velocity·dt` to `position` and `dt` to `time`, except when paused
([`core.rs:86-89`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/core.rs#L86-L89), [`engine.rs:200-208`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L200-L208)). The default velocity is 10 m/s ([`engine.rs:407`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L407)). `scene.draw()`
never moves the engine. A test checks this ([`scene-gl.test.mts:137`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/tests/scene-gl.test.mts#L137)).

## Stage 1: load

```mermaid
sequenceDiagram
  participant Page
  participant E as Engine
  participant W as config_wire
  participant P as polyline + track
  participant L as layer structs
  Page->>E: from_config_bytes(bytes)
  E->>W: decode(bytes)
  W-->>E: EngineConfig (or WireError → code)
  E->>P: encoded_to_segments, validate_lanes, split, integrate_track
  P-->>E: sample table (or ELEV_MISMATCH, LANE_*, TRACK_EMPTY)
  E->>E: Core::new(samples, 10.0)
  E->>L: check fields, SceneryLayer::new, TextLayer::new, check field atlas
  L-->>E: layer structs (or FIELD_*, SCENERY_*, TEXT_*)
  E->>L: RoadLayer::new, FieldLayer::new (each sizes its store)
  E-->>Page: Engine
```

Every check runs before the engine exists. A fault throws an `Error` whose message is a code, and no
engine is made ([`engine.rs:371-431`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L371-L431)). The stores get their final size here, so no frame allocates
them again.

## Stage 2: compose

```mermaid
sequenceDiagram
  participant Page
  participant S as createScene
  participant E as Engine
  participant C as canvas
  participant P as passes
  Page->>S: createScene(canvas, engine, [backdrop(), road(), sky(), scenery({ atlas })])
  S->>S: listByKind: LAYER_DUPLICATE?
  S->>E: layers()
  E-->>S: [1, 2, 4] (the declared tags)
  S->>S: checkDeclared: LAYER_UNLISTED? LAYER_MISSING?
  S->>S: checkImages: *_IMAGE_MISSING?
  S->>C: getContext("webgl", { alpha: false })
  C-->>S: gl (or null → WEBGL_UNSUPPORTED)
  S->>P: new RoadPass, SkyPass, SceneryPass … (only the listed ones)
  P->>E: max_*_draw_bytes, depth_bounds, camera_depth
  P->>P: compile shaders, size the GL stores, upload the images
  S-->>Page: Scene
```

The list checks run before `getContext` ([`scene.ts:241-249`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L241-L249)), so a rejected list leaves no GL state.
The two capacity checks (`SCENERY_CAPACITY`, `TEXT_CAPACITY`) run later, inside the pass constructors.
See [10. Errors](10-errors.md).

## Stage 3: one frame

```mermaid
sequenceDiagram
  participant Page
  participant S as Scene
  participant E as Engine
  participant P as passes
  participant G as GPU
  Page->>E: seek(s) or update(dt)
  Page->>S: draw()
  S->>E: set_aspect(w / h), horizon_ndc_y()
  S->>G: viewport, clear
  loop road → field → (sky fill) → sky → scenery → text, listed ones only
    S->>P: draw()
    P->>E: fill_*_and_view()
    E-->>P: view over WebAssembly memory
    P->>G: bufferSubData(view), uniforms, drawElements
  end
```

The order is the library's, not the page's ([`scene.ts:224-231`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L224-L231)). The road and the field are opaque and
write depth. The backdrop then paints the sky colour above the horizon row, colour only, so depth
survives. The sky, scenery and text blend, so they come last and read that depth.

The clear and the draw order, from [`scene.ts:217-231`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L217-L231):

```ts
if (this.backdrop) this.backdrop.clearToGround();
else gl.clear(gl.DEPTH_BUFFER_BIT);

// Keep the nearest fragment of each pixel. LEQUAL, not LESS: text may sit at a billboard's depth.
gl.enable(gl.DEPTH_TEST);
gl.depthFunc(gl.LEQUAL);

// THE ORDER is a correctness rule, and it is the library's, not the page's. Road and field are opaque
// and write depth. Scenery and text blend, so they need that depth and must come after the sky.
this.road?.draw();
this.field?.draw();
this.backdrop?.fillSky(horizonRow, canvas.width, canvas.height);
this.sky?.draw(engine, horizonRow, canvas.width, canvas.height);
this.scenery?.draw();
this.text?.draw();
```

## How the modules work together

```mermaid
flowchart TB
  subgraph JS["engine-binding"]
    scene["scene.ts<br/>createScene, LayeredScene"] --> passes["passes/*.ts<br/>one class per layer"]
    passes --> utils["utils.ts"]
    passes --> shaders["shaders/*.glsl"]
    scene --> errors["errors.ts"]
    utils --> errors
  end
  subgraph RS["wasm-engine"]
    engine["engine.rs<br/>Engine façade"] --> core["core.rs<br/>Core"]
    engine --> layers["road / field / scenery / text<br/>_layer.rs"]
    engine --> wire["config_wire.rs"]
    engine --> track["track.rs + polyline.rs"]
    layers --> core
    layers --> geometry["geometry.rs"]
    layers --> anim["spring.rs + expr.rs"]
    core --> camera["camera.rs"]
    wire --> contract["contract.rs<br/>schema + checks"]
    layers --> contract
  end
  passes -.->|"Engine methods (wasm-bindgen)"| engine
  scene -.->|"layers()"| engine
```

- **The JS side calls only `Engine` methods.** No pass sees a Rust struct. Each pass holds the engine
  and calls the methods of its own layer: `fill_field_and_view`, `field_draw_ranges` and so on.
- **The `Engine` struct is a façade.** It holds one `Core` and one struct for each layer
  ([`engine.rs:31-50`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L31-L50)). Each `#[wasm_bindgen]` method forwards to the core or to one layer.
- **A layer reads the core and never another layer.** No layer file names another layer struct in code;
  the only mentions are in comments.
- **The draw order lives in one place:** `LayeredScene::draw` ([`scene.ts:191-232`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L191-L232)).

## The data at each seam

| Seam | From → to | What crosses |
|---|---|---|
| Load | page → engine | the track file bytes |
| Fault | engine → page | an `Error` whose message is a code, for example `WIRE_SECTION` |
| Compose | engine → binding | `layers()`: a `Uint8Array` of tags, and the store sizes in bytes |
| Frame, uniforms | engine → pass | small arrays and numbers: `camera_basis()` (6 floats), `aspect()`, `dash_anchor()` |
| Frame, vertices | engine → pass | one view for each layer: road records of 12 floats, others of 5 |
| Frame, ranges | engine → pass | `field_draw_ranges()`, `field_atlas_draw_ranges()`, `text_draw_ranges()` |
| Upload | pass → GPU | `bufferSubData(view)` into a GL store with a size fixed at compose |

Sources: `engine.rs`, `core.rs`, `scene.ts`, `passes/*.ts`, `Cargo.toml`; sizes from `ls -la dist*/`
at `878ceca`.
