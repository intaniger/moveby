# Profile-Gate Capture Analysis — `zero-copy-vertex-upload`

> **The gate decision artifact.** Realizes the RFC's `## Profile Gate` (the pre-registered, falsifiable
> profiler gate). Source trace: `.claude/resources/Trace-20260610T152555.json.gz` (Chrome DevTools
> Performance+Memory, `localhost:3000`, 365 MB decompressed). Analysis 2026-06-10.
>
> **Verdict (one line): the per-frame allocation is REAL but the major-GC stall is NOT — for a desktop
> target, DO NOT build Layer 2 (Layer 1 optional as hygiene). The one input that flips this to "build" is a
> declared low-end-mobile target — Tiger's call (see §5).**

## 0. Method & confidence

- 365 MB trace, one JSON event/line after line 43 — streamed line-by-line (never `json.load`-ed whole).
  Scripts: `/tmp/zc_extract.py`, `/tmp/zc_check.py`.
- Every load-bearing number was **independently re-derived by a separate agent** writing its own extractor
  over the raw trace (workflow `wf_60eba768-e2d`, metric-auditor). Result: **all reproduced, 0 discrepancies,
  `verdict_inputs_sound: true`.**
- The verdict was adversarially stress-tested: a pro-build advocate (self-rated **low** confidence), an
  anti-build skeptic (**high**), and a throttle-intent adjudicator — each pinned to numbers. They **converge**
  on "not perf-justified for desktop"; they diverge only on the device-target fork (§5).

## 1. Capture conditions — the load-bearing caveat

| | |
|---|---|
| `cpuThrottling` | **20× CPU slowdown** (metadata). CPU-bound durations inflate ~20×; **native ≈ trace ÷ 20**. |
| Display / cadence | ~120 Hz; median rAF interval **8.34 ms** (vsync is wall-clock-fixed, **not** throttled). |
| Framebuffer | 3600×2180 device-px @ `hostDPR:2` ⇒ ~1800×1090 CSS-px — a **HiDPI desktop** window, not a phone. |
| Posture | `localhost:3000` dev session; **no** Device Mode (no `deviceMetricsOverride`, no mobile UA, no net throttle). |
| Span | 122.4 s trace-time ≈ **6.1 s native CPU**; 14 144 render callbacks (~115.5/s). |

**Why it matters:** vsync stays 8.34 ms while CPU work runs 20× slow, so a CPU-bound GC pause spans multiple
vsync ticks *in the trace* but collapses below one tick *natively*. Every frame-drop conclusion must be read
through this lens.

## 2. Criterion 1 — per-frame `Float32Array` allocation

**Pre-registered:** a per-frame `Float32Array` **sawtooth ≈ 38.5 KB/frame** on the JS-heap track.

- **Allocation confirmed by construction:** `render()` calls `engine.vertex_buffer()` every frame
  (`webgl.ts:259`); wasm-bindgen copies the `Vec<f32>` into a fresh `Float32Array`. Window = ⌈160/0.5⌉+1 = 321
  strips × 30 floats × 4 B = **38.5 KB**, × ~116 fps = **≈ 4.45 MB/s** of external backing-store churn.
- **The criterion is MIS-SPECIFIED (calibration finding).** Those backing stores live in V8's
  **ExternalPointerTable**, *outside* the JS heap — they never enter `jsHeapSizeUsed`. The on-heap counter
  rises only **45.8 KB/s** (the small wrapper objects), 100× slower than the real alloc rate. So a "heap-counter
  sawtooth of 38.5 KB teeth" **cannot appear by construction**, regardless of cost. The allocation's reality is
  read instead from arithmetic + the GC machinery (`GC_MC_FINISH_SWEEP_ARRAY_BUFFERS` fires at every major GC,
  reclaiming exactly these external stores).

**Result:** the allocation is **present and large** ⇒ the "no sawtooth → SKIP" bucket is **off the table**. But
it surfaces as external churn / GC pressure, not the on-heap signature the criterion named.

## 3. Criterion 2 — a major GC coincident with a multi-frame drop ("hundreds of ms")

**Pre-registered:** ≥1 **major GC** coincides with a multi-frame drop — the EPT stall that "blocks the GPU
thread for **hundreds of ms**."

**Raw signal (looks like a pass):** 24 MajorGC, 235 DroppedFrame, and dropped frames are enriched **25.6×–34.8×**
inside GC windows (robust across pad ∈ {0.5,1,2,4}× median-rAF). 23/24 major GCs sit on a ≥2-frame drop cluster.

**Two independent kills (it is not a pass):**

1. **Literal — nothing reaches "hundreds of ms".** The 24 MajorGC events (all *"finalize incremental marking"*)
   peak at **43.1 ms trace / 2.16 ms native**; total GC = 460 ms trace = **0.4 %** of wall-clock. The *only*
   main-thread blocks that reach hundreds of ms (peak **625 ms** = `V8.StackGuard` / `CpuProfiler::StartProfiling`
   / `EvaluateScript`) are **startup/profiler artifacts dated BEFORE the first render callback** (t+3.20 s) —
   not GC, not steady-state. Largest steady-state block = 55.6 ms trace / **2.78 ms native** (a `RunTask`).
2. **Native-projection — every GC fits inside one frame budget.** Worst GC 2.16 ms + p99 render callback
   0.285 ms = **~2.4 ms** worst-case main-thread frame, vs **8.34 ms** (120 Hz) / 16.7 ms (60 Hz) budget. Median
   render callback **97 µs native** — the renderer runs at **~1 % of budget**, not frame-time-bound.

**The 32× enrichment is a throttle artifact, not a native signal.** Drops-per-GC ≈ `GC_dur_trace / 8.34 ms`
(predicted ~55 vs observed ~47): the CPU-bound pause inflates 20× while vsync stays fixed, so a 2.16 ms-native
GC becomes a 43 ms-trace pause spanning ~5 ticks. Natively `floor(2.16 / 8.34) = 0` consecutive drops — the
coincidence cannot project to desktop hardware.

*(Scope caveat: the criterion names the GPU thread; V8 GC + `DroppedFrame` are main-thread/compositor —
`DroppedFrame` is the user-visible outcome regardless of which thread stalls.)*

## 4. Verdict mapped to the RFC's pre-registered buckets

| Criterion | Pre-registered | Measured | Met? |
|---|---|---|---|
| 1 — per-frame alloc | 38.5 KB/frame heap sawtooth | 4.45 MB/s external churn (alloc real; **heap-counter criterion mis-specified**) | **operationally yes** (alloc exists) |
| 2 — major-GC stall | major GC ↔ multi-frame drop, "hundreds of ms" | max GC 2.16 ms native (43 ms trace); enrichment real but **throttle-manufactured** | **no** (desktop) |

➡ **Bucket 2: "sawtooth present, no [native] major-GC drop → impact collapses to µs-of-memcpy → do NOT build
Layer 2; optionally Layer 1 alone as cheap hygiene."**

**Footprint footnote (corrects the pro-build "minimal memory footprint" framing):** the 4.45 MB/s is allocation
**churn**, promptly reclaimed — steady-state resident is **flat (~4 MB on-heap)**, *not* a growing footprint. So
even the Core-Principle-1 argument is really "GC-pressure/throughput," and the gate shows that pressure is
cheaply absorbed on a desktop CPU.

## 5. The one decision that flips it — device-target fork (Tiger's call)

`cpuThrottling: 20` is ambiguous and **Tiger chose it**:

- **20× = amplification stress-test, desktop-native target** *(more likely — convergent evidence: dev session
  not field telemetry; not in Device Mode; HiDPI desktop framebuffer; round-20 matches the stock "20× slowdown"
  preset, whereas a calibrated mobile proxy is fractional e.g. 14.7×)* → native sub-frame-budget → **Layer-1-only
  or skip; NOT Layer 2.**
- **20× = faithful low-end-mobile proxy, mobile a first-class target** → trace-time *is* user-time → the 25–35×
  GC-coincident stutter is plausibly **real for those users**, and Layer 2 removes the 4.45 MB/s churn driving the
  major GCs → **re-capture on real low-end hardware (native, unthrottled), then build Layer 2 only if the stall
  reproduces there.** *A 20× simulation is not a native mobile signal any more than it was a native desktop one
  — the same rigor that refused the desktop build refuses an unverified mobile build.* (Even on the simulation the
  *literal* "hundreds of ms" fails; the operational reading "GC coincident with a multi-frame drop" holds in
  trace=native time, which is why the real-device re-capture is the deciding measurement.)

The trace alone cannot distinguish the two (metadata records only the integer). **Required input from Tiger:
deployment device-class.** Absent a stated mobile target, default to the desktop reading.

## 6. Recommendation

- **Default (desktop target — the evidenced posture): do NOT build Layer 2.** Take **Layer 1 alone** as cheap,
  near-zero-risk hygiene (closes the `webgl.ts:262` TODO, removes the per-frame `bufferData` realloc, faithful
  port of Tiger's `inskru` pattern) — or **skip entirely** if even that µs-hygiene is judged below the
  perceptual/maintenance floor on today's `main`. This resolves the RFC's **OQ-2** toward *Layer-1-only*.
- **If Tiger declares low-end mobile a first-class target:** **re-capture on real low-end hardware (native, no
  throttle)** and build Layer 2 only if the major-GC stall reproduces there — not on the strength of the 20×
  simulation (same rigor as the desktop refusal).
- **Separate axes, kept distinct:** this gate adjudicates the **perf** case only. It does **not** retire the
  RFC's **architectural-foundation** rationale (the zero-copy seam the VRAM chain inherits) — if/when the VRAM
  chain is built, Layer 2's seam may be justified there on architecture, independent of this perf verdict.

## 7. Calibration findings (for the next profile gate)

1. **External-memory costs are invisible to `jsHeapSizeUsed`.** A criterion that looks for a JS-heap sawtooth of
   typed-array allocations is **un-measurable by construction** (EPT/off-heap). Future gates: read the alloc from
   arithmetic + `GC_MC_FINISH_SWEEP_ARRAY_BUFFERS` cadence, or capture an allocation-sampling profile, not the
   heap counter.
2. **State the CPU-throttle factor in the gate's pass criteria.** A throttled capture *manufactures*
   frame-drop/GC-coincidence signals (CPU work inflates, vsync doesn't). Either pre-register "capture at native
   speed" or pre-register the de-throttle division — otherwise a 20× capture reads as a build signal it isn't.
3. **`DroppedFrame` count + GC-window enrichment is a strong, robust diagnostic** — but pair it with absolute
   native-equivalent pause durations before concluding "user-visible," or a throttle artifact reads as a stall.
