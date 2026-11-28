---
reviewer: tiger
subject: zero-copy-vertex-upload@4950d58
date: 2026-06-11
status: complete — Tiger declared track-T done 2026-06-13 (the `t` event fired); reconcile delegated by Tiger to a separate agent
verdict: SHIP WITH FIXES — T-1/T-2/T-3 (all ADVISORY) to apply at settle; A ratified (not a finding); objective gate green; no BLOCKING
paired_with: zero-copy-vertex-upload-4950d58-claude-20260611.md
---

<!--
  Track-T report — Tiger's INDEPENDENT review (CODE_REVIEW.md Part I, track T) of the
  zero-copy-vertex-upload@4950d58 changeset (fe81149 Layer 1 + 4950d58 Layer 2). Per I.2h +
  feedback_no_settle_before_track_t_finished: every FINDING, SEVERITY, DISPOSITION, and the VERDICT
  here are TIGER'S. Claude supplies only explicitly-marked "grounding (Claude)" corroboration
  (reproduced facts / file:line / by-construction proofs). The two items below (A, B) were
  dispositioned by Tiger in the 2026-06-13 companion walk-through; the grounding was re-verified by
  Claude against the live tree at 4950d58. Zero-copy is Tier-3 (the `unsafe` per-frame
  `Float32Array::view` + the `emit_into` hoist) ⇒ track-T is MANDATORY — `t_skip` is illegal.
  Tiger DECLARED track-T complete on 2026-06-13 (the `t` event — I.2h Rule 2, his word), so the file
  is now status: complete and region T is satisfied. Per Tiger, reconcile / adjudicate / settle are
  delegated to a SEPARATE agent; this file is the finished track-T region (T) feeding the join, NOT a
  settle. Claude authored no dispositions/verdict beyond the faithful roll-up of Tiger's calls.
-->

## Track-T report (in progress)

**Scope** — the `zero-copy-vertex-upload@4950d58` changeset: the reused `vbuf` field + `max_floats`,
`max_window_floats` (the true densest-window sizing), the `emit_into` hoist, `refill`/`mem::take`,
the `unsafe` `fill_and_view` `Float32Array::view`, and the JS upload path (`webgl.ts` `bufferData`-once
+ per-frame `bufferSubData(0, view)`). Track-T runs INDEPENDENT of track-C
(`zero-copy-vertex-upload-4950d58-claude-20260611.md`, deliberately not read while authoring this);
overlap is reconciled at the join, not pre-merged. Lens: does this fit *this* renderer.

---

### Grounding (Claude, re-verified at 4950d58 — objective corroboration, NOT dispositions)

**Gate (objective T5) — green, re-run this session:**
- `cargo test` **42/42**, incl. the §8 seam guards for this changeset:
  `zero_copy_seam::dense_track_view_is_stable_and_fits_the_store` and
  `…::fill_vertex_buffer_is_byte_identical_to_vertex_buffer`.
- `cargo clippy --all-targets` clean on the zero-copy code (the lone warning is
  `real_world_test.rs:84` `map_or`→`is_none_or`, **co-resident**, not this changeset).
- `bun` GL-spy (`webgl-buffer-upload.test.mts`): **not re-runnable in the detached `4950d58`
  worktree** (`@repo/engine-binding/webgl` workspace module unresolved — no `node_modules` linkage
  here). RFC claims 10/10; not asserted green from a self-run.

**The Tier-3 `unsafe` is SOUND (two by-construction proofs):**

1. *The view cannot dangle.* `fill_and_view` takes the view **after** `refill` (aliasing the final
   buffer), and `render()` consumes it on the next statements — `const le = view.length` (a JS
   property read) then `gl.bufferSubData(…, view)` (a GL call). Neither re-enters WASM, so nothing
   can grow/detach memory between view-creation and use. Valid at use. ✔

2. *No overflow, no realloc — by construction.* With `max_floats = (max_count + 2)·6·5` and
   `max_count` = the densest `[arc[i], arc[i]+VIEW_DISTANCE)` sample count (the `max_window_floats`
   two-pointer): per frame `emit_into` emits `interior + 1` quads, `interior` = samples strictly
   inside an open window of width ≤ VIEW_DISTANCE. Any such window's interior samples all lie in
   `[arc[i₀], arc[i₀]+VIEW_DISTANCE)` ⇒ **`interior ≤ max_count`** ⇒ emitted quads `≤ max_count+1
   < max_count+2`. So emitted floats `< max_floats` (one quad of slack) → `vbuf` (cap `max_floats`)
   never grows → pointer stable → view never dangles; **and** upload ≤ store size → no
   `bufferSubData` overflow. *Both* safety properties fall out of the one bound. The dense-route
   test confirms it empirically (peak `> 321` → the deployed route's 327, the regime the old uniform
   estimate under-sized). This is *stronger* than the RFC banner's `×2` headroom — the implementation
   improved on the approved plan here.

**Scope fact (for item A):** the committed code is the **full Layer 2** (reused `vbuf` + `unsafe`
view + `emit_into` hoist). The Profile-Gate verdict was **Bucket 2 → Layer-1-only for desktop**, and
the RFC banner still reads "Scope = Layer 1 only." The RFC's own Profile-Gate text preserves the
defense: the gate "kills the **perf** justification only; the **architectural-foundation** rationale
… is untouched."

---

### Findings (Tiger)

| # | Principle | Reasoning | Proposed diff |
|---|-----------|-----------|---------------|
| **T-1** | `[ADVISORY]` view-ordering guard rail · §7 (fail-loud) · `lib.rs:213` (`fill_and_view`) / `webgl.ts:273` | **Tiger's disposition: ADVISORY + guard rail.** The `unsafe` view's cross-call invariant is sound *today* (Grounding proof 1) but enforced only by the SAFETY comment + the two-line adjacency in `render()`. Two regression surfaces: **(B1)** a future change to `emit_into`/`max_window_floats`/`VIEW_DISTANCE`/stride breaks the `len ≤ max_floats` bound → `vbuf` reallocs / store overflows; **(B2)** a future JS edit slips a WASM call between `fill_and_view()` and the upload (or caches the view across frames) → the view detaches → `length 0` → a **silent blank frame** (§7 silent-as-success, not UB). B1 is guardable in Rust at zero release cost; B2's only loud guard is a per-frame `wasm.memory.buffer` identity check (needs `wasm.memory` plumbed — the RFC's "minor caller touch"). | **Fix 1 ↓** (B1 core guard, proposed). B2 left as a settle-time choice (note below). |
| **T-2** | `[ADVISORY]` construction-time store allocation · `feedback_construction_time_config_over_builder` (CQS/§19-adjacent) · `webgl.ts:183,187,264-267,251-256` | **Tiger's disposition (raised + directed, 2026-06-13): ADVISORY refactor.** The GL store is allocated lazily behind a `storeAllocated` flag (and the twin `depthBoundsSet`) because the constructor has no engine — `render(engine)` brings it per-frame. These flags are post-construction lazy-init (the JS twin of a mutating builder). Binding the engine at construction (`RoadRenderer(canvas, engine)`) lets the store be sized in the constructor, drops **both** flags, and closes a latent footgun: `render(engine)` sizes the store to the **first** engine it sees, so a denser engine later would overflow `bufferSubData` — *false* flexibility. The engine already exists before the renderer in `page.tsx`, so no reordering. | **Fix 2 ↓** (Option 2 — bind engine, drop both flags + the per-call param; applied at settle). |
| **T-3** | `[ADVISORY]` test-only methods on the JS surface · footprint/YAGNI (Part V) · Part IV tests/-reach idiom · `lib.rs:195,203` | **Tiger's disposition (raised, 2026-06-13): ADVISORY — move, don't rename.** `vertex_buffer` **and** `fill_vertex_buffer` are BOTH test-only (verified by `rg`: zero `.ts/.tsx/.mts` callers; only `lib_test.rs`) yet sit in the `#[wasm_bindgen] impl` → exported wrappers widen the JS surface AND keep them as roots in the shipped `.wasm`. `fill_and_view` is the sole production vertex entry. Move both to the plain `impl Engine` block (with `sample`) — `pub` for the `tests/` crate, no `#[wasm_bindgen]` → off the JS surface, and unreachable-from-exports ⇒ DCE strips them from production. No rename (a `_for_test` suffix leaks test purpose into a production identifier; location-next-to-`sample` + the doc-comment already signal the seam). **`#[cfg(test)]` considered & REJECTED:** it is true only when `wasm-engine` compiles as its OWN unit-test binary; the `tests/` integration crates link the normal (non-`cfg(test)`) build → the item is absent → E0599. It would break the suite + force reversing the tests/-migration, and the plain-impl move already wins the footprint via DCE. | **Fix 3 ↓** (move both; applied at settle). |

**Fix 1 — B1 guard rail (proposed by Claude; proposal only — applied at *settle*, not now):**

```diff
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ pub fn fill_and_view(&mut self) -> js_sys::Float32Array {
     pub fn fill_and_view(&mut self) -> js_sys::Float32Array {
         self.refill();
+        // Guard, at ZERO release cost, the invariant the SAFETY block below rests on: emit must stay
+        // within `max_floats`, so `vbuf` never reallocates (pointer stable ⇒ the view can't dangle)
+        // and the upload never exceeds the GL store. The dense-route test proves this for the deployed
+        // fixture; this debug_assert extends the proof to whatever track is loaded at runtime (dev).
+        debug_assert!(
+            self.vbuf.len() <= self.max_floats,
+            "emit exceeded max_floats ({} > {}): the Float32Array::view may dangle and bufferSubData would overflow",
+            self.vbuf.len(),
+            self.max_floats
+        );
         // SAFETY: the view aliases WASM linear memory and is invalidated only if memory GROWS while it
         // is held. Two independent reasons it can't be: (1) `vbuf` is sized to `max_floats` (this
         // track's TRUE densest-window worst case), only `clear()`ed + refilled, so refill never
         // reallocates ⇒ the backing pointer never moves; and (2) even if it did, the view is taken
         // HERE, AFTER refill (aliasing the final buffer), and the caller consumes it via bufferSubData
         // on the very next statement with NO intervening WASM call, never holding it across frames.
         unsafe { js_sys::Float32Array::view(&self.vbuf) }
     }
```

**B2 settle-time option (NOT proposed by default — Tiger to weigh the per-frame cost at settle):**
plumb the `wasm.memory` handle into `RoadRenderer.render()` and, immediately before the upload, fail
loud instead of blank:

```js
// const view = engine.fill_and_view();
if (view.buffer !== wasm.memory.buffer) {
  throw new Error("zero-copy view detached: a WASM call ran between fill_and_view() and upload");
}
gl.bufferSubData(gl.ARRAY_BUFFER, 0, view);
```

This converts B2's silent blank into a loud throw, at the cost of a per-frame identity compare + the
`caller` plumbing. By the project's own perceptual-floor logic this may be below the floor — Tiger's
call at settle.

**Fix 2 — construction-time store allocation, Option 2 (proposed by Claude; applied at *settle*, not now):**
Bind the engine at construction, size the GL store there, drop both lazy flags and the per-call engine param.
Touches `webgl.ts` (fields + constructor + `render`), `page.tsx` (the call site), and the GL-spy test
(which gets *sharper* — it then asserts the store is allocated at construction, not lazily; `bufferData`
count stays 1, the §8 gate stays green).

```diff
--- a/packages/engine-binding/src/webgl.ts
+++ b/packages/engine-binding/src/webgl.ts
   private vertexBuffer: WebGLBuffer;
+  // The renderer owns its engine for its lifetime, bound once at construction (immutable). This lets the
+  // GL store be sized to THIS engine's worst-case window in the constructor — no lazy per-frame flag.
+  private engine: Engine;
   …
-  // The depth-map bounds are static; read them from the engine ONCE then cache (this flag),
-  // so we never marshal a Float32Array out of WASM per frame.
-  private depthBoundsSet = false;
-
-  // The GL vertex store is sized to the worst-case window and allocated ONCE (this flag); each frame
-  // then bufferSubData a sized sub-range into it instead of re-creating the store via bufferData.
-  private storeAllocated = false;
@@ constructor
-  constructor(canvas: HTMLCanvasElement) {
+  constructor(canvas: HTMLCanvasElement, engine: Engine) {
     const gl = canvas.getContext("webgl");
     if (!gl) throw new Error("WebGL not supported");
     this.gl = gl;
+    this.engine = engine;
     this.program = createProgram(gl, VERTEX_SHADER_SRC, FRAGMENT_SHADER_SRC);
     this.vertexBuffer = gl.createBuffer()!;
     this.loc = { /* …unchanged… */ };
     this.uni = { /* …unchanged… */ };
+
+    // One-time GPU setup — we now have both the program and the engine:
+    gl.useProgram(this.program); // uniforms below bind to the active program
+    const bounds = engine.depth_bounds(); // [SCALE_NEAR, SCALE_FAR] from Rust; static, persists on the program
+    gl.uniform1f(this.uni.u_scaleNear, bounds[0]);
+    gl.uniform1f(this.uni.u_scaleFar, bounds[1]);
+    gl.bindBuffer(gl.ARRAY_BUFFER, this.vertexBuffer);
+    gl.bufferData(gl.ARRAY_BUFFER, engine.max_draw_bytes(), gl.DYNAMIC_DRAW); // store sized to THIS engine, null data
   }
@@ render
-  render(engine: Engine, timestamp: number): void {
+  render(timestamp: number): void {
     const gl = this.gl;
+    const engine = this.engine;
     …
-    if (!this.depthBoundsSet) { /* set u_scaleNear/u_scaleFar */ this.depthBoundsSet = true; } // removed → constructor
     gl.bindBuffer(gl.ARRAY_BUFFER, this.vertexBuffer);
-    if (!this.storeAllocated) { gl.bufferData(…, engine.max_draw_bytes(), …); this.storeAllocated = true; } // removed → constructor
     const view = engine.fill_and_view();
--- a/apps/web/app/page.tsx
+++ b/apps/web/app/page.tsx
-    const renderer = new RoadRenderer(canvasRef.current);
+    const renderer = new RoadRenderer(canvasRef.current, engine);
-      renderer.render(engine, timestamp);
+      renderer.render(timestamp);
--- a/apps/web/tests/webgl-buffer-upload.test.mts
+++ b/apps/web/tests/webgl-buffer-upload.test.mts
-    const renderer = new RoadRenderer(canvas as unknown as HTMLCanvasElement)
-    const engine = makeFakeEngine() as never
+    const engine = makeFakeEngine() as never
+    const renderer = new RoadRenderer(canvas as unknown as HTMLCanvasElement, engine)
-    for (let i = 0; i < FRAMES; i++) renderer.render(engine, i)
+    for (let i = 0; i < FRAMES; i++) renderer.render(i)
```

Invariants preserved: `this.engine` ≡ `page.tsx`'s `engine` (same object ⇒ `update(dt)` drives what `render`
draws); cleanup cancels the rAF loop *before* `engine.free()` ⇒ no use-after-free; `timestamp` stays in the
`render` signature (already unused today — a separate co-resident cleanup, not part of T-2).

**Fix 3 — un-export the two test-only seams (proposed by Claude; applied at *settle*, not now):** move
`vertex_buffer` + `fill_vertex_buffer` from the `#[wasm_bindgen] impl Engine` to the plain `impl Engine`
block (next to `sample`). Keep `pub` (tests/ crate reach); drop the export. **No test change** (native
Rust calls), **no production-JS change** (no caller). After this the JS `Engine` surface is exactly the
production API; the three test seams (`vertex_buffer`, `fill_vertex_buffer`, `sample`) all sit behind the
plain impl.

```diff
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
 #[wasm_bindgen]
 impl Engine {
-    pub fn vertex_buffer(&self) -> Vec<f32> {            // ← cut from the exported impl
-        let mut buf = Vec::with_capacity(self.max_floats);
-        self.emit_into(&mut buf);
-        buf
-    }
-
-    pub fn fill_vertex_buffer(&mut self) -> usize {      // ← cut
-        self.refill();
-        self.vbuf.len()
-    }
-
     pub fn fill_and_view(&mut self) -> js_sys::Float32Array { /* …stays exported… */ }
     fn refill(&mut self) { /* private, stays */ }
     fn emit_into(&self, buf: &mut Vec<f32>) { /* private, stays */ }
 }

 impl Engine {                                            // the plain (non-exported) block, with sample()
+    /// Pure allocating vertex producer — the deterministic `cargo test` reference the zero-copy path
+    /// is checked byte-identical against (shared `emit_into`). Plain impl: Rust-`pub` for the `tests/`
+    /// crate, NOT on the JS surface (production uploads via `fill_and_view`).
+    pub fn vertex_buffer(&self) -> Vec<f32> {
+        let mut buf = Vec::with_capacity(self.max_floats);
+        self.emit_into(&mut buf);
+        buf
+    }
+
+    /// Refill the reused `vbuf`; return the float count — the `cargo test` entry for the byte-identical
+    /// contract (`vbuf[..n] == vertex_buffer()`). Plain impl: Rust-`pub` for `tests/`, NOT on the JS
+    /// surface — production uses `fill_and_view`.
+    pub fn fill_vertex_buffer(&mut self) -> usize {
+        self.refill();
+        self.vbuf.len()
+    }
+
     pub fn sample(&self, s: f32) -> TrackPoint { /* …unchanged… */ }
 }
```

Why **not** `#[cfg(test)]`: it is true only when `wasm-engine` is compiled as its OWN unit-test binary;
the `tests/` integration crates link the normal (non-`cfg(test)`) build, where a `#[cfg(test)]` item is
absent → `E0599 no method`. Using it would mean moving the tests back into in-`src` `#[cfg(test)] mod`
blocks — reversing the tests/-as-separate-crates migration. The plain-impl move already removes these
from the shipped `.wasm` (unreachable from the `#[wasm_bindgen]` roots ⇒ dead-code-eliminated; the
`tests/` rlib still keeps them), so `#[cfg(test)]` buys nothing the move doesn't — minus the broken suite.

---

### Tiger's dispositions (companion walk-through, 2026-06-13)

- **(A) Scope — NOT a finding (RATIFIED).** Layer 2 is correct and justified by the RFC's preserved
  **architectural-foundation** rationale (the seam the VRAM chain inherits). The only follow-up is a
  **doc reconcile**: the stale "Scope = Layer 1 only" / `×4×2` banner in `zero-copy-vertex-upload.md`
  should be updated to record that Layer 2 shipped on the foundation rationale (perf-gate Bucket-2
  noted). Tracked **separately** from track-T (a doc task, not a code finding, not a track-T row).
- **(B) → finding T-1 above — ADVISORY + guard rail.**
- **(C) → finding T-2 above — ADVISORY refactor (Tiger-raised, 2026-06-13).** Move the GL store
  allocation to construction time (Option 2): bind the engine at construction, drop the `storeAllocated`
  + `depthBoundsSet` lazy flags + the per-call engine param, closing the store-sizing footgun. Proposed
  diff = Fix 2. Aligns with `feedback_construction_time_config_over_builder` (immutable construction-time
  binding over post-construction lazy-init).
- **(D) → finding T-3 above — ADVISORY, move not rename (Tiger-raised, 2026-06-13).** Both
  `vertex_buffer` and `fill_vertex_buffer` are test-only on the JS surface; move both to the plain
  `impl Engine` block (Rust-`pub` for `tests/`, off the `#[wasm_bindgen]` surface ⇒ DCE-stripped from
  the shipped wasm), no rename. Proposed diff = Fix 3. `#[cfg(test)]` was considered and **rejected**
  (invisible to the `tests/` separate crates → E0599; the plain-impl move already wins the footprint).

**Considered, NOT track-T findings (co-resident or below-floor — listed for honesty, not worked up):**
the per-quad `collect::<Option<Vec<_>>>()` in the hoisted `emit_into` body (co-resident — moved
verbatim by the hoist, not introduced; a transient WASM-internal alloc freed each iteration, no memory
growth, no JS-heap/GC churn ⇒ below the floor by the project's own gate logic, despite the
"zero-reallocation" commit title); the stale `MAX_DRAW_BYTES = 38520` + "321 quads … worst-case" comment
and the "Layer-1 … Bucket-2 scope" header in `webgl-buffer-upload.test.mts` (a wiring-only spy with a
fake engine ⇒ not a correctness bug; §18 stale-comment, part of the A doc-reconcile); a couple of dead
`//`-comments (`// velocity: 40.0` lib.rs:144, `// engine = new wasm.Engine();` page.tsx:27, the
commented `// float inStripe` webgl.ts:99 — §21, co-resident); `fill_vertex_buffer` is `#[wasm_bindgen]`-
exported but JS-unused (production uses `fill_and_view`; it serves the byte-identical Rust test —
Part IV `tests/`-reach idiom blesses pub-for-tests).

---

**Status: COMPLETE.** A is ratified (not a finding); B → T-1 (ADVISORY + guard rail); C → T-2
(ADVISORY construction-time refactor); D → T-3 (ADVISORY un-export the test seams) — all with proposed
diffs above. **Tiger declared track-T done on 2026-06-13** — the `t` event fired; region T is complete
and the join **(C, T)** is satisfied. Per Tiger, **reconcile / adjudicate / settle are delegated to a
separate agent** — this file is the track-T input to that join, not a settle. Verdict: **SHIP WITH FIXES**
(3 ADVISORY — T-1/T-2/T-3; no BLOCKING; A ratified). The reconcile agent diffs this against track-C
(`zero-copy-vertex-upload-4950d58-claude-20260611.md`) into buckets (I.2c); Fix 1/2/3 (+ the B2 option) and
the A doc-reconcile land at settle, not here.
