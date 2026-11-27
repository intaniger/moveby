# Task: scene-handoff-spike — measure three ways for `scene.wasm` to give its values to the engine

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Summary

Tiger chose one WebAssembly module per scene, `scene.wasm` (F1 = ③, decision 13). How its numbers reach
the engine each frame is still open, and its cost is not measured
([07-one-frame.md](~/works/interactive-resume/docs/engine-library/07-one-frame.md), "F1 hand-off"). This RFC writes no
product code. It builds a small benchmark with hand-written modules that have the size of
`track.bin`'s scene, measures three hand-off options and the cost of the math imports, and records the
numbers in a dated research file. Tiger then picks F1 for `scene-wasm-handoff`. The cost is a few days of
measurement work that ships nothing.

> **2026-11-28.** Tiger chose F1 before this spike ran: option (2), one batch call, then one copy
> (decision 42). This RFC stays `accepted` as written. Its record now checks the cost of (2) against (1)
> and (3), and measures the math imports. To keep it, narrow it, or drop it is Tiger's call.

---

## Context

**The size of one frame.** `track.bin` has 193 objects and 82 text labels (measured 2026-11-27, see
`lib-baseline-gate`) and 61 sprites (measured 2026-11-28 with a throwaway `decode` test). Each sprite
becomes one asset (decision 30). With the records of `lib-world-objects`:

```
   61 assets  × 2 values  =   122      width, height (decision 30)
  193 objects × 7 values  = 1 351
   82 labels  × 6 values  =   492
  camera      × 2 values  =     2      x, y offsets (decision 25)
  ─────────────────────────────────
  one frame               = 1 967 values (7 868 bytes as f32)
```

**The three options** (07-one-frame.md, "Open"):

```
  (1) one call per property      JS ──call──► scene.wasm  tree_1_x(position, time) × 1 967
                                 JS writes each result into the engine's value view

  (2) one batch call per frame   JS ──call──► scene.wasm  fill(position, time)     × 1
                                 scene.wasm writes 1 967 values into ITS memory
                                 JS copies them into the engine's memory (one TypedArray.set)

  (3) shared memory              scene.wasm imports the engine's WebAssembly.Memory
                                 JS ──call──► scene.wasm  fill(position, time, offset)   × 1
                                 scene.wasm writes straight into the engine's value store (no copy)
```

**The math imports.** ride's `wasm-backend` plan takes `sin`, `cos`, `exp` and `pow` from the host's
`Math` (05-the-language.md, "Cost"). So each `sin` in a scene is a call from WebAssembly into JS. The
Quick Start's tree has `scale = 1 + 0.2 sin(7.854 time)`: one import call per tree per frame.

**Foundations.** §14: a time-per-frame claim needs a named mechanism and a protocol: milliseconds, not
FPS; vsync and CPU throttle stated; the load varied to prove the cost. §6: the per-frame seam's
methodology rules (GC frequency for footprint, a controlled capture for time) apply to this second seam.

---

## Decision

1. **Hand-written modules, not ride's output.** ride cannot export many functions yet
   (`ride-many-exports`). The benchmark writes each option as a small `.wat` file, compiled with
   `wat2wasm`. Each value's body is `a + b · sin(c · time)`, the Quick Start's shape, so that the work per
   value is the same in every option.
2. **Four variants of the math:** imported `Math.sin`; an in-module `sin` (a polynomial); no `sin`
   (a constant body, to measure the hand-off alone); and imported `Math.sin` for 10 % of values only,
   the share of animated properties in `track.bin` (counted in Phase 1).
3. **The protocol.** A page that runs 2 000 frames of each option, timed with `performance.now()` around
   the hand-off only, after 200 warm-up frames. Loads: 1×, 4× and 16× the frame above. Browsers: Chrome
   and Safari on Tiger's machine, with no CPU throttle, and Chrome at 4× throttle. Report the median and
   the 95th percentile in microseconds.
4. **A correctness check first.** For one frame, the three options must give the same 1 967 values, bit
   for bit. A timing of a wrong result is not a result.
5. **The output** is this repository's `.claude/research/scene-handoff-spike-<date>.md`: the protocol, the raw table, and a
   recommendation. The benchmark lives in `.claude/research/scene-handoff-spike/` so that it can run
   again.

---

## Architecture / Design

### What the spike can and cannot say

| It measures | It does not measure |
|---|---|
| the JS↔WebAssembly call cost per option, at three loads | ride's generated code quality (not built yet) |
| the cost of `Math.sin` as an import, against an in-module `sin` | the engine's emit cost (`lib-baseline-gate` covers the outputs, not time) |
| the copy cost of option (2) | GC: none of the options allocates per frame by design |

### Options considered for the spike itself

| Option | Verdict |
|---|---|
| **Hand-written `.wat` (chosen)** | the same work per value in each option; no ride dependency |
| Wait for ride's many-export change and use real output | blocks F1 on ride's board |
| A Node benchmark only | the target is the browser; V8 in Node misses Safari |

---

## Implementation Plan

### Phase 1 — the benchmark

1. Count the animated properties in `track.bin` (a property with `animate`, `oscillate` or `shape`).
   Record the share.
2. Write the three option modules and the four math variants as `.wat`; build them with `wat2wasm`.
3. Write the page and the harness. Add the correctness check.
4. **Test gate (objective):** the correctness check passes for every option and variant, in Chrome and
   Safari.
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — the measurement and the record

1. Run the protocol. Save the raw numbers as JSON beside the benchmark.
2. Write the research file: protocol, table, the mechanism behind each cost (Foundations §14), and a
   recommendation for F1 and for the math imports.
3. **Test gate (objective):** the research file exists with every cell of the table filled, and the raw
   JSON reproduces each table number.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:2`.

---

## Requirements

### Functional

- [ ] Three options, four math variants, three loads, two browsers (plus Chrome throttled).
- [ ] The values are equal across options before any timing.

### Non-functional

- [ ] No change to `packages/`, `apps/` or `~/works/ride`.
- [ ] The benchmark runs again from one command.

---

## Non-goals

- **Choosing F1.** Tiger chose (2) on 2026-11-28 (decision 42).
- **Changing ride's math imports.** If the numbers argue for an in-module `sin`, that is a proposal for
  ride's board.
- **The JS API** (`scene.draw(state)`). `scene-wasm-handoff` builds it.

---

## Open Questions

*None.*

---

## Constraints

- **Measure before choosing** (`feedback_quantify_before_microoptimizing.md`,
  `feedback_measure_build_flags_before_recommending.md`).
- **A frame-time claim names its mechanism and protocol** (Foundations §14;
  `feedback_optimization_rfc_profile_gate.md`).
- **Confirm the path runs before timing it** (`feedback_confirm_profile_exercises_the_path_before_optimizing.md`):
  the correctness check.

---

## Sub-tasks

**ST1 — option (3) in `.wat`.**

```wat
(module
  (import "engine" "memory" (memory 1))            ;; the engine's memory, given by JS at instantiate
  (import "math" "sin" (func $sin (param f32) (result f32)))
  (func (export "fill") (param $position f32) (param $time f32) (param $at i32)
    ;; for each value i: f32.store at $at + 4*i  (a + b * sin(c * time))
  ))
```

---

## References

| Topic | File / URL |
|-------|-----------|
| F1 and its open hand-off | `docs/engine-library/10-decisions.md` 13; `docs/engine-library/07-one-frame.md` |
| The math imports | `docs/engine-library/05-the-language.md` ("Cost"); `~/works/ride/.claude/tasks/wasm-backend.md` (uncommitted in ride) |
| The record sizes | `.claude/tasks/lib-world-objects.md` |
| Measurement rules | `.claude/ENGINE_FOUNDATIONS.md` §6, §14 |
