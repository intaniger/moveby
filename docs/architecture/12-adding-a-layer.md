# 12. How to add a layer

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 11. How it is tested](11-testing.md) · [13. Known gaps and open decisions →](13-known-gaps.md)

## In short

A new layer that has its own track data takes 44 steps in 26 files. More than half of the steps are in
three hub files: `engine.rs`, `config_wire.rs` and `scene.ts`. This page lists every place, in the
order in which you would make them. It follows the text layer, the last layer that was added, place
by place. **Nobody has added a layer from this list yet.** It comes from reading the code at `878ceca`.

The example name below is `rain`. Tags 6 and 7 are reserved ([`config_wire.rs:77-78`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L77-L78)), so `rain` would
take tag 8.

## Rust: the data and its rules

| # | File | What to add | The text layer's version |
|---|---|---|---|
| 1 | `contract.rs` | `RainConfig` and its parts, `RainError` with `code()`, `validate_rain(config, track_length)` | `TextConfig`, `TextError` ([`:991-1015`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/contract.rs#L991-L1015)), `validate_text` ([`:1212`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/contract.rs#L1212)) |
| 2 | `contract.rs` | `pub rain: Option<RainConfig>` on `EngineConfig` | [`contract.rs:140`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/contract.rs#L140) |
| 3 | `consts.rs` | `RAIN_FLOATS_PER_VERTEX` | `TEXT_FLOATS_PER_VERTEX` ([`:245`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/consts.rs#L245)) |

## Rust: the layer struct

| # | File | What to add | The text layer's version |
|---|---|---|---|
| 4 | `rain_layer.rs` (new) | `struct RainLayer { vbuf, max_floats, … }`, `new(&Core, RainConfig) -> Result`, `emit(&self, &Core, &mut Vec<f32>)` | `text_layer.rs` |
| 5 | `lib.rs` | `mod rain_layer;` and the `pub use` of the new public types | [`lib.rs:69`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/lib.rs#L69), [`:81-88`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/lib.rs#L81-L88) |

The emit must read only `Core`. It must size its store in `new`, so that `vbuf` never grows. It must
drop a whole quad on the CPU when one corner is too near (see [9](09-point-to-pixel.md)).

## Rust: the façade

| # | `engine.rs` | The text layer's version |
|---|---|---|
| 6 | `use crate::rain_layer::RainLayer;` | [`:24`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L24) |
| 7 | the field `#[wasm_bindgen(skip)] pub rain: Option<RainLayer>` | [`:49`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L49) |
| 8 | a `zero_copy_pass!(optional rain, max_rain_draw_bytes, fill_rain_and_view, refill_rain, vbuf, […], max_floats, emit, "…why the bound holds…")` | [`:84-94`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L84-L94) |
| 9 | `rain: None` in `from_core` | [`:113`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L113) |
| 10 | `cfg.rain` in `new` and in `from_config_bytes` | [`:146`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L146), [`:168`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L168) |
| 11 | the `from_parts` parameter, `RainLayer::new` with its error map, and `engine.rain = rain`, at a chosen place in the check order | [`:378`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L378), [`:417-419`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L417-L419), [`:429`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L429) |
| 12 | `(SectionTag::Rain, self.rain.is_some())` in `layers()` | [`:180`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L180) |
| 13 | a range getter, if the layer draws more than one range | `text_draw_ranges` ([`:354-358`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L354-L358)) |

The place in the check order (step 11) decides which code a track with two faults reports. Write it down
in the layer's RFC.

## Rust: the two readers

| # | File | What to add | The text layer's version |
|---|---|---|---|
| 14 | `config_wire.rs` | `Rain = 8` in `SectionTag`, and its `TryFrom` arm | [`:85`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L85), [`:97`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L97) |
| 15 | `config_wire.rs` | in `encode`: write the section when the config has the layer | [`:220-224`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L220-L224) |
| 16 | `config_wire.rs` | `write_rain` and `read_rain` | `write_text` ([`:693`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L693)), `read_text` ([`:1499`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L1499)) |
| 17 | `config_wire.rs` | in `read_sections`: a `let mut rain`, the match arm, and the field of the result | [`:920`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L920), [`:945`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L945), [`:958`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L958) |
| 18 | `config_wire.rs` | the module doc's frame table | [`:10-14`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L10-L14) |
| 19 | `decode.rs` (studio) | `RainConfig::decode`, and `rain: opt_object(config, "rain")` | [`:672-679`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/decode.rs#L672-L679), [`:704`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/decode.rs#L704) |

## Rust: the tests

| # | File | What to add |
|---|---|---|
| 20 | `test_ext.rs` | `demo_with_rain`, `rain_buffer`, `fill_rain_buffer` |
| 21 | `tests/rain_test.rs` (new) | the rules and the emit, behind pure functions |
| 22 | `tests/config_wire_test.rs` | the round trip, and the subset and order tests with the new tag |
| 23 | `tests/layers_test.rs` | the subsets of five optional tags |
| 24 | `tests/baseline_test.rs` | a frame part `rain`. A new part changes **every** golden line, also for a fixture with no rain, so the RFC that adds the layer must bless the goldens. The other choice: no part until a fixture has the layer |
| 25 | `tests/absent_layer_test.rs`, `tests/absent_layer_wasm_test.rs` | what a track with no rain answers: size 0, an empty view, empty ranges |
| 26 | `tests/decode_wasm_test.rs`, `tests/config_wire_wasm_test.rs` | the JS object reader and the byte reader, through the real `.wasm` |

## JS: the pass

| # | File | What to add | The text layer's version |
|---|---|---|---|
| 27 | `passes/rain.ts` (new) | `RAIN_ERRORS` and `class RainPass { constructor(gl, engine); setRainAtlas?(image); draw() }`, with `disableAttributes` after each draw | `passes/text.ts` |
| 28 | `passes/index.ts` | `export * from "./rain";` | [`:5`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/index.ts#L5) |
| 29 | `shaders/rain.vert.glsl`, `rain.frag.glsl` | the program, with `depthNdc` and `project()` copied exactly | `text.vert.glsl` |

## JS: the scene

| # | `scene.ts` | The text layer's version |
|---|---|---|
| 30 | import `RainPass` and `RAIN_ERRORS` | [`:13-14`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L13-L14) |
| 31 | re-export `RAIN_ERRORS` | [`:19`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L19) |
| 32 | `{ kind: "rain"; … }` in the `Layer` union | [`:30`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L30) |
| 33 | the factory `rain(…)` | [`:67-69`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L67-L69) |
| 34 | `...RAIN_ERRORS` in `ERROR_MESSAGES` | [`:90`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L90) |
| 35 | `8: "rain"` in `SECTION_LAYER` | [`:111`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L111) |
| 36 | the image check, if the layer draws from an image | [`:137`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L137), [`:145`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L145) |
| 37 | the field `private rain: RainPass \| null` | [`:164`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L164) |
| 38 | the constructor block | [`:185-188`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L185-L188) |
| 39 | `this.rain?.draw()` at its place in the draw order | [`:231`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L231) |

The place in the draw order (step 39) is a correctness rule. An opaque layer that writes depth goes
before the sky fill. A blended layer goes after the sky, and it must not write depth.

## JS: the tests

| # | File | What to add |
|---|---|---|
| 40 | `tests/errors.test.mts` | `RAIN_ERRORS` in `TABLES`; any code that only the binding raises in `NOT_FROM_THE_ENGINE` |
| 41 | `tests/recording-gl.mts` | the two shader files in `SHADER_FILES` |
| 42 | `tests/fake-engine.mts` | the new methods, and tag 8 in `layers()` |
| 43 | `tests/scene-gl.test.mts` | the subset tests; a new GL golden (bless only in the RFC that adds the layer) |
| 44 | `tests/webgl-buffer-upload.test.mts` | the store and the draw calls of the new pass |

## What this list shows

- **Three hub files hold 23 of the 44 steps:** `engine.rs` (8), `config_wire.rs` (5) and `scene.ts`
  (10). `contract.rs` adds 2, and five test files list every layer. This is seam 3, 4 and 9 on
  [6. Coupling](06-coupling.md).
- **No existing layer file changes.** That is the gain of "a layer reads the core and never another
  layer".
- **Some steps have no test that catches a miss:** the stride in step 27 against step 3, the tag in
  step 35 against step 14, and the copied shader math in step 29. See the table of hand-kept values on
  page 6.

Sources: `grep -n -i "text"` over `engine.rs`, `scene.ts`, `config_wire.rs`, `lib.rs`, `decode.rs` and
`contract.rs`; `git grep -l` over `packages/` for the text layer's names (`TextLayer`, `TextPass`,
`TEXT_ERRORS`, `fill_text_and_view`, …), at `878ceca`.
