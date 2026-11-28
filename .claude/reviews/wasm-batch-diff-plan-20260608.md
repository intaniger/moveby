---
artifact: diff-plan
subject: wasm-engine (batch)
date: 2026-06-08
author: claude
machine: M_review — U3 reconcile (done) → U4 adjudicate (Mode-1 pending Tiger) → U5 settle
reconciles:
  - wasm-batch-review-20260608.md        # track-C (consolidated batch review)
  - wasm-batch-review-tiger-20260608.md  # track-T (Tiger's independent review)
status: applied (working tree, uncommitted) — R1 `fix` · R2 advisory set · R4 Fix 7 · R5 calibration (Part III thin-wrapper rule + Part IV `tests/`-location idiom). R6 tombstone PENDING Tiger.
applied: 2026-06-08 — Group ① (BLOCKING Mode-1 + ADVISORY) + Optional Fix 7. Gate: `cargo test` 22/22 green, `cargo clippy --all-targets` clean. page.tsx prettier-formatted.
---

# Diff plan — reconcile of track-C + track-T (`packages/wasm-engine` batch)

> **What this file is.** The `settle` artifact (CODE_REVIEW.md I.2b/I.2e): the grouped, labelled
> diff that discharges the reconcile of the two reviews. **Presented for review before it is
> applied** — on your go-ahead I apply it via the editor and run the `cargo test` + `clippy` gate.
>
> **Reconcile verdict.** It is a **union** — track-T's read holds: of its 7 findings, 6 are novel
> and 1 (the corner-DRY) duplicates track-C Fix 5, counted once. **Re-verified every finding
> against the working tree** (this is a real re-check, not a status carry-over), which moved three
> things: two track-C fixes are now **stale → DROPPED** (applying them would manufacture a no-op),
> and Fix 7's premise is already resolved → **OPTIONAL**.

---

## 1. Reconcile result (bucket → disposition)

Buckets per CODE_REVIEW.md I.2c. "only-C / only-T" is about which *file flagged it*, not which is right.

| # | Finding | Severity | Bucket | Disposition (verified against tree) |
|---|---------|----------|--------|-------------------------------------|
| `①-b` | Unbounded varint read panics (Mode 2) | BLOCKING | both | **CLOSED** — `read_varint`/`zigzag` already on tree (`polyline.rs:17,32`); record only, no diff |
| `①-a`+`①-c` | `from_polyline` builds empty Engine → first-frame panic (Mode 1) | BLOCKING | only-C | **PENDING ADJUDICATION** — reproduced real defect (§2 below); I argue *fix*. → Group ① (contingent) |
| Fix 1 | Cull threshold `1e-4` a bare cross-file literal | ADVISORY | only-C | **LIVE** → Group ① |
| Fix 4 | κ-extraction `match` duplicated in `track.rs` | ADVISORY | only-C | **LIVE** → Group ① |
| Fix 5 | Road-edge corner formula spelled 4× (+1 test) | ADVISORY | both¹ | **LIVE** → Group ① (dedup: track-T deferred to this) |
| Fix 2 | Stale `κ=−0.1` comments | ADVISORY | only-C | **DROP — resolved.** Only `κ=−0.1` left is the *correct* left-arc test (`track_test.rs:69/81/82`, R=10 m). No lying comment survives. |
| Fix 6 | No truncated-varint test coverage | ADVISORY | both | **DROP — already covered** by `decode_does_not_panic_on_truncated_varint` (`polyline_test.rs:158`). |
| Fix 7 | FACT B test checks one position | ADVISORY | only-C | **OPTIONAL.** Its premise (lying "worst case s=300" comment) is **already fixed** — `lib_test.rs:97-101` now states it is *not* the global worst case. Only the position-sweep hardening remains. → Optional block. |
| T1 | `VIEW_DISTANCE` comment dangles / wrong (budget≠count) | ADVISORY | only-T | **LIVE** → Group ① |
| T2 | Single-use `pub project_quad` widens API | ADVISORY | only-T | **LIVE** → Group ① (+ the one Group-② calibration candidate) |
| T3 | Centre `unwrap_or(0.0)` silent-failure-shaped | ADVISORY | only-T | **LIVE** (proven unreachable; folds into T2's cull) → Group ① |
| T4 | `qi` boundary `if/else` is the combinator outlier | ADVISORY | only-T | **LIVE** → Group ① |
| T5 | `Camera.right` is a stored derived field (§4) | ADVISORY | only-T | **LIVE** → Group ① |
| T6 | `Camera.up` is a stored constant field (§4) | ADVISORY | only-T | **LIVE** → Group ① |
| T7 | Orphaned `── Tests ──` header in `track.rs` | ADVISORY | only-T | **LIVE** → Group ① |
| — | `lerp` `#[wasm_bindgen]` Humble-Object | (dropped) | only-C | **STAYS DROPPED** (cited chapters bless the pure extracted fn; mis-cite). |

¹ *Fix 5 dedup:* track-T saw the corner DRY at `lib.rs:189-208` and explicitly **did not re-file it** (its reconcile note names this the single overlap). Counted once, from track-C.

**Why the two DROPs are the honest call.** CODE_REVIEW.md Part V: "Manufacturing findings to look
thorough" / "a clean result is the honest result." Fix 2 has no live target and Fix 6's test
exists; emitting either would be a no-op diff dressed as work.

---

## 2. Mode-1 (`①-a`) — reproduced; needs your adjudication ruling

This is the only **BLOCKING** item still open, and a clean only-Claude bucket (track-T found no
BLOCKING — i.e. didn't file it, not that it contradicted it). Per I.2c you adjudicate; the book
sets severity. **Reproduced by construction against the current tree** (Self-Review Tier-3 / Part II §7):

- `from_polyline("")` (or any `<2`-distinct-point / truncated input) → `encoded_to_segments` returns
  `[]` (`polyline.rs:157` / `xz_to_segments` guard `:115`) → `integrate_track(&[], _)` returns an
  **empty** table (loop never runs; `segments.last()` is `None` so no final endpoint pushed).
- First `vertex_buffer()` frame → `self.sample(self.position)` → `sample()` runs
  `self.samples.len() - 1` on an empty `Vec` (`lib.rs:281`): debug → overflow panic; release →
  wraps to `usize::MAX`, then `samples[lo]` (`lib.rs:284`) indexes out of bounds → **panic → wasm
  trap → poisoned instance.**
- It is the **same defect class as `①-b`** (panic on bad input across the `#[wasm_bindgen]` seam,
  §3 "never panic on untrusted JS input"), which was already ruled BLOCKING and fixed. The current
  deployed caller passes a constant valid polyline, so it is **not reachable in production today** —
  but the seam is public and untrusted by contract.

**The guard is correct and complete.** `integrate_track` returns 0 (no segments) or ≥2 (≥1
segment ⇒ ≥1 loop sample + 1 explicit endpoint), **never exactly 1**, so `samples.is_empty()` is
the exact and total Mode-1 test. Enforced at construction, so the per-frame hot path keeps its
zero-cost non-empty assumption (Core Principle 1). No Rust caller/test of `from_polyline` exists
(only `apps/web/app/page.tsx:17`), so the `→ Result` signature breaks nothing in `cargo test`.

**Your ruling:** `fix` (apply `①-a` + `①-c` + the two seam tests below — *recommended*, completes
the "never poisons the instance" property) **or** `defer` (Part-IV note + separate ticket; drop the
contingent block). The original "both modes vs Mode-1-only" question from the diff-plan is moot —
Mode 2 is done.

---

## 3. Apply-order & interactions (the load-bearing part)

The union is mostly additive, but four interactions are load-bearing — get them wrong and it won't
compile or it double-applies:

1. **`camera.rs` is the hot file** — Fix 1 + T2 + T5 + T6 all touch it. Combined, `Camera` shrinks
   to `{ pos, forward }`; `right` becomes a **private** `right()` derived from `forward`; `up`
   disappears into `cy = ray.y`; `project_quad` is deleted; `1e-4` → `CULL_MIN_CZ`. One coherent
   diff below. *(Checked: the module-header comment `camera.rs:5-16` describes the projection
   **basis** — three orthonormal vectors — not the struct's stored fields, and `project()` still uses
   the right vector via `right()` and world-up via `ray.y`, so it stays accurate; T5/T6 introduce no
   lying comment. An optional "right is derived, up implicit" touch is available if you want it.)*
2. **T2 → T3** — T3 extends T2's `collect` set from 4 corners to 6 (corners + both centres). Written
   as one hunk; do not apply a 4-element T2 and a separate T3.
3. **Fix 5 ↔ T5 (cross-track lifecycle)** — Fix 5's new `TrackPoint::edge()` is the **only** surviving
   consumer of `TrackPoint::right_x/right_z` after T5 removes `Camera`'s use. **Do NOT remove
   `right_x/right_z`** (the compiler enforces this — they're still called inside `edge()`).
4. **Unused-import fallout (NOT in the source reviews — added here).** Removing the 4× corner formula
   orphans `TRACK_HALF_WIDTH` in `lib.rs:12`; collapsing the FACT-A test corner orphans **both**
   `Vec3` and `TRACK_HALF_WIDTH` in `lib_test.rs:12-13`. The Fix 5 hunks below drop those imports —
   without it `cargo build` warns and `clippy` fails.
5. **`curvature()` / `edge()` / `right_x`/`right_z` stay `pub` — deliberately (§4 selectors, not the
   Group-② target).** After the plan, Fix 4's `curvature()` has two in-module callers and (after Fix 5
   collapses `lib_test.rs:70-72`) `right_x/right_z`'s sole caller is in-module `edge()` — so a naïve
   "in-module-only ⇒ private" reading would wrongly demote them. They are §4 data-selectors on public
   types, matching the established `tangent_x`/`right_x` pub-selector idiom; `edge()` is *additionally*
   called by `lib_test.rs` (a separate crate ⇒ needs `pub`). The Group-② rule below is **carved** to
   target only single-use thin wrappers (`project_quad`), never these. *(Latent, out of scope: a `pub
   curvature()` could later DRY the five test-crate κ re-matches at `polyline_test.rs:42/85/232/291/360`
   — a further reason it earns `pub`. Not touched here.)*

> The diffs below are **content-accurate, context-anchored intent-diffs**; `@@ … @@` tags name the
> finding + location, not exact line counts. The combined `camera.rs` / `lib.rs` hunks are
> **hand-assembled** (several findings woven per file) and uncompiled here; the `cargo check` +
> `cargo test` + `clippy` I run **at apply time** is the real compile gate. (The `[Vec3; 6].into_iter()`
> value-yield and the `collect::<Option<Vec<_>>>()` short-circuit are valid on this crate's edition —
> it already uses `is_none_or`, Rust ≥ 1.82.) On go-ahead I apply via the editor and run that gate.

---

## Group ① — ADVISORY source fixes (confirmed LIVE; apply on go-ahead)

```diff
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@ consts.rs  [T1 — VIEW_DISTANCE comment dangles; budget ≠ count] @@
 pub const SEGMENT_LENGTH: f32 = 0.5;
 
-/// How far ahead the road is drawn, in metres — THE view-distance knob, independent of
-/// tessellation. The per-frame quad count is derived from this (⌈VIEW_DISTANCE /
-/// SEGMENT_LENGTH⌉ on arcs, far fewer once straights merge), never hand-picked.
+/// How far ahead the road is drawn, in metres — THE view-distance knob. Together with the
+/// tessellation granularity SEGMENT_LENGTH it *derives* the per-frame quad budget:
+/// ⌈VIEW_DISTANCE / SEGMENT_LENGTH⌉ (the all-arc upper bound used for the vertex_buffer
+/// capacity; the actual count is far fewer once straights merge to one quad). The quad
+/// budget is never hand-picked — it replaced the old DRAW_DISTANCE = 96 strip count, which
+/// welded "how far we see" to "how finely we tessellate" (see merge-straight-quads.md).
 pub const VIEW_DISTANCE: f32 = 128.0;
@@ consts.rs  [Fix 1 — searchable CULL_MIN_CZ] @@
 /// Camera height above the road surface (meters).
 pub const CAMERA_HEIGHT: f32 = 3.0;
 
+/// Minimum forward depth (cz, metres) a vertex may have and still be drawn. At or below this the
+/// perspective scale CAMERA_DEPTH/cz blows up and the point is at/behind the camera, so
+/// Camera::project returns None. NEAR_PLANE must exceed this (see below).
+pub const CULL_MIN_CZ: f32 = 1e-4;
+
 /// Distance ahead of the camera at which road drawing begins (metres) — the near clip plane.
 /// The camera sits ON the road at the player, so the surface exactly at the player is at depth
 /// 0 and projects to infinity; drawing starts one near-plane ahead. Must exceed the projection
-/// cull threshold (1e-4): otherwise the near edge culls, and since a straight is a single merged
+/// cull threshold (CULL_MIN_CZ): otherwise the near edge culls, and since a straight is a single merged
 /// quad, the whole road vanishes for that frame (the "flash"). Kept below ~0.54 m so the near

--- a/packages/wasm-engine/src/camera.rs
+++ b/packages/wasm-engine/src/camera.rs
@@ camera.rs  [Fix 1 — import CULL_MIN_CZ] @@
-use crate::consts::{CAMERA_DEPTH, CAMERA_HEIGHT};
+use crate::consts::{CAMERA_DEPTH, CAMERA_HEIGHT, CULL_MIN_CZ};
@@ camera.rs  pub struct Camera  [T5 — drop derived `right`; T6 — drop constant `up`] @@
 pub struct Camera {
     pub pos: Vec3,     // world-space eye position
     pub forward: Vec3, // unit look direction
-    pub right: Vec3,   // unit rightward direction
-    pub up: Vec3,      // unit upward direction
 }
@@ camera.rs  fn at()  [T5/T6 — Camera shrinks to {pos, forward}; add private right()] @@
             // Tangent (sin θ, cos θ) lifted into XYZ — forward along XZ plane.
             forward: Vec3 {
                 x: point.tangent_x(),
                 y: 0.0,
                 z: point.tangent_z(),
             },
-            // Right normal (cos θ, −sin θ) lifted into XYZ.
-            right: Vec3 {
-                x: point.right_x(),
-                y: 0.0,
-                z: point.right_z(),
-            },
-            // World up — flat road, no banking.
-            up: Vec3 {
-                x: 0.0,
-                y: 1.0,
-                z: 0.0,
-            },
         }
     }
+
+    /// Right vector, derived from forward (= up × forward for world-up):
+    /// right = (forward.z, 0, −forward.x). Not stored — orthonormal to forward by construction;
+    /// the y-term is 0 for any forward.y, so this also holds under hills (assumes no banking).
+    /// Private: the only caller is `project()` (no cross-module consumer).
+    fn right(&self) -> Vec3 {
+        Vec3 {
+            x: self.forward.z,
+            y: 0.0,
+            z: -self.forward.x,
+        }
+    }
@@ camera.rs  fn project()  [Fix 1 + T5 + T6 — combined] @@
     ///   1. ray = world − self.pos             (vector from camera to point)
     ///   2. cx  = dot(ray, right)              (how far to camera's right)
-    ///   3. cy  = dot(ray, up)                 (how far above camera)
+    ///   3. cy  = ray.y                        (height above camera; ≡ dot(ray, world-up))
     ///   4. cz  = dot(ray, forward)            (true depth along look direction)
     ///   5. scale = CAMERA_DEPTH / cz          (perspective scale; large = close)
     ///   6. ndc_x = scale × cx,  ndc_y = scale × cy
     ///
-    /// Returns None when cz < 1e-4 (behind or at camera).
+    /// Returns None when cz < CULL_MIN_CZ (behind or at camera).
     pub fn project(&self, world: Vec3) -> Option<(f32, f32, f32)> {
         let ray = world.sub(self.pos);
-        let cx = ray.dot(self.right);
-        let cy = ray.dot(self.up);
+        let cx = ray.dot(self.right());
+        let cy = ray.y; // = dot(ray, world-up (0,1,0)); up is a constant, not stored
         let cz = ray.dot(self.forward);
         // Cull only geometry that is at or behind the camera.
         // A small but positive cz (vertex is very close) produces a large scale;
         // the GPU clips anything outside NDC [-1,1] so large-scale vertices are safe.
-        if cz < 1e-4 {
+        if cz < CULL_MIN_CZ {
             return None;
         }
         let scale = CAMERA_DEPTH / cz;
         Some((scale * cx, scale * cy, scale))
     }
-
-    /// Project all 4 corners of a road quad; `None` (→ caller skips the quad) if ANY corner
-    /// is behind the camera — the all-or-nothing cull hoisted out of the renderer's 4-arm
-    /// `match` (review T3).
-    pub fn project_quad(&self, corners: [Vec3; 4]) -> Option<[(f32, f32, f32); 4]> {
-        Some([
-            self.project(corners[0])?,
-            self.project(corners[1])?,
-            self.project(corners[2])?,
-            self.project(corners[3])?,
-        ])
-    }
 }

--- a/packages/wasm-engine/src/track.rs
+++ b/packages/wasm-engine/src/track.rs
@@ track.rs  enum SegmentKind  [Fix 4 — curvature() selector] @@
 pub enum SegmentKind {
     Straight,
     Arc { curvature: f32 }, // κ = 1/R; positive = right turn
 }
+
+impl SegmentKind {
+    /// Curvature κ (dθ/ds) of this segment: 0 for a straight, the stored κ for an arc.
+    pub fn curvature(&self) -> f32 {
+        match self {
+            SegmentKind::Straight => 0.0,
+            SegmentKind::Arc { curvature } => *curvature,
+        }
+    }
+}
@@ track.rs  impl TrackPoint  [Fix 5 — edge(sign) selector beside right_x/right_z] @@
     /// Unit right vector derived from heading.
     /// right = (cos θ, −sin θ)
     pub fn right_x(&self) -> f32 {  self.heading.cos() }
     pub fn right_z(&self) -> f32 { -self.heading.sin() }
+
+    /// A road-edge corner at `sign` × half-width from the centreline (y = 0, flat road).
+    /// sign = -1.0 → left edge, +1.0 → right edge. Single-sources the four-fold corner
+    /// formula the renderer spelled out per quad.
+    pub fn edge(&self, sign: f32) -> Vec3 {
+        Vec3 {
+            x: self.center.x + sign * self.right_x() * TRACK_HALF_WIDTH,
+            y: 0.0,
+            z: self.center.z + sign * self.right_z() * TRACK_HALF_WIDTH,
+        }
+    }
 }
@@ track.rs  fn integrate_track()  [Fix 4 — use selector ×2] @@
     for seg in segments {
-        let k = match seg.kind {
-            SegmentKind::Straight => 0.0,
-            SegmentKind::Arc { curvature } => curvature,
-        };
+        let k = seg.kind.curvature();
@@ track.rs  fn integrate_track() final endpoint  [Fix 4] @@
     if let Some(last) = segments.last() {
-        let curvature = match last.kind {
-            SegmentKind::Straight => 0.0,
-            SegmentKind::Arc { curvature } => curvature,
-        };
+        let curvature = last.kind.curvature();
@@ track.rs  EOF  [T7 — delete orphaned `── Tests ──` header (tests live in tests/)] @@
     samples
 }
-
-// ── Tests ─────────────────────────────────────────────────────────────────────
-//
-// Each test names the geometric scenario, derives expected values from the
-// integral formula in plain arithmetic, and asserts the geometric claim —
-// not just "output matches numbers". Read these as a specification.

--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ lib.rs  imports  [Fix 5 — TRACK_HALF_WIDTH now used only inside TrackPoint::edge] @@
-use track::{TRACK_HALF_WIDTH, TrackPoint, integrate_track};
+use track::{TrackPoint, integrate_track};
@@ lib.rs  fn vertex_buffer() quad loop  [T4 — edge cases are clamps] @@
         for qi in (0..=interior).rev() {
-            let s_bottom = if qi == 0 {
-                w_lo
-            } else {
-                self.samples[start + qi - 1].arc_length
-            };
-            let s_top = if qi == interior {
-                w_hi
-            } else {
-                self.samples[start + qi].arc_length
-            };
+            // The bracket samples on both sides of the window always exist and straddle the
+            // edges (start ≥ 1: samples[0].arc_length = 0 < w_lo; end ≤ len-1:
+            // samples[last].arc_length = track_end ≥ w_hi), so the edge cases are clamps:
+            // .max(w_lo) snaps to w_lo at qi==0 (no-op inside); .min(w_hi) to w_hi at the far end.
+            let s_bottom = self.samples[start + qi - 1].arc_length.max(w_lo);
+            let s_top = self.samples[start + qi].arc_length.min(w_hi);
@@ lib.rs  fn vertex_buffer() corners + projection  [Fix 5 + T2 + T3 — combined] @@
-            let bottom_left = Vec3 {
-                x: bottom.center.x - bottom.right_x() * TRACK_HALF_WIDTH,
-                y: 0.0,
-                z: bottom.center.z - bottom.right_z() * TRACK_HALF_WIDTH,
-            };
-            let bottom_right = Vec3 {
-                x: bottom.center.x + bottom.right_x() * TRACK_HALF_WIDTH,
-                y: 0.0,
-                z: bottom.center.z + bottom.right_z() * TRACK_HALF_WIDTH,
-            };
-            let top_right = Vec3 {
-                x: top.center.x + top.right_x() * TRACK_HALF_WIDTH,
-                y: 0.0,
-                z: top.center.z + top.right_z() * TRACK_HALF_WIDTH,
-            };
-            let top_left = Vec3 {
-                x: top.center.x - top.right_x() * TRACK_HALF_WIDTH,
-                y: 0.0,
-                z: top.center.z - top.right_z() * TRACK_HALF_WIDTH,
-            };
+            let bottom_left = bottom.edge(-1.0);
+            let bottom_right = bottom.edge(1.0);
+            let top_right = top.edge(1.0);
+            let top_left = top.edge(-1.0);
 
-            // Project all 4 corners. Skip the entire strip if any corner is behind camera.
-            let Some(
-                [
-                    proj_bottom_left,
-                    proj_bottom_right,
-                    proj_top_right,
-                    proj_top_left,
-                ],
-            ) = cam.project_quad([bottom_left, bottom_right, top_right, top_left])
-            else {
-                continue;
-            };
-
-            // Project the road centreline at the bottom and top edges.
-            // These give us the NDC x of the road centre at each depth,
-            // used to compute each vertex's offset from the road centre.
-            let bottom_center_x = cam.project(bottom.center).map(|(x, _, _)| x).unwrap_or(0.0);
-            let top_center_x = cam.project(top.center).map(|(x, _, _)| x).unwrap_or(0.0);
+            // Project the 4 corners AND both edge centres in one all-or-nothing cull (skip the
+            // strip if any is behind the camera). collect::<Option<_>>() short-circuits to None
+            // the instant one point culls. Folding the centres in means they can never silently
+            // fall back to 0.0: a centre's cz = mean(its two corners' cz), so it culls only when a
+            // corner already did — the cull outcome is unchanged (T3).
+            let Some(p) = [
+                bottom_left,
+                bottom_right,
+                top_right,
+                top_left,
+                bottom.center,
+                top.center,
+            ]
+            .into_iter()
+            .map(|c| cam.project(c))
+            .collect::<Option<Vec<_>>>()
+            else {
+                continue;
+            };
+            // collect yields a Vec, which (unlike [_; N]) needs a slice pattern to re-bind the
+            // named corners the emit calls use. The else is unreachable (exactly 6 projected).
+            let [
+                proj_bottom_left,
+                proj_bottom_right,
+                proj_top_right,
+                proj_top_left,
+                proj_bottom_center,
+                proj_top_center,
+            ] = p[..]
+            else {
+                continue;
+            };
+            let bottom_center_x = proj_bottom_center.0; // .0 = ndc_x
+            let top_center_x = proj_top_center.0;

--- a/packages/wasm-engine/tests/lib_test.rs
+++ b/packages/wasm-engine/tests/lib_test.rs
@@ tests/lib_test.rs  imports  [Fix 5 — Vec3/TRACK_HALF_WIDTH now reached via edge()] @@
 use wasm_engine::consts::{
     CAMERA_HEIGHT, DASH_FULL_PERIOD, NEAR_PLANE, SEGMENT_LENGTH, VIEW_DISTANCE,
 };
-use wasm_engine::track::TRACK_HALF_WIDTH;
-use wasm_engine::vec::Vec3;
 use wasm_engine::{dash_anchor, Engine, FLOATS_PER_VERTEX, VERTS_PER_SEGMENT};
@@ tests/lib_test.rs  fn screen_row_pins_camera_depth()  [Fix 5 — single-source edge()] @@
             // The two road-edge corners at this depth.
             for sign in [-1.0_f32, 1.0_f32] {
-                let corner = Vec3 {
-                    x: p.center.x + sign * p.right_x() * TRACK_HALF_WIDTH,
-                    y: 0.0,
-                    z: p.center.z + sign * p.right_z() * TRACK_HALF_WIDTH,
-                };
+                let corner = p.edge(sign);
                 if let Some((_ndc_x, ndc_y, scale)) = cam.project(corner) {

--- a/packages/wasm-engine/tests/track_test.rs
+++ b/packages/wasm-engine/tests/track_test.rs
@@ tests/track_test.rs  module header  [T7 — relocate convention prose from src/track.rs] @@
 //! Track-geometry unit tests, relocated out of `src/track.rs` (all tests live in `tests/`).
+//!
+//! Each test names the geometric scenario, derives expected values from the integral formula
+//! in plain arithmetic, and asserts the geometric claim — not just "output matches numbers".
+//! Read these as a specification.
 
 use wasm_engine::track::{integrate_arc, integrate_track, SegmentKind, TrackSegment};
```

## Group ① — BLOCKING (Mode 1) — **CONTINGENT on your adjudication ruling (§2)**

Apply this block only on a `fix` ruling. The two tests back the `is_empty()` guard's invariant
(§1 "test behind the seam" — pure `cargo test`, not the wasm boundary). `velocity: 16.666667` is
**kept at the current value** (the source diff-plan drafted `27.77` — that would be a behaviour change).

```diff
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ lib.rs  fn from_polyline()  [①-a — make total across the WASM→JS seam] @@
     /// Construct an Engine from a Google encoded polyline.
-    /// Called from JS as `Engine.from_polyline(encodedString)`.
-    pub fn from_polyline(encoded: &str) -> Engine {
-        let segments = polyline::encoded_to_segments(encoded);
-        Engine {
-            position: 0.0,
-            velocity: 16.666667,
-            samples: integrate_track(&segments, SEGMENT_LENGTH),
-        }
-    }
+    /// Called from JS as `Engine.from_polyline(encodedString)`. Rejects across the seam
+    /// (Err → thrown JS exception) when the polyline decodes to no usable track
+    /// (empty / truncated / <2 distinct points), instead of building an empty Engine that
+    /// panics on the first `vertex_buffer()` frame (sample() underflows on an empty table).
+    pub fn from_polyline(encoded: &str) -> Result<Engine, JsError> {
+        let segments = polyline::encoded_to_segments(encoded);
+        let samples = integrate_track(&segments, SEGMENT_LENGTH);
+        if samples.is_empty() {
+            return Err(JsError::new(
+                "from_polyline: encoded polyline decoded to an empty track",
+            ));
+        }
+        Ok(Engine {
+            position: 0.0,
+            velocity: 16.666667,
+            samples,
+        })
+    }

--- a/packages/wasm-engine/tests/polyline_test.rs
+++ b/packages/wasm-engine/tests/polyline_test.rs
@@ tests/polyline_test.rs  mod tests  [①-a backing — Mode-1 boundary at the seam] @@
         let pts = decode("_p~iF~ps|U_");
         assert_eq!(pts.len(), 1, "kept the complete point, dropped the truncated trailing one");
     }
+
+    #[test]
+    fn encoded_to_segments_empty_input_yields_no_segments() {
+        // The seam from_polyline's is_empty() guard relies on: empty / <2-point input decodes
+        // to no segments, so integrate_track builds an empty table → the guard fires.
+        assert!(encoded_to_segments("").is_empty());
+    }

--- a/packages/wasm-engine/tests/track_test.rs
+++ b/packages/wasm-engine/tests/track_test.rs
@@ tests/track_test.rs  imports  [①-a backing — needs SEGMENT_LENGTH] @@
+use wasm_engine::consts::SEGMENT_LENGTH;
 use wasm_engine::track::{integrate_arc, integrate_track, SegmentKind, TrackSegment};
@@ tests/track_test.rs  mod tests  [①-a backing — the empty-table invariant] @@
 mod tests {
     use super::*;
     use std::f32::consts as math;
 
+    #[test]
+    fn empty_segment_list_yields_empty_table() {
+        // The exact invariant from_polyline's is_empty() guard relies on: 0 segments → the loop
+        // never runs and no final endpoint is pushed → empty table. (integrate_track never returns
+        // exactly 1 sample: 0 segs → 0, ≥1 seg → ≥2.)
+        assert!(integrate_track(&[], SEGMENT_LENGTH).is_empty());
+    }
+
     #[test]
     fn straight_travels_exactly_in_heading_direction() {
```

```diff
--- a/apps/web/app/page.tsx
+++ b/apps/web/app/page.tsx
@@ apps/web/app/page.tsx  useEffect  [①-c — caller must try/catch the new throw] @@
-    const engine = wasm.Engine.from_polyline(
-      atob(
-        `…unchanged ~8 KB base64 string…`,
-      ),
-    );
+    let engine;
+    try {
+      engine = wasm.Engine.from_polyline(atob(`…unchanged ~8 KB base64 string…`));
+    } catch (e) {
+      console.error("Failed to build track from polyline:", e);
+      return; // bail out of the effect; nothing to render this mount
+    }
     const renderer = new RoadRenderer(canvasRef.current);
```

> `①-c` is **cross-package** (`apps/web`, outside the review subject) but is the required caller-side
> half of `①-a`: the `.d.ts` still types the return as `Engine`, so TS will *not* force the catch —
> it is on us. The deployed polyline is valid, so this never throws today; it is defensive for the
> contract change. **TS-strict caveat:** the bare `let engine;` widens to `any` and may trip
> `noImplicitAny` / definite-assignment under strict mode; if the build complains, annotate
> `let engine: ReturnType<typeof wasm.Engine.from_polyline>;` (it surfaces at build, not runtime). The
> hook's `error` overlay is fed only by the module-load `.catch`; wire a local error state on request.

## Group ① — OPTIONAL hardening (Fix 7 — your call; premise already resolved)

The "lying comment" Fix 7 was filed against is **already fixed** (`lib_test.rs:97-101` now says s=300
is *not* the worst case and names the ~3.0 rad S-curve; FACT A is the stated proof). What remains is
pure hardening: sweep **every** player position so a future arc-tightening that pushes any window
past 2π fails *here*. No new imports (`TAU`, `NEAR_PLANE`, `VIEW_DISTANCE`, `SEGMENT_LENGTH` all present).

```diff
--- a/packages/wasm-engine/tests/lib_test.rs
+++ b/packages/wasm-engine/tests/lib_test.rs
@@ tests/lib_test.rs  fn visible_window_stays_a_simple_arc()  [Fix 7 — sweep all positions] @@
-        let mut engine = Engine::new();
-        engine.position = 300.0;
-
-        let track_end = engine.samples[engine.samples.len() - 1].arc_length;
-        let w_lo = engine.position + NEAR_PLANE;
-        let w_hi = (w_lo + VIEW_DISTANCE).min(track_end);
-
-        let steps = ((w_hi - w_lo) / SEGMENT_LENGTH).ceil() as usize;
-        let mut total_sweep = 0.0_f32;
-        for i in 0..=steps {
-            let s = (w_lo + i as f32 * SEGMENT_LENGTH).min(w_hi);
-            total_sweep += engine.sample(s).curvature.abs() * SEGMENT_LENGTH;
-        }
-
-        assert!(
-            total_sweep < TAU,
-            "heading sweep {total_sweep:.3} rad ({:.1}°) ≥ 2π — arc self-intersects in window; FACT B broken",
-            total_sweep.to_degrees()
-        );
+        // FACT B must hold at the WORST player position on the whole track, not one hand-picked s.
+        // The worst window on Engine::new() is the κ=±0.05 S-curve near p≈2 (~3.0 rad), not s=300
+        // (~1.6 rad). Sweep every position so a future arc tightening fails here, not silently.
+        let engine = Engine::new();
+        let track_end = engine.samples[engine.samples.len() - 1].arc_length;
+        let (mut worst_sweep, mut worst_pos) = (0.0_f32, 0.0_f32);
+        let mut p = 0.0_f32;
+        while p < track_end {
+            let w_lo = p + NEAR_PLANE;
+            let w_hi = (w_lo + VIEW_DISTANCE).min(track_end);
+            let steps = ((w_hi - w_lo) / SEGMENT_LENGTH).ceil() as usize;
+            let mut sweep = 0.0_f32;
+            for i in 0..=steps {
+                let s = (w_lo + i as f32 * SEGMENT_LENGTH).min(w_hi);
+                sweep += engine.sample(s).curvature.abs() * SEGMENT_LENGTH;
+            }
+            if sweep > worst_sweep {
+                worst_sweep = sweep;
+                worst_pos = p;
+            }
+            p += SEGMENT_LENGTH;
+        }
+        assert!(
+            worst_sweep < TAU,
+            "worst window sweep {worst_sweep:.3} rad ({:.1}°) at p={worst_pos:.1} ≥ 2π — FACT B broken",
+            worst_sweep.to_degrees()
+        );
```

---

## Group ② — calibration (durable learning)

**Near-empty, and that is the honest result.** Six of track-T's seven findings teach the *next*
reviewer nothing new — they map to rules **already** in CODE_REVIEW.md Part III: T5/T6 are the
verbatim "No stored derived data" / "No constant-as-field" craft rows; T1/T4/T7 are §7
(lying/stale/consistency comments); T3 is §3 (silent default). track-C missed them not from a
calibration blind spot but because it was, by its own header, a **consolidation/status-update, not a
re-audit** — it never re-scanned `camera.rs` / the renderer idioms. **The delta is scope, not
calibration** ⇒ `harvested* = logged "no delta"` (I.2e) for those six.

**One candidate delta** — T2's lesson (a single-use *thin wrapper* like `Camera::project_quad`
belongs **inlined**, not on the type's public API) is the one thing **not** already written down. It
needs careful wording, and getting it wrong is a trap I nearly shipped: a naïve "minimize `pub`
surface" rule **contradicts this very plan.** It would indict Fix 4's `pub curvature()` (callers both
in-module) and the retained `edge`/`right_x` selectors (after Fix 5, `right_x/right_z`'s only caller
is in-module `edge()`) — but those are **§4 data-selectors §4 *wants* public** — and it fights the
existing rule's stated reason that the `tests/` integration crates (separate crates) need full `pub`,
not `pub(crate)`. The row below carves both out and targets only single-use thin wrappers; `pub
project_quad` (one call site `lib.rs:218`, a thin wrap of `project`, no test) is the clean instance.
**You own calibration** (you filed T2) — ratify the carved form, or log "no delta."

**Resolved (2026-06-08): R5 ratified + applied** to Part III. Your review of R5 then surfaced a
**second harvest**: the `tests/`-location idiom was *un*recorded — the docs' "mark `pub` when
extracting" reason was intra-crate (parent/child) only, **missing the separate-test-crate driver**
that makes geometry internals `pub` / `#[wasm_bindgen(skip)] pub`. Now added as a **Part IV**
do-not-flag entry ("don't flag a `pub`-for-`tests/`-reach as over-exposure"). That second item is the
machine working as designed: the delta between my review and yours *is* the calibration signal (I.1).

```diff
--- a/.claude/CODE_REVIEW.md
+++ b/.claude/CODE_REVIEW.md
@@ Part III · Rust craft rules  [harvested from wasm-batch track-T (T2)] @@
 - **Name intermediates in multi-step derivations** — `TAN_75_DEG` then
   `CAMERA_DEPTH = 1.0 / TAN_75_DEG`, never a bare `0.2679491924`. Keeps the chain
   traceable line-by-line (the trace-every-line veto, Core Principle 2).
+- **Inline a single-use thin wrapper; don't widen the API for it.** A method that (a) has exactly
+  one call site, (b) is a thin combinator over an existing operation — *not* a §4 data-selector that
+  hides a type's representation — and (c) is pinned by no test, belongs **inlined at that call site**,
+  not on the type's public API; the one-abstraction-level (§6) win it bought is preserved inline.
+  **Carve-outs — do NOT flag:** (i) §4 data-selectors on public types (`edge`, `curvature`,
+  `right_x`, `tangent_x`): §4 *wants* these reachable, and the existing "operation on a type is an
+  `impl` method" idiom keeps them `pub`; (ii) anything a `tests/` integration crate calls — those are
+  **separate crates**, so they need full `pub` (not `pub(crate)`); this is the existing "mark fields
+  `pub` when extracting" rule's reason, not a contradiction of it. Visibility is the *secondary*
+  lever: a kept method with no cross-module/test consumer may simply be private (cf. T5's new private
+  `Camera::right()`). (wasm-batch track-T T2: `Camera::project_quad` — one call site, a thin wrap of
+  `project`, no test — is the clean instance, inlined by T2. It is *not* a visibility tweak: the
+  method is removed, not privatised.)
```

---

## Test gate (runs at `settle`, on your go-ahead — not yet run)

- **ADVISORY-only** (Group ① advisory + skip Mode 1): all **20** existing tests stay green — every
  fix is behaviour-preserving (Fix 1/4/5 are pure renames/extractions; T1–T7 are comments + a
  proven-identical clamp/cull/derivation). `cargo clippy` clean (the `vec::sub`
  `should_implement_trait` `#[allow]` is pre-existing).
- **With Mode 1** (`fix` ruling): **22** green (+`encoded_to_segments_empty_input_yields_no_segments`,
  +`empty_segment_list_yields_empty_table`).
- **+Optional Fix 7**: still the same count (it rewrites a test body, adds none); the assert must
  still pass (worst sweep ≈ 3.0 rad < 2π).

**Ran at apply (2026-06-08):** `cargo test` → **22 passed, 0 failed** (lib_test 7, polyline_test 9
incl. `encoded_to_segments_empty_input_yields_no_segments`, track_test 6 incl.
`empty_segment_list_yields_empty_table`); the rewritten FACT B sweep and the `p.edge(sign)` collapse
both pass. `cargo clippy --all-targets` → **clean, no warnings** (the `vec::sub` `should_implement_trait`
`#[allow]` is pre-existing). `page.tsx` formatted with the repo's prettier.

## Decisions for you (the adjudicate step)

1. **Mode 1 (§2):** `fix` (recommended — apply both contingent blocks) or `defer` (Part-IV note +
   separate ticket, drop them).
2. **Optional Fix 7:** include the position-sweep hardening, or leave the single-position test (its
   comment is already honest)?
3. **Group ②:** ratify the one *Minimize Public Surface* Part III row, or log "no delta"?
4. **Process / housekeeping (out of source-fix scope, noted not diffed):** author a
   `harden-from-polyline` RFC for the FSM, or apply on approval since the approach is settled? And —
   this plan supersedes the Mode-1 content of `from-polyline-hardening-diff-plan-20260607.md`; tombstone
   that file → here once applied?
