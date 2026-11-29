//! The shared [0, 1] colour check — text labels (T4) and lane dividers (L6) reuse the exact
//! same rule, so it lives once in `base/`.

/// A color component is invalid iff NaN or outside [0, 1] (T4 text labels + L6 lane dividers — `pub(crate)`
/// so `track::validate_lanes` reuses the exact same `[0, 1]` check).
pub(crate) fn color_bad(color: &[f32; 3]) -> bool {
    color
        .iter()
        .any(|&c| c.is_nan() || !(0.0..=1.0).contains(&c))
}

