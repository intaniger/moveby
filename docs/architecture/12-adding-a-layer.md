# 12. How to add a layer

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 11. How it is tested](11-testing.md) · [13. Known gaps and open decisions →](13-known-gaps.md)

## In short

A new layer that has its own track data takes 48 steps in 29 files. Since `lib-split-by-owner`, the
layer's schema, rules and section codec go into its own folder, `layers/<name>/`. More than half of the
steps are still in three hub files: `engine.rs`, `config_wire.rs` and `scene.ts`. This page lists every
place, in the order in which you would make them. It follows the text layer, the last layer that was
added, place by place. **Nobody has added a layer from this list yet.** It comes from reading the code
at `1dc9e10`.

The example name below is `rain`. Tags 6 and 7 are reserved ([`config_wire.rs:78-79`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L78-L79)), so `rain` would
take tag 8.

## Rust: the data and its rules

| # | File | What to add | The text layer's version |
|---|---|---|---|
| 1 | `layers/rain/schema.rs` (new) | `RainConfig` and its parts, `RainError` with `code()`, `validate_rain(config, track_length)` | `TextConfig` ([`:91-97`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/text/schema.rs#L91-L97)), `TextError` ([`:103-112`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/text/schema.rs#L103-L112)), `validate_text` ([`:203`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/text/schema.rs#L203)) |
| 2 | `contract.rs` | its `use` line, and `pub rain: Option<RainConfig>` on `EngineConfig` | [`contract.rs:11`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/contract.rs#L11), [`:29`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/contract.rs#L29) |
| 3 | `base/consts.rs` | `RAIN_FLOATS_PER_VERTEX` | `TEXT_FLOATS_PER_VERTEX` ([`:202`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/consts.rs#L202)) |

## Rust: the layer struct

| # | File | What to add | The text layer's version |
|---|---|---|---|
| 4 | `layers/rain.rs` (new) | `struct RainLayer { vbuf, max_floats, … }`, `new(&Core, RainConfig) -> Result`, `emit(&self, &Core, …, &mut Vec<f32>)`. If the layer takes values from the scene: `value_len` and `check_values` too | `layers/text.rs` |
| 5 | `layers.rs` | `pub(crate) mod rain;` | [`layers.rs:8`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers.rs#L8) |
| 6 | `lib.rs` | the `pub use` of the new public types | [`lib.rs:94-96`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/lib.rs#L94-L96) |

The emit must read only `Core` (and its own slice of the value block). It must size its store in `new`,
for every entry that it can draw, so that `vbuf` never grows. It must drop a whole quad on the CPU when
one corner is too near (see [9](09-point-to-pixel.md)).

## Rust: the façade

| # | `engine.rs` | The text layer's version |
|---|---|---|
| 7 | the two `use` lines | [`:16`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L16), [`:28`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L28) |
| 8 | the field `#[wasm_bindgen(skip)] pub rain: Option<RainLayer>` | [`:53`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L53) |
| 9 | a `zero_copy_pass!(optional rain, max_rain_draw_bytes, fill_rain_and_view, refill_rain, vbuf, […], max_floats, emit, "…why the bound holds…")`. With scene values: the `values_before [scenery, text]` arm | [`:96-107`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L96-L107) |
| 10 | `rain: None` in `from_core` | [`:126`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L126) |
| 11 | `cfg.rain` in `new` and in `from_config_bytes` | [`:170`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L170), [`:192`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L192) |
| 12 | the `from_parts` parameter, and `RainLayer::new` with its error map, at a chosen place in the check order | [`:391`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L391), [`:429-431`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L429-L431) |
| 13 | `install_layers`: take the layer, set it, and add its `value_len` to the block | [`:448-459`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L448-L459) |
| 14 | with scene values: a `rain_values` slice after text's, and its part of `check_value_block` | [`:477-487`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L477-L487), [`:525-527`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L525-L527) |
| 15 | `(SectionTag::Rain, self.rain.is_some())` in `layers()` | [`:204`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L204) |
| 16 | a range getter, if the layer draws more than one range | `text_draw_ranges` ([`:367-371`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L367-L371)) |

The place in the check order (step 12) decides which code a track with two faults reports. The place in
the block (step 14) decides the offsets that the scene must write. Write both down in the layer's RFC.

## Rust: the two readers

| # | File | What to add | The text layer's version |
|---|---|---|---|
| 17 | `config_wire.rs` | `Rain = 8` in `SectionTag`, and its `TryFrom` arm | [`:86`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L86), [`:98`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L98) |
| 18 | `config_wire.rs` | the `use` of the owner's codec | [`:69-71`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L69-L71) |
| 19 | `config_wire.rs` | in `encode`: write the section when the config has the layer, with its layout version | [`:141-149`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L141-L149) |
| 20 | `layers/rain/wire.rs` (new) | `write_rain`, `read_rain` (and `section_version`, if the section has a second layout) | `write_text` ([`:184`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/text/wire.rs#L184)), `read_text` ([`:319`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/text/wire.rs#L319)), `section_version` ([`:161`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/text/wire.rs#L161)) |
| 21 | `config_wire.rs` | in `read_sections`: a `let mut rain`, the tag's layout versions, the match arm, and the field of the result | [`:211`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L211), [`:228`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L228), [`:244`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L244), [`:257`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L257) |
| 22 | `config_wire.rs` | the module doc's frame table | [`:10-14`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L10-L14) |
| 23 | `decode.rs` (studio) | `RainConfig::decode`, and `rain: opt_object(config, "rain")` | [`:686`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/decode.rs#L686), [`:721`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/decode.rs#L721) |

## Rust: the tests

| # | File | What to add |
|---|---|---|
| 24 | `test_ext.rs` | `demo_with_rain`, `rain_buffer`, `fill_rain_buffer` |
| 25 | `tests/rain_test.rs` (new) | the rules and the emit, behind pure functions |
| 26 | `tests/config_wire_test.rs` | the round trip, and the subset and order tests with the new tag |
| 27 | `tests/layers_test.rs` | the subsets of five optional tags |
| 28 | `tests/baseline_test.rs` | a frame part `rain`. A new part changes **every** golden line, also for a fixture with no rain, so the RFC that adds the layer must bless the goldens. The other choice: no part until a fixture has the layer |
| 29 | `tests/absent_layer_test.rs`, `tests/absent_layer_wasm_test.rs` | what a track with no rain answers: size 0, an empty view, empty ranges |
| 30 | `tests/decode_wasm_test.rs`, `tests/config_wire_wasm_test.rs` | the JS object reader and the byte reader, through the real `.wasm` |

## JS: the pass

| # | File | What to add | The text layer's version |
|---|---|---|---|
| 31 | `passes/rain.ts` (new) | `RAIN_ERRORS` and `class RainPass { constructor(gl, engine); setRainAtlas?(image); draw() }`, with the index cap check and `disableAttributes` after each draw | `passes/text.ts` |
| 32 | `passes/index.ts` | `export * from "./rain";` | [`:5`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/index.ts#L5) |
| 33 | `shaders/rain.vert.glsl`, `rain.frag.glsl` | the program, with `depthNdc` and `project()` copied exactly | `text.vert.glsl` |

## JS: the scene

| # | `scene.ts` | The text layer's version |
|---|---|---|
| 34 | import `RainPass` and `RAIN_ERRORS` | [`:13-14`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L13-L14) |
| 35 | re-export `RAIN_ERRORS` | [`:19`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L19) |
| 36 | `{ kind: "rain"; … }` in the `Layer` union | [`:30`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L30) |
| 37 | the factory `rain(…)` | [`:67-69`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L67-L69) |
| 38 | `...RAIN_ERRORS` in `ERROR_MESSAGES` | [`:90`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L90) |
| 39 | `8: "rain"` in `SECTION_LAYER` | [`:111`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L111) |
| 40 | the image check, if the layer draws from an image | [`:137`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L137), [`:145`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L145) |
| 41 | the field `private rain: RainPass \| null` | [`:164`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L164) |
| 42 | the constructor block | [`:185-188`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L185-L188) |
| 43 | `this.rain?.draw()` at its place in the draw order | [`:231`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L231) |

The place in the draw order (step 43) is a correctness rule. An opaque layer that writes depth goes
before the sky fill. A blended layer goes after the sky, and it must not write depth.

## JS: the tests

| # | File | What to add |
|---|---|---|
| 44 | `tests/errors.test.mts` | `RAIN_ERRORS` in `TABLES`; any code that only the binding raises in `NOT_FROM_THE_ENGINE`. The test already reads every folder of the engine |
| 45 | `tests/recording-gl.mts` | the two shader files in `SHADER_FILES` |
| 46 | `tests/fake-engine.mts` | the new methods, and tag 8 in `layers()` |
| 47 | `tests/scene-gl.test.mts` | the subset tests; a new GL golden (bless only in the RFC that adds the layer) |
| 48 | `tests/webgl-buffer-upload.test.mts` | the store and the draw calls of the new pass |

## What this list shows

- **Three hub files hold 25 of the 48 steps:** `engine.rs` (10), `config_wire.rs` (5) and `scene.ts`
  (10). `contract.rs` adds 1, and seven Rust test files list every layer. This is seam 3 and 9 on
  [6. Coupling](06-coupling.md).
- **The split moved work out of the hubs.** The schema and the codec are now new files in the layer's
  own folder (steps 1 and 20). Before the split, both were edits inside `contract.rs` and `config_wire.rs`.
- **The value block adds two steps** (13 and 14) for a layer that takes values from the scene.
- **No existing layer file changes.** That is the gain of "a layer reads the core and never another
  layer".
- **Some steps have no test that catches a miss:** the stride in step 31 against step 3, the tag in
  step 39 against step 17, and the copied shader math in step 33. See the table of hand-kept values on
  page 6.

Sources: `git grep -l` over `packages/` for the text layer's names (`TextLayer`, `TextPass`,
`TEXT_ERRORS`, `fill_text_and_view`, `TextConfig`, `text_draw_ranges`, `SectionTag::Text`, `text.vert`,
`demo_with_text`), and `grep -n` over each of those files, at `1dc9e10`.
