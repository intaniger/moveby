# 6. Coupling

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 5. Class diagrams](05-class-diagrams.md) · [7. The track file, byte by byte →](07-track-file.md)

## In short

Inside Rust, the structure is loose where it matters most: no layer reads another layer, and the math
sits behind pure functions that `cargo test` reaches. Since `lib-split-by-owner`, each owner keeps its
schema, rules and codec in its own folder. So `contract.rs` and `config_wire.rs` are small, and only the
top-level files (`engine.rs`, `config_wire.rs`, `decode.rs`, `test_ext.rs`) know every layer. Between
Rust, TypeScript and GLSL the coupling is tight: many values are kept equal by hand, and only the error
codes have a test that compares the two sides. Two rules of call order live only in comments. **The
opinions on this page are Claude's. Each fix is Tiger's decision.**

## The scale

This page uses the classic coupling scale (Myers, *Reliable Software Through Composite Design*, 1975),
from loose to tight, plus one modern name.

| Level | Meaning | Example here |
|---|---|---|
| **Data** | A passes plain values to B. | `sky_parallax()` → one `f32` |
| **Stamp** | A passes a whole struct, and B reads only some fields. | every layer's `emit(&self, core: &Core, …)` |
| **Control** | A tells B which path to take, or A knows each B by name. | `LayeredScene` calls each pass's own setter |
| **External** | A and B must both follow one format or protocol that neither owns in code. | the 12-float road record, written by Rust and read by `road.ts` |
| **Common** | A and B share global state. | the passes share one WebGL context's switches |
| **Content** | A depends on B's inner representation. | a layer reads `core.position`, a `pub` field |
| **Temporal** | A must call B's methods in a fixed order, and nothing enforces it. | `fill_field_and_view()` before `field_draw_ranges()` |

## What the imports show

The `use crate::…` lines in `packages/wasm-engine/src/**` at `1dc9e10`, resolved to the module that each
path names. A `use self::…` line inside a layer (2 of them) is not counted. The `projects!` macro is not
counted.

| Module | Uses (fan-out) | Used by (fan-in) |
|---|---:|---:|
| `engine.rs` | 16 | 0 (only `lib.rs`) |
| `layers/scenery.rs` | 11 | 2 |
| `test_ext.rs` | 10 | 0 |
| `decode.rs` | 9 | 0 |
| `layers/text.rs` | 9 | 2 |
| `config_wire.rs` | 7 | 1 |
| `layers/field.rs` | 7 | 1 |
| `layers/road.rs` | 6 | 1 |
| `contract.rs` | 5 | 3 |
| `core.rs` | 4 | 6 |
| `route/track.rs` | 4 | 10 |
| `anim/schema.rs` | 1 | 9 |
| `base/atlas.rs` | 0 | 10 |
| `base/consts.rs` | 0 | 13 |

No file under `layers/` imports another layer's folder, and no file under `base/` imports outside `base/`.
The script checked both rules over every resolved path.

## Each seam: level, evidence, cost, opinion

| # | Seam | Level | Evidence | Cost | Opinion |
|---|---|---|---|---|---|
| 1 | layer → layer | none | the import script above | — | **The best property of the design.** Keep it. |
| 2 | layer → `Core` | stamp, partly content | 34 lines in the four layer files read `core.position`, `core.time` or `core.samples` | A change to how `Core` stores the playhead touches all four layers | Acceptable while one crate holds both. Add accessors only when `Core` changes shape. |
| 3 | `Engine` → layers | control | each layer is named in the struct ([`engine.rs:36-61`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L36-L61)), in `from_parts`, in `install_layers`, in `layers()`, in a `zero_copy_pass!` call and in its range getters | A new layer edits `engine.rs` in 9 steps ([12](12-adding-a-layer.md)) | Normal for a façade. The macro already keeps the store methods to one call each. |
| 4 | the hubs → every layer | stamp | **Done by `lib-split-by-owner`.** `contract.rs` is 31 lines (was 1,299) and `config_wire.rs` is 269 (was 1,533). Each layer's schema, rules and section codec sit in `layers/<name>/`. `decode.rs` (727 lines) still holds every layer's JS reader | A change to one layer now edits its own folder, plus a few lines of the frame | The fix that this page asked for is in. `decode.rs` is studio-only, so leave it. |
| 5 | shared math → field, text | misplaced code | **Done.** `geometry.rs` is deleted. Its field helpers are in `layers/field/mesh.rs`, its text layout in `layers/text/layout.rs` | — | Closed. |
| 6 | Rust ↔ TS ↔ GLSL values | external, by hand | see the table below | A mismatch gives wrong pixels with no error | **The weakest seam.** See below. |
| 7 | pass → `Engine` | data + temporal | Each pass calls 2–8 of the 28 methods. A view is valid only until the next WebAssembly call ([`road.ts:163-170`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/road.ts#L163-L170)). Ranges are valid only after this frame's fill ([`engine.rs:333-339`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L333-L339)) | A refactor that puts a WebAssembly call between `fill_*_and_view()` and `bufferSubData` reads memory that may have moved. The GL tests use a fake engine, which cannot show this | **The riskiest seam.** Make the order structural: for example one engine call that returns the view and its ranges, used on the next line. |
| 8 | pass ↔ pass | common | WebGL 1 has no vertex array objects: each pass binds its own index buffer ([`road.ts:218`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/road.ts#L218)), turns its arrays off ([`utils.ts:89-93`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/utils.ts#L89-L93)) and restores `depthMask(true)` ([`scenery.ts:242-245`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/scenery.ts#L242-L245)) | A pass that leaves a switch on breaks the passes after it, or the next frame | Well guarded now: the GL golden, and two tests on attribute arrays ([`scene-gl.test.mts:234`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/tests/scene-gl.test.mts#L234)). |
| 9 | `LayeredScene` → passes | control | it calls `setFieldAtlas`, `setFieldTexture`, `setSceneryAtlas`, `setTextAtlas` by name. `SkyPass.draw` and `fillSky` get the horizon row | A new layer edits `scene.ts` in 10 steps ([12](12-adding-a-layer.md)) | Fine for six passes. A shared `Pass` interface is cheap if more layers come. |
| 10 | binding → React | external | `client.ts` (32 lines), `package.json` | A Svelte or plain-JS page installs React for one hook | The plan already removes it (decision 48). |
| 11 | `tests/` → `Engine` fields | content | `#[wasm_bindgen(skip)] pub core`, `pub road`, … ([`engine.rs:36-61`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L36-L61)) | No cost on npm. It blocks a clean crates.io API | Acceptable for an npm-only library (decision 49). |
| 12 | text vs the other layers | two copies of one math | Text projects in Rust ([`layers/text.rs:540-562`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/text.rs#L540-L562)). Road, field and scenery project in GLSL | A change to the projection must be made in Rust and in three vertex shaders | Medium risk. Moving text to the shader would leave one CPU copy for tests and the culls. |
| 13 | the value block's layout | stamp, spelled in several places | The order "camera, scenery, text" is in `install_layers`, `scenery_values`, `text_values` and `check_value_block` ([`engine.rs:448-529`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L448-L529)), and again in the `values_before [scenery]` argument of the text pass ([`engine.rs:104`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L104)). Each layer owns its stride (7 and 6) through `value_len` | A third layer with values edits five places in `engine.rs`. The JS side, still to come, must follow the same order | Low risk today: two layers, one crate, tests on each slice. One offset function would remove four of the copies. |

Seam 7 in the code. Between these two lines, no WebAssembly call may run. Nothing but this order enforces it. From [`road.ts:168-170`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/road.ts#L168-L170):

```ts
const view = engine.fill_and_view();
const floatCount = view.length; // total f32s uploaded this frame (vertices × FLOATS_PER_VERTEX)
gl.bufferSubData(gl.ARRAY_BUFFER, 0, view);
```

## The values kept equal by hand

| Value | Rust | TS or GLSL | Guarded by a test? |
|---|---|---|---|
| Error codes | the `code()` functions, `JsError::new("…")` | the message tables | **Yes**, both ways: `errors.test.mts` reads the Rust source, now through every folder |
| Road record: 12 floats | [`base/consts.rs:180`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/consts.rs#L180) | [`road.ts:32`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/road.ts#L32) | No |
| Field, scenery, text records: 5 floats | [`base/consts.rs:186`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/consts.rs#L186), [`:194`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/consts.rs#L194), [`:202`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/consts.rs#L202) | [`field.ts:36`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/field.ts#L36), [`scenery.ts:30`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/scenery.ts#L30), [`text.ts:33`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/text.ts#L33) | No |
| Text range: 6 floats `[start, count, r, g, b, a]` | [`layers/text.rs:566`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/text.rs#L566) | the loop step in [`text.ts:228`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/text.ts#L228) | The GL golden pins the four `u_color` values. Nothing compares the step |
| 4 corners per quad | [`base/consts.rs:208`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/consts.rs#L208) | [`utils.ts:8`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/utils.ts#L8) | No |
| Corner order BL, BR, TR, TL | `push_quad4!` ([`macros.rs:133-139`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/macros.rs#L133-L139)) | `buildQuadIndices` ([`utils.ts:22-29`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/utils.ts#L22-L29)) | Rust side only (`macros.rs` tests) |
| Section tags 2–5 | `SectionTag` ([`config_wire.rs:81-87`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L81-L87)) | `SECTION_LAYER` ([`scene.ts:110-111`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L110-L111)) | No. The binding tests use a fake engine with its own tags |
| Depth map formula | `depth_ndc` ([`base/consts.rs:139-141`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/consts.rs#L139-L141)) | `depthNdc` in 4 vertex shaders | Rust side only (`depth_test.rs`). The two bounds are single-sourced through `depth_bounds()` |
| Projection formula | `Camera::project` ([`camera.rs:118-133`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/camera.rs#L118-L133)) | `project()` in 3 vertex shaders | Rust side only. `camera_depth()` and `near_plane()` single-source the constants |

**Opinion.** The strides, the quad size, the range step and the tags could come from one source. One cheap
way: a test that reads `base/consts.rs` and `config_wire.rs` and compares them with the TS constants, as
`errors.test.mts` does for the codes. The shader formulas need a real GL context to test. A headless
browser run of the two fixtures did match the old renderer pixel for pixel on 2026-11-28, but that run
is not a gate, and it has not been run again since.

## The verdict

1. **Keep:** layer independence, the folder per owner, pure math behind `cargo test`, one build path
   (`from_parts`), the fixed draw order in one function.
2. **Fix first (opinion):** seam 7, the call-order rules that live only in comments.
3. **Fix next:** a test for the hand-kept values (the table above).
4. **Fix when the next layer comes:** give the passes one interface (seam 9), and give the value block one
   offset function (seam 13).
5. **Done since the first version of this page:** the split of `contract.rs` and `config_wire.rs` (seam 4),
   and the move of the `geometry.rs` helpers (seam 5).

Sources: a script that resolves every `use crate::` path in `src/**/*.rs`; `grep -c
"core\.\(position\|time\|samples\)"` over `layers/*.rs`; the files named, at `1dc9e10`. The scale: G. J.
Myers, *Reliable Software Through Composite Design*, 1975. The coupling items in the plan:
`~/works/interactive-resume/docs/engine-library/03-coupling.md`.
