# Task: Make the view distance a setting of the track and of the page

<!--
  RFC LIFECYCLE — a guarded finite automaton M = (Q, Σ, δ, q₀, F). Formal model + binding rules
  in CLAUDE.md §4 (δ is partial: an undefined (state, event) pair is a REFUSAL).
  States (8):  proposed → answered → accepted → in-progress:N → verified:N → implemented → in-review → approved
-->

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the board). -->

## Status — implemented (2026-12-05)

**T3 + T4 by Tiger's executive order + T5 WAIVER** (R8; OQ = ∅), standing T5 deferral (R3): every
phase advanced on its test gate alone; its comprehension question is booked into the debt D as
D83–D86. The row stops at `implemented` — T8 is Tiger's to ask for. Nothing merged, nothing
published. Branch `rfc/view-distance` off `main` `5c39ccf`, pushed. Tiger committed the RFC's docs
on the branch mid-session (`50f9689`) and fixed the stray `consts.rs:37` typo himself.

**Base, recorded before the first edit** (rustc 1.94.1): the three golden hashes equal this plan's
Constraints; 262 Rust ×3 flavors, clippy 0 ×3, test:wasm 74, root bun 307; `.d.ts` full
`84963be0…` / lean `f16eb298…` / tooling `14986cb2…`. **Final:** 270 Rust ×3 flavors, clippy 0 ×3,
test:wasm 77, root bun 315, apps/site 94 tests with only the 7 documented base fails, engine
`.wasm` 142 905 → 144 060 B, the stores on `track.bin` 62 784 → 78 144 B road and 57 440 → 70 240 B
field — the plan's measured numbers, all of them.

**What shipped, per phase.** Phase 1 (`cec4afd`): the type `ViewDistance`, the value on `Core`, the
window, the two stores, `clip_lambda` and the four culls read it; the default stayed 160 m and all
three goldens stayed byte-identical. Phase 2 (`7e73c09`, bless `9d3597b`): the default became
200 m; every blessed hash equals the plan's measured 200 m files (`8c7c5aa3…`, `7a9edb95…`,
`7786fde0…`), the calls golden is untouched, `git diff --numstat` printed exactly `81 81`. Phase 3
(`be90a44`): ROUTE version 3, `road.json`'s `viewDistance` through the schema and
`encode_track_bytes`' new last parameter; the committed roads and fixtures stayed byte-identical.
Phase 4 (`90e39bc`): `LoadInputs.viewDistance`, the order rule verified page-beats-track,
`CORE_ERRORS.VIEW_DISTANCE`, and the README's section.

**Departures from the plan's letter, each reproduced before it landed:**

1. **The refusal test split by layer.** A native `cargo test` cannot construct or read a `JsError`
   (`JsError::new` itself calls the wasm intrinsics; `lanes_test` documents the same wall). The pin
   is the typed rule in `lib_test` (`ViewDistance::metres(v) == Err("VIEW_DISTANCE")`) plus the seam
   message in `absent_layer_wasm_test` — one new `#[wasm_bindgen_test]`, so test:wasm is 77, not
   the plan's stated 74.
2. **The order rule landed in Phase 3.** `from_config` holds both values from Phase 3 on, so its
   one line (`page.or(track)`) landed there; Phase 4's red tests verify it. No intermediate state
   drops the page's value.
3. **The `loadTrack` tests live in `scene-draw.test.mts`**, where `loadTrack`'s engine tests live —
   the plan named `scene-module.test.mts`.
4. **`errors.test.mts`' scanner learned a raise idiom.** The engine's code now lives in a typed
   `Err("VIEW_DISTANCE")` return; the scanner's `Err\("CODE"\)` pattern keeps "no code that nothing
   raises" true.
5. **The two "unknown ROUTE version" pins moved to version 4** — version 3 is known now, by design.
6. **Generated `.d.ts` text differs from the plan's prediction:** the glue says
   `view_distance?: number | null`, and the shipped `scene-module.d.ts` says
   `readonly viewDistance?: number;` (the generator drops `| undefined`). Optional — the caller
   semantics the plan named.
7. **The Phase 4 rejection pins a plain `Error`**, not a `MovebyError` — engine faults are not
   `MovebyError` (docs-integrator-gaps' finding F6, still open), and the plan's own text says
   "an `Error`".
8. **Phase 2's store test flipped its premise:** `None` now means 200 m, so the committed 160 m
   store sizes are pinned through an explicit `Some(160.0)` and sit beside the default's sizes.

---

## Summary

> The engine draws nothing farther than 160.25 m ahead of the camera. `VIEW_DISTANCE` is a constant in
> `base/consts.rs`. In Tiger's gacha scene a placed card (`capsule_2`) flies to a depth of 170.4 m, so
> the engine drops it from position 106.3 m to 118.7 m. **Decision:** each engine holds its view
> distance as a value. Three sources give it, in this order: the page's `viewDistance` in `loadTrack`,
> the track's `viewDistance` in `road.json`, and the library's default, 200 m. The road window, the two
> stores, the object culls and the depth map's far edge all derive from that one value. **Cost:** every
> page that sets nothing now draws to 200 m. So every frame of the three goldens changes, and Phase 2
> blesses them. On the dense baseline track the road store grows by 24.5 % and the field store by
> 22.3 %. The track file gains ROUTE version 3.

---

## Context

This section describes the base commit, `5c39ccf`.

### What the user sees

Tiger's scene (`~/exploring/ywc-21/gacha`, `@i7r.tech/moveby` `0.21.2-ywc`) throws six capsules out of a
glyph loop. Each capsule is a placed card. Its depth moves along `z` with
`body.z = 139.9 + vz * flown` (`src/lib/moveby/scene/capsule.moveby`, the `WHEN` block). In the screen
recording of 2026-12-05, the shards disappear at about position 106 m.

### Why it disappears

A placed card has one far bound: its camera depth `cz` must stay in `[NEAR_PLANE, CULL_MAX_CZ]`
(`packages/wasm-engine/src/layers/scenery.rs:161`). `CULL_MAX_CZ` is `NEAR_PLANE + VIEW_DISTANCE`,
that is 160.25 m (`base/consts.rs:94`).

```
    camera at position 108.6 (capsule_2 touches down)

    ●──────────────────────────────────────┼─────────●──────────────────┼──► cz (m)
    0                                    160.25     170.4             200.25
                                         today's     capsule_2         the default
                                         far bound   lies here         of this plan
                                         (road, ground and objects all stop here)
```

The road is straight in `x`, so the camera looks along `+z`. The route's arc length is horizontal
(`route/track.rs:39`, `:247`), so the camera's `z` equals the position. Then `cz = body.z − position`.
A model of the scene's own equations (Tier 3, computed 2026-12-05) gives this:

| Capsule | `release_at` | `vz` | lands at `z` | peak `cz` | dropped by the far bound |
|---------|-------------|------|-------------|-----------|---------------------------|
| capsule_2 | 83.26 | 5.5 | 279.0 | **170.4** | **position 106.3 … 118.7** |
| capsule_3, 4, 1, 6, 5 | — | 4.0 … 8.3 | 169.2 … 225.3 | 76.8 … 118.8 | never |

The model's first dropped position (106.3 m) matches the recording (about 106 m).

### Where the constant goes

`VIEW_DISTANCE` (`base/consts.rs:38`) sets four things. They agree by construction today:

| Consumer | How it reads `VIEW_DISTANCE` | Source |
|----------|------------------------------|--------|
| The road and field window | `w_hi = position + NEAR_PLANE + VIEW_DISTANCE` | `core.rs:124` (`visible_window`) |
| The road and field store size | the densest `VIEW_DISTANCE` window of the sample table | `route/sample.rs:25` |
| The object far cull | `CULL_MAX_CZ = NEAR_PLANE + VIEW_DISTANCE` | `consts.rs:94`, used at `layers/scenery.rs:161`, `:241`, `layers/text.rs:197`, `:268` |
| The depth map far edge and the field's outward cap | `SCALE_FAR = CAMERA_DEPTH / CULL_MAX_CZ`, `FIELD_MAX_LATERAL = CULL_MAX_CZ / CAMERA_DEPTH` | `consts.rs:121`, `:107`, `layers/field/mesh.rs:64` |
| The horizon row | `horizon_ndc_y` walks the same window | `core.rs:165` |

`object-far-cull.md` made `CULL_MAX_CZ` the one name for this bound, "so a 4th re-spelling doesn't creep
in" (`consts.rs:87-93`). This plan keeps one derivation. It moves the derivation from a constant to a
method of the value.

### Nine lines read the constant

| Line | Reads |
|------|-------|
| `core.rs:124` (`visible_window`) | `VIEW_DISTANCE` |
| `core.rs:156` (`depth_bounds`) | `SCALE_NEAR`, `SCALE_FAR` |
| `layers/scenery.rs:161`, `:241` | `CULL_MAX_CZ` |
| `layers/text.rs:197`, `:268` | `CULL_MAX_CZ` |
| `layers/field/mesh.rs:64`, `:68` (`clip_lambda`) | `CULL_MAX_CZ`, `FIELD_MAX_LATERAL` |
| `route/sample.rs:25` (`max_window_quads`) | `VIEW_DISTANCE` |

One more line is the Rust mirror of the GLSL depth map: `depth_ndc` (`consts.rs:128-130`). The test
`tests/depth_test.rs` pins it (`:16`, `:26`, `:30`, `:40`).

The JavaScript needs no change in its logic. Each pass reads `engine.depth_bounds()` once, when the pass
is built, and sets `u_scaleNear` and `u_scaleFar` on its program (`passes/road.ts:145-147`,
`field.ts:130`, `scenery.ts:91`, `text.ts:83`). The shaders take the far edge as a uniform. Only comments
in those files name the constant.

### How a track becomes an engine today

```
 road.json ──moveby build──► track.bin ──┐
                                         ├──► loadTrack(trackBytes, sceneBytes, { assets, using })
 scene.moveby ──moveby build──► scene.wasm ┘            │
                                                        │  scene-module.ts:730
                                                        ▼
                        Engine.from_config_bytes_with_rows(bytes, rows)
                                                        │  decode(bytes) gives an EngineConfig
                                                        ▼
                        from_config(config, rows) ──► from_parts(route, fields, …, text)
                                                        │  engine.rs:506
                                                        ▼
                                             Core::new(samples) ──► from_core sizes the stores
```

- `loadTrack` is the documented entry of the library. The README of the package and the API page of the
  site list it. Its third argument is `LoadInputs`, with two members: `assets` and `using`
  (`packages/engine-binding/src/scene-module.ts:567-573`, `:675-679`).
- Every constructor ends in `from_parts` (`engine.rs:471`). `from_parts` calls `Core::new`
  (`engine.rs:506`) and `Engine::from_core` (`engine.rs:525`). `from_core` sizes the road store and the
  field store (`engine.rs:126-132`, `layers/road.rs:31-39`, `layers/field.rs:61`). So the view distance
  must be known when the engine is built.
- The track file is one format byte, then one section for each layer the track declares:
  `[tag · version · length · payload]`, in ascending tags (`config_wire.rs:5-30`). ROUTE is always there.
  Version 1 holds a polyline. Version 2 holds the numeric route (`route/wire.rs:40-88`).
- A section grows by a new version that appends bytes after the old payload. SCENERY and TEXT did this:
  version 2 appends the placed part. The writer emits version 2 only when the new part is present, so a
  committed version-1 track re-encodes byte for byte (`config_wire.rs:146-160`, `:389-398`).
- `road.json` has `version`, `route`, `lanes` and `fields`, and no other property
  (`additionalProperties: false`). The reader gives its first fault a code. The schema gives
  `ROAD_SCHEMA` (`packages/moveby-build/src/road.ts:10-13`, `:150-157`). `encodeTrack` hands the road to
  the encoder of the engine (`src/encode.ts:41-50`).
- A store that one draw cannot index fails loud when a pass is built: `ROAD_CAPACITY` or
  `FIELD_CAPACITY` (`packages/engine-binding/src/utils.ts:17-40`, `passes/road.ts:168`).

### What a new parameter touches

| Function | Call sites in `tests/` | In `src/` |
|----------|------------------------|-----------|
| `Engine::from_parts` | 15 | 3 |
| `Engine::from_config_bytes_with_rows` | 10 | 0 |
| `Engine::from_config` | 2 | 1 |
| `Engine::from_config_bytes` | 19 | 0 |
| `Engine::new` (the studio flavor) | 13 | 0 |

`Core::new` has six callers in `src/` (`engine.rs:506`, `test_ext.rs:125`, `:144`, `:165`, `:174`,
`:209`). No test calls it. `EngineConfig` has 26 literals in `tests/` and 6 in `src/`.

---

## Decision

1. **One value on each engine.** `Core` holds a `ViewDistance`, in metres. The engine gets it when it is
   built and keeps it. The default is 200 m.
2. **Every bound derives from that value.** Three methods of `ViewDistance` replace three constants:
   `cull_max_cz()` replaces `CULL_MAX_CZ`, `field_max_lateral()` replaces `FIELD_MAX_LATERAL`, and
   `scale_far()` replaces `SCALE_FAR`. The road window and the store size read the value. No other line
   spells the far bound again.
3. **Three sources, one order.** The page's `viewDistance` in `loadTrack` wins over the track's
   `viewDistance` in `road.json`. The track's value wins over the default.
4. **The track file.** ROUTE version 3 is version 2 plus the view distance in centimetres. `moveby build`
   writes version 3 only when `road.json` sets `viewDistance`. A file with version 1 or 2 gives no value.
5. **The page.** `LoadInputs` gains `viewDistance?: number`. `loadTrack` hands it to
   `Engine.from_config_bytes_with_rows(bytes, rows, view_distance)`.
6. **Refuse a bad value.** A value that is not a finite number above 0 fails when the engine is built.
   The code is `VIEW_DISTANCE`. Nothing is built.
7. **Two steps.** Phase 1 puts the value on the engine and keeps 160 m as the default, so no frame
   changes. Phase 2 moves the default to 200 m.

The costs, all measured on scratch copies (2026-12-05):

- **Every page draws to 200 m when it sets nothing.** Every frame of the two baseline goldens changes.
  In the 60-frame GL golden, 13 of the 94 `setup` lines and all 60 frame digests change. The fake-engine
  GL golden does not change. Constraints has the exact counts and hashes.
- **Store size.** On `track.bin` the road store grows from 62,784 B to 78,144 B (+24.5 %), that is
  327 → 407 quads. The field store grows from 57,440 B to 70,240 B (+22.3 %). On `home.bin` no store
  changes, because its straights are one merged quad each.
- **Call sites.** 27 test call sites gain one argument. 32 `EngineConfig` literals gain one field. Six
  test files read a constant that this plan removes.
- **The JavaScript surface grows.** One optional argument on two engine functions, one optional field on
  `LoadInputs`, and one optional property in `road.json`. A page that uses none of them compiles as
  before.
- **A large value on a dense track fails late.** One window of that track can hold more quads than one
  draw can index. `createScene` then throws `ROAD_CAPACITY`, not `loadTrack`. The README names this.
- **The far depth band is coarser.** The step size at a given `cz` does not change (Architecture, the
  last fork). The new band from 160 m to 200 m has the coarser step that the `1/cz` law gives.

---

## Architecture

### Fork 1 — fix the engine, or fix the scene

| Option | Cost | Verdict |
|--------|------|---------|
| **(a) Engine: a settable far bound** | An engine change, a bless and a new release before gacha sees it | **chosen** |
| (b) Scene: slow `capsule_2` to `vz ≤ 5.05` | `capsule_2` then lands at `z ≈ 267.5`, 11.5 m short of where Tiger put it (peak `cz` 158.9). The next author meets the same limit with no message | lost |

### Fork 2 — one value for everything, or a separate bound for objects

| Option | What changes | Cost | Verdict |
|--------|--------------|------|---------|
| **(A) One view distance** | Road, ground, depth map, horizon row, both object culls | The store growth and the bless | **chosen** |
| (B) A separate bound for objects | Only the object cull moves. The road, ground and depth edge stay at 160.25 m | See below | lost |

**(B) loses because of what it shows.** `capsule_2` touches down at `cz` 170.4 m. Under (B) the road
under it does not draw until position 118.7 m. For about 10 m of scroll, the capsule lies on road that
is not there. (B) also makes a second name for the far bound, the re-spelling that `object-far-cull.md`
closed.

### Fork 3 — where the developer sets it

Tiger answered this fork on 2026-12-05: **both**.

| Option | What it gives | Cost | Verdict |
|--------|---------------|------|---------|
| **Both `road.json` and `loadTrack`** | A track carries its own view distance. A page can change it without a new `track.bin`. | ROUTE version 3. `moveby build` reads and writes the field. `LoadInputs` gains a field. One order rule. | **chosen** |
| `loadTrack` only | A page sets the value. A track cannot carry one. | The smallest change: no file format, no build change. | lost |
| `road.json` only | A track carries its value. A page cannot change it without a new `track.bin`. | The file format and the build change. | lost |
| The scene language | A scene sets the value. | A change of the language in `~/works/ride`, and a new host-table version. Two repositories. | lost |

### Fork 4 — the default

Tiger answered this fork on 2026-12-05: **200 m**.

| Option | Cost | Verdict |
|--------|------|---------|
| **200 m** | Every frame of the three goldens changes. The stores grow on dense tracks. | **chosen** |
| 160 m | No golden changes. Gacha must set the value itself. | lost |
| No default: the page must set it | Every `loadTrack` call breaks: the README, the Quick Start, the site's samples. | lost |

Any value above 170.4 m fixes `capsule_2`. 200 m leaves 29.6 m above the measured peak. The same scene
model gives the speed at which `capsule_2` meets each bound: `vz` ≈ 5.88 for 180 m, and `vz` ≈ 6.65 for
200 m (it is 5.5 today).

### Fork 5 — fixed when the engine is built, or changeable per frame

**Fixed: chosen.** The stores are sized once, in `from_core`. Each pass sets `u_scaleFar` once, when the
pass is built. A change per frame needs stores that grow and uniforms that move. That is a new design.
It is a non-goal.

### Fork 6 — how the value lives in Rust

| Option | Cost | Verdict |
|--------|------|---------|
| **A type `ViewDistance` with its three derivations as methods, checked once in its constructor** | One new type | **chosen** |
| A plain `f32` on `Core`, and the three formulas as functions | The check has no single home. Three functions spell one concept. | lost |

| Member | Gives | Replaces |
|--------|-------|----------|
| `ViewDistance::DEFAULT` | the default, 160 m in Phase 1 and 200 m from Phase 2 | `VIEW_DISTANCE` |
| `ViewDistance::metres(m)` | the value, or an error with the code `VIEW_DISTANCE` | — |
| `cull_max_cz()` | `NEAR_PLANE + view` | `CULL_MAX_CZ` |
| `field_max_lateral()` | `cull_max_cz() / CAMERA_DEPTH` | `FIELD_MAX_LATERAL` |
| `scale_far()` | `CAMERA_DEPTH / cull_max_cz()` | `SCALE_FAR` |

The check is "a finite number above 0". The depth map divides by `SCALE_NEAR − SCALE_FAR`
(`consts.rs:129`). That difference is `view` itself, so a value of 0 or below inverts the map.

### Fork 7 — how the track file carries it

| Option | Cost | Verdict |
|--------|------|---------|
| **ROUTE version 3 is version 2 plus the value in centimetres. The writer emits it only when the field is set.** | The reader accepts three versions of ROUTE. | **chosen** |
| ROUTE version 3 always written | Every committed track is encoded again. The baseline fixtures change. | lost |
| A new section tag | `Engine::layers()` lists sections as layers (`engine.rs:234-236`). A setting is not a layer. | lost |
| A new format byte (`WIRE_VERSION` 6) | Every reader path changes. Every file is written again. | lost |
| A float32 in the file | The file writes metres in centimetres (`config_wire.rs:32-36`). A float32 is for `scale` only, whose range defeats that grid. | lost |

### Fork 8 — does `road.json` need `version` 2

**No: chosen.** The schema gains one optional property. A file that uses it stays `version: 1`. An old
library refuses the unknown property with `ROAD_SCHEMA`. A `version` of 2 would change 20 `road.json`
files for no gain.

### The depth precision

The depth map is linear in `scale = CAMERA_DEPTH / cz` (`consts.rs:113-130`). One step of a `b`-bit depth
buffer is `Δscale = (SCALE_NEAR − SCALE_FAR) / (2^b − 1)`, and the depth step in metres is
`Δcz = cz² · Δscale / CAMERA_DEPTH`. With `CAMERA_DEPTH = 0.267949`:

| | `SCALE_NEAR − SCALE_FAR` | `Δcz` at 160 m (16-bit) | `Δcz` at 200 m (16-bit) | `Δcz` at 200 m (24-bit) |
|---|---|---|---|---|
| 160 m (the base) | 1.070124 | 1.56 m | — | — |
| 200 m (the default of this plan) | 1.070458 (+0.03 %) | 1.56 m | 2.44 m | 0.0095 m |

The step at any given `cz` changes by 0.03 %. Only the new band beyond 160 m is new, and it follows the
same law. WebGL 1.0 gives a depth buffer of at least 16 bits (References).

---

## Implementation Plan

K = 4. Phase 1 is the base of the other three. Phase 3 comes before Phase 4, because the order rule of
Phase 4 reads the field that Phase 3 adds.

### Phase 1 — the engine holds the value. The default stays 160 m, so no frame changes

0. **Record the base** before the first edit: the counts of `bun run test` and of `test:wasm`, the four
   store sizes, `cargo clippy` warnings, both `.d.ts` files, and the sha256 of the three golden files
   (Constraints has them).
1. **Red first.** These tests do not compile at the base, because no constructor takes a view distance:
   - `tests/placed_test.rs`, on an engine built with 200 m:
     - `placed_card_draws_at_170_m` draws one quad (`4 * STRIDE` floats). The card is on the camera's
       forward axis, at `cam.pos + cam.forward · 170.4`.
     - `placed_card_past_the_far_bound_is_dropped`: a card at 201.25 m draws nothing.
   - `tests/depth_test.rs`: `the_far_edge_follows_the_view_distance`. `depth_bounds()` of an engine
     built with 250 m is `[SCALE_NEAR, CAMERA_DEPTH / 250.25]`.
   - `tests/lib_test.rs`:
     - `the_stores_grow_with_the_view_distance`. On `track.bin`, 160 m gives the road store 62,784 B and
       the field store 57,440 B. 200 m gives 78,144 B and 70,240 B.
     - `a_view_distance_that_is_not_a_positive_number_is_refused`. NaN, infinity, 0 and −1 each give an
       error with the message `VIEW_DISTANCE`.
2. **The type.** In `base/consts.rs`, remove `VIEW_DISTANCE`, `CULL_MAX_CZ`, `FIELD_MAX_LATERAL` and
   `SCALE_FAR`. Add `ViewDistance` with the five members of Fork 6. `depth_ndc` takes the far scale as a
   second argument, as the GLSL takes `u_scaleFar` as a uniform.
3. **The value flows.** `Core::new(samples, view)` keeps it (`core.rs:37`). `visible_window` and
   `depth_bounds` read it (`core.rs:124`, `:156`). The store size reads it: `max_window_quads(samples,
   view)` (`route/sample.rs:18`), then `max_window_floats` (`layers/road.rs:201`) and `max_field_floats`
   (`layers/field/mesh.rs:29`). `clip_lambda` takes it as a third argument (`layers/field/mesh.rs:55-69`).
   The four culls ask the core for the far bound.
4. **The constructors.** `from_parts` gains `view_distance: Option<f32>` as its last parameter
   (`engine.rs:471`). It checks the value there. `from_config_bytes_with_rows` and `from_config` gain
   the same parameter and pass it on (`engine.rs:218`, `:537`). `from_config_bytes` and `new` keep their
   signatures and pass `None`. The `demo*` constructors of `test_ext.rs` pass the default (five calls of
   `Core::new`).
5. **The call sites.** 27 test call sites gain `None`: 15 of `from_parts`, 10 of
   `from_config_bytes_with_rows`, 2 of `from_config`. They are in 10 test files: `absent_layer_wasm_test.rs`,
   `config_wire_test.rs`, `lanes_test.rs`, `lib_test.rs`, `placed_test.rs`, `road_route_test.rs`,
   `rows_test.rs`, `rows_wasm_test.rs`, `scenery_test.rs`, `value_entry_wasm_test.rs`. The four
   `clip_lambda` calls of `tests/lib_test.rs` (`:587`, `:589`, `:592`, `:594`) pass `ViewDistance::DEFAULT`,
   and the expectation at `:592` derives from it.
6. **The six test files that read a constant** read `ViewDistance::DEFAULT` and its methods instead:
   `depth_test.rs`, `elevation_test.rs`, `lib_test.rs`, `placed_test.rs`, `scenery_test.rs`, `text_test.rs`.
7. **The comments** that name a removed constant name the setting: four shader comments on the
   `u_scaleFar` lines, six in the passes, and the comments of `base/consts.rs`.
8. **Test gate (objective).** All of these, in order:
   - `cargo test --test placed_test` and `cargo test --test depth_test` in `packages/wasm-engine/`: the
     new tests pass.
   - `cargo test`, `cargo test --no-default-features` and
     `cargo test --no-default-features --features tooling` in `packages/wasm-engine/`: the base count
     plus the new tests, 0 fail.
   - `cargo clippy` in `packages/wasm-engine/`: no new warning.
   - `bun run --cwd packages/wasm-engine test:wasm`: 45 + 15 + 14 tests pass. The new tests are `#[test]`
     functions, so `test:wasm` does not run them.
   - `bun run --cwd packages/wasm-engine build:stable`. The `diff` of each `.d.ts` file against the
     base shows one change: `from_config_bytes_with_rows` gains `view_distance?: number | undefined`.
   - `bun run --cwd packages/moveby build`, then `bun run test` at the root: the base count plus the
     new tests, 0 fail.
   - **No bless.** `shasum -a 256` of the three golden files equals the base. A different hash is a
     defect in this phase, not a bless.
9. **Comprehension gate (subjective).** One question of three lines or fewer, for example: "An engine
   built with no view distance gives the same two `depth_bounds()` floats as before this phase. Which
   line computes the second one, and why are its bits equal to the old `SCALE_FAR`?" Tiger must answer
   correctly to reach `verified:1`.

### Phase 2 — the default becomes 200 m

1. `ViewDistance::DEFAULT` is `200.0`. Correct each comment that this makes false: the lateral cap is
   now about 747 m (`consts.rs:103-104`), and `tests/lib_test.rs:508` no longer names "a 160 m-deep
   straight".
2. **Fix the two tests that the new default breaks.** `tests/scenery_test.rs:159`
   (`billboard_is_culled_when_beyond_the_far_bound`) and `tests/text_test.rs:526`
   (`road_label_is_culled_when_beyond_the_far_bound`): lateral `-130` gives `cz` 181.0, now inside the
   bound. Use lateral `-170` (`cz` 220.9). Keep each setup assertion `cz >` the far bound. Correct the
   window comment (`(20.25, 180.25)` → `(20.25, 220.25)`). The two control tests (`scenery_test.rs:184`,
   `text_test.rs:549`) keep lateral `-100`.
3. **Bless, in its own commit.** `BASELINE_BLESS=1 cargo test --test baseline_test` in
   `packages/wasm-engine/` rewrites the two baseline goldens. Then `bun run --cwd packages/wasm-engine
   build:stable` and `GL_GOLDEN_BLESS=1 bun test scene-gl` at the root rewrites the two GL golden files.
   `scene-gl-calls.golden.json` must not change. The counts and the hashes must equal Constraints. A
   different count or hash is a defect, not a bless.
4. **Test gate (objective).**
   - `cargo test`, and the two other flavors, in `packages/wasm-engine/`: 0 fail.
   - `cargo clippy`: no new warning.
   - `bun run --cwd packages/moveby build`, then `bun run test` at the root: 0 fail.
   - `bun run --cwd packages/wasm-engine test:wasm`: 45 + 15 + 14, 0 fail.
   - `git diff --numstat` prints `81 81` for `scene-gl-60-frames.golden.json`, and nothing for
     `scene-gl-calls.golden.json`.
5. **Comprehension gate (subjective).** For example: "With the default at 200 m,
   `billboard_is_culled_when_beyond_the_far_bound` needed a new lateral value. Why did lateral `-130`
   stop pushing the card past the bound?"

### Phase 3 — the track file carries the value

1. **Red first.**
   - `tests/config_wire_test.rs`:
     - `encode` of a config with `view_distance: Some(250.0)` writes ROUTE version 3, and `decode` reads
       250.0 back.
     - A ROUTE of version 2 decodes with `view_distance: None`.
     - `encode` of a polyline route with a view distance is refused (`WIRE_UNSUPPORTED`).
   - `packages/moveby-build/tests/road.test.mts`: `viewDistance: 250` passes the reader. A string and 0
     give `ROAD_SCHEMA` with the path `/viewDistance`.
   - `packages/moveby-build/tests/build.test.mts`: `moveby build` of a road with `viewDistance: 250`
     gives a `track.bin`. An engine built from it has the far edge of 250.25 m.
2. **The codec.** `base/wire.rs` gains `SECTION_VERSION_V3` (`:92-96`). `write_route` takes the view
   distance (`route/wire.rs:40`). It returns version 3 for a numeric route with one. The payload is the
   version-2 payload plus the value in centimetres. `read_route` reads version 3 and gives the value back
   (`route/wire.rs:81`). `read_sections` accepts version 3 for ROUTE (`config_wire.rs:395-398`). The
   frame comment gains one line (`config_wire.rs:7-19`).
3. **The decoded track.** `EngineConfig` gains `view_distance: Option<f32>` (`contract.rs:18-29`).
   `from_config_bytes`, `from_config` and `new` pass it on to `from_parts` (`engine.rs:200`,
   `:537`, `:179`). The 32 literals gain `view_distance: None`.
4. **The encoder of `moveby build`.** `encode_track` and `encode_track_bytes` gain `view_distance:
   Option<f32>` as the last parameter (`config_wire.rs:219`, `:334`). Both are in the `tooling` flavor
   only. Six test call sites gain `None`.
5. **`packages/moveby-build`.** `road.schema.json` gains one optional property:
   `"viewDistance": { "type": "number", "exclusiveMinimum": 0 }`, with a `description`. `Road` gains
   `viewDistance?: number` (`src/road.ts:128`). `readRoad` passes it (`:150`). `encodeTrack` hands it to
   the encoder (`src/encode.ts:41`).
6. **Test gate (objective).**
   - `cargo test`, and the two other flavors: the count of Phase 2 plus the new tests, 0 fail.
   - `cargo clippy`: no new warning.
   - `bun run --cwd packages/wasm-engine test:wasm`: the count of Phase 2 plus the new encoder test.
   - `bun run --cwd packages/wasm-engine build:stable`. `dist-tooling/wasm_engine.d.ts` differs from
     the base by the one new parameter.
   - `bun run test` at the root: the count of Phase 2 plus the new tests, 0 fail.
   - `bun run --cwd apps/site test`: the base count, 0 fail. The road-file page gains the `viewDistance`
     row from the schema file.
   - **No bless.** The three golden files keep the hashes of Phase 2. The three committed `.road.bin`
     files and the two baseline `.bin` fixtures are byte-identical to the base.
7. **Comprehension gate (subjective).** For example: "A `track.bin` whose ROUTE section is version 2,
   and a page with no `viewDistance`: which view distance does the engine get, and which line decides
   it?"

### Phase 4 — the page overrides the track

1. **Red first.** In `packages/engine-binding/tests/scene-module.test.mts`:
   - `loadTrack(bytes, scene, { viewDistance: 250 })` gives an engine whose `depth_bounds()[1]` is
     `CAMERA_DEPTH / 250.25`.
   - A `track.bin` with 300 m and no page value gives the far edge of 300.25 m.
   - The same `track.bin` and a page value of 250 m give 250.25 m. The page wins.
   - `{ viewDistance: -1 }` rejects with an `Error` whose message is `VIEW_DISTANCE`, and
     `ERROR_MESSAGES.VIEW_DISTANCE` is its text.
2. **The binding.** `LoadInputs` gains `viewDistance?: number`, with its doc comment
   (`scene-module.ts:567`). `loadTrack` passes `inputs.viewDistance` (`scene-module.ts:730`).
3. **The order rule.** `from_config` takes the page's value, else the track's value, else the default
   (`engine.rs:537`). One line decides the order.
4. **The code.** `CORE_ERRORS` gains `VIEW_DISTANCE` (`packages/engine-binding/src/errors.ts:16`).
5. **The README.** `packages/moveby/README.md` gains a short section after "Draw it": how far the road
   draws, the three sources, their order, and the `ROAD_CAPACITY` consequence of a large value.
6. **Test gate (objective).**
   - `bun run --cwd packages/moveby build`, then `bun run test` at the root: the count of Phase 3 plus
     the new tests, 0 fail.
   - The package's `dist/scene-module.d.ts` has `readonly viewDistance?: number | undefined;` in
     `LoadInputs`.
   - `cargo test`, and the two other flavors: the count of Phase 3, 0 fail.
   - **No bless.** The three golden files keep the hashes of Phase 2.
7. **Comprehension gate (subjective).** For example: "`road.json` says `viewDistance: 300`, and the
   page passes `viewDistance: 250`. Which view distance does the engine get? Which line decides it?"

---

## Requirements

### Functional

- [ ] An engine built with no view distance draws to 200 m: a placed card at `cz` 170.4 m draws one
      quad, and `depth_bounds()[1]` is `CAMERA_DEPTH / 200.25`.
- [ ] An engine built with another view distance uses it: the far edge, the window and the two stores
      follow it.
- [ ] A `road.json` with `viewDistance: 300` builds a `track.bin`. An engine built from it has the far
      edge of 300.25 m.
- [ ] The page's `viewDistance` replaces the value of the track.
- [ ] A page value that is not a finite number above 0 fails with `VIEW_DISTANCE`. Nothing is built.
- [ ] A `road.json` value that is not a number above 0 fails with `ROAD_SCHEMA` at `/viewDistance`.
- [ ] A `track.bin` whose ROUTE section is version 1 or 2 gives no view distance.

### Non-functional

- [ ] Phase 1: the three golden files are byte-identical to the base.
- [ ] Phase 2: the three golden files equal the measured files of 200 m (Constraints).
- [ ] Phases 3 and 4: no golden changes.
- [ ] A `track.bin` built from a `road.json` without `viewDistance` is byte-identical to today's.
- [ ] The `.d.ts` changes are exactly the four that the phases name. No signature changes otherwise.
- [ ] No new clippy warning.
- [ ] Output stays a pure function of the track, the position and the aspect. The view distance is
      fixed for one engine. No clock and no iteration order enter.

---

## Non-goals

- **A change of the view distance while the engine lives** (Fork 5).
- **A separate bound for objects** (Fork 2).
- **The scene language as a home for the value** (Fork 3).
- **`version` 2 of `road.json`** (Fork 8).
- **The studio's JS-object constructor.** `Engine::new` passes the track's value and takes no page
  value. It is not a documented export.
- **The site's pages.** The site installs the package from npm (decision 112). Its own row,
  `site-view-distance`, moves the pin, corrects two sentences and adds one sample.
- **A release, and gacha's upgrade.** Gacha pins `@i7r.tech/moveby` `0.21.2-ywc`. The default of 200 m
  fixes its scene, so gacha needs only the new version. Shipping comes after `approved` (R6) and stays
  Tiger's call.
- **A control in the playground, and a fade at the far edge.** A card still appears suddenly at the
  bound, as it does at 160 m today.
- **A frame-time measurement.** The store size bounds the worst frame: 80 more road quads on
  `track.bin`. Measure the frame time only if a benchmark shows a change.

---

## Open Questions

*None.* Tiger answered Fork 3 and Fork 4 on 2026-12-05. The other forks are closed in Architecture, each
with its cost. To change a choice, answer at T3.

---

## Constraints

- **One derivation of the far bound** (`object-far-cull.md`; `consts.rs:87-93`). After this plan,
  `cull_max_cz()` is that one name. No line spells `NEAR_PLANE + view` again.
- **The value is set when the engine is built** (memory `feedback_construction_time_config_over_builder`).
  No setter follows the constructor.
- **Bless only by design, in its own commit** (`tests/baseline_test.rs:19-24`). Only Phase 2 blesses.
  The scratch runs of 2026-12-05 give the exact counts and hashes. Each phase compares against them:

  | Golden | At the base (160 m) | After Phase 2 (200 m) |
  |--------|---------------------|------------------------|
  | `tests/fixtures/baseline/home.txt` | `ad0c63e75e053ebb` | `8c7c5aa37d2345da` |
  | `tests/fixtures/baseline/track.txt` | `937a2dd0fd1579ba` | `7a9edb9518a0ed93` |
  | `packages/engine-binding/tests/fixtures/scene-gl-60-frames.golden.json` | `896157a03abad9c2` | `7786fde0ecd32890` |

  Each value is the first 16 hex digits of the sha256. The 200 m files were recorded on Darwin arm64
  with rustc 1.94.1, from the constant change. The baseline goldens change in these parts:

  | Golden | Frames | `road` | `field` | `fieldRanges` | `scenery` | `text` | `camera` | `backdrop` | `stores` |
  |--------|--------|--------|---------|---------------|-----------|--------|----------|------------|----------|
  | `home.txt` | 1192 | 1118 | 1188 | 32 | 0 | 0 | 1192 | 32 | 0 |
  | `track.txt` | 1030 | 924 | 1026 | 898 | 562 | 118 | 1030 | 680 | 2 |

  `state` changes in no frame. The 60-frame GL golden changes in 13 `setup` lines (8 buffer lines and 5
  `u_scaleFar` lines), 8 `first` lines and all 60 `frames` digests. `git diff --numstat` prints `81 81`
  for it.
- **The goldens pass only on macOS arm64 with rustc 1.94** (`CLAUDE.md` §10). Bless on that platform.
- **Derive test values from the value** (memory `feedback_test_derives_from_constants`). A test at the
  default reads `ViewDistance::DEFAULT`. A test of another value builds its engine with that value.
- **The rules of the track file** (`config_wire.rs:20-27`): tags ascend. A new version appends bytes
  after the old payload. The writer emits a new version only when the new part is present.
- **Fail loud, with a stable code** (`PRINCIPLES.md` §7). A bad page value is `VIEW_DISTANCE`. A bad
  `road.json` value is `ROAD_SCHEMA`. No empty-as-success engine exists.
- **The Uint16 index cap** (`ENGINE_FOUNDATIONS.md` §8; `utils.ts:17-40`). A view distance that makes one
  window of a track larger than 16,383 quads throws `ROAD_CAPACITY` or `FIELD_CAPACITY` when the pass is
  built. This plan keeps that guard. The README names the cause.
- **The depth map's window** (`ENGINE_FOUNDATIONS.md` §9, RFC hook 3). The geometry stays inside
  `[NEAR_PLANE, cull_max_cz()]`, and `depth_bounds` moves with it. Both read the same value.
- **The culls stay conservative** (`ENGINE_FOUNDATIONS.md` §15). The window and the four culls read one
  value, so they cannot disagree.
- **The schema's `description` is page copy.** The site's road-file page shows it
  (`apps/site/src/routes/reference/road-file/+page.svelte:13-16`). Write it in the site's voice
  (`CLAUDE.md` §5.2).
- **Determinism** (`CLAUDE.md` §10, commitment 3; `PRINCIPLES.md` §11).
- **Correct each comment that the change makes false** (`PRINCIPLES.md` §21).
- **A new decision row at T3.** This plan replaces Fork 2, option C of the first draft, which made a
  per-track view distance a non-goal.

---

## References

| Topic | Source | Tier |
|-------|--------|------|
| The far bound and its single name | `packages/wasm-engine/src/base/consts.rs:33-38`, `:84-94`, `:101-130` | 3 |
| The nine lines that read the constant | `core.rs:124`, `:156`; `layers/scenery.rs:161`, `:241`; `layers/text.rs:197`, `:268`; `layers/field/mesh.rs:55-69`; `route/sample.rs:18-30` | 3 |
| How a track becomes an engine | `engine.rs:126-145`, `:177-221`, `:471-549`; `core.rs:37-45`; `layers/road.rs:31-39`; `layers/field.rs:61`; `layers/field/mesh.rs:29-34` | 3 |
| `loadTrack` and its third argument | `packages/engine-binding/src/scene-module.ts:567-573`, `:675-679`, `:730` | 3 |
| The passes read the depth bounds once | `packages/engine-binding/src/passes/road.ts:142-151`, `field.ts:130`, `scenery.ts:91`, `text.ts:83` | 3 |
| The track file: frame, sections, versions | `packages/wasm-engine/src/config_wire.rs:5-37`, `:87-110`, `:122-160`, `:360-413`; `route/wire.rs:40-88`; `base/wire.rs:13-27`, `:92-96` | 3 |
| The decoded track | `packages/wasm-engine/src/contract.rs:18-29`, `:36-52` | 3 |
| The encoder of `moveby build` | `config_wire.rs:219-226`, `:334-344`; `packages/moveby-build/src/encode.ts:41-50` | 3 |
| `road.json`: its schema and its reader | `packages/moveby-build/road.schema.json`; `src/road.ts:10-13`, `:128-157` | 3 |
| The error codes of the core | `packages/engine-binding/src/errors.ts:14-19` | 3 |
| The Uint16 index cap and its guard | `packages/engine-binding/src/utils.ts:11-40`, `passes/road.ts:160-168` | 3 |
| The site reads the schema of the workspace | `apps/site/src/routes/reference/road-file/+page.svelte:13-16`; `apps/site/tests/reference.test.mts:66-79` | 3 |
| A constant that became a value on the core | `.claude/tasks/lib-route-camera.md`, Decision 1 | 3 |
| A section that grew by a new version | `config_wire.rs:146-160`, `:389-398`; `.claude/tasks/lib-world-objects.md` | 3 |
| The plan that made `CULL_MAX_CZ` | `.claude/tasks/object-far-cull.md` | 3 |
| The depth map | `.claude/tasks/depth-test.md`; `ENGINE_FOUNDATIONS.md` §9 | 3 |
| The index ceiling | `ENGINE_FOUNDATIONS.md` §8 | 3 |
| One-interval culling | `ENGINE_FOUNDATIONS.md` §15 | 3 |
| The bless rule | `packages/wasm-engine/tests/baseline_test.rs:1-36`; `packages/engine-binding/tests/scene-gl.test.mts:448-459` | 3 |
| The size band of the shipped core | `packages/moveby/tests/pack.test.mts:34-41` | 3 |
| The gacha scene and its equations | `~/exploring/ywc-21/gacha/src/lib/moveby/scene/{scene,capsule,loop_release_motion,road_profile}.moveby`, at `232941b` plus Tiger's uncommitted edits (2026-12-05) | 3 |
| A WebGL 1.0 depth buffer has at least 16 bits | Khronos, *WebGL Specification 1.0*, §5.2 `WebGLContextAttributes`, `depth` | 2 |
