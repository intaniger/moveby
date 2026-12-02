# Frame bench — time per frame of the published package, in Chrome (2026-12-02)

## Summary

This document measures the time per frame of `@i7r.tech/moveby` 0.0.21-ywc, the npm build that
`apps/site` installs. The bench rides each of the six playground scenes from 0 m to the end of the track.
It does this in Chrome only, on the M1 Max GPU, at 120 Hz. Over 90,000 frames per measure, the library
uses **0.27 ms of main thread at p50 and 0.82 ms at p99**. It uses **0.26 ms of GPU at p50 and
0.95 ms at p99**. The sum of the two is **0.56 ms at p50, 1.04 ms at p95 and 1.38 ms at p99**. The
budget is 8.33 ms. One frame in 90,000 went over it. Chrome delivered 120.0 fps, and 3 intervals in
90,000 were longer than 1.5 × the budget.

These numbers exclude the CPU work of Chrome's GPU process. A Chrome trace measures that work
separately. With nothing excluded, the CPU busy time of one frame (the page's main thread plus every
thread of the GPU process) is **2.13 ms at p50 and 5.13 ms at p99**. A frame that draws only a WebGL
clear costs **1.86 ms at p50**. So most of the whole frame is Chrome's own cost of a WebGL canvas, and
the library adds about 0.27 ms to it at p50.

## Set-up

```
bench.mts (Bun)                                   headed Chrome 158, fresh profile
  ├─ static server, COOP + COEP  ──── HTTP ────►  bench.html  (crossOriginIsolated = true)
  │    /pkg/*    ← apps/site/node_modules/@i7r.tech/moveby  (npm build, read only)
  │    /tracks/* ← apps/site/build/tracks                   (moveby build output)
  │    /*.png    ← apps/site/build                          (the three atlases)
  └─ DevTools protocol  ────────────────────────►  bench.js: load → sanity → 4 passes
                                                    canvas 1280 × 720, all six layers
```

- **Machine.** MacBookPro18,4, Apple M1 Max, macOS 26.6.2, on AC power. The display runs at 120 Hz
  (ProMotion). The measured median rAF interval is 8.33 ms.
- **GPU.** `ANGLE (Apple, ANGLE Metal Renderer: Apple M1 Max)`. The bench refuses a software renderer.
- **Timer.** The page is cross-origin isolated, so `performance.now()` has a 5 µs resolution. The bench
  measured 0.0050 ms in every launch. Without isolation, Chrome coarsens the timer to 100 µs.
- **Scenes.** The six playground variants: `chaos`, `launch-night`, `log_1`, `quick-start`, `switchbacks`,
  `tiger_teaching`. The bench loads each one as `Playground.svelte` does: the same assets, the same six
  layers, the same atlases. It waits for `scene.ready`, because a pass draws nothing until its atlas arrives.
- **Sanity gate.** Before it times a scene, the bench draws it at three positions. It reads back a
  41 × 23 grid. Each picture must hold more than one colour, and the pictures must differ. All 30
  scene loads passed. **Correction (2026-12-02, after the run):** in `run-20261202` this check read the
  canvas size before its first draw (300 × 150, the default), so it checked only the lower-left
  300 × 150 corner of the picture. The library sizes the canvas to its CSS size (1280 × 720) inside that
  first draw, and every timed pass runs after it. A probe with the fixed check reads 1280 × 720 in all
  six scenes, with 62–125 colours on the grid. The timings stand.
- **Frames.** A pass draws one frame per `requestAnimationFrame`. Frame `i` of `n` puts the position at
  `i / n × track_length` and the clock at `i / 120` s. Sliders stay at their initial value. So each pass
  is one full ride, and every launch draws the same frames. 300 untimed warm-up frames sweep the ride
  first.
- **Repeats.** 5 independent Chrome launches. Each launch takes the scenes in a seeded random order. The
  pass order rotates with the launch, so no pass is always the first (cold) or the last (hot).

## The measures

Each measure is a separate pass, so one probe never changes the timing of another.

| Pass | What it times | What it includes | What it excludes |
|------|---------------|------------------|------------------|
| `cpu` | `performance.now()` around `scene.draw()` | the binding JS, the engine WASM, the scene-module WASM, the WebGL calls (command encoding) | the GPU work, Chrome's compositor |
| `gpu` | `EXT_disjoint_timer_query` `TIME_ELAPSED` around `scene.draw()` | the GPU execution of every command that the frame issued, the clear included | the CPU |
| `paired` | `cpu[i] + gpu[i]`, the same frame `i` of the same launch | both, as if the GPU started only when the CPU stopped | the CPU work of Chrome's GPU process (see `trace`) |
| `sync` | `scene.draw()` + `readPixels` of 1 px | the CPU, the IPC to Chrome's GPU process, the GPU, and a readback round trip | nothing |
| `base` | a clear + `readPixels` of 1 px | the readback round trip alone | — |
| `raf` | the rAF interval during the `cpu` pass | the frame rate that Chrome delivered | — |
| `trace` | a Chrome trace of the `cpu` pass, and of a `clear` pass (one WebGL clear per frame) | the CPU busy time of the page's main thread and of every thread of Chrome's GPU process: command decode, ANGLE → Metal, IPC, compositing | the GPU execution (that is `gpu`). One launch, 1,200 frames per scene and kind |

Percentiles use linear interpolation between ranks (Hyndman & Fan type 7, the default of R and NumPy).
"Launch range" is the min–max of a percentile over the 5 launches. "Mean 95 % CI" is a Student-t
interval over the 5 launch means (df = 4).

## Results — all six scenes, pooled

All times in ms. n = 90,000 frames per row (6 scenes × 5 launches × 3,000).

| Measure | mean ± sd | mean 95 % CI | p50 | p90 | p95 | p99 | p99.9 | max | > 8.33 ms |
|---------|----------:|-------------:|----:|----:|----:|----:|------:|----:|----------:|
| `cpu` library main thread | 0.294 ± 0.188 | 0.247–0.341 | 0.265 | 0.520 | 0.595 | 0.815 | 1.510 | 8.905 | 1 |
| `gpu` GPU | 0.307 ± 0.152 | 0.293–0.320 | 0.263 | 0.442 | 0.525 | 0.951 | 1.809 | 5.383 | 0 |
| `paired` CPU + GPU | 0.601 ± 0.256 | 0.542–0.661 | 0.556 | 0.908 | 1.039 | 1.377 | 2.458 | 9.281 | 1 |
| `sync` draw + readback | 2.597 ± 1.009 | 2.439–2.755 | 2.505 | 3.740 | 4.120 | 5.625 | 9.150 | 22.210 | 174 |
| `base` readback alone | 2.042 ± 0.872 | 1.995–2.090 | 1.940 | 3.005 | 3.525 | 4.990 | 8.460 | 18.080 | 95 |

Delivered rate: **120.0 fps** (mean rAF interval 8.331 ms, 95 % CI 8.330–8.333). Intervals longer than
1.5 × the budget (12.5 ms): **3 of 90,000**.

The per-scene rows, the launch ranges and the rAF table are in `results/run-20261202/tables.md`.
Per scene, the `paired` p50 runs from 0.448 ms (`log_1`) to 0.750 ms (`switchbacks`). Its p99 runs
from 1.231 ms (`tiger_teaching`) to 1.505 ms (`switchbacks`).

## Where the main-thread time goes

A CPU profile of one launch samples every 50 µs during the `cpu` pass. The values are self time per
frame, in ms. The warm-up frames are included.

| Owner | chaos | launch-night | log_1 | quick-start | switchbacks | tiger_teaching |
|-------|------:|-------------:|------:|------------:|------------:|---------------:|
| library WASM (engine) | 0.014 | 0.014 | 0.011 | 0.052 | 0.048 | 0.010 |
| library JS (binding, passes) | 0.023 | 0.025 | 0.021 | 0.018 | 0.020 | 0.018 |
| library JS (wasm-bindgen glue) | 0.006 | 0.007 | 0.005 | 0.008 | 0.007 | 0.004 |
| scene module WASM (the page's `scene.wasm`) | 0.005 | 0.015 | 0.004 | 0.002 | 0.003 | 0.004 |
| browser native (the WebGL calls) | 0.049 | 0.043 | 0.048 | 0.049 | 0.046 | 0.035 |
| browser `(program)` | 0.141 | 0.139 | 0.134 | 0.133 | 0.127 | 0.114 |
| garbage collector | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 | 0.001 |

The library's own code (engine WASM + binding JS + glue) costs 0.04–0.08 ms per frame. Two scenes
(`quick-start`, `switchbacks`) spend about 4 × more time in the engine WASM. They are the only two
whose route turns and climbs (770 m and 610 m long). The other four are one straight 300 m segment. All
six have lanes. The bench did not isolate which of these differences causes the extra time. Most of the
main-thread time is in the browser. That is `(program)` (native work that V8 cannot attribute to a JS
frame) and the WebGL calls. `(program)` also holds work outside `scene.draw()`, for example the rAF
dispatch. So this table shows proportions, not an exact split of the `cpu` pass.

## The whole frame — Chrome's GPU process

The `cpu` pass ends when the library has written its WebGL commands into Chrome's command buffer. Chrome's
GPU process then decodes the commands, ANGLE translates them to Metal, and the compositor puts the canvas
on screen. That CPU work is in no page timer. A Chrome trace (`bench.mts --trace`) records it.

```
renderer process                     GPU process (Chrome)                      GPU (M1 Max)
CrRendererMain                       CrGpuMain, VizCompositorThread, IO
 scene.draw() ── command buffer ──►   decode → ANGLE → Metal, composite  ──►    execute
 └ `cpu` pass ┘                       └──────── `trace` only ────────┘          └ `gpu` pass ┘
```

A frame is the window between two `FireAnimationFrame` starts on the page's main thread. A thread is
busy while one of its `toplevel` tasks runs. The bench merges the tasks of one thread, so a nested task
is not counted twice. It traces each scene twice: drawing with the library (`cpu`) and drawing one clear
(`clear`). All six scenes pooled, n = 7,200 frames per row, times in ms:

| Thread busy time per frame | kind | p50 | p90 | p95 | p99 | p99.9 | max |
|----------------------------|------|----:|----:|----:|----:|------:|----:|
| page main thread | library | 0.615 | 1.218 | 1.387 | 1.788 | 4.225 | 6.484 |
| page main thread | clear | 0.379 | 0.669 | 0.761 | 1.036 | 2.391 | 4.342 |
| GPU process, all threads | library | 1.485 | 2.644 | 3.000 | 3.773 | 5.857 | 10.285 |
| GPU process, all threads | clear | 1.456 | 2.390 | 2.670 | 3.408 | 6.042 | 8.451 |
| **both (nothing excluded)** | **library** | **2.130** | **3.814** | **4.244** | **5.128** | **8.021** | **13.223** |
| both | clear | 1.862 | 3.028 | 3.360 | 4.201 | 6.590 | 9.164 |

1. **The whole frame is inside the budget at p99.** 5.13 ms is 62 % of 8.33 ms. This is CPU time summed
   over threads that run in parallel, so the wall time of a frame is shorter. It also holds the overhead
   of the trace itself: the traced main thread costs 0.615 ms at p50, and the untraced `cpu` pass costs
   0.265 ms.
2. **Most of the whole frame is Chrome's.** A clear-only frame costs 1.86 ms at p50. The library adds
   0.27 ms to that at p50. Per scene, the library minus clear p50 runs from −0.15 to +0.86 ms.
3. **The GPU process does not resolve the library.** Per scene, its library minus clear p50 runs from
   −0.28 to +0.44 ms. In 3 of the 6 scenes the clear-only frame cost more. The library's share of the
   GPU process is smaller than the run-to-run noise of one traced launch.

## How to read the numbers

1. **The budget has a large margin.** The `paired` p99 is 1.38 ms. That is 17 % of the 8.33 ms budget at
   120 Hz, and 8 % of the 16.7 ms budget at 60 Hz. With nothing excluded (the trace), the p99 is 5.13 ms.
2. **The `paired` measure is an upper bound.** In a real frame, the GPU starts on the first draw call while
   the CPU encodes the next one. `paired` adds the two as if they did not overlap. It also adds a CPU tail
   and a GPU tail from two different passes. These tails do not occur in the same real frame, so the p99.9
   and the max of `paired` are pessimistic.
3. **A cross-check agrees.** `sync` p50 − `base` p50 = 2.505 − 1.940 = **0.565 ms**. The `paired` p50 is
   **0.556 ms**. Two independent methods give the same median within 0.01 ms. This is a difference of
   medians, not a distribution, so the bench does not report a "net sync" p99.
4. **The readback hides the library in `sync`.** Chrome's `readPixels` round trip costs 1.94 ms at p50 with
   no draw at all. Its spread (sd 0.87 ms) is larger than the whole `paired` p95. So `sync` is a
   pessimistic "nothing excluded" bound. It is not a good measure of the library.
5. **The main thread varies between launches more than the GPU does.** The `cpu` p50 runs from 0.205 to
   0.307 ms across launches. For `chaos` alone it runs from 0.085 to 0.310 ms. The `gpu` p50 stays
   within 0.254–0.273 ms. A probable cause is the core that macOS gives to Chrome's renderer (a
   performance core or an efficiency core). The bench did not measure this. So the mean CI of `cpu` is
   wide (0.247–0.341 ms), and a claim about the CPU needs the launch range, not one launch.
6. **The worst frames are rare and isolated.** The `cpu` max is 8.905 ms (`quick-start`). The next
   highest are 7.205 ms (`log_1`) and 7.150 ms (`launch-night`). No scene's `cpu` p99.9 is above
   1.75 ms. 41 `cpu` frames are over 2 ms. None of them repeats at the same scene and frame (± 5 frames)
   in another launch. So the spikes come from the system, not from a position on the track.

## Not measured

- **The wall time of the whole frame.** The trace sums the busy time of threads that run in parallel. It
  is a CPU cost, not a latency from `scene.draw()` to the photons. The `raf` measure shows that the whole
  pipeline kept 120 Hz.
- **The trace over several launches.** The trace is one launch. Its per-scene differences are noisy (see
  "The whole frame").
- **Other canvas sizes.** The library sets the backing store to the CSS size (no device-pixel-ratio
  factor). The bench used 1280 × 720 only. GPU time grows with the pixel count.
- **Other machines, other browsers, battery power.** One M1 Max, Chrome only, on AC power.
- **A timer-query accuracy check.** The `TIME_ELAPSED` values come from ANGLE's Metal back end. Their
  step is 1 ns, and they agree with the `sync` − `base` cross-check. The bench did not compare them with
  a Metal GPU capture.

## Reproduce

```
bun run --cwd apps/site build                       # once: tracks and atlases under apps/site/build/
bun .claude/research/frame-bench-20261202/bench.mts --launches 5 --frames 3000 --warm 300 --profile --out <name>
bun .claude/research/frame-bench-20261202/bench.mts --trace --frames 1200 --warm 300 --out <name>
bun .claude/research/frame-bench-20261202/analyze.mts <name>
```

The run takes about 60 minutes, and the trace about 4 minutes. Keep the Mac on AC power, and do not use it during the run.
`bench.mts` writes `results/<name>/raw.json` (every frame) and `profile.json`. `--trace` writes
`trace.json` (busy time per frame and thread). `analyze.mts` writes
`summary.json`, `tables.md` and `report.html` (the histograms) into the same folder. Both scripts only
read `apps/site/`. They write nothing outside this folder.

Files: [bench.mts](bench.mts) · [bench.js](bench.js) · [bench.html](bench.html) · [analyze.mts](analyze.mts) ·
[results/run-20261202/](results/run-20261202/)
