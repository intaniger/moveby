# Task: Zero-Copy Vertex Upload — kill the per-frame WASM→JS marshalling + GPU realloc

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

> **Foundations:** builds on **§6** (the WASM↔WebGL buffer contract — the seam) and, tangentially, **§8**
> (no index path is added). **Source:** `.claude/research/buffersubdata-memory-footprint-20260609.md`
> (primary-sourced: MDN, Khronos, the V8/WebGL case study, the wasm-bindgen guide). Split out of
> `batched-track-streaming.md` (where it was briefly folded in 2026-06-09) because the marshalling/GC cost
> is a **current-`main`** concern *independent* of VRAM capping — see that RFC's *Why bufferSubData* §5.

## Status — latest (2026-06-11)

> **Scheduling state is the board's** (`.claude/tasks/_index.md`), not here.

**`in-review`.** Both layers are **built, committed (`fe81149` + `4950d58`), and measured.** The RFC was
re-opened by executive order to run the formal code-review (track-C) the executive approval had compressed.

**What shipped**
- **Layer 1 (GPU):** store allocated **once** (`bufferData(null, max_draw_bytes())`), per-frame
  `bufferSubData(0, view)` — no per-frame realloc (`webgl.ts`).
- **Layer 2 (JS heap):** reused `#[wasm_bindgen(skip)] pub vbuf` + a private `max_floats`; the shared
  `emit_into(&self, buf)` body (`vertex_buffer()` is now a thin wrapper); `refill()` via `std::mem::take`
  (sidesteps the E0502); production `fill_and_view() -> js_sys::Float32Array` (`lib.rs`).
- **Tests:** `zero_copy_seam` (byte-identical `vbuf` ↔ `vertex_buffer()` + the dense-window stability guard) +
  the `webgl-buffer-upload` GL-spy. **Gates:** `cargo test` 46 · `bun test` 10/10 · clippy clean.

**Two divergences from the Decision/Plan below** *(the plan predates the build — read it with these in mind)*
1. **View mechanism.** Plan = `vbuf_ptr()` + a JS-side `new Float32Array(memory.buffer, ptr, …)` +
   a `memory.buffer`-identity guard. **Shipped = `fill_and_view()` returning `Float32Array::view(&self.vbuf)`
   from Rust** — the wasm-pack *bundler* target doesn't export `wasm.memory`, so JS can't build the view. ⇒
   **no `caller`/`page.tsx` touch** (C7 gains no `caller` edge); view safety rests on **correct sizing** (never
   reallocates ⇒ pointer stable) + **ordering** (view taken after `refill`, consumed on the next line), not a
   runtime identity check.
2. **Capacity.** Plan = the uniform `321 quads`. **Shipped = a track-derived `max_window_floats(samples)`**
   (densest-window two-pointer + 2-quad margin = 328 here) — the uniform 321 **under-sizes** dense
   `from_polyline` tracks (one Arc per GPS edge ⇒ tighter than the 0.5 m grid; the deployed route peaks at
   **326** quads). It sizes both `vbuf` and `max_draw_bytes()`. **Tiger's ×2 store headroom is dropped.**

**Measured outcome** (`.claude/research/zero-copy-staged-profiles-20260611.md`): a **memory-footprint** win —
**~5–10× fewer major GCs** (Layer 1 leaves GC unchanged); the **time-per-frame delta is below the perceptual
floor** and terrain-confounded. **Confirms** the Profile-Gate Bucket-2 verdict ⇒ adopt zero-copy as the seam's
architectural **default** on the footprint argument, not as a perf fix.

**In review now (Tier-3).** The `unsafe` per-frame view + the `emit_into` hoist make this **Tier-3** ⇒ a
Tiger-review waiver (`t_skip`) is **illegal**; after track-C files, the machine **holds at `(C,¬T)`** for
Tiger's mandatory track-T. The `emit_into` body overlaps hills/depth-test — its `projection` reconcile is
deferred to the depth-test/hills settle (board **W2**).

**Timeline.** Profile-Gate captured → **Bucket 2** (don't build Layer 2, desktop) → **approved Layer-1 only**
→ exec **"build Layer 2 without the gate"** (both layers built) → **track-derived capacity fix** (adversarial
pass `wlmgmu9t7` caught the dense under-size) → **4-stage profiling** → **re-opened `in-review`** for track-C.

---

## Summary

> Today's per-frame render path pays **three** allocations every frame, and the costliest is invisible in
> VRAM — it is on the JS heap, at the language seam.

`render()` calls `engine.vertex_buffer()` then `gl.bufferData(…, DYNAMIC_DRAW)` **every frame**
(`webgl.ts:259,263`). That is (1) a fresh `Vec::with_capacity(...)` on the WASM side (`lib.rs:148`), (2) a
fresh `Float32Array` **copied** out of WASM memory by wasm-bindgen at the boundary (the `webgl.ts:256`
comment admits it), and (3) a new GPU data store re-created by `bufferData`. This RFC removes all three on
the **current Arch-B path** (no `static-track-buffer`/`batched`/`project-in-shader` prerequisite — it ships
on `main`):

- **Layer 1 (GPU):** pre-allocate the store **once**, then `bufferSubData` a **sized sub-range** each frame
  — no per-frame `bufferData` realloc. *(This is exactly Tiger's `inskru` `gl.js` pattern — the
  `webgl.ts:262` TODO.)*
- **Layer 2 (JS heap):** make the WASM vertex buffer a **stable, reused field** and hand JS a **zero-copy
  `Float32Array::view`** over WASM memory — no per-frame typed-array copy, no per-frame `Vec` realloc.

**Tradeoff accepted (name it, Principle 1):** Layer 2 trades a small *view-validity invariant* (the view
breaks if WASM memory grows, defended by a `memory.buffer` identity check) for **zero steady-state
allocation**. **Regression contract:** the bytes `drawArrays` consumes are **byte-for-byte identical** to
today's — this is a memory/allocation optimization, **not** a visual or geometry change.

---

## Expected Impact

> What this RFC rewrites once it lands. Named seams + invariants; the byte figures are derived from
> constants (re-derive at pickup — `feedback_renumber_grep_all_refs`), not fixed facts.

- **Surfaces written** (= board *Writes*): `vram-buffer`, `projection` (+ a *possible* minor `caller` touch — see below).
- **Transformation per surface**
  - `vram-buffer` (`webgl.ts` render path): constructor pre-allocates
    `bufferData(ARRAY_BUFFER, MAX_DRAW_BYTES, DYNAMIC_DRAW)` with **null data**; `render()` does
    `bufferSubData(0, view.subarray(0, len))` — **no `bufferData` after init**, and the JS-side
    `Float32Array` is a **persistent view**, not a per-frame allocation.
  - `projection` (`lib.rs`): hoist the `vertex_buffer()` emit body (`lib.rs:150-288`) into a shared
    `emit_into(&self, buf: &mut Vec<f32>)`; add `fill_vertex_buffer(&mut self) -> usize` (refill the reused
    `vbuf` field via `mem::take`, return float count — see the Decision note on the `self.emit_into(&mut
    self.vbuf)` borrow conflict) and `vbuf_ptr(&self) -> usize`. **`vertex_buffer(&self) -> Vec<f32>` stays**
    as the pure, deterministic, `cargo test`-able seam (Principle 1 / §1), now a thin wrapper over
    `emit_into` — so the `sample()`-based geometry guards (`elevation_test.rs`/`depth_test.rs`, post-FACT-A/B)
    and the `vertex_buffer()` count / empty-mid-track guards (`lib_test.rs:19,35,50`) are untouched.
    The `#[wasm_bindgen]` boundary moves **with `projection`** (the legend maps `vertex_buffer` to that
    sector): the production export changes from one `Vec<f32>` return to a `fill_vertex_buffer()` (`&mut`,
    `usize`) + `vbuf_ptr()` (`usize`) pair.
  - **Possible minor `caller` touch (confirm at impl, *not* claimed):** Layer 2's view needs the
    `wasm.memory` handle in `render()`; if it must be plumbed from the construction site
    (`client.ts`/`page.tsx`), that is a small `caller` write — noted so it is not a phantom **C7** edge.
    `roadside-field`/`roadside-objects`/`text-rendering` also write `caller`.
- **Behavior held invariant** — the regression contract: `drawArrays` consumes a **byte-identical** float
  range (`emit_into` is the single source for both paths ⇒ identical by construction); same `le/5` vertex
  count; same pixels; `w=1`, stride, the merge, and the cull all unchanged.
- **Stride coupling (a derive, not a hardcode):** `MAX_DRAW_FLOATS =
  (⌈VIEW_DISTANCE/SEGMENT_LENGTH⌉ + 1) × VERTS_PER_SEGMENT × FLOATS_PER_VERTEX`, so `hills`' 5→7 stride
  (board **C3**) updates the store size automatically.

## Profile Gate

> **A PROFILER gate — measure the cost *removed on today's code*, with a pre-registered, falsifiable
> criterion** (`feedback_optimization_rfc_profile_gate`). Perf-justified ≠ build-anyway: this gate can
> say *don't build*.

> **Outcome (2026-06-11):** the Bucket-2 *don't-build* verdict was **overridden by executive order** (Layer 2
> built anyway), then the build was **measured** (4-stage capture → a footprint win, below-floor perf — see
> **Status** above + `.claude/research/zero-copy-staged-profiles-20260611.md`). The verdict below stands as the
> accurate desktop-target **measurement record**, and the staged measurement **confirms** it.

> **✅ GATE CAPTURED & ADJUDICATED — 2026-06-10. Verdict: BUCKET 2 → do NOT build Layer 2 (for a desktop
> target); Layer 1 optional as hygiene.** Trace `.claude/resources/Trace-20260610T152555.json.gz`; full
> analysis `.claude/research/zero-copy-profile-gate-capture-20260610.md` (numbers independently re-derived,
> 0 discrepancies; adversarially stress-tested, workflow `wf_60eba768-e2d`).
> - **Criterion 1 (alloc):** REAL — ≈ **4.45 MB/s** external `Float32Array` churn (38.5 KB × ~116 fps). But
>   the criterion is **mis-specified**: the stores are off-heap (EPT), invisible to `jsHeapSizeUsed` (on-heap
>   rise only 45.8 KB/s), so the "heap sawtooth" it predicts can't appear. Alloc exists ⇒ **not** the SKIP bucket.
> - **Criterion 2 (major-GC stall): FAILS.** Capture was at **`cpuThrottling: 20`**. 24 major GCs peak at
>   **2.16 ms native** (43 ms trace) — nothing near the "hundreds of ms" the criterion names (the only such
>   blocks are startup/profiler artifacts, pre-render). The 25–35× drop↔GC enrichment is **real but
>   throttle-manufactured** (vsync fixed at 8.34 ms while CPU work inflates 20×); native GC pauses are
>   sub-frame-budget, renderer at ~1 % of budget.
> - **The fork that could flip to BUILD (see Open Questions):** if Tiger declares **low-end mobile** a
>   first-class target, the throttled stutter is real for those users and Layer 2 is warranted. Evidence leans
>   **desktop-intent** (dev session, not Device Mode, HiDPI desktop framebuffer, round-20 = stock amplification
>   preset) — but it's his call.
> - **Scope:** this verdict kills the **perf** justification only; the RFC's **architectural-foundation**
>   rationale (the seam the VRAM chain inherits) is untouched.

- **Capture (current `main`, no prerequisite build needed):** DevTools **Performance + Memory** timeline,
  driving continuously for ≥ 30 s (the `from_polyline` path runs `velocity = 50 m/s`, so the render loop is
  steady-state).
- **Pre-registered pass criterion (the cost being removed):**
  1. the JS-heap allocation track shows a **per-frame `Float32Array` sawtooth** (≈ `MAX_DRAW_BYTES` ≈
     **38.5 KB/frame** at stride 5 — `⌈160/0.5⌉+1 = 321` strips × 30 floats × 4 B; re-derived 2026-06-10
     from `VIEW_DISTANCE = 160`), **AND**
  2. at least one **major GC** in the window **coincides with a multi-frame drop** (the V8 `ExternalPointerTable`
     stall — the typed arrays escape minor GC and accumulate until a major GC blocks the GPU thread for
     hundreds of ms).
- **Verdict:**
  - **Both hold** → the per-frame marshalling is a **real, user-visible** cost (a periodic stutter). Build
    Layer 2 (the GC fix) — and Layer 1 with it.
  - **Sawtooth present, no major-GC drop** (current V8 reclaims it cheaply) → impact **collapses to
    µs-of-memcpy**, a wash with the already-deferred SIMD / projection-arithmetic work
    (`render-hotpath-simd`) → **do not build Layer 2.** Optionally take Layer 1 alone as cheap hygiene
    (it is a faithful port of the `inskru` pattern and removes the `bufferData` realloc with near-zero risk).
- **Perceptual-floor note (why this gate matters):** this is the **only** render-path optimization plausibly
  *above* the perceptual floor — the renderer is not frame-time-bound (one batch, pass-through shader,
  µs-magnitude arithmetic per `render-hotpath-simd`), so every other perf RFC shaves invisible microseconds.
  The GC hitch is the one defect a user could *see* — which is **exactly why it must be measured, not
  assumed**: an unconfirmed hitch is just another invisible µs win.

---

## Context

The current per-frame path (`webgl.ts` `render()`):

```js
const vertices = engine.vertex_buffer();          // ← (a) WASM Vec::with_capacity  +  (b) wasm-bindgen Float32Array COPY
const le = vertices.length;
gl.bindBuffer(gl.ARRAY_BUFFER, this.vertexBuffer);
// TODO: use inskru-thai-educandle buffer instead of doing this every time   (webgl.ts:262 — this RFC)
gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.DYNAMIC_DRAW);   // ← (c) GPU data-store realloc, every frame
gl.drawArrays(gl.TRIANGLES, 0, le / 5);
```

`lib.rs`: `pub fn vertex_buffer(&self) -> Vec<f32>` does `let mut buf = Vec::with_capacity(max_quads * …)`
(`lib.rs:145,148`) and returns it. Returning a `Vec` is **not** zero-copy — wasm-bindgen reads `(ptr, len)`
from WASM linear memory and `.slice()`s a **new `Float32Array` onto the JS heap** (the `webgl.ts:256`
comment: "returns a Float32Array copied out of WASM memory"). The documented zero-copy alternative is
`js_sys::Float32Array::view` (a raw view into WASM memory), invalidated by any WASM allocation/grow — so the
view must be rebuilt if memory moves.

```
            CURRENT (per frame)                          PROPOSED (per frame, steady state)
  ┌───────────────────────────────────┐      ┌──────────────────────────────────────────────┐
  │ Rust: Vec::with_capacity(...)      │      │ Rust: self.vbuf.clear(); emit_into(&mut vbuf) │  no WASM alloc
  │ wasm-bindgen: NEW Float32Array ────┼────► │ JS: persistent Float32Array VIEW over wasm    │  no JS-heap alloc
  │ JS-heap copy (~38.5 KB) → EPT → GC   │      │     memory (rebuilt only if memory grew/moved) │
  │ gl.bufferData(NEW store)  ─────────┼────► │ gl.bufferSubData(0, view.subarray(0, len))    │  no GPU realloc
  └───────────────────────────────────┘      └──────────────────────────────────────────────┘
       2 allocs/frame + GPU realloc                    0 steady-state allocs
```

`MAX_DRAW_FLOATS` for the *current* (non-batched) window is the all-arc upper bound
`(⌈VIEW_DISTANCE/SEGMENT_LENGTH⌉ + 1) × VERTS_PER_SEGMENT × FLOATS_PER_VERTEX = 321 × 6 × 5 = 9 630` floats
(`38 520 B ≈ 38.5 KB`) — derived from `consts.rs` (`VIEW_DISTANCE = 160`) + `lib.rs:39,42`, **not** the 1 MiB whole-track cap (that
is `static-track-buffer`/`batched`). This is the per-frame window, the scale of the cost on `main` today.

---

## Decision

> **Note — this is the *original* design.** The shipped code diverged on **two points** (the `fill_and_view`
> view mechanism and the track-derived capacity — see **Status**). The `vbuf_ptr()` + `memory.buffer`-identity
> guard and the uniform `MAX_DRAW_FLOATS` shown below are **not** what shipped.

Apply **both** layers to the current per-frame path. The geometry/emit logic is untouched — only *how the
bytes leave Rust and reach the GPU store* changes.

```rust
// Engine field — allocated ONCE (capacity = MAX_DRAW_FLOATS), only clear()ed thereafter:
vbuf: Vec<f32>,

// Shared emit body — the single source of truth (DRY, §20). Both entries below call it. This is the
// CURRENT `vertex_buffer()` body verbatim from the alloc onward (lib.rs:150-288, post hills + depth-test):
// build cam once, compute `dash_anchor` from `player.surface_length`, walk quads near→far (qi 0→interior),
// project the 6 points under the all-or-nothing cull, and run the inner `emit` closure that pushes the
// stride-5 record `[ndc_x, ndc_y, (s − dash_anchor)·scale, ndc_x − center_x, scale]` per corner — `s` is
// the per-corner SURFACE length (Scope A). It reads `&self` only (samples, position); `buf` is the lone sink.
fn emit_into(&self, buf: &mut Vec<f32>) { /* the lib.rs:150-288 body, pushing into the passed `buf` */ }

// Pure, deterministic, cargo-testable seam (Principle 1 / §1) — UNCHANGED signature, now a thin wrapper:
pub fn vertex_buffer(&self) -> Vec<f32> {
    let mut buf = Vec::with_capacity(/* max_quads * VERTS_PER_SEGMENT * FLOATS_PER_VERTEX */);
    self.emit_into(&mut buf);
    buf
}

// Production zero-copy path: refill the reused buffer, return the float count. No realloc in steady state.
// NOTE (borrow checker, found at this refresh): `self.emit_into(&mut self.vbuf)` does NOT compile —
// E0502, it borrows `*self` shared (the `&self` receiver) while borrowing `self.vbuf` mutably (the arg).
// `mem::take` resolves it: move the buffer OUT (leaving an empty placeholder — no alloc), emit into the
// owned `buf` (which keeps its MAX_DRAW_FLOATS capacity), then move it back. Steady-state allocation = 0.
pub fn fill_vertex_buffer(&mut self) -> usize {
    let mut buf = std::mem::take(&mut self.vbuf); // owns the capacity; self.vbuf is now an empty Vec
    buf.clear();
    self.emit_into(&mut buf);                     // `&self` + `&mut buf` — disjoint, compiles
    let len = buf.len();
    self.vbuf = buf;                              // move back; capacity preserved ⇒ ptr stable next frame
    len
}
// `usize` is the clean wasm-bindgen boundary type (a raw `*const f32` return is not). Stable while capacity is untouched.
pub fn vbuf_ptr(&self) -> usize { self.vbuf.as_ptr() as usize }
```

```js
// constructor — allocate the store once, no data:
gl.bufferData(gl.ARRAY_BUFFER, MAX_DRAW_BYTES, gl.DYNAMIC_DRAW);

// render — zero steady-state allocation:
const len = engine.fill_vertex_buffer();   // 1. fill FIRST — the only call that can grow WASM memory
const ptr = engine.vbuf_ptr();             // 2. THEN read ptr — valid against the current memory.buffer
if (wasm.memory.buffer !== memBuf || ptr !== viewPtr) {     // grew or moved → rebuild the view
  memBuf = wasm.memory.buffer; viewPtr = ptr;
  view = new Float32Array(memBuf, ptr, MAX_DRAW_FLOATS);
}
gl.bufferSubData(gl.ARRAY_BUFFER, 0, view.subarray(0, len));   // exactly the filled floats, not the whole store
gl.drawArrays(gl.TRIANGLES, 0, len / 5);
```

---

## Architecture / Design

### Layer 1 — GPU realloc (the safe half; Tiger's own pattern)

`bufferData` "initializes and creates the buffer object's data store" — calling it per frame re-creates the
store and can leave **two** copies resident while the GPU still reads the old one (orphaning). Pre-allocate
once with `bufferData(null)`, then `bufferSubData` **in place**. Upload a **sized sub-range**
(`view.subarray(0, len)`), not the whole store: Chrome may re-route a *whole-buffer* `bufferSubData` back
through `bufferData` per platform, defeating the point. This is precisely the `inskru` `gl.js` shape
(`bufferData`-once at setup + per-frame `bufferSubData`) — adopting it closes the `webgl.ts:262` TODO.

### Layer 2 — the JS-heap copy (the higher-leverage half; the GC fix)

The per-frame `Float32Array` is the real cost: it lands in V8's `ExternalPointerTable`, which **does not
participate in minor GC**, so the arrays accumulate until a **major GC** — which blocks the GPU thread for
hundreds of ms (the measured case study; ~38.5 KB/frame ≈ **2.3 MB/s** of garbage at 60 fps). Eliminate it by
reusing `self.vbuf` (only `clear()`ed, never grown ⇒ no WASM allocation in steady state ⇒ WASM memory never
moves ⇒ the view stays valid) and handing JS a `Float32Array::view`.

> **Ordering footgun (the one real hazard):** `fill_vertex_buffer()` is the only call that can grow WASM
> memory, so call it **before** reading `vbuf_ptr()` / using the view, and never hold the view across a call
> that could allocate. The `wasm.memory.buffer` identity check makes this robust even if some other path
> grows memory. *(`update()` does not allocate; in steady state nothing grows.)*

### Why `vertex_buffer()` stays (the test seam — BLOCKING)

The geometry guards sample through `sample()` + `Camera::project` (`tests/elevation_test.rs`, which
replaced FACT A when depth-test P2 deleted it; `tests/depth_test.rs`), while the float-count + quad-count +
empty-mid-track guards call `vertex_buffer()` **directly** (`tests/lib_test.rs:19,35,50`) — all pure
`&self` entries (Principle 1 / §1). Changing its signature to `&mut` +
`usize` would dissolve that seam. So `emit_into` is hoisted as the shared body, `vertex_buffer()` keeps its
`&self -> Vec<f32>` shape for tests, and the production path (`fill_vertex_buffer`) reuses the same body —
the **byte-identical** contract then holds *by construction*, not by a second assertion.

### Composition with the deferred VRAM chain (this is the foundation, not a competitor)

This RFC establishes the zero-copy seam on `main`. When the VRAM chain lands it **inherits** the seam rather
than re-introducing the copy: `static-track-buffer`/`batched` upload via the established view +
`bufferSubData`, and `project-in-shader` is orthogonal (it changes *what* `emit_into` writes — world-space
vs NDC — not *how the bytes cross*). Splitting this out is what let `batched-track-streaming.md` shed the
marshalling discussion entirely.

---

## Implementation Plan

Prerequisite: **none** (ships on current `main`). Gated only by the **Profile Gate** above — capture first;
if the major-GC drop does not reproduce, build Layer 1 only (or nothing). Phases are independently testable
(`feedback_build_order_real_curve`).

### Phase 1 — Layer 1: pre-allocated store + sized `bufferSubData`

1. Constructor: `bufferData(ARRAY_BUFFER, MAX_DRAW_BYTES, DYNAMIC_DRAW)` with null data; `MAX_DRAW_BYTES`
   derived from constants (or exposed from WASM to avoid JS/Rust drift).
2. `render()`: replace per-frame `bufferData(vertices)` with `bufferSubData(0, vertices.subarray(0, len))`
   (still using today's `vertex_buffer()` return for this phase — Layer 1 is upload-side only).
3. **Test gate (objective):** assert **no `bufferData` call after init** (spy/count in a harness frame); the
   drawn float range is **byte-identical** to the pre-change `bufferData` path (golden compare of the
   uploaded subrange); existing `cargo test` suite stays green.
4. **Comprehension gate (subjective):** one unpredictable ≤3-line question (e.g. *why upload
   `subarray(0, len)` and not the whole store?*).

### Phase 2 — Layer 2: reused `vbuf` + zero-copy `Float32Array::view`

1. Rust: add `vbuf` field (capacity = `MAX_DRAW_FLOATS`, allocated in `new()`/`from_polyline`); hoist
   `emit_into`; add `fill_vertex_buffer(&mut self) -> usize` (**use `std::mem::take` inside — the direct
   `self.emit_into(&mut self.vbuf)` is E0502; see the Decision block**) and `vbuf_ptr(&self) -> usize`; keep
   `vertex_buffer()` as the wrapper.
2. JS: build the persistent `Float32Array` view with the `memory.buffer`-identity rebuild guard; switch
   `render()` to `fill_vertex_buffer()` → `vbuf_ptr()` → `bufferSubData(0, view.subarray(0, len))`, in that
   order.
3. **Test gate (objective):** (a) `cargo test` — a unit test asserts `vertex_buffer()` output equals the
   floats read back from `vbuf` after `fill_vertex_buffer()` (the byte-identical contract); (b) DevTools
   Memory timeline over ≥ 30 s of driving shows a **flat** JS heap (no per-frame `Float32Array` sawtooth)
   and **no major-GC frame drops** — the mirror of the Profile-Gate capture.
4. **Comprehension gate (subjective):** one unpredictable ≤3-line question (e.g. *what invalidates the view,
   and which line catches it?*).

---

## Requirements

### Functional

- [ ] `drawArrays` consumes a **byte-identical** float range vs the pre-change path (same pixels, same
      `len/5` count).
- [ ] **No `bufferData` after init** — per-frame upload is `bufferSubData` of a sized sub-range only.
- [ ] No per-frame `Float32Array` allocation and no per-frame WASM `Vec` realloc in steady state.
- [ ] The view-validity invariant holds: if WASM memory grows/moves, the identity check rebuilds the view
      before use (no stale-view read).
- [ ] `vertex_buffer(&self) -> Vec<f32>` remains a working pure entry for `cargo test`.

### Non-functional

- [ ] DevTools Memory timeline: **flat** JS heap, **no** major-GC frame drops over ≥ 30 s driving.
- [ ] No new JS/npm or Rust runtime libraries (`feedback_architecture_performance_goal`).
- [ ] `w=1`, the stride, the merge, and the behind-camera cull are unchanged.
- [ ] `MAX_DRAW_FLOATS`/`MAX_DRAW_BYTES` are **derived** from `VERTS_PER_SEGMENT × FLOATS_PER_VERTEX`, so
      `hills`' 5→7 stride tracks automatically (board **C3**).

---

## Non-goals

- **Pinning the whole track in VRAM** — that is `static-track-buffer` (Arch C). This RFC only changes how the
  *per-frame window* crosses the seam; it does not change the draw window or its `DYNAMIC_DRAW` cadence.
- **Moving projection to GLSL** — that is `project-in-shader`. `emit_into` keeps producing today's NDC layout.
- **Index buffers / `drawElements` / stride changes / the merge** — out of scope; the layout is untouched.
- **Subsuming the VRAM chain** — this is the *foundation* it composes onto, not a replacement for it.

---

## Open Questions

- **Schedule / priority — RESOLVED (Tiger, 2026-06-10): HIGHEST**, takes off **as soon as the remaining OQs
  are resolved**. It leads the perf track (the zero-copy seam the VRAM chain inherits). *Two gates remain
  independent of priority and do **not** auto-clear by ranking it highest:* (1) it writes `projection` +
  `vram-buffer`, both **locked by `depth-test` + `hills`** (in-review) — so takeoff needs those to **land**
  first **or** an explicit **W1-style executive waiver**; (2) it stays **Profile-Gate-first** — the capture
  can still say *Layer-1-only* or *skip*. "Highest" sets the queue position; the gate sets whether/how much
  to build.
- **Layer 1 alone vs both — RESOLVED: both built** (executive order, 2026-06-11). The Bucket-2 gate had said
  Layer-1-only for a desktop target; Layer 2's perf rationale was **waived, not met** — it ships on the
  footprint argument (see **Status** / the staged-profiles research).
- **Device-target — RESOLVED: desktop assumed; Layer 2 shipped without a mobile re-capture.** The only fork
  that would re-justify Layer 2 on *perf* is a first-class **low-end-mobile** target, which would need a
  real-device, unthrottled re-capture (the gate ran at `cpuThrottling: 20`). Not pursued.
- **`MAX_DRAW_BYTES`: JS constant vs WASM-exposed — RESOLVED: WASM-exposed.** Shipped as
  `engine.max_draw_bytes()` (no JS/Rust drift). (Same pattern `batched` can reuse for `vram_budget_bytes()`.)

---

## Constraints

- **Byte-identical output** is the regression contract — never "looks the same," *is* the same bytes
  (`feedback_verify_review_finding_before_fixing`: prove it numerically, not by screenshot).
- **`Float32Array::view` is invalidated by any WASM allocation/grow** — the `memory.buffer` identity check is
  mandatory, and `fill_vertex_buffer()` must run before the pointer is read.
- **Fail-loud is preserved** — `from_polyline -> Result` still throws on an empty/truncated track
  (`lib.rs:92`); the zero-copy path must not turn a decode failure into a silent empty view (Principle 3 /
  §7).
- **No new libraries** (`feedback_architecture_performance_goal`).

---

## Sub-tasks

See the Implementation Plan phases. The Rust change is one field + one hoisted body + two methods + one kept
wrapper; the JS change is a constructor pre-allocation + a memory-grow-aware view helper in `render()`.

---

## References

| Topic | File / URL |
|-------|-----------|
| The full memory analysis + the two-layer proposal (primary, this RFC's Source) | `.claude/research/buffersubdata-memory-footprint-20260609.md` |
| Foundations §6 — the WASM↔WebGL buffer contract (the seam) | `.claude/ENGINE_FOUNDATIONS.md` §6 |
| V8 typed-array EPT / major-GC GPU-thread stall (the mechanism the gate confirms) | `whenderson.dev/blog/webgl-garbage-collection/` |
| `Float32Array::view` zero-copy + memory-grow invalidation caveat | the wasm-bindgen Guide, `rustwasm.github.io/docs/wasm-bindgen/` |
| `bufferData` re-creates the store each call; usage hints | MDN, `WebGLRenderingContext.bufferData()` |
| Chrome re-routes whole-buffer `bufferSubData` → `bufferData` (⇒ upload a sized sub-range) | webgl-dev-list / Khronos (research artifact, ref [4]) |
| Tiger's Layer-1 pattern (`bufferData`-once + per-frame `bufferSubData`; still copies per frame) | `github.com/intaniger/inskru-thai-educandle/blob/main/out-wasm/gl.js` |
| The VRAM chain this RFC is the foundation for (composes onto the seam) | `.claude/tasks/static-track-buffer.md`, `.claude/tasks/batched-track-streaming.md` |
| Optimization-RFC gate discipline (Expected Impact = Writes + falsifiable profile gate) | `memory/feedback_optimization_rfc_profile_gate.md` |
