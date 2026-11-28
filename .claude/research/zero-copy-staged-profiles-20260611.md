# Research — Zero-Copy Vertex Upload, measured across four staged DevTools profiles

> **What this is.** An empirical, reproducible study of the `zero-copy-vertex-upload` RFC measured at its
> four implementation stages, against the two first-tier goals in `CLAUDE.md` Core Principle 1 — **minimal
> time-per-frame** and **minimal memory footprint**. Captures: `.claude/resources/prof.{1..4}.*.json.gz`.
> Parser (reproducible): `.claude/research/zero-copy-staged-profiles-parse.py`.
>
> **Source / lineage.** Extends `zero-copy-profile-gate-capture-20260610.md` (the single-trace Profile-Gate
> adjudication) to a four-stage A/B/C/D series. Foundations **§6** (the WASM↔WebGL buffer contract — the seam).
> Honors `feedback_optimization_rfc_profile_gate` ("perf-justified ≠ build-anyway") and
> `feedback_quantify_before_microoptimizing` (bound the payoff before claiming it).

---

## 0. TL;DR (the actionable headline)

**Layer 2 (the zero-copy `Float32Array::view` over a reused `vbuf`) is a memory-footprint win, not a
measurable time-per-frame win — and that is exactly what the data supports, no more.**

- ✅ **SOLID — footprint.** Layer 2 *categorically* removes the two per-frame allocations (one WASM `Vec`,
  one wasm-bindgen `Float32Array` copy ≈ **up to 2.3 MB/s** at the dense worst case). This is a **code fact**,
  not a measurement — no confound can touch it.
- ✅ **SOLID — GC, terrain-robustly.** That allocation removal shows up as **~5–10× fewer major GCs** and
  **~5× less GC CPU** in the Layer-2 stages. **Layer 1 leaves GC unchanged** — confirming the RFC's thesis
  that Layer 1 is upload-side only and **Layer 2 is the GC fix**.
- ✅ **SOLID — never a stutter.** All four stages hold **~60 fps**, jank (>33 ms gap) **< 0.3 %** (lowest in
  the Layer-2 stages), worst major GC **≈ 3.2 ms native** (sub-budget). The renderer was **never frame-bound**
  in any stage. This **confirms** the prior Bucket-2 gate verdict; it does not overturn it.
- 🚩 **FLAGGED — time-per-frame is CONFOUNDED.** The per-frame CPU numbers trend downward, but these captures
  **cannot** separate that from route terrain (each capture drove a *different, unknown* stretch of track).
  Full-trace and common-window medians **disagree and mutually contradict** — that disagreement *is* the proof
  of the confound. **Do not read the frame-CPU table as a stage effect.** The native magnitude is ~tens of µs
  either way — **below the perceptual floor.**

**Best practice that falls out (the principle):** for the per-frame WASM→GPU seam, **the zero-copy view +
`bufferSubData`-into-a-preallocated-store is the correct architectural *default*** — it wins on footprint and
headroom, with a frame-time delta below the floor on this workload. Adopt it as the seam's default; **do not
sell it as a measured perf fix.**

---

## 1. Method

| Stage | File | Code under test |
|------|------|-----------------|
| **A** baseline | `prof.1.not-impl` | `vertex_buffer() -> Vec<f32>` (fresh `Vec`/frame) → wasm-bindgen copies a **new `Float32Array`**/frame → `gl.bufferData(…)` **re-creates the GPU store**/frame |
| **B** Layer 1 | `prof.2.with-buffer-sub-data` | same Rust (still the per-frame `Vec`+`Float32Array` copy); JS pre-allocates the store **once** + per-frame `gl.bufferSubData` |
| **C** Layer 2 | `prof.3.zero-copy` | `fill_and_view()` → **reused `vbuf`** (no per-frame `Vec`) + **`Float32Array::view`** (no copy); JS `bufferSubData(0, view)` |
| **D** Layer 2 + cap fix | `prof.4.max-float-fixed` | C + track-derived `max_window_floats` capacity (the ×2 headroom dropped) |

- **Deployed path confirmed.** `apps/web/app/page.tsx:19` constructs via `Engine.from_polyline(...)` (the real
  658 km route), *not* `new Engine()`. Both ctors feed the **same** upload methods, so the per-frame-allocation
  property is a property of the **upload method** (`vertex_buffer` vs `fill_and_view`), not the ctor — "what ran
  in the trace" and "what the code does" are tied together.
- **All four captures: `cpuThrottling: 20`, `hostDPR: 2`** — internally consistent, so *relative* comparison is
  valid.
- **Metrics** (renderer main thread): `FireAnimationFrame.tdur` = per-frame main-thread CPU; `MajorGC`/`MinorGC`
  (ph X) = GC pause CPU + heap before/after; `UpdateCounters.jsHeapSizeUsed` = on-heap series; frame intervals
  from `FireAnimationFrame.ts` deltas. Parser validated by cross-count consistency
  (`FireAnimationFrame ≈ DrawFrame ≈ RequestAnimationFrame`, all within 2 events).

### 1.1 Threats to validity — read this BEFORE the numbers

🚩 **T1 — 20× CPU throttle.** Every CPU **duration** is ~20× native (native ≈ trace/20). Wall-clock timestamps
and the vsync budget are **not** scaled. All "ms" below are **trace time** unless tagged native.

🚩 **T2 — terrain confound (the big one).** Per-frame CPU is dominated by the **quad count**, which depends on
where the player is on the track. Each capture started at `position 0` but ran a **different duration** at
**16.67 m/s**, so each covered a **different, unknown** route distance (≈0.97 km for A's 58 s vs ≈7.4 km for D's
442 s). **Proof it isn't controllable here:** in the identical wall-window `[+10 s, +55 s]`, the frame-CPU
*medians* are `2.10 / 1.04 / 0.16 / 1.48 ms` — wildly different terrain in the "same" window ⇒ recording-start
*positions* differ. So **frame-CPU cannot be attributed to a stage.** (GC frequency is *not* hit by this — see §2.2.)

🚩 **T3 — `jsHeapSizeUsed` is blind to the target.** The per-frame `Float32Array` is **external** (V8
`ExternalPointerTable`, off-heap), invisible to `jsHeapSizeUsed`. On-heap size therefore **cannot** show the
optimization; the `net_growth` figures are noisy (first/last-sample sensitive) and are **excluded from every
conclusion.** (This reproduces the prior gate's "criterion-1 mis-specified".)

🚩 **T4 — GL calls are not traced.** Individual `bufferData`/`bufferSubData` calls are absent from the trace, so
**Layer 1's mechanism is inferred** from downstream effects, not directly observed.

🚩 **T5 — small GC samples.** Major-GC counts are tiny (7/18/2/5). Rates carry wide uncertainty; lean on the
*direction + categorical mechanism*, not the third significant figure. Stage A's trace is also shortest (58 s).

🚩 **T6 — external-hook is NOT independent evidence.** `V8.GC_HEAP_EXTERNAL_{PRO,EPI}LOGUE` counts equal
`MajorGC+MinorGC` **exactly** in all four (8/21/5/13) — they fire once per GC pause, tracking GC *count*, not
external allocations. **Not cited as corroboration** (it would be one mechanism counted twice).

---

## 2. Results

### 2.1 Macro — was it ever frame-bound? (No.)

| metric (full trace) | A base | B L1 | C L2 | D L2+fix |
|---|---:|---:|---:|---:|
| trace span (s) | 58.5 | 141.4 | 138.8 | 442.4 |
| frames | 3 491 | 8 473 | 8 206 | 26 388 |
| **fps (mean)** | **59.7** | **60.0** | **59.1** | **59.7** |
| frame interval median (ms) | 16.68 | 16.68 | 16.66 | 16.67 |
| frame interval p99 (ms) | 20.9 | 20.9 | 20.9 | 20.8 |
| **jank: gaps > 33 ms** | **0.26 %** | **0.11 %** | **0.06 %** | **0.05 %** |
| gaps > 100 ms | 0 | 0 | **1** | **1** |

> The two `>100 ms` gaps (2 077 ms, 2 281 ms) are **single idle pauses** (tab blur / capture idle), **not**
> stutters — the median is a locked 16.66 ms and jank is *lowest* in those very stages. Dismissed as artifacts.

**Read:** a steady 60 Hz rAF cadence in all four. Even at 20× throttle the per-frame budget (16.66 ms) is never
the bottleneck. **The optimization is not fixing a dropped-frame problem — none exists.**

### 2.2 GC — the solid, terrain-robust signal

| GC metric | A base | B L1 | C L2 | D L2+fix |
|---|---:|---:|---:|---:|
| **MajorGC / 1 000 frames** | **2.01** | **2.12** | **0.24** | **0.19** |
| MinorGC / 1 000 frames | 0.29 | 0.35 | 0.37 | 0.30 |
| IncrementalMarking / 1k frames | 10.9 | 7.6 | 0.61 | 0.87 |
| worst single major GC (trace ms) | 64.1 | 43.2 | 24.3 | 57.7 |
| **worst single major GC (≈ native ms)** | **3.2** | **2.2** | **1.2** | **2.9** |
| top-level GC pause CPU (ms/s) | 3.45 | 2.56 | 0.47 | 0.40 |
| **top-level GC pause CPU (% of frame CPU)** | **2.7 %** | **2.7 %** | **0.6 %** | **0.5 %** |

```
MajorGC frequency (per 1,000 frames) — lower is better
 A base  ██████████████████████ 2.01
 B  L1   █████████████████████▏ 2.12   ← Layer 1 does NOT touch GC (still copies/frame)
 C  L2   ██▋                    0.24   ← Layer 2 removes the copy → ~9× fewer
 D L2+fx ██                     0.19
```
```
GC CPU as % of per-frame render CPU — lower is better
 A base  ███████████████████████████ 2.7 %
 B  L1   ███████████████████████████ 2.7 %   ← flat: Layer 1 is upload-side only
 C  L2   ██████                       0.6 %   ← ~5× less GC main-thread CPU
 D L2+fx █████                        0.5 %
```

**Why this is terrain-robust where frame-CPU is not (§2.3):** GC frequency is driven by *allocation rate*, and
Layer 2 removes the per-frame allocation **categorically** (zero, on any terrain). Denser terrain would only
*raise* the pre-Layer-2 allocation (bigger arrays) and *widen* the gap — it cannot manufacture the drop. So the
A/B≈2.0 → C/D≈0.2 step is a genuine stage effect, immune to T2.

**The cleanest line in the study:** **B is flat vs A, C collapses vs B.** That is the RFC's central claim,
measured: *Layer 1 = upload realloc only (no GC effect); Layer 2 = the GC fix.*

### 2.3 Frame CPU — 🚩 CONFOUNDED, do not read as a stage effect

> Shown **only** to document the confound. The two views **disagree**, and that disagreement is the evidence
> that terrain — not the stage — drives these numbers (T2). All values trace ms; native ≈ /20.

| per-frame CPU (tdur) | A base | B L1 | C L2 | D L2+fix |
|---|---:|---:|---:|---:|
| full-trace **median** | 2.30 | 1.23 | 0.88 | 0.95 |
| common-window `[+10,+55]` **median** | 2.10 | **1.04** | **0.16** | **1.48** |
| full-trace mean | 2.18 | 1.57 | 1.32 | 1.41 |
| full-trace p95 | 4.67 | 4.52 | 3.91 | 4.25 |

> In the *same* wall-window, C's median (0.16 ms ≈ 1-quad merged-straight frames) and D's (1.48 ms ≈ dense
> curves) differ by **9×** — pure terrain, identical code (C and D share the per-frame path). A direction
> *probably* exists (the seam genuinely does less work/frame), but **these traces cannot size it.** Native
> magnitude is **~0.04–0.11 ms/frame** — tens of µs, **far below** the ~16 ms budget and the perceptual floor.

### 2.4 On-heap memory — 🚩 blind (T3), reported only to show it

`jsHeapSizeUsed` max: A 16.2 / B 5.1 / C 8.1 / D 11.0 MB — **not interpretable**: confounded by trace length and
blind to the external arrays that are the optimization's target. The right lens is GC frequency (§2.2), not heap
size. *This is itself a finding:* the obvious "watch the heap graph flatten" check **would not have worked** —
the win is off-heap.

### 2.5 Derived allocation removed (first-principles; T1–T2-immune)

Per frame, stages A/B allocate: one WASM `Vec<f32>` **and** one wasm-bindgen `Float32Array` (a `.slice()` copy
out of WASM memory). Size = emitted floats × 4 B = quad_count × 30 × 4 B.

```
 dense window (~321 quads):  321 × 30 × 4 B  = 38.5 KB / frame  × 60 fps ≈ 2.31 MB/s   (× 2: Vec + Float32Array)
 sparse straight (1 quad):     1 × 30 × 4 B  =  120  B / frame  → negligible
```

Stage C/D: **0 B/frame** (reused `vbuf` + view). So Layer 2 removes **up to ~2.3 MB/s** of JS-heap-external
churn **plus** the matching WASM `Vec` alloc/free — terrain-scaled, but **categorically zero** after, on any
terrain. This is the footprint headline; §2.2 is its measured GC shadow.

---

## 3. Per-stage narrative

- **A → B (add Layer 1).** GC **unchanged** (2.01→2.12/1k, %-flat) — as predicted, because B still does the
  per-frame `Float32Array` copy; it only stops *re-creating the GPU store*. B's value is the `bufferData`-realloc
  + driver-orphaning removal (T4: not directly traced) and is **risk-free hygiene** (Tiger's `inskru` pattern).
- **B → C (add Layer 2).** The step that matters: per-frame allocation → **0**, major GC **~9× rarer**, GC CPU
  **~5× lower**, frame-tail (p95) lowest of all stages. The mechanism (eliminate the EPT-bound external array)
  is confirmed by its GC shadow, terrain-robustly (§2.2).
- **C → D (capacity fix).** **Not a perf change by design** — it sizes `vbuf`/`max_draw_bytes()` to the track's
  true densest window (correctness: the deployed dense route peaks at 326 quads > the uniform-321 estimate).
  GC stays in the same low band (0.24→0.19/1k). Differences are run-length/terrain noise (T2/T5), **not** a
  regression. **This study does not measure what the fix fixes** — that is a view-safety / store-overflow
  correctness property, covered by the `dense_track_view_is_stable_and_fits_the_store` cargo test
  (326 > 321 ≤ 328), not by these traces.

---

## 4. Synthesis — what is proven vs flagged

| Claim | Verdict | Basis |
|---|---|---|
| Renderer never frame-bound; ~60 fps all stages | ✅ proven | §2.1 (interval median 16.66 ms, jank <0.3 %) |
| Layer 1 has no GC effect (upload-side only) | ✅ proven | §2.2 (A≈B flat) |
| Layer 2 removes per-frame allocation categorically (~≤2.3 MB/s) | ✅ proven (code fact) | §2.5 + `lib.rs` `fill_and_view`/`refill` |
| Layer 2 → ~5–10× fewer major GCs, ~5× less GC CPU | ✅ proven, terrain-robust | §2.2 |
| No user-visible GC stutter ever existed (≤3.2 ms native, sub-budget) | ✅ proven — **confirms Bucket-2 gate** | §2.2 worst-GC row |
| Layer 2 reduces per-frame CPU by a specific amount | 🚩 **NOT proven — confounded** | §2.3 (views disagree; T2) |
| The win shows on the JS heap graph | 🚩 **false** — off-heap | §2.4 (T3) |
| C→D capacity fix changed performance | 🚩 not a perf change; not measured here | §3 |

**One sentence:** *Real, correct, and below the perceptual floor — adopt zero-copy as the seam's default for
footprint and headroom, not as a measured frame-time fix.*

---

## 5. Actionable principles (→ ENGINE_FOUNDATIONS §6, DO_AND_DONTS, RFC guides)

1. **Default the per-frame WASM→GPU seam to zero-copy.** Reuse one WASM `Vec` (sized to the worst-case window),
   hand JS a `Float32Array::view`, upload with `bufferSubData(0, view)` into a store pre-allocated **once** with
   `bufferData(null, max_bytes)`. Justify it on **footprint + headroom** (minimal-memory-footprint), *not* a
   frame-time number. *(This is what landed; it is the right default even though the perf delta is below floor.)*
2. **Layer the seam; the copy is the GC driver, the realloc is not.** `bufferData→bufferSubData` (Layer 1) is
   cheap hygiene with **no GC effect**; eliminating the per-frame `Float32Array` (Layer 2) is what removes GC
   pressure. Don't conflate them when reasoning about cost.
3. **Profile the seam by GC frequency, not heap size.** External (EPT) buffers are invisible to
   `jsHeapSizeUsed`; watch `MajorGC`/1k-frames and external-pressure GC, not the heap sawtooth (T3).
4. **De-throttle and terrain-control before quoting a per-frame number.** A `cpuThrottling:20` capture inflates
   CPU ~20×, and a free-driving capture cannot isolate stage from terrain. To make a *time-per-frame* claim you
   need a fixed camera path (or position-stamped frames), not a free drive. Absent that, claim footprint, flag
   frame-time (this study's posture).
5. **Reconcile, don't overturn, the gate.** This series **confirms** Bucket-2: no native GC stutter, never
   frame-bound. Per `feedback_optimization_rfc_profile_gate` / `feedback_quantify_before_microoptimizing`, a
   render-path micro-opt above the floor must be *measured*; here the measured perf delta is below the floor, so
   the architectural-default argument (not a perf argument) is what carries it.

---

## 6. Reproduce

```sh
cd .claude/resources
for f in prof.1.not-impl prof.2.with-buffer-sub-data prof.3.zero-copy prof.4.max-float-fixed; do
  python3 ../research/zero-copy-staged-profiles-parse.py "$f.json.gz"
done
```

The parser streams each gzip line-by-line (no full-file load), extracts only the measured events, and prints
the per-trace JSON summarized in §2. The common-window (§2.3) and identity checks (T6) are one-off scripts noted
inline in this study's session log. **Caveat baked into every number: `cpuThrottling=20` ⇒ CPU durations ≈ 20×
native; wall-clock/vsync unscaled.**
