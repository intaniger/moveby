---
reviewer: tiger
subject: depth-test
date: 2026-06-09
status: IN PROGRESS — Tiger authoring; T-1 is the start, more findings to come
verdict: pending (not yet assembled)
paired_with: depth-test-claude-20260609.md
---

<!--
  Track-T report — Tiger's INDEPENDENT review (CODE_REVIEW.md Part I, track T) of the depth-test
  RFC changeset. The findings, severities, and dispositions here are TIGER'S — Claude structures
  and scribes them and supplies the marked "grounding (Claude)" corroboration, nothing more.
  (An earlier draft of this file was Claude voice-over asserting dispositions in Tiger's name; it
  was discarded — this version carries only Tiger's own judgment.) depth-test is Tier 3
  (projection geometry) ⇒ track-T is MANDATORY (no t_skip). Joins track-C
  (depth-test-claude-20260609.md) at reconcile once Tiger declares the review complete.
-->

## Track-T report (in progress)

**Scope** — Subject: the `depth-test` RFC changeset (D2: painter's-order → depth buffer),
committed early at `da340ad`. Track-T runs INDEPENDENT of track-C
(`depth-test-claude-20260609.md`); overlap is reconciled at join, not pre-merged. Lens: does this
fit *this* renderer (looking forward to the `hills` rebase it unblocks), not a book-page audit.

**Findings**

| Principle | Reasoning | Proposed diff |
|---|---|---|
| **T-1** · `[Cohesion / module placement]` · `[ADVISORY]` · `consts.rs:75 — depth_ndc` | `depth_ndc` is a `pub fn` living in `consts.rs`, a constants-only module — **it shouldn't be here**. **Disposition: FIX (ii)** — extract a cohesive `depth.rs` that owns `SCALE_NEAR` / `SCALE_FAR` + `depth_ndc` + a `bounds()`. `Engine::depth_bounds(&self)` then becomes a thin shell delegating to `depth::bounds()`, so **the old `depth_bounds(&self)` unused-receiver question is absorbed into this move — it is not a standing finding of its own** (the method stops being the home of the data and becomes a plain exposure seam, so the "unused `&self`" smell dissolves). _Grounding (Claude, corroboration): `depth_ndc` is the only `pub fn` in `consts.rs` (everything else is `pub const` / data); the tree already homes pure fns elsewhere — `lerp` lives in `utils.rs` — so (ii) restores the project's own split rather than inventing one._ | (ii) `depth.rs` extraction — settle later |

### T-1 proposed diff — the `depth.rs` extraction (ii)

Concrete shape of the fix (over `da340ad`). Pure relocation — the `depth_ndc` body is byte-identical
to today's `consts.rs:76`, so the char-diffed GLSL mirror and the `cargo`-pinned seam are untouched.

**1. NEW `packages/wasm-engine/src/depth.rs`** — the depth-map block lifted out of `consts.rs`
(lines 54–77), plus a `bounds()` that single-sources the `[near, far]` pairing + its order:

```rust
//! The depth map: perspective-scale → NDC depth z, plus the two bounds that bracket the visible
//! cz window. The GPU depth-tests on gl_Position.z (written in the vertex shader); `depth_ndc` is
//! the canonical Rust definition + cargo-test seam, and the GLSL `depthNdc` in
//! engine-binding/src/webgl.ts mirrors it line-for-line, fed `bounds()` as uniforms (via
//! Engine::depth_bounds) so no constant drifts between Rust and GLSL. See depth-test.md.
//!
//! gl_Position.z is written from a_scale = CAMERA_DEPTH / cz, keeping w = 1. Because a_scale ∝
//! 1/cz is EXACTLY linear in screen space (the fact perspective-correct interpolation rests on), a
//! LINEAR map of a_scale is the exact per-pixel perspective depth — no mid-triangle error.

use crate::consts::{CAMERA_DEPTH, NEAR_PLANE, VIEW_DISTANCE};

// The bounds bracket the visible cz window so the drawn road fills NDC depth [-1, 1]:
//   nearest drawn cz = NEAR_PLANE                  → a_scale = SCALE_NEAR (largest)  → z = -1
//   farthest drawn cz = NEAR_PLANE + VIEW_DISTANCE → a_scale = SCALE_FAR  (smallest) → z = +1
pub const SCALE_NEAR: f32 = CAMERA_DEPTH / NEAR_PLANE;
pub const SCALE_FAR: f32 = CAMERA_DEPTH / (NEAR_PLANE + VIEW_DISTANCE);

/// The two perspective-scale bounds the depth map brackets, in the order `[near, far]` the
/// renderer feeds to `u_scaleNear` / `u_scaleFar`. Single source for the pairing AND its order.
pub fn bounds() -> [f32; 2] {
    [SCALE_NEAR, SCALE_FAR]
}

/// Map a vertex's perspective scale (CAMERA_DEPTH / cz) to its NDC depth z ∈ [-1, 1].
/// Linear in `scale`, so under w = 1 it interpolates to the exact perspective depth. Smaller
/// scale (larger cz, farther) → larger z, so with clear-to-1.0 + depthFunc LEQUAL the nearest
/// fragment wins per pixel. `.clamp(-1.0, 1.0)` is a branchless backstop: a far vertex whose cz
/// rounds a hair past the window maps to exactly +1 instead of being clipped by the GPU far
/// plane (a one-pixel horizon sliver). Mirrored EXACTLY by GLSL `depthNdc` (webgl.ts).
pub fn depth_ndc(scale: f32) -> f32 {
    (-1.0 + 2.0 * (SCALE_NEAR - scale) / (SCALE_NEAR - SCALE_FAR)).clamp(-1.0, 1.0)
}
```

**2. `consts.rs`** — delete lines 54–77 (the whole `// ── Depth map ──` block). `CAMERA_DEPTH` /
`NEAR_PLANE` / `VIEW_DISTANCE` stay; `depth.rs` imports them.

**3. `lib.rs`** — three edits:
- add `pub mod depth;` after `pub mod consts;`
- drop `SCALE_FAR, SCALE_NEAR` from the `consts` import →
  `use consts::{DASH_FULL_PERIOD, MOCK_SEGMENTS, NEAR_PLANE, SEGMENT_LENGTH, VIEW_DISTANCE};`
- `depth_bounds` delegates:
  ```rust
  pub fn depth_bounds(&self) -> Vec<f32> {
      depth::bounds().to_vec()
  }
  ```

**4. `tests/depth_test.rs`** — split the import (the geometry symbols move crates-modules):
```rust
use wasm_engine::Engine;
use wasm_engine::consts::{CAMERA_DEPTH, NEAR_PLANE, VIEW_DISTANCE};
use wasm_engine::depth::{SCALE_FAR, SCALE_NEAR, depth_ndc};
```

**5. `engine-binding/src/webgl.ts:48`** — one word: `// depth_ndc in consts.rs.` → `… in depth.rs.`

**6. doc-location sync** (the two cross-refs that name the old home):
- `ENGINE_FOUNDATIONS.md:165` — `the Rust \`consts::depth_ndc\`` → `\`depth::depth_ndc\``
- `tasks/depth-test.md:191` — `… mirror) in \`consts.rs\`/\`camera.rs\`` → `… in \`depth.rs\``

**Check after applying:** `cargo test -p wasm-engine` (same green count — pure relocation) +
`cargo clippy` (catches a mis-counted unused import).

---

**More findings pending** — T-1 is the start of the review; Tiger is still working the changeset.
Verdict, reconcile notes, and any calibration harvest are deliberately **not yet written** (no
voice-over placeholders). They get authored once Tiger declares track-T complete.
