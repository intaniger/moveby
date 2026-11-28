---
reviewer: claude (track-C)
subject: rfc-hills@9416c1d
date: 2026-06-10
verdict: SHIP WITH FIXES
paired_with: track-T pending (Tiger)
---

# Code Review — rfc-hills@9416c1d (track-C synthesis)

**Scope** — subject `rfc-hills@9416c1d`, mode `rfc`, 9 `.rs` files reviewed: `packages/wasm-engine/src/camera.rs`, `packages/wasm-engine/src/consts.rs`, `packages/wasm-engine/src/lib.rs`, `packages/wasm-engine/src/polyline.rs`, `packages/wasm-engine/src/track.rs`, `packages/wasm-engine/tests/elevation_test.rs`, `packages/wasm-engine/tests/polyline_test.rs`, `packages/wasm-engine/tests/real_world_test.rs`, `packages/wasm-engine/tests/track_test.rs`. Date 2026-06-10. Build/config excluded. `apps/web/app/page.tsx` reviewed separately (2-arg `from_polyline` wiring + velocity tweak — intentional, no finding). PDFs present (`.claude/resources/1.pdf`, `2.pdf`, `3.pdf`).

**Methodology** — Hybrid cached `PRINCIPLES.md` triage with a targeted PDF re-read of every BLOCKING/borderline finding only (Clean Code `2.pdf`, SICP `3.pdf`). Calibration per CODE_REVIEW.md Part 0: the book is the standard (existence + severity), this CLAUDE.md is the calibration baseline (what counts as a deliberate idiom here); the `AUTHOR_PROFILE.md` other-repo idiom list was NOT imported. 16 agents (9 file + 1 §8 test-seam + verifiers + synth). One candidate finding was DROPPED on adversarial re-read (real_world_test.rs §20 — its fix would erase a documented prototype-then-ship idiom and reduce coverage).

> **Note (calibration for reconcile):** none of the 6 surviving findings is in hills' *new geometry* — slope/`surface_length` integration, the dedupe-in-lockstep importer + per-edge slope, the Scope-A dash, or cz⊥y all came back clean. The findings are craft polish + Tiger's in-flight velocity tuning (`lib.rs:105-106`) + a **pre-existing** near-clip coverage gap (`camera.rs`'s cull predates hills) that the §8 whole-package test-seam surfaced.

## Findings

| Principle | Reasoning | Proposed diff |
|---|---|---|
| `[Magic Number → Named Constant]` · `[ADVISORY]` · `src/lib.rs:105` | `velocity: 16.666667` is an opaque magic number (60 km/h in m/s) — a reader cannot recover "60 km/h" from it. G25: "it is a bad idea to have raw numbers in your code... hide them behind well-named constants"; the value does NOT fall under G25's self-explanatory exception (unlike `5280`). The local baseline (`consts.rs`) names every derived constant with its derivation chain (`TAN_75_DEG`, `DASH_FULL_PERIOD`); this velocity is the outlier. Fix is a named constant mirroring that idiom — NOT a trailing comment, which Clean Code Ch.4 disfavors. FROM TEXT: Clean Code Ch.17 G25 (2.pdf p.300-301) + Ch.2 (p.41-48). Fix 1 ↓ | Fix 1 ↓ |
| `[Commented-Out Code]` · `[ADVISORY]` · `src/lib.rs:106` | `// velocity: 50.0,` is a disabled alternative value parked under the live field, with no forward-pointer. Clean Code Ch.4 ("Commented-Out Code") names this an anti-pattern — nobody dares delete it, it rots, source control already preserves it. CODE_REVIEW.md Part IV: a disabled block is a finding, only a short forward-pointer TODO is blessed; this has no pointer. §21 [GAP] (from PRINCIPLES.md). | `--- a/packages/wasm-engine/src/lib.rs`<br>`@@ -103,7 +103,6 @@`<br>`             position: 0.0,`<br>`             velocity: 16.666667,`<br>`-            // velocity: 50.0,`<br>`             samples,` |
| `[Searchable Named Constant]` · `[ADVISORY]` · `src/track.rs:111` (+ `polyline.rs:202`, `:188`) | Bare `1e-6` is the straight-vs-arc curvature threshold, hand-duplicated at `polyline.rs:202`; the two sites classify on opposite sides of the data path and agree only by manual discipline (polyline.rs:188 even carries the rot-prone note "Straight threshold matches integrate_arc (1e-6)"). Clean Code "Use Searchable Names" + G25. The fix must convert BOTH sites + retarget the comment — converting only `track.rs:111` leaves `polyline.rs:202` bare and makes the :188 comment a lie. FROM TEXT: Clean Code Ch.2 (2.pdf p.53-55) + Ch.17 G25 (p.331-332). Fix 2 ↓ | Fix 2 ↓ |
| `[DRY — Name the Combination]` · `[ADVISORY]` · `tests/polyline_test.rs:278` (+ `:339`) | Byte-identical f64 heading-sum `…match s.kind { Straight => 0.0, Arc { curvature } => curvature·length }.sum()` is re-spelled at lines 278-284 and 339-345. Clean Code DRY: a `SegmentKind` variant addition would need two edits. The third site (411-418) differs (f32, merge-conservation intent) and is correctly excluded. The file already extracts a typed accessor (line 82), confirming the shape admits a name. FROM TEXT: Clean Code Ch.3 DRY (2.pdf p.79-80) + SICP §1.3 (3.pdf p.84-86). Fix 3 ↓ | Fix 3 ↓ |
| `[Redundant Comment]` · `[ADVISORY]` · `tests/polyline_test.rs:328` | Line 328 restates the endpoint half-turn deficit (`κ₁·ds/2 = 0.00125 rad → max drift ≈ 0.075 m`) already spelled out on lines 325-326 — a strict subset, a copy-paste edit leftover. Clean Code Ch.4: a redundant comment that restates an adjacent one is noise. §21 [GAP] (from PRINCIPLES.md). | `--- a/packages/wasm-engine/tests/polyline_test.rs`<br>`@@ -325,7 +325,6 @@`<br>`         //   κ₁·ds/2 = 0.05·0.05/2 = 0.00125 rad → ... ≈ 0.075 m < 0.2 m.`<br>`         // (At ds=0.5 m the deficit would be 0.0125 rad → ~0.75 m drift...)`<br>`-        // ds=0.05 m: endpoint half-turn deficit = κ₁·ds/2 = 0.00125 rad → max drift ≈ 0.075 m.`<br>`         // f64 arithmetic in centerline_xz avoids ULP chord-inflation...` |
| `[A Design Must Be Verifiable]` · `[BLOCKING]` · `src/camera.rs:77` (+ consumer `src/lib.rs:228-240`) | The near-clip cull — `Camera::project` returns `None` when `cz < CULL_MIN_CZ`, consumed by `vertex_buffer`'s all-or-nothing quad skip — has NO test pinning the `None` outcome. **Discriminator reproduced** (per `feedback_verify_review_finding_before_fixing`): defeating the cull (`if false && cz < CULL_MIN_CZ`) leaves the entire 40-test suite green — every `project()` caller feeds in-front corners with `.expect(Some)`, and `no_empty_frames_while_on_track` only asserts non-emptiness (a garbage vertex still satisfies it). This is one of the three riskiest-geometry areas the §8 gate must cover (painter's order, **near-clip**, decode); a future change to the threshold/sign/fold could silently break near-clip with zero signal. CODE_REVIEW.md Part III §8 → BLOCKING. Fix verified: with `CULL_MIN_CZ=1e-4` and `horizontal_camera(0.0)` (eye at z=0, forward +Z, so `cz == world.z`), the proposed test passes with the cull and fails without it. FROM TEXT: Clean Code Ch.12 "Runs All the Tests" (2.pdf p.172/202-207) + PRINCIPLES.md §8. Fix 4 ↓ | Fix 4 ↓ |

### Fix 1 — lib.rs:105 magic number → named constant (G25 + consts.rs idiom)
```diff
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@
+/// Initial vehicle speed. Named with its derivation (km/h → m/s) per the consts.rs idiom.
+pub const INITIAL_SPEED_KMH: f32 = 60.0;
+pub const INITIAL_SPEED_MPS: f32 = INITIAL_SPEED_KMH / 3.6; // 16.666667
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ -103,7 +103,7 @@
         Ok(Engine {
             position: 0.0,
-            velocity: 16.666667,
+            velocity: INITIAL_SPEED_MPS,
             samples,
         })
```

### Fix 2 — track.rs:111 + polyline.rs shared searchable threshold (whole fix, both sites)
```diff
--- a/packages/wasm-engine/src/track.rs
+++ b/packages/wasm-engine/src/track.rs
@@
+/// Curvature (κ) at or below which a segment is treated as straight: the closed-form arc
+/// divisor `1/k` is degenerate near k=0, so `integrate_arc` falls back to the straight-line
+/// limit. `xz_to_segments` (polyline.rs) classifies edges against this SAME const — never
+/// re-spell `1e-6`, so the two sites can never silently diverge.
+pub const STRAIGHT_CURVATURE_EPSILON: f32 = 1e-6;
+
@@ pub fn integrate_arc(...)
-    if k.abs() < 1e-6 {
+    if k.abs() < STRAIGHT_CURVATURE_EPSILON {
--- a/packages/wasm-engine/src/polyline.rs
+++ b/packages/wasm-engine/src/polyline.rs
@@ -188
-        // Straight threshold matches integrate_arc (1e-6)
+        // Straight threshold = track::STRAIGHT_CURVATURE_EPSILON (shared with integrate_arc)
@@ -202
-    if kappa.abs() < 1e-6 {
+    if kappa.abs() < crate::track::STRAIGHT_CURVATURE_EPSILON {
```

### Fix 3 — polyline_test.rs hoist Σκ·L into a named helper
```diff
--- a/packages/wasm-engine/tests/polyline_test.rs
+++ b/packages/wasm-engine/tests/polyline_test.rs
@@ after centerline_xz
+// Total heading change Σ κ_i·L_i over a track, in radians (f64 for the reconstruction tests).
+// A Straight contributes 0; an Arc contributes curvature·length.
+fn total_turn(segments: &[TrackSegment]) -> f64 {
+    segments
+        .iter()
+        .map(|s| match s.kind {
+            SegmentKind::Straight => 0.0_f64,
+            SegmentKind::Arc { curvature } => curvature as f64 * s.length as f64,
+        })
+        .sum()
+}
@@ curvature_recovers_circle_radius (was 278-284)
-        let total_turn: f64 = segments.iter().map(|s| match s.kind { ... }).sum();
+        let total_turn = total_turn(&segments);
@@ round_trips_engine_track (was 339-345)
-        let recovered_heading: f64 = recovered.iter().map(|s| match s.kind { ... }).sum();
+        let recovered_heading = total_turn(&recovered);
```

### Fix 4 — add the missing near-clip coverage test (closes the §8 gate gap)
```diff
--- a/packages/wasm-engine/tests/elevation_test.rs
+++ b/packages/wasm-engine/tests/elevation_test.rs
@@
+#[test]
+fn project_culls_points_at_or_behind_the_camera() {
+    // Near-clip guard (§8 riskiest geometry): a point at/behind the eye (cz <= 0) must cull,
+    // returning None rather than projecting to a garbage/huge NDC scale that would tear the
+    // road. Without this assertion the whole suite stays green even if the cull is deleted.
+    let cam = horizontal_camera(0.0); // forward = +Z, eye at (0, CAMERA_HEIGHT, 0)
+    assert!(cam.project(Vec3 { x: 0.0, y: 0.0, z: -10.0 }).is_none(),
+        "a point behind the camera (cz<0) must cull");
+    assert!(cam.project(Vec3 { x: 0.0, y: 0.0, z: 0.0 }).is_none(),
+        "a point in the camera plane (cz=0) must cull");
+    assert!(cam.project(Vec3 { x: 0.0, y: 0.0, z: 10.0 }).is_some(),
+        "a point clearly in front must still project");
+}
```
*(An optional consumer-half test — asserting `vertex_buffer`'s all-or-nothing skip drops a quad when a far corner wraps behind the camera on a sharp κ arc — is left to implementation; the `project()`-level test above is proven sufficient to close the gap.)*

## Verdict

**SHIP WITH FIXES.** Single most important fix: **Fix 4** — add `project_culls_points_at_or_behind_the_camera` to `elevation_test.rs`. It is the lone BLOCKING finding: the near-clip cull (one of the three riskiest-geometry areas §8 must cover) currently has zero test signal — defeating it leaves all 40 tests green — so any future edit to its threshold or sign could silently tear the road. The five ADVISORY items (magic constant, commented-out value, shared curvature epsilon, DRY helper, redundant comment) are craft polish and may batch behind it.

## Fidelity ledger

- **lib.rs:105 — Magic Number → Named Constant** — FROM TEXT: Clean Code Ch.17 G25 (2.pdf p.300-301) + Ch.2 Meaningful Names (p.41-48).
- **lib.rs:106 — Commented-Out Code** — FROM CACHE: PRINCIPLES.md §21 + CODE_REVIEW.md Part IV calibration (no verdict; ADVISORY).
- **track.rs:111 — Searchable Named Constant** — FROM TEXT: Clean Code Ch.2 "Use Searchable Names" (2.pdf p.53-55) + Ch.17 G25 (p.331-332).
- **polyline_test.rs:278 — DRY / Name the Combination** — FROM TEXT: Clean Code Ch.3 DRY (2.pdf p.79-80) + SICP §1.3 (3.pdf p.84-86).
- **polyline_test.rs:328 — Redundant Comment** — FROM CACHE: PRINCIPLES.md §21 (no verdict; ADVISORY).
- **camera.rs:77 — A Design Must Be Verifiable** — FROM TEXT: Clean Code Ch.12 "Runs All the Tests" (2.pdf p.172, body 202-207) + PRINCIPLES.md §8 (L206-227).

*Dropped on adversarial re-read: §20 DRY at `real_world_test.rs:79-114` — line 160 documents the inline re-derivation as a deliberate prototype-then-ship idiom (calibration baseline), and the duplicated results feed only `println!` (no assert ⇒ no drift hazard), so the proposed fix would erase test 1's independence and reduce coverage. Not squarely book-supported → DROP.*

---

*This is the track-C producer report (CODE_REVIEW.md Part I). It HALTS here — no reconcile/adjudicate/settle. The `M_review` join `(C, T)` awaits Tiger's independent track-T; per CODE_REVIEW.md I.2h, track-T is Tiger's (no voice-over, no premature settle). Hold at `(C, ¬T)`.*
