# 2. The engine: modules

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 1. How it works](01-how-it-works.md) · [3. The engine: structs and methods →](03-engine-structs.md)

## In short

The engine crate has 21 modules in `packages/wasm-engine/src/`. This page gives each module that is not
a struct's home one card: the problem it solves, a comparison, **in → fn → out** with real values, who
calls it, and its limit. The structs (`Engine`, `Core`, `Camera` and the four layers) are in
[3. The engine: structs and methods](03-engine-structs.md).

## The module map

| Group | Modules | Job |
|---|---|---|
| Façade | `engine.rs` | The one `#[wasm_bindgen]` struct. See page 3. |
| State and camera | `core.rs`, `camera.rs` | The route, the playhead, the camera. See page 3. |
| Layers | `road_layer.rs`, `field_layer.rs`, `scenery_layer.rs`, `text_layer.rs` | One struct per layer, with its emit. See page 3. |
| Input | `config_wire.rs`, `decode.rs`, `varint.rs`, `contract.rs` | Read the track, hold the schema, check the rules |
| Route | `polyline.rs`, `track.rs` | GPS text → segments → sample table |
| Shared math | `geometry.rs`, `spring.rs`, `expr.rs`, `vec.rs`, `consts.rs` | Pure functions and numbers that several modules use |
| Glue | `lib.rs`, `macros.rs`, `test_ext.rs` | Module list, code generation, the test-only API |

## Input

### `config_wire.rs` — the track file codec (1,533 lines)

- **Problem it solves.** A page needs the track in a small binary form. A fetched file can be broken or
  hostile, so the reader must never panic.
- **A comparison.** Protobuf: each section is a tag, a length and a payload, and numbers are varints.
  One difference: inside a payload the fields have fixed positions, with no field numbers.
- **in → fn → out**
  ```text
  in:   05 01 01 14 10 65 77 73 72 41 … (home.bin, 343 B)
  fn:   decode(bytes)
  out:  EngineConfig { polyline: "ewsrAoi`fR~qCre@", elevation: Some("??"), lane_spans: [1 span],
                       fields: [1 span], fields_atlas: Some(2×2), scenery: Some(16 objects), text: None }
  ```
  `encode(&EngineConfig)` is the inverse. Only the studio flavor exports it (`encode_config_bytes`).
- **Who calls it.** `Engine::from_config_bytes` ([`engine.rs:159-170`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L159-L170)).
- **Limit.** A file cut exactly between two sections is still a legal file, with fewer layers. The
  numbers are lossy but bounded: a metre value keeps 1 cm. Details: [7. The track file](07-track-file.md).

### `decode.rs` — the JS object reader (studio flavor only, 710 lines)

- **Problem it solves.** The studio builds a new track from a live JS object each time its author types.
- **A comparison.** A hand-written serde: one typed getter for each key, with no library.
- **in → fn → out**
  ```text
  in:   { polyline: "ewsrAoi`fR~qCre@", laneSpans: [{ start: 0, end: 2650, laneCount: 3 }] }
  fn:   EngineConfig::decode(&JsValue)
  out:  an EngineConfig (the type that config_wire::decode gives), or Error("laneCount") when that
        key is missing
  ```
- **Who calls it.** `Engine::new` and `encode_config_bytes`. Both exist only with the `studio` feature
  ([`lib.rs:57-58`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/lib.rs#L57-L58)).
- **Limit.** An error message is the failing **key**, not a code from the message tables.

### `varint.rs` — the number codec (72 lines)

- **Problem it solves.** Most numbers in a track are small. A varint stores a small number in one byte.
- **A comparison.** Protobuf's `sint32`: zig-zag, then LEB128.
- **in → fn → out**
  ```text
  in:   d0 ac 20                       (the end of the home lane span)
  fn:   read_svarint → 265000, then ÷ 100 (the metre grain, config_wire.rs:104)
  out:  2650.0 m
  ```
  Source of the grain: [`config_wire.rs:104`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L104).
- **Who calls it.** `config_wire.rs`. `polyline.rs` uses only its `zigzag` step.
- **Limit.** `read_uvarint` reads at most 5 bytes, then fails with `None` ([`varint.rs:44-58`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/varint.rs#L44-L58)).

### `contract.rs` — the schema and the rules (1,299 lines)

- **Problem it solves.** All inputs must become one set of Rust types, and each layer has rules that a
  track must obey. Both live here, as plain data and pure functions.
- **A comparison.** A database schema with its constraints.
- **in → fn → out**
  ```text
  in:   home's scenery, with object 3 (s = 14.99) changed to rotation_origin: [1.2, 0]; track 2699.17 m
  fn:   validate_scenery(config, track_length)
  out:  Err(SceneryError::Origin) → code "SCENERY_ORIGIN"   (or Ok, with the objects sorted by s)
  ```
- **Who calls it.** `Engine::from_parts`, the layer constructors, both readers, `test_ext.rs`.
- **Limit.** It knows every layer's schema. The rule tables: E1–E6 (field), L1–L6 (lanes, checked in
  `track.rs`), O1–O11 (scenery), T1–T8 (text).

## Route

### `polyline.rs` — GPS text to segments (258 lines)

- **Problem it solves.** The route arrives as a Google-encoded polyline: latitude and longitude as text.
  The engine needs straight and curved segments in metres.
- **A comparison.** A GPS trace that a map app turns into "go 2.7 km straight".
- **in → fn → out**
  ```text
  in:   "ewsrAoi`fR~qCre@" + elevation "??"
  fn:   encoded_to_segments → decode, project_enu, dedupe, xz_to_segments
  out:  [TrackSegment { length: 2699.17 m, kind: Straight, slope: 0 }]
  ```
  The two points are (13.70499, 100.76840) and (13.68147, 100.76222).
- **Who calls it.** `Engine::from_parts` ([`engine.rs:380`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L380)).
- **Limit.** `read_varint` has no cap on its shift. The comment says that its input is baked at build
  time ([`polyline.rs:14-17`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/polyline.rs#L14-L17)), but the route now comes from the track file. See [13](13-known-gaps.md).

### `track.rs` — segments to the sample table (537 lines)

- **Problem it solves.** Each frame must find the road's position, heading and width at any `s` fast.
  So the route is sampled once, at load.
- **A comparison.** A lookup table of a function, built once.
- **in → fn → out**
  ```text
  in:   [2699.17 m straight], lane span [0, 2650) with 3 lanes, ds = 0.5
  fn:   validate_lanes → split_segments_at(lane_breakpoints) → integrate_track → assign_lane_widths/types
  out:  63 TrackPoints. A straight gives one sample at each end. The lane taper at 2650 m adds a
        sample every 0.5 m from 2635 m to 2665 m.
  ```
- **Who calls it.** `Engine::from_parts` and `test_ext.rs`.
- **Limit.** A lane span makes the table denser only where the width changes.

## Shared math

| Module | Problem it solves | Example in → fn → out | Called by |
|---|---|---|---|
| `geometry.rs` (335 lines) | The emit helpers that several layers share, and the store sizes | `dash_anchor(37.0)` → `36.0`: whole 12 m dash periods, so the dash does not slide | the layer files |
| `spring.rs` (342 lines) | A scenery or text property that springs towards a value | `eval_chain(spec, d)` → the value at approach distance `d`, closed form | `SceneryLayer`, `TextLayer` |
| `expr.rs` (695 lines) | A shape equation such as `16*sin(t)^3` | `parse(text)` → a postfix program, once. `eval_expr(program, t)` → an `f32`, each frame | `decode.rs`, the layers |
| `vec.rs` (28 lines) | One 3D vector type | `a.sub(b)`, `a.dot(b)` | everything that projects |
| `consts.rs` (267 lines) | The numbers that two or more places must agree on | `NEAR_PLANE = 0.25`, `VIEW_DISTANCE = 160.0`, `FLOATS_PER_VERTEX = 12` | 12 modules |

**`geometry.rs` limit.** It is not a pure "shared" module. `emit_field_trapezoid` and `clip_lambda` serve
only the field, and `layout` and `GlyphQuad` serve only text. They sit outside those layers' files.

**`expr.rs` limit.** A program has caps: 8,192 characters, 2,048 tokens, 4,096 instructions and a stack
of 16 ([`expr.rs:47-54`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/expr.rs#L47-L54)). The wire reader proves the stack depth again for a program that comes in a
track file (`validate_program`).

## Glue

| Module | Problem it solves | How |
|---|---|---|
| `lib.rs` (99 lines) | The module list and the paths that `tests/` use | `mod` lines and flat `pub use` re-exports |
| `macros.rs` (134 lines) | Four layers need the same three zero-copy methods | `zero_copy_pass!` writes `max_*_draw_bytes`, `fill_*_and_view` and `refill_*` for one layer. `push_quad4!` writes the 4 corners of a quad |
| `test_ext.rs` (222 lines) | The tests need methods that the page must not have | trait `EngineTestExt`: `demo*`, `vertex_buffer`, `fill_vertex_buffer`. No `#[wasm_bindgen]`, so the `.wasm` drops them |

Sources: `wc -l packages/wasm-engine/src/*.rs`; the files named; the values from a scratch program
that loads `tests/fixtures/home.bin` at `878ceca`.
