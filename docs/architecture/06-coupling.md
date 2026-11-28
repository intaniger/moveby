# 6. Coupling

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 5. Class diagrams](05-class-diagrams.md) · [7. The track file, byte by byte →](07-track-file.md)

## In short

Inside Rust, the structure is loose where it matters most: no layer reads another layer, and the math
sits behind pure functions that `cargo test` reaches. Three hubs know every layer: `engine.rs`,
`contract.rs` and `config_wire.rs`. Between Rust, TypeScript and GLSL the coupling is tight: many values
are kept equal by hand, and only the error codes have a test that compares the two sides. Two rules
of call order live only in comments. **The opinions on this page are Claude's. Each fix is Tiger's
decision.**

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

`use crate::…` lines in `packages/wasm-engine/src` at `878ceca` (the `projects!` macro is not counted):

| Module | Uses (fan-out) | Used by (fan-in) |
|---|---:|---:|
| `engine.rs` | 11 | 0 (only `lib.rs`) |
| `scenery_layer.rs` | 9 | 2 |
| `text_layer.rs` | 9 | 2 |
| `field_layer.rs` | 6 | 1 |
| `road_layer.rs` | 6 | 1 |
| `consts.rs` | 1 | 12 |
| `contract.rs` | 1 | 10 |
| `track.rs` | 3 | 10 |
| `core.rs` | 4 | 6 |

The layer files name no other layer struct in code. The only mentions are in comments ([`road_layer.rs:51`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/road_layer.rs#L51),
[`road_layer.rs:106`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/road_layer.rs#L106), [`text_layer.rs:98`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/text_layer.rs#L98)).

## Each seam: level, evidence, cost, opinion

| # | Seam | Level | Evidence | Cost | Opinion |
|---|---|---|---|---|---|
| 1 | layer → layer | none | the grep above | — | **The best property of the design.** Keep it. |
| 2 | layer → `Core` | stamp, partly content | 34 lines in the four layer files read `core.position`, `core.time` or `core.samples` | A change to how `Core` stores the playhead touches all four layers | Acceptable while one crate holds both. Add accessors only when `Core` changes shape. |
| 3 | `Engine` → layers | control | each layer is named in the struct ([`engine.rs:31-50`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L31-L50)), in `from_parts`, in `layers()`, in a `zero_copy_pass!` call and in its range getters | A new layer edits `engine.rs` in 8 steps ([12](12-adding-a-layer.md)) | Normal for a façade. The macro already keeps the store methods to one line each. |
| 4 | everything → `contract.rs`, `config_wire.rs` | stamp, high fan-in | 1,299 and 1,533 lines. Each holds every layer's types and rules | A change to one layer edits the two largest files. Review diffs mix layers | **Split by layer** when the next layer comes: each layer's schema, rules and section codec next to its struct. |
| 5 | `geometry.rs` → field, text | misplaced code | `emit_field_trapezoid`, `clip_lambda` (field only); `layout`, `GlyphQuad` (text only) | A reader looks for field code in two files | Move them to their layer files when they are next changed. Low cost. |
| 6 | Rust ↔ TS ↔ GLSL values | external, by hand | see the table below | A mismatch gives wrong pixels with no error | **The weakest seam.** See below. |
| 7 | pass → `Engine` | data + temporal | Each pass calls 2–8 of the 29 methods. A view is valid only until the next WebAssembly call ([`road.ts:159-166`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/road.ts#L159-L166)). Ranges are valid only after this frame's fill ([`engine.rs:325-331`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L325-L331)) | A refactor that puts a WebAssembly call between `fill_*_and_view()` and `bufferSubData` reads memory that may have moved. The GL tests use a fake engine, which cannot show this | **The riskiest seam.** Make the order structural: for example one engine call that returns the view and its ranges, used on the next line. |
| 8 | pass ↔ pass | common | WebGL 1 has no vertex array objects: each pass binds its own index buffer ([`road.ts:211-214`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/road.ts#L211-L214)), turns its arrays off ([`utils.ts:66-70`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/utils.ts#L66-L70)) and restores `depthMask(true)` ([`scenery.ts:236-239`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/scenery.ts#L236-L239)) | A pass that leaves a switch on breaks the passes after it, or the next frame | Well guarded now: the GL golden, and two tests on attribute arrays ([`scene-gl.test.mts:234`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/tests/scene-gl.test.mts#L234)). |
| 9 | `LayeredScene` → passes | control | it calls `setFieldAtlas`, `setFieldTexture`, `setSceneryAtlas`, `setTextAtlas` by name. `SkyPass.draw` and `fillSky` get the horizon row | A new layer edits `scene.ts` in 10 steps ([12](12-adding-a-layer.md)) | Fine for six passes. A shared `Pass` interface is cheap if more layers come. |
| 10 | binding → React | external | `client.ts` (32 lines), `package.json` | A Svelte or plain-JS page installs React for one hook | The plan already removes it (decision 48). |
| 11 | `tests/` → `Engine` fields | content | `#[wasm_bindgen(skip)] pub core`, `pub road`, … ([`engine.rs:31-50`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L31-L50)) | No cost on npm. It blocks a clean crates.io API | Acceptable for an npm-only library (decision 49). |
| 12 | text vs the other layers | two copies of one math | Text projects in Rust ([`text_layer.rs:368-390`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/text_layer.rs#L368-L390)). Road, field and scenery project in GLSL | A change to the projection must be made in Rust and in three vertex shaders | Medium risk. Moving text to the shader would leave one CPU copy for tests and the culls. |

Seam 7 in the code. Between these two lines, no WebAssembly call may run. Nothing but this order enforces it. From [`road.ts:164-166`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/road.ts#L164-L166):

```ts
const view = engine.fill_and_view();
const floatCount = view.length; // total f32s uploaded this frame (vertices × FLOATS_PER_VERTEX)
gl.bufferSubData(gl.ARRAY_BUFFER, 0, view);
```

## The values kept equal by hand

| Value | Rust | TS or GLSL | Guarded by a test? |
|---|---|---|---|
| Error codes | the `code()` functions, `JsError::new("…")` | the message tables | **Yes**, both ways: `errors.test.mts` reads the Rust source |
| Road record: 12 floats | [`consts.rs:225`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/consts.rs#L225) | [`road.ts:32`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/road.ts#L32) | No |
| Field, scenery, text records: 5 floats | [`consts.rs:231`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/consts.rs#L231), [`:239`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/consts.rs#L239), [`:245`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/consts.rs#L245) | [`field.ts:34`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/field.ts#L34), [`scenery.ts:30`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/scenery.ts#L30), [`text.ts:30`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/text.ts#L30) | No |
| 4 corners per quad | [`consts.rs:251`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/consts.rs#L251) | [`utils.ts:8`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/utils.ts#L8) | No |
| Corner order BL, BR, TR, TL | `push_quad4!` ([`macros.rs:91-97`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/macros.rs#L91-L97)) | `buildQuadIndices` ([`utils.ts:20-27`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/utils.ts#L20-L27)) | Rust side only (`macros.rs` tests) |
| Section tags 2–5 | `SectionTag` ([`config_wire.rs:80-86`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L80-L86)) | `SECTION_LAYER` ([`scene.ts:110-111`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L110-L111)) | No. The binding tests use a fake engine with its own tags |
| Depth map formula | `depth_ndc` ([`consts.rs:132-134`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/consts.rs#L132-L134)) | `depthNdc` in 4 vertex shaders | Rust side only (`depth_test.rs`). The two bounds are single-sourced through `depth_bounds()` |
| Projection formula | `Camera::project` ([`camera.rs:108-123`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/camera.rs#L108-L123)) | `project()` in 3 vertex shaders | Rust side only. `camera_depth()` and `near_plane()` single-source the constants |

**Opinion.** The strides, the quad size and the tags could come from one source. One cheap way: a test
that reads `consts.rs` and `config_wire.rs` and compares them with the TS constants, as
`errors.test.mts` does for the codes. The shader formulas need a real GL context to test. A headless
browser run of the two fixtures did match the old renderer pixel for pixel on 2026-11-28, but that run
is not a gate.

## The verdict

1. **Keep:** layer independence, pure math behind `cargo test`, one build path (`from_parts`), the
   fixed draw order in one function.
2. **Fix first (opinion):** seam 7, the call-order rules that live only in comments.
3. **Fix next:** a test for the hand-kept values (the table above).
4. **Fix when the next layer comes:** split `contract.rs` and `config_wire.rs` by layer (seam 4), and give
   the passes one interface (seam 9).

Sources: `grep -oE "crate::[a-z_]+"` over `src/*.rs`; `grep -n "core\.\(position\|time\|samples\)"`
over the layer files; the files named, at `878ceca`. The scale: G. J. Myers, *Reliable Software Through
Composite Design*, 1975. The coupling items in the plan:
`~/works/interactive-resume/docs/engine-library/03-coupling.md`.
