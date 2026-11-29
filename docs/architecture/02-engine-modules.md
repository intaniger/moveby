# 2. The engine: modules

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 1. How it works](01-how-it-works.md) · [3. The engine: structs and methods →](03-engine-structs.md)

## In short

The engine crate has 40 module files in `packages/wasm-engine/src/`. Since `lib-split-by-owner`, each owner
has a folder: `base/` (the leaves), `route/`, `anim/` and `layers/<name>/`. Each owner keeps its schema, its
rules and its section codec beside it. This page gives each module that is not a struct's home one card:
the problem it solves, a comparison, **in → fn → out** with real values, who calls it, and its limit. The
structs (`Engine`, `Core`, `Camera` and the four layers) are in
[3. The engine: structs and methods](03-engine-structs.md).

## The module map

| Group | Modules | Job |
|---|---|---|
| Façade | `engine.rs` | The one `#[wasm_bindgen]` struct. See page 3. |
| State and camera | `core.rs`, `camera.rs` | The route, the playhead, the camera. See page 3. |
| Layers | `layers/road.rs`, `layers/field.rs`, `layers/scenery.rs`, `layers/text.rs` | One struct per layer, with its emit. See page 3. |
| Layer parts | `layers/field/{schema,wire,mesh}.rs`, `layers/scenery/{schema,wire}.rs`, `layers/text/{schema,wire,layout}.rs` | Each layer's types and rules, its section codec, its own geometry helpers |
| Input | `config_wire.rs`, `contract.rs`, `decode.rs`, `base/wire.rs`, `base/varint.rs` | Read the track's frame, hold the envelope, read the JS object, the byte primitives |
| Route | `route/polyline.rs`, `route/track.rs`, `route/sample.rs`, `route/schema.rs`, `route/wire.rs` | GPS text → segments → sample table, the lane rules, the per-frame lookup |
| Animation | `anim/schema.rs`, `anim/spring.rs`, `anim/wire.rs` | The animation types that scenery and text share, their evaluator, their codecs |
| Shared base | `base/consts.rs`, `base/vec.rs`, `base/expr.rs`, `base/atlas.rs`, `base/color.rs` | Pure functions and numbers that several owners use |
| Glue | `lib.rs`, `macros.rs`, `test_ext.rs`, and the four folder files `base.rs`, `route.rs`, `anim.rs`, `layers.rs` | Module lists, code generation, the test-only API |

**The import rule.** `base/` imports only `base/`. A file under `layers/` never imports another layer's
folder. Only the top level (`engine.rs`, `contract.rs`, `config_wire.rs`, `decode.rs`, `test_ext.rs`) may
name every owner ([`contract.rs:1-6`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/contract.rs#L1-L6)). A script over every `use crate::` line at `1dc9e10` finds no
exception.

## Input

### `config_wire.rs` — the track file's frame (269 lines)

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
- **What it holds now.** Only the frame: the format byte, the tag loop, the version rule for each tag, and
  `write_route`. Each section's payload codec lives with its owner: `route/wire.rs` (ROUTE read, LANES),
  `layers/field/wire.rs`, `layers/scenery/wire.rs`, `layers/text/wire.rs`. Those call the shared leaves in
  `anim/wire.rs` (springs, programs) and `base/wire.rs` (`Reader`, `WireError`, the grains).
- **Who calls it.** `Engine::from_config_bytes` ([`engine.rs:183-194`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L183-L194)).
- **Limit.** A file cut exactly between two sections is still a legal file, with fewer layers. The
  numbers are lossy but bounded: a metre value keeps 1 cm. Details: [7. The track file](07-track-file.md).

### `decode.rs` — the JS object reader (studio flavor only, 727 lines)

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
  ([`lib.rs:62-63`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/lib.rs#L62-L63)).
- **Limit.** An error message is the failing **key**, not a code from the message tables.

### `base/varint.rs` — the number codec (72 lines)

- **Problem it solves.** Most numbers in a track are small. A varint stores a small number in one byte.
- **A comparison.** Protobuf's `sint32`: zig-zag, then LEB128.
- **in → fn → out**
  ```text
  in:   d0 ac 20                       (the end of the home lane span)
  fn:   read_svarint → 265000, then ÷ 100 (the metre grain, base/wire.rs:73)
  out:  2650.0 m
  ```
  Source of the grain: [`base/wire.rs:73`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/wire.rs#L73).
- **Who calls it.** `base/wire.rs` (the `Reader` and the writers). `route/polyline.rs` uses only its
  `zigzag` step.
- **Limit.** `read_uvarint` reads at most 5 bytes, then fails with `None` ([`base/varint.rs:44-58`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/varint.rs#L44-L58)).

### `contract.rs` and the `schema.rs` files — the envelope, the schemas and the rules

- **Problem it solves.** All inputs must become one set of Rust types, and each layer has rules that a
  track must obey. `contract.rs` (31 lines) now holds only the envelope, `EngineConfig`. Each owner holds its
  own types and rules: `route/schema.rs` (80, lanes), `layers/field/schema.rs` (191), `layers/scenery/schema.rs`
  (412), `layers/text/schema.rs` (309), `anim/schema.rs` (416, the shared animation types), `base/atlas.rs`
  (72, the grid) and `base/color.rs` (11, the colour check).
- **A comparison.** A database schema with its constraints, one table file per owner.
- **in → fn → out**
  ```text
  in:   home's scenery, with object 3 (s = 14.99) changed to rotation_origin: [1.2, 0]; track 2699.17 m
  fn:   validate_scenery(config, track_length)          (layers/scenery/schema.rs)
  out:  Err(SceneryError::Origin) → code "SCENERY_ORIGIN"   (or Ok, with the objects sorted by s)
  ```
- **Who calls it.** `Engine::from_parts`, the layer constructors, both readers, `test_ext.rs`.
- **Limit.** The rule tables: E1–E6 (field), L1–L6 (lanes, checked in `route/track.rs`), O1–O13 (scenery;
  O12 and O13 are the placed assets and objects of `lib-world-objects`), T1–T8 (text).

## Route

### `route/polyline.rs` — GPS text to segments (279 lines)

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
- **Who calls it.** `Engine::from_parts` ([`engine.rs:393-394`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L393-L394)).
- **Limit.** `read_varint` now stops after 13 chunks, so it never shifts past 64 bits
  ([`route/polyline.rs:22-39`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/route/polyline.rs#L22-L39)). It cannot return a typed error: a bad varint ends the decode, and the
  route then has too few points (`TRACK_EMPTY`). A byte outside the polyline alphabet still decodes to a
  wrong value, with no error.

### `route/track.rs` — segments to the sample table (545 lines)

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
| `route/sample.rs` (89 lines) | Look up the road between two samples, and size the window | `sample_between(a, b, s)` → one `TrackPoint`. `max_window_quads(samples)` → the densest 160 m window's quad count | `Core`, the road and field emits |
| `layers/road.rs` `dash_anchor` | Keep the dash from sliding | `dash_anchor(37.0)` → `36.0`: whole 12 m dash periods | `RoadLayer` |
| `layers/field/mesh.rs` (153 lines) | The ground's own geometry: tile anchor, λ clip, trapezoid emit, store size | `max_field_floats(samples, n_spans)` → the field store size | `FieldLayer` |
| `layers/text/layout.rs` (63 lines) | Lay out a string's glyph quads once | `layout(text, glyphs, base, mpp)` → `Vec<GlyphQuad>` | `TextLayer::new` |
| `base/atlas.rs` (72 lines) | One grid sheet, its cell cap and its cell UV | `grid_cell_uv` → a cell rect, ½ texel in from each edge | field, scenery |
| `anim/spring.rs` (344 lines) | A scenery or text property that springs towards a value | `eval_chain(spec, d)` → the value at approach distance `d`, closed form | `SceneryLayer`, `TextLayer` |
| `base/expr.rs` (696 lines) | A shape equation such as `16*sin(t)^3` | `parse(text)` → a postfix program, once. `eval_expr(program, t)` → an `f32`, each frame | `decode.rs`, `anim/wire.rs`, the layers |
| `base/vec.rs` (28 lines) | One 3D vector type | `a.sub(b)`, `a.dot(b)` | everything that projects |
| `base/consts.rs` (224 lines) | The numbers that two or more places must agree on | `NEAR_PLANE = 0.25`, `VIEW_DISTANCE = 160.0`, `FLOATS_PER_VERTEX = 12`, `VALUES_CAMERA_SLOTS = 2` | 13 modules |

**`geometry.rs` is gone.** The old page named one limit here: field-only and text-only helpers sat in a
shared file. `lib-split-by-owner` moved each helper to its owner (`route/sample.rs`, `layers/field/mesh.rs`,
`layers/text/layout.rs`, `base/atlas.rs`, `layers/road.rs`).

**`base/expr.rs` limit.** A program has caps: a stack of 16, 8,192 characters, 2,048 tokens and 4,096
instructions ([`base/expr.rs:48-55`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/expr.rs#L48-L55)). The wire reader proves the stack depth again for a program that
comes in a track file (`validate_program`).

## Glue

| Module | Problem it solves | How |
|---|---|---|
| `lib.rs` (109 lines) | The module list and the paths that `tests/` use | `mod` lines and flat `pub use` re-exports. The old paths `wasm_engine::consts`, `expr`, `vec`, `polyline`, `track` still work |
| `base.rs`, `route.rs`, `anim.rs`, `layers.rs` (7–11 lines each) | One folder per owner | `mod` lines, and a doc line with the folder's import rule |
| `macros.rs` (176 lines) | Four layers need the same three zero-copy methods | `zero_copy_pass!` writes `max_*_draw_bytes`, `fill_*_and_view` and `refill_*` for one layer. Its third arm (`values_before [...]`) also hands the layer its slice of the value block. `push_quad4!` writes the 4 corners of a quad |
| `test_ext.rs` (315 lines) | The tests need methods that the page must not have | trait `EngineTestExt`: `demo*`, `vertex_buffer`, `fill_vertex_buffer`. No `#[wasm_bindgen]`, so the `.wasm` drops them |

Sources: `find packages/wasm-engine/src -name '*.rs' | xargs wc -l`; the files named; the values from a
scratch test that loads `tests/fixtures/home.bin` at `1dc9e10`; a script over every `use crate::` line.
