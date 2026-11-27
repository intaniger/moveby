//! Depth-map gate: pins `depth_ndc`, the pure Rust mirror of the GLSL that writes `gl_Position.z`
//! from `a_scale` (RFC `.claude/tasks/depth-test.md`). The GLSL is the untestable shell; this is
//! the seam (CLAUDE.md Core Principle 1).
//!
//! These pin the map so a later edit can't silently invert or mis-scale it:
//!   • monotonic INCREASING as cz walks near → far (so the nearest fragment wins under LEQUAL),
//!   • output always in [-1, 1] (never GPU-clipped),
//!   • endpoints land on ∓1 (the view window fills the whole depth range).
//!
//! NOTE: this gate proves the RUST map is correct. It cannot prove the GLSL hand-copy matches —
//! that is a character-level diff plus a real >90° overlap on the deployed track.

use wasm_engine::Engine;
use wasm_engine::EngineTestExt;
use wasm_engine::consts::{
    CAMERA_DEPTH, NEAR_PLANE, SCALE_FAR, SCALE_NEAR, VIEW_DISTANCE, depth_ndc,
};

#[test]
fn depth_ndc_walks_monotonically_from_minus_one_to_plus_one_across_the_window() {
    let near_cz = NEAR_PLANE;
    let far_cz = NEAR_PLANE + VIEW_DISTANCE;

    // Endpoints: the nearest drawn depth maps to -1, the farthest to +1.
    assert!(
        (depth_ndc(CAMERA_DEPTH / near_cz) + 1.0).abs() < 1e-5,
        "near endpoint is not -1"
    );
    assert!(
        (depth_ndc(CAMERA_DEPTH / far_cz) - 1.0).abs() < 1e-5,
        "far endpoint is not +1"
    );

    // Sweep cz across the window; z must strictly increase and stay in range. (scale = D/cz
    // strictly decreases as cz grows, and the map is decreasing in scale, so z strictly grows.)
    let steps = 1000;
    let mut prev = f32::NEG_INFINITY;
    for i in 0..=steps {
        let cz = near_cz + (far_cz - near_cz) * (i as f32 / steps as f32);
        let z = depth_ndc(CAMERA_DEPTH / cz);
        assert!((-1.0..=1.0).contains(&z), "z={z} out of [-1,1] at cz={cz}");
        assert!(z > prev, "not monotonic at cz={cz}: z={z} <= prev={prev}");
        prev = z;
    }
}

#[test]
fn depth_bounds_exposes_the_two_consts_in_order() {
    // The uniform source the renderer reads. Order matters: [near, far].
    assert_eq!(Engine::demo().depth_bounds(), vec![SCALE_NEAR, SCALE_FAR]);
}
