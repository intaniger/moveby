# Research — the time of `scene.draw` in Chrome and Safari (scene-wasm-handoff Phase 5)

> **What this is.** The browser measurement of decision 71. It times `scene.draw` for three scenes in
> Chrome with no CPU throttle, Chrome at 4×, and Safari with no throttle. The harness is
> `packages/engine-binding/tests/scene-page/measure.ts`. The page is `scene-page/page.ts`. The raw
> results are not kept in the repository: run the harness again to get them.

## 1. The result

One `scene.draw` of the corpus-size scene (193 objects, 82 labels) takes about **37 µs** in Chrome and
**29 µs** in Safari on this machine. At Chrome's 4× CPU throttle the mean is about **154 µs**. A frame
at 60 Hz has 16 667 µs. The scene at the deepest call chain that `toWasm` accepts (5 175 calls) loads
and draws in Safari with no trap.

The three rows that the test gate asks for. The scene is `corpus`. Each range is over three runs.

| Browser | CPU throttle | Mean (µs) | Median (µs) | p95 (µs) | Clock step (µs) |
|---------|--------------|-----------|-------------|----------|-----------------|
| Chrome 158.0.8127.38 | none | 36.9–39.6 | 35 | 45–50 | 5 |
| Chrome 158.0.8127.38 | 4× | 153.3–156.5 | 35 (not usable, see §3) | 690–695 | 5 |
| Safari 26.6.2 | none | 28.5–30.6 | 20 (1 step, see §3) | 40 | 20 |

## 2. Every scene

| Browser | CPU | Scene | Clock step (µs) | Mean (µs) | Median (µs) | p95 (µs) | Frames ≥ 1 step | Draws / frame | Load (ms) |
|---|---|---|---|---|---|---|---|---|---|
| Chrome | 1× | `guide` | 5 | 5.5–6.1 | 5 | 10 | 69.8–75.6 % | 0.62 | 5.6–6.6 |
| Chrome | 1× | `corpus` | 5 | 36.9–39.6 | 35 | 45–50 | 100 % | 7.07 | 5.3–12.1 |
| Chrome | 1× | `deep` | 5 | 85.9–90.3 | 85 | 95–105 | 100 % | 0.1 | 3.7–3.8 |
| Chrome | 4× | `guide` | 5 | 21.6–23.7 | 5 | 15 | 67.2–68.6 % | 0.62 | 24.6–27.3 |
| Chrome | 4× | `corpus` | 5 | 153.3–156.5 | 35 | 690–695 | 100 % | 7.07 | 17.1–17.4 |
| Chrome | 4× | `deep` | 5 | 355.6–358.1 | 300–360 | 810–840 | 100 % | 0.1 | 7–12.3 |
| Safari | 1× | `guide` | 20 | 4.1–5.1 | 0 | 20 | 19.1–21.6 % | 0.62 | 4.7–5.5 |
| Safari | 1× | `corpus` | 20 | 28.5–30.6 | 20 | 40 | 100 % | 7.07 | 7.4–8.1 |
| Safari | 1× | `deep` | 20 | 111.5–116 | 120 | 120 | 100 % | 0.1 | 5.8–6.5 |

- `guide` is the §6 scene of the guide: one image and one label.
- `corpus` is the generated scene at the resume's counts. It has 24 looks.
- `deep` is the scene at the deepest call chain that `toWasm` accepts. Its value is one chain of 5 175
  calls. It draws one image.
- "Draws / frame" counts each `drawElements` call of the two passes, over the warm-up and the timed
  frames. The bun test `scene-load.test.mts` proves that a corpus frame at position 0 has one draw of
  the scenery program.
- "Load" is `loadTrack`: the module compile, `$init`, the check and the engine construction.

## 3. How to read the numbers

**The clock.** A browser rounds `performance.now()`. The page is cross-origin isolated (the harness
sends `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp`).
The page measures the clock step itself. Chrome steps by 5 µs and Safari by 20 µs. Each result records
`crossOriginIsolated`, and every result here is `true`.

**The mean is the main number.** The page reads the clock once before the first timed frame and once
after the last one. Over 2 000 frames, that error is one step divided by 2 000. The mean includes the
loop and two clock reads per frame.

**A median that is one step or less is below the clock's resolution.** A frame that is shorter than one
step reads 0 or one step. It reads one step in about (its length ÷ the step) of the frames. Safari's
`guide` frames read 0 at the median, and 19–22 % of them read one step: a frame of about 4 µs, which
the mean (4.1–5.1 µs) agrees with. Safari's `corpus` median (20 µs) is one step. Use its mean.

**At Chrome's 4× throttle, the numbers fit a throttle that pauses the thread in bursts.** The corpus
median at 4× is 35 µs, the same as at 1×, but the mean is 4.1 times larger. So most frames ran at full
speed, and some frames absorbed a pause. This file did not read how Chrome throttles. At 4×, read the mean as the cost, and the p95 as the size of a pause.

**What the time includes.** `scene.draw` runs the module's `$fill`, the gather into the staging block,
the engine's commit and emit, and the passes' upload and draw calls. It is CPU time only. The GPU
runs the draws later, outside this time.

## 4. The conditions

- **Machine.** Apple M1 Max, 10 cores, 32 GB, macOS 26.6.2. Tiger's machine.
- **Build.** `bun run --cwd packages/wasm-engine build:stable` (`dist/`, the full flavor, 220 697
  bytes), the ordinary module build. No debug build. The scene modules are the committed fixtures.
- **The code.** The tree of commit `41fabfb` (scene-wasm-handoff Phase 5). That commit holds the
  scenery store fix (§5).
- **The load on the machine was high.** The load average was 8.5–9.3 at the start and 8.0–8.5 at the
  end. Other sessions were running. The numbers are an upper bound for an idle machine.
- **Three runs** for each browser and throttle, one after another. Chrome is a separate instance with a
  temporary profile, driven over the DevTools protocol. Safari is the one Safari, in a new tab.
- **The road.** The page's track is one segment of 222 m. The engine holds the camera at the road's end
  for a position past it. The corpus playhead runs to 1 900 m, so the camera stays at 222 m for most
  frames. The corpus places one object every 10 m and the view is 160 m deep, so about 16 objects are in
  view at each frame. Every frame computes, gathers and checks all 193 object records and 82 label
  records.
- **One earlier run is not a result.** The first run (load average 5.5–7.2) served the page without the
  two headers. Chrome's clock stepped by 100 µs and Safari's by 1 ms, so its medians were 0 µs. Its
  only valid fact is the same as here: Safari did not trap at the deepest chain.

## 5. A defect that this measurement found

Before the fix, a scene's images never drew through the binding. `SceneryLayer::new`
(`packages/wasm-engine/src/layers/scenery.rs`) sized the scenery store from the road-frame objects
only. A scene's track has none, so the store was 0 bytes. The binding builds the scenery pass only when
`max_scenery_draw_bytes()` is not 0, so the pass never existed. The store now counts the placed objects
too. The tests are `the_store_counts_placed_objects` (`tests/placed_test.rs`), "the scene's image draws"
(`scene-draw.test.mts`) and "its images reach the scenery pass" (`scene-load.test.mts`). Every number in
§1 and §2 is from after the fix.

## 6. How to run it again

```
bun run --cwd packages/wasm-engine build:stable
bun run packages/engine-binding/tests/scene-page/measure.ts --chrome --safari --repeat=3
```

The harness writes the raw results to `moveby-scene-draw-results.json` in the system's temporary
directory, and prints one line per scene and run.
