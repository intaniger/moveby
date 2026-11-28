# 13. Known gaps and open decisions

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 12. How to add a layer](12-adding-a-layer.md)

## In short

Four decisions wait for Tiger. Seven gaps in the code are known and not fixed. Nineteen groups of
code comments no longer match the code. This page lists them all. **Nothing on this page was changed
in the code.** The decisions are Tiger's. Each gap and each comment fix needs its own change.

## Decisions that wait for Tiger

| # | Decision | The fact | Claude's recommendation |
|---|---|---|---|
| 1 | A track file cut between two sections | The first 24, 41 or 56 bytes of `home.bin` load with no error, with fewer layers ([7](07-track-file.md)). The format has no section count and no end mark | Add a section count now, while no format-5 file is published. That is a format change: a re-plan of `lib-tagged-track` |
| 2 | `FIELD_IMAGE_MISSING` can come at the first draw | Two paths. On a track file, every field span is an atlas cell: `field({ textures })` with no atlas passes `createScene`, and the first frame with field ground throws ([`field.ts:302`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/field.ts#L302)). On the studio flavor, a span whose `texture_id` has no tile throws the same code ([`field.ts:289`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/field.ts#L289)) | Add one engine getter that says which images the field needs (the atlas, the texture ids), so `createScene` can check. The RFC allowed only `layers()` |
| 3 | `lib-layer-composer` Decision 2 has one false sentence | It says that with no `backdrop()` the last frame's pixels stay. WebGL clears the buffer after each frame it shows, so they are black (headless Chrome, 2026-11-28). The code comment is correct ([`scene.ts:212-216`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/scene.ts#L212-L216)) | Correct the RFC sentence. A note under it already names the fault |
| 4 | Where `docs/` means what | moveby's `CLAUDE.md` says that a bare `docs/` in an RFC means interactive-resume's. This folder is now a moveby `docs/` | Keep this folder, and change the one `CLAUDE.md` line to name both. Or move this folder to interactive-resume |

## Gaps in the code

| # | Gap | Evidence | Effect |
|---|---|---|---|
| 1 | Two inputs from a hostile track file panic a **debug** build | `cols * rows` in `u32` ([`contract.rs:726`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/contract.rs#L726), [`scenery_layer.rs:177`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/scenery_layer.rs#L177)): a 65,536 × 65,536 scenery grid panics with "attempt to multiply with overflow". The route reader's shift has no cap ([`polyline.rs:18-30`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/polyline.rs#L18-L30)): `polyline::decode("~~~~~~~~~~~~~~?")` panics with "attempt to shift left with overflow" | A release build does not panic, but it is silently wrong: `validate_scenery` accepts the 65,536 × 65,536 grid (the count wraps to 0), and the bad route decodes to 0 points. A debug test run or a fuzz run stops |
| 2 | The capacity checks run after `getContext` | `assertQuadCapacity` is called in the `SceneryPass` and `TextPass` constructors | The canvas has a context and some GL objects when `SCENERY_CAPACITY` or `TEXT_CAPACITY` throws |
| 3 | The studio flavor's errors are key names | [`decode.rs:24-26`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/decode.rs#L24-L26): `JsError::new(key)` | `ERROR_MESSAGES["laneCount"]` is `undefined` |
| 4 | Two call-order rules live only in comments | the view ([`road.ts:159-163`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/road.ts#L159-L163)); the ranges ([`engine.rs:325-331`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L325-L331)) | A refactor can break them with no failing test ([6](06-coupling.md), seam 7) |
| 5 | Hand-kept values have no test | strides, quad size, section tags ([6](06-coupling.md), the table) | A mismatch shows only as wrong pixels |
| 6 | One layout version for every section | `SECTION_VERSION` ([`config_wire.rs:75`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/config_wire.rs#L75)) | A change to one section needs a per-tag check first |
| 7 | React is a dependency for one hook | `client.ts`, `package.json` | A page with no React installs it. The plan removes it (decision 48) |

## Comments that no longer match the code

Code wins. Each row says what the code does.

| Comment | What it says | What the code does |
|---|---|---|
| [`lib.rs:1`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/lib.rs#L1) | "project in Rust, pass-through vertex shader" | Road, field and scenery project in their vertex shaders. Only text projects in Rust |
| [`scenery.vert.glsl:1-2`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/shaders/scenery.vert.glsl#L1-L2) | the road and field rewrite "was rolled back" | `road.vert.glsl` and `field.vert.glsl` both have `project()` |
| [`scenery.vert.glsl:3`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/shaders/scenery.vert.glsl#L3), [`scenery.ts:125`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/scenery.ts#L125) | `emit_scenery_into` | It is `SceneryLayer::emit` now |
| [`field.ts:245`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/field.ts#L245), [`scenery.ts:187`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/scenery.ts#L187) | the stride is `[ndc_x, ndc_y, scale, uScaled, vScaled]` | Both are `[cornerX, cornerY, cornerZ, u, v]` |
| [`fake-engine.mts:12`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/tests/fake-engine.mts#L12), [`:17`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/tests/fake-engine.mts#L17) | the same old stride, in the test fixtures | The same as above |
| [`consts.rs:241-242`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/consts.rs#L241-L242) | the text stride is "the scenery layout verbatim" | The text record is NDC. The scenery record is world corners |
| [`text_layer.rs:55-58`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/text_layer.rs#L55-L58) | the ranges are 6-tuples with a `group` | They are 5-tuples `[start, count, r, g, b]` |
| [`road.ts:2`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/road.ts#L2) | the road pass is "always built" | `createScene` builds it only when `road()` is listed. The Rust `RoadLayer` is always there |
| [`scenery.ts:5`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/scenery.ts#L5) | the scenery pass draws "LAST" | Text draws after scenery |
| [`field.ts:77-78`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/engine-binding/src/passes/field.ts#L77-L78) | a bucket with no tile "is skipped" | It throws `FIELD_IMAGE_MISSING` |
| [`geometry.rs:188`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/geometry.rs#L188) | a field trapezoid is "6 verts" | It is 4 vertices (`push_quad4!`) |
| [`engine.rs:406`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L406) | the velocity is "30 m/s here" | `Core::new(samples, 10.0)`: 10 m/s |
| [`engine.rs:199`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/engine.rs#L199) | call `update` "before `vertex_buffer`" | `vertex_buffer` is test-only now (`test_ext.rs`) |
| [`macros.rs:11`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/macros.rs#L11) | "`render()` uploads it" | The passes' `draw()` upload it |
| [`consts.rs:31`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/consts.rs#L31) | `max_window_floats` is in "lib.rs" | It is in [`geometry.rs:57`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/geometry.rs#L57) |
| [`consts.rs:17-20`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/consts.rs#L17-L20), [`track.rs:71`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/track.rs#L71) | the default half-width is 4.0 m | `LANE_WIDTH = 3.25`, and the default is 3.25 m |
| [`consts.rs:100-105`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/consts.rs#L100-L105) | "FOV = 75°" | 75° is the half-angle, centre to edge ([9](09-point-to-pixel.md)) |
| [`contract.rs:842-845`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/packages/wasm-engine/src/contract.rs#L842-L845) | two anchor frames, a "fall" modifier and the "serde boundary" | Text is road-anchored only, and there is no serde |
| [`bunfig.toml:1`](https://github.com/intaniger/moveby/blob/878ceca65898218effd104b157a0c0f81147de09/bunfig.toml#L1) | the GL spy "imports the binding's webgl.ts" | `webgl.ts` was deleted in `lib-layer-composer` phase 4. Claude left this comment then |

Sources: the lines named, read at `878ceca`; the debug panic from a scratch program that calls
`wasm_engine::polyline::decode`; the cut-file loads from a scratch program over every prefix of
`home.bin`; the open decisions from `.claude/tasks/_library-extraction.md` §4.
