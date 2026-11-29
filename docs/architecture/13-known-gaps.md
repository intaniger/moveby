# 13. Known gaps and open decisions

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 12. How to add a layer](12-adding-a-layer.md)

## In short

Four decisions wait for Tiger. The premise of one of them is gone, and Tiger must confirm that. Seven gaps in
the code are known and not fixed. Two of them are new, and gap 1 is a defect: the scenery store does not
count the placed objects. Two gaps from the first version are fixed. Thirteen groups of code comments no
longer match the code. This page lists them all. **Nothing on this page was changed in the code.** The decisions
are Tiger's. Each gap and each comment fix needs its own change.

## Decisions that wait for Tiger

| # | Decision | The fact | Claude's recommendation |
|---|---|---|---|
| 1 | A track file cut between two sections | The first 24, 41 or 56 bytes of `home.bin` load with no error, with fewer layers ([7](07-track-file.md)). The format has no section count and no end mark. A scratch test repeated this at `1dc9e10` | Add a section count now, while no format-5 file is published. That is a format change: a re-plan of `lib-tagged-track` |
| 2 | `FIELD_IMAGE_MISSING` can come at the first draw | Two paths. On a track file, every field span is an atlas cell: `field({ textures })` with no atlas passes `createScene`, and the first frame with field ground throws ([`field.ts:329`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/field.ts#L329)). On the studio flavor, a span whose `texture_id` has no tile throws the same code ([`field.ts:316`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/field.ts#L316)) | Add one engine getter that says which images the field needs (the atlas, the texture ids), so `createScene` can check. The RFC allowed only `layers()` |
| 3 | `lib-layer-composer` Decision 2 has one false sentence | It says that with no `backdrop()` the last frame's pixels stay. WebGL clears the buffer after each frame it shows, so they are black (headless Chrome, 2026-11-28). The code comment is correct ([`scene.ts:212-214`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/scene.ts#L212-L214)). The board still lists it (§4) | Correct the RFC sentence. A note under it already names the fault |
| 4 | Where `docs/` means what | Its premise is gone. At `878ceca`, `CLAUDE.md` said that a `docs/` in an RFC is interactive-resume's. `0a860de` (the rules move) replaced `CLAUDE.md`, and the new §10 names only `~/works/interactive-resume/docs/engine-library/` as interactive-resume's. It does not name this folder | Tiger confirms that the decision is void, and says whether §10 should name `docs/architecture/` |

## Gaps in the code

| # | Gap | Evidence | Effect |
|---|---|---|---|
| 1 | **The scenery store does not count the placed objects** (new, `lib-world-objects`) | `SceneryLayer::new` sizes `max_floats` from `objects.len()` only ([`layers/scenery.rs:141-142`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/scenery.rs#L141-L142)). `TextLayer::new` counts its placed labels ([`layers/text.rs:176-179`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/text.rs#L176-L179)). A scratch test: an engine with one asset, one placed object and no road object gives `max_scenery_draw_bytes()` = 0. After `set_value_block` writes a visible card, `fill_scenery_buffer()` returns 20 floats | In a page today: none, because no JS entry writes the block (gap 2). Once one does: with no road-frame object, `SceneryPass` builds no program (its store is 0 bytes) and the placed cards never draw. With road-frame objects, the GL store is too small: WebGL 1 rejects a `bufferSubData` past the end of a buffer (`INVALID_VALUE`, the WebGL 1.0 specification), so that frame's scenery upload fails. A debug build panics on the `debug_assert!` in `fill_scenery_and_view`. The `SCENERY_CAPACITY` check counts too few quads. `placed_test.rs` uses the allocating `scenery_buffer()`, so no test sees the store |
| 2 | Placed data cannot move in a page yet | The value block has a Rust-only entry, `set_value_block` ([`engine.rs:500-507`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L500-L507)). Its JS entry belongs to row 9, `scene-wasm-handoff`, which is `proposed` | A track file can declare placed objects and labels, but a page cannot write their values. The block stays all zeros, and a size, `scale` or `height` of 0 hides each one. The block's two camera slots are checked, but nothing reads them: `set_camera_offset` is the camera's entry |
| 3 | The capacity and image-size checks run after `getContext` | `assertQuadCapacity` in the `RoadPass`, `SceneryPass` and `TextPass` constructors. `assertMipmapable` in `setFieldTexture` and `setTextAtlas` | The canvas has a context and some GL objects when one of these throws |
| 4 | The studio flavor's errors are key names | [`decode.rs:30-32`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/decode.rs#L30-L32): `JsError::new(key)` | `ERROR_MESSAGES["laneCount"]` is `undefined` |
| 5 | Two call-order rules live only in comments | the view ([`road.ts:163-167`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/road.ts#L163-L167)); the ranges ([`engine.rs:333-339`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L333-L339)) | A refactor can break them with no failing test ([6](06-coupling.md), seam 7) |
| 6 | Hand-kept values have no test | strides, quad size, section tags, the text range step ([6](06-coupling.md), the table) | A mismatch shows only as wrong pixels |
| 7 | React is a dependency for one hook | `client.ts`, `package.json` | A page with no React installs it. The plan removes it (decision 48) |

**Fixed since the first version of this page:**

- **The two debug-build panics.** A 65,536 × 65,536 grid now fails with `SCENERY_ATLAS`: `dims_bad` caps
  the grid at 65,536 cells with a checked multiply ([`base/atlas.rs:26-37`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/atlas.rs#L26-L37)). The polyline reader now
  stops after 13 chunks ([`route/polyline.rs:22-39`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/route/polyline.rs#L22-L39)), so `"~~~~~~~~~~~~~~?"` decodes to 0 segments and the load
  fails with `TRACK_EMPTY`. A scratch test repeated both at `1dc9e10`.
- **One layout version for every section.** The reader now decides per tag. SCENERY and TEXT read
  layouts 1 and 2 ([`config_wire.rs:227-230`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L227-L230)).

## Comments that no longer match the code

Code wins. Each row says what the code does.

| Comment | What it says | What the code does |
|---|---|---|
| the `$why` of the scenery pass, [`engine.rs:83`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L83) | "sized the store for every declared object (road-frame and placed)" | The store counts road-frame objects only (gap 1) |
| [`engine.rs:363-366`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/engine.rs#L363-L366) | the second half of the `text_draw_ranges` doc, written twice | The lines repeat 359–362 from the middle of a sentence |
| [`layers/text.rs:69-70`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/text.rs#L69-L70) | the ranges are "ONE 5-tuple per emitted label", `[start, count, r, g, b]` | They are 6-tuples `[start, count, r, g, b, a]` |
| [`text.ts:175`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/text.ts#L175) | `text_draw_ranges`' "[start, count, r, g, b] tuples" | The same: 6-tuples. Line 225 of the same file is correct |
| [`base/wire.rs:103-106`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/wire.rs#L103-L106) | the frame's `read_sections` reads the two version numbers from here, "ONE home" | `read_sections` writes the literal `2` ([`config_wire.rs:228`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L228)) |
| [`baseline_test.rs:22-24`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/tests/baseline_test.rs#L22-L24) | no RFC on the board blesses, and `lib-world-objects` says "no bless" | `lib-world-objects` phase 3 blessed the `text` part (`429a326`, [11](11-testing.md)) |
| [`road.ts:2`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/road.ts#L2) | the road pass is "always built" | `createScene` builds it only when `road()` is listed. The Rust `RoadLayer` is always there |
| [`fake-engine.mts:12`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/tests/fake-engine.mts#L12), [`:17`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/tests/fake-engine.mts#L17) | the field and scenery fixtures' stride is `[ndcX, ndcY, scale, uScaled, vScaled]` | Both strides are `[cornerX, cornerY, cornerZ, u, v]` |
| [`field.ts:82`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/src/passes/field.ts#L82) | a bucket with no tile "is skipped" | It throws `FIELD_IMAGE_MISSING` |
| [`macros.rs:11`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/macros.rs#L11) | "`render()` uploads it" | The passes' `draw()` upload it |
| [`base/consts.rs:107-108`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/consts.rs#L107-L108) | "FOV = 75°" | 75° is the half-angle, centre to edge ([9](09-point-to-pixel.md)) |
| [`layers/text/schema.rs:15-16`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/text/schema.rs#L15-L16) | a label is in "one of two anchor frames (road / camera) + an optional fall modifier" | Text is road-anchored or placed. The camera anchor and `fall` were removed (line 55 of the same file says so) |
| [`bunfig.toml:1`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/bunfig.toml#L1) | the GL spy "imports the binding's webgl.ts" | `webgl.ts` was deleted in `lib-layer-composer` phase 4 |

**Fixed since the first version of this page** (by the whole-codebase review and by `lib-split-by-owner`):
`lib.rs:1` (where each layer projects), the two `scenery.vert.glsl` headers, the old
`emit_scenery_into` name, the field and scenery stride comments in the passes, the text stride
"verbatim", "scenery draws LAST", the "6 verts" of a field trapezoid (the file is gone), "30 m/s", the
`vertex_buffer` note on `update`, the place of `max_window_floats`, and the default half-width of 4.0 m.

Sources: the lines named, read at `1dc9e10`; a scratch test (`tests/zz_docs_probe_test.rs`, deleted after
use) for the placed-only engine, the prefixes of `home.bin`, the hostile polyline and the huge grid; the
open decisions from `.claude/tasks/_library-extraction.md` §4 and `CLAUDE.md` §10; the WebGL 1.0 specification
for `bufferSubData` (Tier 2, named and not opened here).
