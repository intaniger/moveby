//! Cargo-tests the perspective aspect-ratio term (aspect-ratio-correction RFC). The riskiest projection
//! math — ndc_x shrinks by `aspect`, ndc_y and the depth `scale` are untouched, and aspect=1.0 is the
//! byte-identical no-op — verified behind the pure `Camera::project` seam (Core Principle 1). project-
//! in-shader (2026-07-18) retired every PASS's Rust-side projection (road/field/scenery/text all emit
//! world-space now), so `Camera::project` itself — and `Engine::aspect()`, the one channel that still
//! carries the value across the seam — are what this file pins; the per-pass emits are instead proven
//! aspect-INVARIANT (world-space ⇒ no camera term left in Rust to vary).

use wasm_engine::EngineTestExt;
use wasm_engine::camera::Camera;
use wasm_engine::consts::CAMERA_HEIGHT;
use wasm_engine::vec::Vec3;
use wasm_engine::{
    AtlasGrid, Engine, FieldSpan, SceneryConfig, SceneryObject, Side, Sprite,
};

// A heading-0 camera at the origin (the basis `Camera::at` builds on a straight) with a settable aspect.
fn cam(aspect: f32) -> Camera {
    Camera {
        pos: Vec3 {
            x: 0.0,
            y: CAMERA_HEIGHT,
            z: 0.0,
        },
        forward: Vec3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        },
        aspect,
    }
}

#[test]
fn aspect_divides_ndc_x_only_leaving_ndc_y_and_scale_untouched() {
    // A genuinely off-axis, lifted point 40 m ahead: ray = (8, 5, 40) ⇒ cx = 8, cy = 5, cz = 40.
    let p = Vec3 {
        x: 8.0,
        y: CAMERA_HEIGHT + 5.0,
        z: 40.0,
    };
    let (x1, y1, s1) = cam(1.0).project(p).expect("in front of the camera");
    let (x2, y2, s2) = cam(2.0).project(p).expect("in front of the camera");

    assert!(
        x1.abs() > 1e-3,
        "guard: the test point is genuinely off-axis (cx != 0), got ndc_x {x1}"
    );
    assert!(
        (x2 - x1 / 2.0).abs() < 1e-6,
        "aspect=2 must HALVE ndc_x: got {x2}, expected {}",
        x1 / 2.0
    );
    assert_eq!(y1, y2, "ndc_y must be aspect-INDEPENDENT");
    assert_eq!(s1, s2, "the depth `scale` must be aspect-INDEPENDENT");
}

#[test]
fn camera_at_default_aspect_is_the_no_op_one() {
    // Bare `Camera::at` is the baseline: aspect 1.0 ⇒ project divides ndc_x by 1 ⇒ byte-identical.
    let engine = Engine::demo();
    let tp = engine.sample(0.0);
    assert_eq!(
        Camera::at(&tp, 0.0, CAMERA_HEIGHT).aspect,
        1.0,
        "Camera::at must default to the no-op aspect 1.0 (the existing suite's baseline)"
    );
}

// One off-centre card (lateral 4 m ⇒ its corners have ndc_x != 0) on the MOCK flat early straight
// (seg 0: Straight, slope 0, s ∈ [0, 50]); worldSize 6×9, cell #1 of a 2×2 / 64² atlas.
fn one_card(s: f32, lateral: f32) -> SceneryConfig {
    SceneryConfig {
        atlas: AtlasGrid {
            cols: 2,
            rows: 2,
            px_width: 64,
            px_height: 64,
        },
        sprites: vec![Sprite {
            sprite: 1,
            world_size: [6.0, 9.0],
            cell_span: [1, 1],
        }],
        objects: vec![SceneryObject {
            s,
            lateral,
            sprite: 1,
            elevation_m: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
            rotation_origin: [0.5, 0.0],
            animate: None,
            oscillate: None,
            shape: None,
        }],
        assets: vec![],
        placed: vec![],
    }
}

#[test]
fn scenery_world_space_emit_is_aspect_invariant() {
    // project-in-shader (2026-07-18, extended to scenery): retired the scenery pass's Rust-side
    // projection too — `scenery_buffer()` now emits absolute WORLD-SPACE corners, so aspect can no
    // longer reach it there. This REPLACES the pre-rewrite invariant ("aspect halves scenery ndc_x")
    // with its post-rewrite twin: the scenery emit is aspect-INDEPENDENT (byte-identical whichever
    // aspect is set); `Engine::aspect()` (checked in the road test above) is the one channel left that
    // carries the value, for every pass's vertex shader `u_aspect` to apply.
    let build = || {
        let mut e = Engine::demo_with_scenery(one_card(30.0, 4.0))
            .expect("a valid MOCK-track scenery config builds");
        e.core.position = 0.0;
        e
    };
    let buf1 = build().scenery_buffer(); // default aspect 1.0
    let mut e2 = build();
    e2.set_aspect(2.0);
    let buf2 = e2.scenery_buffer();

    assert!(
        !buf1.is_empty(),
        "the card at s=30 must be in view at position 0"
    );
    assert_eq!(
        buf1, buf2,
        "scenery world-space geometry must be BYTE-IDENTICAL regardless of aspect — projection (where \
         aspect used to apply) no longer runs in Rust for the scenery pass"
    );
}

#[test]
fn road_world_space_emit_is_aspect_invariant_and_aspect_is_exposed_for_the_shader() {
    // project-in-shader (2026-07-18) retired the road's Rust-side projection: `vertex_buffer()` now
    // emits absolute WORLD-SPACE corners (consts.rs), so aspect can no longer reach it there — this
    // REPLACES the pre-rewrite invariant this test used to check ("aspect halves road ndc_x") with its
    // post-rewrite twin: the road emit is now aspect-INDEPENDENT (byte-identical whichever aspect is
    // set), and `Engine::aspect()` is the one channel left that carries the value across the WASM→JS
    // seam for the vertex shader's `u_aspect` to apply — exactly once, nowhere else (scenery/field/text
    // are UNCHANGED by this RFC and still route aspect through `camera_at`, covered by the tests above).
    let mut e1 = Engine::demo();
    e1.core.position = 0.0;
    let buf1 = e1.vertex_buffer();
    let mut e2 = Engine::demo();
    e2.core.position = 0.0;
    e2.set_aspect(2.0);
    let buf2 = e2.vertex_buffer();

    assert!(!buf1.is_empty(), "the demo road emits geometry");
    assert_eq!(
        buf1, buf2,
        "road world-space geometry must be BYTE-IDENTICAL regardless of aspect — projection (where \
         aspect used to apply) no longer runs in Rust for the road pass"
    );
    assert_eq!(
        e2.aspect(),
        2.0,
        "Engine::aspect() must expose exactly the value set_aspect stored, for u_aspect"
    );
    // Guards against aspect ever being folded INTO camera_basis (it must stay a GLSL-only correction,
    // applied exactly once): camera_basis is exactly [pos.xyz, forward.xyz], 6 floats, never 7+.
    assert_eq!(
        e1.camera_basis().len(),
        6,
        "camera_basis is exactly [pos.xyz, forward.xyz] — no aspect folded in"
    );
}

#[test]
fn field_world_space_emit_is_aspect_invariant() {
    // project-in-shader (2026-07-18, extended to field): retired the field pass's Rust-side projection
    // too — `field_buffer()` now emits absolute WORLD-SPACE corners, so aspect can no longer reach it
    // there. This REPLACES the pre-rewrite invariant ("aspect halves field ndc_x") with its post-rewrite
    // twin: the field emit is aspect-INDEPENDENT (byte-identical whichever aspect is set).
    let build = || {
        let mut e = Engine::demo_with_fields(vec![FieldSpan {
            start: 0.0,
            end: Some(50.0),
            side: Side::Both,
            texture_id: 0,
            sprite: None,
            cell_span: [1, 1],
        }])
        .expect("a valid MOCK-track field span builds");
        e.core.position = 0.0;
        e
    };
    let buf1 = build().field_buffer();
    let mut e2 = build();
    e2.set_aspect(2.0);
    let buf2 = e2.field_buffer();

    assert!(!buf1.is_empty(), "the field span emits ground geometry");
    assert_eq!(
        buf1, buf2,
        "field world-space geometry must be BYTE-IDENTICAL regardless of aspect — projection (where \
         aspect used to apply) no longer runs in Rust for the field pass"
    );
}

#[test]
fn set_aspect_keeps_the_prior_value_on_a_degenerate_ratio() {
    // The fail-soft guard (finite & > 0): a 0-height frame (∞), a NaN, or a ≤0 ratio must NOT poison the
    // projection — the engine keeps the last good aspect. project-in-shader: every pass's Rust-side emit
    // is now aspect-INDEPENDENT (world-space), so `Engine::aspect()` — the one channel that still carries
    // the value, for each vertex shader's `u_aspect` — is what this now has to observe through.
    let mut e = Engine::demo();
    e.set_aspect(2.0);
    for bad in [f32::NAN, f32::INFINITY, 0.0, -1.5] {
        e.set_aspect(bad);
        assert_eq!(
            e.aspect(),
            2.0,
            "set_aspect({bad}) must be ignored ⇒ aspect() stays at the last good value (2.0)"
        );
    }
}
