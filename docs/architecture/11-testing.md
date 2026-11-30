# 11. How it is tested

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 10. Errors](10-errors.md) · [12. How to add a layer →](12-adding-a-layer.md)

## In short

Four test layers run with no browser and no GPU. `cargo test` checks the Rust math, the codec and the
rules: 351 tests on each flavor. One of its tests, the baseline gate, compares every frame of the two
real tracks, bit for bit, with committed goldens. `wasm-pack test` checks the JS seam of the real `.wasm`:
56 tests. `bun test` checks the binding's GL calls with a fake engine and a recording GL: 37 tests.
No gate draws a real pixel.

## What each layer sees

```text
                                 cargo   baseline   wasm-pack   bun     nothing
 Rust pure functions (math,        ■                                     
   codec, rules, emit)
 Every frame's floats, 2 tracks             ■
 The JS ↔ Rust seam of the .wasm                       ■
 The binding's GL calls                                            ■
   (fake engine, fake GL)
 Real GPU pixels, real shaders                                             ■
```

## The layers

| Layer | Command | Count at `1dc9e10` | What it runs | What it can catch |
|---|---|---:|---|---|
| Native tests | `cargo test` and `cargo test --no-default-features` | 351 + 351 | 20 files in `tests/` and 5 unit tests in `src/`. They build engines with `from_parts` or the `demo*` helpers and call pure functions. New since `878ceca`: `placed_test.rs` (6, the placed cards and the value block) and `camera_offset_test.rs` (3, the camera seat) | a wrong number in the geometry, the codec, a rule, a spring, an equation |
| Baseline gate | part of `cargo test` (`tests/baseline_test.rs`) | 6 (≈ 16 s) | a fixed ride over `home.bin` and `track.bin`, at 16:9 and 9:16. Each frame's buffers, ranges and uniforms become FNV-1a digests | **any** changed bit in what the passes read |
| Wasm tests | `bun run --cwd packages/wasm-engine test:wasm` | 49 + 7 | the real `.wasm` in node: the JS object reader, `from_config_bytes`, absent layers seen from JS, the lean flavor's surface | a fault at the JS seam: a wrong type, a wrong code, a missing method |
| Binding tests | `bun test` | 37 (333 `expect` calls, 3 files) | `createScene` and the passes against `fake-engine.mts` and `recording-gl.mts` | a changed GL call, a wrong draw order, a switch left on, a code with no message |
| Types | `bun run check-types` | — | the build, then `tsc` over the binding | a type that does not match the built `.d.ts` |

### The baseline gate

The gate's script, for each track and each aspect, on a fresh engine ([`baseline_test.rs:8-14`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/tests/baseline_test.rs#L8-L14)):

```text
Forward   s = 0, 5, 10, …, track_length
3 dwells  one rewind frame at s = 0, then one position held while time runs
Back      s = track_length, track_length − 50, …, 0
```

One golden line per frame. `home.bin` at frame 0 (`tests/fixtures/baseline/home.txt`):

```text
1.7778 0000 road=49:da251403ee2f78b4 field=40:5638fd680ea102ad fieldRanges=6:ba024298e247662c
            scenery=300:20036b25f9b1a51b text=0:88201fb960ff6465 camera=11:ff66279d745e5cd6 …
```

`road=49` is 49 values: one quad of 48 floats, plus `dash_anchor()`. The digest after the colon covers
the bits. **Only an RFC that changes the output by design may rewrite a golden**
(`BASELINE_BLESS=1`, [`baseline_test.rs:20-25`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/tests/baseline_test.rs#L20-L25)). The goldens were recorded on macOS arm64 with rustc
1.94 (1.94.1 since the last bless). `sin`, `cos` and `exp` come from the platform, so another platform can
differ with no engine change. One RFC has blessed since `878ceca`: `lib-world-objects` phase 3 (`429a326`)
rewrote the `text` part, because a text range grew from 5 floats to 6 (the alpha). So 1,455 of the 3,030
lines of `track.txt` changed, each only in its `text=` part. `home.txt` (no text) changed only its
"recorded on" line.

### The GL golden

`tests/fixtures/scene-gl-calls.golden.json` holds every GL call of a scene with all six layers. It was
recorded from the old `SceneRenderer` before that class was removed. `createScene` must make the same
calls, with the list in any order. The spy names each GL object by what it is (its shader files, its
first data, its image), so two builds that make objects in a different order still give the same lines
([`recording-gl.mts:1-9`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/engine-binding/tests/recording-gl.mts#L1-L9)). The only calls taken out before the comparison are the new
`disableVertexAttribArray` calls.

### The message guard

`tests/errors.test.mts` reads every `.rs` file of the engine. It collects the codes in the `code()`
functions and in each `JsError::new("…")`. Each code must have exactly one sentence, and no table may
hold a code that nothing raises.

## What no gate covers

| Not covered | Why it matters | What was done instead |
|---|---|---|
| Real pixels and real shader compiles | A GLSL fault on one GPU driver shows only there | A one-off headless Chrome run on 2026-11-28: the old renderer and `createScene` gave 0 different bytes over 22 frames on each track, and a changed atlas did show. Not a gate |
| The TS strides and section tags against Rust | The fake engine has its own copies | Nothing ([6. Coupling](06-coupling.md)) |
| WebAssembly memory growth between a fill and its upload | A real engine can move its memory. The fake cannot | Nothing. The order is a comment |
| Hostile track files, broadly | The codec tests use chosen bad files | A one-off run of 640,000 mutated files through the decoder, for the first version of this page (`878ceca`), found no panic. It was not repeated at `1dc9e10`. Not a gate. It missed two debug-build panics that are now fixed ([13](13-known-gaps.md)) |
| Other platforms' float math | The goldens are macOS arm64 only | Nothing |

## How to run every gate

```sh
cd ~/works/moveby
bun run --cwd packages/wasm-engine test       # cargo test, both flavors (includes the baseline gate)
bun run --cwd packages/wasm-engine test:wasm  # wasm-pack test --node, both flavors
bun test                                      # the binding
bun run check-types                           # build, then tsc
```

Sources: the test files named; the counts from one run of `bun run test` and `test:wasm` at `1dc9e10`
(cargo: 702 passed, 0 failed; wasm-pack: 56 passed, 0 failed; bun: 37 pass, 0 fail). `check-types` runs the
nightly build first, and this machine has no nightly toolchain. So its second half, `tsc --noEmit -p
packages/engine-binding`, ran over the `build:stable` output: exit 0. `git log 878ceca..1dc9e10 --
tests/fixtures/baseline/` lists one commit, `429a326`.
