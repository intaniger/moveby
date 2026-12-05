//! The `cz ⊥ y` transparency guard: elevation moves a vertex ONLY in `ndc_y`, leaving depth
//! untouched — which is what keeps hills transparent to the depth-tested engine (hills.md §3).
//!
//! Because the camera's `forward.y = 0`, depth `cz = ray·forward` annihilates the y term — so a
//! corner's depth, hence the perspective scale `CAMERA_DEPTH/cz` that drives BOTH depth-test's
//! `gl_Position.z` AND the behind-camera cull, is identical at any elevation. The guard also
//! tripwires a future camera-pitch regression: `forward.y ≠ 0` would fold y into `cz` and z-clip
//! elevated road out of depth-test's `[SCALE_NEAR, the far scale]` window.

use wasm_engine::camera::Camera;
use wasm_engine::consts::{CAMERA_HEIGHT, SEGMENT_LENGTH};
use wasm_engine::track::{SegmentKind, TrackSegment, integrate_track};
use wasm_engine::vec::Vec3;

/// A camera on the road centreline at heading `theta` — exactly the basis `Camera::at` builds,
/// with the load-bearing `forward.y = 0`.
fn horizontal_camera(theta: f32) -> Camera {
    Camera {
        pos: Vec3 {
            x: 0.0,
            y: CAMERA_HEIGHT,
            z: 0.0,
        },
        forward: Vec3 {
            x: theta.sin(),
            y: 0.0,
            z: theta.cos(),
        },
        aspect: 1.0, // aspect-ratio-correction: 1.0 = no-op ⇒ matches `Camera::at`'s default
    }
}

#[test]
fn depth_is_independent_of_elevation() {
    // For several headings, several in-front (x, z) corners, and several elevations h, lift the
    // corner from y=0 to y=h and check that:
    //   • scale (= CAMERA_DEPTH/cz) is UNCHANGED   → cz ⊥ y → depth-test & cull see the same value
    //   • ndc_x is UNCHANGED                       → cx ⊥ y too (right.y = 0)
    //   • ndc_y shifts by EXACTLY scale·h          → elevation maps purely to a vertical screen move
    // (project returns (ndc_x, ndc_y, scale).)
    for &theta in &[0.0_f32, 0.3, -0.7] {
        let cam = horizontal_camera(theta);
        for &(x, z) in &[(2.0_f32, 10.0_f32), (-3.0, 25.0), (4.0, 60.0)] {
            let base = cam
                .project(Vec3 { x, y: 0.0, z })
                .expect("flat corner is in front of the camera");

            for &h in &[-5.0_f32, 1.0, 3.0, 12.0] {
                let lifted = cam
                    .project(Vec3 { x, y: h, z })
                    .expect("elevation must not change the cull outcome (cz ⊥ y)");

                // scale ∝ 1/cz, so equal scale ⟺ equal cz. cz = x·fx + (y−cam.y)·0 + z·fz, the
                // y term annihilated → bit-identical for any h.
                assert!(
                    (lifted.2 - base.2).abs() < 1e-6,
                    "scale (∝ 1/cz) changed with elevation: θ={theta} (x,z)=({x},{z}) h={h}"
                );
                // ndc_x = scale·(x·fz − z·fx) — no y term, so unchanged.
                assert!(
                    (lifted.0 - base.0).abs() < 1e-6,
                    "ndc_x changed with elevation: θ={theta} (x,z)=({x},{z}) h={h}"
                );
                // ndc_y = scale·(world.y − cam.y), so Δndc_y = scale·Δy = scale·h exactly.
                let expected_dy = base.2 * h;
                assert!(
                    ((lifted.1 - base.1) - expected_dy).abs() < 1e-5,
                    "ndc_y shift ≠ scale·h: θ={theta} (x,z)=({x},{z}) h={h}, got {} expected {expected_dy}",
                    lifted.1 - base.1
                );
            }
        }
    }
}

#[test]
fn camera_rides_the_road_elevation() {
    // The eye rides the road surface: pos.y = center.y + CAMERA_HEIGHT. A sloped track is what
    // exercises this, since on a flat track (center.y = 0) it is INVISIBLE — identical to a bare
    // CAMERA_HEIGHT. At the top of a Straight(50)@0.08 the road is at y = 4.0, so the eye must sit
    // at 4.0 + CAMERA_HEIGHT — NOT a flat CAMERA_HEIGHT.
    let samples = integrate_track(
        &[TrackSegment {
            length: 50.0,
            kind: SegmentKind::Straight,
            slope: 0.08,
            slope_rate: 0.0,
        }],
        SEGMENT_LENGTH,
    );
    let crest = samples.last().unwrap(); // road_y = 0.08·50 = 4.0
    let cam = Camera::at(crest, 0.0, CAMERA_HEIGHT);

    assert!(
        (cam.pos.y - (crest.center.y + CAMERA_HEIGHT)).abs() < 1e-6,
        "camera eye must ride the road: pos.y = center.y + CAMERA_HEIGHT, got {}",
        cam.pos.y
    );
    assert!(
        (cam.pos.y - (4.0 + CAMERA_HEIGHT)).abs() < 1e-4,
        "at the y=4.0 crest the eye sits at 4.0 + CAMERA_HEIGHT, got {}",
        cam.pos.y
    );
    // forward stays horizontal — the load-bearing premise of cz ⊥ elevation (no pitch).
    assert_eq!(
        cam.forward.y, 0.0,
        "forward.y must stay 0 (no camera pitch)"
    );
}

#[test]
fn cull_outcome_is_elevation_blind_on_both_sides_of_the_fence() {
    // The other half of hills §3: elevation can neither RESCUE a culled point nor CULL a visible
    // one. θ = 0 ⇒ the camera looks down +Z from the origin, so cz = world.z — the cull fence sits
    // at z = CULL_MIN_CZ, readable at a glance. h = 0.0 is the flat baseline; the other elevations
    // probe the dimension a flat-only test never exercises.
    let cam = horizontal_camera(0.0);

    for &h in &[-5.0_f32, 0.0, 3.0, 12.0] {
        // BEHIND the eye, and IN the camera plane: the cull fires — at any elevation.
        assert!(
            cam.project(Vec3 {
                x: 2.0,
                y: h,
                z: -10.0
            })
            .is_none(),
            "behind the camera (cz = -10) must cull at y = {h}"
        );
        assert!(
            cam.project(Vec3 {
                x: 2.0,
                y: h,
                z: 0.0
            })
            .is_none(),
            "in the camera plane (cz = 0 < CULL_MIN_CZ) must cull at y = {h}"
        );
        // IN FRONT: projects — at any elevation.
        assert!(
            cam.project(Vec3 {
                x: 2.0,
                y: h,
                z: 10.0
            })
            .is_some(),
            "in front (cz = 10) must project at y = {h}"
        );
    }
}
