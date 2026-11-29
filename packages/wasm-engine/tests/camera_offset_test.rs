//! lib-route-camera Phase 1 — the two ride offsets (decisions 25–27). `Camera::at(point, x, y)` puts
//! the eye at `C(s) + N(s)·x + (0, y, 0)` and keeps `forward` on the road's tangent T(s). The defaults
//! `(0.0, CAMERA_HEIGHT)` are the historic centreline camera bit for bit; the `lib-baseline-gate`
//! goldens pin the same through the whole engine path (never blessed).

use wasm_engine::camera::Camera;
use wasm_engine::consts::CAMERA_HEIGHT;
use wasm_engine::track::{integrate_track, SegmentKind, TrackSegment};
use wasm_engine::Engine;
use wasm_engine::EngineTestExt;

/// Sweep 1 000 positions across the MOCK track (arcs and hills — varied headings and elevations):
/// with the default offsets the camera IS today's centreline camera, bit for bit. Every field
/// compares with `==` (exact f32): the `x != 0.0` guard skips the side term, and
/// `center.y + CAMERA_HEIGHT` is the same expression the old body evaluated.
#[test]
fn default_offsets_are_todays_camera() {
    let engine = Engine::demo();
    let step = engine.track_length() / 1000.0;
    for i in 0..1000 {
        let p = engine.sample(i as f32 * step);
        let cam = Camera::at(&p, 0.0, CAMERA_HEIGHT);
        assert!(
            cam.pos.x == p.center.x,
            "s={}: eye.x moved at the default x=0",
            p.arc_length
        );
        assert!(
            cam.pos.y == p.center.y + CAMERA_HEIGHT,
            "s={}: eye.y is not center.y + CAMERA_HEIGHT",
            p.arc_length
        );
        assert!(
            cam.pos.z == p.center.z,
            "s={}: eye.z moved at the default x=0",
            p.arc_length
        );
        assert!(
            cam.forward.x == p.tangent_x() && cam.forward.z == p.tangent_z(),
            "s={}: forward left the tangent",
            p.arc_length
        );
        assert!(
            cam.forward.y == 0.0,
            "s={}: forward.y must stay 0",
            p.arc_length
        );
        assert!(
            cam.aspect == 1.0,
            "s={}: the bare constructor stays aspect=1.0",
            p.arc_length
        );
    }
}

/// At θ = 30° the right vector is N = (cos θ, −sin θ), so `x = 1.5` moves the eye by
/// `(1.5·cos 30°, 0, −1.5·sin 30°) ≈ (1.30, 0, −0.75)` (within 1e-6) and `forward` stays the
/// tangent. The sample comes from `integrate_track` (the real producer): one arc segment whose
/// closed-form heading `θ = θ0 + k·u` is EXACTLY 30° at its end (u = length = 1 ⇒ θ = κ·1.0 = κ).
#[test]
fn side_offset_moves_the_eye_along_n() {
    let theta = 30.0_f32.to_radians();
    let segments = [TrackSegment {
        length: 1.0,
        kind: SegmentKind::Arc { curvature: theta },
        slope: 0.0,
        slope_rate: 0.0,
    }];
    let samples = integrate_track(&segments, 1.0);
    let p = &samples[samples.len() - 1];
    assert!(
        p.heading == theta,
        "fixture: the endpoint heading must be exactly 30°"
    );

    let cam = Camera::at(p, 1.5, CAMERA_HEIGHT);
    let (dx, dz) = (1.5 * 0.866_025_4, -0.75); // N(30°)·1.5 — the analytic expectation
    assert!(
        (cam.pos.x - (p.center.x + dx)).abs() < 1e-6,
        "the eye moved along x by cos θ·1.5"
    );
    assert!(
        cam.pos.y == p.center.y + CAMERA_HEIGHT,
        "the side term never touches y"
    );
    assert!(
        (cam.pos.z - (p.center.z + dz)).abs() < 1e-6,
        "the eye moved along z by −sin θ·1.5"
    );
    assert!(
        cam.forward.x == theta.sin() && cam.forward.z == theta.cos(),
        "forward unchanged"
    );
    assert!(cam.forward.y == 0.0);

    // x = 0 leaves C(s) untouched — bit for bit, the guard's whole job.
    let cam0 = Camera::at(p, 0.0, CAMERA_HEIGHT);
    assert!(cam0.pos.x == p.center.x && cam0.pos.z == p.center.z);
}

/// On a 10 % slope the sample carries the integrated elevation in `center.y`, and the eye is `y`
/// above that surface — the camera rides the hill, never a world-height eye (decision 27). A
/// constant-slope straight merges to ONE start sample plus the closing endpoint, so the read is the
/// endpoint: `center.y = 0.1·100 = 10` (exact in f32).
#[test]
fn height_offset_rides_the_hill() {
    let segments = [TrackSegment {
        length: 100.0,
        kind: SegmentKind::Straight,
        slope: 0.1,
        slope_rate: 0.0,
    }];
    let samples = integrate_track(&segments, 10.0);
    let p = &samples[samples.len() - 1];
    assert!(
        p.center.y == 10.0,
        "fixture: 10 % of 100 m climbs to exactly 10.0"
    );

    let cam = Camera::at(p, 0.0, 5.0);
    assert!(
        cam.pos.y == 15.0,
        "the eye is y above the surface elevation"
    );
    assert!(cam.pos.x == p.center.x && cam.pos.z == p.center.z);
}
