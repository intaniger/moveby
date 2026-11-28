---
reviewer: tiger
subject: wasm-engine (batch)
date: 2026-06-08
verdict: SHIP — 7 ADVISORY (craft/clarity), no BLOCKING
paired_with: wasm-batch-review-20260608.md
---

<!--
  Track-T report — Tiger's INDEPENDENT review (CODE_REVIEW.md Part I, track T) for the
  packages/wasm-engine BATCH review. Authored with Claude as a structuring companion; the
  findings, severities, and dispositions are Tiger's. This track joins the consolidated
  track-C batch (wasm-batch-review-20260608.md) at reconcile.

  Provenance: this file began as the adjustable-dash track-T (its first finding, T1 on
  VIEW_DISTANCE, predates the rename and is a wasm-engine consts.rs item, so it carries over).
-->

## Track-T report

**Scope** — Subject: `packages/wasm-engine` (batch). Track-T runs INDEPENDENT of track-C's consolidated batch (`wasm-batch-review-20260608.md`); overlap is reconciled at join, not pre-merged here.

**Findings**

| Principle | Reasoning | Proposed diff |
|---|---|---|
| `[Comment That Lies / Intention-Revealing]` · `[ADVISORY]` · `consts.rs:9-12` | The doc-comment on `VIEW_DISTANCE` ends "…never hand-picked," and the clause **dangles**: its true subject is the derived quad budget, but a reader skimming the constant's own comment binds it to `VIEW_DISTANCE = 128.0`, which is itself a hand-picked literal — so the comment reads as self-contradictory. Two further inaccuracies: (1) it says the per-frame quad **count** is derived, but `lib.rs:118` derives `max_quads` as a `Vec::with_capacity` **budget** (upper bound = the all-arc case); the actual count is `interior + 1` from the `partition_point` window (`lib.rs:159-161`), far smaller once straights merge — "count" should be "budget/upper bound." (2) The comment never names what "never hand-picked" is *contrasting against* — the retired `DRAW_DISTANCE = 96` strip count that `merge-straight-quads.md` (Decision, 2026-06-06) replaced precisely to stop hand-picking a count: "name it as a derived intermediate, don't hand-pick 96." Fix: make the subject unmissable — the quad budget is derived from **both** `VIEW_DISTANCE` and `SEGMENT_LENGTH` — and cite the lineage. | Fix T1 ↓ |
| `[Minimize Public Surface / YAGNI]` · `[ADVISORY]` (project-calibrated; not a book violation) · `camera.rs:84-94` | `Camera::project_quad` is a **single-use `pub` method** (sole caller `lib.rs:218`; **no test** exercises it — confirmed by grep) that widens `Camera`'s public API for one internal renderer use. It was introduced as review **T3** of the f85dbbd merge refactor to lift the renderer's all-or-nothing corner cull out of an inline 4-arm tuple `match` and restore one-abstraction-level (Core Principle 6) in `vertex_buffer`. That §6 win does **not** require the abstraction to live on `Camera`: an inline iterator at the call site keeps the loop body at one altitude while removing the public method. Replace the method with the standard Rust "map-then-all-or-nothing" idiom — an `Iterator<Item = Option<_>>` collected into `Option<Vec<_>>` short-circuits to `None` if any corner is culled — and `let-else { continue }`. This is **not** a reversal of T3 (the §6 altitude it bought is preserved); it refines *where* the abstraction lives and narrows the API surface. **Tradeoff (named, Tiger-accepted):** `collect::<Option<Vec<_>>>()` heap-allocates a 4-element `Vec` per quad per frame (~hundreds/frame), in tension with **Core Principle 1** (minimal per-frame allocation; the merge RFC's non-functional rule "no per-frame allocation beyond the existing `vertex_buffer` Vec"). A zero-alloc local-closure form (`\|c\| Some([cam.project(c[0])?, …])`) was considered and set aside in favour of the iterator's combinator clarity; the alloc is accepted deliberately. (Array-native `[T;4]::try_map` would be alloc-free but is nightly-only — unusable on stable.) Recorded so reconcile weighs the alloc with eyes open rather than missing it. | Fix T2 ↓ |
| `[Fail Loud, Not Silent]` · `[ADVISORY]` (latent §3 — BLOCKING-class *pattern*, **unreachable today** ⇒ advisory) · `lib.rs:226-227` | The centre-line fallbacks `cam.project(bottom.center).map(\|(x,_,_)\| x).unwrap_or(0.0)` (and the `top` twin) are **unreachable** yet silent-failure-shaped. *Proof:* `cz(P)=dot(P−pos,forward)` is affine and `center` is the 3-D midpoint of its corners, so `cz(center)=(cz(bL)+cz(bR))/2`; the quad reaches line 226 only if all four corners cleared `cz ≥ 1e-4`, and the mean of two such values is `≥ 1e-4`, so `project(center)` is necessarily `Some` and `unwrap_or` never fires. *§3 angle:* were `0.0` (= NDC screen-centre) ever used, `offset = ndc_x − 0` silently pins the dashed centre-line to mid-screen — garbled output, not a cull or a loud failure; it also mismatches the corners' all-or-nothing policy. Robust under hills (`cz` stays affine, `center` stays the midpoint regardless of `y`). *(Not `panic!`-fixable: CLAUDE.md forbids a `panic!`/`expect` in the per-frame hot path.)* Fix: fold the two centres into the **same all-or-nothing projection** as the corners — one cull, no fallback. | Fix T3 ↓ |
| `[Intention-Revealing / Consistency-with-Idiom]` · `[ADVISORY]` · `lib.rs:168-177` | The per-quad boundary selection uses two `if qi == 0 { w_lo } else { samples[start+qi-1].arc_length }` / `if qi == interior { w_hi } else { … }` blocks — branchy edge special-casing that is the **outlier** in a function that otherwise clamps with combinators (`w_hi = (…).min(track_end)` :147, `s.max(0.0)` :272, `.clamp(0.0,1.0)` :296). The edge cases are just clamps of already-valid bracket samples: `s_bottom = samples[start+qi-1].arc_length.max(w_lo)`, `s_top = samples[start+qi].arc_length.min(w_hi)` — branch-free, alloc-free, `.rev()` unchanged, and matching the file's own idiom. *Proven identical:* (1) `start ≥ 1` since `samples[0].arc_length = 0 < w_lo = position+NEAR_PLANE`, so the `start+qi-1` index never underflows and `idx < start ⇒ arc_length ≤ w_lo` makes `.max(w_lo)` snap to `w_lo` at `qi=0` and no-op for `qi≥1`; (2) `end ≤ len−1` since `samples[len−1].arc_length = track_end ≥ w_hi`, so `samples[start+interior]=samples[end]` is in-bounds and `.min(w_hi)` snaps to `w_hi` at `qi=interior`, no-op otherwise. Holds for the merge case `interior=0` → `[w_lo, w_hi]`. The two invariants warrant a one-line comment so the `start+qi-1` `−1` stays traceable (Core Principle 2). *(The fully data-driven `[w_lo, …, w_hi].windows(2).rev()` form reads well but allocates a per-frame Vec (≤~257), against Core Principle 1 — declined; the clamp form gets the clarity for free.)* | Fix T4 ↓ |
| `[Hide the Representation / No Derived Fields]` · `[ADVISORY]` (§4) · `camera.rs:21,44-48,71` | `Camera.right` is a **stored field derived from `forward`**: `right = up × forward`, which for world-up collapses to the trig-free `right = (forward.z, 0, −forward.x)` (verified: `forward=(sinθ,0,cosθ) ⇒ (cosθ,0,−sinθ)` = current `right`; the `y`-term is `0` for any `forward.y`, so it holds under hills — assumes only *no banking*). It is currently built via a **parallel trig path** (`point.right_x()/right_z()`) independent of `forward`, so nothing keeps the basis orthonormal by construction — change the heading convention or `forward` formula and `right` can silently drift (§4 / §13). This is exactly what `TrackPoint` avoids by storing only `heading` and deriving `tangent`/`right` on demand (track.rs:52). **Sole consumer is `project()` (camera.rs:71)**; the struct is built only in `at()`; no external `.right` access, no test — so dropping the field is fully contained. Fix (b): remove the field, derive via a `right()` method off `forward`. Cost is negligible (a component swap; `project` is hot but the swap is trivial, and there is one `Camera` per frame). Removes the drift risk and the redundant `cos/−sin` recompute. The new `right()` is **private** (sole caller `project()`; no cross-module consumer — same Minimize-Public-Surface reasoning as T2). *(`up` is likewise a stored constant — `cy = ray.dot(up) ≡ ray.y` — left out of scope.)* **Lifecycle note:** this drops camera's use of `TrackPoint::right_x/right_z`, but after T5 + track-C Fix 5 those survive as `edge()`'s selectors (one consumer) — **do not remove them**; the compiler enforces this anyway. | Fix T5 ↓ |
| `[Hide the Representation / No Derived Fields]` · `[ADVISORY]` (§4) · `camera.rs:22,50-54,72` | `Camera.up` is a **stored compile-time constant** — `(0,1,0)`, the world-up, built into a per-frame field. (Framing note: `Vec3` is a stack value, not a heap allocation, so the win is §4 don't-store-a-constant consistency, not "avoiding an alloc"; the field costs 12 bytes/`Camera` + 3 trivial stack writes/frame.) Since `up` is world-up, `cy = ray.dot(up) ≡ ray.y` exactly, so the field carries no information `project()` can't read directly. Fix (b): drop the field and the `at()` construction, and compute `cy = ray.y` in `project()`. Sole consumer is `project()` (camera.rs:72) → fully contained. **Accepted tradeoff:** this breaks the three-symmetric-dots story (`cx,cy,cz` = `ray·right`, `ray·up`, `ray·forward`) that the `project()` doc-comment teaches — `cy` becomes the odd one out; a comment keeps it traceable (`= dot(ray, world-up)`, Core Principle 2). Also update the doc-comment step 3 so it doesn't lie (§7). *(Leaves T5's `right` as a method and `up` eliminated — deliberately asymmetric: `right` is derived-from-`forward`, `up` is a bare constant.)* | Fix T6 ↓ |
| `[Comment That Lies / Stale Comment]` · `[ADVISORY]` (§7) · `track.rs:177-181` | The `// ── Tests ──` section header + convention prose is **dangling**: the file ends at line 181 with **no tests following** (confirmed — no `#[test]`/`mod tests` in `track.rs`). The tests were moved to `tests/track_test.rs` in the src→`tests/` migration; `lib.rs` and `polyline.rs` had their headers cleaned in that pass, but `track.rs` is the **lone straggler** announcing a section of itself that no longer exists. The convention prose ("each test names the geometric scenario, derives expected values from the integral formula in plain arithmetic… read these as a specification") is valuable test-philosophy and is **not** carried in `track_test.rs`'s `//!` header (which only notes the relocation). Fix: relocate the prose to `tests/track_test.rs`'s module doc-comment (where the tests actually are) and delete the orphaned header from `track.rs`. | Fix T7 ↓ |

**Fix T1** — `[Comment That Lies / Intention-Revealing]` consts.rs:9-12
```diff
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@ -7,9 +7,11 @@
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
```

**Fix T2** — `[Minimize Public Surface / YAGNI]` camera.rs:84-94 (delete) + lib.rs:210-221 (inline)
```diff
--- a/packages/wasm-engine/src/camera.rs
+++ b/packages/wasm-engine/src/camera.rs
@@ impl Camera {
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
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ vertex_buffer()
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
+            // Project all 4 corners; skip the strip if any is behind the camera.
+            // collect::<Option<_>>() short-circuits to None the instant one corner culls.
+            let Some(p) = [bottom_left, bottom_right, top_right, top_left]
+                .into_iter()
+                .map(|c| cam.project(c))
+                .collect::<Option<Vec<_>>>()
+            else {
+                continue;
+            };
+            // A Vec (unlike the old [_;4]) doesn't array-pattern-match in the let-else above,
+            // so re-bind to the named corners the emit calls below use. The else is unreachable
+            // (collect yields exactly 4) — `continue` is a harmless guard for the refutable slice.
+            let [proj_bottom_left, proj_bottom_right, proj_top_right, proj_top_left] = p[..] else {
+                continue;
+            };
```

> **Downstream:** the six `emit(proj_bottom_left, …)` calls (`lib.rs:249-255`) are unchanged — the
> second `let` keeps the named bindings. The extra destructure line is the cost of `Vec` over the
> method's `[_;4]` return (recorded in the finding's tradeoff). `Camera`'s only remaining projection
> entry point becomes `project()`.

**Fix T3** — `[Fail Loud]` lib.rs:226-227 (fold centres into the cull; shown atop Fix T2's collect form)
```diff
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ vertex_buffer()  (corner projection, post-T2)
-            let Some(p) = [bottom_left, bottom_right, top_right, top_left]
+            // Project the 4 corners AND both edge centres in one all-or-nothing cull, so the
+            // centre never silently falls back to 0.0. (centre cz = mean(corner cz) ⇒ it can only
+            // cull when a corner already culls, so this never changes the cull outcome.)
+            let Some(p) = [bottom_left, bottom_right, top_right, top_left, bottom.center, top.center]
                 .into_iter()
                 .map(|c| cam.project(c))
                 .collect::<Option<Vec<_>>>()
             else {
                 continue;
             };
-            let [proj_bottom_left, proj_bottom_right, proj_top_right, proj_top_left] = p[..] else {
+            let [proj_bottom_left, proj_bottom_right, proj_top_right, proj_top_left,
+                 proj_bottom_center, proj_top_center] = p[..] else {
                 continue;
             };
@@ centre NDC-x for the stripe offset
-            let bottom_center_x = cam.project(bottom.center).map(|(x, _, _)| x).unwrap_or(0.0);
-            let top_center_x = cam.project(top.center).map(|(x, _, _)| x).unwrap_or(0.0);
+            let bottom_center_x = proj_bottom_center.0; // .0 = ndc_x
+            let top_center_x = proj_top_center.0;
```

**Fix T4** — `[Intention-Revealing / Consistency-with-Idiom]` lib.rs:168-177 (edge cases are clamps)
```diff
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ for qi in (0..=interior).rev() {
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
+            // window edges (start ≥ 1 because samples[0].arc_length = 0 < w_lo; end ≤ len-1
+            // because samples[last].arc_length = track_end ≥ w_hi), so the edge cases are just
+            // clamps: .max(w_lo) snaps to w_lo at qi==0 (no-op inside), .min(w_hi) to w_hi at the far end.
+            let s_bottom = self.samples[start + qi - 1].arc_length.max(w_lo);
+            let s_top = self.samples[start + qi].arc_length.min(w_hi);
```

**Fix T5** — `[Hide the Representation]` camera.rs (drop the derived `right` field, derive on demand)
```diff
--- a/packages/wasm-engine/src/camera.rs
+++ b/packages/wasm-engine/src/camera.rs
@@ pub struct Camera {
     pub pos: Vec3,     // world-space eye position
     pub forward: Vec3, // unit look direction
-    pub right: Vec3,   // unit rightward direction
     pub up: Vec3,      // unit upward direction
 }
@@ pub fn at(point: &TrackPoint) -> Camera {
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
             // World up — flat road, no banking.
             up: Vec3 { x: 0.0, y: 1.0, z: 0.0 },
         }
     }
+
+    /// Right vector, derived from forward (= up × forward for world-up):
+    /// right = (forward.z, 0, −forward.x). Not stored — orthonormal to forward by construction.
+    /// The y-term is 0 for any forward.y, so this also holds under hills (assumes no banking).
+    /// Private: the only caller is `project()` (no cross-module consumer) — cf. T2.
+    fn right(&self) -> Vec3 {
+        Vec3 { x: self.forward.z, y: 0.0, z: -self.forward.x }
+    }
@@ pub fn project(&self, world: Vec3) -> Option<(f32, f32, f32)> {
         let ray = world.sub(self.pos);
-        let cx = ray.dot(self.right);
+        let cx = ray.dot(self.right());
         let cy = ray.dot(self.up);
         let cz = ray.dot(self.forward);
```

**Fix T6** — `[Hide the Representation]` camera.rs (drop the constant `up` field; `cy = ray.y`)
```diff
--- a/packages/wasm-engine/src/camera.rs
+++ b/packages/wasm-engine/src/camera.rs
@@ pub struct Camera {
     pub pos: Vec3,     // world-space eye position
     pub forward: Vec3, // unit look direction
-    pub up: Vec3,      // unit upward direction
 }
@@ pub fn at(point: &TrackPoint) -> Camera {
             forward: Vec3 {
                 x: point.tangent_x(),
                 y: 0.0,
                 z: point.tangent_z(),
             },
-            // World up — flat road, no banking.
-            up: Vec3 { x: 0.0, y: 1.0, z: 0.0 },
         }
     }
@@ project() doc-comment
-    ///   3. cy  = dot(ray, up)                 (how far above camera)
+    ///   3. cy  = ray.y                        (height above camera; ≡ dot(ray, world-up))
@@ pub fn project(&self, world: Vec3) -> Option<(f32, f32, f32)> {
         let cx = ray.dot(self.right());
-        let cy = ray.dot(self.up);
+        let cy = ray.y; // = dot(ray, world-up (0,1,0)); up is a constant, not stored
         let cz = ray.dot(self.forward);
```

> **Combined effect of T5 + T6 on `Camera`.** The struct shrinks to `{ pos, forward }`; `right` becomes a
> private derived method, `up` disappears into `cy = ray.y`. `project()`'s three lines stop being three
> uniform dots — `cx` dots a derived `right()`, `cy` is a direct `.y`, `cz` dots `forward`. Accepted.

**Fix T7** — `[Stale Comment]` track.rs:177-181 (relocate the prose, delete the orphaned header)
```diff
--- a/packages/wasm-engine/src/track.rs
+++ b/packages/wasm-engine/src/track.rs
@@
     samples
 }
-
-// ── Tests ─────────────────────────────────────────────────────────────────────
-//
-// Each test names the geometric scenario, derives expected values from the
-// integral formula in plain arithmetic, and asserts the geometric claim —
-// not just "output matches numbers". Read these as a specification.
--- a/packages/wasm-engine/tests/track_test.rs
+++ b/packages/wasm-engine/tests/track_test.rs
@@
 //! Track-geometry unit tests, relocated out of `src/track.rs` (all tests live in `tests/`).
+//!
+//! Each test names the geometric scenario, derives expected values from the integral formula
+//! in plain arithmetic, and asserts the geometric claim — not just "output matches numbers".
+//! Read these as a specification.
```

---

## Verdict & reconcile notes

**SHIP — 7 ADVISORY, no BLOCKING.** Every finding is craft/clarity. T3 is a latent §3 *pattern* but proven **unreachable today** (and robust under hills), so it carries advisory weight; no live correctness defect was found in the reviewed `wasm-engine` code.

| # | Location | Principle | Fix |
|---|----------|-----------|-----|
| T1 | `consts.rs:9-12` | Comment dangles / Intention-Revealing | reword `VIEW_DISTANCE` quad-budget comment + cite `merge-straight-quads.md` |
| T2 | `camera.rs:84-94` | Minimize Public Surface / YAGNI | single-use `pub project_quad` → inline `map().collect::<Option<Vec>>()` |
| T3 | `lib.rs:226-227` | Fail Loud, Not Silent (latent §3) | fold centres into the all-or-nothing cull (no `unwrap_or(0.0)`) |
| T4 | `lib.rs:168-177` | Intention-Revealing / Consistency-with-Idiom | edge cases are clamps: `.max(w_lo)` / `.min(w_hi)` |
| T5 | `camera.rs` (`right`) | Hide the Representation (§4) | drop derived `right` field → private `right()` from `forward` |
| T6 | `camera.rs` (`up`) | Hide the Representation (§4) | drop constant `up` field → `cy = ray.y` |
| T7 | `track.rs:177-181` | Comment That Lies (§7) | relocate convention prose to `track_test.rs`, delete orphan header |

**Apply-order / interactions (for settle):**
- **T2 → T3:** T3's fix is written atop T2's `collect` form (extends the projected set to 6). Apply T2 first.
- **T5 + T6** both shrink `Camera`; combined, the struct → `{ pos, forward }`.
- **T5 ↔ track-C Fix 5:** after both land, `TrackPoint::right_x/right_z` survive only inside `edge()` — **do not remove** (compiler enforces; T5 lifecycle note).

**Overlap with track-C (`wasm-batch-review-20260608.md`):** the *only* overlap is the corner-construction DRY at `lib.rs:189-208` (track-C **Fix 5** → `TrackPoint::edge(sign)`); track-T did **not** re-file it. All 7 track-T findings are otherwise **novel** — track-C touched none of `consts.rs:9-12`, `camera.rs`, `lib.rs:168-177`/`226-227`, or `track.rs:177-181`. So reconcile is mostly a **union**, with one finding to dedupe.

**Working tree:** track-T applied **none** of its fixes — they are proposals for `settle`. (The `wasm-engine` source carries unrelated working-tree edits that predate this review; none originate from track-T, which authored only this markdown.)
