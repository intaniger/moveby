//! emit-hotpath-bounds §① — the road/field forward cursor is byte-identical to the per-quad `sample()`.
//!
//! Two pins, `cargo test` path (no JS boundary, Core Principle 1):
//!  (1) on the REAL demo track, `cursor_advance` + `sample_between` reproduce `Engine::sample` BIT-for-bit
//!      over a fine monotone sweep — the by-construction proof at the seam the emit now uses;
//!  (2) a CRAFTED duplicate-arc table locks the bracket-equivalence the strictly-increasing real track
//!      never exercises (regression guard: a future coder who drops the `while`-loop assuming uniqueness,
//!      or lerps a discrete field, breaks this). `integrate_track` never emits a duplicate on a
//!      positive-length track, so the degenerate case is hand-built.

use wasm_engine::track::TrackPoint;
use wasm_engine::vec::Vec3;
use wasm_engine::{DividerPattern, Engine, EngineTestExt, cursor_advance, sample_between};

/// Every float field as a raw bit pattern (+ the discrete divider pattern) — a `-0.0 → +0.0` flip that
/// value-equality would miss shows up here, which is exactly the trap the `sample_between` seam avoids.
fn bits(p: &TrackPoint) -> Vec<u32> {
    vec![
        p.arc_length.to_bits(),
        p.center.x.to_bits(),
        p.center.y.to_bits(),
        p.center.z.to_bits(),
        p.heading.to_bits(),
        p.curvature.to_bits(),
        p.surface_length.to_bits(),
        p.half_width.to_bits(),
        p.dash_on.to_bits(),
        p.dash_gap.to_bits(),
        p.divider_color[0].to_bits(),
        p.divider_color[1].to_bits(),
        p.divider_color[2].to_bits(),
        p.divider_pattern as u32,
    ]
}

#[test]
fn road_cursor_fetch_is_byte_identical_to_sample() {
    // demo() builds from the known MOCK track; samples() exposes the table the emit cursor walks.
    let engine = Engine::demo();
    let samples = engine.samples();
    let track_end = samples[samples.len() - 1].arc_length;

    // A fine MONOTONE sweep — hits exact table arc_lengths, interior fractions, s=0, and past-the-end
    // (the +5 m) — every breakpoint kind emit_into feeds the cursor. Cursor seeded at 0 and CARRIED, just
    // like the emit (which seeds at `start`); each query must land on the same bracket `sample()` would.
    let steps = 4000;
    let mut c = 0usize;
    for i in 0..=steps {
        let s = (i as f32 / steps as f32) * (track_end + 5.0);
        c = cursor_advance(samples, c, s);
        let hi = c.min(samples.len() - 1);
        let lo = hi.saturating_sub(1);
        let via_cursor = sample_between(&samples[lo], &samples[hi], s);
        let via_sample = engine.sample(s);
        assert_eq!(
            bits(&via_cursor),
            bits(&via_sample),
            "cursor fetch diverged from sample() at s={s}"
        );
    }
}

#[test]
fn cursor_advance_matches_partition_point_including_duplicates() {
    // A crafted table with a DUPLICATE arc_length (5.0 at idx 2 AND 3) carrying DISTINCT curvature
    // (0.10 vs 0.90) — `integrate_track` never emits this on a positive-length track, so it is hand-built to
    // lock: (a) the cursor lands on `partition_point`'s bracket across the duplicate run, and (b) a discrete
    // field (curvature) takes the LOWER bracket (the LAST of the run), never a blend.
    let arcs = [0.0_f32, 2.0, 5.0, 5.0, 9.0, 12.0];
    let curvs = [0.0_f32, 0.05, 0.10, 0.90, 0.20, 0.20];
    let samples: Vec<TrackPoint> = arcs.iter().zip(curvs).map(|(&a, k)| tp(a, k)).collect();

    // Monotone query sweep incl. the duplicate value 5.0 and points between / at table entries.
    let queries = [0.0_f32, 1.0, 2.0, 3.5, 5.0, 7.0, 9.0, 11.0, 12.0, 13.0];
    let mut c = 0usize;
    for &s in &queries {
        c = cursor_advance(&samples, c, s);
        let expected = samples.partition_point(|p| p.arc_length <= s);
        assert_eq!(c, expected, "cursor_advance != partition_point at s={s}");
    }

    // s = 5.0: partition_point(≤5.0) = 4 (skips BOTH duplicates) ⇒ hi=4, lo=3 ⇒ sample_between reads the
    // LOWER bracket samples[3] (curvature 0.90 — the LAST of the run), exactly as Engine::sample would.
    let hi = samples
        .partition_point(|p| p.arc_length <= 5.0)
        .min(samples.len() - 1);
    let lo = hi.saturating_sub(1);
    let at_dup = sample_between(&samples[lo], &samples[hi], 5.0);
    assert_eq!(
        at_dup.curvature, 0.90,
        "a duplicate arc_length must resolve to the LOWER bracket (last of the run), un-lerped"
    );
}

/// Minimal `TrackPoint` for the crafted degenerate table (only `arc_length`/`curvature` vary; the rest are
/// fixed so a bracket mismatch surfaces in `curvature`).
fn tp(arc: f32, curvature: f32) -> TrackPoint {
    TrackPoint {
        arc_length: arc,
        center: Vec3 {
            x: arc,
            y: 0.0,
            z: 0.0,
        },
        heading: 0.0,
        curvature,
        surface_length: arc,
        half_width: 4.0,
        divider_pattern: DividerPattern::Dashed,
        divider_color: [1.0, 1.0, 1.0],
        dash_on: 3.0,
        dash_gap: 9.0,
    }
}
