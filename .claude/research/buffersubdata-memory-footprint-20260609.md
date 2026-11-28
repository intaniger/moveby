# Research: `bufferSubData` & memory footprint — GPU realloc, GC, and a current-codebase optimization

> **Provenance.** `/deep-research` was invoked, but per
> `memory/feedback_pivot_when_workflow_agent_loops_on_structured_output.md` the workflow's Scope
> subagent looped fatally on this codebase in the encoded-elevation session (~66 `StructuredOutput`
> failures). Pivoted to an inline WebSearch + WebFetch + verify pass, as that feedback directs.
> Every load-bearing claim below was fetched from primary source and is cited; claims I could not
> source are flagged as such.
>
> Scope tie-in: `.claude/tasks/batched-track-streaming.md` §"Why `bufferSubData` — the memory case".
> This report **verifies** that RFC's GPU-side argument and **adds the dimension it omits**: the
> per-frame WASM→JS marshalling allocation, which is the dominant GC source in the *current* code
> and is **not** fixed by `bufferSubData` alone.

---

## TL;DR

1. **`bufferData` re-creates the GPU data store on every call; `bufferSubData` writes into the
   existing store with no reallocation.** The RFC's "no double-resident peak" / "no fragmentation"
   argument is **correct and primary-sourced** (MDN, Khronos). One caveat to record: a *whole-buffer*
   `bufferSubData` is not guaranteed to dodge driver reallocation — Chrome may internally route it
   back through `bufferData` per-platform.

2. **The memory cost the RFC does not mention is on the JS heap, not in VRAM.** The current renderer
   calls `engine.vertex_buffer()` every frame; wasm-bindgen marshals the returned `Vec<f32>` by
   **allocating a fresh `Float32Array` on the JS heap and copying out of WASM linear memory** — one
   new typed array per frame (~44 KB at the current draw window). These `ArrayBuffer`s live *outside*
   the V8 heap behind an `ExternalPointerTable` that **does not participate in minor GC**, so they
   accumulate until a **major GC**, which **blocks the GPU thread for hundreds of ms → dropped
   frames**. This is a real, measured failure mode (V8/WebGL case study, cited below).

3. **Switching to `bufferSubData` alone does NOT remove that allocation** — you still call
   `vertex_buffer()` and still mint a `Float32Array` per frame. To kill per-frame GC you need a
   **zero-copy `Float32Array::view` into WASM memory over a stable, reused buffer**. The proposal
   (Part 4) fixes both layers and is applicable to the *current* code today, independent of the
   batched/static RFCs.

---

## Part 1 — How `bufferData` / `bufferSubData` affect the **GPU-side** footprint

### 1.1 `bufferData` allocates a new data store each call

> "`bufferData()` … **initializes and creates the buffer object's data store**."
> — MDN, `WebGLRenderingContext.bufferData()` [1]

So calling `bufferData(ARRAY_BUFFER, vertices, DYNAMIC_DRAW)` every frame (current `webgl.ts:219`)
asks the driver to **create a fresh data store every frame**. `bufferSubData` by contrast "is used to
update a portion of an existing buffer's data without reallocating the entire buffer, and is
generally more efficient than `bufferData` for partial updates" [3].

### 1.2 The double-resident peak (orphaning mechanism) — RFC §1 verified

The RFC claims that during a `bufferData` re-spec, the GPU may still be reading the **old** store, so
two copies coexist transiently. This is exactly the **buffer-orphaning** mechanism, and it is real:

> "The orphaning pattern … calling `glBufferData` with a null data ptr caus[es] the previous content
> of the buffer to be 'unlinked' from the buffer object, **with the previous content staying alive if
> currently in use until consumed by the GPU**." [3] (Khronos/webgl-dev-list summary)

That "previous content staying alive … until consumed by the GPU" **is** the double-resident window
the RFC describes. Peak GPU memory ≈ 2× buffer size during the in-flight overlap. `bufferSubData`
into a stable store has the driver synchronize internally and presents **one resident allocation** —
RFC §1 stands.

### 1.3 Fragmentation over a long tab session — RFC §2 verified (qualitatively)

Repeated allocate/free of GPU stores in a long-lived tab is a classic allocator-fragmentation
pattern; MDN's general guidance is to **not churn GL objects** and to **delete eagerly rather than
lean on GC** (see Part 2.3). A single store written in place has nothing to fragment. The RFC's
qualitative claim is consistent with the sources; I found **no primary source quantifying** the
fragmentation rate, so treat the magnitude as illustrative, not measured.

### 1.4 The orphaning subtlety the RFC should record

The RFC's §3 ("orphaning technique") recommends `bufferData(target, size, null)` once then
`bufferSubData`. Two corrections from the sources:

- **WebGL is not desktop GL here.** MDN/Khronos explicitly caution against hand-rolling orphaning in
  WebGL: "the browser doesn't provide the same low-level control as on the desktop, so it's
  recommended to keep your code simple and **not attempt to abandon the buffer with `bufferData`**"
  [3]. The RFC's *one-time* `bufferData(null)` + per-reload `bufferSubData` is the **right** shape —
  but the framing "the driver can still orphan internally" should be read as "we let the driver
  decide," not "we are triggering orphaning."
- **Whole-buffer `bufferSubData` may be re-routed to `bufferData` by the browser.** "Chrome
  internally replaces `bufferSubData` calls that reinitialize the whole buffer's contents with
  `glBufferData` calls, depending on what's faster per-platform" [4]. **Implication for the RFC and
  the proposal:** upload **exactly the filled sub-range** (`bufferSubData(0, view.subarray(0, len))`),
  not the whole 1 MiB store, so the driver sees a genuine partial update and the JS→driver copy is
  sized to the live data, not the cap.

### 1.5 Usage hints

`DYNAMIC_DRAW` = "contents are intended to be **respecified repeatedly** … and used many times" [1] —
correct for a per-reload-rewritten store. (`STREAM_DRAW` = "specified once, used at most a few times";
`STATIC_DRAW` = "specified once, used many times" [1].) The RFC's `DYNAMIC_DRAW` choice is right.

---

## Part 2 — The dimension the RFC omits: **JS-heap allocation & GC** (the per-frame cost *now*)

This is the part the user explicitly asked about ("including but not limited to Garbage Collection")
and the part the RFC's memory section does **not** cover — it reasons only about VRAM.

### 2.1 The current code allocates a typed array every frame

`webgl.ts:215-219`:

```js
const vertices = engine.vertex_buffer();          // ← marshalling: see 2.2
gl.bindBuffer(gl.ARRAY_BUFFER, this.vertexBuffer);
gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.DYNAMIC_DRAW);  // ← GPU realloc: Part 1
```

`lib.rs:126-129`: `vertex_buffer(&self) -> Vec<f32>` and inside it `let mut buf =
Vec::with_capacity(max_quads * VERTS_PER_SEGMENT * FLOATS_PER_VERTEX)` — **a fresh `Vec` is allocated
on the WASM side every frame too**, then marshalled out.

### 2.2 What wasm-bindgen does at the boundary (the copy)

Returning a `Vec<f32>` is **not** zero-copy. The generated glue reads the vec's `(ptr, len)` out of
WASM linear memory and produces a JS typed array via `.slice()` — i.e. it **copies the bytes into a
newly allocated `Float32Array` on the JS heap**, then frees the WASM-side vec. The search corpus
states it directly: when wasm-bindgen "handles Vec returns automatically, the binding wrapper
allocates a new buffer … and copies the contents" [5], and the **zero-copy alternative** is
explicitly the *other* path:

> "This is creating a **raw view** into our module's `WebAssembly.Memory` buffer … if we allocate
> more pages for ourself (aka do a memory allocation in Rust) it'll cause the buffer to change,
> causing the `Float32Array` to be invalid. … after `Float32Array::view` we have to be very careful
> **not to do any memory allocations before it's dropped**." — wasm-bindgen guide, on
> `js_sys::Float32Array::view` [6]

So today's `Vec<f32>` return = **one JS-heap `Float32Array` minted per frame** (the copy path), and
the documented way to avoid it is `Float32Array::view` (the view path).

**Size of the per-frame allocation now (current Arch-B draw window, not the batched cap):**
window = `⌈VIEW_DISTANCE / SEGMENT_LENGTH⌉ = ⌈185 / 0.5⌉ = 370` strips upper bound;
`370 × 6 verts × 5 floats × 4 B ≈ 44.4 KB`/frame. At 60 fps that is **~2.6 MB/s of fresh typed-array
garbage** even before the track gets large. (Numbers derived from `consts.rs:7,15`, `lib.rs:36,39`.)

### 2.3 Why per-frame typed-array allocation is specifically bad in V8 (the GC mechanism)

A measured V8/WebGL case study [2] is precise about the failure mode:

- "**ArrayBuffer objects are allocated outside the V8 heap, and pointers to them are stored in an
  `ExternalPointerTable` (EPT) which doesn't yet support minor GCs.**" [2] → per-frame typed arrays
  are **not reclaimed by the cheap, frequent minor GC**; "the heap slowly increases in size." [2]
- They therefore **accumulate until a major GC** fires. And: "**every frame drop occurred a couple of
  frames after a major GC, at which point the GPU thread was blocking for several hundred
  milliseconds.**" [2] In their trace, "the first major GC happens, and a few frames later, the GPU
  thread blocks for a long time and as a result **11 frames are dropped**." [2]
- **The fix was to stop allocating and reuse** a cached object instead of minting a new one each time
  [2]. MDN's "Delete objects eagerly" echoes the same principle from the GL-object side: "Don't wait
  for the garbage collector … to realize objects are orphaned" [7].

This is the smoking gun for the user's GC question: **the per-frame `Float32Array` from
`vertex_buffer()` is exactly the "typed array allocated each frame" pattern that produces multi-frame
GPU-thread stalls.** `bufferSubData` addresses Part 1 (VRAM) but leaves this untouched, because the
allocation happens *before* the upload call, at the language boundary.

### 2.4 Cross-check against the RFC's own §4 (the Safari 150 ms hitch)

The RFC cites Wonderland's iOS/Vision-Pro finding that a mistimed large `bufferData` upload costs
~150 ms on Safari (unified memory; DMA competes with the compositor). That is a **GPU-bus/timing**
hitch and is real *for large uploads*; it is **a different mechanism** from the V8 GC stall in 2.3
(JS-heap reclamation). Both argue for the same code shape (preallocate + `bufferSubData` a sized
subrange + don't allocate per frame), but they should not be conflated. The RFC correctly scopes the
Safari hitch as "unlikely at a minutes-long reload cadence" — note that the **GC stall in 2.3 is
*not* cadence-gated**: it fires every frame the current `bufferData(vertex_buffer())` path runs,
which is the steady state today.

---

## Part 3 — Verification ledger (RFC claim → source → verdict)

| RFC claim | Source | Verdict |
|---|---|---|
| `bufferData` allocates a new backing store; two copies coexist while GPU reads the old one | MDN [1] + Khronos orphaning [3] | **Confirmed** |
| `bufferSubData` writes in place, one resident allocation | MDN [1,3] | **Confirmed** |
| No heap fragmentation with a stable allocation | MDN eager-delete ethos [7] | **Consistent; magnitude unsourced** |
| WebGL1 can't orphan directly but the `bufferData(null)`+`bufferSubData` split works | Khronos/MDN [3] | **Confirmed — but "don't hand-orphan; let the driver decide," and upload a sized subrange (Chrome may re-route whole-buffer subData to bufferData) [4]** |
| Safari ~150 ms upload hitch (unified memory) | RFC cites Wonderland (not re-fetched here) | **Plausible, mechanism distinct from GC; left as RFC-cited** |
| *(absent from RFC)* per-frame WASM→JS `Float32Array` copy → EPT → major-GC GPU stall | wasm-bindgen [5,6] + V8 case study [2] | **New finding — the dominant per-frame cost in the *current* code** |

---

## Part 4 — Proposal: optimize the memory-allocation footprint of the **current** codebase

The current renderer pays **two** per-frame allocations. Fix both. This is incremental, library-free,
and consistent with the raw-WASM/WebGL "minimize time-per-frame and memory footprint" ethos
(`memory/feedback_architecture_performance_goal.md`). It is also a strict prerequisite improvement the
batched RFC should fold in — `bufferSubData` fixes only layer 1.

```
            CURRENT (per frame)                       PROPOSED (per frame)
  ┌──────────────────────────────────┐    ┌────────────────────────────────────────┐
  │ Rust: Vec::with_capacity(...)     │    │ Rust: self.buf.clear(); refill (reuse) │  no WASM alloc
  │ wasm-bindgen: NEW Float32Array ───┼──► │ JS: persistent Float32Array VIEW over  │  no JS-heap alloc
  │ JS heap copy  (~44 KB) → EPT → GC │    │     wasm memory (rebuilt only on grow) │
  │ gl.bufferData(NEW store)  ────────┼──► │ gl.bufferSubData(0, view.subarray(len))│  no GPU realloc
  └──────────────────────────────────┘    └────────────────────────────────────────┘
       2 allocs/frame + GPU realloc              0 steady-state allocs
```

### Layer 1 — GPU side (the RFC's fix, applicable now)

Preallocate the store **once**, then `bufferSubData` a **sized subrange** each frame:

```js
// constructor — once:
gl.bindBuffer(gl.ARRAY_BUFFER, this.vertexBuffer);
gl.bufferData(gl.ARRAY_BUFFER, MAX_DRAW_BYTES, gl.DYNAMIC_DRAW);  // null data; sized to the Arch-B window

// render — per frame, no realloc:
gl.bufferSubData(gl.ARRAY_BUFFER, 0, view.subarray(0, len));     // exactly the filled floats (see Part 1.4)
```

`MAX_DRAW_BYTES` for the *current* (non-batched) renderer is the all-arc window upper bound:
`(⌈VIEW_DISTANCE/SEGMENT_LENGTH⌉ + 1) × VERTS_PER_SEGMENT × FLOATS_PER_VERTEX × 4`. Deriving it from
the constants (not hardcoding) is the same discipline the RFC's `STRIP_BYTES` rule asks for, so it
survives the hills 5→7 stride change.

### Layer 2 — JS-heap side (the GC fix the RFC omits) — the higher-leverage half

Eliminate the per-frame `Float32Array`. Make the WASM buffer a **stable, reused** field and hand JS a
**zero-copy view**:

```rust
// Engine field (allocated once, reused — pointer stays stable as long as it never reallocates):
vbuf: Vec<f32>,   // capacity = max draw window; init with Vec::with_capacity(...) in new()/from_polyline

pub fn fill_vertex_buffer(&mut self) -> usize {
    self.vbuf.clear();                 // keeps capacity; no free/realloc
    // ... existing vertex_buffer() body, pushing into self.vbuf ...
    self.vbuf.len()                    // return float count for the JS subarray
}
// Return the address as usize — the unambiguous wasm-bindgen-exportable idiom (a raw
// `*const f32` return is not a clean JS-boundary type). Stable while capacity is untouched.
pub fn vbuf_ptr(&self) -> usize { self.vbuf.as_ptr() as usize }
```

```js
// JS: build the view ONCE, rebuild only if wasm memory grew (the documented invalidation caveat [6]).
// ORDER MATTERS: fill_vertex_buffer() is the only call that could grow WASM memory, so run it FIRST,
// then read the pointer — the pointer is only valid post-fill (see the safety note below).
let memBuf = wasm.memory.buffer, view = null, viewPtr = -1;
function vertexView(engine) {
  const len = engine.fill_vertex_buffer();   // 1. fill (may grow memory)
  const ptr = engine.vbuf_ptr();             // 2. THEN read ptr — valid against current memBuf
  if (wasm.memory.buffer !== memBuf || ptr !== viewPtr) {   // grew or moved → rebuild view
    memBuf = wasm.memory.buffer; viewPtr = ptr;
    view = new Float32Array(memBuf, ptr, MAX_DRAW_FLOATS);
  }
  return view.subarray(0, len);
}
```

Because `self.vbuf` is allocated to max capacity **once** and only `clear()`ed (never grown) per
frame, no Rust allocation occurs in steady state → WASM memory never grows → **the view stays valid
and JS allocates nothing per frame**. That is precisely the "reuse instead of allocate" remedy the V8
case study [2] used to remove the major-GC stalls. The `Float32Array::view` invalidation caveat [6]
is handled defensively by the `wasm.memory.buffer` identity check.

> **Ordering / safety note** (the one footgun): call `fill_vertex_buffer()` (the only place that could
> grow WASM memory) **before** constructing/using the view, and never hold the view across a call that
> could allocate. The identity-check rebuild makes this robust even if some other path grows memory.

### Reconciliation with Tiger's own bookmarked pattern (`inskru-thai-educandle/out-wasm/gl.js`)

Both `webgl.ts:218` (`// TODO: use inskru-thai-educandle buffer instead of doing this every time`) and
the RFC's References table point at this file. Fetched and compared [8]:

- **Layer 1 — exact match.** `gl.js` does `gl.bufferData(ARRAY_BUFFER, rectangle, DYNAMIC_DRAW)` **once**
  at setup, then `gl.bufferSubData(ARRAY_BUFFER, 0, Module.getCandlesIndividuallyRenderRectangle())`
  per frame. This proposal's Layer 1 is **the same pattern Tiger already authored** — not a new
  invention. Converging on his own code is the reconciliation, and it's the safe half to adopt.
- **Layer 2 — this proposal goes *beyond* the reference.** `gl.js` still **copies per frame**: the
  `Module.get…Rectangle()` accessor returns a typed-array *copy*, then `bufferSubData` uploads it. (It
  does expose a `getRegionVertexBufferPtr()`, so a pointer path exists in that module, but the
  per-frame upload path observed is the copy path, not a persistent zero-copy view.) So the
  inskru reference confirms Layer 1 but **does not** already solve the per-frame JS-heap allocation —
  Layer 2's `Float32Array::view` is the additional step that closes the GC gap. Adopt Layer 1 as a
  faithful port of Tiger's pattern; treat Layer 2 as the new contribution this report adds on top.

### How the two layers compose with the existing RFCs

- **vs. `batched-track-streaming.md`:** Layer 1 here is the same `bufferData(null)`+`bufferSubData`
  move, just applied to the *small per-frame window now* rather than the *1 MiB batch later*. When
  batching lands, the store is sized to `VRAM_BUDGET_BYTES` and `bufferSubData` fires on reload
  instead of per frame — but **Layer 2 (the view) is still required**, because `batch_vertices()` also
  returns a `Vec<f32>` and would re-introduce the per-reload copy. Recommend the RFC's §"Why
  bufferSubData" gain a §5 citing this report's Part 2.
- **vs. `static-track-buffer.md` (Arch C):** orthogonal — Arch C moves projection into GLSL and pins
  the whole track; this proposal is about *how the bytes cross the boundary and reach the store*,
  which Arch C still does via `bufferData`/`bufferSubData` + a marshalled buffer.
- **vs. `hills.md`:** stride 5→7 only changes `MAX_DRAW_BYTES`/`MAX_DRAW_FLOATS` — both derived from
  `FLOATS_PER_VERTEX`, so the proposal tracks it automatically.

### Effort / risk

- **Layer 1:** ~5 lines moved from `render()` to the constructor + one `bufferSubData`. Low risk.
- **Layer 2:** one Rust field + two methods, one JS helper. Risk is concentrated in the view-validity
  caveat, which the identity check neutralizes. Test gate: drive for N seconds, assert the DevTools
  Memory timeline shows a **flat** JS heap (no per-frame `Float32Array` sawtooth) and **no major-GC
  frame drops**, mirroring the case study's before/after [2].

### Honest scope note

The RFC's `bufferSubData` argument is correct **for what it covers (VRAM)**. The largest *unaddressed*
current win is **Layer 2** — it is the direct answer to the GC half of the question and the RFC does
not touch it (nor does Tiger's inskru reference, which still copies per frame). I expect Layer 2 to
dominate the steady-state cost, but that is a **hypothesis to confirm on the DevTools Memory timeline**
(the test gate below), not a measured result. If only one change is made, make it Layer 2; if both,
Layer 1 + Layer 2 removes every steady-state per-frame allocation in the render path.

---

## References

| # | Source | Used for |
|---|---|---|
| [1] | MDN — `WebGLRenderingContext.bufferData()` · https://developer.mozilla.org/en-US/docs/Web/API/WebGLRenderingContext/bufferData | bufferData creates a new data store each call; usage hints |
| [2] | William Henderson — *Exploring garbage collection in V8 with WebGL* · https://whenderson.dev/blog/webgl-garbage-collection/ | EPT / no-minor-GC; major-GC GPU-thread stall (hundreds of ms, 11 dropped frames); reuse-not-allocate fix |
| [3] | webgl-dev-list / Khronos — *Best practice for dynamic vertex buffer updates* · https://groups.google.com/g/webgl-dev-list/c/vMNXSNRAg8M | bufferSubData updates in place; orphaning (old content alive until GPU consumes it); "don't hand-orphan in WebGL"; double/ring buffering |
| [4] | Same thread [3] (Chrome behavior note) | Chrome may re-route whole-buffer bufferSubData → bufferData per platform → upload a sized subrange |
| [5] | wasm-bindgen issue #1206 / js-sys docs (search corpus) · https://github.com/rustwasm/wasm-bindgen/issues/1206 · https://docs.rs/js-sys/latest/js_sys/struct.Float32Array.html | default Vec return allocates+copies; view is the zero-copy alternative |
| [6] | The wasm-bindgen Guide · https://rustwasm.github.io/docs/wasm-bindgen/print.html | `Float32Array::view` is a zero-copy raw view; invalidated by any WASM allocation/grow |
| [7] | MDN — *WebGL best practices* (Delete objects eagerly) · https://developer.mozilla.org/en-US/docs/Web/API/WebGL_API/WebGL_best_practices | don't wait for GC to free GL objects |
| [8] | Tiger's `inskru-thai-educandle/out-wasm/gl.js` (the `webgl.ts:218` TODO + RFC reference) · https://github.com/intaniger/inskru-thai-educandle/blob/main/out-wasm/gl.js | confirms Layer 1 (bufferData-once + per-frame bufferSubData) is Tiger's own pattern; shows it still copies per frame (Layer 2 is the new step) |
| — | RFC under study · `.claude/tasks/batched-track-streaming.md` | the VRAM-side argument this report verifies + extends |
| — | Current code · `packages/engine-binding/src/webgl.ts:215-219`, `packages/wasm-engine/src/lib.rs:126-129`, `consts.rs:7,15`, `lib.rs:36,39` | the two per-frame allocations being optimized |

*Verification method: each [1]-[7] claim was fetched from its primary source (or, for [4]-[5], read
from the search corpus and flagged as such) and cross-checked against the code before assertion, per
`memory/feedback_verify_review_finding_before_fixing.md`. Unsourced magnitudes are labeled.*
