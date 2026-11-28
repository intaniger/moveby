---
reviewer: Tanakorn Pisnupoomi
subject: f85dbbd "ai: merge-straight-quads" (commit changeset, reviewed as-committed)
date: 2026-06-07
verdict: SHIP WITH FIXES
mode: independent (commit-by-commit series; RFC already approved — report and stop, no reconcile)
---

# Code Review — `f85dbbd` *merge-straight-quads* (track T)

## Findings 

### Test should be separated to a separate file. Not including

```
#[cfg(test)]
```
Should not be included in same file, i.e. lib.rs. Instead, `mkdir -p tests/` and move it there with suffix `_test.rs`, i.e. `lib_test.rs`

### Mock constant should be moved to `consts.rs`

```rust
        let segments = [
            TrackSegment {
                length: 20.0,
                kind: SegmentKind::Straight,
            },
            TrackSegment {
                length: 30.0,
                kind: SegmentKind::Arc { curvature: 0.05 },
            },
            TrackSegment {
                length: 50.0,
                kind: SegmentKind::Straight,
            },
            TrackSegment {
                length: 30.0,
                kind: SegmentKind::Arc { curvature: -0.05 },
            },
            TrackSegment {
                length: 100.0,
                kind: SegmentKind::Straight,
            },
            TrackSegment {
                length: 50.0,
                kind: SegmentKind::Arc { curvature: -0.01 },
            },
            TrackSegment {
                length: 100.0,
                kind: SegmentKind::Arc { curvature: -0.1 },
            },
            TrackSegment {
                length: 1000.0,
                kind: SegmentKind::Straight,
            },
        ]
```

Should be moves to `consts.rs`. 

```diff
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
-use consts::{NEAR_PLANE, RUMBLE_LENGTH, SEGMENT_LENGTH, VIEW_DISTANCE};
+use consts::{MOCK_SEGMENTS, NEAR_PLANE, RUMBLE_LENGTH, SEGMENT_LENGTH, VIEW_DISTANCE};
```

### match with four function call sounds verbose - OPEN FOR AI's PROPOSED ALTERNATIVE

```rust
@@lib.rs:L266
let (proj_bottom_left, proj_bottom_right, proj_top_right, proj_top_left) = match (
    cam.project(bottom_left),
    cam.project(bottom_right),
    cam.project(top_right),
    cam.project(top_left),
) {
    (Some(a), Some(b), Some(c), Some(d)) => (a, b, c, d),
    _ => continue,
};
```

Alternatives: OPEN FOR DISCUSS.
