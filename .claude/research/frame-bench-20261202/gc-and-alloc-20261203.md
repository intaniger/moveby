# GC and allocation of `scene.draw()` — where the garbage comes from (2026-12-03)

## Summary

This note answers two questions about `@i7r.tech/moveby` 0.0.21-ywc in Chrome 158 on the M1 Max.

1. **Does a garbage collection (GC) delay a frame?** No. 766 main-thread GC pauses fell in the timed
   frames of 72 passes. No pause overlapped the work of a frame. No pause came before a late frame.
2. **Which code makes the garbage?** `scene.draw()` makes about **3.3 KB of JS heap garbage per frame**.
   The rest of the page makes about 0.23 KB. The table in "Allocation, line by line" names each line.

The data is in `results/run-20261203-gc/`: `gc.json`, `raw.json` (launches 1–3) and `alloc.json`.

## Method

```
bench.mts --gc      a trace of the GC categories around each pass      → gc.json
                    (disabled-by-default-v8.gc, disabled-by-default-cppgc, one user-timing anchor)
bench.mts --alloc   V8's sampling heap profiler around a cpu pass and   → alloc.json
                    a clear pass, per scene (interval 256 B, objects
                    that a minor or a major GC collected are kept)
```

- **GC → frame.** `bench.js` records the rAF time and the work window of each frame (`pass(…, record)`).
  The anchor mark maps the trace clock to `performance.now()`. One GC is a run of slices less than 0.5 ms
  apart. The positive control (`results/gc-control-20261203/`) forced a full GC 5 s into a cpu pass. The
  probe found a major GC at that time (frame 301). The gaps inside one GC were all under 0.5 ms. The gaps
  between two GCs were 2 ms or more.
- **Overhead.** In the control run, the cpu p50 was 0.265 ms and 0.215 ms. Both are inside the launch range
  of `run-20261202` (0.205–0.307 ms). So the GC trace has no cost that the bench can resolve.
- **Allocation → line.** The profile names a function by the line where it starts. So `--alloc` keys each
  sample by the deepest frame in the binding bundle and by the callee below it. Then it finds that call in
  the function body and maps the bundle line to `packages/engine-binding/src` by its text. The bundle is
  not minified, and each source file has a `// ../engine-binding/src/<file>.ts` marker.
- **Inlining.** When V8 inlines a function, its bytes appear under the caller. Two rows below are
  **inferred**, not observed directly. (1) `scene.draw → (self)` (317 B) is the spread of `clearToGround`.
  Evidence: in two scenes `clearToGround` stays a separate function and shows its own spread bytes, and the
  spread of `fillSky`, the same expression, costs 303 B. (2) The `(self)` bytes of the field `draw` are its
  three closures. Evidence: the closures are the only allocating expressions in that body.

## GC result (launches 1–3: 6 scenes × 4 passes × 3,000 timed frames)

| Main-thread GC kind | Pauses | Total ms | Max ms | Overlapped frame work |
|---------------------|-------:|---------:|-------:|----------------------:|
| minor (scavenge) | 711 | 412.5 | 3.73 | 0 |
| major (mark-compact) | 41 | 132.7 | 8.56 | 0 |
| incremental mark | 6 | 7.1 | 2.53 | 0 |
| Blink (cppgc) | 7 | 2.7 | 1.69 | 0 |

- The passes that call `scene.draw()` have 12.7 (`cpu`), 13.5 (`gpu`) and 14.2 (`sync`) GCs per pass. The
  `base` pass does not call it, and has 2.2. The `sync` and `base` passes run the same harness code, and
  only `sync` draws. So `scene.draw()` makes about 85 % of the garbage.
- A minor GC comes every 262 frames (p10 209, p90 287). The rate is the same in all six scenes. So the
  garbage does not scale with the geometry.
- 680 pauses had a next frame in the pass. No next rAF interval was over 12.5 ms. In the run, 16 of
  216,000 intervals were over 12.5 ms, and no GC came before any of them.
- No `cpu` frame over 2 ms (11) and no `gpu` frame over 2 ms (38) had a GC on it. The slowest frame of each
  pass had no GC on it either.
- The main thread spends 7.81 ms in GC per 25 s `cpu` pass. The `base` floor is 1.85 ms. So `scene.draw()`
  adds about 6 ms per 25 s: 0.24 ms per second, about 0.03 % of the main thread. Background GC threads add
  5.92 ms per `cpu` pass (1.34 ms for `base`).

Launch 4 stopped: "Inspected target navigated or closed". The likely cause: another session ran a bench on
the same DevTools port (9336). The bench seen afterwards started after the failure, so this is not proven. `bench.mts` now takes `--port` and refuses a port that already answers.

## Allocation, line by line (`alloc.json`, mean of 6 scenes, bytes per frame)

The `cpu` pass allocates 3,521 B per frame. The `clear` pass (harness and Chrome only) allocates 233 B.
So the library allocates about **3,288 B per frame**.

| Cause | B/frame | Source lines |
|-------|--------:|--------------|
| `Vec<f32>` / `Vec<u32>` returns: the glue copies each one with `.slice()` (a new `ArrayBuffer`), and the pass takes two `subarray` views of the camera | 1,497 | `passes/field.ts:287–289`, `:309`, `:327`, `:344–346`; `passes/road.ts:201–203`; `passes/scenery.ts:210–212` |
| spread arguments: `gl.clearColor(...this.sky, 1)`, `gl.clearColor(...this.ground, 1)` | 634 (317 inferred) | `passes/backdrop.ts:39`, `:27` (inlined into `scene.draw`) |
| closures made each frame: `bind`, `bindAttr`, `drawRange`, `bindAtlas` | 529 (304 inferred) | `passes/field.ts:265`, `:300`, `:331`; `passes/road.ts:175`; `passes/scenery.ts:188`; `passes/text.ts:191` |
| typed-array views from the cast intrinsic: `value_view`, `fill_*_and_view` | 261 | `scene-module.ts:636`; `passes/road.ts:168`, `field.ts:258`, `scenery.ts:180`, `text.ts:184` |
| `Object.values(locations)` in `disableAttributes` | 240 | `utils.ts:90` (called at `road.ts:223`, `field.ts:321`, `:369`, `sky.ts:94`, `scenery.ts:232`, `text.ts:232`) |
| other (no line found: a boxed number or an inlined builtin) | ~124 | `passes/sky.ts` `draw`, `scene-module.ts` `draw` |

The 1,497 B row sums `field draw → slice` (396), `→ subarray` (299), `→ camera_basis` (242),
`→ getArrayF32FromWasm0` (116), `road draw → slice` (141), `→ subarray` (122), `→ getArrayF32FromWasm0`
(59), and `scenery draw → camera_basis` (82), `→ subarray` (40). The profile cannot split one `slice` row
between `camera_basis` and the `*_draw_ranges` calls, because the glue is inlined.

## Store capacity against one frame's upload (bun, the npm engine, 3,000 frames per scene)

`max_*_draw_bytes()` is the capacity of a vertex store. The bytes are the length of `fill_*_and_view()`.

| Scene | road cap / max used | field cap / max used | scenery cap / max used | text cap / max used |
|-------|--------------------:|---------------------:|-----------------------:|--------------------:|
| chaos | 576 / 192 | 800 / 160 | 240 / 240 | 400 / 400 |
| launch-night | 576 / 192 | 800 / 160 | 2,400 / 1,600 | 880 / 880 |
| log_1 | 576 / 192 | 800 / 160 | 80 / 80 | 0 / 0 |
| quick-start | 61,824 / 61,632 | 52,800 / 51,360 | 80 / 80 | 400 / 400 |
| switchbacks | 61,824 / 61,632 | 52,800 / 51,360 | 480 / 480 | 880 / 880 |
| tiger_teaching | 576 / 192 | 800 / 160 | 80 / 80 | 0 / 0 |

An upload of the whole capacity of all four stores costs at most 4,304 B more per frame than the used
bytes (`launch-night`: 384 + 640 + 2,400 + 880). `quick-start` and `switchbacks` upload about 113 KB per
frame already. Each store is a `Vec::with_capacity(max_floats)` (`layers/{road,field,scenery,text}.rs`), so
its pointer does not move. Script: `capacity.mts` (`bun .claude/research/frame-bench-20261202/capacity.mts`).

## Not measured

- **Frame time after a change.** No GC overlapped a frame, so this note predicts no frame-time change.
- **The WASM side.** `camera_basis` (`vec![…]`) and the three `*_draw_ranges` (`.clone()`) also allocate in
  WebAssembly memory each frame. That memory has no GC. The profiler does not see it.
- **Other machines and browsers.** One M1 Max, Chrome 158 only.
