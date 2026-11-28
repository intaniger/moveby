---
reviewer: tiger (companion draft — biased to Tiger, NOT yet ratified)
subject: rfc-hills@9416c1d
date: 2026-06-10
status: TRACK-T COMPLETE — the `t` event (Tiger, 2026-06-13): T-1 + T-4 agreed · T-3 settled (a) · T-6 + T-7 staked · T-2 + T-5 removed
verdict: pending reconcile
paired_with: rfc-hills-9416c1d-claude-20260610.md
---

<!--
  Track-T report — Tiger's INDEPENDENT review (CODE_REVIEW.md Part I, track T) of rfc-hills@9416c1d.
  Authored this session as a COMPANION DRAFT at Tiger's explicit request ("my companion ... biased to
  my opinion", the wasm-batch-review-tiger precedent). Per feedback_no_settle_before_track_t_finished:
  the findings/severities/dispositions below are PROVISIONAL PROPOSALS for Tiger, each reproduced
  against the live tree — NOT a verdict stamped in his name. No terminal verdict is claimed in Tiger's
  voice (the recommendation is the companion's, explicitly pending his ratification); no
  reconcile/adjudicate/settle, no diff-plan — the machine holds at (C, ¬T) until Tiger works the
  changeset and signals track-T complete. Source tree UNTOUCHED (proposals only).
  UPDATE 2026-06-13: Tiger adjudicated every finding in-session and signaled the `t` event
  ("All right, I will ask another agent to reconcile afterward") — the join (C, T) is satisfied;
  reconcile/adjudicate/settle are delegated to a follow-up agent. See status + the closing block.
-->

## Track-T report (companion draft — biased to Tiger)

**Scope** — Subject: the `rfc-hills@9416c1d` changeset (hills RFC: per-segment `slope` ≙ vertical
curvature; `y` + `surface_length` integration; camera rides the road; optional elevation channel
through `from_polyline(encoded, encodedElevation?)`). Lens: **does this fit *this* renderer** — not a
book-page audit. Track-T runs INDEPENDENT of track-C (`rfc-hills-9416c1d-claude-20260610.md`); overlap
is reconciled at the join, not pre-merged here.

**What I reproduced before writing (per `feedback_verify_review_finding_before_fixing`):**
- `cargo test` on the live worktree at `9416c1d`: **40 passed, 0 failed** across 8 binaries (lib 0,
  depth_test 2, elevation_test 2, lib_test 5, polyline_test 20, real_world_test 2, track_test 9).
- **Cull-defeat experiment** — mutated `camera.rs:77` to `if false && cz < CULL_MIN_CZ` → still **40/40
  green, 0 failures**. The near-clip `None` branch has zero test signal (T-1). Restored after.
- **New geometry, traced + recomputed:** `integrate_track`'s `y0`/`s_surf0` accumulators and the
  `sample()` lerp of `y`/`surface_length` are correct — the table places a node at every segment
  boundary, so `sample()` never interpolates across a slope discontinuity; both channels are linear in
  `arc_length` within a segment ⇒ the lerp is exact. `track_test` pins rise = `g·L`, surface =
  `√(1+g²)·L`, and the climb-then-descend telescopes to net 0. **This is clean — I concur with track-C.**
- **Ruler isolation ("two rulers never mix"):** confirmed the dash-ruler switch is isolated to the
  dash. `w_lo`/`w_hi`/`track_end`, the `partition_point` quad boundaries, and the geometry corner
  arc-lengths `s_bottom`/`s_top` all still read `arc_length`; **only** `dash_anchor(player.surface_length)`
  and the emitted per-corner dash `s` (`bottom/top.surface_length`) moved to the slant ruler. The
  geometry stays horizontal. Clean.

**Findings**

| # | Principle · severity · site | Reasoning (Tiger's lens) | Proposed direction |
|---|---|---|---|
| **T-1** | `[Design must be verifiable / §8 test-seam]` · **[BLOCKING by the project's own gate]** · `camera.rs:77` (+ `tests/elevation_test.rs`) | The near-clip cull (`cz < CULL_MIN_CZ` → `None`) has **no test pinning the `None` outcome** — reproduced: defeating it leaves all 40 tests green. §1 of the book-principles table is **[BLOCKING]** and names **near-clip** as one of the three riskiest-geometry areas the gate MUST cover, so an untested cull is the opposite of a deliberate idiom here. **In-scope for hills, not just a pre-existing gap:** hills edits `camera.rs` (`pos.y`) and adds `depth_is_independent_of_elevation` *claiming cull-transparency* (§3) — but that test feeds only in-front corners (`.expect(Some)`) and **never exercises the cull firing**, so hills' own load-bearing claim ("elevation cannot make an in-front vertex cull, nor vice-versa") is itself ungated. Shared in substance with track-C's Fix 4 (reconciled at the join). | One test that lifts a corner *across* the cull boundary and asserts the cull outcome is **identical flat-vs-hilly** (`cz < CULL_MIN_CZ` ⇒ `None` at both `y=0` and `y=h`; an in-front corner ⇒ `Some` at both). This closes **both** the bare-`None` gap AND hills' §3 cz⊥cull claim in one assertion — a tighter fit to *this* RFC than a generic Some/None test. **AGREED (Tiger, 2026-06-13)** — rides the settle. Diff: **Fix T-1 ↓**. |
| **T-3** | `[Fail loud, not silent / §7]` · **[ADVISORY]** · `polyline.rs` `dedupe` (`elevs.filter(\|e\| e.len() == pts.len())`) | **track-C missed this.** When the elevation channel length ≠ pre-dedupe vertex count, `dedupe` **silently drops the whole channel → flat road**, no signal. Per `feedback_build_time_input_not_untrusted` the build-time threat model sets *severity* (→ ADVISORY), **not existence** — so this is a real finding, not a non-finding. The sharp point: `from_polyline` **already rejects other bad build-time input loudly** (empty/truncated polyline → `Err` across the seam, per its own docstring) — silently flattening a length-mismatched elevation channel is **inconsistent with the function's own established discipline**. A developer who ships a hilly route with a misaligned channel sees a flat road with zero feedback. | Present both sides for Tiger to settle: **(a) fail loud** through the existing `Result` seam (an `Err`, matching the empty/truncated-polyline precedent) so a producer bug surfaces; vs **(b) keep graceful degradation** to the flat road (the optional channel "absent") but make it **observable** (a one-line debug signal). Flat-is-safe is defensible — but *silent* flat is the issue. **SETTLED: variant (a), fail loud (Tiger, 2026-06-13)** — with two architectural rulings: (1) the seam speaks a **short STABLE code** (`ELEV_MISMATCH`); the JS binding translates it into the human-readable message — no `format!`/English prose in the shipped `.wasm`; (2) **WASM never calls the console** — observability/presentation is the JS side of the boundary, so variant (b) is rejected **as a class**, not merely dispreferred. Diff: **Fix T-3 ↓**. Disposition: **rides the settle** (Tiger-adjudicated). |
| **T-4** | `[Comment that lies / stale comment]` · **[ADVISORY]** · `lib.rs:211` | **track-C missed this**, and it sits **inside the function hills changed**. The comment `// 4 world-space corners of this strip's road surface (y = 0: road is flat).` directly contradicts the hills edit: `edge()` now returns `y: self.center.y`, so the corners carry the centreline elevation. A comment asserting the opposite of the code it heads is exactly what Core Principle 2 (trace every line) is allergic to — it actively misleads the tracer. | Retarget the comment: the corners now inherit `center.y` (cross-section stays horizontal — no banking, a Non-goal); drop the "y = 0: road is flat" clause. **AGREED (Tiger, 2026-06-13)** — rides the settle. Diff: **Fix T-4 ↓**. |
| **T-6** | `[One altitude / decide optionality once — §13/§25]` · **[ADVISORY — STAKED BY TIGER, LGTM'd 2026-06-13]** · `polyline.rs` (`encoded_to_segments` → `dedupe` → `xz_to_segments`) | **Tiger's own finding** (his instinct, interrogated over three rounds — closure mechanics, memory model, assert flavor — then approved; companion supplied grounding). The `Option` elevation channel is re-interrogated at every floor: `.map(decode_elevation)`/`.as_deref()` threading at the entry; `filter(len==)` + a two-arm `match` in `dedupe` whose **duplicated loop bodies are the sole reason the `fresh` closure exists**; a per-edge `match elevs` in `xz_to_segments` — "is elevation present?" re-asked **4438×** on the deployed route. Optionality is a **boundary fact, not a pipeline fact**; threading `Option` through every layer recreates per-layer re-checking (Clean Code "Don't Pass Null"'s Rust cousin). | **Canonicalize the optionality once at the boundary** (absent/mismatched → the LEVEL profile; flat = `Δe = 0 ⇒ slope = 0`, arithmetic not branching); `dedupe(Vec, Vec) → (Vec, Vec)` collapses to ONE zipped loop (`fresh` dissolves into its single use site); `xz_to_segments(&[..], &[f32])` gains the `debug_assert_eq!` 1:1 entry contract (Tiger-approved flavor: violators exist only in debug builds, zero shipped bytes). Full diff, tradeoffs, test churn + new pin test: **Fix T-6 ↓**. Disposition: **rides the settle after the join** (no tree edit now; diff-plan at settle). |
| **T-7** | `[Silent fallback masks a contract violation / one invariant, one owner — §7]` · **[ADVISORY — STAKED BY TIGER, LGTM'd 2026-06-13]** · `polyline.rs` `xz_to_segments` (Stage 4a: the `lengths[i] > 1e-9` guard) | **Tiger's catch** ("it's already done at the `dedupe` call, no?") — confirmed. The guard re-checks, per edge (4438× deployed), what `dedupe` already guarantees: consecutive distance ≥ 1e-9 (its doc comment claims division safety as its job: "a zero-length edge produces κ = ±∞"). The function itself contradicts the guard: `κ` divides by the SAME `lengths[i]` unguarded one line up — one invariant, two beliefs. As seam defense it is worse than nothing: float division never panics (IEEE-754), so on un-deduped input `κ` already goes `inf`/`NaN` while the guard launders `slope` into a plausible `0.0` — masking the misuse on exactly the channel it touches (T-3's silent-flatten disease in miniature). Its boundary even mismatches the guarantor (`>` vs dedupe's `>=`). Hills-vintage defensiveness, not an inherited invariant. | Drop the guard — `slope` trusts `dedupe` exactly as `κ` does; spell the shared precondition ONCE as a `debug_assert!` over `lengths` after Stage 2 (covers BOTH divisions, names the owner, zero shipped bytes). **Fix T-7 ↓** (layered on Fix T-6). Disposition: **rides the settle** (Tiger-adjudicated). |

*(T-2 — the `lib.rs:104-105` velocity dev-toggle / magic-number item — and T-5 — the `consts.rs`
crest-comment `s≈230`→`s≈260` nit — **removed from this review by Tiger, 2026-06-13**. The numbering
gaps are deliberate, no renumber (`feedback_renumber_grep_all_refs`). Track-C's paired findings on the
T-2 lines stay track-C's, to be adjudicated at the reconcile; T-5 had no track-C pair, so it leaves
the review entirely.)*

**Calibration — explicitly NOT findings (do-not-flag, lest manufactured-thoroughness):**
- `pub fn dedupe` / `pub fn xz_to_segments` — `pub` SOLELY for the separate `tests/` crate to reach
  them. The blessed `feedback_tests_folder_pub_idiom` (CODE_REVIEW.md Part IV); **not** a §4/§11
  over-exposure. The diff even documents it inline ("`pub` SOLELY so the separate test crate…"). Correct.
- The **new geometry** (slope/`surface_length` integration, dedupe-in-lockstep, the `sample()` lerp,
  the per-edge `slope = Δe/L` derivation, the telescoping net-rise) — independently traced + the suite
  exercises it (`track_test` ×3, `polyline_test` ×3, `real_world_test` ×1). **Clean.**
- `page.tsx` 2-arg `from_polyline` wiring + the velocity tweak — intentional caller-side wiring. No
  separate finding here (the velocity item itself was T-2 — removed by Tiger; note above).

### Fix T-1 — pin the near-clip cull, on both sides of the fence (AGREED — Tiger, 2026-06-13)

The lone BLOCKING item. A new test in `tests/elevation_test.rs` (already home to `horizontal_camera`
and hills' §3 guards); **no `src/` change** — the cull is correct today, it just has no watcher.
Mutation-killing by construction: with the cull defeated (`if false && cz < CULL_MIN_CZ`) today's
suite stays 40/40 green (reproduced 2026-06-13); a defeated cull returns `Some` for `cz = −10`, so
exactly this test goes red. Subsumes track-C's Fix 4 (its three Some/None asserts are the `h = 0.0`
row here) and adds the elevation dimension — the untested half of §3's cull-blindness claim. The two
merge into this one test at reconcile. Suite count: 40 → 41.

```rust
--- packages/wasm-engine/tests/elevation_test.rs  (append)

#[test]
fn cull_outcome_is_elevation_blind_on_both_sides_of_the_fence() {
    // The missing half of hills.md §3 (T-1): elevation can neither RESCUE a culled point nor
    // CULL a visible one. θ = 0 ⇒ the camera looks down +Z from the origin, so cz = world.z —
    // the fence sits at z = CULL_MIN_CZ, readable at a glance. h = 0.0 is the flat baseline
    // (track-C Fix 4's cases); the other h values are the elevation dimension.
    let cam = horizontal_camera(0.0);

    for &h in &[-5.0_f32, 0.0, 3.0, 12.0] {
        // BEHIND the eye, and IN the camera plane: the cull fires — at any elevation.
        assert!(
            cam.project(Vec3 { x: 2.0, y: h, z: -10.0 }).is_none(),
            "behind the camera (cz = -10) must cull at y = {h}"
        );
        assert!(
            cam.project(Vec3 { x: 2.0, y: h, z: 0.0 }).is_none(),
            "in the camera plane (cz = 0 < CULL_MIN_CZ) must cull at y = {h}"
        );
        // IN FRONT: projects — at any elevation.
        assert!(
            cam.project(Vec3 { x: 2.0, y: h, z: 10.0 }).is_some(),
            "in front (cz = 10) must project at y = {h}"
        );
    }
}
```

**Acceptance:** apply, re-run the cull-defeat mutation — this test (and only it) goes red; restore the
cull → 41/41 green.

### Fix T-4 — retarget the stale flat-road comment (AGREED — Tiger, 2026-06-13)

One line, in the function hills changed; independent of every other fix.

```diff
--- packages/wasm-engine/src/lib.rs:211
-            // 4 world-space corners of this strip's road surface (y = 0: road is flat).
+            // 4 world-space corners of this strip's road surface — corners inherit the
+            // centreline's elevation via edge() (cross-section horizontal: no banking, a Non-goal).
```

### Fix T-6 — canonicalize the elevation channel at the boundary (proposed diff)

One decision at the door; below it, no `Option`, no duplicated arms, no per-edge re-asking.

```diff
--- packages/wasm-engine/src/polyline.rs · encoded_to_segments (the ONLY Some/None left)
 // Public entry point. `encoded_elevation` is the OPTIONAL elevation channel (one varint per
-// polyline vertex, Mode-1 positional); `None` reproduces the flat road, byte-identical to before hills.
+// polyline vertex, Mode-1 positional). The optionality is resolved HERE, once: absent — or
+// length-mismatched (a malformed build-time input) — becomes the LEVEL profile (one 0.0 per
+// vertex). Downstream there IS no "no elevation" case; the flat road falls out of the
+// arithmetic (Δe = 0 ⇒ slope = 0), not out of a branch.
 pub fn encoded_to_segments(encoded: &str, encoded_elevation: Option<&str>) -> Vec<TrackSegment> {
     let latlng = decode(encoded);
     if latlng.len() < 2 {
         return Vec::new();
     }
-    // One elevation per PRE-dedupe vertex, decoded to absolute metres; deduped in lockstep with xz.
-    let elevs = encoded_elevation.map(decode_elevation);
+    let elevs = encoded_elevation
+        .map(decode_elevation)                       // absolute metres, one per vertex
+        .filter(|e| e.len() == latlng.len())         // mismatch policy: ONE home (T-3 synergy)
+        .unwrap_or_else(|| vec![0.0; latlng.len()]); // absent → LEVEL profile
     let (xz, elevs) = dedupe(project_enu(&latlng), elevs);
-    xz_to_segments(&xz, elevs.as_deref())
+    xz_to_segments(&xz, &elevs)
 }
```

```diff
--- packages/wasm-engine/src/polyline.rs · dedupe (two arms → one zipped loop; `fresh` dissolves)
-pub fn dedupe(pts: Vec<(f64, f64)>, elevs: Option<Vec<f32>>) -> (Vec<(f64, f64)>, Option<Vec<f32>>) {
-    let fresh = |last: Option<&(f64, f64)>, p: &(f64, f64)| { … };
-    let mut out_p: Vec<(f64, f64)> = Vec::with_capacity(pts.len());
-    match elevs.filter(|e| e.len() == pts.len()) {
-        Some(elevs) => { /* zipped lockstep loop */ … }
-        None        => { /* points-only loop     */ … }
-    }
-}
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
*(dedupe's doc comment retargets — channel always present, canonicalized at the boundary; its
zero-length-edge / division-safety sentence stays: that ownership is Fix T-7's subject.)*

```diff
--- packages/wasm-engine/src/polyline.rs · xz_to_segments (Option gone; guard retained — T-7's call)
-pub fn xz_to_segments(pts: &[(f64, f64)], elevs: Option<&[f32]>) -> Vec<TrackSegment> {
+pub fn xz_to_segments(pts: &[(f64, f64)], elevs: &[f32]) -> Vec<TrackSegment> {
+    debug_assert_eq!(elevs.len(), pts.len(), "one elevation per vertex (dedupe keeps them 1:1)");
     if pts.len() < 2 {
         return Vec::new();
     }
@@ Stage 4a, inside the per-edge map
-            // Per-edge slope = rise / run from the (deduped, 1:1) elevation channel. None → 0.0
-            // (flat). decode_elevation yields ABSOLUTE metres, but the per-edge DIFFERENCE cancels
-            // the offset — Σ slope_i·L_i telescopes to net rise, exactly as Σ κ_i·L_i does for
-            // heading — so "absolute out" is harmless here.
-            let slope = match elevs {
-                Some(e) if lengths[i] > 1e-9 => ((e[i + 1] - e[i]) as f64 / lengths[i]) as f32,
-                _ => 0.0,
-            };
+            // Per-edge slope = rise / run; absolute metres cancel in the difference (telescopes,
+            // like Σ κ_i·L_i for heading).
+            let slope = if lengths[i] > 1e-9 {
+                ((elevs[i + 1] - elevs[i]) as f64 / lengths[i]) as f32
+            } else {
+                0.0
+            };
```

**Test churn (5 sites, mechanical) + 1 new pin:**
- `polyline_test.rs:275/335/601` — `xz_to_segments(&pts, None)` → `xz_to_segments(&pts, &vec![0.0; pts.len()])`
- `polyline_test.rs:589` — `xz_to_segments(&pts, Some(&elevs))` → `xz_to_segments(&pts, &elevs)`
- `polyline_test.rs:617` — `dedupe(pts, Some(elevs))` → `dedupe(pts, elevs)`; the paired assert drops its `Some(…)` wrapper
- **NEW** — the mismatch→level fallback is currently **untested**; pin it at the boundary:

```rust
#[test]
fn mismatched_elevation_channel_falls_back_to_level() {
    // One elevation too few: the boundary canonicalizes the malformed channel to the LEVEL
    // profile — every slope 0.0, never a misaligned hill. (Encode tiny fixtures at apply time.)
    let segs = encoded_to_segments(FOUR_VERTEX_POLYLINE, Some(THREE_VALUE_ELEVATION));
    assert!(segs.iter().all(|s| s.slope == 0.0), "malformed channel → flat, never misaligned");
}
```

**Named tradeoffs (accepted at LGTM):** one cold `vec![0.0; n]` allocation on the elevation-absent
path (≈17 KB transient at 4439 verts; construction-time, freed — quantify-before-microoptimizing says
no iterator machinery for that); public `encoded_to_segments(…, Option<&str>)` signature **unchanged**
(the JS-facing optionality is real). T-3 has since settled to fail-loud (a) — **Fix T-3 replaces this `.filter` line** with the explicit
three-case match + `Result`.

### Fix T-7 — drop the per-edge `lengths[i] > 1e-9` guard; assert the contract once (proposed diff)

Layered on Fix T-6. `slope` joins `κ` in trusting `dedupe`'s postcondition; the precondition gets one
named, debug-only spelling that covers **both** divisions.

```diff
--- packages/wasm-engine/src/polyline.rs · xz_to_segments
@@ after Stage 2 fills `lengths`
+    // Division-safety contract: κ AND slope divide by lengths[i]; the OWNER is dedupe (its doc
+    // comment: "a zero-length edge produces κ = ±∞"). Checked only where violators can exist —
+    // the pub-for-tests seam (debug builds); compiled out of the shipped WASM.
+    debug_assert!(
+        lengths.iter().all(|&l| l > 0.0),
+        "zero-length edge: pts must be deduped (κ and slope both divide by L)"
+    );
@@ Stage 4a, inside the per-edge map
-            let slope = if lengths[i] > 1e-9 {
-                ((elevs[i + 1] - elevs[i]) as f64 / lengths[i]) as f32
-            } else {
-                0.0
-            };
+            // Unguarded — trusts dedupe exactly as κ does, one line up (the debug_assert above
+            // spells the shared contract once, for BOTH divisions).
+            let slope = ((elevs[i + 1] - elevs[i]) as f64 / lengths[i]) as f32;
```

No test churn: behavior on deduped input is identical; `real_world_test`'s `is_finite()` net stays as
the release-shaped backstop.

### Fix T-3 — fail loud on a misaligned elevation channel (Tiger settled: variant (a))

Layered on Fix T-6 (replaces its silent `.filter` canonicalize line); independent of Fix T-7. A
present-but-misaligned channel becomes an explicit `Result` (§7) instead of a silent flatten, and the
`from_polyline` seam **rejects it** — variant (a), settled by Tiger 2026-06-13.

**Error contract (Tiger ruling, 2026-06-13):** the seam speaks a **short stable code** — the WASM
binary carries no English prose and no `format!` machinery for this path; the JS binding layer owns
the translation to a human-readable message. (The `ElevationMismatch { vertices, elevations }` counts
stay in the native type for tests/diagnostics — they just don't cross the seam.)

```diff
--- packages/wasm-engine/src/polyline.rs · encoded_to_segments (shared by (a) and (b))
+/// A present-but-misaligned elevation channel (`vertices ≠ elevations`). Surfaced explicitly —
+/// never silently misaligned, never silently flattened; the SEAM decides Err-vs-warn.
+#[derive(Debug)]
+pub struct ElevationMismatch {
+    pub vertices: usize,
+    pub elevations: usize,
+}
+
-pub fn encoded_to_segments(encoded: &str, encoded_elevation: Option<&str>) -> Vec<TrackSegment> {
+pub fn encoded_to_segments(
+    encoded: &str,
+    encoded_elevation: Option<&str>,
+) -> Result<Vec<TrackSegment>, ElevationMismatch> {
     let latlng = decode(encoded);
     if latlng.len() < 2 {
-        return Vec::new();
+        return Ok(Vec::new());
     }
-    let elevs = encoded_elevation
-        .map(decode_elevation)                       // absolute metres, one per vertex
-        .filter(|e| e.len() == latlng.len())         // mismatch policy: ONE home (T-3 synergy)
-        .unwrap_or_else(|| vec![0.0; latlng.len()]); // absent → LEVEL profile
+    // The optionality AND the validity decision, both at the one boundary (T-6) — three cases:
+    let elevs = match encoded_elevation.map(decode_elevation) {
+        None => vec![0.0; latlng.len()],             // absent → LEVEL profile (today's flat road)
+        Some(e) if e.len() == latlng.len() => e,     // present + aligned → use it
+        Some(e) => {
+            return Err(ElevationMismatch { vertices: latlng.len(), elevations: e.len() });
+        }
+    };
     let (xz, elevs) = dedupe(project_enu(&latlng), elevs);
-    xz_to_segments(&xz, &elevs)
+    Ok(xz_to_segments(&xz, &elevs))
 }
```

**The settled fix — FAIL LOUD at the seam:**

```diff
--- packages/wasm-engine/src/lib.rs · from_polyline
-        let segments = polyline::encoded_to_segments(encoded, encoded_elevation.as_deref());
+        // Short STABLE code across the seam (Tiger ruling): no prose, no format! — fmt machinery
+        // and English strings stay out of the shipped .wasm. The JS binding translates (below).
+        let segments = polyline::encoded_to_segments(encoded, encoded_elevation.as_deref())
+            .map_err(|_| JsError::new("ELEV_MISMATCH"))?;
```

and the binding side owns the words (`apps/web`, around the existing try/catch):

```ts
// The seam speaks codes; the binding layer speaks human. (e.message carries the code.)
const ENGINE_ERRORS: Record<string, string> = {
  ELEV_MISMATCH:
    "Elevation channel does not match the polyline (one value per vertex required) — " +
    "re-encode it; a mismatched channel would attach slopes to the wrong edges.",
};
try {
  engine = wasm.Engine.from_polyline(enc2d, encElev);
} catch (e) {
  const code = e instanceof Error ? e.message : String(e);
  throw new Error(ENGINE_ERRORS[code] ?? `engine construction failed: ${code}`);
}
```

Matches the seam's existing discipline (empty/truncated polyline → `Err`), now with the error
*presentation* where it belongs — the JS side. A malformed channel still fails construction on the
developer's first page load. (Optional consistency follow-up, not scoped here: the existing
empty-track seam error can adopt the same convention, e.g. `NO_TRACK`.)

**Variant (b) — REJECTED (Tiger, 2026-06-13): WASM must not call the console.** The warn+degrade
alternative needed a `console.warn` invoked from the WASM side — an **architectural-boundary
violation**: the engine speaks to the host **only through its return-value seam** (stable codes via
`Result`); observability and presentation belong to JS. Rejected **as a class** (no cfg-gated console
extern, ever), not merely dispreferred — its diff is dropped from this plan.

**Test churn (the `Result` shape):**
- `polyline_test.rs:216/457`, `real_world_test.rs:164` — `encoded_to_segments(…)` gains `.unwrap()` (all three feed well-formed or absent channels).
- **Supersedes Fix T-6's pin test**: with the `Result` shape the pin asserts the *surfaced* mismatch at the polyline seam:

```rust
#[test]
fn mismatched_elevation_channel_is_surfaced_not_silently_flattened() {
    let err = encoded_to_segments(FOUR_VERTEX_POLYLINE, Some(THREE_VALUE_ELEVATION))
        .expect_err("a present-but-misaligned channel must be reported, never silently flattened");
    assert_eq!((err.vertices, err.elevations), (4, 3));
}
```

---

**Companion recommendation (NOT a ratified verdict):** **SHIP.** The hills geometry — the actual new
risk surface — is correct and well-tested; I reproduced it rather than trust it. **Every finding is
now Tiger-adjudicated (2026-06-13):** T-1 agreed (the lone BLOCKING — the fence test), T-3 settled
(variant (a), code-across-the-seam), T-4 agreed (stale comment), T-6 + T-7 staked (the boundary
refactor and the guard drop); T-2 + T-5 removed. Each rides the settle as its own fix-set item —
**Fix T-1 / T-4 / T-6 / T-7 / T-3 ↑** (T-7 and T-3 layer on Fix T-6; T-1 and T-4 are independent).
What remains is Tiger's **verdict** and the **`t` signal**; then the join `(C, T)` unlocks reconcile
against track-C — this draft proposes; the verdict and the settle remain Tiger's.

**Join satisfied — handoff to the reconcile agent.** Tiger declared track-T complete in-session
(the `t` event, 2026-06-13: "All right, I will ask another agent to reconcile afterward"). `M_review`
may proceed: **reconcile → adjudicate → settle** (CODE_REVIEW.md Part I), driven by a follow-up agent
with both files + Tiger. Inputs for that agent: the paired track-C `rfc-hills-9416c1d-claude-20260610.md`;
fix application order **Fix T-6 → {Fix T-7, Fix T-3}** (both layer on T-6), **Fix T-1 / Fix T-4
independent**; track-C overlaps — its Fix 4 merges into Fix T-1, its two velocity findings meet T-2's
removal (C-only bucket), and its `1e-6`-epsilon / test-DRY / redundant-comment findings have no
track-T counterpart (C-only bucket). The settle's diff-plan applies to the MAIN repo tree — the
`9416c1d` review worktree was removed at session close. Source tree untouched by this session
(proposals only).
