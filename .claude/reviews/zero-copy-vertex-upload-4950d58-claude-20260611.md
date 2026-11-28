---
reviewer: claude (track-C — code-review workflow wf_220d4284-748, 11 agents)
subject: zero-copy-vertex-upload@4950d58
date: 2026-06-11
verdict: SHIP WITH FIXES — changeset findings are ADVISORY-only; the lone BLOCKING is depth-test-owned (Claude-reproduced)
paired_with: pending Tiger's track-T (Tier-3 ⇒ t_skip illegal; held at (C,¬T))
---

# Track-C Code Review — zero-copy-vertex-upload@4950d58

> Filed by the `code-review` workflow. **One verifier died on a transient API socket error** (the §8 test-seam
> book re-read), so finding #12's adversarial pass did not complete — Claude reproduced it numerically instead
> (below). This is **track-C only**: no reconcile/adjudicate/settle. Zero-copy is **Tier-3** (the `unsafe`
> per-frame `Float32Array::view` + the `emit_into` hoist) ⇒ `t_skip` is illegal; the machine **holds at
> `(C,¬T)`** for Tiger's mandatory track-T.

## Provenance (Claude grounding — objective, NOT a disposition)

The workflow reviews **whole files**, and `lib.rs`/`consts.rs`/`webgl.ts` are shared with three other in-review
RFCs. Each finding is tagged against the zero-copy changeset (`fe81149` + `4950d58`):

| # | Finding | Owner | Why |
|---|---------|-------|-----|
| 1 | §20 DRY ctor — `lib.rs:112` | **CHANGESET** | zero-copy added `vbuf`/`max_floats` to both ctors → the duplication |
| 2 | §18 `velocity: 16.666667` — `lib.rs:143` | co-resident → **hills** | hills' existing velocity-tuning ADVISORY |
| 3 | §21 `// velocity: 40.0` — `lib.rs:144` | co-resident → **hills** | same leftover |
| 4 | §21 VIEW_DISTANCE comment — `consts.rs:9` | **CHANGESET** | zero-copy's `max_window_floats` made the comment lie |
| 5 | §21 `// 12.0` — `consts.rs:25` | co-resident → **adjustable-dash** | dash 3/9→1/3 leftover (board already tracks it) |
| 6 | §18 bare `321` — `lib_test.rs:242` | **CHANGESET** | the dense-window guard (authored this session) |
| 7 | §18/§20 stride `5` / `le` — `webgl.ts:274,285,311` | **CHANGESET** | zero-copy's render-upload rewrite |
| 8 | §21 shader comment — `webgl.ts:99` | co-resident → **shader/adjustable-dash** | pre-smoothstep stripe code |
| 9 | §21 — `test.mts:14` | **CHANGESET** | the GL-spy test (this session) |
| 10 | §21 Layer-1 label — `test.mts:1` | **CHANGESET** | GL-spy leftover label |
| 11 | §21 fixture comment — `test.mts:10` | **CHANGESET** | GL-spy fixture |
| 12 | §8 depth-clamp gap — `depth_test.rs:18` **(BLOCKING)** | co-resident → **depth-test** | `depth_ndc` coverage, not zero-copy; verifier died → reproduced ↓ |

**Rule (advisor-confirmed):** zero-copy's verdict + any ① fixes key off the **CHANGESET** rows only. Co-resident
rows are corroboration pointing at their owning in-review RFC — **do not fix them in zero-copy's track** (that
double-owns the finding and pre-empts the W1/W2 reconciles). ⇒ **for zero-copy, every owned finding is ADVISORY
→ SHIP WITH FIXES.** Changeset priority: **#4** (the capacity comment now lies — highest regression risk, a
maintainer could undo the realloc-dangle guard) then **#6** (the test's rotting `321` literal); #1/#7/#9/#10/#11
are comment/naming hygiene.

### Finding #12 — Claude reproduction (the verifier crashed; "verify before reporting a BLOCKING")
Ran the proposed guard's core over the mock track (positions 0–500 m): **`SCALE_NEAR = 1.0718`,
`max_emitted_scale = 1.3399`** — the emitter **does** produce `a_scale > SCALE_NEAR` every frame (peak ~1.34,
exactly as claimed; a laterally-offset near corner has a shorter forward-dot than its centreline `s`), and
**every `depth_ndc(scale) ∈ [−1, 1]`** (the `.clamp` backstop holds). So #12 is a **real coverage gap** — the
`depth_test.rs` monotonic sweep never reaches the over-`SCALE_NEAR` regime — but **not a live defect** (the code
is currently correct). It is **depth-test's** to own: Fix 12 lands in that RFC's track (or as a fresh `proposed`
per CODE_REVIEW.md I.2g), **not** in zero-copy's settle.

---

## Code Review — zero-copy-vertex-upload@4950d58

### Scope

Subject **zero-copy-vertex-upload@4950d58**, mode **rfc**, date **2026-06-11**. Five `.rs`/`.ts`/`.mts` source files reviewed: `packages/wasm-engine/src/lib.rs`, `packages/wasm-engine/src/consts.rs`, `packages/wasm-engine/tests/lib_test.rs`, `packages/engine-binding/src/webgl.ts`, `apps/web/tests/webgl-buffer-upload.test.mts`. Build/config files excluded. Book PDFs present and consulted: `.claude/resources/1.pdf`, `2.pdf`, `3.pdf`.

### Methodology

Hybrid review: cached `PRINCIPLES.md` triage across §1–§30 for every file, then a targeted PDF re-read of only the BLOCKING/borderline findings (the three REFINE verdicts read Clean Code Ch. 2/4 and SICP §1.3 against actual page text). Calibration per `CODE_REVIEW.md` Part 0 — the **book is the standard** (existence + severity), this **CLAUDE.md is the calibration baseline** (what counts as a deliberate idiom here); `AUTHOR_PROFILE`'s other-repo idiom list was **not** imported. 12 findings entered synthesis; 0 dropped, 0 merged (every `(principle, location)` pair is distinct); 12 survive.

### Findings

| Principle | Reasoning | Proposed diff |
|---|---|---|
| `§20 DRY (name the combination)` · `[ADVISORY]` · `lib.rs:112` | `new()` (112-118) and `from_polyline()` (141-148) re-spell the identical `Engine { position:0.0, velocity:_, samples, vbuf: Vec::with_capacity(max_floats), max_floats }` literal, differing only in velocity + samples source. The copies independently re-encode a load-bearing invariant: `vbuf` must be sized to exactly `max_floats` or `fill_and_view`'s `unsafe` view (lib.rs:213-221) dangles. **SICP §1.3** (3.pdf p.67-70): a common pattern "differing only in" a few slots is "strong evidence that there is a useful abstraction waiting to be brought to the surface" → extract a template parameterized by the differing slots. **Clean Code Ch.3 DRY** (2.pdf p.79-80): duplication is an "N-fold opportunity for an error of omission." Borderline (2 sites, small shape, [GAP] heat-map). Empty-track guard correctly stays in `from_polyline`. | Fix 1 ↓ |
| `§18 searchable names` · `[ADVISORY]` · `lib.rs:143` | `velocity: 16.666667` is a bare, non-greppable magic number — 60 km/h hand-converted to m/s with no name (its milder twin `8.0` at line 114). Violates §18/G25 and is inconsistent with the repo's own discipline (consts.rs names `SEGMENT_LENGTH`, `NEAR_PLANE`, `CAMERA_DEPTH` — and `TAN_75_DEG`→`CAMERA_DEPTH` is the exact km/h-style "convert once behind a name" precedent). The commented `// velocity: 40.0,` beneath it proves the value is hand-tuned — exactly when a searchable name earns its keep. (from PRINCIPLES.md) | Fix 2 ↓ |
| `§21 no commented-out code` · `[ADVISORY]` · `lib.rs:144` | `// velocity: 40.0,` is dead commented-out code parked beneath the live assignment. §21 forbids it outright (git owns history; a disabled value trains readers to distrust nearby comments and can drift to lie). Project-calibrated: `CODE_REVIEW.md` Part IV blesses only a short forward-pointer TODO, not a parked alternate value; DO_AND_DONTS' "Eliminate X for now means full removal." Shared lines with the §18 fix (Fix 2 removes both). (from PRINCIPLES.md) | `lib.rs` @@ from_polyline @@<br>`-    // velocity: 40.0,` |
| `§21 comment must not lie` · `[ADVISORY]` · `consts.rs:9-14` | The `VIEW_DISTANCE` doc claims it "*derives* the per-frame quad budget: ⌈VIEW_DISTANCE/SEGMENT_LENGTH⌉ (the all-arc upper bound used for the vertex_buffer capacity)." Reproduced false against source: capacity = `max_window_floats(samples)` (lib.rs:61-73, the densest-window sweep), and lib.rs:56-58 states the uniform estimate is **WRONG** for `from_polyline` (327 vs 321 quads). §21: an inaccurate comment is "far worse than no comment" — a maintainer could re-introduce the realloc-dangle bug the densest-window sizing exists to prevent. (from PRINCIPLES.md) | Fix 4 ↓ |
| `§21 comment must not lie` · `[ADVISORY]` · `consts.rs:25` | Trailing `// 12.0` on `DASH_FULL_PERIOD` is arithmetically false: `DASH_ON_LENGTH + DASH_GAP_LENGTH = 1.0 + 3.0 = 4.0` (lines 20-21). Stale leftover from the asymmetric 3/9 dash era (ON=3,GAP=9⇒12). The expression is self-documenting, so per §21 "truth is in the code" the right move is deletion, not a corrected `// 4.0`. Co-located §18 (disinformative number) folds into the same one-line fix. (from PRINCIPLES.md) | `consts.rs` @@ -25 @@<br>`-pub const DASH_FULL_PERIOD: f32 = DASH_ON_LENGTH + DASH_GAP_LENGTH; // 12.0`<br>`+pub const DASH_FULL_PERIOD: f32 = DASH_ON_LENGTH + DASH_GAP_LENGTH;` |
| `§18 searchable names (+§20)` · `[ADVISORY]` · `lib_test.rs:242` | The assert threshold is a bare literal `321` (`assert!(peak_quads > 321, …)`) even though the test derives that exact quantity symbolically three lines up (line 231 `uniform`, `uniform/floats_per_quad == 321`). Latent disinformation: if `VIEW_DISTANCE`/`SEGMENT_LENGTH` change, `uniform` tracks them but `321` rots — the guard's own message ("the uniform estimate the bug under-sized") becomes a lie and the assert degrades to a no-op/false-fail. Companion `println` re-spells `VERTS_PER_SEGMENT*FLOATS_PER_VERTEX` instead of in-scope `floats_per_quad`; folded in. Part IV blesses the cargo-test assert strategy, not magic numbers inside the predicate. (from PRINCIPLES.md) | Fix 6 ↓ |
| `§18 searchable names (+§20 DRY)` · `[ADVISORY]` · `webgl.ts:274,285,311` | Two co-located §18 issues in `render()`, one bundled fix. **Anchor (firmer half):** bare `5` recurs as floats-per-vertex at `5 * FLOAT` (285) and `le / 5` (311) — the same lib.rs layout concept re-spelled. Clean Code "Use Searchable Names" (2.pdf p.59) gives the near-identical `(t[j]*4)/5`→`WORK_DAYS_PER_WEEK`; G25 (2.pdf p.331). G25's self-explanatory carve-out (5280, π) is defeated here: project-specific + recurring + no local comment at `le/5`. **Secondary (soft):** `le` (274) is a cryptic 2-char name used 37 lines from its decl — N5 "Use Long Names for Long Scopes" (2.pdf p.343) warrants a longer name; bundled because the rename makes `floatCount/FLOATS_PER_VERTEX` read as one self-documenting unit. Diff is behavior-preserving (`5*FLOAT`=`FLOATS_PER_VERTEX*FLOAT`=20). | Fix 7 ↓ |
| `§21 no commented-out code` · `[ADVISORY]` · `webgl.ts:99` | `// float inStripe = step(abs(v_offset), 0.1 * v_scale);` is the pre-smoothstep implementation left as a disabled statement above the live block (100-102). §21 forbids commented-out code; the comments at 97-98 already carry the meaning, so the line is stale noise. Part IV blesses only a short forward-pointer TODO, not a disabled implementation block. (from PRINCIPLES.md) | `webgl.ts` @@ -99 @@<br>`-    // float inStripe = step(abs(v_offset), 0.1 * v_scale);` |
| `§21 comment must not lie` · `[ADVISORY]` · `webgl-buffer-upload.test.mts:14` | `MAX_DRAW_BYTES = 38520 // 321 quads × 6 × 5 × 4 — the worst-case window` labels as "THE worst-case" the figure the engine documents as NOT the worst case (lib.rs:53-58: route peaks at 327 quads = 39240 bytes; real `max_draw_bytes() = max_window_floats × 4`, lib.rs:176-177). **Clean Code Ch.4** (2.pdf p.85 / printed p.54-55): "Inaccurate comments are far worse than no comments at all. They delude and mislead." Disposition: do NOT change `38520` — it is an arbitrary fake; the round-trip assert (line 76) is unchanged, so the defect is the comment's claim, not the value (changing it would manufacture thoroughness). §18 magic-number already satisfied (named const). | Fix 9 ↓ |
| `§21 comment must not lie` · `[ADVISORY]` · `webgl-buffer-upload.test.mts:1` | Header calls this "the Layer-1 zero-copy upload (… Bucket-2 scope)", but the fake's `fill_and_view` (53), the describe (57), and the byte-identity assert (78-84) all exercise **Layer-2** behavior (the reused-`vbuf` `Float32Array` view) — the name the whole tree uses (webgl.ts:258/270, lib.rs:210). Leftover from the Layer-1-only cut. "Layer-1" also self-contradicts "Bucket-2" in the same clause. Comment-only. (from PRINCIPLES.md) | `test.mts` @@ -1 @@<br>`-// GL-spy gate for the Layer-1 zero-copy upload (zero-copy-vertex-upload, Bucket-2 scope).`<br>`+// GL-spy gate for the Layer-2 zero-copy upload (zero-copy-vertex-upload).` |
| `§21 comment must not lie` · `[ADVISORY]` · `webgl-buffer-upload.test.mts:10` | `// One frame's vertices: 2 strips × stride 5 = 10 floats` contradicts the `FRAME` array beside it (11-13), which holds 30 floats = 6 vertices (6×5=30). Both "2 strips" and "10 floats" are wrong, and line 83 pins `FRAME.length` — the comment misstates the size of the exact fixture the assertions verify. Array is correct; fix the comment. (from PRINCIPLES.md) | `test.mts` @@ -10 @@<br>`-// One frame's vertices: 2 strips × stride 5 = 10 floats (shape irrelevant; identity is what we pin).`<br>`+// One frame's vertices: 6 vertices × stride 5 = 30 floats (shape irrelevant; identity is what we pin).` |
| `§8 a design must be verifiable` · `[BLOCKING]` · `depth_test.rs:18 (gap)` | **Riskiest-geometry coverage gap, successor to the deleted painter's-order guard.** `da340ad` replaced draw-order with a depth buffer and deleted FACT A/B; depth correctness now rests on `depth_ndc(a_scale)` (consts.rs:75). The only gate (`depth_test.rs`) sweeps cz over the synthetic in-window range → `a_scale ∈ [SCALE_FAR, SCALE_NEAR]` (≤1.0718). But the live emitter produces `a_scale` up to ~1.34 **every frame**: a near corner offset laterally (lib.rs:307-310, `edge(±1.0)`) has a shorter forward-dot than its centreline arc-length, so `scale = CAMERA_DEPTH/cz` exceeds `SCALE_NEAR`. For those the raw map returns < −1; only `depth_ndc`'s `.clamp(-1,1)` pins `gl_Position.z` inside the clip volume (else the GPU clips the nearest strip → it vanishes). The gate never reaches scale > `SCALE_NEAR`, so this every-frame near-side backstop is untested — a future edit clamping only the far side (which the consts.rs comment alone justifies) would pass and ship a vanishing-nearest-strip regression. **The current code is correct**; this is a missing regression tripwire (Clean Code Ch.12: behavior is "undone until verified"). (unconfirmed against text) | Fix 12 ↓ |

---

```diff
# Fix 1 — §20 DRY (lib.rs): hoist the shared constructor; CORRECTED to pass the real literals
#         (candidate's DEMO_SPEED/ROUTE_SPEED do not exist in the consts import block — would not compile)
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ impl Engine {
+    /// Build an Engine from an integrated sample table, sized for zero-copy upload. Single-sources
+    /// the `vbuf` ↔ `max_floats` sizing invariant (fill_and_view's view dangles if they diverge).
+    fn from_samples(samples: Vec<TrackPoint>, velocity: f32) -> Engine {
+        let max_floats = max_window_floats(&samples);
+        Engine {
+            position: 0.0,
+            velocity,
+            samples,
+            vbuf: Vec::with_capacity(max_floats),
+            max_floats,
+        }
+    }
+
     #[allow(clippy::new_without_default)]
     #[wasm_bindgen(constructor)]
     pub fn new() -> Engine {
         let samples = integrate_track(&MOCK_SEGMENTS, SEGMENT_LENGTH);
-        let max_floats = max_window_floats(&samples);
-        Engine {
-            position: 0.0,
-            velocity: 8.0,
-            samples,
-            vbuf: Vec::with_capacity(max_floats),
-            max_floats,
-        }
+        Engine::from_samples(samples, 8.0)
     }
@@ ) -> Result<Engine, JsError> {
         let samples = integrate_track(&segments, SEGMENT_LENGTH);
         if samples.is_empty() {
             return Err(JsError::new(
                 "from_polyline: encoded polyline decoded to an empty track",
             ));
         }
-        let max_floats = max_window_floats(&samples);
-        Ok(Engine {
-            position: 0.0,
-            velocity: 16.666667,
-            // velocity: 40.0,
-            samples,
-            vbuf: Vec::with_capacity(max_floats),
-            max_floats,
-        })
+        Ok(Engine::from_samples(samples, 16.666667))
     }
```

> Note: Fix 1, Fix 2, and the §21 line-144 deletion all touch the `from_polyline` velocity lines (143-144). They are three distinct findings but overlap at apply-time — adopt **either** Fix 1 (literals) **or** Fix 2 (named consts), not both verbatim. If Fix 2 is chosen, fold the `from_samples` template (Fix 1) to take the const; if Fix 1 is chosen as-is, the dead `// velocity: 40.0` is already removed. Tiger reconciles at settle.

```diff
# Fix 2 — §18 (consts.rs + lib.rs): name the speeds with the km/h→m/s derivation explicit
#         (also removes the §21 dead `// velocity: 40.0,` line)
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@
 /// Camera height above the road surface (meters).
 pub const CAMERA_HEIGHT: f32 = 3.0;
+
+// Player forward speed (m/s). Authored in km/h, the human-readable unit, then converted once.
+const KMH_TO_MPS: f32 = 1000.0 / 3600.0; // km/h → m/s
+/// Demo-track cruise speed (Engine::new): ~28.8 km/h.
+pub const DEMO_SPEED: f32 = 8.0;
+/// Deployed-route cruise speed (Engine::from_polyline): 60 km/h.
+pub const ROUTE_SPEED: f32 = 60.0 * KMH_TO_MPS;
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@
 use consts::{
-    DASH_FULL_PERIOD, MOCK_SEGMENTS, NEAR_PLANE, SCALE_FAR, SCALE_NEAR, SEGMENT_LENGTH,
-    VIEW_DISTANCE,
+    DASH_FULL_PERIOD, DEMO_SPEED, MOCK_SEGMENTS, NEAR_PLANE, ROUTE_SPEED, SCALE_FAR, SCALE_NEAR,
+    SEGMENT_LENGTH, VIEW_DISTANCE,
 };
@@ pub fn new() -> Engine {
             position: 0.0,
-            velocity: 8.0,
+            velocity: DEMO_SPEED,
             samples,
@@ ) -> Result<Engine, JsError> {
             position: 0.0,
-            velocity: 16.666667,
-            // velocity: 40.0,
+            velocity: ROUTE_SPEED,
             samples,
```

```diff
# Fix 4 — §21 (consts.rs): re-attribute the capacity mechanism to max_window_floats (the truth)
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@ -7,11 +7,11 @@ pub const SEGMENT_LENGTH: f32 = 0.5;
 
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

```diff
# Fix 6 — §18 (lib_test.rs): assert against the in-scope symbolic value, not the rotting literal 321
--- a/packages/wasm-engine/tests/lib_test.rs
+++ b/packages/wasm-engine/tests/lib_test.rs
@@ -228,11 +228,12 @@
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
 
         // The guard bites: the densest real frame emits MORE quads than the uniform 0.5 m estimate (321)
         // — the exact regime the bug under-sized — and the track-derived store still held it.
         assert!(
-            peak_quads > 321,
-            "densest frame emitted {peak_quads} quads — expected > 321 (the uniform estimate the bug \
+            peak_quads > uniform_quads,
+            "densest frame emitted {peak_quads} quads — expected > {uniform_quads} (the uniform estimate the bug \
              under-sized); the sweep must provably exercise the dense regime, else it is a no-op guard"
         );
```

```diff
# Fix 7 — §18/§20 (webgl.ts): name the recurring stride 5 + rename the cryptic `le` (ship as written per verdict)
--- a/packages/engine-binding/src/webgl.ts
+++ b/packages/engine-binding/src/webgl.ts
@@ -271,9 +271,9 @@
     const view = engine.fill_and_view();
-    const le = view.length;
+    const floatCount = view.length; // total f32s uploaded this frame (vertices × FLOATS_PER_VERTEX)
     gl.bufferSubData(gl.ARRAY_BUFFER, 0, view);
@@ -282,8 +282,9 @@
 
     const FLOAT = 4; // bytes per f32
-    const STRIDE = 5 * FLOAT; // 20 bytes per vertex
+    const FLOATS_PER_VERTEX = 5; // [ndc_x, ndc_y, sScaled, offset, scale] — see lib.rs layout
+    const STRIDE = FLOATS_PER_VERTEX * FLOAT; // 20 bytes per vertex
@@ -305,9 +306,9 @@
     // ── Draw ────────────────────────────────────────────────────────────────
     //
-    // le / 5: actual vertex count derived from the buffer length.
-    // Using le/5 (not a fixed constant) handles strips that were culled in Rust
+    // floatCount / FLOATS_PER_VERTEX: actual vertex count derived from the buffer length.
+    // Deriving it (not a fixed constant) handles strips that were culled in Rust
     // because a corner was behind the camera — the buffer is shorter in that case.
-    gl.drawArrays(gl.TRIANGLES, 0, le / 5);
+    gl.drawArrays(gl.TRIANGLES, 0, floatCount / FLOATS_PER_VERTEX);
```

```diff
# Fix 9 — §21 (test.mts): reframe the comment as an arbitrary fake store size (verdict's tightened wording).
#         Do NOT change 38520 — the value is a fake; only its round-trip is pinned.
--- a/apps/web/tests/webgl-buffer-upload.test.mts
+++ b/apps/web/tests/webgl-buffer-upload.test.mts
@@ -14,1 +14,1 @@
-const MAX_DRAW_BYTES = 38520 // 321 quads × 6 × 5 × 4 — the worst-case window (VIEW_DISTANCE=160)
+const MAX_DRAW_BYTES = 38520 // arbitrary store size for the fake; the real Engine.max_draw_bytes() returns max_window_floats(track) × 4 — the track's TRUE densest window, not a uniform bound. Only its round-trip into bufferData (asserted at line 76) is pinned.
```

```diff
# Fix 12 — §8 (depth_test.rs): pin the near-side clamp over the range the emitter ACTUALLY produces
--- a/packages/wasm-engine/tests/depth_test.rs
+++ b/packages/wasm-engine/tests/depth_test.rs
@@
 use wasm_engine::Engine;
 use wasm_engine::consts::{
     CAMERA_DEPTH, NEAR_PLANE, SCALE_FAR, SCALE_NEAR, VIEW_DISTANCE, depth_ndc,
 };
+use wasm_engine::{FLOATS_PER_VERTEX, VERTS_PER_SEGMENT};
@@ (after depth_bounds_exposes_the_two_consts_in_order)
+#[test]
+fn emitted_over_near_scales_clamp_into_the_clip_volume() {
+    // The monotonic gate sweeps cz ∈ [NEAR_PLANE, far] → a_scale ∈ [SCALE_FAR, SCALE_NEAR]. But a
+    // near corner offset laterally has a SHORTER forward-dot than its centreline arc-length, so its
+    // emitted a_scale EXCEEDS SCALE_NEAR (the mock peaks ≈1.34 > 1.072) on EVERY frame. For those
+    // the raw map returns < −1; only depth_ndc's `.clamp` keeps gl_Position.z = −1 (inside the clip
+    // volume) rather than < −1 (GPU-clipped → the nearest road strip vanishes). This pins that
+    // near backstop over the range the renderer ACTUALLY produces — the sweep above never reaches it.
+    let fpv = FLOATS_PER_VERTEX;
+    let fpq = VERTS_PER_SEGMENT * fpv;
+    let mut saw_over_near = false;
+    for &pos in &[0.0_f32, 60.0, 130.0, 260.0] {
+        let mut e = Engine::new();
+        e.position = pos;
+        let buf = e.vertex_buffer();
+        for q in 0..buf.len() / fpq {
+            for v in 0..VERTS_PER_SEGMENT {
+                let scale = buf[q * fpq + v * fpv + 4]; // index 4 = a_scale
+                let z = depth_ndc(scale);
+                assert!((-1.0..=1.0).contains(&z), "gl_Position.z={z} left clip volume at scale={scale}");
+                if scale > SCALE_NEAR {
+                    saw_over_near = true;
+                    assert!((z + 1.0).abs() < 1e-6, "over-near scale {scale} must clamp to −1, got {z}");
+                }
+            }
+        }
+    }
+    assert!(saw_over_near, "emitter must produce scale > SCALE_NEAR, else this guard is a no-op");
+}
```

### Verdict

**SHIP WITH FIXES.** The lone BLOCKING (#12) is a missing regression tripwire, not a live defect — its own reasoning confirms the depth clamp is currently correct, which is exactly why this is not DO NOT SHIP. Everything else is ADVISORY comment/naming hygiene. **Single most important fix: the §8 depth-clamp regression test (Fix 12)** — it pins the every-frame near-side `.clamp` backstop over the over-`SCALE_NEAR` scale range the emitter actually produces, which the existing monotonic gate never reaches; without it, an edit dropping the near clamp would pass the suite and ship a vanishing-nearest-strip regression.

### Fidelity ledger

- **#1** §20 DRY `lib.rs:112` — **FROM TEXT**: SICP 3.pdf p.67-70; Clean Code 2.pdf p.79-80 (diff corrected: phantom `DEMO_SPEED`/`ROUTE_SPEED` → literals `8.0`/`16.666667`).
- **#2** §18 `lib.rs:143` — **FROM CACHE** (PRINCIPLES.md §18 / G25).
- **#3** §21 `lib.rs:144` — **FROM CACHE** (PRINCIPLES.md §21).
- **#4** §21 `consts.rs:9-14` — **FROM CACHE** (PRINCIPLES.md §21).
- **#5** §21 `consts.rs:25` — **FROM CACHE** (PRINCIPLES.md §21).
- **#6** §18 `lib_test.rs:242` — **FROM CACHE** (PRINCIPLES.md §18 / G25).
- **#7** §18/§20 `webgl.ts:274,285,311` — **FROM TEXT**: Clean Code 2.pdf p.59 (Use Searchable Names), p.331 (G25), p.343 (N5).
- **#8** §21 `webgl.ts:99` — **FROM CACHE** (PRINCIPLES.md §21).
- **#9** §21 `test.mts:14` — **FROM TEXT**: Clean Code Ch.4, 2.pdf p.85, 94-95, 99-100 (printed pp.54-56, 63-64, 68-69); fix wording tightened to name `Engine.max_draw_bytes()`.
- **#10** §21 `test.mts:1` — **FROM CACHE** (PRINCIPLES.md §21).
- **#11** §21 `test.mts:10` — **FROM CACHE** (PRINCIPLES.md §21).
- **#12** §8 `depth_test.rs:18` — **FROM CACHE** (PRINCIPLES.md §8; Clean Code Ch.12 attribution unverified this pass) — BLOCKING, "(unconfirmed against text)".
