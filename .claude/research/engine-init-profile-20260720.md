# Research — engine "initialization" CPU profile (what the 7 s before `t=7000ms` actually is)

> **What this is.** An empirical audit of `.claude/resources/Trace-20260720T162711.json.gz` (DevTools
> enhanced trace, 24 MB decompressed, `cpuThrottling: 4`, no source maps, **Spector/GL-spy active**),
> captured while "`packages/wasm-engine` is being initialized." Commissioned to justify a
> `engine-config-wire.md` revision to a **pre-sorted wire format** that would let the engine skip its
> construction sort and thereby **reduce init time**.
>
> **The headline is a refutation of that premise, from the trace's own data.** The profiled "init" is a
> **`apps/studio` live-preview reconstruction triggered by a user editing a form control** — the JS-object
> `Reflect::get` path, which the config-wire RFC explicitly leaves **unchanged** (OQ2 = coexist). The wire
> codec is **not on this timeline at all**, the construction sort is **microseconds**, and the window is
> **~83–89 % idle** (the app sitting loaded, waiting for input). A sorted-wire change cannot move any number
> this profile measures.
>
> **Source / lineage.** Ad-hoc audit (not RFC-triggered). Direct companion to
> `studio-preview-render-hotpath-20260718.md` — same subsystem (studio's React/Radix tree over the WASM
> engine), same conclusion class (the cost is JS-side, the WASM engine is a rounding error), a different
> interaction (that one = a scroll *ride*; this one = a single *edit → reconstruct*).

---

## 0. TL;DR (the actionable headline)

**The task's premise does not hold, three independent ways — each provable from the trace:**

1. **Wrong path.** The profiled app is **`apps/studio`** (Next.js + React + Radix — `page-*.js`,
   `eb37b8be-*.js` = react-dom, `736-*.js` = Radix Themes; `apps/resume` is a static Svelte cover page that
   does not use the engine at all). Studio builds the `EngineConfig` **live as a JS object** and constructs
   via `Engine::new(JsValue)` → `Reflect::get` (`decode.rs:599`). **`config_wire::decode` /
   `from_config_bytes` never runs** here. The RFC's own OQ2 decision keeps this path untouched.

2. **Wrong cost.** The engine's **entire WASM footprint in the 7 s window is ~44 ms inclusive**
   (≈ 11 ms un-throttled) — and it does not even start until **t ≈ 6398 ms**. The construction sort
   (`validate_scenery` → `scenery.objects.sort_by`, `contract.rs:806`; and the lane/field/label/glyph sorts
   in `from_parts`) is a **micro-sliver** of that: for `Road Project (22)`'s **~40 objects** it is on the
   order of **microseconds**, and Rust's adaptive stable `sort_by` is **O(N) on already-sorted input**
   regardless.

3. **Wrong window.** The first 6.4 s is **89 % idle** — the studio **sitting loaded, waiting** — not loading
   assets on a critical path. What ends the idle is a **user edit**, not a cold boot. The 4× CPU throttle
   *reinforces* this: throttling slows CPU but not network/idle, so un-throttled the ratio of idle-to-compute
   only widens.

**Corollary irony (worth stating to Tiger):** the config-wire codec's own P3 re-measure **added +8,123 B
brotli** to the studio wasm, and the sort code is **shared** with the JS path so it cannot be deleted. There
is **no init CPU to reclaim here** — the codec's only lever is *bytes-on-a-fetch*, and **studio does not
fetch a config**. The requested change points the opposite direction from its stated goal.

---

## 1. Method & time base

- Trace: DevTools `TraceEvents`, embedded V8 CPU profile on `CrRendererMain` (1 `Profile` + 487
  `ProfileChunk`, **42,168 samples**, ~0.26 ms/sample). `cpuThrottling: 4`.
- **t0** = CPU-profiler `startTime` = `982583740701 µs`; **init window** = `[t0, t0 + 7000 ms]`.
- Self/inclusive time reconstructed from `nodes` (id→callFrame, `children`) + `samples` + `timeDeltas`.
  Bundle→library map reused verbatim from `studio-preview-render-hotpath-20260718.md`.

## 2. Where the 7 s goes (self-time, init window)

| Bucket | throttled | ≈ real (÷4) | note |
|---|---:|---:|---|
| **(idle)** | **5,802 ms** | 1,451 ms | app loaded, waiting for input |
| (program) — V8/Chrome native | 545 ms | 136 ms | GC, compile, browser work |
| Radix Themes (`736-*.js`) | ~205 ms | 51 ms | studio UI |
| studio app `render` (`page-*.js`) | 55 ms | 14 ms | React render |
| (garbage collector) | 50 ms | 12 ms | |
| `texImage2D` (native) | 28 ms | 7 ms | uploading the refetched textures |
| **all `*.wasm` (inclusive subtree)** | **44 ms** | **11 ms** | the whole engine — see §4 |

`CrRendererMain` `RunTask` busy time in `[0, 6398 ms]` = **705.6 ms → 11.0 % busy, 89.0 % idle.**

## 3. The causal chain — what actually happened

```
 t ≈ 0 … 6250 ms   studio loaded, IDLE (89%) — waiting for the user
 t ≈ 6253 ms       EventDispatch type="input"  ┐ user edits a form control
 t ≈ 6254 ms       EventDispatch type="change" ┘ (change handler @ col 190202)
 t ≈ 6396 ms       EventDispatch type="dismissableLayer.update"  (Radix Select/Popover closing)
 t ≈ 6398 ms       js-to-wasm → RECONSTRUCTION begins  ── new Engine(jsObject): Reflect::get
                     decode → from_parts (validate + SORTS) → set_scenery/set_text → 1st frame
 t ≈ 6398–6440 ms  the ~44 ms WASM burst (construction + first render, blended)
 t ≈ 6453 ms       SpectorWebGLCanvasAvailableEvent  (GL-spy active; WebGL context (re)created)
 t ≈ 6473 ms       fetch engine textures: objects-sprite.webp (385 KB), grass-texture.webp (34 KB),
                     minecraft_atlas.png (2.6 KB)   — the ONLY network in-window, AFTER construction
 t ≈ 6662 ms       textures arrive → texImage2D uploads
```

The `input`→`change`→`dismissableLayer.update` prefix is unambiguous: a **studio authoring edit**, which
re-derives the live `EngineConfig` JS object and rebuilds the engine for the preview. This is the studio
per-edit reconstruction path — the same subsystem the 07-18 hotpath research already found to be
React/Radix-bound.

## 4. The WASM burst, dissected (why "sorted data" can't help)

- All js→wasm entries attribute to `ROOT` (release build, names stripped; no `.wasm` name section / source
  map), so the sort cannot be isolated *by name* in the profile — but it does not need to be. The **whole**
  wasm subtree is 44 ms inclusive; construction (decode + validate + all sorts + zero-copy store sizing) is a
  fraction of that, the rest is wasm-instantiate + the first `render`.
- The construction path (`engine.rs:720 from_parts`) sorts, on **every** build: lane spans (`track.rs:493`),
  segment breakpoints (`track.rs:354/411`), fields (`contract.rs:646`), **scenery objects by `s`**
  (`contract.rs:806`), text glyphs by id + labels by `s` (`contract.rs:1218/1262`).
- The X2 **encoder already sorts** objects before Δ-`s` (`config_wire.rs:229`); the **decoder's** downstream
  `from_parts` re-sorts anyway because `from_parts` is **shared** with the JS-object path (author order).
- **Magnitude bound (per `feedback_bound_all_inputs_in_a_magnitude_claim`):** sort cost is O(N log N) in the
  object/label count N. `Road Project (22)` ≈ **40 objects** (8,734 B ÷ ~224 B/obj). 40·log₂40 ≈ 213 f32
  `total_cmp`s ≈ **sub-microsecond**; even a pathological N=1000 route is ≈ 10⁴ compares ≈ tens of µs, and
  the adaptive stable `sort_by` collapses to **O(N)** on the already-sorted wire input. **This is never a
  measurable init cost.**

## 5. The real levers (if "reduce init time" is genuinely the goal)

The profile says the cost is **not** in the config format. Ranked by where time actually is:

1. **The 6.4 s of pre-edit idle is not "init"** — it is the app waiting for the user. There is nothing to
   optimize there; it is an artifact of *how the trace was captured* (record started, then Tiger edited a
   control 6 s in). A true **cold-boot** profile would start at navigation and measure bundle download +
   parse + wasm-instantiate + first construct — none of which this capture isolates.
2. **The studio reconstruction** (the ~44 ms WASM + React re-render + a **one-time 385 KB texture load** at
   6473 ms, `fromCache=False`) is the honest hotpath here. **Caveat — the trace holds exactly ONE
   construction** (one `input`/`change` at 6253 ms; a lone later `keydown` at 9525 ms triggers no rebuild), so
   this is a *first-load*, **not** a demonstrated per-edit re-fetch — the 385 KB download is normal first-load,
   and a repeated edit would hit the browser HTTP cache (though a recreated WebGL context would still re-upload
   via `texImage2D`). Whether per-edit rebuild re-uploads textures is **unproven by this single-construction
   capture** and would need a multi-edit trace. Either way the sort is dwarfed, and per
   `studio-preview-render-hotpath-20260718.md`, the dominant per-edit term is React/Radix reconciliation, not
   WASM.
3. **For a hypothetical production `apps/resume` cold fetch** (which does not exist yet), the config-wire
   codec's levers are **bytes fetched** (−88 % showcase / ~−25 % geometry-heavy, brotli narrows to −40 %) and
   **eliminating the ~N×fields `Reflect::get` boundary crossings** (the byte cursor has none). The **sort** is
   still not a lever there either.

## 6. Recommendation for `engine-config-wire.md`

Do **not** add a "sorted data → faster init" section: it would be an optimization whose own impact analysis
says it does not help — a self-contradicting deliverable (`feedback_optimization_rfc_profile_gate`,
`feedback_quantify_before_microoptimizing`). A **sorted-wire invariant** is still defensible on
**non-init** grounds — determinism (§11), one fewer redundant pass on the *wire* decode path, decode-code
cleanliness — but scoped honestly as **that**, with a **µs / "not measurable in init"** impact line, **not**
as an init-time win. Which of those (if either) to pursue is Tiger's call — surfaced as a fork, not assumed.
