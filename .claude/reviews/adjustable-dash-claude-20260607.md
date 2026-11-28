---
reviewer: claude
subject: adjustable-dash
date: 2026-06-07
verdict: SHIP WITH FIXES
paired_with: adjustable-dash-tiger-20260607.md
---

<!--
  Track-C report — the auto-launched code-review workflow (CODE_REVIEW.md I.2d), RFC mode.
  Produced by the `code-review` workflow (11 agents: 3 file reviewers + 1 §1 test-seam +
  adversarial PDF re-reads + synthesis). 7 candidates collected, 1 dropped by book re-read.

  RECONCILE-TIME SCOPE NOTE (driver's annotation, not part of the workflow output):
  The saved workflow is FILE-scoped, not DIFF-scoped — its reviewers read the whole of each
  changed file. As a result EVERY surviving finding below lands on a line the adjustable-dash
  changeset did NOT touch (from_polyline, the road-edge DRY block, the FACT B comment, the
  stripe magic number, the `le` name). The dash changeset itself (consts.rs constants,
  lib.rs dash_anchor + anchor block + new tests, webgl.ts dash lines) drew ZERO findings.
  Per CODE_REVIEW.md I.2g a design flaw found in review does not move THIS RFC; out-of-diff
  findings (esp. the BLOCKING from_polyline) are candidates for a NEW proposed RFC, not the
  adjustable-dash settle. Final disposition is decided at reconcile/adjudicate with track T.
-->

## Track-C report (verbatim workflow synthesis)

**Scope** — Subject: `adjustable-dash` · Mode: `rfc` · Files reviewed (3): `packages/wasm-engine/src/consts.rs`, `packages/wasm-engine/src/lib.rs`, `packages/engine-binding/src/webgl.ts` · Date: 2026-06-07. Build/config excluded. PDFs present: `.claude/resources/1.pdf` (Clean Architecture), `.claude/resources/2.pdf` (Clean Code), `.claude/resources/3.pdf` (SICP).

**Methodology** — Hybrid review: cached `PRINCIPLES.md` triage across all in-scope files, then targeted PDF re-read for every BLOCKING/borderline finding only. Calibration per CODE_REVIEW.md Part 0 — the book is the standard (existence + severity), this project's CLAUDE.md is the calibration baseline (what counts as a deliberate idiom here); the `AUTHOR_PROFILE.md` other-repo idiom list was NOT imported. Adversarial verdicts dropped one BLOCKING §1 finding and downgraded another; surviving correctness claims were reproduced against the source before assertion.

**Findings**

| Principle | Reasoning | Proposed diff |
|---|---|---|
| `[Fail Loud, Not Silent]` · `[BLOCKING]` · `lib.rs:110` | `from_polyline` is a public `#[wasm_bindgen]`-exported constructor (export at lib.rs:63, `JsValue` in scope at lib.rs:1) that returns an empty-as-success `Engine` for any polyline decoding to <2 points. Reproduced crash chain: polyline decode returns `Vec::new()` → `integrate_track(&[], _)` never enters its loop and `segments.last()` is `None` → `samples` is empty → first frame panics: `sample()` lib.rs:147 `.min(self.samples.len()-1)` is `0usize-1` (debug: subtract-overflow; release: wraps to `usize::MAX`), then `samples[0]`/`vertex_buffer` lib.rs:221 `samples[len-1]` index an empty Vec. Clean Code Ch.7 "Don't Return Null" (2.pdf p.142): "All it takes is one missing null check to send an application spinning out of control"; the empty `samples` is a success-shaped sentinel whose callers index `[len-1]`, so the "Use Exceptions Rather Than Return Codes" remedy (2.pdf p.135) — a `Result<Engine, JsValue>` surfaced as a thrown JS exception across the seam — is correct. The Clean Architecture Humble Object citation was dropped (it is about testability, the §1 concern, not error-surfacing). | Fix 1 ↓ |
| `[Test At The Boundary]` · `[ADVISORY]` · `lib.rs:110` (`from_polyline` → `decode`/polyline.rs:42-78) | The decode boundary reached from the WASM→JS seam is drivable and IS partly driven (well-formed 3-point example, Highway 101), but its failure path is undriven. The dangling-lat truncation guard (polyline.rs:58-62) is never exercised. Clean Code Ch.9 (2.pdf p.131-132) treats an undriven case as a write-the-test nudge ("That test is missing and would be a useful test to write") — ADVISORY weight, not the BLOCKING/Ch.23 claim originally made: Clean Architecture Ch.23 (1.pdf p.241) requires a *drivable* seam (met here), not full-path coverage. The mid-varint no-bounds-check panic that would give this finding BLOCKING teeth is the §3 concern above, not double-counted here; the §1-scoped residue is the coverage-add for the already-correct dangling-lat guard. | Fix 2 ↓ |
| `[Name the Combination (DRY)]` · `[ADVISORY]` · `lib.rs:265` | The `centre ± right·TRACK_HALF_WIDTH` road-edge formula is re-spelled four times (lib.rs:265-284: bottom_left/bottom_right/top_right/top_left), 16 inline field-assignments differing only in sample (bottom/top) and sign (−/+). Clean Code Ch.12 "No Duplication" (2.pdf p.207): "Duplication is the primary enemy of a well-designed system… eliminate duplication, even in just a few lines of code" (the replaceImage extraction is structurally identical). SICP §1.3 (3.pdf p.85): "be alert to opportunities to identify the underlying abstractions… and generalize them," while its "appropriate level of abstraction" caveat keeps this ADVISORY (the inline form is locally readable with its ASCII diagram). Per the Rust craft rule "struct methods over free fns," hoist into `TrackPoint::edge(sign)`. Matches the project's own §8 checklist row at CODE_REVIEW.md:414 verbatim. | Fix 3 ↓ |
| `[Comment That Lies]` · `[ADVISORY]` · `lib.rs:396` | (from PRINCIPLES.md) Two load-bearing claims in the FACT B block are false against `Engine::new()`. Line 396 "The steepest arc… is κ=−0.02 (R=50 m)" is wrong — `Engine::new()` (lib.rs:73-94) contains κ=±0.05 arcs (R=20 m), which are steeper. Line 468 "Worst case: s=300 … Total = 1.6 rad" is wrong — at player positions ~2-15 m the 128 m window spans BOTH the κ=0.05 arc (s=20-50) and the κ=−0.05 arc (s=100-130), giving sweep ≈3.0 rad, so `visible_window_stays_a_simple_arc` asserts at a non-worst-case position. This is the §7 "comment that now lies / under-covering test" pattern (PRINCIPLES.md §7, Part III §7 checklist). The proof's conclusion (sweep < 2π everywhere) still holds, hence ADVISORY; test code is held to the same comment-accuracy standard (Part IV exempts only test-context §3 panics). | Fix 4 ↓ |
| `[Intention-Revealing / Searchable Names]` · `[ADVISORY]` · `webgl.ts:84` | The stripe half-width threshold is a bare literal `0.1` in `step(abs(v_offset), 0.1 * v_scale)`, its meaning carried only by the adjacent comment (line 82) while the shader's sibling contract constants DASH_ON_LENGTH/DASH_GAP_LENGTH/DASH_PERIOD are already named (lines 59-61). Clean Code Ch.2 "Use Intention-Revealing Names" (2.pdf printed p.18): "If a name requires a comment, then the name does not reveal its intent"; and the more on-point "Use Searchable Names" (printed p.22): "numeric constants… are not easy to locate across a body of text… any searchable name trumps a constant in code." Sole owner confirmed by grep (lib.rs:32/316 reference `0.1` in comments only; track.rs `0.1` is unrelated κ). | Fix 5 ↓ |
| `[Intention-Revealing / Searchable Names]` · `[ADVISORY]` · `webgl.ts:216` | `const le = vertices.length` introduces an opaque two-letter identifier (used at 216 and 257) that needs a comment to explain it holds a float count. Clean Code Ch.2 "Use Intention-Revealing Names" (2.pdf printed p.18): "If a name requires a comment, then the name does not reveal its intent" (cf. the `int d; // elapsed time in days` → `elapsedTimeInDays` example); and "Use Searchable Names" (printed p.22): single/two-letter names "are not easy to locate across a body of text," the short-method carve-out not applying here. `floatCount / 5` also makes the per-vertex stride-5 division self-documenting. (The "pronounceable" leg was dropped as weak.) | Fix 6 ↓ |

**Fix 1** — `[Fail Loud]` lib.rs:110
```diff
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ -108,11 +108,16 @@
     /// Construct an Engine from a Google encoded polyline.
     /// Called from JS as `Engine.from_polyline(encodedString)`.
-    pub fn from_polyline(encoded: &str) -> Engine {
-        let segments = polyline::encoded_to_segments(encoded);
-        Engine {
-            position: 0.0,
-            velocity: 27.7777777778,
-            samples: integrate_track(&segments, SEGMENT_LENGTH),
-        }
-    }
+    /// Returns an error across the WASM→JS seam when the polyline decodes to no
+    /// usable track (empty / truncated / <2 points), rather than building an empty
+    /// Engine that panics on the first `vertex_buffer()` frame.
+    pub fn from_polyline(encoded: &str) -> Result<Engine, JsValue> {
+        let segments = polyline::encoded_to_segments(encoded);
+        let samples = integrate_track(&segments, SEGMENT_LENGTH);
+        if samples.is_empty() {
+            return Err(JsValue::from_str(
+                "from_polyline: encoded polyline decoded to an empty track",
+            ));
+        }
+        Ok(Engine { position: 0.0, velocity: 27.7777777778, samples })
+    }
```

**Fix 2** — `[Test At The Boundary]` lib.rs:110 / polyline.rs (the §1-scoped, panic-independent coverage-add)
```diff
--- a/packages/wasm-engine/src/polyline.rs
+++ b/packages/wasm-engine/src/polyline.rs
@@ mod tests
+    #[test]
+    fn decode_dangling_lat_varint_drops_incomplete_point() {
+        // Exercises the truncation guard at polyline.rs:58-62: a complete lat varint
+        // followed by no lng bytes must drop the partial point. Passes on current code;
+        // drives the otherwise-undriven failure path of the decode boundary.
+        let pts = decode("_p~iF"); // first lat varint only, no lng
+        assert!(pts.is_empty(), "dangling lat varint must be dropped");
+    }
```

**Fix 3** — `[Name the Combination]` lib.rs:265 / track.rs
```diff
--- a/packages/wasm-engine/src/track.rs
+++ b/packages/wasm-engine/src/track.rs
@@ impl TrackPoint {
     pub fn right_x(&self) -> f32 {  self.heading.cos() }
     pub fn right_z(&self) -> f32 { -self.heading.sin() }
+
+    /// Road-edge corner at this sample: centre + sign·right·TRACK_HALF_WIDTH.
+    /// sign = -1.0 → left edge, +1.0 → right edge.
+    pub fn edge(&self, sign: f32) -> Vec3 {
+        Vec3 {
+            x: self.center.x + sign * self.right_x() * TRACK_HALF_WIDTH,
+            y: 0.0,
+            z: self.center.z + sign * self.right_z() * TRACK_HALF_WIDTH,
+        }
+    }
 }
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ -265,26 +265,10 @@
-            let bottom_left = Vec3 {
-                x: bottom.center.x - bottom.right_x() * TRACK_HALF_WIDTH,
-                y: 0.0,
-                z: bottom.center.z - bottom.right_z() * TRACK_HALF_WIDTH,
-            };
-            let bottom_right = Vec3 { /* … +right … */ };
-            let top_right    = Vec3 { /* … +right … */ };
-            let top_left     = Vec3 { /* … -right … */ };
+            let bottom_left  = bottom.edge(-1.0);
+            let bottom_right = bottom.edge(1.0);
+            let top_right    = top.edge(1.0);
+            let top_left     = top.edge(-1.0);
```

**Fix 4** — `[Comment That Lies]` lib.rs:396 / lib.rs:468
```diff
@@ -393,9 +393,11 @@
 //   FACT B — the visible forward window never closes into a self-crossing.
-//     The steepest arc in Engine::new() is κ=−0.02 (R=50 m). Over the full
-//     VIEW_DISTANCE=128 m window the maximum heading sweep is:
-//         |κ|·VIEW_DISTANCE = 0.02·128 = 2.56 rad ≈ 147° < 360°.
+//     The worst-case window is NOT the steepest single arc but the player position
+//     whose 128 m window spans the most total turning. In Engine::new() that is the
+//     player near s≈2–15 m, whose window covers BOTH the κ=0.05 arc (s=20–50) and the
+//     κ=−0.05 arc (s=100–130): total sweep ≈ 0.05·30 + 0.05·30 = 3.0 rad ≈ 172° < 360°.
 //     A <360° arc is a simple curve (cannot overlap itself), so by FACT A the
 //     projected strips never overlap on screen.
@@ -466,9 +468,10 @@
-        // Worst case: s=300 (inside the κ=−0.02 arc that spans s=280–380).
-        // Remaining arc in window: min(380, 300+128) − 300 = 80 m → 0.02×80 = 1.6 rad.
-        // Straight tail:          48 m → 0 rad.  Total = 1.6 rad < 2π ✓.
+        // Worst case across all player positions is near s≈2–15 m, whose 128 m window
+        // spans both the κ=0.05 arc (s=20–50) and the κ=−0.05 arc (s=100–130):
+        // total sweep ≈ 0.05·30 + 0.05·30 = 3.0 rad < 2π ✓. (s=300 gives only 1.6 rad.)
         let mut engine = Engine::new();
-        engine.position = 300.0;
+        engine.position = 2.0;
```

**Fix 5** — `[Searchable Names]` webgl.ts:84
```diff
--- a/packages/engine-binding/src/webgl.ts
@@ shader src
+  const float STRIPE_HALF_WIDTH = 0.1;
-    float inStripe = step(abs(v_offset), 0.1 * v_scale);
+    float inStripe = step(abs(v_offset), STRIPE_HALF_WIDTH * v_scale);
```

**Fix 6** — `[Searchable Names]` webgl.ts:216
```diff
--- a/packages/engine-binding/src/webgl.ts
@@
-    const le = vertices.length;
+    const floatCount = vertices.length;
-    gl.drawArrays(gl.TRIANGLES, 0, le / 5);
+    gl.drawArrays(gl.TRIANGLES, 0, floatCount / 5);
```

**Verdict** — **SHIP WITH FIXES.** The single most important fix is **Fix 1**: make `from_polyline` return `Result<Engine, JsValue>` so an empty/truncated/single-point polyline surfaces a thrown JS exception across the WASM→JS seam instead of constructing an empty-as-success `Engine` that panics on the first `vertex_buffer()` frame (lib.rs:147/150/221). This is the lone BLOCKING finding and the only one that crashes a reachable path; the remaining five are ADVISORY craft/coverage items.

**Fidelity ledger**
- `[Fail Loud]` lib.rs:110 — **FROM TEXT**: Clean Code Ch.7, 2.pdf pp.134-145 (p.135 "Use Exceptions Rather Than Return Codes", p.142 "Don't Return Null"). (CA Ch.23 citation read at 1.pdf pp.239-242 and dropped — testability, not error-surfacing.)
- `[Test At The Boundary]` lib.rs:110/polyline.rs — **FROM TEXT**: Clean Architecture Ch.23, 1.pdf pp.241-247; Clean Code Ch.9, 2.pdf pp.154-165 (p.131-132 missing-test nudge); PRINCIPLES.md §1.
- `[Name the Combination (DRY)]` lib.rs:265 — **FROM TEXT**: Clean Code Ch.12, 2.pdf pp.202-208 (p.207 "No Duplication"); SICP §1.3, 3.pdf pp.83-88 (p.85 abstraction + appropriate-level caveat).
- `[Comment That Lies]` lib.rs:396 — **FROM CACHE**: PRINCIPLES.md §7 (Part III §7 checklist); code claims reproduced numerically against `Engine::new()`.
- `[Intention-Revealing / Searchable Names]` webgl.ts:84 — **FROM TEXT**: Clean Code Ch.2, 2.pdf pp.49-53 (printed pp.18-22: p.18 intention-revealing, p.22 searchable).
- `[Intention-Revealing / Searchable Names]` webgl.ts:216 — **FROM TEXT**: Clean Code Ch.2, 2.pdf pp.49-53 (printed p.18 name-requires-comment, p.22 searchable + single-letter-locals carve-out).

*(Dropped per adversarial verdict: §1 "polyline import path never exercised end-to-end" at lib.rs:110 — DROP: the decode/segment/integrate seam is already unit-tested in polyline.rs and track.rs, `from_polyline` is the thin Humble-Object shell CA Ch.23 endorses, and FACT A's coincident-equal-cz proof is general by design.)*
