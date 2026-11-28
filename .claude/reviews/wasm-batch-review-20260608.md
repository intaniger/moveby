---
artifact: consolidated-review (batch)
subject: wasm-engine (batch)
date: 2026-06-08
reviewer: claude
status: settled — reconciled with track-T + APPLIED via wasm-batch-diff-plan-20260608.md (R1–R6 ruled 2026-06-08)
merged_from:
  - wasm-engine-review-20260607.md                 # independent-mode track-C review (now abandoned, see tombstone)
  - from-polyline-hardening-diff-plan-20260607.md  # settle diff-plan for from-polyline-hardening
source_review: adjustable-dash-claude-20260607.md  # origin of the from_polyline finding (Mode 1 path)
governance: new RFC per CODE_REVIEW.md I.2g (out-of-diff for adjustable-dash)
refs_as_of: 2026-06-08
---

# Consolidated batch review — `packages/wasm-engine`

> **What this file is.** The single, consolidated batch of `packages/wasm-engine` code-review
> findings + fixes, drawn from two source docs so the package has **one** review home instead of
> several overlapping files:
> 1. `wasm-engine-review-20260607.md` — an independent-mode track-C review (1 BLOCKING + 6 ADVISORY),
>    now **abandoned** (tombstoned → points here).
> 2. `from-polyline-hardening-diff-plan-20260607.md` — the `settle` diff-plan that hardens
>    `Engine::from_polyline` (Mode 1 + Mode 2).
>
> The varint BLOCKING from the review *is* the diff-plan's Mode 2 (`①-b`) — the same code, the same
> fix — so the merge **deduplicates** them rather than carrying both.
>
> **Relation to the source files.** This batch file is the survivor. The wasm-engine review is
> abandoned (tombstone in place). The `from-polyline-…-diff-plan` file is left intact on disk; if
> you'd rather it not duplicate the Part A content here, say so and I'll tombstone it too (→ this
> file).
>
> **Refs caveat (read before trusting a line number).** The `wasm-engine` source was refactored
> *after* both source docs were written (polyline.rs −457, track.rs −195, lib.rs −49 lines on the
> current working tree). Line refs below were **re-checked against the working tree where cheap**
> and corrected; each finding carries a **Status** taken from that check — *not* from a fresh
> re-review. Where a region was rewritten past recognition, the status says so. This is a
> consolidation, **not** a re-audit.

## Status at a glance

| # | Finding | Severity | Origin | Status (working tree) |
|---|---------|----------|--------|-----------------------|
| Mode 2 / `①-b` (≡ review Fix 3) | Unbounded varint read panics on truncated input | **BLOCKING** | both docs | **APPLIED** — `read_varint` + `*bytes.get(*i)?` present (`polyline.rs:17`); diff-plan drafted it as `decode_varint` |
| Mode 1 / `①-a` | `from_polyline` builds an empty Engine that panics first frame | **BLOCKING** | diff-plan | **OPEN** — still returns `Engine` (`lib.rs:83`) |
| `①-c` | JS caller must `try/catch` the new throw | (follows `①-a`) | diff-plan | **OPEN** — depends on `①-a` |
| Fix 1 | Cull threshold `1e-4` is a bare, cross-file literal | ADVISORY | review | **LIVE** — `if cz < 1e-4` (`camera.rs:77`) |
| Fix 4 | κ-extraction `match` duplicated in-file | ADVISORY | review | **LIVE** — `track.rs:124-126` & `162-164` |
| Fix 5 | Road-edge corner formula spelled 4× (+1 in test) | ADVISORY | review | **LIVE** — corners `lib.rs:189-208` |
| Fix 6 | No coverage for the truncated-varint branch | ADVISORY | both | **OVERLAPS** diff-plan test `decode_is_total_on_truncated_varint` |
| Fix 7 | FACT B test checks one hand-picked position | ADVISORY | review | **LIVE** — single-pos test (`tests/lib_test.rs:96`) |
| Fix 2 | Stale `κ=−0.1` comments contradict `κ=−0.02` code | ADVISORY | review | **APPEARS RESOLVED** in refactor — no `κ=−0.1` match remains; verify before re-flagging |

---

## Part A — `from_polyline` totality (the BLOCKING work, from the diff-plan)

**Goal:** `Engine::from_polyline(encoded)` returns a recoverable error across the WASM→JS seam —
and **never panics / poisons the WASM instance** — for *any* input. Two distinct bad-input paths
both end in a first-frame **panic → wasm trap → poisoned instance**:

| Bad input | Mechanism (reproduced against source) | Closed by | Status |
|---|---|---|---|
| **Mode 1** — empty / `<2` distinct points | `encoded_to_segments` → `[]` → `integrate_track(&[], _)` returns an **empty** sample table → first `vertex_buffer()` frame: `sample()`'s `.min(self.samples.len() - 1)` underflows (`0usize - 1`; debug: overflow panic, release: wraps to `usize::MAX`) then `samples[..]` indexes an empty `Vec` | `①-a` (empty guard) | **OPEN** |
| **Mode 2** — malformed varint, e.g. `decode("_")` | `_` = `0x5F` → `b = 0x5F − 63 = 32` → `b < 32` is **false** (continuation bit set) → the varint loop re-reads `bytes[i]` **past the end** → index-out-of-bounds panic *inside `decode()`*. Reproduced from the review with `"_p~iF~ps|U_"` ("index out of bounds: the len is 11 but the index is 11"). | `①-b` (decode made total) | **APPLIED** |

Mode 2 is the same defect the abandoned review filed **BLOCKING** (its Fix 3). It is now fixed on
the working tree: `polyline.rs` carries the `read_varint` helper
(`fn read_varint(bytes: &[u8], i: &mut usize) -> Option<i64>`, `polyline.rs:17`) whose
`*bytes.get(*i)? - 63` turns the off-the-end read into a clean `None` instead of an OOB panic
(the **mutable-`i`** form of Fix 3 — applied as `read_varint`, *not* the tuple-returning
`decode_varint` the diff-plan originally drafted; they are behaviourally equivalent, one was
chosen). **`①-a` alone never caught Mode 2** — the panic fires
inside `decode()` before `from_polyline` can check `is_empty()` — so the "never poisons" property
is `①-a + ①-b together`. With `①-b` already landed, **only `①-a` (+ `①-c`) remains open** to close
the property; the diff-plan's original "both modes vs Mode-1-only" scope question is therefore moot
— Mode 2 is done.

### Verification (Self-Review Policy Tier-3: reproduced, not assumed)

- `integrate_track` returns **0 samples** (no segments) or **≥2** (≥1 segment), **never exactly
  1** — so `samples.is_empty()` is the correct *and complete* Mode-1 guard. (≥1 segment ⇒ ≥1 loop
  sample + 1 explicit final endpoint; each segment emits ≥1 sample because `dedupe` guarantees edge
  length > 0 ⇒ `ceil(len/ds) ≥ 1`.)
- Enforced at **construction**, not in `sample()`/`vertex_buffer()` — both constructors (`new()`
  via `MOCK_SEGMENTS`, `from_polyline` via the guard) then guarantee a non-empty table, so the
  per-frame hot path keeps its zero-cost assumption (Core Principle 1: no per-frame guard for an
  invariant construction can hold).
- `JsError` (not `JsValue::from_str`) → throws a real JS `Error` with `.message`/stack; in the
  prelude since wasm-bindgen 0.2.71, crate is on **0.2.122** → no new import needed.
- Only caller is `apps/web/app/page.tsx:17`; **no Rust caller/test** of `from_polyline` → the
  signature change breaks nothing in `cargo test`.

### `①-a` `packages/wasm-engine/src/lib.rs` — `from_polyline` → `Result<Engine, JsError>` (Mode 1) — **OPEN**

```diff
     /// Construct an Engine from a Google encoded polyline.
-    /// Called from JS as `Engine.from_polyline(encodedString)`.
-    pub fn from_polyline(encoded: &str) -> Engine {
-        let segments = polyline::encoded_to_segments(encoded);
-        Engine {
-            position: 0.0,
-            velocity: 27.7777777778,
-            samples: integrate_track(&segments, SEGMENT_LENGTH),
-        }
-    }
+    /// Called from JS as `Engine.from_polyline(encodedString)`. Rejects across the seam
+    /// (Result::Err → thrown JS exception) when the polyline decodes to no usable track
+    /// (empty / truncated / <2 distinct points), instead of building an empty Engine that
+    /// panics on the first `vertex_buffer()` frame.
+    pub fn from_polyline(encoded: &str) -> Result<Engine, JsError> {
+        let segments = polyline::encoded_to_segments(encoded);
+        let samples = integrate_track(&segments, SEGMENT_LENGTH);
+        if samples.is_empty() {
+            return Err(JsError::new(
+                "from_polyline: encoded polyline decoded to an empty track",
+            ));
+        }
+        Ok(Engine { position: 0.0, velocity: 27.7777777778, samples })
+    }
```

### `①-b` `packages/wasm-engine/src/polyline.rs` — make `decode` total (Mode 2 + §8 DRY) — **APPLIED**

> **Already on the working tree** as `fn read_varint(bytes, i: &mut usize) -> Option<i64>`
> (mutable-`i` form, `polyline.rs:17`; `let b = (*bytes.get(*i)? as i64) - 63`). Kept here as the
> record of what landed and why; the diff below is the *originally drafted* tuple form named
> `decode_varint` — behaviourally equivalent, retained only for provenance.
> The change also folds the two byte-identical varint loops into one helper (the §8/DRY duplicate
> the abandoned review filed at `polyline.rs:46`), and subsumes the old dangling-lat guard (now
> handled uniformly by the second `decode_varint` returning `None`).

```diff
+/// Decode one zig-zag varint beginning at `bytes[i]`. Returns the signed 1e5-scaled delta
+/// and the index just past it — or `None` if the varint runs off the end (truncated input).
+/// `bytes.get(i)?` turns the overrun into a clean None instead of an OOB panic, so `decode`
+/// is TOTAL on any &str.
+fn decode_varint(bytes: &[u8], mut i: usize) -> Option<(i64, usize)> {
+    let mut acc = 0i64;
+    let mut shift = 0;
+    loop {
+        let b = (*bytes.get(i)? as i64) - 63; // None (not panic) past the end
+        i += 1;
+        acc |= (b & 0x1f) << shift;
+        shift += 5;
+        if b < 32 {
+            break; // bit 5 not set → last chunk
+        }
+    }
+    let delta = if acc & 1 == 1 { -(acc + 1) >> 1 } else { acc >> 1 }; // zig-zag
+    Some((delta, i))
+}
+
 pub fn decode(encoded: &str) -> Vec<(f64, f64)> {
     let bytes = encoded.as_bytes();
     let mut result = Vec::new();
     let mut i = 0;
     let mut lat = 0i64;
     let mut lng = 0i64;
 
     while i < bytes.len() {
-        // Decode one varint. Each byte: subtract 63, bit 5 (0x20) = more chunks follow.
-        let mut acc = 0i64;
-        let mut shift = 0;
-        loop {
-            let b = (bytes[i] as i64) - 63;
-            i += 1;
-            acc |= (b & 0x1f) << shift;
-            shift += 5;
-            if b < 32 {
-                break; // bit 5 not set → this is the last chunk
-            }
-        }
-        // Zig-zag decode: odd acc → negative.
-        lat += if acc & 1 == 1 { -(acc + 1) >> 1 } else { acc >> 1 };
-
-        // Guard: a truncated polyline can end with a dangling lat varint.
-        // If no bytes remain for lng, drop this incomplete point and stop.
-        if i >= bytes.len() {
-            break;
-        }
-
-        acc = 0;
-        shift = 0;
-        loop {
-            let b = (bytes[i] as i64) - 63;
-            i += 1;
-            acc |= (b & 0x1f) << shift;
-            shift += 5;
-            if b < 32 {
-                break;
-            }
-        }
-        lng += if acc & 1 == 1 { -(acc + 1) >> 1 } else { acc >> 1 };
-
+        // A complete point needs BOTH a lat and a lng varint. If either runs off the end
+        // (truncated input), drop the partial point and stop — never read past the end.
+        let Some((dlat, after_lat)) = decode_varint(bytes, i) else { break };
+        let Some((dlng, after_lng)) = decode_varint(bytes, after_lat) else { break };
+        lat += dlat;
+        lng += dlng;
+        i = after_lng;
         result.push((lat as f64 * 1e-5, lng as f64 * 1e-5));
     }
 
     result
 }
```

### `①-c` `apps/web/app/page.tsx` — caller must `try/catch` — **OPEN**

The `.d.ts` still says `: Engine`, so TS will **not** force this once `①-a` lands — it is on us.

```diff
-    const engine = wasm.Engine.from_polyline(
-      atob(`…unchanged base64 string…`),
-    );
+    let engine;
+    try {
+      engine = wasm.Engine.from_polyline(atob(`…unchanged base64 string…`));
+    } catch (e) {
+      console.error("Failed to build track from polyline:", e);
+      return; // bail out of the effect; nothing to render this mount
+    }
```

The hook's `error` overlay is fed only by the module-load `.catch`, so a `from_polyline` throw will
not surface there unless a local error state is added. Minimal form above; wire the overlay on
request.

### Why `①-b` is behaviour-preserving for valid input (Core Principle 2)

The two old `loop`s were byte-identical except which accumulator they fed — that is the duplication
`decode_varint` removes. The helper is that exact loop with one change: `bytes[i]` → `*bytes.get(i)?`.
`get(i)` returns `Option<&u8>`; `?` short-circuits to `None` the instant `i` passes the end (where
the old code indexed OOB and trapped). For a *valid* varint `i` never reaches the end mid-loop, so
`get(i)?` always yields `Some` and the math is identical — same `acc |= (b & 0x1f) << shift`, same
zig-zag. The `let Some(..) else { break }` at the two call sites reproduces the old dangling-lat
guard *uniformly*: a truncated lat **or** lng drops the partial point and stops.

---

## Part B — ADVISORY findings (folded in from the abandoned review)

Severity and citations are carried verbatim from `wasm-engine-review-20260607.md` (independent-mode
track-C). Line refs re-checked against the working tree; **Status** reflects that check only.

| Principle | Reasoning | Status | Fix |
|---|---|---|---|
| `Searchable Names` · `[ADVISORY]` · `camera.rs:77` | The cull threshold `1e-4` is a bare literal in `project()` yet a recurring cross-file invariant: `camera.rs:77` (code), `camera.rs:68` (doc), `consts.rs:32` (doc states "cull threshold (1e-4)"), and the `NEAR_PLANE > cull-threshold` prose invariant. Clean Code "Use Searchable Names" (pp. 53–55): "any searchable name trumps a constant" — a transposition bug here would "evade the programmer's search," and the prose invariant can silently go stale. Naming it `CULL_MIN_CZ` matches the `CAMERA_DEPTH` idiom. *(Clean Code Ch. 2, pp. 53–56)* | **LIVE** — `if cz < 1e-4` still bare at `camera.rs:77`; docs at `camera.rs:68`, `consts.rs:32` | Fix 1 ↓ |
| `Intention-Revealing Names` · `[ADVISORY]` · (was `lib.rs:406/507`) | Stale comments that actively misled: prose said "the tight κ=−0.1 arc" while `Engine::new()` defined the segment as `Arc { curvature: -0.02 }` — no κ=−0.1 segment existed. Root cause: `session_log_20260606` reduced κ −0.1→−0.02 to restore FACT B and two comments weren't updated. *(from PRINCIPLES.md)* | **APPEARS RESOLVED** — no `κ=−0.1` match remains on the working tree (the comment region was rewritten in the refactor). Re-confirm before re-flagging; if any `κ=−0.1` survives, apply Fix 2. | Fix 2 ↓ |
| `Name The Combination (DRY)` · `[ADVISORY]` · (was `lib.rs:256`) | The road-edge corner formula `center ± right × TRACK_HALF_WIDTH` (with `y:0.0`) is spelled four times in `vertex_buffer`, differing only in (TrackPoint, sign), and a fifth time in the test. Clean Code Ch. 3 DRY (pp. 48–49) — Martin's own example is a four-fold repetition: "four-fold modification… also a four-fold opportunity for an error of omission." SICP §2.2.4: parameterize what differs. The `y:0.0` field is the live risk: the hills RFC plans to integrate `y` like heading, forcing edits at all five sites. Fix: `TrackPoint::edge(sign) -> Vec3` beside `right_x()/right_z()`. *(Clean Code Ch. 3 pp. 79–84; SICP §2.2.4 p. 129)* | **LIVE** — four corners at `lib.rs:189-208`; selectors `right_x/right_z` at `track.rs:69-70`; test already uses `sign` at `tests/lib_test.rs:70-72` | Fix 5 ↓ |
| `Name The Combination (DRY)` · `[ADVISORY]` · `track.rs:162` | The κ-extraction `match seg.kind { Straight => 0.0, Arc { curvature } => curvature }` is spelled verbatim twice in-file (named `k` at `124-126`, named `curvature` at `162-164`) — the `k`/`curvature` naming drift is the realized "error of omission." Clean Code Ch. 12 ("No Duplication") + Ch. 3 DRY. Fix: a selector on the type (`SegmentKind::curvature()`), matching the CLAUDE.md "operation on a type belongs on the type" rule. *(Clean Code Ch. 3 p. 79, Ch. 12 pp. 203–207)* | **LIVE** — both `match` sites present, `track.rs:124-126` & `162-164` | Fix 4 ↓ |
| `Test At The Boundary` · `[ADVISORY]` · (was `lib.rs:449`) | `visible_window_stays_a_simple_arc` checks FACT B (window sweep < 2π) at a single player position (`s=300`, ~1.6 rad) and the comment claims a worst case there. That is false: sweeping all positions, the worst window is ~3.0 rad at p≈2, where the κ=±0.05 arcs both fall in one 128 m window. Conclusion (3.0 < 2π) still holds — **not a correctness break** — but the comment lies (Clean Code Ch. 9: "tests change as production code evolves"). The position-sweep diff is optional hardening that also fixes the comment. *(Clean Code Ch. 9 pp. 152–165; Clean Architecture Ch. 23 pp. 239–246)* | **LIVE** — single-position test at `tests/lib_test.rs:96`; the "one representative arc at s=300" comment (`tests/lib_test.rs:41,103`) still present | Fix 7 ↓ |
| `Test At The Boundary` · `[ADVISORY]` · (truncation regression) | The truncation guard in `decode` is load-bearing but its odd-/truncated-varint branch had zero coverage. Keep a regression test that feeds a truncated string and asserts no panic + partial point dropped. *(Clean Code Ch. 9 pp. 152–166; Clean Architecture Ch. 23 pp. 239–246)* | **OVERLAPS** — the diff-plan already specifies `decode_is_total_on_truncated_varint` (see Part C tests); that test *is* this finding's fix. Confirm it exists in `tests/` now that `①-b` is applied. | Fix 6 ↓ |

**Dropped (carried from the review, still dropped):** `utils.rs:3` Humble Object — DROP per verdict.
`lerp` is the pure, `cargo test`-able *extracted* side; `#[wasm_bindgen]` does not relocate logic
into a hard-to-test shell, so Clean Architecture Ch. 23 *blesses* it. The underlying smell (an
unused WASM export widens the JS surface) is a YAGNI/footprint concern, not a violation of the cited
chapters — re-file against the project footprint rule if desired.

---

## Part C — Tests (pure native `cargo test`, behind the §1 seam)

The `Result` shell is a thin Humble Object; the math behind it is what we test.

```rust
// tests/polyline_test.rs
#[test]
fn decode_is_total_on_truncated_varint() {            // Mode-2 guard (≡ review Fix 6)
    // "_" = 0x5F → b = 32 → continuation bit set with no next byte. Pre-fix this overran
    // bytes[i] and panicked (the reproduced BLOCKING varint panic). Must now return cleanly.
    // NOTE: ①-b is already applied — this test should pass as-is; add it if absent.
    assert!(decode("_").is_empty(), "truncated varint must not panic; partial point dropped");
}
#[test]
fn encoded_to_segments_empty_input_yields_no_segments() {   // Mode-1 boundary
    assert!(encoded_to_segments("").is_empty());
}

// tests/track_test.rs   (add `use wasm_engine::consts::SEGMENT_LENGTH;` at file top;
//                        `mod tests { use super::*; }` re-exports it into the block)
#[test]
fn empty_segment_list_yields_empty_table() {
    // The exact invariant from_polyline's is_empty() relies on: 0 segments → loop never runs,
    // no final endpoint pushed → empty table. (integrate_track never returns exactly 1: 0→0, ≥1→≥2.)
    assert!(integrate_track(&[], SEGMENT_LENGTH).is_empty());
}
```

---

## Part D — Fix diffs (the ADVISORY set)

> The BLOCKING varint fix (`①-b`) is already applied — see Part A. The diffs below are the
> ADVISORY fixes folded in from the abandoned review. **Fix 3** (review numbering) collapsed into
> `①-b`; **Fix 6** collapsed into Part C's `decode_is_total_on_truncated_varint`.

**Fix 1** — searchable cull threshold (`camera.rs` + `consts.rs`)
```diff
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@
 pub const CAMERA_HEIGHT: f32 = 3.0;
+
+/// Minimum forward depth (cz, metres) a vertex may have and still be drawn.
+/// At or below this, the perspective scale CAMERA_DEPTH/cz blows up and the point is at/behind
+/// the camera, so Camera::project returns None. NEAR_PLANE must exceed this (see below).
+pub const CULL_MIN_CZ: f32 = 1e-4;
 
 /// Distance ahead of the camera at which road drawing begins (metres) — the near clip plane.
 /// ...  Must exceed the projection
-/// cull threshold (1e-4): otherwise the near edge culls, and since a straight is a single merged
+/// cull threshold (CULL_MIN_CZ): otherwise the near edge culls, and since a straight is a single merged
 /// quad, the whole road vanishes for that frame (the "flash").
--- a/packages/wasm-engine/src/camera.rs
+++ b/packages/wasm-engine/src/camera.rs
@@
-use crate::consts::{CAMERA_DEPTH, CAMERA_HEIGHT};
+use crate::consts::{CAMERA_DEPTH, CAMERA_HEIGHT, CULL_MIN_CZ};
@@
-    /// Returns None when cz < 1e-4 (behind or at camera).
+    /// Returns None when cz < CULL_MIN_CZ (behind or at camera).
@@
-        if cz < 1e-4 {
+        if cz < CULL_MIN_CZ {
             return None;
         }
```

**Fix 2** — correct the stale κ comments *(apply only if any `κ=−0.1` survives the refactor; grep found none)*
```diff
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@ fn screen_row_pins_camera_depth()
-        // Drive the player into the tight κ=−0.1 arc (starts at s=280), where §9
+        // Drive the player into the tight κ=−0.02 arc (starts at s=280), where §9
         // claims ordering breaks, and project the whole visible window for real.
@@ fn arc_window_is_not_merged()
-        // Contrast: inside the κ=−0.1 arc (s ∈ [280, 380]) the window is dense, so the
+        // Contrast: inside the κ=−0.02 arc (s ∈ [280, 380]) the window is dense, so the
         // pair-walk tessellates into many quads — arcs are never merged.
```

**Fix 4** — `SegmentKind::curvature()` selector (`track.rs`)
```diff
--- a/packages/wasm-engine/src/track.rs
+++ b/packages/wasm-engine/src/track.rs
@@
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
@@   (track.rs:124-126)
-        let k = match seg.kind {
-            SegmentKind::Straight => 0.0,
-            SegmentKind::Arc { curvature } => curvature,
-        };
+        let k = seg.kind.curvature();
@@   (track.rs:162-164)
-        let curvature = match last.kind {
-            SegmentKind::Straight => 0.0,
-            SegmentKind::Arc { curvature } => curvature,
-        };
+        let curvature = last.kind.curvature();
```

**Fix 5** — `TrackPoint::edge(sign)` selector (`track.rs` + `lib.rs`)
```diff
--- a/packages/wasm-engine/src/track.rs   (add beside right_x/right_z, track.rs:69-70)
+++ b/packages/wasm-engine/src/track.rs
@@ impl TrackPoint {
     pub fn right_x(&self) -> f32 {  self.heading.cos() }
     pub fn right_z(&self) -> f32 { -self.heading.sin() }
+
+    /// A road-edge corner at `sign` × half-width from the centreline.
+    /// sign = -1.0 → left edge, +1.0 → right edge.
+    pub fn edge(&self, sign: f32) -> Vec3 {
+        Vec3 {
+            x: self.center.x + sign * self.right_x() * TRACK_HALF_WIDTH,
+            y: 0.0,
+            z: self.center.z + sign * self.right_z() * TRACK_HALF_WIDTH,
+        }
+    }
 }
--- a/packages/wasm-engine/src/lib.rs   (vertex_buffer corners, lib.rs:189-208)
+++ b/packages/wasm-engine/src/lib.rs
-            let bottom_left = Vec3 { x: bottom.center.x - bottom.right_x()*TRACK_HALF_WIDTH, y:0.0, z: bottom.center.z - bottom.right_z()*TRACK_HALF_WIDTH };
-            let bottom_right = Vec3 { x: bottom.center.x + bottom.right_x()*TRACK_HALF_WIDTH, y:0.0, z: bottom.center.z + bottom.right_z()*TRACK_HALF_WIDTH };
-            let top_right = Vec3 { x: top.center.x + top.right_x()*TRACK_HALF_WIDTH, y:0.0, z: top.center.z + top.right_z()*TRACK_HALF_WIDTH };
-            let top_left = Vec3 { x: top.center.x - top.right_x()*TRACK_HALF_WIDTH, y:0.0, z: top.center.z - top.right_z()*TRACK_HALF_WIDTH };
+            let bottom_left  = bottom.edge(-1.0);
+            let bottom_right = bottom.edge( 1.0);
+            let top_right    = top.edge( 1.0);
+            let top_left     = top.edge(-1.0);
// Also collapse the test at tests/lib_test.rs:70-72 into `p.edge(sign)` so the abstraction is single-sourced.
```

**Fix 7** — sweep FACT B over every position, not one (`tests/lib_test.rs`)
```diff
--- a/packages/wasm-engine/tests/lib_test.rs
+++ b/packages/wasm-engine/tests/lib_test.rs
@@ fn visible_window_stays_a_simple_arc()
-        // Worst case: s=300 (inside the κ=−0.02 arc that spans s=280–380).
-        // ... (single-position check at engine.position = 300.0) ...
+        // FACT B must hold at the WORST player position on the whole track, not one
+        // hand-picked s. On Engine::new() the worst window is NOT s=300 (~1.6 rad) but
+        // p≈2, where the κ=±0.05 arcs (s20–50 and s100–130) both fall in one 128 m
+        // window → ~3.0 rad. Sweep every position so a future arc tightening that pushes
+        // any window past 2π fails here instead of silently invalidating the proof.
+        let mut engine = Engine::new();
+        let track_end = engine.samples[engine.samples.len() - 1].arc_length;
+        let (mut worst_sweep, mut worst_pos, mut p) = (0.0_f32, 0.0_f32, 0.0_f32);
+        while p < track_end {
+            let w_lo = p + NEAR_PLANE;
+            let w_hi = (w_lo + VIEW_DISTANCE).min(track_end);
+            let steps = ((w_hi - w_lo) / SEGMENT_LENGTH).ceil() as usize;
+            let mut sweep = 0.0_f32;
+            for i in 0..=steps {
+                let s = (w_lo + i as f32 * SEGMENT_LENGTH).min(w_hi);
+                sweep += engine.sample(s).curvature.abs() * SEGMENT_LENGTH;
+            }
+            if sweep > worst_sweep { worst_sweep = sweep; worst_pos = p; }
+            p += SEGMENT_LENGTH;
+        }
+        assert!(worst_sweep < TAU,
+            "worst window sweep {worst_sweep:.3} rad ({:.1}°) at p={worst_pos:.1} ≥ 2π — FACT B broken",
+            worst_sweep.to_degrees());
```

---

## Open decisions (pending Tiger)

1. **Mode-1 scope** — apply `①-a` + `①-c` now to complete the "never poisons" property (Mode 2 /
   `①-b` is already landed), or defer `①-a` to a separate ticket? *(The original "both modes vs
   Mode-1-only" question is moot — Mode 2 is done.)*
2. **Process** — author the formal RFC doc (`.claude/tasks/harden-from-polyline.md`, status
   `proposed`) and run the FSM, or apply on your go since the approach is already approved?
3. **ADVISORY ordering** — apply the four LIVE ADVISORY fixes (1, 4, 5, 7) with `①-a`, or as a
   separate cleanup pass? Fix 2 only if `κ=−0.1` still appears; Fix 6 only if the truncation test
   is missing now that `①-b` is in.
4. **Source-file disposition** — tombstone `from-polyline-hardening-diff-plan-20260607.md` (→ this
   file) for full dedup, or keep it as a standalone diff-plan alongside this batch?

## Group ② — calibration

Empty for this consolidation: track-T was clean (no calibration-gap) and no Claude finding was a
false positive (no Part-IV harvest). *(The CODE_REVIEW.md diff-plan-artifact rule added this
session is a direct doc fix requested by Tiger, not a harvest from this review's delta.)*

---

## Verdict: **SHIP WITH FIXES — BLOCKING already closed**

The abandoned review's single **[BLOCKING]** defect (the unbounded varint read in `decode`) is
**fixed on the working tree** (`①-b` / review Fix 3 applied) — its old verdict line ("the single
most important fix is Fix 3") no longer holds and is superseded by this section. What remains:

- **One BLOCKING path still open:** Mode 1 (`①-a` + `①-c`) — `from_polyline` still returns `Engine`
  and panics first frame on an empty/`<2`-point decode. Apply to fully deliver the "never poisons
  the instance" property.
- **Four LIVE ADVISORY fixes:** Fix 1 (searchable `CULL_MIN_CZ`), Fix 4 (`SegmentKind::curvature`),
  Fix 5 (`TrackPoint::edge`), Fix 7 (FACT B position sweep).
- **Two contingent:** Fix 2 (apply only if any `κ=−0.1` comment survived the refactor — grep found
  none), Fix 6 (the truncation regression test — confirm present now that `①-b` landed).

## Fidelity ledger

| Principle | Kept location(s) | Confirmation |
|---|---|---|
| §3 Fail Loud, Not Silent | `polyline.rs` decode (Mode 2), `lib.rs` from_polyline (Mode 1) | Mode 2 reproduced + **applied**; Mode 1 reproduced, open. Clean Code Ch. 7 pp. 134–144 |
| §7 Searchable Names | `camera.rs:77` | FROM TEXT — Clean Code Ch. 2 pp. 53–56 (REFINE) |
| §7 Intention-Revealing Names | `lib.rs` κ comments | FROM CACHE (PRINCIPLES.md) — **appears resolved** in refactor |
| §8 Name The Combination (DRY) | `lib.rs` vertex_buffer corners | FROM TEXT — Clean Code Ch. 3 pp. 79–84; SICP §2.2.4 (CONFIRM) |
| §8 Name The Combination (DRY) | `track.rs:124,162` | FROM TEXT — Clean Code Ch. 3 p. 79, Ch. 12 pp. 203–207 (CONFIRM) |
| §1 Test At The Boundary | `tests/lib_test.rs:96` (FACT B sweep) | FROM TEXT — Clean Code Ch. 9 pp. 152–165 (REFINE → ADVISORY) |
| §1 Test At The Boundary | `polyline.rs` decode truncation | FROM TEXT — Clean Code Ch. 9 pp. 152–166 (REFINE → ADVISORY); test ≡ `decode_is_total_on_truncated_varint` |

*Dropped: §1 Humble Object @ `utils.rs:3` — cited chapters do not flag it (footprint/YAGNI, mis-cited).
Deduplicated: review Fix 3 + `polyline.rs:46` DRY folded into `①-b`; review Fix 6 folded into the
Part C truncation test.*
