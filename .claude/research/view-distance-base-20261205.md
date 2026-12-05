# view-distance — base record (Phase 1 step 0)
recorded: 2026-12-05T09:56Z · branch: rfc/view-distance · HEAD: 5c39ccf
rustc: rustc 1.94.1 (e408947bf 2026-03-25)

## Golden hashes (sha256, full + first 16)
ad0c63e75e053ebbff62b8a1556d1fe3e7a4bef3e9832e78c8efa104b58591fc  packages/wasm-engine/tests/fixtures/baseline/home.txt
937a2dd0fd1579bac206ec854c451f8447b003efdd876cd18c93f3a875e63740  packages/wasm-engine/tests/fixtures/baseline/track.txt
896157a03abad9c2a904ab8c224b4a6ccef35b0fc885ac63ab128ac1365232d8  packages/engine-binding/tests/fixtures/scene-gl-60-frames.golden.json
ab914b2fd436b2b0719dcee5a6827e2d02b077007012c09f3233914a4c9a87c6  packages/engine-binding/tests/fixtures/scene-gl-calls.golden.json

## rustc 1.94 gate note: golden files' embedded header says rustc 1.94.1 (e408947bf 2026-03-25)
## cargo test — default flavor
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.39s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 52 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.78s
test result: ok. 43 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.33s
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

## cargo test --no-default-features (lean)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.41s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 52 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.77s
test result: ok. 43 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.33s
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

## cargo test --no-default-features --features tooling
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.41s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 52 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.77s
test result: ok. 43 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.32s
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

## cargo clippy — default / lean / tooling (warning lines)
default: 0
lean: 0
tooling: 0

## build:stable (gate build)
[INFO]: Optional fields missing from Cargo.toml: 'description', 'repository', and 'license'. These are not necessary, but recommended
[INFO]: ✨   Done in 2.67s
[INFO]: 📦   Your wasm pkg is ready to publish at /Users/intaniger/works/moveby/packages/wasm-engine/dist-tooling.

## .d.ts hashes after build:stable
84963be0acca99a5c006a128471aae302dc35270532fab601610ca6faa4ca55b  packages/wasm-engine/dist/wasm_engine.d.ts
f16eb2982199a4ce3a50656414310bf81861524a2c7faea20a9c743cb968fcf9  packages/wasm-engine/dist-core/wasm_engine.d.ts
14986cb213a70582fc5268617341a8b1eeaf45371248705db1270135220ed979  packages/wasm-engine/dist-tooling/wasm_engine.d.ts

## test:wasm
test result: ok. 5 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.18s
test result: ok. 14 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.59s
test result: ok. 18 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.19s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.23s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.16s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.17s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.09s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.23s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.16s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.17s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.01s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.23s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 filtered out; finished in 0.16s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

## packages/moveby build
$ bun run scripts/build.ts
moveby: dist/index.js 95513 B (25895 B gzip), engine/wasm_engine_bg.wasm 142905 B, bin/moveby.js 330096 B

## root bun run test

## root bun test (the cargo legs of root 'bun run test' are the three flavor runs above, same tree)
307 pass, 0 fail, across 21 files (29.8 s)

## test:wasm total: 74 (5+14+18+5+3+0+5+2+5+3+0+5+1+5+3+0) = the plan's 45 + 15 + 14

## clippy warnings recorded above: default / lean / tooling — expect 0 0 0
## store sizes at base (RFC Constraints): track.bin road store 62 784 B (327 quads), field store 57 440 B; home.bin unchanged
DONE
=== Phase 1 gate — 10:20:56 ===
── lean flavor
awk: syntax error at source line 1
 context is
	{s+=$0} END {print "lean total:", s, "— failures:", >>>  s>= <<< 
awk: illegal statement at source line 1
awk: illegal statement at source line 1
lean FAILED lines: 0
── tooling flavor
tooling total: 267
tooling FAILED lines: 0
── clippy ×3
clippy default: 0
clippy lean: 0
clippy tooling: 0
── build:stable
[INFO]: 📦   Your wasm pkg is ready to publish at /Users/intaniger/works/moveby/packages/wasm-engine/dist-tooling.
── .d.ts diffs vs base
fatal: path 'packages/wasm-engine/dist/wasm_engine.d.ts' exists on disk, but not in 'HEAD'
0a1,320
> /* tslint:disable */
> /* eslint-disable */
> 
> /**
>  * The SHAPE of a lane divider (engine-lanes.v1.1 §4, lane-divider-type.md). `#[wasm_bindgen]` exports it to
>  * TS as a NUMERIC enum (`DividerPattern.Dashed = 0`, `Solid = 1`, `Double = 2`), so the JS config writes
>  * `dividerPattern: wasm.DividerPattern.Double`. The decoder reads that number through `TryFrom<u8>` (rejects
>  * out-of-range at the boundary — its validity IS the type, the `Side` precedent, no domain-error row). COLOUR
>  * and dash lengths are SEPARATE `LaneSpan` axes, not folded into this enum (option B of OQ#3).
>  */
> export enum DividerPattern {
>     Dashed = 0,
>     Solid = 1,
>     Double = 2,
> }
> 
> export class Engine {
>     free(): void;
>     [Symbol.dispose](): void;
>     /**
>      * The live viewport aspect (canvasW / canvasH), for the scenery vertex shader's `u_aspect` — the
>      * ONLY place project-in-shader lets aspect enter the scenery projection (never baked into
>      * the camera that `fill_camera` writes, so a stray second divide can't creep in). JS already knows this value locally (it
>      * computed it to call `set_aspect`); this getter exists so the scenery pass can read it back the
>      * same way every other per-frame uniform is read, off `&self`.
>      */
>     aspect(): number;
>     /**
>      * The focal length (`CAMERA_DEPTH`, consts.rs) for the scenery vertex shader's `u_cameraDepth`
>      * uniform — sent so a FOV change in Rust can't silently desync from a hardcoded GLSL literal (OQ4,
>      * project-in-shader.md; the same precedent `depth_bounds` already set for `u_scaleNear/Far`).
>      */
>     camera_depth(): number;
>     /**
>      * The byte address of the camera scratch in WebAssembly memory: six `f32`, written by `fill_camera`.
>      * A query (`&self`). The address does not move for the life of the engine, so JavaScript reads it
>      * once.
>      */
>     camera_ptr(): number;
>     /**
>      * The JS entry of the frame's value block (lib-value-entry): check the staging block that
>      * `value_view` handed out; on success copy it into the live block and seat the camera from its
>      * slots 0 and 1 (decision 62). ALL-OR-NOTHING, like `set_value_block`: a bad value changes
>      * nothing — the live block AND the camera — so the next draw never mixes two frames' values and
>      * never rides a seat no good frame named. Returns −1 on success, else the first bad value's
>      * index in the block. A number only: the binding names the fault (`SCENE_VALUE`); the engine
>      * sends no prose across the seam.
>      */
>     commit_value_block(): number;
>     /**
>      * Per-frame dash anchor for the road vertex shader's `u_dashAnchor` — the largest whole number of
>      * FULL dash periods at or below the PLAYER's road-SURFACE distance (not horizontal `position`: the
>      * dash ruler is `surface_length`, the slant distance, so a climbing road's stripes don't
>      * foreshorten). Thin wrapper on the existing free `dash_anchor` (layers/road.rs) — not re-derived.
>      */
>     dash_anchor(): number;
>     /**
>      * The two perspective-scale bounds the depth map brackets: `[SCALE_NEAR, the far scale]`.
>      * The renderer feeds these to the vertex shader's `u_scaleNear` / `u_scaleFar` uniforms so
>      * the GLSL depth map reads the SAME source as the Rust `depth_ndc` mirror — no GLSL↔Rust
>      * constant can drift (unlike the DASH_* duplication). The far scale derives from this
>      * engine's own view distance (`ViewDistance::scale_far`), set at construction — so the pair
>      * is static for one engine and the renderer reads this ONCE and caches it — no per-frame
>      * marshalling. See depth-test.md.
>      */
>     depth_bounds(): Float32Array;
>     /**
>      * v1.1 (scenery-atlas-cells) — ATLAS-CELL field draw buckets from the last `fill_field_*`: a flat
>      * `[u0, v0, u1, v1, start_vertex, count]` per bucket (the sub-rect as a per-draw `u_cellRect` uniform +
>      * the vertex range). The renderer draws these with the fract-tile program on the SHARED atlas (NEAREST/
>      * no-mips). CACHED like `field_draw_ranges` — valid only after this frame's `fill_field_*`, empty before.
>      *
>      * A VIEW, like `field_draw_ranges`: valid until the next call into WebAssembly.
>      */
>     field_atlas_draw_ranges(): Float32Array;
>     /**
>      * Per-texture field draw buckets from the LAST `fill_field_*`: a flat `[texture_id, start_vertex,
>      * count, …]` triple per non-empty bucket, ascending by id (the renderer binds `registry[id]` then
>      * draws `count` verts from `start_vertex`, once per ground texture). **CACHED, not re-emitted** —
>      * a query whose validity depends on a prior `fill_field_*` (re-emitting would re-allocate a
>      * field-sized buffer every frame, the GC churn zero-copy kills): the CURRENT frame's buckets only
>      * after this frame's fill, **empty before the first fill**. Per-frame order:
>      * `seek → fill_field_and_view → bufferSubData → field_draw_ranges → bind+draw`.
>      *
>      * A VIEW of the cached list, not a copy (frame-static-memory): it aliases WebAssembly memory and is
>      * valid until the next call into WebAssembly. Read it at once, and take no engine call while a loop
>      * reads it. The Rust name has `_view` because the `cargo test` seam `EngineTestExt::field_draw_ranges`
>      * keeps the plain name and returns a `Vec`.
>      */
>     field_draw_ranges(): Uint32Array;
>     fill_and_view(): Float32Array;
>     /**
>      * The per-frame camera basis for the scenery vertex shader's projection: `[pos.x,y,z, forward.x,y,z]`
>      * (6 floats — NOT the 12 a naive `{pos,forward,right,up}` flattening would send). `right` and
>      * world-`up` are deliberately NOT included: `Camera::right()` DERIVES right from forward
>      * (`(forward.z, 0, −forward.x)`, camera.rs) rather than storing it, and `Camera::project`'s `cy` is
>      * just `ray.y` (world-up is the constant (0,1,0), never dotted). Sending only the minimal
>      * independent basis means the GLSL `project()` must derive `right` the same way — which is exactly
>      * what keeps it an auditable line-for-line mirror of `Camera::project` (camera.rs) rather than a
>      * second copy that could silently drift out of orthogonality.
>      *
>      * This writes the six floats into the engine's own scratch; it returns nothing. JavaScript reads
>      * them through two views over that scratch (`camera_ptr`, `wasm_memory`), and calls this once per
>      * frame, after the frame's position is set. The views stay valid until WebAssembly memory grows.
>      */
>     fill_camera(): void;
>     fill_field_and_view(): Float32Array;
>     fill_scenery_and_view(): Float32Array;
>     fill_text_and_view(): Float32Array;
>     /**
>      * The first asset of `rows` whose cell block does not fit the atlas grid of the track in
>      * `bytes`: its index among the rows' assets, or −1 when every one fits. A query: it builds
>      * nothing and consumes nothing. Construction refuses such an asset too (O12), with a code that
>      * names no asset; this lets the library name the record. `bytes` is a `Uint8Array`.
>      */
>     static first_asset_outside_grid(bytes: Uint8Array, rows: Rows): number;
>     /**
>      * Construction from the **X2 binary wire** (`config_wire`, engine-config-wire.md) — the byte twin of
>      * `new`'s JS-object path, coexisting with it (additive, non-breaking). Decodes the (possibly
>      * UNTRUSTED) blob into the SAME `EngineConfig` and runs the SAME `from_parts` — so the two
>      * constructors CONVERGE by construction: ONLY field EXTRACTION differs (a bounds-checked byte cursor
>      * vs `Reflect::get`); the O-table validation + sizing + build are shared verbatim. A byte fault
>      * crosses the seam as a short STABLE code (`WireError::code()`, e.g. `WIRE_TRUNCATED`) — never a
>      * panic, never an empty-as-success render (Core Principle 3 / PRINCIPLES §7). A fetched blob is
>      * untrusted (unlike the build-baked polyline), so this is adversarial hardening
>      * (feedback_build_time_input_not_untrusted). `bytes` is a `Uint8Array` at the JS seam.
>      */
>     static from_config_bytes(bytes: Uint8Array): Engine;
>     /**
>      * Construction from the track bytes AND the scene's placed rows (scene-wasm-handoff, decision
>      * 76). `rows` holds what a scene module declares: its assets, its objects and its labels. The
>      * track holds the rest — the route, the atlas grid, the font. The engine consumes `rows`. The
>      * track must declare no placed rows of its own, and must hold each section a row needs (the
>      * atlas grid for an asset or an object, the font for a label): else `SCENE_TRACK`. Then the same
>      * rules apply as for `from_config_bytes` (O12, O13, T6). `bytes` is a `Uint8Array`.
>      * `view_distance` is the page's override (view-distance.md): `Some(metres)` replaces what the
>      * track carries; `None` leaves the track's own value, or the default when the track names none.
>      */
>     static from_config_bytes_with_rows(bytes: Uint8Array, rows: Rows, view_distance?: number | null): Engine;
>     /**
>      * The screen height (ndc_y ∈ [-1, 1]) of the visible horizon: the HIGHEST point of the road
>      * ribbon (centre + both edges) over the visible window, projected. On a climb that is the far
>      * end; on a crest, the crest; on a descent, a near sample. The renderer fills the GROUND
>      * background up to this line and paints SKY above it — so the off-road region the field cannot
>      * reach (depth-capped, and folded on the inside of a bend) reads as ground, not as the sharp-bend
>      * sky slivers. Per-frame (depends on `position`) but cheap: ~3 projects per window sample, all
>      * flops, no allocation. Returns 0.0 when nothing is visible (player past the track end).
>      */
>     horizon_ndc_y(): number;
>     /**
>      * The layers this track declares, as the track file's section tags, ascending: 1 ROUTE (always),
>      * 2 LANES, 3 FIELD, 4 SCENERY, 5 TEXT. A track built from a JS object answers the same way. The
>      * binding compares this list with the layers a page lists.
>      */
>     layers(): Uint8Array;
>     max_draw_bytes(): number;
>     max_field_draw_bytes(): number;
>     max_scenery_draw_bytes(): number;
>     max_text_draw_bytes(): number;
>     /**
>      * The near-clip margin (`NEAR_PLANE`, consts.rs) for the scenery vertex shader's `u_nearPlane`
>      * uniform — the shader's per-vertex `step(u_nearPlane, cz)` defense-in-depth twin of the
>      * authoritative per-corner cull `SceneryLayer::emit` already applies before emitting a card at all
>      * (a GLSL vertex invocation can't see its quad's sibling corners, so it can't reject "if ANY corner
>      * is unsafe" — only flag its OWN). Sent as a uniform, not a GLSL literal, for the same reason
>      * `camera_depth()` is (OQ4) — a `NEAR_PLANE` tune in Rust can't silently desync from the shader.
>      */
>     near_plane(): number;
>     /**
>      * The `#[wasm_bindgen(constructor)]` — `new wasm.Engine(config)` from JS. Decodes the JS config
>      * object at the boundary via the hand-rolled `decode.rs` (js-sys, no serde — Core Principle 1), then
>      * delegates to the dep-free Rust core `from_parts`. Fail-loud + atomic: a missing required field or a
>      * wrong-typed value throws HERE (the failing key as the message), before any engine state exists; an
>      * unknown key is ignored (OQ1-B). Contract: engine-scenery-field.v1 §3.2.
>      *
>      * **Studio-flavor only** (engine-build-flavors RFC): the JS-object constructor + its `mod decode`
>      * extraction path are gated to the `studio` feature. The lean `dist-core` production flavor drops it —
>      * its sole constructor is `from_config_bytes` below (a prebuilt X2 `.bin`); the shared `from_parts`
>      * core both call is unchanged, so the two constructors + the two flavors converge byte-identically.
>      */
>     constructor(config: any);
>     position(): number;
>     /**
>      * Jump the vehicle to `meters` along the track, clamped to `[0, track_length]` — the timeline-scrub
>      * seam. The ONE way the playhead moves (lib-route-camera removed the integrator): a pure position
>      * setter (CQS command). A NaN target is ignored: the playhead keeps its position.
>      */
>     seek(meters: number): void;
>     /**
>      * Set the viewport aspect ratio (canvasW / canvasH). The binding calls this each frame from the live
>      * canvas size so the projection corrects ndc_x (aspect-ratio-correction RFC). Fail-soft on a
>      * degenerate value (non-finite / ≤ 0, e.g. a 0-height frame): keep the prior aspect rather than
>      * poison the projection with NaN/∞.
>      */
>     set_aspect(aspect: number): void;
>     /**
>      * Set the camera's ride offsets — `x` metres along the road's right vector, `y` metres above the
>      * route's surface (decisions 25–27, lib-route-camera). The camera's heading stays the road's
>      * tangent; only the eye's seat moves. A scene seats the camera through the value block:
>      * `commit_value_block` reads slots 0–1 (lib-value-entry, decision 62) and calls this. This
>      * method stays for a page with no scene; the last write of either wins, and a host that writes
>      * neither gets the centreline camera. Fail-soft on a non-finite value (either one): keep the
>      * prior offsets — a NaN here would put a NaN in the eye and garble every later frame (the
>      * `set_aspect` contract).
>      */
>     set_camera_offset(x: number, y: number): void;
>     /**
>      * The sky pass's horizontal parallax offset (`u_skyOffset`, sky-cloud.md Decision 5) — a pure
>      * function of the camera's YAW (heading), never the wall clock (Core Principle 13), so `cargo
>      * test` can pin it exactly like `horizon_ndc_y()`.
>      *
>      * `heading` is the track's absolute turn angle (θ, `track.rs`: `tangent_x = sin θ`, `κ > 0` = a
>      * right turn increases θ). A cloud "at infinity" in a FIXED world direction has true screen
>      * position `-CAMERA_DEPTH·tan(θ)/aspect` (the same `Camera::project` limit as any far point) — this
>      * uses the bounded first-order term `-sin(θ)` instead: identical SIGN (a right turn still yaws the
>      * cloud negative ⇒ left on screen, matching the shader's `p = v_uv - vec2(u_skyOffset, 0)`
>      * convention), no pole at θ = ±90°, and `sin`/`tan` agree to within 3% under 30° — comfortably
>      * inside the shipped route's heading swing (`lib_test.rs`'s `sky_parallax` mod pins it with a tripwire).
>      */
>     sky_parallax(): number;
>     /**
>      * Per-label text draw ranges from the LAST `fill_text_*`: a flat `[start_vertex, count, r, g, b, a]`
>      * 6-tuple per emitted label (road-anchored, depth-tested; `r,g,b,a` = the label's `u_color` —
>      * road labels carry a = 1.0, a placed label's `alpha` arrives in its record, lib-world-objects
>      * Decision 2). The renderer sets `u_color` and draws `count` verts from `start_vertex`. **CACHED, not re-emitted** (the
>      * `field_draw_ranges` idiom — re-emitting would re-allocate a text-sized buffer every frame): valid only
>      * after THIS frame's `fill_text_*`, **empty before the first fill**. Per-frame order:
>      * `seek → fill_text_and_view → bufferSubData → text_draw_ranges → draw`.
>      * sets `u_color` and draws `count` verts from `start_vertex`. **CACHED, not re-emitted** (the
>      * `field_draw_ranges` idiom — re-emitting would re-allocate a text-sized buffer every frame): valid only
>      * after THIS frame's `fill_text_*`, **empty before the first fill**. Per-frame order:
>      * `seek → fill_text_and_view → bufferSubData → text_draw_ranges → draw`.
>      *
>      * A VIEW, like `field_draw_ranges`: valid until the next call into WebAssembly.
>      */
>     text_draw_ranges(): Float32Array;
>     /**
>      * Total HORIZONTAL arc length of the loaded track (metres) — the upper bound of any field
>      * span's `end` (contract §3.1). Pure query (CQS): the table is built once at construction and
>      * is never empty (`from_parts`/`demo` guarantee ≥ 1 sample), so the index never underflows.
>      */
>     track_length(): number;
>     /**
>      * A `Float32Array` view of the frame's STAGING block (lib-value-entry) — the JS entry's write
>      * side. JavaScript writes one frame of values into it (`value_block_len()` long, the layout of
>      * `values`), then calls `commit_value_block`. A pure query (`&self`): it changes nothing. The
>      * view aliases WebAssembly memory and dies when that memory grows, so JavaScript takes a new
>      * view each frame (the `fill_*_and_view` contract). The block was sized by `install_layers`, so
>      * the view allocates nothing in WebAssembly memory.
>      */
>     value_view(): Float32Array;
>     /**
>      * The memory of the WebAssembly module that this engine lives in. JavaScript builds views over its
>      * `buffer` (`camera_ptr`); the `buffer` is replaced when the memory grows, and the views of the old one
>      * then have length 0. A method, not a free function, so a scene reads it from the engine it was
>      * given and imports no module.
>      */
>     wasm_memory(): WebAssembly.Memory;
> }
> 
> /**
>  * The placed rows of a scene before the engine is built: the assets, the placed objects in the
>  * engine's record order, and the placed labels in theirs. Each method appends one row, so an index
>  * is the order of the calls. The arguments inside a call are positional.
>  */
> export class Rows {
>     free(): void;
>     [Symbol.dispose](): void;
>     /**
>      * One asset: the atlas cell at its block's top-left, and the block's span in cells. Its index
>      * is the order of the `asset` calls — what an `image` call names, and what the scene module
>      * holds for it.
>      */
>     asset(cell: number, cols: number, rows: number): void;
>     /**
>      * One placed object, bound to the asset at index `asset`. Its record (9 values a frame) follows
>      * the order of the `image` calls.
>      */
>     image(asset: number): void;
>     /**
>      * No rows.
>      */
>     constructor();
>     /**
>      * One placed label with its text. Its record (9 values a frame) follows the order of the `text`
>      * calls.
>      */
>     text(text: string): void;
> }
> 
> /**
>  * Which side(s) of the road a field span covers, in driving direction. `#[wasm_bindgen]` exports
>  * it to TS as a NUMERIC enum (`Side.Left = 0`, `Right = 1`, `Both = 2`), so the JS config writes
>  * `side: wasm.Side.Both`. The decoder reads that number and maps it through `TryFrom<u8>` below, which
>  * rejects an out-of-range value at the boundary (contract §5: `side` has no domain-error row; its
>  * validity IS the type).
>  */
> export enum Side {
>     Left = 0,
>     Right = 1,
>     Both = 2,
> }
> 
> /**
>  * The studio EXPORT seam: decode the LIVE JS-object config through the SAME
>  * `decode.rs` path `new` uses, then `encode` it to X2 bytes. ONE Rust codec, BOTH directions — there is
>  * no TS encoder twin, so there is no codec-twin drift to guard (the class of bug the twin discipline
>  * exists to prevent is dissolved, not mitigated). Byte-exact with `from_config_bytes` by construction:
>  * the `decode(encode(cfg)) == cfg` round-trip proves the pair inverse. A malformed config throws the
>  * `decode.rs` field code; a member the wire cannot carry (a FILE-mode field span) throws
>  * `WIRE_UNSUPPORTED`
>  * (fail-loud, never a silent drop). Returns a `Uint8Array`. Carried in the shared bundle (the accepted
>  * footprint cost of B); DCE'd from any build that never references it.
>  *
>  * **Studio-flavor only** (engine-build-flavors RFC): the JS→X2 encode export + its `mod decode` input path
>  * are gated to the `studio` feature — the lean `dist-core` production artifact never encodes (it only
>  * *loads* prebuilt `.bin`s via `from_config_bytes`), so this + the `config_wire::encode` half it calls DCE
>  * out of that flavor. The pure `encode`/`decode` codec stays unconditional (native `cargo test` seam).
>  */
> export function encode_config_bytes(config: any): Uint8Array;
── (lean)
fatal: path 'packages/wasm-engine/dist-core/wasm_engine.d.ts' exists on disk, but not in 'HEAD'
0a1,362
> /* tslint:disable */
> /* eslint-disable */
> 
> /**
>  * The SHAPE of a lane divider (engine-lanes.v1.1 §4, lane-divider-type.md). `#[wasm_bindgen]` exports it to
>  * TS as a NUMERIC enum (`DividerPattern.Dashed = 0`, `Solid = 1`, `Double = 2`), so the JS config writes
>  * `dividerPattern: wasm.DividerPattern.Double`. The decoder reads that number through `TryFrom<u8>` (rejects
>  * out-of-range at the boundary — its validity IS the type, the `Side` precedent, no domain-error row). COLOUR
>  * and dash lengths are SEPARATE `LaneSpan` axes, not folded into this enum (option B of OQ#3).
>  */
> export enum DividerPattern {
>     Dashed = 0,
>     Solid = 1,
>     Double = 2,
> }
> 
> export class Engine {
>     private constructor();
>     free(): void;
>     [Symbol.dispose](): void;
>     /**
>      * The live viewport aspect (canvasW / canvasH), for the scenery vertex shader's `u_aspect` — the
>      * ONLY place project-in-shader lets aspect enter the scenery projection (never baked into
>      * the camera that `fill_camera` writes, so a stray second divide can't creep in). JS already knows this value locally (it
>      * computed it to call `set_aspect`); this getter exists so the scenery pass can read it back the
>      * same way every other per-frame uniform is read, off `&self`.
>      */
>     aspect(): number;
>     /**
>      * The focal length (`CAMERA_DEPTH`, consts.rs) for the scenery vertex shader's `u_cameraDepth`
>      * uniform — sent so a FOV change in Rust can't silently desync from a hardcoded GLSL literal (OQ4,
>      * project-in-shader.md; the same precedent `depth_bounds` already set for `u_scaleNear/Far`).
>      */
>     camera_depth(): number;
>     /**
>      * The byte address of the camera scratch in WebAssembly memory: six `f32`, written by `fill_camera`.
>      * A query (`&self`). The address does not move for the life of the engine, so JavaScript reads it
>      * once.
>      */
>     camera_ptr(): number;
>     /**
>      * The JS entry of the frame's value block (lib-value-entry): check the staging block that
>      * `value_view` handed out; on success copy it into the live block and seat the camera from its
>      * slots 0 and 1 (decision 62). ALL-OR-NOTHING, like `set_value_block`: a bad value changes
>      * nothing — the live block AND the camera — so the next draw never mixes two frames' values and
>      * never rides a seat no good frame named. Returns −1 on success, else the first bad value's
>      * index in the block. A number only: the binding names the fault (`SCENE_VALUE`); the engine
>      * sends no prose across the seam.
>      */
>     commit_value_block(): number;
>     /**
>      * Per-frame dash anchor for the road vertex shader's `u_dashAnchor` — the largest whole number of
>      * FULL dash periods at or below the PLAYER's road-SURFACE distance (not horizontal `position`: the
>      * dash ruler is `surface_length`, the slant distance, so a climbing road's stripes don't
>      * foreshorten). Thin wrapper on the existing free `dash_anchor` (layers/road.rs) — not re-derived.
>      */
>     dash_anchor(): number;
>     /**
>      * The two perspective-scale bounds the depth map brackets: `[SCALE_NEAR, the far scale]`.
>      * The renderer feeds these to the vertex shader's `u_scaleNear` / `u_scaleFar` uniforms so
>      * the GLSL depth map reads the SAME source as the Rust `depth_ndc` mirror — no GLSL↔Rust
>      * constant can drift (unlike the DASH_* duplication). The far scale derives from this
>      * engine's own view distance (`ViewDistance::scale_far`), set at construction — so the pair
>      * is static for one engine and the renderer reads this ONCE and caches it — no per-frame
>      * marshalling. See depth-test.md.
>      */
>     depth_bounds(): Float32Array;
>     /**
>      * v1.1 (scenery-atlas-cells) — ATLAS-CELL field draw buckets from the last `fill_field_*`: a flat
>      * `[u0, v0, u1, v1, start_vertex, count]` per bucket (the sub-rect as a per-draw `u_cellRect` uniform +
>      * the vertex range). The renderer draws these with the fract-tile program on the SHARED atlas (NEAREST/
>      * no-mips). CACHED like `field_draw_ranges` — valid only after this frame's `fill_field_*`, empty before.
>      *
>      * A VIEW, like `field_draw_ranges`: valid until the next call into WebAssembly.
>      */
>     field_atlas_draw_ranges(): Float32Array;
>     /**
>      * Per-texture field draw buckets from the LAST `fill_field_*`: a flat `[texture_id, start_vertex,
>      * count, …]` triple per non-empty bucket, ascending by id (the renderer binds `registry[id]` then
>      * draws `count` verts from `start_vertex`, once per ground texture). **CACHED, not re-emitted** —
>      * a query whose validity depends on a prior `fill_field_*` (re-emitting would re-allocate a
>      * field-sized buffer every frame, the GC churn zero-copy kills): the CURRENT frame's buckets only
>      * after this frame's fill, **empty before the first fill**. Per-frame order:
>      * `seek → fill_field_and_view → bufferSubData → field_draw_ranges → bind+draw`.
>      *
>      * A VIEW of the cached list, not a copy (frame-static-memory): it aliases WebAssembly memory and is
>      * valid until the next call into WebAssembly. Read it at once, and take no engine call while a loop
>      * reads it. The Rust name has `_view` because the `cargo test` seam `EngineTestExt::field_draw_ranges`
>      * keeps the plain name and returns a `Vec`.
>      */
>     field_draw_ranges(): Uint32Array;
>     fill_and_view(): Float32Array;
>     /**
>      * The per-frame camera basis for the scenery vertex shader's projection: `[pos.x,y,z, forward.x,y,z]`
>      * (6 floats — NOT the 12 a naive `{pos,forward,right,up}` flattening would send). `right` and
>      * world-`up` are deliberately NOT included: `Camera::right()` DERIVES right from forward
>      * (`(forward.z, 0, −forward.x)`, camera.rs) rather than storing it, and `Camera::project`'s `cy` is
>      * just `ray.y` (world-up is the constant (0,1,0), never dotted). Sending only the minimal
>      * independent basis means the GLSL `project()` must derive `right` the same way — which is exactly
>      * what keeps it an auditable line-for-line mirror of `Camera::project` (camera.rs) rather than a
>      * second copy that could silently drift out of orthogonality.
>      *
>      * This writes the six floats into the engine's own scratch; it returns nothing. JavaScript reads
>      * them through two views over that scratch (`camera_ptr`, `wasm_memory`), and calls this once per
>      * frame, after the frame's position is set. The views stay valid until WebAssembly memory grows.
>      */
>     fill_camera(): void;
>     fill_field_and_view(): Float32Array;
>     fill_scenery_and_view(): Float32Array;
>     fill_text_and_view(): Float32Array;
>     /**
>      * The first asset of `rows` whose cell block does not fit the atlas grid of the track in
>      * `bytes`: its index among the rows' assets, or −1 when every one fits. A query: it builds
>      * nothing and consumes nothing. Construction refuses such an asset too (O12), with a code that
>      * names no asset; this lets the library name the record. `bytes` is a `Uint8Array`.
>      */
>     static first_asset_outside_grid(bytes: Uint8Array, rows: Rows): number;
>     /**
>      * Construction from the **X2 binary wire** (`config_wire`, engine-config-wire.md) — the byte twin of
>      * `new`'s JS-object path, coexisting with it (additive, non-breaking). Decodes the (possibly
>      * UNTRUSTED) blob into the SAME `EngineConfig` and runs the SAME `from_parts` — so the two
>      * constructors CONVERGE by construction: ONLY field EXTRACTION differs (a bounds-checked byte cursor
>      * vs `Reflect::get`); the O-table validation + sizing + build are shared verbatim. A byte fault
>      * crosses the seam as a short STABLE code (`WireError::code()`, e.g. `WIRE_TRUNCATED`) — never a
>      * panic, never an empty-as-success render (Core Principle 3 / PRINCIPLES §7). A fetched blob is
>      * untrusted (unlike the build-baked polyline), so this is adversarial hardening
>      * (feedback_build_time_input_not_untrusted). `bytes` is a `Uint8Array` at the JS seam.
>      */
>     static from_config_bytes(bytes: Uint8Array): Engine;
>     /**
>      * Construction from the track bytes AND the scene's placed rows (scene-wasm-handoff, decision
>      * 76). `rows` holds what a scene module declares: its assets, its objects and its labels. The
>      * track holds the rest — the route, the atlas grid, the font. The engine consumes `rows`. The
>      * track must declare no placed rows of its own, and must hold each section a row needs (the
>      * atlas grid for an asset or an object, the font for a label): else `SCENE_TRACK`. Then the same
>      * rules apply as for `from_config_bytes` (O12, O13, T6). `bytes` is a `Uint8Array`.
>      * `view_distance` is the page's override (view-distance.md): `Some(metres)` replaces what the
>      * track carries; `None` leaves the track's own value, or the default when the track names none.
>      */
>     static from_config_bytes_with_rows(bytes: Uint8Array, rows: Rows, view_distance?: number | null): Engine;
>     /**
>      * The screen height (ndc_y ∈ [-1, 1]) of the visible horizon: the HIGHEST point of the road
>      * ribbon (centre + both edges) over the visible window, projected. On a climb that is the far
>      * end; on a crest, the crest; on a descent, a near sample. The renderer fills the GROUND
>      * background up to this line and paints SKY above it — so the off-road region the field cannot
>      * reach (depth-capped, and folded on the inside of a bend) reads as ground, not as the sharp-bend
>      * sky slivers. Per-frame (depends on `position`) but cheap: ~3 projects per window sample, all
>      * flops, no allocation. Returns 0.0 when nothing is visible (player past the track end).
>      */
>     horizon_ndc_y(): number;
>     /**
>      * The layers this track declares, as the track file's section tags, ascending: 1 ROUTE (always),
>      * 2 LANES, 3 FIELD, 4 SCENERY, 5 TEXT. A track built from a JS object answers the same way. The
>      * binding compares this list with the layers a page lists.
>      */
>     layers(): Uint8Array;
>     max_draw_bytes(): number;
>     max_field_draw_bytes(): number;
>     max_scenery_draw_bytes(): number;
>     max_text_draw_bytes(): number;
>     /**
>      * The near-clip margin (`NEAR_PLANE`, consts.rs) for the scenery vertex shader's `u_nearPlane`
>      * uniform — the shader's per-vertex `step(u_nearPlane, cz)` defense-in-depth twin of the
>      * authoritative per-corner cull `SceneryLayer::emit` already applies before emitting a card at all
>      * (a GLSL vertex invocation can't see its quad's sibling corners, so it can't reject "if ANY corner
>      * is unsafe" — only flag its OWN). Sent as a uniform, not a GLSL literal, for the same reason
>      * `camera_depth()` is (OQ4) — a `NEAR_PLANE` tune in Rust can't silently desync from the shader.
>      */
>     near_plane(): number;
>     position(): number;
>     /**
>      * Jump the vehicle to `meters` along the track, clamped to `[0, track_length]` — the timeline-scrub
>      * seam. The ONE way the playhead moves (lib-route-camera removed the integrator): a pure position
>      * setter (CQS command). A NaN target is ignored: the playhead keeps its position.
>      */
>     seek(meters: number): void;
>     /**
>      * Set the viewport aspect ratio (canvasW / canvasH). The binding calls this each frame from the live
>      * canvas size so the projection corrects ndc_x (aspect-ratio-correction RFC). Fail-soft on a
>      * degenerate value (non-finite / ≤ 0, e.g. a 0-height frame): keep the prior aspect rather than
>      * poison the projection with NaN/∞.
>      */
>     set_aspect(aspect: number): void;
>     /**
>      * Set the camera's ride offsets — `x` metres along the road's right vector, `y` metres above the
>      * route's surface (decisions 25–27, lib-route-camera). The camera's heading stays the road's
>      * tangent; only the eye's seat moves. A scene seats the camera through the value block:
>      * `commit_value_block` reads slots 0–1 (lib-value-entry, decision 62) and calls this. This
>      * method stays for a page with no scene; the last write of either wins, and a host that writes
>      * neither gets the centreline camera. Fail-soft on a non-finite value (either one): keep the
>      * prior offsets — a NaN here would put a NaN in the eye and garble every later frame (the
>      * `set_aspect` contract).
>      */
>     set_camera_offset(x: number, y: number): void;
>     /**
>      * The sky pass's horizontal parallax offset (`u_skyOffset`, sky-cloud.md Decision 5) — a pure
>      * function of the camera's YAW (heading), never the wall clock (Core Principle 13), so `cargo
>      * test` can pin it exactly like `horizon_ndc_y()`.
>      *
>      * `heading` is the track's absolute turn angle (θ, `track.rs`: `tangent_x = sin θ`, `κ > 0` = a
>      * right turn increases θ). A cloud "at infinity" in a FIXED world direction has true screen
>      * position `-CAMERA_DEPTH·tan(θ)/aspect` (the same `Camera::project` limit as any far point) — this
>      * uses the bounded first-order term `-sin(θ)` instead: identical SIGN (a right turn still yaws the
>      * cloud negative ⇒ left on screen, matching the shader's `p = v_uv - vec2(u_skyOffset, 0)`
>      * convention), no pole at θ = ±90°, and `sin`/`tan` agree to within 3% under 30° — comfortably
>      * inside the shipped route's heading swing (`lib_test.rs`'s `sky_parallax` mod pins it with a tripwire).
>      */
>     sky_parallax(): number;
>     /**
>      * Per-label text draw ranges from the LAST `fill_text_*`: a flat `[start_vertex, count, r, g, b, a]`
>      * 6-tuple per emitted label (road-anchored, depth-tested; `r,g,b,a` = the label's `u_color` —
>      * road labels carry a = 1.0, a placed label's `alpha` arrives in its record, lib-world-objects
>      * Decision 2). The renderer sets `u_color` and draws `count` verts from `start_vertex`. **CACHED, not re-emitted** (the
>      * `field_draw_ranges` idiom — re-emitting would re-allocate a text-sized buffer every frame): valid only
>      * after THIS frame's `fill_text_*`, **empty before the first fill**. Per-frame order:
>      * `seek → fill_text_and_view → bufferSubData → text_draw_ranges → draw`.
>      * sets `u_color` and draws `count` verts from `start_vertex`. **CACHED, not re-emitted** (the
>      * `field_draw_ranges` idiom — re-emitting would re-allocate a text-sized buffer every frame): valid only
>      * after THIS frame's `fill_text_*`, **empty before the first fill**. Per-frame order:
>      * `seek → fill_text_and_view → bufferSubData → text_draw_ranges → draw`.
>      *
>      * A VIEW, like `field_draw_ranges`: valid until the next call into WebAssembly.
>      */
>     text_draw_ranges(): Float32Array;
>     /**
>      * Total HORIZONTAL arc length of the loaded track (metres) — the upper bound of any field
>      * span's `end` (contract §3.1). Pure query (CQS): the table is built once at construction and
>      * is never empty (`from_parts`/`demo` guarantee ≥ 1 sample), so the index never underflows.
>      */
>     track_length(): number;
>     /**
>      * A `Float32Array` view of the frame's STAGING block (lib-value-entry) — the JS entry's write
>      * side. JavaScript writes one frame of values into it (`value_block_len()` long, the layout of
>      * `values`), then calls `commit_value_block`. A pure query (`&self`): it changes nothing. The
>      * view aliases WebAssembly memory and dies when that memory grows, so JavaScript takes a new
>      * view each frame (the `fill_*_and_view` contract). The block was sized by `install_layers`, so
>      * the view allocates nothing in WebAssembly memory.
>      */
>     value_view(): Float32Array;
>     /**
>      * The memory of the WebAssembly module that this engine lives in. JavaScript builds views over its
>      * `buffer` (`camera_ptr`); the `buffer` is replaced when the memory grows, and the views of the old one
>      * then have length 0. A method, not a free function, so a scene reads it from the engine it was
>      * given and imports no module.
>      */
>     wasm_memory(): WebAssembly.Memory;
> }
> 
> /**
>  * The placed rows of a scene before the engine is built: the assets, the placed objects in the
>  * engine's record order, and the placed labels in theirs. Each method appends one row, so an index
>  * is the order of the calls. The arguments inside a call are positional.
>  */
> export class Rows {
>     free(): void;
>     [Symbol.dispose](): void;
>     /**
>      * One asset: the atlas cell at its block's top-left, and the block's span in cells. Its index
>      * is the order of the `asset` calls — what an `image` call names, and what the scene module
>      * holds for it.
>      */
>     asset(cell: number, cols: number, rows: number): void;
>     /**
>      * One placed object, bound to the asset at index `asset`. Its record (9 values a frame) follows
>      * the order of the `image` calls.
>      */
>     image(asset: number): void;
>     /**
>      * No rows.
>      */
>     constructor();
>     /**
>      * One placed label with its text. Its record (9 values a frame) follows the order of the `text`
>      * calls.
>      */
>     text(text: string): void;
> }
> 
> /**
>  * Which side(s) of the road a field span covers, in driving direction. `#[wasm_bindgen]` exports
>  * it to TS as a NUMERIC enum (`Side.Left = 0`, `Right = 1`, `Both = 2`), so the JS config writes
>  * `side: wasm.Side.Both`. The decoder reads that number and maps it through `TryFrom<u8>` below, which
>  * rejects an out-of-range value at the boundary (contract §5: `side` has no domain-error row; its
>  * validity IS the type).
>  */
> export enum Side {
>     Left = 0,
>     Right = 1,
>     Both = 2,
> }
> 
> export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;
> 
> export interface InitOutput {
>     readonly memory: WebAssembly.Memory;
>     readonly __wbg_engine_free: (a: number, b: number) => void;
>     readonly __wbg_rows_free: (a: number, b: number) => void;
>     readonly engine_aspect: (a: number) => number;
>     readonly engine_camera_depth: (a: number) => number;
>     readonly engine_camera_ptr: (a: number) => number;
>     readonly engine_commit_value_block: (a: number) => number;
>     readonly engine_dash_anchor: (a: number) => number;
>     readonly engine_depth_bounds: (a: number) => [number, number];
>     readonly engine_field_atlas_draw_ranges: (a: number) => any;
>     readonly engine_field_draw_ranges: (a: number) => any;
>     readonly engine_fill_and_view: (a: number) => any;
>     readonly engine_fill_camera: (a: number) => void;
>     readonly engine_fill_field_and_view: (a: number) => any;
>     readonly engine_fill_scenery_and_view: (a: number) => any;
>     readonly engine_fill_text_and_view: (a: number) => any;
>     readonly engine_first_asset_outside_grid: (a: number, b: number, c: number) => [number, number, number];
>     readonly engine_from_config_bytes: (a: number, b: number) => [number, number, number];
>     readonly engine_from_config_bytes_with_rows: (a: number, b: number, c: number, d: number) => [number, number, number];
>     readonly engine_horizon_ndc_y: (a: number) => number;
>     readonly engine_layers: (a: number) => [number, number];
>     readonly engine_max_draw_bytes: (a: number) => number;
>     readonly engine_max_field_draw_bytes: (a: number) => number;
>     readonly engine_max_scenery_draw_bytes: (a: number) => number;
>     readonly engine_max_text_draw_bytes: (a: number) => number;
>     readonly engine_near_plane: (a: number) => number;
>     readonly engine_position: (a: number) => number;
>     readonly engine_seek: (a: number, b: number) => void;
>     readonly engine_set_aspect: (a: number, b: number) => void;
>     readonly engine_set_camera_offset: (a: number, b: number, c: number) => void;
>     readonly engine_sky_parallax: (a: number) => number;
>     readonly engine_text_draw_ranges: (a: number) => any;
>     readonly engine_track_length: (a: number) => number;
>     readonly engine_value_view: (a: number) => any;
>     readonly engine_wasm_memory: (a: number) => any;
>     readonly rows_asset: (a: number, b: number, c: number, d: number) => void;
>     readonly rows_image: (a: number, b: number) => void;
>     readonly rows_new: () => number;
>     readonly rows_text: (a: number, b: number, c: number) => void;
>     readonly __wbindgen_externrefs: WebAssembly.Table;
>     readonly __wbindgen_free: (a: number, b: number, c: number) => void;
>     readonly __wbindgen_malloc: (a: number, b: number) => number;
>     readonly __externref_table_dealloc: (a: number) => void;
>     readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
>     readonly __wbindgen_start: () => void;
> }
> 
> export type SyncInitInput = BufferSource | WebAssembly.Module;
> 
> /**
>  * Instantiates the given `module`, which can either be bytes or
>  * a precompiled `WebAssembly.Module`.
>  *
>  * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
>  *
>  * @returns {InitOutput}
>  */
> export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;
> 
> /**
>  * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
>  * for everything else, calls `WebAssembly.instantiate` directly.
>  *
>  * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
>  *
>  * @returns {Promise<InitOutput>}
>  */
> export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
── (tooling; must be empty)
fatal: path 'packages/wasm-engine/dist-tooling/wasm_engine.d.ts' exists on disk, but not in 'HEAD'
0a1,10
> /* tslint:disable */
> /* eslint-disable */
> 
> /**
>  * The TOOLING export (road-file, decisions 8 and 79; moveby-build, decision 82): `encode_track` for
>  * the build, in Node. It is the one export of the `tooling` flavor, and no page's `.wasm` has it. The
>  * four numbers after the records are the field grid. Then the sprite grid (empty, or four numbers),
>  * then the font (empty, or its header and its glyphs).
>  */
> export function encode_track_bytes(route: Int32Array, lane_records: Float32Array, field_records: Float32Array, cols: number, rows: number, px_width: number, px_height: number, sprite_grid: Uint32Array, font: Float32Array): Uint8Array;
── test:wasm
── packages/moveby build
moveby: dist/index.js 95513 B (25895 B gzip), engine/wasm_engine_bg.wasm 143550 B, bin/moveby.js 330096 B
── root bun test
Ran 307 tests across 21 files. [34.77s]
── goldens unchanged (no bless)
ad0c63e75e053ebb  packages/wasm-engine/tests/fixtures/baseline/home.txt
937a2dd0fd1579ba  packages/wasm-engine/tests/fixtures/baseline/track.txt
896157a03abad9c2  packages/engine-binding/tests/fixtures/scene-gl-60-frames.golden.json
ab914b2fd436b2b0  packages/engine-binding/tests/fixtures/scene-gl-calls.golden.json
PHASE1 GATE DONE 10:26:14
=== Phase 2 gate — 10:34:46 ===
flavor [] passed: 267
flavor [] FAILED: 0
flavor [--no-default-features] passed: 267
flavor [--no-default-features] FAILED: 0
flavor [--no-default-features --features tooling] passed: 
flavor [--no-default-features --features tooling] FAILED: 0
── clippy
default: 0
lean: 0
tooling: 0
── test:wasm
wasm total: 77
── packages/moveby build + root bun test
moveby: dist/index.js 95513 B (25895 B gzip), engine/wasm_engine_bg.wasm 143550 B, bin/moveby.js 330096 B
Ran 307 tests across 21 files. [32.11s]
── goldens still the blessed 200 m files
8c7c5aa37d2345da  packages/wasm-engine/tests/fixtures/baseline/home.txt
7a9edb9518a0ed93  packages/wasm-engine/tests/fixtures/baseline/track.txt
7786fde0ecd32890  packages/engine-binding/tests/fixtures/scene-gl-60-frames.golden.json
ab914b2fd436b2b0  packages/engine-binding/tests/fixtures/scene-gl-calls.golden.json
PHASE2 GATE DONE 10:39:20
=== Phase 3 gate — 10:51:27 ===
flavor [] passed: 270
flavor [] FAILED: 0
flavor [--no-default-features] passed: 270
flavor [--no-default-features] FAILED: 0
flavor [--no-default-features --features tooling] passed: 0
flavor [--no-default-features --features tooling] FAILED: 0
── clippy
default: 0
lean: 0
tooling: 0
── build:stable + dist-tooling .d.ts diff (want: the one new parameter)
[INFO]: 📦   Your wasm pkg is ready to publish at /Users/intaniger/works/moveby/packages/wasm-engine/dist-tooling.
<      * `view_distance` is the page's override (view-distance.md): `Some(metres)` replaces what the
<     static from_config_bytes_with_rows(bytes: Uint8Array, rows: Rows, view_distance?: number | null): Engine;
> export function encode_track_bytes(route: Int32Array, lane_records: Float32Array, field_records: Float32Array, cols: number, rows: number, px_width: number, px_height: number, sprite_grid: Uint32Array, font: Float32Array, view_distance?: number | null): Uint8Array;
── test:wasm
wasm total: 77
── moveby build + root bun test
moveby: dist/index.js 95513 B (25895 B gzip), engine/wasm_engine_bg.wasm 144060 B, bin/moveby.js 330388 B
 311 pass
 0 fail
 16291 expect() calls
Ran 311 tests across 21 files. [30.96s]
── apps/site test
 8 fail
 6207 expect() calls
Ran 94 tests across 17 files. [9.71s]
error: script "test" exited with code 1
── no bless: goldens + fixtures byte-identical
8c7c5aa37d2345da  packages/wasm-engine/tests/fixtures/baseline/home.txt
7a9edb9518a0ed93  packages/wasm-engine/tests/fixtures/baseline/track.txt
7786fde0ecd32890  packages/engine-binding/tests/fixtures/scene-gl-60-frames.golden.json
ab914b2fd436b2b0  packages/engine-binding/tests/fixtures/scene-gl-calls.golden.json
16c01df70c3b10c7  packages/wasm-engine/tests/fixtures/road/example.road.bin
PHASE3 GATE DONE 10:55:12
=== Phase 4 gate — 11:01:12 ===
flavor [] passed: 270
flavor [] FAILED: 0
flavor [--no-default-features] passed: 270
flavor [--no-default-features] FAILED: 0
flavor [--no-default-features --features tooling] passed: 0
flavor [--no-default-features --features tooling] FAILED: 0
── clippy
default: 0
── moveby build (the package ships the binding + README)
moveby: dist/index.js 95628 B (25957 B gzip), engine/wasm_engine_bg.wasm 144060 B, bin/moveby.js 330482 B
── dist/scene-module.d.ts has the member:
115:     * track's own (`viewDistance` in `road.json`); when neither sets one, the library draws to 200.
118:    readonly viewDistance?: number;
── root bun test
 314 pass
 1 fail
 16299 expect() calls
Ran 315 tests across 21 files. [31.00s]
── goldens still Phase 2's blessed 200 m files (no bless in Phases 3-4)
8c7c5aa37d2345da  packages/wasm-engine/tests/fixtures/baseline/home.txt
7a9edb9518a0ed93  packages/wasm-engine/tests/fixtures/baseline/track.txt
7786fde0ecd32890  packages/engine-binding/tests/fixtures/scene-gl-60-frames.golden.json
ab914b2fd436b2b0  packages/engine-binding/tests/fixtures/scene-gl-calls.golden.json
PHASE4 GATE DONE 11:05:13
