//! ROUTE sample helpers — the per-frame interpolation seam over the sample table:
//! `sample_between` (the lerp core `Core::sample` and both emit cursors share),
//! `cursor_advance` (the forward cursor), `lerp`, and `max_window_quads` (the worst-case
//! quad budget the road and field stores size from).

use crate::base::consts::ViewDistance;
use crate::base::vec::Vec3;
use crate::route::track::TrackPoint;

/// The densest view-distance-wide window's quad count (+ 2 margin) — the per-frame worst-case quad budget
/// for THIS sample table. `RoadLayer::emit` emits (interior + 1) quads (interior = samples strictly inside the
/// open window); the two-pointer sweep finds the max. A uniform ⌈view distance / SEGMENT_LENGTH⌉ estimate is
/// WRONG for the polyline path of `Engine::from_parts` (one segment per GPS edge packs a dense window
/// tighter than SEGMENT_LENGTH —
/// the deployed route peaks at 327 quads vs the uniform 321). `+ 2` covers the near/far boundary slivers
/// and off-by-one. Shared sizing base for the road (`max_window_floats`) and field (`max_field_floats`),
/// each scaling it by their stride.
pub(crate) fn max_window_quads(samples: &[TrackPoint], view: ViewDistance) -> usize {
    let mut max_count = 0usize;
    let mut j = 0usize;
    for (i, p) in samples.iter().enumerate() {
        if j < i {
            j = i;
        }
        while j < samples.len() && samples[j].arc_length < p.arc_length + view.metres {
            j += 1;
        }
        max_count = max_count.max(j - i);
    }
    max_count + 2
}

/// Interpolate a `TrackPoint` at arc-length `s` between bracket samples `a` (lower) and `b` (upper) — the
/// lerp core extracted from `Engine::sample` so the per-frame emit forward cursor reaches the SAME
/// interpolation without re-binary-searching (emit-hotpath-bounds §①). `t` is clamped to [0,1] so an `s`
/// past a bracket returns that endpoint (no extrapolation); a zero-span bracket (`span ≤ 1e-6` — a
/// duplicate / clamped end) gives `t = 0` ⇒ the LOWER sample. DISCRETE fields (`curvature`, divider style)
/// take `a` UN-lerped — per-segment / per-span, never blended (lane-divider-type.md §A); the rest lerp.
pub fn sample_between(a: &TrackPoint, b: &TrackPoint, s: f32) -> TrackPoint {
    let span = b.arc_length - a.arc_length;
    let t = if span > 1e-6 {
        ((s - a.arc_length) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    TrackPoint {
        arc_length: lerp(a.arc_length, b.arc_length, t),
        center: Vec3 {
            x: lerp(a.center.x, b.center.x, t),
            y: lerp(a.center.y, b.center.y, t),
            z: lerp(a.center.z, b.center.z, t),
        },
        heading: lerp(a.heading, b.heading, t),
        // Curvature is piecewise-constant per segment, not linear — lower bracket (correct across a sparse
        // straight pair, identical within an arc). Matches `sample()`.
        curvature: a.curvature,
        surface_length: lerp(a.surface_length, b.surface_length, t),
        half_width: lerp(a.half_width, b.half_width, t),
        // Divider style is DISCRETE / per-span — lower bracket, never lerped (a vertex is planted at every
        // span boundary, so no boundary lies strictly between a and b).
        divider_pattern: a.divider_pattern,
        divider_color: a.divider_color,
        dash_on: a.dash_on,
        dash_gap: a.dash_gap,
    }
}

/// Advance a monotone forward cursor to `partition_point(arc_length ≤ s)` — the first index whose
/// arc_length is STRICTLY greater than `s` — from a start `c` that is ≤ that index (the caller's `s` is
/// non-decreasing across calls). Returns exactly what `samples.partition_point(|p| p.arc_length <= s)`
/// returns (may be `samples.len()`), so a per-frame emit walking a sorted breakpoint sweep gets the bracket
/// WITHOUT a per-quad binary search (emit-hotpath-bounds §①): seed `c` at the window's first index, carry
/// the return forward ⇒ amortized O(1)/call. The `while` skips an ENTIRE run of equal arc_lengths (a
/// duplicate / zero-span), landing on the first strictly-greater index just as `partition_point` does.
pub fn cursor_advance(samples: &[TrackPoint], mut c: usize, s: f32) -> usize {
    while c < samples.len() && samples[c].arc_length <= s {
        c += 1;
    }
    c
}

/// Linear interpolation `a + (b−a)·t`. The lone domain-agnostic generic, folded in when the single-fn
/// `utils.rs` was eliminated (T-8 reversed at settle). Plain Rust — its `#[wasm_bindgen]` export was
/// dropped (engine-build-flavors RFC: zero JS consumers ever, verified); only `sample_between` (its
/// neighbour in this file) calls it, so the fn stays.
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

