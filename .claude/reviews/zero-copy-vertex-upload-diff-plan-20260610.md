---
artifact: M_review settle — diff plan (reconcile)
subject: zero-copy-vertex-upload@4950d58
date: 2026-06-13
reviewers: track-C (zero-copy-vertex-upload-4950d58-claude-20260611.md, wf_220d4284, 11 agents) × track-T (zero-copy-vertex-upload-4950d58-tiger-20260611.md, Tiger; `t` fired 2026-06-13)
status: APPLIED 2026-06-13 (Tiger ruled Fork 2 → 2a "take #1") — working tree, uncommitted (the T9 trace). Gates GREEN: cargo 52/52 · clippy 0-new · bun GL-spy 1-pass/18-expects · wasm rebuilt (T-3 DCE verified). Awaiting Tiger approve → Ship.
verdict: SHIP WITH FIXES — 0 BLOCKING owned by zero-copy · 7 track-C ADVISORY (changeset-owned) · 3 track-T ADVISORY · A ratified (not a finding)
supersedes: the pre-review forward implementation plan that occupied this filename (a *plan*, never a settle — disregarded + overwritten per Tiger 2026-06-13)
---

# Diff Plan — `zero-copy-vertex-upload@4950d58` — M_review settle

> **This file was a forward implementation plan (authored 2026-06-10, pre-review).** Tiger ruled
> *"disregard and overwrite."* It is now the **settle artifact**: the reconcile of track-C × track-T
> into a single grouped ①-fix / ②-harvest plan, **re-derived against the LIVE tree** (branch
> `rfc-hills-settle`, **4 commits past the reviewed `4950d58`** — hills + slope-ramp shipped since).
>
> **Not yet applied.** The diff-plan-before-apply gate ([[feedback-diff-plan-always-to-file]]): this
> is presented for Tiger's final review FIRST. Two forks (§3) are genuinely his to rule.

---

## 0. Provenance — both tracks reviewed `4950d58`; the tree has moved

Both reviews are dated 2026-06-11 at commit `4950d58`. Since then **hills** (`ccdbbf3`/`0f487c8`) and
**slope-ramp** (`dfb62d5`/`f6c0bf9`) settled and committed. Every finding was therefore **re-derived
against the live tree** before bucketing ([[feedback-rederive-superseded-finding-against-live-code]]) —
§2 records what shifted. Objective gate at `4950d58` was green (track-T grounding: `cargo` 42/42 incl.
the two `zero_copy_seam` guards, clippy clean on the changeset, GL-spy 10/10 per the RFC).

The Tier-3 `unsafe` (`fill_and_view`'s per-frame `Float32Array::view`) is **SOUND** — track-T carried
two by-construction proofs (view can't dangle: taken after `refill`, consumed by `bufferSubData` with no
intervening WASM call; no realloc/overflow: `interior ≤ max_count ⇒ floats < max_floats`). No BLOCKING
owned by zero-copy. The lone track-C BLOCKING (#12) is **depth-test's**, not zero-copy's (§6).

---

## 1. Reconcile buckets (CODE_REVIEW.md I.2c)

| Bucket | Findings | Note |
|--------|----------|------|
| **Only-Claude** | #1, #4, #6, #7, #9, #10, #11 (all ADVISORY, changeset-owned) | track-T saw #9/#10/#11 and folded them into its "A doc-reconcile" — *not* an objection; applying as ① comment-fixes satisfies both |
| **Only-Tiger** | T-1, T-2, T-3 (all ADVISORY) | track-C did not raise the guard rail, the construction-time store, or the export-surface trim |
| **Both-flagged (strict)** | — none | no single (principle, location) appears in both |
| **Severity-conflict** | — none | every zero-copy-owned finding is ADVISORY in both tracks; #12 BLOCKING but **both** agree it is depth-test's, not zero-copy's |
| **Compose-interactions** | T-2 ∩ #7 (webgl.ts `render()`); #1 ∩ T-3 (lib.rs impl) | not separate findings — same file, must write the **composed final form**, not stacked diffs |

---

## 2. Re-derivation against the live tree (what shifted since `4950d58`)

| Finding | At `4950d58` | LIVE (this tree) | Consequence |
|---------|--------------|------------------|-------------|
| **C-#2/#3 velocity** (lib.rs) | `velocity: 16.666667` live, `// velocity: 40.0` commented | **FLIPPED**: `velocity: 40.0` live, `// velocity: 16.666667` commented (lib.rs:148-149) | hills **settled these as a deliberate dev-toggle to keep** (Part IV). **Not zero-copy's** (co-resident → hills) — *and* now collides with #1 (→ Fork 2, §3) |
| **C-#4** VIEW_DISTANCE comment | stale "derives ⌈VIEW/SEG⌉… vertex_buffer capacity" | **still live verbatim** (consts.rs:22-27); `consts` sector is **free** (hills/slope-ramp approved → locks released) | apply cleanly |
| **C-#6** bare `321` | `assert!(peak_quads > 321,…)` | **still live** (lib_test.rs:242); `floats_per_quad` in scope at :171 | apply cleanly |
| **C-#7, #9/#10/#11** | as reviewed | **still live** (line-shifted only) | apply cleanly |
| **T-1/T-2/T-3** | as reviewed | **still live** (`fill_and_view` lib.rs:218; flags webgl.ts:183,187; ctor `(canvas)` :189; `vertex_buffer`/`fill_vertex_buffer` lib.rs:200/208 in the `#[wasm_bindgen] impl`) | see §3–§4 |
| **C-#12** depth-clamp gap (BLOCKING) | proposed Fix 12 | **unapplied** (depth_test.rs has no `vertex_buffer` ref) → depth-test-owned, untouched here | T-3 keeps `vertex_buffer` `pub` ⇒ depth-test's future Fix 12 still reaches it |

**Verified safety facts (live):** ZERO `.ts/.tsx/.mts` callers of `vertex_buffer`/`fill_vertex_buffer`
(T-3 safe; production JS uses `fill_and_view` only) · `fn refill`/`fn emit_into` already sit private in
the `#[wasm_bindgen] impl` (so `from_samples` placement there is legal) · `RoadRenderer` constructed at
exactly two sites — `page.tsx:41`, `test.mts:68` (T-2's signature change is fully contained) · **depth-test LANDED**
(`da340ad`, 17 commits back; both review tracks on disk) ⇒ its locks are released and the W1/W2 reconciles
are resolved-by-construction (§7) — the board row claiming `in-review` is **stale**.

---

## 3. One fork for Tiger (the only genuinely-his call)

### ~~Fork 1 — T-2 timing~~ — **VOID (depth-test landed; Tiger 2026-06-13).**

The prior draft asked whether T-2 should *ride with depth-test's settle*. **There is no depth-test
settle** — depth-test landed at `da340ad`, **17 commits back**; hills/slope-ramp/zero-copy all built on
it, and both its review tracks exist on disk (`depth-test-{claude,tiger}-20260609.md`). The board row is
**stale** (still `in-review`) — §7. So **T-2 simply applies now**: it was already behaviour-preserving
(verified — `depth_bounds()`/`max_draw_bytes()` fixed at construction; uniforms persist on the
un-relinked program; rAF cancels before `engine.free()`; the GL-spy test sharpens + stays green), and the
only reason to defer it was the now-nonexistent pending settle. **T-2 joins the apply-now group**
(composed with #7 in webgl.ts — §4).

### Fork 2 — **#1 DRY hoist vs hills' velocity dev-toggle** (either/or — *unrelated to depth-test*)

Full-DRY `from_samples(samples, velocity)` **dissolves the struct literal** the toggle lives in, so
hills' `// velocity: 16.666667` cannot stay verbatim-in-place — it must move to the call site. These are
mutually exclusive (not "preserve + flag"):

- **(2a) Take #1** — hoist `from_samples`; `from_polyline` becomes `Ok(Engine::from_samples(samples, 40.0))`
  with the toggle as a **named call-site comment** (arguably an upgrade: names both values + their
  meaning). Single-sources the load-bearing `vbuf`↔`max_floats` dangle invariant.
- **(2b) Drop #1** — keep the toggle's struct-literal form exactly; the two-site duplication stays.

> **#1 is borderline** (track-C's own word: "2 sites, small shape, [GAP]") and the **only** fix touching
> hills-settled code — so **2b is the natural choice if you want minimal churn**. I lean mildly to **2a**
> (the dangle-invariant single-sourcing is the real value, and the toggle ends up *better* documented),
> but it is a coin-flip — **your call.**
>
> **✅ RULED 2a (Tiger 2026-06-13, "Take #1").** `from_samples(samples, velocity)` hoisted; `from_polyline`'s
> dev-toggle relocated to a named call-site comment (`40.0 = fast demo | 16.666667 ≈ 60 km/h deployed route`);
> the `samples.is_empty()` Err guard stays before the call. Byte-identical construction — `zero_copy_seam`
> guards green.

### Confirmed (not a fork): **B2 skip.** track-T's optional per-frame `wasm.memory`-identity guard is
below the perceptual floor (a per-frame compare) and was left explicitly to you. **Apply T-1's B1
`debug_assert` only** (zero release cost).

---

## 4. ① Apply-on-approval group (composed final form)

*Everything here is clean to apply now (does not touch depth-test's code/semantics). T-2 is held to
Fork 1; #1 is gated on Fork 2.*

### Fix 4 — `consts.rs` VIEW_DISTANCE comment (C-#4 · §21 comment-must-not-lie · highest priority)
> A maintainer trusting the stale "⌈VIEW/SEG⌉ … vertex_buffer capacity" could undo the realloc-dangle
> guard. Re-attribute to `max_window_floats`.
```diff
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@ -22,6 +22,7 @@
-/// How far ahead the road is drawn, in metres — THE view-distance knob. Together with the
-/// tessellation granularity SEGMENT_LENGTH it *derives* the per-frame quad budget:
-/// ⌈VIEW_DISTANCE / SEGMENT_LENGTH⌉ (the all-arc upper bound used for the vertex_buffer
-/// capacity; the actual count is far fewer once straights merge to one quad). The quad
-/// budget is never hand-picked — it replaced the old DRAW_DISTANCE = 96 strip count, which
-/// welded "how far we see" to "how finely we tessellate" (see merge-straight-quads.md).
+/// How far ahead the road is drawn, in metres — THE view-distance knob. It bounds the per-frame
+/// quad budget: every quad spans one VIEW_DISTANCE-wide window of the sample table. The exact
+/// vertex_buffer capacity is NOT a uniform ⌈VIEW_DISTANCE / SEGMENT_LENGTH⌉ estimate (that
+/// underflows the deployed `from_polyline` path, one segment per GPS edge) — it is the densest
+/// such window, `max_window_floats` in lib.rs. The budget is never hand-picked — it replaced the
+/// old DRAW_DISTANCE = 96 strip count, which welded "how far we see" to "how finely we
+/// tessellate" (see merge-straight-quads.md).
 pub const VIEW_DISTANCE: f32 = 160.0;
```

### Fix 6 — `lib_test.rs` assert vs the in-scope symbolic value (C-#6 · §18 searchable names)
> The guard's own message ("the uniform estimate the bug under-sized") rots if `321` is hardcoded while
> `VIEW_DISTANCE`/`SEGMENT_LENGTH` move. Derive from `uniform` (in scope at :231). *(The `321`s in the
> doc-comment at :160/:164 are historical-regime prose — "the OLD uniform 321-quad bound … peaks at ≈327"
> — not the asserted literal; left as-is, as track-C did.)*
```diff
--- a/packages/wasm-engine/tests/lib_test.rs
+++ b/packages/wasm-engine/tests/lib_test.rs
@@ -231,11 +231,12 @@
         let uniform = ((VIEW_DISTANCE / SEGMENT_LENGTH) as usize + 1) * VERTS_PER_SEGMENT * FLOATS_PER_VERTEX;
+        let uniform_quads = uniform / floats_per_quad;
         println!(
             "dense window: argmax_i={argmax_i} center={center:.0}m max_count={max_count} \
              peak_quads={peak_quads} store_quads={} uniform_quads={}",
-            store_floats / floats_per_quad,
-            uniform / (VERTS_PER_SEGMENT * FLOATS_PER_VERTEX)
+            store_floats / floats_per_quad,
+            uniform_quads
         );
@@ -241,4 +242,4 @@
         assert!(
-            peak_quads > 321,
-            "densest frame emitted {peak_quads} quads — expected > 321 (the uniform estimate the bug \
+            peak_quads > uniform_quads,
+            "densest frame emitted {peak_quads} quads — expected > {uniform_quads} (the uniform estimate the bug \
              under-sized); the sweep must provably exercise the dense regime, else it is a no-op guard"
         );
```

### Fix 9 / 10 / 11 — `webgl-buffer-upload.test.mts` stale comments (C-#9/#10/#11 · §21)
> Comment-only; the fixture + asserts are correct. (track-T grouped these under its "A doc-reconcile";
> applying them as ① comment-fixes here closes them either way.)
```diff
--- a/apps/web/tests/webgl-buffer-upload.test.mts
+++ b/apps/web/tests/webgl-buffer-upload.test.mts
@@ -1 +1 @@
-// GL-spy gate for the Layer-1 zero-copy upload (zero-copy-vertex-upload, Bucket-2 scope).
+// GL-spy gate for the Layer-2 zero-copy upload (zero-copy-vertex-upload).
@@ -10 +10 @@
-// One frame's vertices: 2 strips × stride 5 = 10 floats (shape irrelevant; identity is what we pin).
+// One frame's vertices: 6 vertices × stride 5 = 30 floats (shape irrelevant; identity is what we pin).
@@ -14 +14 @@
-const MAX_DRAW_BYTES = 38520 // 321 quads × 6 × 5 × 4 — the worst-case window (VIEW_DISTANCE=160)
+const MAX_DRAW_BYTES = 38520 // arbitrary store size for the fake; the real Engine.max_draw_bytes() returns max_window_floats(track) × 4 — the track's TRUE densest window, not a uniform bound. Only its round-trip into bufferData (asserted at line 76) is pinned.
```

### webgl.ts composed — **T-2 (construction-time store) + Fix 7 (naming)** (C-#7 · T-2 · §18/§20)
> Now that depth-test has landed, T-2 applies here. The full T-2 mechanics (constructor fields +
> one-time GPU setup, `page.tsx:41`, `test.mts:68` reorder + sharpened assert) are the **Fix 2 diff in
> `zero-copy-vertex-upload-4950d58-tiger-20260611.md`** — adopted verbatim, not re-spelled here. The
> composed final `render(timestamp)` body, with #7's naming folded in:
```ts
  render(timestamp: number): void {                 // T-2: engine dropped from the signature
    const gl = this.gl;
    const engine = this.engine;                      // T-2: bound at construction
    // …resize / viewport / clear / depth-test enable / useProgram — unchanged…
    // T-2: depth-bounds uniforms + bufferData store are set ONCE in the constructor → the
    //      `depthBoundsSet` + `storeAllocated` lazy blocks are GONE from render().
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vertexBuffer);
    const view = engine.fill_and_view();
    const floatCount = view.length;                  // #7: was `le`
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, view);

    const FLOAT = 4;
    const FLOATS_PER_VERTEX = 5;                      // #7: names the recurring stride 5
    const STRIDE = FLOATS_PER_VERTEX * FLOAT;         // 20 bytes per vertex
    // …bindAttr ×5 — unchanged…
    gl.drawArrays(gl.TRIANGLES, 0, floatCount / FLOATS_PER_VERTEX);   // #7: was `le / 5`
  }
```
> Constructor gains `private engine: Engine;`, signature `RoadRenderer(canvas, engine)`, and the one-time
> `useProgram → uniform1f(u_scaleNear/Far) → bindBuffer → bufferData(max_draw_bytes, DYNAMIC_DRAW)` block;
> both lazy flags removed. The GL-spy test reorders the engine before the renderer and (sharpened) asserts
> the store is allocated at construction — `bufferData` count stays **1**, §8 gate stays green.
>
> **✚ Tiger enhancement (manual, 2026-06-13) — renderer owns the FRAME step, beyond track-T's Fix 2.**
> Since the renderer now owns the engine, the sim step moved INTO `render()`: a new `private
> latestTimestamp = 0` field, `render(timestamp)` computes `dt` from it and calls `engine.update(dt)`
> before drawing (so `timestamp` is now *used* — the unused-hint is gone). `page.tsx`'s loop drops
> `lastTime` + `engine.update` → just `renderer.render(timestamp)`. Semantically identical to before (same
> first-frame `dt=0`, same update-then-draw order), just relocated. **Consequence the re-read caught:** the
> GL-spy fake (`makeFakeEngine`) needed a no-op `update(_dt)` — `render()` now calls it, so without it the
> test threw `engine.update is not a function`; added → bun GL-spy back to **1 pass / 18 expects**.

### lib.rs composed (T-1 B1 + T-3 + #1) — final form
*T-1 and T-3 apply regardless of Fork 2. #1 shown in its **2a** form (struct literal hoisted); under 2b,
omit `from_samples` and leave `new()`/`from_polyline` as they are.*

```diff
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ #[wasm_bindgen] impl Engine {
+    /// Build an Engine from an integrated sample table, sized for the zero-copy upload. Single-sources
+    /// the `vbuf` ↔ `max_floats` invariant: if the two ever diverged, `fill_and_view`'s `unsafe` view
+    /// could outrun the store. Private — `&mut Vec`/`Vec<TrackPoint>` are not JS types. (Fork 2a)
+    fn from_samples(samples: Vec<TrackPoint>, velocity: f32) -> Engine {
+        let max_floats = max_window_floats(&samples);
+        Engine { position: 0.0, velocity, samples, vbuf: Vec::with_capacity(max_floats), max_floats }
+    }
+
     #[allow(clippy::new_without_default)]
     #[wasm_bindgen(constructor)]
     pub fn new() -> Engine {
         let samples = integrate_track(&MOCK_SEGMENTS, SEGMENT_LENGTH);
-        let max_floats = max_window_floats(&samples);
-        Engine { position: 0.0, velocity: 8.0, samples, vbuf: Vec::with_capacity(max_floats), max_floats }
+        Engine::from_samples(samples, 8.0)
     }
@@ pub fn from_polyline(...) -> Result<Engine, JsError> {
         let samples = integrate_track(&segments, SEGMENT_LENGTH);
         if samples.is_empty() {
             return Err(JsError::new("from_polyline: encoded polyline decoded to an empty track"));
         }                                              // ← Err guard STAYS before from_samples
-        let max_floats = max_window_floats(&samples);
-        Ok(Engine {
-            position: 0.0,
-            // velocity: 16.666667,
-            velocity: 40.0,
-            samples,
-            vbuf: Vec::with_capacity(max_floats),
-            max_floats,
-        })
+        // velocity dev-toggle (Tiger's, kept per hills' Part IV): 40.0 fast demo | 16.666667 ≈ 60 km/h deployed route
+        Ok(Engine::from_samples(samples, 40.0))
     }
@@ pub fn fill_and_view(&mut self) -> js_sys::Float32Array {
         self.refill();
+        // T-1 (B1): guard, at ZERO release cost, the exact invariant the SAFETY block rests on — emit
+        // must stay within `max_floats`, so `vbuf` never reallocates (pointer stable ⇒ no dangle) and the
+        // upload never exceeds the GL store. The dense-route test proves this for the deployed fixture;
+        // this debug_assert extends the proof to whatever track is loaded at runtime (dev builds).
+        debug_assert!(
+            self.vbuf.len() <= self.max_floats,
+            "emit exceeded max_floats ({} > {}): the Float32Array::view may dangle and bufferSubData would overflow",
+            self.vbuf.len(),
+            self.max_floats
+        );
         // SAFETY: … (unchanged)
         unsafe { js_sys::Float32Array::view(&self.vbuf) }
     }
@@ #[wasm_bindgen] impl Engine {  (T-3: CUT both test-only seams from the exported impl)
-    pub fn vertex_buffer(&self) -> Vec<f32> {
-        let mut buf = Vec::with_capacity(self.max_floats);
-        self.emit_into(&mut buf);
-        buf
-    }
-    pub fn fill_vertex_buffer(&mut self) -> usize {
-        self.refill();
-        self.vbuf.len()
-    }
     // refill / emit_into / fill_and_view stay (private + the one production export)
 }
@@ impl Engine {  (the plain, non-exported block, with sample())
+    /// Pure allocating vertex producer — the deterministic `cargo test` reference the zero-copy path is
+    /// checked byte-identical against (shared `emit_into`). Plain impl: Rust-`pub` for the `tests/` crate,
+    /// NOT on the JS surface ⇒ DCE-stripped from the shipped `.wasm` (production uploads via `fill_and_view`).
+    pub fn vertex_buffer(&self) -> Vec<f32> {
+        let mut buf = Vec::with_capacity(self.max_floats);
+        self.emit_into(&mut buf);
+        buf
+    }
+    /// Refill the reused `vbuf`; return the float count — the `cargo test` entry for the byte-identical
+    /// contract (`vbuf[..n] == vertex_buffer()`). Plain impl: Rust-`pub` for `tests/`, off the JS surface.
+    pub fn fill_vertex_buffer(&mut self) -> usize {
+        self.refill();
+        self.vbuf.len()
+    }
     pub fn sample(&self, s: f32) -> TrackPoint { /* …unchanged… */ }
 }
```
> **T-3 mechanics** (track-T verified, re-confirmed live): `vertex_buffer`/`fill_vertex_buffer` are
> test-only (0 JS callers); moving them to the plain `impl` keeps `tests/` reach (native Rust calls,
> incl. depth-test's future Fix 12) while removing them from the `#[wasm_bindgen]` roots ⇒ unreachable ⇒
> dead-code-eliminated from the shipped `.wasm`. **`#[cfg(test)]` is wrong** (invisible to the `tests/`
> separate crates → E0599); the plain-impl move already wins the footprint.

---

## 5. Not applying (one item)

- **T-1 B2 (per-frame `wasm.memory`-identity guard)** — **skip** (below the perceptual floor; track-T
  left it to Tiger). B1 only. *(T-2 moved to the apply-now group — §3/§4 — now that depth-test has landed.)*

---

## 6. Co-resident & A — explicitly NOT zero-copy's (provenance-tagged, untouched)

- **C-#2/#3 velocity** → **hills** — already a dispositioned dev-toggle (Part IV). Touched only by #1 if
  Fork 2a (preserved as a call-site toggle comment).
- **C-#5** (`// 12.0` on `DASH_FULL_PERIOD`, consts.rs:38) → **adjustable-dash** (the board tracks it).
- **C-#8** (`// float inStripe …`, webgl.ts:99) → **shader/adjustable-dash**.
- **C-#12** (§8 depth-clamp coverage gap, BLOCKING) → **depth-test**. Claude-reproduced
  (`max_emitted_scale ≈1.34 > SCALE_NEAR ≈1.07`; the `.clamp` holds ⇒ a real *coverage gap*, not a live
  defect). **Still not zero-copy's** — and since depth-test **landed without Fix 12 applied**, the gap is
  now **orphaned**: whoever revisits depth-test owns it (a fresh test-only item per CODE_REVIEW.md I.2g).
  Fix 12 uses `e.vertex_buffer()`; T-3 keeps it reachable. **Noted only — NOT acting on it** (Tiger
  2026-06-13: leave depth-test alone, focus zero-copy).
- **(A) Scope = Layer 2 shipped** — **ratified, NOT a finding** (track-T). The RFC already records the
  executive-order Layer-2 override (its *Status* §, lines 118 & 388). The residual doc-reconcile is a
  **separate doc task**, not a ① code fix — noted, not folded in.

---

## 7. Sector locks — depth-test LANDED ⇒ no locks, W1/W2 resolved-by-construction

The board (`_index.md`) still models **depth-test** as `in-review`, holding `vram-buffer`/`projection`
and deferring two zero-copy/hills reconciles "to depth-test's settle." **That is stale** (Tiger 2026-06-13;
`da340ad` is 17 commits back, both review tracks on disk). So:

- **No locks** on `vram-buffer`/`projection` — zero-copy's edits need no waiver; everything applies now.
- **The W1/W2 deferred reconciles are resolved-by-construction.** Their content — depth-test's near→far
  `.rev()` flip × hills' Scope-A `surface_length` dash × zero-copy's `emit_into` hoist — **already coexists
  in the live tree** and ran **52/52 green** at slope-ramp's settle (which executed on this exact composed
  tree). There is nothing left to re-eyeball; the composition is empirically verified.

**Depth-test board status — LEFT UNTOUCHED (Tiger 2026-06-13).** The factual basis above (depth-test
landed ⇒ no locks ⇒ T-2 applies now, W1/W2 resolved-by-construction) holds regardless of how the board's
prose narrates depth-test. Per Tiger, this settle does **not** edit depth-test's row or the W1/W2 waivers
— at Ship it updates **only** zero-copy's own row (`in-review → approved`).

---

## 8. ② Calibration harvest (draft — written to memory at Ship)

- **H1 — `verify_a_scheduling_claim_against_git_before_building_on_it`** (new): the board is the
  scheduling SoT but **can lag reality**. I built an entire **Fork 1** (defer T-2 to "depth-test's
  settle") on the board's `in-review` depth-test row — when depth-test had **landed 17 commits back**, and
  the evidence was already on disk: `da340ad` an ancestor of HEAD *and* **both** review tracks present in
  `.claude/reviews/`. Tiger's "it landed long ago" collapsed the fork. **Why:** a stale lock/park/
  pending-settle claim invents deferral machinery that isn't real (the bureaucratic failure inverted —
  not over-deferring a *finding*, but deferring to a *gate that no longer exists*). **Apply:** before a
  disposition turns on "RFC X is still in-review / holds a lock / has a pending settle," confirm it against
  git (commit ancestry) **and** the `reviews/` artifacts — don't take the board's status column as ground
  truth for a *blocking* decision. (Checking `da340ad`'s ancestry wasn't enough; the review-track files
  were the tell.)
- **H2 — a DRY extraction can be EITHER/OR with a deliberately-kept inline artifact.** #1's hoist
  *dissolves* the struct literal hills' velocity toggle lived in ⇒ "preserve + flag" is impossible;
  surface as a fork. **Apply:** when a cleanup collides with a *deliberately-preserved* idiom, present the
  mutually-exclusive choice, don't pretend both fit.
- **H3** — reinforces [[feedback-rederive-superseded-finding-against-live-code]]: the re-derivation caught
  the velocity **flip** (live value is now `40.0`, not the reviewed `16.666667`) before it could mislead
  the #1 disposition.
- **H4 — applying a review fix to the LETTER can miss its design intent; and a test double must grow with
  the code's call surface.** track-T's Fix 2 kept `engine.update` in `page.tsx` (literal — via same-object
  identity); Tiger expected the renderer that now *owns* the engine to own the whole **frame step**
  (update + draw). **Apply:** when a refactor relocates ownership of X into Y, re-evaluate whether X's
  sibling responsibilities should move with it — the review diff won't always spell that out. **Corollary:**
  when render()'s call surface grew (it now calls `engine.update`), the GL-spy fake had to gain a no-op
  `update` or the test throws — caught by *re-running* after the manual edit, not by reading it.

---

## 9. Gate RESULTS (objective T9 input — all GREEN, 2026-06-13)

- **`cargo test` → 52/52** (depth_test 2 · elevation 3 · lib_test 7 · polyline 22 · real_world 4 · track 14)
  — count unchanged (fixes, no test churn). lib_test's 7 confirm T-3's moved methods are reachable, Fix 6's
  derived `uniform_quads` assert holds (= 321, identical predicate, non-rotting), and #1's `from_samples` is
  byte-identical (`zero_copy_seam`). The transient E0599 during apply was a stale-analyzer artifact (suite
  compiled + ran).
- **`cargo clippy --all-targets` → 0 NEW.** The lone warning (`real_world_test.rs:86` `map_or(true,…)`→
  `is_none_or`) is the **pre-existing co-resident** item track-T's grounding + the depth-test review already
  flagged — not zero-copy's, left untouched.
- **`bun test` GL-spy → 1 pass / 18 expect()s** (re-confirmed after Tiger's update-into-render enhancement;
  the fake gained a no-op `update(_dt)` it now needs). T-2's construction-time store: `bufferData` once (in
  the ctor), `bufferSubData` per frame, byte-identical. (`bounds[0]!`/`bounds[1]!` added — the workspace's
  strict index typing flagged the relocated `depth_bounds()[i]`; matches the project's `!` idiom, safe by the
  2-element contract.) cargo/clippy/wasm unaffected by the TS-only enhancement.
- **`wasm-pack build --release` → ok; T-3 DCE PROVEN:** `vertex_buffer`/`fill_vertex_buffer` gone from
  `dist/wasm_engine.d.ts` as declarations (only doc-prose mentions remain); `depth_bounds`/`fill_and_view`/
  `max_draw_bytes`/`from_polyline` intact. `dist/` is gitignored (regenerated at deploy) — not in the commit.

**Touched (tracked):** `lib.rs`, `consts.rs`, `tests/lib_test.rs` (Rust) · `webgl.ts`, `page.tsx`,
`tests/webgl-buffer-upload.test.mts` (TS) + this plan. (`next.config.js` is pre-existing, not this settle.)
