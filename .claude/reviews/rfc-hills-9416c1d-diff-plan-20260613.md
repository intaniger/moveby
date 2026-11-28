---
artifact: diff-plan (M_review `settle`, CODE_REVIEW.md I.2e)
subject: rfc-hills@9416c1d
date: 2026-06-13
reconciles: rfc-hills-9416c1d-claude-20260610.md (track-C) × rfc-hills-9416c1d-tiger-20260610.md (track-T, `t` fired 2026-06-13)
status: APPLIED to the working tree 2026-06-13 (Tiger approved the plan; velocity left unfixed per his ruling) — uncommitted, awaiting T9 `approve`
applies_to: the MAIN working tree (the 9416c1d review worktree was removed at session close)
---

> **APPLIED 2026-06-13.** Group ① is on the working tree (uncommitted). Gate: **48/48** `cargo test`
> (46→48), 0 new clippy warnings (the 1 `real_world:86 map_or` is depth-test's co-resident),
> page.tsx typechecks clean, and the **T-1 mutation kill** passed (defeating `camera.rs:77` reds only
> `cull_outcome_is_elevation_blind_on_both_sides_of_the_fence`, then restored). **Velocity (§3) left
> as-is** per Tiger ("leave a little mess") → ②.2 Part IV do-not-flag written instead. ②.1 feedback
> file + MEMORY.md pointer + this index row written. This file is the **trace artifact for T9**.

# Diff plan — rfc-hills@9416c1d (reconcile → adjudicate → settle)

## 0. What this is, and the one scoping ruling that shaped it

The join `(C, T)` is satisfied (Tiger fired `t` 2026-06-13). This is the `reconcile → settle`
artifact: the two review files bucketed (I.2c), then emitted as a grouped **①-fixes / ②-calibration**
`git diff` for Tiger to read **before** anything touches the tree.

**The tree has moved 3 commits + 1 uncommitted flip since the reviewed commit `9416c1d`:**

| commit | what landed | bearing on this plan |
|---|---|---|
| `196c506` soft-hills (slope-ramp) | rewrote the elevation pipeline: per-vertex **secant** tangents + `slope_rate`; the single per-edge `Option`-slope T-6/T-7 targeted is **gone** | T-3/T-6/T-7 must be **re-derived against live code**, not applied as staked |
| `fe81149` zero-copy | `fill_and_view`, `emit_into` hoist | relocated T-4's comment (`vertex_buffer`→`emit_into`), now lib.rs:300 |
| `4950d58` zero-realloc | `max_window_floats`, `vbuf` | no overlap with these fixes |
| working tree (uncommitted) | `velocity` flipped to `40.0` active, `// 16.666667` parked | the live state of the velocity finding |

**Scoping — Tiger's ruling (2026-06-13):** *"Reviews given here should not be deferred to upcoming
review. It should be applied NOW… but if there any hazard feel free to objection."* An earlier draft
of this plan proposed deferring the elevation-pipeline fixes (T-3/T-6/T-7) and velocity to the
slope-ramp review, because their target code is now slope-ramp's changeset. **Tiger overrode that** —
everything here is applied now. The re-derivation that the override requires is exactly what the
plan-before-apply gate exists for: the diffs below are against **live code**, and Tiger reads them
before they land. Two honest **objections** are raised inline (velocity §4; the slope-ramp overlap
§6) per his invitation — neither is a code hazard, both are his call.

**Live baseline (this tree, not the stale "40"):** `cargo test` = **46 passed, 0 failed** across 8
binaries (lib 0, depth_test 2, elevation_test 2, lib_test 7, polyline_test 21, real_world 2, track 12).
This plan adds **2 tests → 48** and changes **0 behavior on valid input** (verified per-fix below).

---

## 1. Reconcile — buckets (I.2c)

| Finding(s) | Bucket | Authority | Disposition (rebased to live tree) |
|---|---|---|---|
| **T-1** ⊇ **Fix 4** — near-clip cull test | both flagged | — | confirmed → **①.1**. T-1 *subsumes* Fix 4 (its 3 Some/None asserts are T-1's `h=0` row) and adds the elevation dimension → the untested half of hills §3's cz⊥cull claim. One test. |
| **T-4** — stale `y=0` comment | only Tiger | Tiger = ground truth | calibration-gap (§21 track-C missed) → **①.2** |
| **Fix 2** — κ-epsilon name | only Claude | Tiger adjudicates | real miss (book-backed §18) → **①.3**. Cross-confirmed: slope-ramp track-C explicitly cedes the κ sites to "hills' Fix 2". |
| **Fix 3** — test DRY (Σκ·L) | only Claude | Tiger adjudicates | real miss (§20) → **①.4** |
| **Fix 5** — redundant comment | only Claude | Tiger adjudicates | real miss (§21) → **①.5** |
| **T-6** — canonicalize optionality | only Tiger | Tiger = ground truth | calibration-gap → **①.6** (re-derived onto the secant code) |
| **T-7** — drop the `1e-9` guards | only Tiger | Tiger = ground truth | calibration-gap → **①.7** (now **4** guards, not 1) |
| **T-3** — fail loud on mismatch | only Tiger | Tiger = ground truth | calibration-gap (§7) → **①.8** (layers on T-6) |
| **Velocity** (Fix 1 + commented-out) | only Claude (Tiger *removed* his T-2) | **Tiger adjudicates** | **§4 — objection: recommend Part IV harvest, not a fix.** A live dev-toggle. |

Numbering gaps (T-2, T-5) are deliberate — Tiger removed them; no renumber
([[feedback-renumber-grep-all-refs]]).

---

## Group ① — source fixes + test additions

> Apply order: **①.6 (T-6) → {①.7 (T-7), ①.8 (T-3)}** (both layer on T-6's signatures); **①.1–①.5
> independent**. ①.3 (Fix 2) and ①.6/①.7 both edit `polyline.rs` Stage 4a — shown combined there.

### ①.1 — T-1 ⊇ Fix 4: pin the near-clip cull, elevation-blind on both sides (BLOCKING)

The lone BLOCKING item. Test-only — the cull (`camera.rs:77`) is correct, it just has no watcher:
defeating it (`if false && cz < CULL_MIN_CZ`) leaves all 46 green (reproduced). `horizontal_camera`,
`Vec3`, `Camera` already live in this file. `CULL_MIN_CZ = 1e-4 > 0`, so `cz = 0` culls.

```diff
--- a/packages/wasm-engine/tests/elevation_test.rs
+++ b/packages/wasm-engine/tests/elevation_test.rs
@@ (append after camera_rides_the_road_elevation)
+
+#[test]
+fn cull_outcome_is_elevation_blind_on_both_sides_of_the_fence() {
+    // The missing half of hills §3 (T-1, subsumes track-C Fix 4): elevation can neither RESCUE a
+    // culled point nor CULL a visible one. θ = 0 ⇒ the camera looks down +Z from the origin, so
+    // cz = world.z — the fence sits at z = CULL_MIN_CZ, readable at a glance. h = 0.0 is the flat
+    // baseline (Fix 4's cases); the other elevations are the dimension Fix 4 never exercised.
+    let cam = horizontal_camera(0.0);
+
+    for &h in &[-5.0_f32, 0.0, 3.0, 12.0] {
+        // BEHIND the eye, and IN the camera plane: the cull fires — at any elevation.
+        assert!(
+            cam.project(Vec3 { x: 2.0, y: h, z: -10.0 }).is_none(),
+            "behind the camera (cz = -10) must cull at y = {h}"
+        );
+        assert!(
+            cam.project(Vec3 { x: 2.0, y: h, z: 0.0 }).is_none(),
+            "in the camera plane (cz = 0 < CULL_MIN_CZ) must cull at y = {h}"
+        );
+        // IN FRONT: projects — at any elevation.
+        assert!(
+            cam.project(Vec3 { x: 2.0, y: h, z: 10.0 }).is_some(),
+            "in front (cz = 10) must project at y = {h}"
+        );
+    }
+}
```

**Acceptance:** apply → mutate `camera.rs:77` to `if false && cz < CULL_MIN_CZ` → **only** this test
goes red → restore → 48/48 green.

### ①.2 — T-4: retarget the stale flat-road comment (lib.rs:300)

`edge()` now returns `y: self.center.y` (track.rs:92), so the corners carry the centreline's
elevation — the comment asserts the opposite of the code it heads (Core Principle 2 allergen). The
line relocated `vertex_buffer`→`emit_into` (zero-copy), now at lib.rs:300.

```diff
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ -300 (inside emit_into)
-            // 4 world-space corners of this strip's road surface (y = 0: road is flat).
+            // 4 world-space corners of this strip's road surface — each corner inherits the
+            // centreline's elevation via edge() (cross-section stays horizontal: no banking, a Non-goal).
```

### ①.3 — Fix 2: name the κ straight-threshold (`STRAIGHT_CURVATURE_EPSILON`)

Bare `1e-6` is the κ straight-vs-arc threshold, hand-duplicated at `track.rs:112` and
`polyline.rs:229` (the `:216` comment even claims the match by hand). §18 / Clean Code Ch.2 "Use
Searchable Names". **Home = `consts.rs`** (where constants live, and where slope-ramp's sibling
`RAMP_EPSILON` will land — its doc cannot reference that const yet, it is not on this tree). **Scope:
the two κ sites only** — `track.rs:155`'s `r.abs() > 1e-6` is a *different* (slope-rate) epsilon and
is slope-ramp's `RAMP_EPSILON`; not touched here.

```diff
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@ -7,6 +7,12 @@ pub const SEGMENT_LENGTH: f32 = 0.5;
 pub const SEGMENT_LENGTH: f32 = 0.5;
+
+/// Curvature κ at or below which a segment is treated as straight: `integrate_arc`'s closed-form arc
+/// divisor `1/k` is degenerate near k = 0, so it falls back to the straight-line limit. The importer
+/// (`xz_to_segments`) classifies edges against this SAME constant, so the two can never silently
+/// diverge — the bare `1e-6` was hand-duplicated across the data path and agreed only by discipline.
+pub const STRAIGHT_CURVATURE_EPSILON: f32 = 1e-6;
```
```diff
--- a/packages/wasm-engine/src/track.rs
+++ b/packages/wasm-engine/src/track.rs
@@ -112 (integrate_arc)
-    if k.abs() < 1e-6 {
+    if k.abs() < crate::consts::STRAIGHT_CURVATURE_EPSILON {
```
The `polyline.rs:216` comment + `:229` test are folded into ①.6/①.7's Stage-4a block below (same
lines), to keep one coherent diff per region.

### ①.4 — Fix 3: hoist the Σκ·L heading sum into `total_turn` (§20 DRY)

Byte-identical f64 `match s.kind { Straight => 0.0, Arc{κ} => κ·L }.sum()` re-spelled at
`polyline_test.rs:279` and `:342`. The f32 merge-conservation sum (`:419`) differs intentionally —
excluded. Helper goes with the other free helpers (reached by `use super::*`).

```diff
--- a/packages/wasm-engine/tests/polyline_test.rs
+++ b/packages/wasm-engine/tests/polyline_test.rs
@@ (after assert_profile, before `mod tests {`)
+// Total heading change Σ κ_i·L_i over a track, in radians (f64, for the reconstruction tests). A
+// Straight contributes 0; an Arc contributes curvature·length. Hoisted from two byte-identical inline
+// sums so a SegmentKind change touches one place. (Stage-4b's f32 merge-conservation sum is NOT this —
+// it sums in f32 to mirror the merge's own arithmetic.)
+fn total_turn(segments: &[TrackSegment]) -> f64 {
+    segments
+        .iter()
+        .map(|s| match s.kind {
+            SegmentKind::Straight => 0.0_f64,
+            SegmentKind::Arc { curvature } => curvature as f64 * s.length as f64,
+        })
+        .sum()
+}
+
 mod tests {
@@ -279,7 +... (curvature_recovers_circle_radius)
-        // Heading conservation: Σ κ_i·L_i must equal π/2 (quarter circle).
-        let total_turn: f64 = segments
-            .iter()
-            .map(|s| match s.kind {
-                SegmentKind::Straight => 0.0_f64,
-                SegmentKind::Arc { curvature } => curvature as f64 * s.length as f64,
-            })
-            .sum();
+        // Heading conservation: Σ κ_i·L_i must equal π/2 (quarter circle).
+        let total_turn = total_turn(&segments);
@@ -342,7 +... (round_trips_engine_track)
-        let recovered_heading: f64 = recovered
-            .iter()
-            .map(|s| match s.kind {
-                SegmentKind::Straight => 0.0_f64,
-                SegmentKind::Arc { curvature } => curvature as f64 * s.length as f64,
-            })
-            .sum();
+        let recovered_heading = total_turn(&recovered);
```
*(The `let total_turn = total_turn(&segments)` shadow is legal Rust — RHS resolves the fn, then binds
the local; downstream `total_turn`/`recovered_heading` uses are unchanged.)*

### ①.5 — Fix 5: delete the redundant comment (polyline_test.rs:331)

Line 331 restates the deficit already spelled out on 328–329 (a strict subset, a copy-paste
leftover). §21.

```diff
--- a/packages/wasm-engine/tests/polyline_test.rs
+++ b/packages/wasm-engine/tests/polyline_test.rs
@@ -328,5 +328,4 @@ (round_trips_engine_track)
         // ds=0.05 m: at endpoint edges the half-turn effect gives a heading deficit of
         // κ₁·ds/2 = 0.05·0.05/2 = 0.00125 rad → max lateral drift ≈ 0.00125·60 ≈ 0.075 m < 0.2 m.
         // (At ds=0.5 m the deficit would be 0.0125 rad → ~0.75 m drift, exceeding threshold.)
-        // ds=0.05 m: endpoint half-turn deficit = κ₁·ds/2 = 0.00125 rad → max drift ≈ 0.075 m.
         // f64 arithmetic in centerline_xz avoids ULP chord-inflation (f32 at x≈20 m has
```

### ①.6 — T-6: canonicalize the elevation channel at the boundary (re-derived onto the secant code)

> **Re-derivation note.** T-6 was staked against `9416c1d`'s single per-edge `match elevs { Some(e)
> if lengths[i] > 1e-9 => (e[i+1]-e[i])/L }` — code slope-ramp **replaced** with per-vertex secants.
> The T-6 finding text ("a per-edge `match elevs` re-asked 4438×") describes a structure that no
> longer exists. T-6's **intent** survives cleanly: optionality is a *boundary* fact, not a
> per-layer fact. Applied to live code, the `Option` collapses out of `dedupe` and `xz_to_segments`;
> the secant math is **byte-for-byte preserved** (only `e` → `elevs`, no `None` arm). The boundary
> canonicalization is **superseded by ①.8 (T-3)** — shown there, not here.

**`dedupe`: two arms → one zipped loop; `Option` gone; doc retargeted.**
```diff
--- a/packages/wasm-engine/src/polyline.rs
+++ b/packages/wasm-engine/src/polyline.rs
@@ -116,34 +... (dedupe)
-// Drop consecutive duplicate points (a zero-length edge produces κ = Δθ/(2·0) = ±∞), carrying the
-// OPTIONAL elevation channel in LOCKSTEP: `zip` pairs each point with its elevation, so dropping a
-// coincident point drops that point's elevation WITH it — the two stay 1:1 by construction. This is
-// the importer's chief hazard: elevation is indexed by ORIGINAL (pre-dedupe) vertex, so any drift
-// attaches slopes to the wrong edges. Elevation must be 1:1 with the pre-dedupe points; a mismatched
-// channel (a malformed build-time input) falls back to a flat road rather than silently misalign.
-// `pub` SOLELY so the separate test crate can exercise the lockstep-drop path directly.
-pub fn dedupe(pts: Vec<(f64, f64)>, elevs: Option<Vec<f32>>) -> (Vec<(f64, f64)>, Option<Vec<f32>>) {
-    let fresh = |last: Option<&(f64, f64)>, p: &(f64, f64)| {
-        last.is_none_or(|l| (l.0 - p.0).hypot(l.1 - p.1) >= 1e-9)
-    };
-    let mut out_p: Vec<(f64, f64)> = Vec::with_capacity(pts.len());
-
-    match elevs.filter(|e| e.len() == pts.len()) {
-        Some(elevs) => {
-            let mut out_e: Vec<f32> = Vec::with_capacity(elevs.len());
-            for (p, e) in pts.into_iter().zip(elevs) {
-                if fresh(out_p.last(), &p) {
-                    out_p.push(p);
-                    out_e.push(e); // lockstep: kept only when its point is kept
-                }
-            }
-            (out_p, Some(out_e))
-        }
-        None => {
-            for p in pts {
-                if fresh(out_p.last(), &p) {
-                    out_p.push(p);
-                }
-            }
-            (out_p, None)
-        }
-    }
-}
+// Drop consecutive duplicate points (a zero-length edge produces κ = Δθ/(2·0) = ±∞; the slope
+// secants in xz_to_segments divide by edge length too — division-safety is THIS function's contract,
+// it owns the debug_assert! there). The elevation channel rides in LOCKSTEP: `zip` pairs each point
+// with its elevation, so dropping a coincident point drops that point's elevation WITH it — the two
+// stay 1:1 by construction. This is the importer's chief hazard: elevation is indexed by ORIGINAL
+// (pre-dedupe) vertex, so any drift attaches slopes to the wrong edges. The channel is always present
+// and already 1:1 here — the boundary (encoded_to_segments) canonicalizes absent → a level profile
+// and REJECTS a length-mismatched channel, so no Option/length check survives at this layer.
+// `pub` SOLELY so the separate test crate can exercise the lockstep-drop path directly.
+pub fn dedupe(pts: Vec<(f64, f64)>, elevs: Vec<f32>) -> (Vec<(f64, f64)>, Vec<f32>) {
+    let mut out_p: Vec<(f64, f64)> = Vec::with_capacity(pts.len());
+    let mut out_e: Vec<f32> = Vec::with_capacity(elevs.len());
+    for (p, e) in pts.into_iter().zip(elevs) {
+        if out_p.last().is_none_or(|l| (l.0 - p.0).hypot(l.1 - p.1) >= 1e-9) {
+            out_p.push(p);
+            out_e.push(e); // lockstep: kept only when its point is kept
+        }
+    }
+    (out_p, out_e)
+}
```

**`xz_to_segments`: signature `Option<&[f32]>` → `&[f32]`; entry contract; Stage 3b `None`-arm gone.**
(The Stage-2 `debug_assert!` and Stage-4a guard-drop are ①.7; the κ-epsilon is ①.3 — all in the same
hunks, shown once in ①.7 to avoid a split diff.)
```diff
@@ -166,3 +... (xz_to_segments entry)
-pub fn xz_to_segments(pts: &[(f64, f64)], elevs: Option<&[f32]>) -> Vec<TrackSegment> {
+pub fn xz_to_segments(pts: &[(f64, f64)], elevs: &[f32]) -> Vec<TrackSegment> {
+    debug_assert_eq!(
+        elevs.len(),
+        pts.len(),
+        "one elevation per vertex (dedupe keeps them 1:1; the boundary rejects a mismatch)"
+    );
     if pts.len() < 2 {
         return Vec::new();
     }
```

### ①.7 — T-7: drop the four `1e-9` guards; assert the shared contract once (layers on ①.6)

> **Re-derivation note.** T-7 was staked on hills' **single** guard. slope-ramp's secant code now has
> **four** divisions by an edge length — `g[0]/lengths[0]`, `g[n-1]/lengths[n-2]`, `g[j]/span`,
> `slope_rate/lengths[i]` — each guarded. `dedupe` guarantees every `lengths[i] ≥ 1e-9 > 0`, so all
> four guards are redundant exactly as the original was; κ (one line up) already divides unguarded.
> T-7 generalizes cleanly: one `debug_assert!` after Stage 2 owns all four (and `span` = sum of two
> positives is *more* obviously safe). No test feeds un-deduped points to this `pub` seam (checked).

This hunk also carries **①.3's** `polyline.rs` half (the κ-epsilon at the Stage-4a `kappa.abs()` test
+ its `:216` comment).
```diff
@@ -180,0 +... (after Stage 2 fills `lengths`)
+    // Division-safety contract (T-7): κ (Stage 4a), the per-vertex secants (Stage 3b), AND slope_rate
+    // all divide by an edge length. The OWNER of "lengths are non-zero" is dedupe (its doc comment).
+    // Checked once, here, where the only possible violator is a test driving this pub seam with
+    // un-deduped points — debug builds only, compiled out of the shipped WASM (κ already trusts it).
+    debug_assert!(
+        lengths.iter().all(|&l| l > 0.0),
+        "zero-length edge: pts must be deduped (κ, the secants, and slope_rate all divide by L)"
+    );
@@ -188,27 +... (Stage 3b — drop the None arm AND the three secant guards)
-    let tangents: Vec<f64> = match elevs {
-        None => vec![0.0; n],
-        Some(e) => {
-            let mut g = vec![0.0_f64; n];
-            if lengths[0] > 1e-9 {
-                g[0] = (e[1] - e[0]) as f64 / lengths[0]; // first vertex: its one forward edge's slope
-            }
-            if lengths[n - 2] > 1e-9 {
-                g[n - 1] = (e[n - 1] - e[n - 2]) as f64 / lengths[n - 2]; // last vertex: its one edge
-            }
-            for j in 1..n - 1 {
-                let span = lengths[j - 1] + lengths[j];
-                if span > 1e-9 {
-                    g[j] = (e[j + 1] - e[j - 1]) as f64 / span; // secant through both neighbours
-                }
-            }
-            g
-        }
-    };
+    // An absent or mismatched channel never reaches here — the boundary (encoded_to_segments)
+    // canonicalizes absent → all-zero elevations (⇒ every ḡ = 0 ⇒ slope = slope_rate = 0, the flat
+    // road, hills-identical) and rejects a mismatch. Guards dropped: dedupe guarantees lengths > 0
+    // (asserted above), exactly the postcondition κ already trusts.
+    let mut tangents = vec![0.0_f64; n];
+    tangents[0] = (elevs[1] - elevs[0]) as f64 / lengths[0]; // first vertex: its one forward edge's slope
+    tangents[n - 1] = (elevs[n - 1] - elevs[n - 2]) as f64 / lengths[n - 2]; // last vertex: its one edge
+    for j in 1..n - 1 {
+        let span = lengths[j - 1] + lengths[j];
+        tangents[j] = (elevs[j + 1] - elevs[j - 1]) as f64 / span; // secant through both neighbours
+    }
@@ -216,25 +... (Stage 4a — κ-epsilon name [①.3] + slope_rate guard drop [T-7])
-    // Stage 4a: one segment per edge. Straight threshold matches integrate_arc (1e-6).
+    // Stage 4a: one segment per edge. Straight threshold = consts::STRAIGHT_CURVATURE_EPSILON
+    // (the SAME constant integrate_arc uses — never re-spell the bare literal).
     (0..n - 1)
         .map(|i| {
             let kappa = (turns[i] + turns[i + 1]) / (2.0 * lengths[i]);
-            // Construction A: edge i ramps slope from ḡ_i (start) to ḡ_{i+1} (end) over its length.
+            // Construction A: edge i ramps slope from ḡ_i (start) to ḡ_{i+1} (end) over its length.
+            // slope_rate divides by lengths[i] UNGUARDED — exactly as κ does one line up; dedupe's
+            // postcondition (asserted after Stage 2) makes both safe.
             let slope = tangents[i] as f32;
-            let slope_rate = if lengths[i] > 1e-9 {
-                ((tangents[i + 1] - tangents[i]) / lengths[i]) as f32
-            } else {
-                0.0
-            };
+            let slope_rate = ((tangents[i + 1] - tangents[i]) / lengths[i]) as f32;
             TrackSegment {
                 length: lengths[i] as f32,
-                kind: if kappa.abs() < 1e-6 {
+                kind: if kappa.abs() < crate::consts::STRAIGHT_CURVATURE_EPSILON {
                     SegmentKind::Straight
                 } else {
                     SegmentKind::Arc {
                         curvature: kappa as f32,
                     }
                 },
                 slope,
                 slope_rate,
             }
         })
         .collect()
```

### ①.8 — T-3: fail loud on a misaligned channel (Tiger settled variant (a); layers on ①.6)

A present-but-length-mismatched channel becomes an explicit `Result`, not a silent flatten — matching
`from_polyline`'s existing loud-rejection of empty/truncated polylines (§7). **Tiger's two rulings:**
(1) the seam speaks a **short stable code** (`ELEV_MISMATCH`) — no `format!`, no English prose in the
`.wasm`; the JS binding translates; (2) **WASM never calls the console** — variant (b) warn+degrade
rejected *as a class*. This **supersedes ①.6's** boundary canonicalization (the `match` below is the
one boundary decision).

**`polyline.rs` — the typed error + the three-case boundary:**
```diff
@@ -243,12 +... (encoded_to_segments)
+/// A present-but-misaligned elevation channel (`vertices ≠ elevations`). Surfaced explicitly — never
+/// silently misaligned, never silently flattened. Carries the counts for tests/diagnostics; only a
+/// short STABLE code crosses the WASM→JS boundary (lib.rs), never these numbers or any English prose.
+#[derive(Debug)]
+pub struct ElevationMismatch {
+    pub vertices: usize,
+    pub elevations: usize,
+}
+
-// Public entry point. `encoded_elevation` is the OPTIONAL elevation channel (one varint per polyline
-// vertex, Mode-1 positional); `None` reproduces the flat road, byte-identical to before hills.
-pub fn encoded_to_segments(encoded: &str, encoded_elevation: Option<&str>) -> Vec<TrackSegment> {
-    let latlng = decode(encoded);
-    if latlng.len() < 2 {
-        return Vec::new();
-    }
-    // One elevation per PRE-dedupe vertex, decoded to absolute metres; deduped in lockstep with xz.
-    let elevs = encoded_elevation.map(decode_elevation);
-    let (xz, elevs) = dedupe(project_enu(&latlng), elevs);
-    xz_to_segments(&xz, elevs.as_deref())
-}
+// Public entry point. `encoded_elevation` is the OPTIONAL channel (one varint per polyline vertex,
+// Mode-1 positional). The optionality AND the validity decision are resolved HERE, once: absent → a
+// LEVEL profile (one 0.0 per vertex, today's flat road); present + 1:1 → use it; present + mismatched
+// → Err (a malformed build-time input, surfaced not silently flattened). Downstream there is no
+// "no elevation" case and no length check — the flat road falls out of the arithmetic (Δe = 0 ⇒
+// slope = 0), not a branch.
+pub fn encoded_to_segments(
+    encoded: &str,
+    encoded_elevation: Option<&str>,
+) -> Result<Vec<TrackSegment>, ElevationMismatch> {
+    let latlng = decode(encoded);
+    if latlng.len() < 2 {
+        return Ok(Vec::new());
+    }
+    let elevs = match encoded_elevation.map(decode_elevation) {
+        None => vec![0.0; latlng.len()],
+        Some(e) if e.len() == latlng.len() => e,
+        Some(e) => {
+            return Err(ElevationMismatch {
+                vertices: latlng.len(),
+                elevations: e.len(),
+            });
+        }
+    };
+    let (xz, elevs) = dedupe(project_enu(&latlng), elevs);
+    Ok(xz_to_segments(&xz, &elevs))
+}
```

**`lib.rs` — `from_polyline` maps the err to the stable code:**
```diff
@@ -121,8 +... (from_polyline doc — add the ELEV_MISMATCH path)
     /// when the polyline decodes to no usable track (empty / truncated / <2 distinct points),
     /// instead of building an empty Engine that panics on the first `vertex_buffer()` frame
     /// (sample() underflows on an empty table).
+    /// Also rejects (Err "ELEV_MISMATCH") a present-but-length-mismatched elevation channel —
+    /// surfaced on the developer's first page load, never silently flattened to a wrong-edge road.
@@ -133 (from_polyline body)
-        let segments = polyline::encoded_to_segments(encoded, encoded_elevation.as_deref());
+        // Short STABLE code across the seam (Tiger ruling): no prose, no format! in the shipped
+        // .wasm; the JS binding translates the code to a human message (apps/web, ①.8b).
+        let segments = polyline::encoded_to_segments(encoded, encoded_elevation.as_deref())
+            .map_err(|_| JsError::new("ELEV_MISMATCH"))?;
```

**Test churn (the `Result` + `&[f32]` shapes) + the new pin test:**
```diff
--- a/packages/wasm-engine/tests/polyline_test.rs
@@ -217  assert!(encoded_to_segments("", None).is_empty());
+       assert!(encoded_to_segments("", None).unwrap().is_empty());
@@ -276  let segments = xz_to_segments(&pts, None);
+       let segments = xz_to_segments(&pts, &vec![0.0; pts.len()]);
@@ -338  let recovered = xz_to_segments(&pts, None);
+       let recovered = xz_to_segments(&pts, &vec![0.0; pts.len()]);
@@ -464  let segments = encoded_to_segments(HIGHWAY_101_ENCODED, None);
+       let segments = encoded_to_segments(HIGHWAY_101_ENCODED, None).unwrap();
@@ -599  let segs = xz_to_segments(&pts, Some(&elevs));
+       let segs = xz_to_segments(&pts, &elevs);
@@ -631  let segs = xz_to_segments(&pts, None);                 // xz_to_segments_with_no_elevation_is_flat
+       let segs = xz_to_segments(&pts, &vec![0.0; pts.len()]); // (now: all-LEVEL elevation → flat; see note)
@@ -645  let segs = xz_to_segments(&pts, Some(&elevs));
+       let segs = xz_to_segments(&pts, &elevs);
@@ -661  let (dp, de) = dedupe(pts, Some(elevs));
+       let (dp, de) = dedupe(pts, elevs);
@@ -669  Some(vec![0.0, 5.0, 7.0]),
+       vec![0.0, 5.0, 7.0],
--- a/packages/wasm-engine/tests/real_world_test.rs
@@ -164  let segs = encoded_to_segments(POLYLINE.trim(), Some(ELEVATION.trim()));
+       let segs = encoded_to_segments(POLYLINE.trim(), Some(ELEVATION.trim())).unwrap();
```
```diff
--- a/packages/wasm-engine/tests/polyline_test.rs
+++ (append in the elevation section, after dedupe_drops_elevation_in_lockstep_with_its_point)
+    #[test]
+    fn mismatched_elevation_channel_is_surfaced_not_silently_flattened() {
+        // T-3 (fail loud, §7): a present-but-misaligned channel is REPORTED, never silently flattened
+        // to a wrong-edge road. The 3-point algorithm-example polyline + the 4-value conformance
+        // channel mismatch (3 ≠ 4) → Err with the counts (the JS seam maps this to "ELEV_MISMATCH").
+        let err = encoded_to_segments("_p~iF~ps|U_ulLnnqC_mqNvxq`@", Some(CONFORMANCE_STRING))
+            .expect_err("a present-but-misaligned channel must be reported, never silently flattened");
+        assert_eq!((err.vertices, err.elevations), (3, 4));
+    }
```
*Note (test churn): `xz_to_segments_with_no_elevation_is_flat` (line 627) now passes an all-zero
channel instead of `None` — its assertion (flat) still holds and is still meaningful (all-level ⇒
flat), but its name now reads slightly off ("no_elevation" became "all-level"). Left as-is to keep
this diff mechanical; flagged for Tiger to rename if he wishes. This test is slope-ramp-introduced —
see §6.*

### ①.8b — T-3 JS binding (apps/web — cross-package, separable)

Load-bearing for Tiger's "JS owns presentation" ruling: without it a mismatch logs the raw
`ELEV_MISMATCH` code. `apps/web` was **outside** the wasm-engine review scope, and the Rust side
(①.8) is correct on its own (raw code in console still beats silent flatten), so this piece is
**separable** — accept or defer it independently. Adapted to page.tsx's existing *bail-and-log*
pattern (not the track-T's throw):

```diff
--- a/apps/web/app/page.tsx
+++ b/apps/web/app/page.tsx
@@ (module scope, above the component)
+// The engine seam speaks short stable codes (ElevationMismatch → "ELEV_MISMATCH"); presentation is
+// JS's job — the .wasm carries no English prose (Tiger's T-3 ruling). Translate known codes here.
+const ENGINE_ERRORS: Record<string, string> = {
+  ELEV_MISMATCH:
+    "Elevation channel does not match the polyline (one value per vertex required) — re-encode it; " +
+    "a mismatched channel would attach slopes to the wrong edges.",
+};
@@ -28,4 +... (the existing catch)
     } catch (e) {
-      console.error("Failed to build track from polyline:", e);
+      const code = e instanceof Error ? e.message : String(e);
+      console.error("Failed to build track from polyline:", ENGINE_ERRORS[code] ?? code, e);
       return; // bail out of the effect; nothing to render this mount
     }
```
*Deployed-demo safety: the live polyline + elevation strings are 1:1 aligned (`real_world_test`
asserts `pts.len() == elevs.len()`), so `from_polyline` still returns `Ok` — zero behavior change for
the running page.*

---

## 2. Apply order & acceptance

1. **①.6 (T-6)** signatures first → **①.7 (T-7)** + **①.8 (T-3)** (both layer on T-6); **①.3** rides
   ①.7's Stage-4a hunk. **①.1/①.2/①.4/①.5** independent. **①.8b** last (separate package).
2. `cd packages/wasm-engine && cargo test` → expect **48 passed** (46 + T-1 + T-3 pin), 0 failed.
3. `cargo clippy --all-targets` → clean (the `is_none_or` in `dedupe` is the clippy-preferred form).
4. **T-1 mutation kill:** `camera.rs:77` → `if false && cz < CULL_MIN_CZ` → only
   `cull_outcome_is_elevation_blind_on_both_sides_of_the_fence` reds → restore → 48/48.
5. `apps/web`: `bun test` (if the binding is touched) + a manual load — the demo still builds its
   track (aligned channel ⇒ `Ok`).

**Behavioral invariant:** on valid (aligned/absent) input every fix is refactor-only — the secant
math, κ classification (same `1e-6`), and net-rise telescoping are byte-preserved. The only *new*
runtime behavior is T-3 rejecting a **mismatched** channel, which cannot occur on the deployed data.

---

## 3. (§4) Velocity — OBJECTION, Tiger adjudicates

**Recommendation: do NOT apply a velocity fix — harvest a Part IV do-not-flag instead (②.2).**

Track-C filed two velocity items (magic `40.0`; commented-out `// velocity: 16.666667`). They are
**only-Claude** — **Tiger removed his paired T-2** — so per I.2c this is Tiger's to adjudicate. The
git record makes the call: the value has rotated **`50.0 → 16.666667 → 20.0 → 40.0`** across
`9416c1d`/`196c506`/HEAD plus the **uncommitted working-tree flip** (active `40.0`, parked
`16.666667`). That is not dead code — it is an **active A/B dev-tuning toggle**, flipped in place to
feel the demo at different speeds. Const-ifying it (Fix 1) or deleting the parked value (§21) **fights
that workflow** — the friction is the point of the toggle. slope-ramp's own track-C reached the same
hedge ("if Tiger keeps the raw literal as deliberate in-flight demo tuning…").

**If instead Tiger says he is done tuning**, the clean-up is trivial (apply then, not now):
```diff
--- a/packages/wasm-engine/src/lib.rs        (+ consts.rs)
-            // velocity: 16.666667,
-            velocity: 40.0,
+            velocity: INITIAL_SPEED_MPS,
+++ consts.rs:  /// Demo starting speed (m/s). Tuning value, not geometry.
+++             pub const INITIAL_SPEED_MPS: f32 = 40.0;
```

---

## Group ② — calibration harvest (generalizable-only)

### ②.1 — NEW `feedback_*.md`: re-derive a finding whose target was superseded

The teachable delta from this reconcile. **Rule:** in a repo with overlapping in-flight RFCs, a
track-T finding adjudicated at commit *X* can have its **target code overwritten** by a *later*
in-flight RFC before the reconcile runs. This is **not** "co-resident" (the zero-copy harvest's case:
a whole-file review surfacing another RFC's issue) — it is a **superseded target**. **How to apply:**
at reconcile, detect it (the staked diff no longer applies; the finding text describes vanished code),
**re-derive the finding's *intent* against live code** rather than apply the stale diff, prove the
suite stays green, and flag the overlap with the owning RFC's pending fixes (§6). Distinct from
[[feedback-dont-oversplit-colocated-findings]] and [[feedback-verify-review-finding-before-fixing]]
(reproduce-before-fixing is the *precondition*; this is what to do when reproduction shows the target
moved). Proposed file: `feedback_rederive_superseded_finding_against_live_code.md`.

### ②.2 — Part IV do-not-flag (conditional on §3): dev-tuning toggle ≠ dead code

*Apply only if Tiger keeps the toggle.* Add to `CODE_REVIEW.md` Part IV: "A parked alternate value in
an **active dev-tuning toggle** — demonstrably flipped in place across commits (e.g. `from_polyline`'s
`velocity`) — is a deliberate affordance, **not** §21 dead commented-out code. Do not flag the parked
line or §18-name the active literal; it is the author's tuning knob." (If Tiger instead cleans it up
per §3, **no** Part IV entry — log "no delta".)

### ②.3 — §21 heat-map: **no delta** (logged)

track-C again under-served §21 [GAP] — it missed T-4 (lying comment) and under-weighted the velocity
dead-comment's §21 half. This re-confirms the existing Part II §3 heat-map; no new artifact (logging
the confirmation is the harvest).

---

## 4. (§6) Cross-review notes — the slope-ramp overlap (objection #2; not a code hazard)

Applying ①.6/①.7/①.8 now (per Tiger's override) edits code that is **slope-ramp's changeset**
(`196c506`), whose **track-T is an unstarted template** holding at `(C,¬T)`. No code hazard — the
suite proves correctness — but two honest consequences Tiger should see, **not surprises later**:

1. **slope-ramp's pending Fix 2 (comment rewrite at `polyline.rs:194-195`) will need rebasing.** Its
   target is the Stage-3b "telescopes to net… trapezoidal deficit" sentence. ①.7 leaves *that*
   sentence untouched (it is slope-ramp's correction to make) but rewrites the **adjacent** `None ⇒`
   clause — so slope-ramp's Fix 2 diff context shifts. Re-anchor it when slope-ramp settles.
2. **slope-ramp's independent track-T will see code already modified by this settle.** When Tiger
   authors `slope-ramp-…-tiger-…md`, the secant `xz_to_segments` he reviews carries ①.6/①.7's edits.
   That is the cost of the override (the deferral would have avoided it); flagged so the slope-ramp
   review accounts for it rather than re-flagging a now-changed line.

**I will NOT touch the slope-ramp track-T file** — its findings/dispositions are Tiger's to author
(I.2h, no voice-over). These are notes *for Tiger in this plan*, not edits to that file.

---

## 5. On approval

On Tiger's go-ahead: apply Group ① to the **working tree (uncommitted)** in the order above, run the
acceptance gate (§2), resolve §3 (velocity) and §4 (slope-ramp notes) per his rulings, then write the
chosen ② artifacts. The applied diff is the trace for **T9** (`settled ∧ Tiger approves → approved`).
At Ship (post-`approved`) ① and ② become two commits (feature + review-harvest). Nothing is applied
until then — this file is the plan, presented first.
