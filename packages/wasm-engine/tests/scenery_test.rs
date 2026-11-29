//! Cargo-tests the textured-billboard emit (roadside-objects) behind the pure `scenery_buffer()` seam,
//! so the riskiest projection/UV math is verified here, not in GL (Core Principle 1). The GL render-state
//! (blend + the `depthMask(true)` restore) is the bun GL-spy's job; the by-construction behind-crest
//! occlusion proof is `behind_crest_billboard_base_is_occluded_and_top_peeks`.

use wasm_engine::EngineTestExt;
use wasm_engine::camera::Camera;
use wasm_engine::consts::{
    CAMERA_HEIGHT, CULL_MAX_CZ, CULL_PAST_MARGIN_M, NEAR_PLANE, OVERHEAD_CLEARANCE_M,
};
use wasm_engine::vec::Vec3;
use wasm_engine::{
    AtlasGrid, Driver, Engine, KEYFRAMES_MAX, Keyframe, Oscillation, Preset, PropertyAnimation,
    SCENERY_FLOATS_PER_VERTEX, SceneryAnimation, SceneryConfig, SceneryError, SceneryObject,
    SceneryOscillation, Sprite, Waveform, chain_boundaries, eval_chain, eval_oscillation,
    grid_cell_uv, s_reach, validate_scenery,
};

/// A v1 two-state spring as the `n = 1` keyframe chain (`from` + one keyframe `{at, to}`), with `boundaries`
/// precomputed exactly as `set_scenery` would — so a test can `eval_chain(&spring, drv)` DIRECTLY (matching
/// the engine's filled boundaries) AND feed the same spec through the engine. The emit-test workhorse.
fn two_state(from: f32, to: f32, at: f32, preset: Preset, rd: f32, rdur: f32) -> PropertyAnimation {
    let mut kf = [Keyframe {
        at: 0.0,
        value: 0.0,
    }; KEYFRAMES_MAX];
    kf[0] = Keyframe { at, value: to };
    let mut a = PropertyAnimation {
        driver: Driver::Distance,
        from,
        keyframes: kf,
        n: 1,
        preset,
        response_distance: rd,
        response_duration: rdur,
        boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
    };
    a.boundaries = chain_boundaries(&a);
    a
}

/// The `two_state` twin for the TIME driver (boundaries are driver-independent for `n = 1`, so reusing
/// `two_state`'s carry is correct — `boundaries[0] = (from, 0)` either way).
fn two_state_time(
    from: f32,
    to: f32,
    at: f32,
    preset: Preset,
    rd: f32,
    rdur: f32,
) -> PropertyAnimation {
    PropertyAnimation {
        driver: Driver::Time,
        ..two_state(from, to, at, preset, rd, rdur)
    }
}

/// A distance chain from `from` + a list of `(at, value)` keyframes (multi-keyframe builder for the O8 /
/// momentum tests). Boundaries filled; on a deliberately-malformed chain the boundaries are never read
/// (validation rejects first).
fn chain_dist(from: f32, keyframes: &[(f32, f32)]) -> PropertyAnimation {
    let mut kf = [Keyframe {
        at: 0.0,
        value: 0.0,
    }; KEYFRAMES_MAX];
    for (slot, &(at, value)) in kf.iter_mut().zip(keyframes) {
        *slot = Keyframe { at, value };
    }
    let mut a = PropertyAnimation {
        driver: Driver::Distance,
        from,
        keyframes: kf,
        n: keyframes.len() as u8,
        preset: Preset::Gentle,
        response_distance: 15.0,
        response_duration: 1.0,
        boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
    };
    a.boundaries = chain_boundaries(&a);
    a
}

/// `valid_pa` with a non-finite keyframe VALUE / `at` (the O8 numeric-domain rejects for the v1 `to` / `at`).
fn pa_kf_value(value: f32) -> PropertyAnimation {
    let mut a = valid_pa();
    a.keyframes[0].value = value;
    a
}
fn pa_kf_at(at: f32) -> PropertyAnimation {
    let mut a = valid_pa();
    a.keyframes[0].at = at;
    a
}

// Scenery's 5-float stride: [ndc_x, ndc_y, scale, uScaled, vScaled].
const STRIDE: usize = SCENERY_FLOATS_PER_VERTEX;

// The mock atlas the scenery fixtures share: a 2×2 / 64² sheet ⇒ 32-texel cells. ONE const so the
// emit-pin's expected-UV derives from the SAME grid the engine emitted from — no silent fixture↔pin
// drift if the dims ever change (the coupling `tests-2` closed).
const MOCK_ATLAS: AtlasGrid = AtlasGrid {
    cols: 2,
    rows: 2,
    px_width: 64,
    px_height: 64,
};

// One sprite at the NON-corner cell #1 (col 1, row 0), so the emit-pin below exercises a real grid cell's
// UV rect — NOT a degenerate full-sheet (0,1).
fn one_object_scenery(s: f32, lateral: f32, scale: f32) -> SceneryConfig {
    SceneryConfig {
        atlas: MOCK_ATLAS,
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
            scale,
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
fn billboard_emit_is_pinned_to_the_projection_of_its_scaled_corners() {
    // Verifies the emit pins each vertex to an INDEPENDENT projection of the card's scaled world corners.
    // One card at s=30 on the MOCK's flat early straight (seg 0: Straight, slope 0, s∈[0,50]) ⇒ the
    // centreline there is (0, 0, 30) with road-right (1, 0, 0). scale=2 DOUBLES the world size, so the
    // card spans half_w = 6·2/2 = 6 m each side of centre and height = 9·2 = 18 m — KNOWN world corners.
    let mut engine = Engine::demo_with_scenery(one_object_scenery(30.0, 0.0, 2.0))
        .expect("a valid MOCK-track scenery config must build");
    engine.core.position = 0.0;

    let buf = engine.scenery_buffer();
    assert_eq!(
        buf.len(),
        4 * STRIDE,
        "one quad = 4 unique corners × stride 5 (quad-index-buffer Phase 5: push_quad4!)"
    );
    for v in buf.chunks(STRIDE) {
        assert!(
            v[2].is_finite(),
            "cornerZ (index 2, world-space now) must be finite, got {}",
            v[2]
        );
    }

    // ── PIN the WORLD-SPACE corner directly — project-in-shader (2026-07-18) retired the Rust-side
    // projection, so `scenery_buffer()` now emits [cornerX, cornerY, cornerZ, u, v] RAW: no re-projection
    // needed to check the scale=2 sizing / screen position anymore, a direct world-corner comparison
    // proves it. (The shader's own projection is a line-for-line mirror of Camera::project, camera.rs —
    // proven by that mirror + the browser visual gate, not by this cargo test.) A dropped `obj.scale`, a
    // halved height, or a wrong axis all move these. ──────────────────────────────────────────────────
    let corner = |x: f32, y: f32| Vec3 { x, y, z: 30.0 };
    let emitted = |i: usize| Vec3 {
        x: buf[i * STRIDE],
        y: buf[i * STRIDE + 1],
        z: buf[i * STRIDE + 2],
    };
    let matches = |a: Vec3, w: Vec3| {
        (a.x - w.x).abs() < 1e-5 && (a.y - w.y).abs() < 1e-5 && (a.z - w.z).abs() < 1e-5
    };
    // quad-index-buffer Phase 5: 4 unique corners (push_quad4!) ⇒ verts 0, 1, 2, 3 are BL, BR, TR, TL.
    // base_y 0, top_y 18.
    assert!(
        matches(emitted(0), corner(-6.0, 0.0)),
        "BL must equal the scaled world corner"
    );
    assert!(
        matches(emitted(1), corner(6.0, 0.0)),
        "BR must equal the scaled world corner"
    );
    assert!(
        matches(emitted(2), corner(6.0, 18.0)),
        "TR must equal the scaled world corner"
    );
    assert!(
        matches(emitted(3), corner(-6.0, 18.0)),
        "TL must equal the scaled world corner"
    );

    // ── PIN the UV to the grid cell — RAW now (no ÷scale needed: u/v are unscaled, the shader multiplies
    // by its own computed scale), checked against the REAL cell rect (cell #1, a non-(0,1) inset). v = 0
    // is the atlas TOP (unflipped, §4): BL/BR carry v1 (bottom), TR/TL carry v0 (top). ─────────────────
    let [u0, v0, u1, v1] = grid_cell_uv(1, [1, 1], &MOCK_ATLAS);
    let uv = |i: usize| (buf[i * STRIDE + 3], buf[i * STRIDE + 4]);
    let approx = |a: f32, b: f32| (a - b).abs() < 1e-4;
    let check = |i: usize, eu: f32, ev: f32, name: &str| {
        let (u, v) = uv(i);
        assert!(
            approx(u, eu) && approx(v, ev),
            "{name} UV = ({u}, {v}), expected ({eu}, {ev})"
        );
    };
    check(0, u0, v1, "BL");
    check(1, u1, v1, "BR");
    check(2, u1, v0, "TR");
    check(3, u0, v0, "TL");
}

#[test]
fn billboard_is_culled_when_behind_the_player() {
    // Drive the player past the card; its `s` now falls before the window's near edge.
    let mut engine = Engine::demo_with_scenery(one_object_scenery(30.0, 0.0, 1.0))
        .expect("a valid MOCK-track scenery config must build");
    engine.core.position = 100.0; // window ≈ (100.25, 260.25); the card at 30 m is behind it
    assert!(
        engine.scenery_buffer().is_empty(),
        "a card behind the player's window must emit nothing (all-or-nothing cull)"
    );
}

/// Independent cz check for a STATIC object at `(object_s, lateral)` from the given player position —
/// the SAME `cz = (base − eye)·forward` formula `emit_scenery_into`'s sort key uses (contract guar. 6),
/// computed here directly against `Camera`/`TrackPoint`, not through the code under test.
fn static_object_cz(object_s: f32, lateral: f32, player_position: f32) -> f32 {
    let engine = Engine::demo();
    let cam = Camera::at(&engine.sample(player_position), 0.0, CAMERA_HEIGHT);
    let lp = engine.sample(object_s);
    let base = Vec3 {
        x: lp.center.x + lp.right_x() * lateral,
        y: lp.center.y,
        z: lp.center.z + lp.right_z() * lateral,
    };
    base.sub(cam.pos).dot(cam.forward)
}

#[test]
fn billboard_is_culled_when_beyond_the_far_bound() {
    // A STATIC (no animation) object, anchor s=100 — comfortably inside the s-window at player s=20
    // (window ≈ (20.25, 180.25), no margin needed for admission). But s=100 sits just past the MOCK's
    // seg1 bend (Arc, curvature 0.05, s∈[50,80], turns ≈85.9°): the bend rotates the card's own
    // right(s) frame away from the camera's forward/right axes, so a LARGE lateral offset — normally
    // ⊥ to forward, contributing nothing to cz — instead projects partly along it, pushing cz past
    // CULL_MAX_CZ though the anchor's `s` never left the window.
    let (object_s, lateral, position) = (100.0, -130.0, 20.0);
    let cz = static_object_cz(object_s, lateral, position);
    assert!(
        cz > CULL_MAX_CZ,
        "test setup must actually push the card past the far bound (cz={cz}, bound={CULL_MAX_CZ})"
    );

    let mut engine = Engine::demo_with_scenery(one_object_scenery(object_s, lateral, 1.0))
        .expect("a valid MOCK-track scenery config must build");
    engine.core.position = position;
    assert!(
        engine.scenery_buffer().is_empty(),
        "a card whose camera-relative depth ({cz}) exceeds CULL_MAX_CZ ({CULL_MAX_CZ}) must be culled, \
         even with its s-anchor inside the window"
    );
}

#[test]
fn billboard_within_the_far_bound_still_renders() {
    // Control for the test above: same shape, a smaller lateral (-100) keeps cz < CULL_MAX_CZ — must
    // still emit, proving the new filter doesn't over-cull ordinary in-range content.
    let (object_s, lateral, position) = (100.0, -100.0, 20.0);
    let cz = static_object_cz(object_s, lateral, position);
    assert!(
        cz < CULL_MAX_CZ,
        "test setup must stay within the far bound (cz={cz}, bound={CULL_MAX_CZ})"
    );

    let mut engine = Engine::demo_with_scenery(one_object_scenery(object_s, lateral, 1.0))
        .expect("a valid MOCK-track scenery config must build");
    engine.core.position = position;
    assert_eq!(
        engine.scenery_buffer().len(),
        4 * STRIDE,
        "a card within CULL_MAX_CZ must still render one full quad"
    );
}

// ── near / "past" cull (object-far-cull.md amendment, 2026-07-10) ──────────────────────────────────────

#[test]
fn billboard_is_culled_when_rendered_s_falls_more_than_the_buffer_behind_the_player() {
    // The near-cull's own trap (object-far-cull.md Phase 1 plan): a STATIC object anchored behind the
    // player is already eaten by the s-window pre-filter (`billboard_is_culled_when_behind_the_player`)
    // — a static fixture would pass whether or not this near-cull exists, verifying nothing. This fixture
    // is therefore s-ANIMATED: the authored anchor (70) sits BEHIND the window at player=80 (w_lo≈80.25)
    // and is admitted ONLY because the `s` spring's reach widens the pre-filter margin — exactly the
    // "extra objects this admits get culled in the build below" case the pre-filter comment anticipates.
    let object_s = 70.0; // authored anchor — behind the window at margin=0
    let position = 80.0;
    let lateral = 45.0; // reproduces the grounded bend geometry (Amendment §"The geometry, grounded")
    let s_spring = two_state(70.0, 50.0, -200.0, Preset::Gentle, 20.0, 1.0); // settles well before d=10
    let rendered_s = eval_chain(&s_spring, position - object_s);
    assert!(
        (rendered_s - 50.0).abs() < 1.0,
        "test setup must let the spring settle near its target (rendered_s={rendered_s})"
    );

    // (A) — the rendered position has fallen more than CULL_PAST_MARGIN_M behind the player.
    assert!(
        rendered_s < position - CULL_PAST_MARGIN_M,
        "test setup must push the rendered s past the buffer (rendered_s={rendered_s}, bound={})",
        position - CULL_PAST_MARGIN_M
    );
    // (B) — the AUTHORED anchor still clears the widened s-window pre-filter (margin from the SAME spring).
    let margin = s_reach(&s_spring, object_s);
    let w_lo = position + NEAR_PLANE;
    assert!(
        object_s > w_lo - margin,
        "test setup must keep the anchor admitted by the widened pre-filter (anchor={object_s}, \
         w_lo-margin={}, margin={margin})",
        w_lo - margin
    );
    // (C) — the rendered position still projects in front of the camera today (visible, on-screen).
    let cz = static_object_cz(rendered_s, lateral, position);
    assert!(
        cz > 0.0 && cz <= CULL_MAX_CZ,
        "test setup must keep the card visible today (cz={cz})"
    );

    let mut sa = one_object_scenery(object_s, lateral, 1.0);
    sa.objects[0].animate = Some(SceneryAnimation {
        s: Some(s_spring),
        ..Default::default()
    });
    let mut engine = Engine::demo_with_scenery(sa).expect("a valid s-animated scenery must build");
    engine.core.position = position;
    assert!(
        engine.scenery_buffer().is_empty(),
        "a card whose RENDERED s ({rendered_s}) has fallen more than CULL_PAST_MARGIN_M behind the \
         player ({position}) must be culled even though it still projects in front of the camera \
         (cz={cz}) — the near-cull's whole point"
    );
}

#[test]
fn billboard_animated_ahead_of_the_player_is_unaffected_by_the_near_cull() {
    // Control 1 for the discriminating test above: same s-animated shape, rendered position stays AHEAD
    // of the player ⇒ the near-cull must not touch it — a regression check on the `.map` → `.filter_map`
    // refactor itself (independent of the existing byte-identical `s`-animation suite).
    let object_s = 70.0;
    let position = 80.0;
    let lateral = 45.0;
    let s_spring = two_state(70.0, 95.0, -200.0, Preset::Gentle, 20.0, 1.0); // settles ahead of the player
    let rendered_s = eval_chain(&s_spring, position - object_s);
    assert!(
        rendered_s > position,
        "test setup must keep the rendered s AHEAD of the player (rendered_s={rendered_s})"
    );
    let cz = static_object_cz(rendered_s, lateral, position);
    assert!(
        cz > 0.0 && cz <= CULL_MAX_CZ,
        "test setup must keep the card visible today (cz={cz})"
    );

    let mut sa = one_object_scenery(object_s, lateral, 1.0);
    sa.objects[0].animate = Some(SceneryAnimation {
        s: Some(s_spring),
        ..Default::default()
    });
    let mut engine = Engine::demo_with_scenery(sa).expect("a valid s-animated scenery must build");
    engine.core.position = position;
    assert_eq!(
        engine.scenery_buffer().len(),
        4 * STRIDE,
        "an animated card still ahead of the player must render, unaffected by the near-cull"
    );
}

#[test]
fn billboard_within_the_past_buffer_still_renders() {
    // Control 2 — the check that discriminates "buffered" from the ungraced `rendered_s < position` rule:
    // an object whose RENDERED s lands only 5 m behind the player (inside CULL_PAST_MARGIN_M's 10 m grace
    // distance) must still render. Anchor (95) sits ahead of the window with margin=0 already (95 >
    // w_lo≈80.25) — admission needs no animation-margin help here; the animation instead swings the
    // RENDERED position backward past the player, landing 5 m behind — the "animated object whose s
    // changes during scrolling" case the near-cull exists for (Tiger's original amendment request).
    let object_s = 95.0;
    let position = 80.0;
    let lateral = 45.0;
    let s_spring = two_state(95.0, 75.0, -200.0, Preset::Gentle, 20.0, 1.0);
    let rendered_s = eval_chain(&s_spring, position - object_s);
    assert!(
        (rendered_s - 75.0).abs() < 1.0,
        "test setup must let the spring settle near its target (rendered_s={rendered_s})"
    );
    assert!(
        rendered_s < position && rendered_s > position - CULL_PAST_MARGIN_M,
        "test setup must land the rendered s WITHIN the buffer (rendered_s={rendered_s}, position={position})"
    );
    let cz = static_object_cz(rendered_s, lateral, position);
    assert!(
        cz > 0.0 && cz <= CULL_MAX_CZ,
        "test setup must keep the card visible today (cz={cz})"
    );

    let mut sa = one_object_scenery(object_s, lateral, 1.0);
    sa.objects[0].animate = Some(SceneryAnimation {
        s: Some(s_spring),
        ..Default::default()
    });
    let mut engine = Engine::demo_with_scenery(sa).expect("a valid s-animated scenery must build");
    engine.core.position = position;
    assert_eq!(
        engine.scenery_buffer().len(),
        4 * STRIDE,
        "a card within the CULL_PAST_MARGIN_M grace distance must still render one full quad"
    );
}

#[test]
fn scale_zero_object_pops_in_once_its_own_scale_spring_settles_away_from_zero() {
    // O5 (2026-08-05, Tiger's call): `obj.scale == 0` authors "starts hidden", and the gate must read
    // the RESOLVED per-frame scale (after resolve_prop), not the declared `obj.scale` field frozen at
    // authoring time — declared-field gating would keep a pop-in object hidden FOREVER, since
    // `resolve_prop`'s spring arm never reads `obj.scale` again once `animate.scale` exists
    // (`Some(spring) => eval_chain(..)`, `konst` is only its own never-hit fallback).
    //
    // Pre-trigger, PURE math (no engine/cull machinery involved): `eval_chain` at a very negative `du`
    // must return exactly `from` == 0 — the spring hasn't started, so "hidden" is the correct read
    // regardless of which field the render gate checks.
    let scale_spring = two_state(0.0, 8.0, -200.0, Preset::Gentle, 20.0, 1.0);
    let resolved_pre_trigger = eval_chain(&scale_spring, -1000.0);
    assert_eq!(resolved_pre_trigger, 0.0, "test setup: far pre-trigger must resolve exactly to `from`");

    // Post-trigger, ENGINE-level: object 10 m AHEAD of the player — inside the forward-looking window
    // with no `s`-animation needed to admit it (unlike the near-cull suite above, which needs an `s`
    // spring specifically because ITS object starts BEHIND the window) — so a render failure here can
    // only be the scale gate, nothing else.
    let object_s = 90.0;
    let position = 80.0;
    let resolved_after = eval_chain(&scale_spring, position - object_s);
    assert!(
        (resolved_after - 8.0).abs() < 0.1,
        "test setup must let the spring settle near its target (resolved_after={resolved_after})"
    );

    let mut sa = one_object_scenery(object_s, 0.0, 0.0); // obj.scale == 0 — starts hidden
    sa.objects[0].animate = Some(SceneryAnimation {
        scale: Some(scale_spring),
        ..Default::default()
    });
    let mut engine = Engine::demo_with_scenery(sa).expect("scale == 0 must validate (O5, hidden)");
    engine.core.position = position;
    assert_eq!(
        engine.scenery_buffer().len(),
        4 * STRIDE,
        "once its own scale spring has carried it away from 0 (resolved_after={resolved_after}), a \
         scale == 0 (declared) object must render — the pop-in the gate exists to allow"
    );
}

// ── near-CLIP cull (cz < NEAR_PLANE, distinct from the s-position "past" cull above) ────────────────

#[test]
fn a_card_whose_cz_falls_inside_near_plane_is_culled() {
    // A card can drift to within centimetres of the camera plane (a static object the player is almost
    // exactly on top of, or an s/shape animation that converges there) without ever falling BEHIND it —
    // the vertex shader's per-vertex safety net (`step(u_nearPlane, cz)`) alone isn't the gate here; this
    // pins the sort-pass foot-level filter, which drops the card BEFORE it ever reaches the shader. This
    // is the discriminating case: cz strictly between 0 and NEAR_PLANE.
    let position = 30.0;
    let object_s = 30.1; // 0.1 m ahead — well inside NEAR_PLANE (0.25 m), still strictly in front (cz > 0)
    let cz = static_object_cz(object_s, 0.0, position);
    assert!(
        cz > 0.0 && cz < NEAR_PLANE,
        "test setup must land cz strictly between 0 and NEAR_PLANE (cz={cz})"
    );

    let mut engine = Engine::demo_with_scenery(one_object_scenery(object_s, 0.0, 1.0))
        .expect("a valid MOCK-track scenery config must build");
    engine.core.position = position;
    assert!(
        engine.scenery_buffer().is_empty(),
        "a card whose cz ({cz}) falls inside the near-clip margin must be culled, not emitted for the \
         shader to blow up its scale"
    );
}

#[test]
fn a_card_just_beyond_near_plane_still_renders() {
    // Control for the test above: cz just OUTSIDE the near-clip margin must render normally — the guard
    // must not eat ordinary close-but-safe geometry.
    let position = 30.0;
    let object_s = 30.4; // 0.4 m ahead — just past NEAR_PLANE (0.25 m)
    let cz = static_object_cz(object_s, 0.0, position);
    assert!(
        cz >= NEAR_PLANE,
        "test setup must land cz at/beyond NEAR_PLANE (cz={cz})"
    );

    let mut engine = Engine::demo_with_scenery(one_object_scenery(object_s, 0.0, 1.0))
        .expect("a valid MOCK-track scenery config must build");
    engine.core.position = position;
    assert_eq!(
        engine.scenery_buffer().len(),
        4 * STRIDE,
        "a card just beyond the near-clip margin must still render one full quad"
    );
}

/// Independent MIN over a zero-rotation card's 4 corners' cz, at `(object_s, lateral, scale)` viewed from
/// `player_position` — the `[bl, br, tl, tr].iter().any(cz < NEAR_PLANE)` guard's own twin, computed
/// directly against `Camera`/`TrackPoint` (not through the code under test). `world_w = 6.0` matches
/// `one_object_scenery`'s fixed sprite width; height/rotation don't enter (forward.y = 0, rotation = 0
/// here ⇒ right_w = N(object_s) exactly).
fn static_object_min_corner_cz(object_s: f32, lateral: f32, scale: f32, player_position: f32) -> f32 {
    let engine = Engine::demo();
    let cam = Camera::at(&engine.sample(player_position), 0.0, CAMERA_HEIGHT);
    let lp = engine.sample(object_s);
    let half_w = 6.0 * scale * 0.5;
    let foot = Vec3 {
        x: lp.center.x + lp.right_x() * lateral,
        y: lp.center.y,
        z: lp.center.z + lp.right_z() * lateral,
    };
    let right = Vec3 {
        x: lp.right_x(),
        y: 0.0,
        z: lp.right_z(),
    };
    let cz_at = |lx: f32| {
        let corner = Vec3 {
            x: foot.x + lx * right.x,
            y: foot.y,
            z: foot.z + lx * right.z,
        };
        corner.sub(cam.pos).dot(cam.forward)
    };
    cz_at(-half_w).min(cz_at(half_w))
}

#[test]
fn a_card_whose_foot_clears_near_plane_but_a_corner_dips_inside_it_is_culled() {
    // The residual gap a FOOT-only near-clip check leaves open: the sort-pass filter (`entry.0 >=
    // NEAR_PLANE`, tested above) reads only the FOOT's cz. On a bend the card's own right(s) is NOT ⊥
    // cam.forward, so cz_corner = foot_cz + lx·dot(right, forward) can drift far from the foot's — a WIDE
    // card (large `scale`) can have its foot comfortably past NEAR_PLANE while its nearest corner dips
    // inside it. Unculled, that corner's `scale = CAMERA_DEPTH / cz` blows up in the vertex shader and
    // stretches the quad into the reported screen-spanning wedge. Seg1's Arc bend (curvature 0.05,
    // s∈[50,80]) + a scale=21.3 card at s=65 reproduces exactly this (found via direct probe: foot_cz≈43.6,
    // near-corner cz≈0.07).
    let (object_s, lateral, scale, position) = (65.0, 0.0, 21.3, 20.0);
    let foot_cz = static_object_cz(object_s, lateral, position);
    let min_corner_cz = static_object_min_corner_cz(object_s, lateral, scale, position);
    assert!(
        foot_cz >= NEAR_PLANE,
        "test setup must keep the FOOT past NEAR_PLANE (foot_cz={foot_cz}) — else this degenerates into \
         the foot-cull case already covered above"
    );
    assert!(
        min_corner_cz > 0.0 && min_corner_cz < NEAR_PLANE,
        "test setup must land the nearest CORNER strictly inside NEAR_PLANE (min_corner_cz={min_corner_cz})"
    );

    let mut engine = Engine::demo_with_scenery(one_object_scenery(object_s, lateral, scale))
        .expect("a valid MOCK-track scenery config must build");
    engine.core.position = position;
    assert!(
        engine.scenery_buffer().is_empty(),
        "a card whose nearest corner ({min_corner_cz}) dips inside NEAR_PLANE must be culled, even though \
         its foot ({foot_cz}) clears it — a foot-only check misses this on a bend"
    );
}

#[test]
fn cards_emit_back_to_front_by_view_depth() {
    // Verifies cards emit back-to-front so the alpha blend (depthMask off) composites near-over-far
    // correctly (contract guar. 6). Two identical cards differing only in s (20 near, 40 far), both inside
    // the window from position 0: the FARTHER card (s=40, larger cz ⇒ SMALLER perspective scale) emits FIRST.
    let scenery = SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![Sprite {
            sprite: 0,
            world_size: [6.0, 9.0],
            cell_span: [1, 1],
        }],
        objects: vec![
            SceneryObject {
                s: 20.0,
                lateral: 0.0,
                sprite: 0,
                elevation_m: 0.0,
                scale: 1.0,
                rotation_deg: 0.0,
                pitch_deg: 0.0,
                roll_deg: 0.0,
                rotation_origin: [0.5, 0.0],
                animate: None,
                oscillate: None,
                shape: None,
            },
            SceneryObject {
                s: 40.0,
                lateral: 0.0,
                sprite: 0,
                elevation_m: 0.0,
                scale: 1.0,
                rotation_deg: 0.0,
                pitch_deg: 0.0,
                roll_deg: 0.0,
                rotation_origin: [0.5, 0.0],
                animate: None,
                oscillate: None,
                shape: None,
            },
        ],
        assets: vec![],
        placed: vec![],
    };
    let mut engine = Engine::demo_with_scenery(scenery).expect("a valid config must build");
    engine.core.position = 0.0;

    let buf = engine.scenery_buffer();
    assert_eq!(buf.len(), 8 * STRIDE, "two visible cards = 8 unique corners");
    // project-in-shader: the buffer is world-space now — cornerZ (index 2) directly stands in for depth
    // on this heading-0 straight (world Z ≈ arc-length s), so the farther card has the LARGER cornerZ
    // (the inverse of the old smaller-scale check, since scale ∝ 1/cz is no longer stored here).
    let first_card_z = buf[2]; // cornerZ of the first-emitted card's first vertex
    let second_card_z = buf[4 * STRIDE + 2]; // cornerZ of the second-emitted card's first vertex
    assert!(
        first_card_z > second_card_z,
        "the FARTHER card (larger world Z {first_card_z}) must be emitted before the nearer ({second_card_z}) — back-to-front",
    );
}

/// Verifies, by construction, that a road-centred billboard behind a crest is hidden by the ROAD'S OWN
/// depth — no field needed — its base occluded while its top peeks. Proven at the geometry level (the
/// elevation_test idiom: analytic crest + `Camera::project`), since the emit's projection is already
/// verified above (the pin test) and a lateral-0 base projects exactly like the centreline.
///
/// Occlusion needs screen OVERLAP **and** depth ORDER, not order alone (the painter's-order discipline,
/// `feedback_verify_review_finding_before_fixing`). On the centreline `ndc_x ≡ 0` (cx = ray·right = 0),
/// so overlap reduces to a shared `ndc_y`; a nearer fragment there (larger `scale` ⇒ smaller `depthNdc`)
/// wins the LEQUAL test.
#[test]
fn behind_crest_billboard_base_is_occluded_and_top_peeks() {
    // A controlled crest, analytic (constant-slope straights, heading 0 ⇒ road runs along +Z with
    // center.y = slope·s): rise +0.2 over 20 m to a crest at s=20 (peak y=4), then fall −0.2. A
    // road-centred billboard (lateral 0, height 9) sits BEYOND it at s=30.
    let road_y = |s: f32| {
        if s <= 20.0 {
            0.2 * s
        } else {
            4.0 - 0.2 * (s - 20.0)
        }
    };
    let center = |s: f32| Vec3 {
        x: 0.0,
        y: road_y(s),
        z: s,
    };

    // Camera on the centreline at s=0 — the eye rides the road (y = road_y(0) + CAMERA_HEIGHT), looks +Z.
    let cam = Camera {
        pos: Vec3 {
            x: 0.0,
            y: road_y(0.0) + CAMERA_HEIGHT,
            z: 0.0,
        },
        forward: Vec3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        },
        aspect: 1.0, // aspect-ratio-correction: 1.0 = no-op ⇒ this camera projects byte-identically
    };

    let obj_s = 30.0_f32;
    let (base_ndc_x, base_ndc_y, base_scale) = cam
        .project(center(obj_s))
        .expect("the base is in front of the camera");
    assert!(
        base_ndc_x.abs() < 1e-6,
        "a lateral-0 base is on screen column 0"
    );
    let (_, top_ndc_y, _) = cam
        .project(Vec3 {
            x: 0.0,
            y: road_y(obj_s) + 9.0,
            z: obj_s,
        })
        .expect("the top is in front of the camera");

    // ── Base OCCLUDED: a NEARER road fragment shares the base's screen column. The rising road's ndc_y
    // sweeps monotonically UP through the base's ndc_y, so some sample at s < obj_s matches it. ────────
    let mut occluder: Option<(f32, f32)> = None;
    let mut s = 0.5_f32;
    while s < 20.0 {
        let (ndc_x, ndc_y, scale) = cam.project(center(s)).expect("rising road is in front");
        debug_assert!(ndc_x.abs() < 1e-6); // centreline ⇒ column 0, identical to the base
        if (ndc_y - base_ndc_y).abs() < 1e-3 && scale > base_scale {
            occluder = Some((s, scale));
            break;
        }
        s += 0.05;
    }
    let (occ_s, occ_scale) = occluder.expect(
        "a nearer rising-road fragment must cover the base's screen row (overlap AND depth order)",
    );
    assert!(
        occ_s < obj_s,
        "the occluder ({occ_s}) is nearer along the road than the base ({obj_s})"
    );
    assert!(
        occ_scale > base_scale,
        "occluder scale {occ_scale} > base {base_scale}: larger scale ⇒ smaller depthNdc ⇒ wins LEQUAL"
    );

    // ── Top PEEKS: it projects ABOVE the entire road silhouette, so no nearer road covers it. ──────────
    let mut horizon = f32::NEG_INFINITY;
    let mut s = 0.5_f32;
    while s <= 60.0 {
        let (_, ndc_y, _) = cam.project(center(s)).expect("road is in front");
        horizon = horizon.max(ndc_y);
        s += 0.5;
    }
    assert!(
        top_ndc_y > horizon,
        "the top (ndc_y {top_ndc_y}) must clear the road silhouette (horizon {horizon}) ⇒ it draws onto sky"
    );
    assert!(
        base_ndc_y < horizon,
        "sanity: the base ({base_ndc_y}) sits BELOW the crest silhouette ({horizon}) — else no crest to hide behind"
    );
}

// ── rotation: yaw about world-up (engine-scenery-objects.v1.1 guar. 10) ─────────────────────────────

#[test]
fn rotation_zero_emit_is_byte_identical_to_the_pre_rotation_formula() {
    // guar. 6.1/10: rotationDeg=0 ⇒ h(0)=right, and the rotated emit collapses to the pre-rotation corner
    // formula center + right·(lateral ± half_w) — BYTE-for-byte. Pinned by recomputing every vertex from
    // that OLD formula and asserting exact equality — project-in-shader (2026-07-18): WORLD-SPACE now, so
    // no re-projection is needed to check it. A future regrouping of the rotation math to `base + h·off`
    // rounds differently and would redden THIS test — the guard on the byte-identical baseline. A
    // non-zero lateral (4) exercises the base offset, scale 2 the sizing, cell 1 a non-(0,1) UV.
    let mut engine = Engine::demo_with_scenery(one_object_scenery(30.0, 4.0, 2.0))
        .expect("a valid MOCK-track scenery config must build");
    engine.core.position = 0.0;
    let buf = engine.scenery_buffer();

    let lp = engine.sample(30.0);
    let half_w = 6.0 * 2.0 * 0.5; // world_size[0] · scale · 0.5
    let height = 9.0 * 2.0; // world_size[1] · scale
    let base_y = lp.center.y; // elevation 0
    let top_y = base_y + height;
    // The pre-rotation oracle: corner = center + right·lat, lat ∈ {lateral − half_w, lateral + half_w}.
    let old_corner = |lat: f32, y: f32| Vec3 {
        x: lp.center.x + lp.right_x() * lat,
        y,
        z: lp.center.z + lp.right_z() * lat,
    };
    let lat_l = 4.0 - half_w;
    let lat_r = 4.0 + half_w;
    let [u0, v0, u1, v1] = grid_cell_uv(1, [1, 1], &MOCK_ATLAS);
    let vert = |w: Vec3, u: f32, v: f32| [w.x, w.y, w.z, u, v];
    // quad-index-buffer Phase 5: push_quad4! emits 4 unique corners (BL, BR, TR, TL), no duplication.
    let bl = vert(old_corner(lat_l, base_y), u0, v1);
    let br = vert(old_corner(lat_r, base_y), u1, v1);
    let tr = vert(old_corner(lat_r, top_y), u1, v0);
    let tl = vert(old_corner(lat_l, top_y), u0, v0);
    let expected: Vec<f32> = [bl, br, tr, tl].into_iter().flatten().collect();
    assert_eq!(
        buf, expected,
        "rotationDeg=0 must reproduce the pre-rotation emit byte-for-byte"
    );
}

#[test]
fn rotation_90_aligns_the_card_axis_with_the_tangent() {
    // At α=90° the horizontal axis h = right·cos 90 + tangent·sin 90 ≈ tangent, so a yawed card runs ALONG
    // the road (a fence), its face now along N(s). Tested on the MOCK's κ=−0.02 bend (seg 6) where the
    // tangent is non-axis-aligned, so "axis ∥ tangent" is DISTINGUISHABLE from the un-rotated "axis ∥ right".
    let scenery = SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![Sprite {
            sprite: 0,
            world_size: [6.0, 8.0],
            cell_span: [1, 1],
        }],
        objects: vec![SceneryObject {
            s: 380.0,
            lateral: 0.0,
            sprite: 0,
            elevation_m: 0.0,
            scale: 1.0,
            rotation_deg: 90.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
            rotation_origin: [0.5, 0.0],
            animate: None,
            oscillate: None,
            shape: None,
        }],
        assets: vec![],
        placed: vec![],
    };
    let mut engine = Engine::demo_with_scenery(scenery).expect("a valid config must build");
    engine.core.position = 249.0; // s=380 is visible + in front here (the cz-sort test's bend geometry)

    let lp = engine.sample(380.0);
    let (right_x, right_z) = (lp.right_x(), lp.right_z());
    let (tan_x, tan_z) = (lp.tangent_x(), lp.tangent_z());
    // The bend must actually bend, else right ≈ ±X and the test couldn't tell h=tangent from h=right.
    assert!(
        tan_x.abs() > 0.1 && tan_z.abs() > 0.1,
        "seg-6 tangent must be non-axis-aligned (x={tan_x}, z={tan_z}) for this test to discriminate"
    );

    let buf = engine.scenery_buffer();
    assert_eq!(buf.len(), 4 * STRIDE, "one visible card ⇒ 4 unique corners");
    let half_w = 3.0; // 6 · 1 · 0.5
    let base_y = lp.center.y;
    // project-in-shader: the buffer is WORLD-SPACE now — compare corners directly, no re-projection.
    let emitted = |i: usize| Vec3 {
        x: buf[i * STRIDE],
        y: buf[i * STRIDE + 1],
        z: buf[i * STRIDE + 2],
    };
    let near = |a: Vec3, w: Vec3| {
        (a.x - w.x).abs() < 1e-5 && (a.y - w.y).abs() < 1e-5 && (a.z - w.z).abs() < 1e-5
    };
    // ALONG the tangent (h at 90°): base = center (lateral 0); base corners at center ± tangent·half_w.
    // BL = vert 0 (off −half_w), BR = vert 1 (off +half_w).
    let along_tangent = |sign: f32| Vec3 {
        x: lp.center.x + sign * tan_x * half_w,
        y: base_y,
        z: lp.center.z + sign * tan_z * half_w,
    };
    assert!(
        near(emitted(0), along_tangent(-1.0)),
        "BL must sit on the tangent axis (−half_w) — the yawed (fence) orientation"
    );
    assert!(
        near(emitted(1), along_tangent(1.0)),
        "BR must sit on the tangent axis (+half_w)"
    );
    // And NOT on the road normal (the un-rotated axis) — proves the yaw actually moved the corners.
    let along_normal = Vec3 {
        x: lp.center.x + right_x * half_w,
        y: base_y,
        z: lp.center.z + right_z * half_w,
    };
    assert!(
        !near(emitted(1), along_normal),
        "a 90°-yawed card's corner must NOT sit on the road-normal axis (that is the un-rotated card)"
    );
}

#[test]
fn a_yawed_card_keeps_the_base_keyed_back_to_front_order() {
    // OQ3: the cz sort keys on each card's BASE foot-point (base.sub(eye).dot(forward)) — it never reads
    // rotationDeg — so a yaw cannot reorder the cards: the farther-base card still emits first. Two WIDE
    // cards at α=90° (swung along the tangent, the worst case for the base-vs-corner depth residual) on the
    // MOCK's divergent bend pair (player 249: s=380's base is FARTHER than s=408's — the cz-sort test's
    // geometry). Distinct sprite cells tell which card emitted first. The residual a yawed wide card leaves
    // — a corner extending past its base in depth — is the small-window blend approximation guar. 6 accepts
    // (depthMask off ⇒ order matters only where flat billboards overlap on screen, rare).
    let scenery = SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![
            Sprite {
                sprite: 0,
                world_size: [10.0, 8.0],
                cell_span: [1, 1],
            }, // far-base card → cell 0
            Sprite {
                sprite: 1,
                world_size: [10.0, 8.0],
                cell_span: [1, 1],
            }, // near-base card → cell 1
        ],
        objects: vec![
            SceneryObject {
                s: 380.0,
                lateral: 0.0,
                sprite: 0,
                elevation_m: 0.0,
                scale: 1.0,
                rotation_deg: 90.0,
                pitch_deg: 0.0,
                roll_deg: 0.0,
                rotation_origin: [0.5, 0.0],
                animate: None,
                oscillate: None,
                shape: None,
            },
            SceneryObject {
                s: 408.0,
                lateral: 0.0,
                sprite: 1,
                elevation_m: 0.0,
                scale: 1.0,
                rotation_deg: 90.0,
                pitch_deg: 0.0,
                roll_deg: 0.0,
                rotation_origin: [0.5, 0.0],
                animate: None,
                oscillate: None,
                shape: None,
            },
        ],
        assets: vec![],
        placed: vec![],
    };
    let mut engine = Engine::demo_with_scenery(scenery).expect("a valid config must build");
    engine.core.position = 249.0;

    // Independent divergence precondition (the un-rotated cz-sort test's): the s=380 base is FARTHER.
    let cam = Camera::at(&engine.sample(engine.core.position), 0.0, CAMERA_HEIGHT);
    let cz = |s: f32| engine.sample(s).center.sub(cam.pos).dot(cam.forward);
    assert!(
        cz(380.0) > cz(408.0),
        "precondition: the s=380 base ({}) must be farther than s=408 ({})",
        cz(380.0),
        cz(408.0)
    );

    let buf = engine.scenery_buffer();
    assert_eq!(
        buf.len(),
        8 * STRIDE,
        "both yawed cards visible ⇒ 8 unique corners"
    );
    // The FIRST-emitted card must be the far-base one (cell 0). Identify by its UV cell: vert 0's u channel
    // is now RAW (project-in-shader — no ÷scale needed). cell 0's u0 (≈ 0.5/64) vs cell 1's (≈ 32.5/64) —
    // unambiguous.
    let first_u = buf[3]; // vert 0: raw u
    let [c0_u0, _, _, _] = grid_cell_uv(0, [1, 1], &MOCK_ATLAS);
    assert!(
        (first_u - c0_u0).abs() < 1e-3,
        "the farther-base card (cell 0, u0={c0_u0}) must emit FIRST even when yawed; got u={first_u}"
    );
}

#[test]
fn rotation_origin_default_is_byte_identical() {
    // guar. 10 baseline (scenery-rotation-origin, pin a): the DEFAULT origin [0.5,0] pivots about the foot
    // EXACTLY like v1.4 — even under a full 3-axis rotation. px = py = 0 ⇒ Δ = 0 (added LAST) ⇒ the emit is
    // the v1.4 foot-pivot formula corner = foot + lx·right_w + ly·up_w BYTE-for-byte. The oracle recomputes
    // right_w/up_w via the SAME rotate() closure — project-in-shader (2026-07-18): compared WORLD-SPACE
    // now, no re-projection; a regrouping of the pivot math still reddens THIS test. On the κ≠0 bend
    // (seg 6) so the frame map (right,tangent) is non-trivial.
    let scenery = SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![Sprite {
            sprite: 0,
            world_size: [6.0, 8.0],
            cell_span: [1, 1],
        }],
        objects: vec![SceneryObject {
            s: 380.0,
            lateral: 2.0,
            sprite: 0,
            elevation_m: 0.0,
            scale: 1.0,
            rotation_deg: 20.0,
            pitch_deg: 10.0,
            roll_deg: 30.0,
            rotation_origin: [0.5, 0.0],
            animate: None,
            oscillate: None,
            shape: None,
        }],
        assets: vec![],
        placed: vec![],
    };
    let mut engine = Engine::demo_with_scenery(scenery).expect("a valid config must build");
    engine.core.position = 249.0;
    let buf = engine.scenery_buffer();

    let lp = engine.sample(380.0);
    let half_w = 6.0 * 0.5; // world_size[0] · scale · 0.5
    let height = 8.0; // world_size[1] · scale
    let base_y = lp.center.y; // elevation 0
    let lateral = 2.0;
    // Replicate emit_scenery_into's rotation (v1.4, foot pivot — NO origin term): the byte-exact oracle.
    let (sy, cy) = 20.0f32.to_radians().sin_cos();
    let (sp, cp) = 10.0f32.to_radians().sin_cos();
    let (sr, cr) = 30.0f32.to_radians().sin_cos();
    let rotate = |vx: f32, vy: f32, vz: f32| {
        let (x1, y1, z1) = (cr * vx - sr * vy, sr * vx + cr * vy, vz);
        let (x2, y2, z2) = (x1, cp * y1 - sp * z1, sp * y1 + cp * z1);
        (cy * x2 - sy * z2, y2, sy * x2 + cy * z2)
    };
    let (ax, ay, az) = rotate(1.0, 0.0, 0.0);
    let (bx, by, bz) = rotate(0.0, 1.0, 0.0);
    let (rx, rz, tx, tz) = (lp.right_x(), lp.right_z(), lp.tangent_x(), lp.tangent_z());
    let right_w = Vec3 {
        x: ax * rx + az * tx,
        y: ay,
        z: ax * rz + az * tz,
    };
    let up_w = Vec3 {
        x: bx * rx + bz * tx,
        y: by,
        z: bx * rz + bz * tz,
    };
    let foot_x = lp.center.x + rx * lateral;
    let foot_z = lp.center.z + rz * lateral;
    let corner = |lx: f32, ly: f32| Vec3 {
        x: foot_x + lx * right_w.x + ly * up_w.x,
        y: base_y + lx * right_w.y + ly * up_w.y,
        z: foot_z + lx * right_w.z + ly * up_w.z,
    };
    let [u0, v0, u1, v1] = grid_cell_uv(0, [1, 1], &MOCK_ATLAS);
    let vert = |w: Vec3, u: f32, v: f32| [w.x, w.y, w.z, u, v];
    let bl = vert(corner(-half_w, 0.0), u0, v1);
    let br = vert(corner(half_w, 0.0), u1, v1);
    let tr = vert(corner(half_w, height), u1, v0);
    let tl = vert(corner(-half_w, height), u0, v0);
    // quad-index-buffer Phase 5: 4 unique corners (push_quad4!), no BL/TR duplication.
    let expected: Vec<f32> = [bl, br, tr, tl].into_iter().flatten().collect();
    assert_eq!(
        buf, expected,
        "default origin [0.5,0] must reproduce the v1.4 foot-pivot emit byte-for-byte, even fully rotated"
    );
}

#[test]
fn origin_with_zero_rotation_is_byte_identical() {
    // guar. 10 (scenery-rotation-origin, pin b): rotationOrigin CANCELS at zero rotation — right_w = N(s) and
    // up_w = up EXACTLY there, so Δ = px·(N−right_w) + py·(up−up_w) = 0 for ANY origin ⇒ an un-rotated card
    // ignores its pivot. Proven by emitting the SAME un-rotated card twice — default [0.5,0] vs an arbitrary
    // off-foot [0.2,0.7] — and asserting BYTE-identical buffers. On the κ≠0 bend (seg 6) so N(s)/up are
    // non-axis-aligned and the cancellation is a real bit-cancellation, not the trivial rx=1 straight.
    let make = |origin: [f32; 2]| SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![Sprite {
            sprite: 0,
            world_size: [6.0, 8.0],
            cell_span: [1, 1],
        }],
        objects: vec![SceneryObject {
            s: 380.0,
            lateral: 3.0,
            sprite: 0,
            elevation_m: 1.5,
            scale: 1.5,
            rotation_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
            rotation_origin: origin,
            animate: None,
            oscillate: None,
            shape: None,
        }],
        assets: vec![],
        placed: vec![],
    };
    let mut a = Engine::demo_with_scenery(make([0.5, 0.0])).expect("a valid config must build");
    a.core.position = 249.0;
    let mut b = Engine::demo_with_scenery(make([0.2, 0.7])).expect("a valid config must build");
    b.core.position = 249.0;
    let buf_default = a.scenery_buffer();
    let buf_offset = b.scenery_buffer();
    assert!(
        !buf_default.is_empty(),
        "the card must actually be visible for the cancellation to bite"
    );
    assert_eq!(
        buf_default, buf_offset,
        "an off-foot origin must be a NO-OP on an un-rotated card (Δ = 0 at zero rotation)"
    );
}

#[test]
fn roll_about_center_holds_the_geometric_center_fixed() {
    // scenery-rotation-origin, pin c: origin [0.5, 0.5] + a non-zero roll = a spinning WHEEL. Under pure roll
    // (about ê_z, the facing) the 4 corners rotate RIGIDLY about the card's geometric center, which stays
    // FIXED at the un-rolled center foot + 0.5·height·up. Verified three ways: (1) the emit matches the
    // pivot-formula oracle (projected, ε); (2) the 4 corners are EQUIDISTANT from the center; (3) the center
    // equals the un-rolled center. On the flat straight (seg 0) so the card faces cleanly down-road.
    let roll = 60.0f32;
    let scenery = SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![Sprite {
            sprite: 0,
            world_size: [6.0, 8.0],
            cell_span: [1, 1],
        }],
        objects: vec![SceneryObject {
            s: 30.0,
            lateral: 0.0,
            sprite: 0,
            elevation_m: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: roll,
            rotation_origin: [0.5, 0.5],
            animate: None,
            oscillate: None,
            shape: None,
        }],
        assets: vec![],
        placed: vec![],
    };
    let mut engine = Engine::demo_with_scenery(scenery).expect("a valid config must build");
    engine.core.position = 0.0;
    let buf = engine.scenery_buffer();
    assert_eq!(buf.len(), 4 * STRIDE, "one visible card ⇒ 4 unique corners");

    let lp = engine.sample(30.0);
    let half_w = 3.0; // 6 · 1 · 0.5
    let height = 8.0;
    let (rx, rz) = (lp.right_x(), lp.right_z());
    // Pure roll about ê_z (az = bz = 0), so the tangent drops out of the frame map: right' = (cr, sr, 0),
    // up' = (−sr, cr, 0) in (ê_x, ê_y, ê_z) ⇒ world right_w = (cr·rx, sr, cr·rz), up_w = (−sr·rx, cr, −sr·rz).
    let (sr, cr) = roll.to_radians().sin_cos();
    let right_w = Vec3 {
        x: cr * rx,
        y: sr,
        z: cr * rz,
    };
    let up_w = Vec3 {
        x: -sr * rx,
        y: cr,
        z: -sr * rz,
    };
    // The geometric center = foot + 0.5·height·up_unrot (px = 0 at originX 0.5, py = 0.5·height).
    let center = Vec3 {
        x: lp.center.x,
        y: lp.center.y + 0.5 * height,
        z: lp.center.z,
    };
    // corner = center + (lx − 0)·right_w + (ly − 0.5·height)·up_w (pivot at the center).
    let py = 0.5 * height;
    let corner = |lx: f32, ly: f32| Vec3 {
        x: center.x + lx * right_w.x + (ly - py) * up_w.x,
        y: center.y + lx * right_w.y + (ly - py) * up_w.y,
        z: center.z + lx * right_w.z + (ly - py) * up_w.z,
    };
    let world = [
        corner(-half_w, 0.0),
        corner(half_w, 0.0),
        corner(half_w, height),
        corner(-half_w, height),
    ];
    // (1) the emit's 4 unique corners (quad-index-buffer Phase 5: push_quad4! order BL, BR, TR, TL,
    // records 0,1,2,3) match the oracle — project-in-shader: WORLD-SPACE now, no re-projection needed.
    let emitted = |i: usize| Vec3 {
        x: buf[i * STRIDE],
        y: buf[i * STRIDE + 1],
        z: buf[i * STRIDE + 2],
    };
    let near = |a: Vec3, w: Vec3| {
        (a.x - w.x).abs() < 1e-5 && (a.y - w.y).abs() < 1e-5 && (a.z - w.z).abs() < 1e-5
    };
    for (vert_i, w) in [(0usize, world[0]), (1, world[1]), (2, world[2]), (3, world[3])] {
        assert!(
            near(emitted(vert_i), w),
            "emitted vert {vert_i} must match the roll-about-center oracle corner"
        );
    }
    // (2) all 4 corners equidistant from the center (rigid rotation), radius √(half_w² + (h/2)²).
    let radius = (half_w * half_w + py * py).sqrt();
    for (i, w) in world.iter().enumerate() {
        let d = w.sub(center).dot(w.sub(center)).sqrt();
        assert!(
            (d - radius).abs() < 1e-4,
            "corner {i} must be radius {radius} from the fixed center; got {d}"
        );
    }
    // (3) the center is the un-rolled center (fixed): centroid of the 4 corners == center.
    let centroid = Vec3 {
        x: world.iter().map(|w| w.x).sum::<f32>() / 4.0,
        y: world.iter().map(|w| w.y).sum::<f32>() / 4.0,
        z: world.iter().map(|w| w.z).sum::<f32>() / 4.0,
    };
    assert!(
        centroid.sub(center).dot(centroid.sub(center)).sqrt() < 1e-4,
        "the geometric center must stay FIXED under roll (centroid == un-rolled center)"
    );
    // And the roll actually MOVED a corner (not a no-op): BL is off the un-rolled BL (foot-left, y = base).
    let unrolled_bl = Vec3 {
        x: lp.center.x - half_w * rx,
        y: lp.center.y,
        z: lp.center.z - half_w * rz,
    };
    assert!(
        world[0].sub(unrolled_bl).dot(world[0].sub(unrolled_bl)).sqrt() > 1.0,
        "a 60° roll must visibly move BL off its un-rolled position"
    );
}

#[test]
fn an_off_foot_rolled_card_still_composites_back_to_front() {
    // scenery-rotation-origin, pin e (OQ3): the cz sort keys on each card's BASE foot-point — it never reads
    // the rotation OR the origin — so an off-foot rolled card cannot reorder the cards: the farther-base card
    // still emits first. Two WIDE cards rolled 90° about their CENTER ([0.5,0.5] — the widest off-foot swing)
    // on the MOCK's divergent bend pair (player 249: s=380's base is FARTHER than s=408's). The residual an
    // off-foot rolled card leaves is bounded ≤ card-size by the O11 origin bound — the same small-window blend
    // approximation guar. 6 accepts for a yawed wide card.
    let scenery = SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![
            Sprite {
                sprite: 0,
                world_size: [10.0, 8.0],
                cell_span: [1, 1],
            }, // far-base card → cell 0
            Sprite {
                sprite: 1,
                world_size: [10.0, 8.0],
                cell_span: [1, 1],
            }, // near-base card → cell 1
        ],
        objects: vec![
            SceneryObject {
                s: 380.0,
                lateral: 0.0,
                sprite: 0,
                elevation_m: 0.0,
                scale: 1.0,
                rotation_deg: 0.0,
                pitch_deg: 0.0,
                roll_deg: 90.0,
                rotation_origin: [0.5, 0.5],
                animate: None,
                oscillate: None,
                shape: None,
            },
            SceneryObject {
                s: 408.0,
                lateral: 0.0,
                sprite: 1,
                elevation_m: 0.0,
                scale: 1.0,
                rotation_deg: 0.0,
                pitch_deg: 0.0,
                roll_deg: 90.0,
                rotation_origin: [0.5, 0.5],
                animate: None,
                oscillate: None,
                shape: None,
            },
        ],
        assets: vec![],
        placed: vec![],
    };
    let mut engine = Engine::demo_with_scenery(scenery).expect("a valid config must build");
    engine.core.position = 249.0;

    // Independent divergence precondition (the un-rotated cz-sort test's): the s=380 base is FARTHER.
    let cam = Camera::at(&engine.sample(engine.core.position), 0.0, CAMERA_HEIGHT);
    let cz = |s: f32| engine.sample(s).center.sub(cam.pos).dot(cam.forward);
    assert!(
        cz(380.0) > cz(408.0),
        "precondition: the s=380 base ({}) must be farther than s=408 ({})",
        cz(380.0),
        cz(408.0)
    );

    let buf = engine.scenery_buffer();
    assert_eq!(buf.len(), 8 * STRIDE, "both rolled cards visible ⇒ 8 unique corners");
    // The FIRST-emitted card must be the far-base one (cell 0), identified by vert 0's u channel — RAW now
    // (project-in-shader — no ÷scale needed).
    let first_u = buf[3]; // vert 0: raw u
    let [c0_u0, _, _, _] = grid_cell_uv(0, [1, 1], &MOCK_ATLAS);
    assert!(
        (first_u - c0_u0).abs() < 1e-3,
        "the farther-base card (cell 0, u0={c0_u0}) must emit FIRST even when rolled off its foot; got u={first_u}"
    );
}

// ── object model + validation (engine-scenery-objects.v1 §4/§5) ─────────────────────────────────────
//
// O1–O5 are tested against the PURE `validate_scenery` seam (a synthetic track_length, no decode —
// Core Principle 1), plus one end-to-end `from_parts` build on the deployed fixture proving the engine
// STORES the validated, s-sorted result.

const POLYLINE: &str = include_str!("fixtures/polyline.txt");
const ELEVATION: &str = include_str!("fixtures/elevation.txt");

/// A valid scenery config: an 8×8 / 256² atlas, two sprites (tree #60, wide gantry #5), three objects
/// in DELIBERATELY-UNSORTED s order (so the sort test has something to do).
fn valid_scenery() -> SceneryConfig {
    SceneryConfig {
        atlas: AtlasGrid {
            cols: 8,
            rows: 8,
            px_width: 256,
            px_height: 256,
        },
        sprites: vec![
            Sprite {
                sprite: 60,
                world_size: [6.0, 9.0],
                cell_span: [1, 1],
            }, // tree
            Sprite {
                sprite: 5,
                world_size: [12.0, 4.0],
                cell_span: [1, 1],
            }, // wide gantry
        ],
        objects: vec![
            SceneryObject {
                s: 100.0,
                lateral: 8.0,
                sprite: 60,
                elevation_m: 0.0,
                scale: 1.0,
                rotation_deg: 0.0,
                pitch_deg: 0.0,
                roll_deg: 0.0,
                rotation_origin: [0.5, 0.0],
                animate: None,
                oscillate: None,
                shape: None,
            },
            SceneryObject {
                s: 20.0,
                lateral: -8.0,
                sprite: 60,
                elevation_m: 0.0,
                scale: 1.0,
                rotation_deg: 0.0,
                pitch_deg: 0.0,
                roll_deg: 0.0,
                rotation_origin: [0.5, 0.0],
                animate: None,
                oscillate: None,
                shape: None,
            },
            SceneryObject {
                s: 60.0,
                lateral: 0.0,
                sprite: 5,
                elevation_m: 5.5,
                scale: 1.0,
                rotation_deg: 0.0,
                pitch_deg: 0.0,
                roll_deg: 0.0,
                rotation_origin: [0.5, 0.0],
                animate: None,
                oscillate: None,
                shape: None,
            }, // overhead
        ],
        assets: vec![],
        placed: vec![],
    }
}

/// A valid distance-driven `PropertyAnimation` — the O8 baseline the rejects below mutate.
fn valid_pa() -> PropertyAnimation {
    two_state(90.0, 0.0, -15.0, Preset::Gentle, 15.0, 1.0)
}

/// Wrap a `PropertyAnimation` as the `rotationDeg` animation of an object (the other 3 slots `None`).
fn anim_rot(pa: PropertyAnimation) -> Option<SceneryAnimation> {
    Some(SceneryAnimation {
        rotation_deg: Some(pa),
        ..Default::default()
    })
}

/// A well-formed idle oscillator (scenery-idle-oscillation O9), the `valid_pa` twin.
fn valid_osc() -> Oscillation {
    Oscillation {
        waveform: Waveform::Sine,
        amplitude: 5.0,
        period: 2.0,
        phase: 0.0,
    }
}

/// Wrap an oscillator onto the `rotationDeg` slot (the `anim_rot` twin; rotation is unbounded, no domain guard).
fn osc_rot(o: Oscillation) -> Option<SceneryOscillation> {
    Some(SceneryOscillation {
        rotation_deg: Some(o),
        ..Default::default()
    })
}

#[test]
fn validate_scenery_sorts_objects_by_s() {
    let out = validate_scenery(valid_scenery(), 5000.0).expect("a valid config must pass");
    let ss: Vec<f32> = out.objects.iter().map(|o| o.s).collect();
    assert_eq!(
        ss,
        vec![20.0, 60.0, 100.0],
        "objects must be sorted ascending by s"
    );
}

#[test]
fn validate_scenery_rejects_each_domain_error() {
    let len = 5000.0;
    let reject = |mutate: &dyn Fn(&mut SceneryConfig), want: SceneryError| {
        let mut c = valid_scenery();
        mutate(&mut c);
        assert_eq!(validate_scenery(c, len), Err(want));
    };

    // O1 — atlas dims: a zero dimension, or px not a whole number of cells (256 % 7 ≠ 0).
    reject(&|c| c.atlas.cols = 0, SceneryError::AtlasDims);
    reject(&|c| c.atlas.cols = 7, SceneryError::AtlasDims);
    // O1 — the cell count: a grid with more cells than a `u16` sprite id can name (65,536), and one
    // whose cols·rows does not even fit u32 (3e9 × 2 — that multiply PANICKED in a debug build and
    // wrapped in a release one before the check; both make the sprite bound or the sprite_index table
    // unsound).
    reject(
        &|c| c.atlas = AtlasGrid { cols: 257, rows: 257, px_width: 257, px_height: 257 },
        SceneryError::AtlasDims,
    );
    reject(
        &|c| {
            c.atlas = AtlasGrid {
                cols: 3_000_000_000,
                rows: 2,
                px_width: 3_000_000_000,
                px_height: 2,
            }
        },
        SceneryError::AtlasDims,
    );
    // O2 — a sprite: index out of the 8×8 grid · a duplicate index · a non-positive world size.
    reject(&|c| c.sprites[0].sprite = 64, SceneryError::Sprite);
    reject(&|c| c.sprites[1].sprite = 60, SceneryError::Sprite);
    reject(
        &|c| c.sprites[0].world_size = [0.0, 9.0],
        SceneryError::Sprite,
    );
    // O2 — a ±∞ world size too: the NaN-only idiom passes it, and it would emit inf corners the culls
    // do not drop (the O6 rule's own reason; the O8 comment names this idiom as the hole).
    reject(
        &|c| c.sprites[0].world_size = [f32::INFINITY, 9.0],
        SceneryError::Sprite,
    );
    // O7 (v1.2) — a cellSpan block overflowing the grid, or a zero span component (reuses SCENERY_SPRITE):
    // sprite 60 = (col 4, row 7) on 8×8; [5, 1] ⇒ col 4+5 = 9 > cols 8. [1, 0] ⇒ span_rows < 1.
    reject(&|c| c.sprites[0].cell_span = [5, 1], SceneryError::Sprite);
    reject(&|c| c.sprites[0].cell_span = [1, 0], SceneryError::Sprite);
    // O3 — an object's sprite (7) is a valid grid cell but is NOT declared in sprites[] {60, 5}.
    reject(&|c| c.objects[0].sprite = 7, SceneryError::ObjectSprite);
    // O4 — s past the track end · a NaN lateral · a ±∞ lateral or elevation (a NaN-only check passes
    // them, and they reach the emit as inf/NaN corners).
    reject(&|c| c.objects[0].s = 6000.0, SceneryError::ObjectS);
    reject(&|c| c.objects[0].lateral = f32::NAN, SceneryError::ObjectS);
    reject(&|c| c.objects[0].lateral = f32::INFINITY, SceneryError::ObjectS);
    reject(
        &|c| c.objects[0].elevation_m = f32::NEG_INFINITY,
        SceneryError::ObjectS,
    );
    // O5 — a negative scale. 0 is legal (an explicitly hidden object, 2026-08-05) — see
    // `validate_scenery_accepts_a_zero_scale_object` below. ±∞ rejects too (the same idiom hazard).
    reject(&|c| c.objects[0].scale = -0.1, SceneryError::Scale);
    reject(&|c| c.objects[0].scale = f32::INFINITY, SceneryError::Scale);
    // O6 — a non-finite rotation (NaN or ±∞) ⇒ NaN sincos ⇒ garbage corners.
    reject(
        &|c| c.objects[0].rotation_deg = f32::NAN,
        SceneryError::RotationNotFinite,
    );
    reject(
        &|c| c.objects[0].rotation_deg = f32::INFINITY,
        SceneryError::RotationNotFinite,
    );
    // O8 — a malformed PropertyAnimation on any animated slot (scenery-animation-keyframes generalizes v1.3).
    // `from` + each keyframe `at`/`value` reject NaN AND ±∞; the response scales ALSO reject ≤0 AND +∞ (the O5
    // idiom `is_nan() || <=0` would silently PASS +∞ — the response_distance = +∞ case below is its guard).
    reject(
        &|c| {
            c.objects[0].animate = anim_rot(PropertyAnimation {
                from: f32::NAN,
                ..valid_pa()
            })
        },
        SceneryError::Anim,
    );
    // a non-finite keyframe VALUE (the v1 `to`):
    reject(
        &|c| c.objects[0].animate = anim_rot(pa_kf_value(f32::INFINITY)),
        SceneryError::Anim,
    );
    // a non-finite keyframe `at`:
    reject(
        &|c| c.objects[0].animate = anim_rot(pa_kf_at(f32::NAN)),
        SceneryError::Anim,
    );
    reject(
        &|c| {
            c.objects[0].animate = anim_rot(PropertyAnimation {
                response_distance: 0.0,
                ..valid_pa()
            })
        },
        SceneryError::Anim,
    );
    reject(
        &|c| {
            c.objects[0].animate = anim_rot(PropertyAnimation {
                response_distance: f32::INFINITY,
                ..valid_pa()
            })
        },
        SceneryError::Anim,
    ); // the +∞ regression guard — must fail (the O5 idiom would pass it)
    reject(
        &|c| {
            c.objects[0].animate = anim_rot(PropertyAnimation {
                response_duration: -1.0,
                ..valid_pa()
            })
        },
        SceneryError::Anim,
    );
    // NEW (keyframes): non-STRICTLY-ascending `at`s (a zero-width segment / out-of-order chain):
    reject(
        &|c| c.objects[0].animate = anim_rot(chain_dist(0.0, &[(0.0, 10.0), (0.0, 20.0)])),
        SceneryError::Anim,
    );
    // NEW: a MULTI-keyframe chain on the TIME driver (time-keyframes reserved, OQ4):
    reject(
        &|c| {
            c.objects[0].animate = anim_rot(PropertyAnimation {
                driver: Driver::Time,
                ..chain_dist(0.0, &[(0.0, 10.0), (5.0, 20.0)])
            })
        },
        SceneryError::Anim,
    );
    // NEW: an empty chain (n = 0) is out of range:
    reject(
        &|c| c.objects[0].animate = anim_rot(PropertyAnimation { n: 0, ..valid_pa() }),
        SceneryError::Anim,
    );
    // NEW: a finite-but-huge opposite-sign `at` pair whose SPAN overflows `du` to ±∞ (⇒ NaN vertices) must fail
    // LOUD, not silently garble (review wf_025ec148, validation dimension; §7 / Core Principle 3):
    reject(
        &|c| c.objects[0].animate = anim_rot(chain_dist(0.0, &[(-3.0e38, 10.0), (3.0e38, 20.0)])),
        SceneryError::Anim,
    );
    // a bad spec in a NON-rotation slot is caught too — all props() slots are checked:
    reject(
        &|c| {
            c.objects[0].animate = Some(SceneryAnimation {
                scale: Some(PropertyAnimation {
                    from: f32::NAN,
                    ..valid_pa()
                }),
                ..Default::default()
            })
        },
        SceneryError::Anim,
    );
    // O9 (idle oscillation) — non-finite amplitude/phase, period ≤ 0.
    reject(
        &|c| {
            c.objects[0].oscillate = osc_rot(Oscillation {
                amplitude: f32::NAN,
                ..valid_osc()
            })
        },
        SceneryError::Osc,
    );
    reject(
        &|c| {
            c.objects[0].oscillate = osc_rot(Oscillation {
                period: 0.0,
                ..valid_osc()
            })
        },
        SceneryError::Osc,
    );
    reject(
        &|c| {
            c.objects[0].oscillate = osc_rot(Oscillation {
                phase: f32::INFINITY,
                ..valid_osc()
            })
        },
        SceneryError::Osc,
    );
    // O9 — `scale` single-channel: scale BOTH sprung AND oscillating ⇒ Osc.
    reject(
        &|c| {
            c.objects[0].animate = Some(SceneryAnimation {
                scale: Some(valid_pa()),
                ..Default::default()
            });
            c.objects[0].oscillate = Some(SceneryOscillation {
                scale: Some(valid_osc()),
                ..Default::default()
            });
        },
        SceneryError::Osc,
    );
    // O9 — `scale` domain: an oscillating scale with base − |amplitude| ≤ 0 (scale 1.0, amplitude 1.0 ⇒ 0).
    reject(
        &|c| {
            c.objects[0].scale = 1.0;
            c.objects[0].oscillate = Some(SceneryOscillation {
                scale: Some(Oscillation {
                    amplitude: 1.0,
                    ..valid_osc()
                }),
                ..Default::default()
            });
        },
        SceneryError::Osc,
    );
    // O11 (scenery-rotation-origin) — rotationOrigin non-finite, or either component outside [0, 1] (the
    // pivot must lie ON the card — the bound keeps the off-foot translation ≤ card-size, the cull residual).
    reject(
        &|c| c.objects[0].rotation_origin = [f32::NAN, 0.0],
        SceneryError::Origin,
    );
    reject(
        &|c| c.objects[0].rotation_origin = [1.5, 0.0],
        SceneryError::Origin,
    );
    reject(
        &|c| c.objects[0].rotation_origin = [0.5, 1.5],
        SceneryError::Origin,
    );
}

#[test]
fn validate_scenery_accepts_a_full_u16_atlas() {
    // O1's new cell-count bound must not tighten the grid it exists to protect: 256 × 256 = 65,536 cells,
    // exactly what a `u16` sprite id can name, must still build.
    let mut c = valid_scenery();
    c.atlas = AtlasGrid { cols: 256, rows: 256, px_width: 256, px_height: 256 };
    assert!(
        validate_scenery(c, 5000.0).is_ok(),
        "a 256×256 grid (65,536 cells = MAX_ATLAS_CELLS) is valid"
    );
}

#[test]
fn validate_scenery_accepts_a_zero_scale_object() {
    // O5 (2026-08-05, Tiger's call): scale == 0 authors an explicitly hidden object — validation must
    // accept it (only NaN / negative reject), and the emit loop must skip drawing it entirely rather
    // than emitting a zero-area quad. This test covers the validation half; the "skips the draw" half is
    // an engine.rs behaviour, not a `SceneryError`, so it isn't re-provable from this pure fn's seam.
    let mut c = valid_scenery();
    c.objects[0].scale = 0.0;
    assert!(
        validate_scenery(c, 5000.0).is_ok(),
        "scale == 0 must be accepted — it means \"hidden\", not \"malformed\""
    );
}

#[test]
fn validate_scenery_accepts_a_valid_animation() {
    let mut c = valid_scenery();
    c.objects[0].animate = anim_rot(valid_pa());
    assert!(
        validate_scenery(c, 5000.0).is_ok(),
        "a well-formed animation (finite from/to/at, positive finite responses) must pass O8"
    );
}

#[test]
fn validate_scenery_accepts_compose_on_an_unbounded_prop() {
    // rotationDeg may carry BOTH a spring AND an oscillator (C1 compose, the five unbounded props).
    let mut c = valid_scenery();
    c.objects[0].animate = anim_rot(valid_pa());
    c.objects[0].oscillate = osc_rot(valid_osc());
    assert!(
        validate_scenery(c, 5000.0).is_ok(),
        "compose (spring + osc) on rotationDeg must pass O9"
    );
}

#[test]
fn oscillation_composes_additively_with_the_spring() {
    // C1: a rotationDeg with BOTH a distance spring AND an oscillator emits as a constant card whose rotation
    // = eval_spring(d) + eval_oscillation(time). Proves `resolve_prop` returns base + offset (not one or the
    // other), at a fixed (position, self.time). The offset is non-zero ⇒ this differs from spring-only.
    let object_s = 50.0;
    let position = 45.0; // d = −5 ⇒ a non-trivial spring value
    let time = 0.5; // a non-trivial sine phase (u = .25 ⇒ +amplitude)

    let spring = two_state(0.0, 60.0, -10.0, Preset::Gentle, 20.0, 1.0);
    let oscill = Oscillation {
        waveform: Waveform::Sine,
        amplitude: 10.0,
        period: 2.0,
        phase: 0.0,
    };
    let expected_rot = eval_chain(&spring, position - object_s) + eval_oscillation(&oscill, time);

    // composed: rotation spring + rotation oscillator
    let mut sa = one_object_scenery(object_s, 0.0, 1.0);
    sa.objects[0].animate = Some(SceneryAnimation {
        rotation_deg: Some(spring),
        ..Default::default()
    });
    sa.objects[0].oscillate = Some(SceneryOscillation {
        rotation_deg: Some(oscill),
        ..Default::default()
    });
    let mut ea = Engine::demo_with_scenery(sa).expect("a valid composed scenery must build");
    ea.set_velocity(0.0);
    ea.update(time); // advance self.time to `time`; velocity 0 ⇒ position unchanged
    ea.core.position = position;

    // reference: a CONSTANT card at the composed value
    let mut sb = one_object_scenery(object_s, 0.0, 1.0);
    sb.objects[0].rotation_deg = expected_rot;
    let mut eb = Engine::demo_with_scenery(sb).expect("a valid constant scenery must build");
    eb.core.position = position;

    assert_eq!(
        ea.scenery_buffer(),
        eb.scenery_buffer(),
        "compose emits as base + osc offset (C1)"
    );
    // and the offset is real — it must DIFFER from spring-only (osc at u=.25 = +10°):
    let mut sc = one_object_scenery(object_s, 0.0, 1.0);
    sc.objects[0].rotation_deg = eval_chain(&spring, position - object_s);
    let mut ec = Engine::demo_with_scenery(sc).expect("a valid spring-only scenery must build");
    ec.core.position = position;
    assert_ne!(
        ea.scenery_buffer(),
        ec.scenery_buffer(),
        "compose must differ from spring-only (the oscillation offset is non-zero)"
    );
}

// ── Phase 3: the time-driver clock + per-object trigger store (arm / seek-reconcile, Design §7) ───────

/// One object at `object_s` whose `rotationDeg` is a TIME-driven spring released at approach distance `at`.
fn engine_with_time_rotation(object_s: f32, at: f32) -> Engine {
    let mut scenery = one_object_scenery(object_s, 0.0, 1.0);
    scenery.objects[0].animate = Some(SceneryAnimation {
        rotation_deg: Some(two_state_time(90.0, 0.0, at, Preset::Gentle, 15.0, 1.0)),
        ..Default::default()
    });
    Engine::demo_with_scenery(scenery).expect("a valid time-animated scenery must build")
}

#[test]
fn time_advances_unpaused_independent_of_velocity_and_freezes_on_pause() {
    let mut e = Engine::demo();
    e.set_velocity(0.0);
    e.update(0.5);
    assert_eq!(
        e.core.time, 0.5,
        "time advances at velocity 0 — a standstill still ticks the clock"
    );
    e.set_velocity(10.0);
    e.update(0.5);
    assert_eq!(e.core.time, 1.0, "time keeps advancing while moving");
    e.set_paused(true);
    e.update(0.5);
    assert_eq!(
        e.core.time, 1.0,
        "pause freezes the clock (the early-return skips the += dt)"
    );
}

#[test]
fn a_paused_update_arms_no_time_animation() {
    // The object stands 10 m ahead and arms 15 m before it, so the playhead at 0 is already inside the
    // trigger. A paused tick must still do nothing: it moves no clock AND it runs no arming step.
    let mut e = engine_with_time_rotation(10.0, -15.0);
    e.set_paused(true);
    e.update(0.5);
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[0].rotation_deg,
        None,
        "paused: unarmed"
    );
    e.set_paused(false);
    e.update(0.5);
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[0].rotation_deg,
        Some(0.5),
        "the first tick that plays arms it, at its own clock"
    );
}

#[test]
fn time_trigger_arms_when_d_crosses_at_and_records_current_time() {
    let mut e = engine_with_time_rotation(100.0, -10.0);
    e.set_velocity(0.0); // drive `time` (and arming) without moving `position`
    e.core.position = 80.0;
    e.update(2.0); // time → 2.0; d = 80 − 100 = −20 < −10 ⇒ NOT armed
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[0].rotation_deg,
        None,
        "below the trigger: unarmed"
    );
    e.core.position = 95.0;
    e.update(0.0); // time stays 2.0; d = −5 ≥ −10 ⇒ ARM, recording the current self.time
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[0].rotation_deg,
        Some(2.0),
        "armed at self.time the frame d first crosses at"
    );
}

#[test]
fn seek_reconciles_the_time_trigger_store() {
    let mut e = engine_with_time_rotation(100.0, -10.0);
    e.set_velocity(0.0);
    e.core.position = 95.0;
    e.update(3.0); // time → 3.0; d = −5 ≥ −10 ⇒ armed at τ = 3.0
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[0].rotation_deg,
        Some(3.0)
    );
    e.seek(50.0); // back before the trigger (d = −50 < −10) ⇒ un-arm
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[0].rotation_deg,
        None,
        "seek back before the trigger un-arms"
    );
    e.seek(95.0); // forward across the trigger from unarmed ⇒ arm at the current time (still 3.0)
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[0].rotation_deg,
        Some(3.0),
        "seek across the trigger arms at now"
    );
    e.update(5.0); // time → 8.0, position held (velocity 0); already armed in-region ⇒ τ NOT re-stamped
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[0].rotation_deg,
        Some(3.0),
        "an in-region update keeps τ (no re-arm)"
    );
    e.seek(97.0); // a nudge within the armed region (d = −3 ≥ −10) ⇒ keep τ
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[0].rotation_deg,
        Some(3.0),
        "an in-region seek nudge holds τ"
    );
}

// ── Phase 4: emit integration — animated properties feed the quad + the cz sort (guarantee 12) ────────

/// One object at `object_s` carrying `animate` (baseline constants: lateral 0, scale 1, rotation 0).
fn engine_with_anim(object_s: f32, animate: SceneryAnimation) -> Engine {
    let mut s = one_object_scenery(object_s, 0.0, 1.0);
    s.objects[0].animate = Some(animate);
    Engine::demo_with_scenery(s).expect("a valid animated scenery must build")
}

/// One object at `object_s` with CONSTANT lateral + rotation (no animation) — the comparison baseline.
fn engine_with_const(object_s: f32, lateral: f32, rotation_deg: f32) -> Engine {
    let mut s = one_object_scenery(object_s, lateral, 1.0);
    s.objects[0].rotation_deg = rotation_deg;
    Engine::demo_with_scenery(s).expect("a valid constant scenery must build")
}

fn only_rotation(p: PropertyAnimation) -> SceneryAnimation {
    SceneryAnimation {
        rotation_deg: Some(p),
        ..Default::default()
    }
}
fn only_lateral(p: PropertyAnimation) -> SceneryAnimation {
    SceneryAnimation {
        lateral: Some(p),
        ..Default::default()
    }
}

#[test]
fn no_animate_is_byte_identical_to_constant() {
    // The animation machinery, when INACTIVE, perturbs nothing: `animate: None` (rotation 45) emits
    // byte-for-byte the same as a not-yet-released distance spring returning its `from` = 45 — both the
    // constant rotation, no float drift (guarantee 6.1).
    let object_s = 30.0;
    let position = object_s - 5.0; // d = −5 < at = −2 ⇒ the spring is before release ⇒ returns `from`
    let spring = two_state(45.0, 999.0, -2.0, Preset::Gentle, 1.0, 1.0);
    let mut e_none = engine_with_const(object_s, 0.0, 45.0); // animate: None, constant rotation 45
    e_none.core.position = position;
    let mut e_inactive = engine_with_anim(object_s, only_rotation(spring)); // before release ⇒ from = 45
    e_inactive.core.position = position;
    let buf = e_none.scenery_buffer();
    assert_eq!(buf.len(), 4 * STRIDE, "the card must be visible (one quad)");
    assert_eq!(
        buf,
        e_inactive.scenery_buffer(),
        "an inactive spring (before release, from = the constant) emits byte-identically to no animation"
    );
}

#[test]
fn desugar_emit_is_byte_identical_to_v1() {
    // (P3 emit oracle) A legacy-shaped spring (desugared to the n = 1 chain, boundaries filled by
    // set_scenery) must reproduce a fixed golden BYTE-FOR-BYTE — the emit-level companion to the
    // spring-level golden (advisor #1); it pins the whole desugar → resolve_prop → emit path unperturbed.
    // quad-index-buffer Phase 5: 4 unique corners (push_quad4!) — the original 6-record golden's kept
    // records {0,1,2,5} (BL,BR,TR,TL; records 3,4 were the BL/TR duplicates, dropped here too).
    //
    // RE-CAPTURED 2026-07-18 (project-in-shader, extended to scenery): the buffer is now WORLD-SPACE
    // [cornerX, cornerY, cornerZ, u, v] (RAW, unscaled UV), not the old projected NDC — a different
    // representation of the SAME geometry, so the golden's bytes changed but what it guards (the
    // desugar/resolve_prop/emit path staying unperturbed) did not. Re-captured directly from this test's
    // own scenario (object_s=30, position=object_s−5, `two_state(90,0,−10,Gentle,20,1)` rotation).
    const GOLDEN: [f32; 20] = [
        -2.3783028, 0.0, 28.17143, 0.5078125, 0.4921875, 2.3783028, 0.0, 31.828573, 0.9921875,
        0.4921875, 2.3783028, 9.0, 31.828573, 0.9921875, 0.0078125, -2.3783028, 9.0, 28.17143,
        0.5078125, 0.0078125,
    ];
    let object_s = 30.0;
    let spring = two_state(90.0, 0.0, -10.0, Preset::Gentle, 20.0, 1.0);
    let mut ea = engine_with_anim(object_s, only_rotation(spring));
    ea.core.position = object_s - 5.0;
    assert_eq!(
        ea.scenery_buffer(),
        GOLDEN,
        "the desugared keyframe emit is byte-identical to v1"
    );
}

#[test]
fn multi_keyframe_rotation_emits_as_constant_eval_chain() {
    // (P3) A genuine MULTI-keyframe rotation emits as a CONSTANT card rotated to eval_chain(chain, d) — the
    // new feature exercised end-to-end through resolve_prop → the emit → the cz-sort, not just the desugar.
    let object_s = 30.0;
    let position = object_s - 5.0; // d = −5
    let chain = chain_dist(0.0, &[(-20.0, 90.0), (-8.0, -45.0), (0.0, 30.0)]);
    let angle = eval_chain(&chain, position - object_s); // the animated rotation at d = −5
    let mut ea = engine_with_anim(object_s, only_rotation(chain));
    ea.core.position = position;
    let mut eb = engine_with_const(object_s, 0.0, angle);
    eb.core.position = position;
    let buf = ea.scenery_buffer();
    assert_eq!(buf.len(), 4 * STRIDE, "the card must be visible");
    assert_eq!(
        buf,
        eb.scenery_buffer(),
        "multi-keyframe rotationDeg emits as constant = eval_chain(d) = {angle}"
    );
}

#[test]
fn distance_rotation_emits_as_constant_eval() {
    // An animated rotationDeg emits exactly as a CONSTANT card rotated to eval(spring, d) at the same camera.
    let object_s = 30.0;
    let position = object_s - 5.0; // d = −5
    let spring = two_state(90.0, 0.0, -10.0, Preset::Gentle, 20.0, 1.0); // released (d = −5 ≥ −10)
    let angle = eval_chain(&spring, position - object_s); // independent: the rotation at drv = d = −5
    let mut ea = engine_with_anim(object_s, only_rotation(spring));
    ea.core.position = position;
    let mut eb = engine_with_const(object_s, 0.0, angle);
    eb.core.position = position;
    let buf = ea.scenery_buffer();
    assert_eq!(buf.len(), 4 * STRIDE, "the card must be visible");
    assert_eq!(
        buf,
        eb.scenery_buffer(),
        "animated rotationDeg emits as constant rotation = eval(d) = {angle}"
    );
}

#[test]
fn time_rotation_progresses_while_stopped_and_matches_eval() {
    let object_s = 30.0;
    let spring = two_state_time(90.0, 0.0, -15.0, Preset::Gentle, 15.0, 2.0); // arm 15 m before the object
    let mut e = engine_with_anim(object_s, only_rotation(spring));
    e.set_velocity(0.0);
    e.core.position = object_s - 5.0; // d = −5 ≥ −15 ⇒ armed; object 5 m ahead ⇒ visible
    e.update(1.0); // time → 1.0, arm at τ = 1.0; elapsed 0 ⇒ rotation = from
    let at_arm = e.scenery_buffer();
    assert_eq!(at_arm.len(), 4 * STRIDE, "the card must be visible");
    // STOPPED (velocity 0) — advancing the wall clock must still progress the rotation:
    e.update(1.0); // time → 2.0, position held; elapsed = 1.0
    let later = e.scenery_buffer();
    assert_ne!(
        at_arm, later,
        "a time spring keeps progressing while the vehicle is stopped"
    );
    let angle = eval_chain(&spring, e.core.time - 1.0); // elapsed = 1.0
    let mut ec = engine_with_const(object_s, 0.0, angle);
    ec.core.position = object_s - 5.0;
    assert_eq!(
        later,
        ec.scenery_buffer(),
        "the stopped time-spring emit matches a constant card rotated to eval(elapsed)"
    );
}

#[test]
fn animated_lateral_feeds_the_emit_and_sort() {
    // Animated lateral emits (and cz-sorts) as a constant card at lateral = eval(spring, d): the sort-pass
    // base AND the build both read resolve_prop(Lateral) (Design §4).
    let object_s = 30.0;
    let position = object_s - 5.0; // d = −5
    let spring = two_state(-8.0, 8.0, -10.0, Preset::Gentle, 20.0, 1.0);
    let lat = eval_chain(&spring, position - object_s);
    let mut ea = engine_with_anim(object_s, only_lateral(spring));
    ea.core.position = position;
    let mut eb = engine_with_const(object_s, lat, 0.0);
    eb.core.position = position;
    let buf = ea.scenery_buffer();
    assert_eq!(buf.len(), 4 * STRIDE, "the card must be visible");
    assert_eq!(
        buf,
        eb.scenery_buffer(),
        "animated lateral emits + sorts as constant lateral = eval(d) = {lat}"
    );
}

#[test]
fn time_emit_indexes_the_absolute_object_not_the_window_slot() {
    // The emit window is a sub-slice `objects[lo..hi]`; the trigger store is indexed by the ABSOLUTE object
    // index `lo + wi`, not the window-relative `wi`. Two objects, the earlier one culled (player past it) so
    // `lo = 1`: a `wi`-bug would read object[0]'s (unarmed) slot and emit `from`, not object[1]'s progressed
    // value. (Q-P4 promoted to a test — the one load-bearing path single-object tests can't reach.)
    let spring = two_state_time(90.0, 0.0, -15.0, Preset::Gentle, 15.0, 2.0);
    let scenery = SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![Sprite {
            sprite: 1,
            world_size: [6.0, 9.0],
            cell_span: [1, 1],
        }],
        objects: vec![
            // s = 20 (plain, no animation — will be culled behind the player ⇒ window starts at lo = 1):
            SceneryObject {
                s: 20.0,
                lateral: 0.0,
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
            },
            // s = 100 (the time-driven rotationDeg — the visible, armed object at index 1):
            SceneryObject {
                s: 100.0,
                lateral: 0.0,
                sprite: 1,
                elevation_m: 0.0,
                scale: 1.0,
                rotation_deg: 0.0,
                pitch_deg: 0.0,
                roll_deg: 0.0,
                rotation_origin: [0.5, 0.0],
                animate: anim_rot(spring),
                oscillate: None,
                shape: None,
            },
        ],
        assets: vec![],
        placed: vec![],
    };
    let mut e = Engine::demo_with_scenery(scenery).expect("a valid two-object scenery must build");
    e.set_velocity(0.0);
    e.core.position = 90.0; // object[0] (s=20) is 70 m behind ⇒ culled; object[1] (s=100) is 10 m ahead, d=−10 ≥ −15 ⇒ arms
    e.update(1.0); // time → 1.0; arm object[1] at τ = 1.0 (arm loop walks ALL objects ⇒ absolute index)
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[0].rotation_deg,
        None,
        "object[0] has no spring ⇒ unarmed"
    );
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[1].rotation_deg,
        Some(1.0),
        "object[1] armed at τ = 1.0 (absolute index 1)"
    );
    e.update(1.0); // time → 2.0; object[1] elapsed = 1.0 ⇒ its rotation progresses while stopped
    let two_obj = e.scenery_buffer();
    assert_eq!(
        two_obj.len(),
        4 * STRIDE,
        "only object[1] is in the window (object[0] culled)"
    );
    // reference: a SINGLE object at s = 100 with the progressed rotation, same camera ⇒ same emitted card.
    let angle = eval_chain(&spring, e.core.time - 1.0); // elapsed = 1.0
    let mut ref_e = engine_with_const(100.0, 0.0, angle);
    ref_e.core.position = 90.0;
    assert_eq!(
        two_obj,
        ref_e.scenery_buffer(),
        "the culled-window emit reads the ABSOLUTE trigger index (object[1]); a wi-bug would emit `from`"
    );
}

// ── v1.4 roll / pitch — the 3-axis rotation (pitch/roll tilt the card off world-up) ───────────────────

/// Emit-pin one MOCK-straight card (s=30: centre (0,0,30), right (1,0,0), tangent (0,0,1)) against the
/// INDEPENDENT projection of its expected world corners. `mutate` sets the rotation angle(s).
fn pin_card_corners(mutate: impl Fn(&mut SceneryObject), bl: Vec3, tr: Vec3, tl: Vec3) {
    let mut s = one_object_scenery(30.0, 0.0, 1.0); // worldSize [6,9], scale 1 ⇒ half_w 3, height 9
    mutate(&mut s.objects[0]);
    let mut e = Engine::demo_with_scenery(s).expect("a valid rotated card must build");
    e.core.position = 0.0;
    let buf = e.scenery_buffer();
    assert_eq!(buf.len(), 4 * STRIDE, "one quad");
    // project-in-shader: the buffer is WORLD-SPACE now — compare corners directly, no re-projection.
    let emitted = |i: usize| Vec3 {
        x: buf[i * STRIDE],
        y: buf[i * STRIDE + 1],
        z: buf[i * STRIDE + 2],
    };
    let near = |a: Vec3, w: Vec3| {
        (a.x - w.x).abs() < 1e-5 && (a.y - w.y).abs() < 1e-5 && (a.z - w.z).abs() < 1e-5
    };
    // quad-index-buffer Phase 5: push_quad4! emits 4 unique corners ⇒ verts 0 = BL, 2 = TR, 3 = TL.
    assert!(near(emitted(0), bl), "BL corner");
    assert!(near(emitted(2), tr), "TR corner");
    assert!(near(emitted(3), tl), "TL corner");
}

#[test]
fn pitch_90_lays_the_card_flat_forward() {
    // Pitch rotates the UP axis onto the facing (tangent): at 90° the card lies flat on the ground, its top
    // edge `height` = 9 m DOWN-ROAD (z 30 → 39), all corners at y = 0.
    pin_card_corners(
        |o| o.pitch_deg = 90.0,
        Vec3 {
            x: -3.0,
            y: 0.0,
            z: 30.0,
        }, // BL — base edge
        Vec3 {
            x: 3.0,
            y: 0.0,
            z: 39.0,
        }, // TR — top edge, 9 m forward
        Vec3 {
            x: -3.0,
            y: 0.0,
            z: 39.0,
        }, // TL
    );
}

#[test]
fn roll_90_spins_the_card_in_its_plane() {
    // Roll spins the card about its facing normal: at 90° the width goes vertical and the height horizontal
    // (right' = world-up, up' = −right). z stays 30 (roll doesn't change depth).
    pin_card_corners(
        |o| o.roll_deg = 90.0,
        Vec3 {
            x: 0.0,
            y: -3.0,
            z: 30.0,
        }, // BL
        Vec3 {
            x: -9.0,
            y: 3.0,
            z: 30.0,
        }, // TR
        Vec3 {
            x: -9.0,
            y: -3.0,
            z: 30.0,
        }, // TL
    );
}

// ── v1.4 `s` animation — the object travels along the road (fixed anchor, render moves) ───────────────

#[test]
fn s_animation_renders_the_card_at_eval_not_the_anchor() {
    // An `s` spring moves the rendered position from the anchor (30) toward 60 as the vehicle nears. At
    // position 30 the card emits AS IF a constant object sat at `eval(spring, d=0)` — the anchor 30 is only
    // the cull/sort/driver reference (no self-reference). The WIDENED cull keeps it visible even though its
    // anchor 30 sits at the near edge (without widening, `o.s ≤ w_lo` would cull it ⇒ empty buf).
    let object_s = 30.0;
    let position = 30.0;
    let s_spring = two_state(30.0, 60.0, -10.0, Preset::Gentle, 20.0, 1.0);
    let rendered_s = eval_chain(&s_spring, position - object_s); // drv = 0 ⇒ u = 0.5 ⇒ ≈ 60.8
    let mut sa = one_object_scenery(object_s, 0.0, 1.0);
    sa.objects[0].animate = Some(SceneryAnimation {
        s: Some(s_spring),
        ..Default::default()
    });
    let mut ea = Engine::demo_with_scenery(sa).expect("a valid s-animated scenery must build");
    ea.core.position = position;
    // Reference: a CONSTANT object sitting at the rendered s, same camera.
    let eb_cfg = one_object_scenery(rendered_s, 0.0, 1.0);
    let mut eb = Engine::demo_with_scenery(eb_cfg).expect("a valid constant scenery must build");
    eb.core.position = position;
    let buf = ea.scenery_buffer();
    assert_eq!(
        buf.len(),
        4 * STRIDE,
        "the moved card stays visible via the widened cull"
    );
    assert_eq!(
        buf,
        eb.scenery_buffer(),
        "s-animation renders the card at eval(s), not at the anchor"
    );
}

#[test]
fn animated_pitch_emits_as_a_constant_pitch_of_eval() {
    // A distance-driven pitchDeg spring: the animated card's emit must equal a CONSTANT card whose pitch =
    // eval(spring, d). This is the ONLY test of an animated pitch/roll — pitch_90/roll_90 exercise the
    // CONSTANT path only. A `SceneryAnimation::get` slot swap (PitchDeg ↔ RollDeg) would animate the wrong
    // axis (pitch reads None ⇒ stays 0; roll springs) and this assert_eq would fail.
    let spring = two_state(0.0, 60.0, -10.0, Preset::Gentle, 20.0, 1.0);
    let object_s = 50.0;
    let position = 45.0; // d = −5 ⇒ a mid-flight, non-trivial pitch (object visible 5 m ahead)
    let pitch = eval_chain(&spring, position - object_s);
    assert!(
        pitch.abs() > 1.0,
        "the test position must give a non-trivial pitch (got {pitch})"
    );

    let mut sa = one_object_scenery(object_s, 0.0, 1.0);
    sa.objects[0].animate = Some(SceneryAnimation {
        pitch_deg: Some(spring),
        ..Default::default()
    });
    let mut ea = Engine::demo_with_scenery(sa).expect("a valid pitch-animated scenery must build");
    ea.core.position = position;

    let mut sb = one_object_scenery(object_s, 0.0, 1.0);
    sb.objects[0].pitch_deg = pitch;
    let mut eb = Engine::demo_with_scenery(sb).expect("a valid constant-pitch scenery must build");
    eb.core.position = position;

    assert_eq!(
        ea.scenery_buffer(),
        eb.scenery_buffer(),
        "animated pitchDeg emits as a constant pitch = eval(d) (proves the get() pitch slot, not roll)"
    );
}

#[test]
fn from_parts_threads_validated_scenery_onto_the_engine() {
    // End-to-end on the deployed fixture (mirrors from_parts_threads_validated_fields): a valid config
    // builds an engine whose STORED objects are s-sorted. JsError isn't Debug under native cargo test,
    // so map Err to an explicit panic.
    let engine = match Engine::from_parts(
        POLYLINE.trim(),
        Some(ELEVATION.trim()),
        Vec::new(),
        None,
        Vec::new(),
        Some(valid_scenery()),
        None,
    ) {
        Ok(e) => e,
        Err(_) => panic!("a valid scenery config must build on the deployed fixture"),
    };
    let scenery = engine
        .scenery
        .expect("a declared scenery config must be stored on the engine");
    let ss: Vec<f32> = scenery.config.objects.iter().map(|o| o.s).collect();
    assert_eq!(
        ss,
        vec![20.0, 60.0, 100.0],
        "the engine's stored objects must be s-sorted"
    );
}

#[test]
fn two_objects_join_to_their_own_sprite_size_and_uv_cell() {
    // The per-object JOIN under test: each object reads ITS sprite's `worldSize` (the
    // `sprites.iter().find` lookup) AND its own `grid_cell_uv(obj.sprite)` rect. A single-sprite test
    // can't see a mis-join (wrong index / always-first-sprite) — this needs TWO objects with DIFFERENT
    // sprites, DIFFERENT world sizes, at DIFFERENT cells. Both on the MOCK flat straight (seg 0) so the
    // corners are known. The deployed scene rides on exactly this join (3 distinct sprites).
    let atlas = MOCK_ATLAS;
    let scenery = SceneryConfig {
        atlas,
        sprites: vec![
            Sprite {
                sprite: 1,
                world_size: [6.0, 10.0],
                cell_span: [1, 1],
            }, // cell 1 (col 1, row 0)
            Sprite {
                sprite: 2,
                world_size: [4.0, 6.0],
                cell_span: [1, 1],
            }, // cell 2 (col 0, row 1) — DIFFERENT size + cell
        ],
        objects: vec![
            SceneryObject {
                s: 20.0,
                lateral: 0.0,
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
            }, // near
            SceneryObject {
                s: 40.0,
                lateral: 0.0,
                sprite: 2,
                elevation_m: 0.0,
                scale: 1.0,
                rotation_deg: 0.0,
                pitch_deg: 0.0,
                roll_deg: 0.0,
                rotation_origin: [0.5, 0.0],
                animate: None,
                oscillate: None,
                shape: None,
            }, // far
        ],
        assets: vec![],
        placed: vec![],
    };
    let mut engine = Engine::demo_with_scenery(scenery).expect("a valid config must build");
    engine.core.position = 0.0;

    let buf = engine.scenery_buffer();
    assert_eq!(buf.len(), 8 * STRIDE, "two cards ⇒ 8 unique corners");

    // Pin ONE card (its 4 unique corners start at `base_vert`) to its EXPECTED world corner + ITS grid
    // cell — project-in-shader: the buffer is WORLD-SPACE + RAW UV now, no re-projection/÷scale needed.
    // half_w = world_size[0]/2, top = world_size[1] (scale 1, lateral 0, flat).
    let check_card = |base_vert: usize, s: f32, half_w: f32, height: f32, sprite: u16| {
        let world = |x: f32, y: f32| Vec3 { x, y, z: s };
        let emitted = |i: usize| {
            let v = &buf[(base_vert + i) * STRIDE..(base_vert + i + 1) * STRIDE];
            (v[0], v[1], v[2], v[3], v[4]) // cornerX, cornerY, cornerZ, u, v
        };
        let [u0, v0, u1, v1] = grid_cell_uv(sprite, [1, 1], &atlas);
        // quad-index-buffer Phase 5: push_quad4! ⇒ local verts 0,1,2,3 = BL,BR,TR,TL.
        let corners = [
            (0usize, -half_w, 0.0, u0, v1), // BL
            (1, half_w, 0.0, u1, v1),       // BR
            (2, half_w, height, u1, v0),    // TR
            (3, -half_w, height, u0, v0),   // TL
        ];
        for (i, x, y, eu, ev) in corners {
            let ew = world(x, y);
            let (ax, ay, az, au, av) = emitted(i);
            assert!(
                (ax - ew.x).abs() < 1e-5 && (ay - ew.y).abs() < 1e-5 && (az - ew.z).abs() < 1e-5,
                "card s={s} vert {i}: world corner must equal ITS sprite's scaled corner"
            );
            // RAW u/v checked against THIS sprite's cell — a mis-join to the other cell fails.
            assert!(
                (au - eu).abs() < 1e-4 && (av - ev).abs() < 1e-4,
                "card s={s} vert {i}: UV must be sprite {sprite}'s cell ({eu}, {ev})"
            );
        }
    };

    // cz-sort emits FAR first: s=40 (sprite 2, [4,6]) then s=20 (sprite 1, [6,10]).
    check_card(0, 40.0, 2.0, 6.0, 2); // far card: half_w 2, height 6, cell 2
    check_card(4, 20.0, 3.0, 10.0, 1); // near card: half_w 3, height 10, cell 1
}

// ── occlusion + back-to-front order on a BEND (where cz-order ≠ s-order) ─────────────────────────────

#[test]
fn cz_sort_orders_a_divergent_pair_far_first_where_reverse_s_would_fail() {
    // The test that EARNS the cz-sort over the cheaper reverse-s. On a straight, descending-cz ≡
    // descending-s, so reverse-s and cz-sort agree — `cards_emit_back_to_front_by_view_depth` cannot tell
    // them apart. On the MOCK's κ=−0.02 arc (seg 6, s∈[310,410]) the road sweeps −114° (past 90°), so
    // view-depth FOLDS: with the player at s=249, the card at s=380 is FARTHER (cz≈82) than the card at
    // s=408 (cz≈66) — the LOWER-s card is the farther one. (Found by exhaustive search: 17 494 such
    // divergent pairs exist on this track; this is the widest screen-overlapping gap.)
    //   • cz-sort  ⇒ emits s=380 (far) FIRST, then s=408 (near): correct back-to-front for the blend.
    //   • reverse-s ⇒ emits s=408 (higher s) FIRST: NEAR-over-far, the wrong composite order.
    let scenery = SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![Sprite {
            sprite: 0,
            world_size: [6.0, 8.0],
            cell_span: [1, 1],
        }],
        objects: vec![
            SceneryObject {
                s: 380.0,
                lateral: 0.0,
                sprite: 0,
                elevation_m: 0.0,
                scale: 1.0,
                rotation_deg: 0.0,
                pitch_deg: 0.0,
                roll_deg: 0.0,
                rotation_origin: [0.5, 0.0],
                animate: None,
                oscillate: None,
                shape: None,
            },
            SceneryObject {
                s: 408.0,
                lateral: 0.0,
                sprite: 0,
                elevation_m: 0.0,
                scale: 1.0,
                rotation_deg: 0.0,
                pitch_deg: 0.0,
                roll_deg: 0.0,
                rotation_origin: [0.5, 0.0],
                animate: None,
                oscillate: None,
                shape: None,
            },
        ],
        assets: vec![],
        placed: vec![],
    };
    let mut engine = Engine::demo_with_scenery(scenery).expect("a valid config must build");
    engine.core.position = 249.0;

    // Document the divergence INDEPENDENTLY: cz = (base − eye)·forward, the buffer's own depth metric.
    let cam = Camera::at(&engine.sample(engine.core.position), 0.0, CAMERA_HEIGHT);
    let cz = |s: f32| engine.sample(s).center.sub(cam.pos).dot(cam.forward);
    let (cz_lo_s, cz_hi_s) = (cz(380.0), cz(408.0));
    assert!(
        380.0 < 408.0 && cz_lo_s > cz_hi_s,
        "divergence precondition: the LOWER-s card (s=380, cz {cz_lo_s:.1}) is FARTHER than s=408 (cz {cz_hi_s:.1})",
    );

    let buf = engine.scenery_buffer();
    assert_eq!(buf.len(), 8 * STRIDE, "both cards visible ⇒ 8 unique corners");
    // project-in-shader: the buffer is world-space now — reconstruct cz via the same lightweight
    // `Camera::depth` the sort key itself uses (engine.rs emit_scenery_into), fed by the first vertex's
    // world corner of each card (BEND geometry ⇒ cornerZ alone is NOT a valid cz proxy here, unlike the
    // straight-road test above — this is exactly the case cz-sort earns its keep over reverse-s).
    let world_of = |i: usize| Vec3 {
        x: buf[i * STRIDE],
        y: buf[i * STRIDE + 1],
        z: buf[i * STRIDE + 2],
    };
    let first_cz = cam.depth(world_of(0));
    let second_cz = cam.depth(world_of(4));
    // Far-first ⇒ first_cz (the s=380 card, larger cz) > second_cz (s=408, smaller cz). reverse-s
    // would emit s=408 first ⇒ first_cz < second_cz ⇒ this assertion FAILS. So it discriminates.
    assert!(
        first_cz > second_cz,
        "cz-sort must emit the FARTHER (lower-s here) card first: first cz {first_cz} vs second {second_cz}; reverse-s would invert this",
    );
}

#[test]
fn overhead_sign_behind_crest_lifts_its_base_yet_is_occluded_while_its_top_peeks() {
    // Verifies a sign LIFTED off the road (lateral 0, elevation = OVERHEAD_CLEARANCE_M) behind a crest
    // still has its LOWER span occluded by the road (a nearer road fragment shares its screen column)
    // while its top clears the silhouette (peeks onto sky) — the overhead-gantry case (RFC ST4 item 14).
    // A 5.5 m lift only sits behind the road on a STEEP crest — a gentle one floats the base above it (the
    // numerically-verified reason a small crest doesn't occlude an overhead sign at all). Analytic crest,
    // slope 0.5 (peak y=10 at s=20): base lifts to y=10.5 (occluded), top to y=18.5 (peeks).
    let road_y = |s: f32| {
        if s <= 20.0 {
            0.5 * s
        } else {
            10.0 - 0.5 * (s - 20.0)
        }
    };
    let center = |s: f32| Vec3 {
        x: 0.0,
        y: road_y(s),
        z: s,
    };
    let cam = Camera {
        pos: Vec3 {
            x: 0.0,
            y: road_y(0.0) + CAMERA_HEIGHT,
            z: 0.0,
        },
        forward: Vec3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        },
        aspect: 1.0, // aspect-ratio-correction: 1.0 = no-op ⇒ this camera projects byte-identically
    };

    let sign_s = 30.0_f32;
    let base_y = road_y(sign_s) + OVERHEAD_CLEARANCE_M; // the LIFTED base (drive under it): 5 + 5.5 = 10.5
    let top_y = base_y + 8.0; // a tall gantry: top at 18.5
    let (base_ndc_x, base_ndc_y, base_scale) = cam
        .project(Vec3 {
            x: 0.0,
            y: base_y,
            z: sign_s,
        })
        .expect("base in front");
    let (_, top_ndc_y, _) = cam
        .project(Vec3 {
            x: 0.0,
            y: top_y,
            z: sign_s,
        })
        .expect("top in front");
    assert!(
        base_ndc_x.abs() < 1e-6,
        "a lateral-0 sign is on screen column 0"
    );

    // ── Lower span OCCLUDED: a NEARER rising-road fragment shares the lifted base's screen column
    // (overlap AND depth order, not order alone — feedback_verify_review_finding_before_fixing). ────────
    let mut occluder: Option<(f32, f32)> = None;
    let mut s = 0.5_f32;
    while s < 20.0 {
        let (ndc_x, ndc_y, scale) = cam.project(center(s)).expect("rising road in front");
        debug_assert!(ndc_x.abs() < 1e-6);
        if (ndc_y - base_ndc_y).abs() < 1e-3 && scale > base_scale {
            occluder = Some((s, scale));
            break;
        }
        s += 0.05;
    }
    let (occ_s, occ_scale) = occluder.expect(
        "a nearer rising-road fragment must cover the lifted base's row (overlap AND depth order)",
    );
    assert!(
        occ_s < sign_s,
        "the occluder ({occ_s}) is nearer than the sign ({sign_s})"
    );
    assert!(
        occ_scale > base_scale,
        "occluder scale {occ_scale} > base {base_scale} ⇒ wins LEQUAL"
    );

    // ── Top PEEKS: it projects ABOVE the whole road silhouette ⇒ no nearer road covers it (it draws
    // onto the fresh sky — survives the overpaint, since the sprite pass runs LAST). ───────────────────
    let mut horizon = f32::NEG_INFINITY;
    let mut s = 0.5_f32;
    while s <= 60.0 {
        let (_, ndc_y, _) = cam.project(center(s)).expect("road in front");
        horizon = horizon.max(ndc_y);
        s += 0.5;
    }
    assert!(
        top_ndc_y > horizon,
        "the sign's top (ndc_y {top_ndc_y}) must clear the crest silhouette ({horizon}) ⇒ it peeks onto sky",
    );
    assert!(
        base_ndc_y < horizon,
        "sanity: the lifted base ({base_ndc_y}) sits BELOW the crest silhouette ({horizon}) — else nothing occludes it",
    );
}

// ── zero-copy production seam (the field `fill_field_buffer` twin) ───────────────────────────────────

#[test]
fn fill_scenery_buffer_is_byte_identical_to_scenery_buffer_and_fits_the_store() {
    // The production refill path (`refill_scenery` → `fill_scenery_and_view`) must emit EXACTLY what the
    // pure cargo seam emits — both run the single shared `emit_scenery_into`, so they are byte-identical
    // by construction; this pins it. And the emitted float count must never exceed the store `set_scenery`
    // sized (`N_objects · 6 · 5`), the invariant the `fill_scenery_and_view` `unsafe` view rests on.
    let mut engine = Engine::demo_with_scenery(one_object_scenery(30.0, 0.0, 2.0))
        .expect("a valid MOCK-track scenery config must build");
    engine.core.position = 0.0;

    let reference = engine.scenery_buffer(); // the pure &self producer
    let n = engine.fill_scenery_buffer(); // refill the reused vbuf; returns the float count
    assert_eq!(
        n,
        reference.len(),
        "the reused buffer holds the same float count"
    );
    assert_eq!(
        &engine.scenery.as_ref().unwrap().vbuf[..n],
        &reference[..],
        "zero-copy refill must be byte-identical to the pure emit (one shared emit_scenery_into)"
    );
    let store_floats = engine.max_scenery_draw_bytes() / 4; // the public store-size getter (the field idiom)
    assert!(
        n <= store_floats,
        "emit ({n} floats) must fit the store sized at construction ({store_floats})"
    );
    assert_eq!(
        store_floats,
        4 * STRIDE,
        "one object ⇒ 1·6·5 worst-case floats"
    );
}

// ── grid atlas → UV (engine-scenery-objects.v1 §4) ──────────────────────────────────────────────────

#[test]
fn grid_cell_uv_insets_half_a_texel() {
    // 8×8 / 256² atlas ⇒ 32-texel cells. Cell 0 = top-left; each edge of its UV rect insets ½ texel.
    let atlas = AtlasGrid {
        cols: 8,
        rows: 8,
        px_width: 256,
        px_height: 256,
    };
    let eps = 1e-6;

    let [u0, v0, u1, v1] = grid_cell_uv(0, [1, 1], &atlas);
    assert!((u0 - 0.5 / 256.0).abs() < eps, "u0 = left edge + ½ texel");
    assert!((v0 - 0.5 / 256.0).abs() < eps, "v0 = top edge + ½ texel");
    assert!(
        (u1 - 31.5 / 256.0).abs() < eps,
        "u1 = cell-right (32nd texel) − ½ texel"
    );
    assert!(
        (v1 - 31.5 / 256.0).abs() < eps,
        "v1 = cell-bottom − ½ texel"
    );
    // Strictly inside cell 0's [0, 32/256] ⇒ NEAREST can never reach a neighbour cell's edge texel.
    assert!(
        u0 > 0.0 && u1 < 32.0 / 256.0,
        "the inset rect is strictly inside the cell"
    );

    // Cell 9 = col 1 (9 % 8), row 1 (9 / 8): both ranges shift one whole 32-texel cell.
    let [u0b, v0b, u1b, v1b] = grid_cell_uv(9, [1, 1], &atlas);
    assert!(
        (u0b - 32.5 / 256.0).abs() < eps,
        "col 1 starts one cell right"
    );
    assert!((u1b - 63.5 / 256.0).abs() < eps);
    assert!(
        (v0b - 32.5 / 256.0).abs() < eps,
        "row 1 starts one cell down"
    );
    assert!((v1b - 63.5 / 256.0).abs() < eps);

    // Non-square atlas: a 4×2 grid on a 128×64 sheet ⇒ 32×32 cells; the inset uses EACH axis's px.
    let rect = AtlasGrid {
        cols: 4,
        rows: 2,
        px_width: 128,
        px_height: 64,
    };
    let [u0c, v0c, u1c, v1c] = grid_cell_uv(0, [1, 1], &rect);
    assert!(
        (u0c - 0.5 / 128.0).abs() < eps && (u1c - 31.5 / 128.0).abs() < eps,
        "x inset uses px_width"
    );
    assert!(
        (v0c - 0.5 / 64.0).abs() < eps && (v1c - 31.5 / 64.0).abs() < eps,
        "y inset uses px_height"
    );
}

// ── v1.2 multi-cell sprites — cellSpan block UV + O7 (scenery-atlas-cells) ───────────────────────────

#[test]
fn cellspan_1x1_is_byte_identical_to_single_cell_uv() {
    // guarantee 11: cellSpan [1, 1] (the default) reproduces the single-cell UV rect BYTE-for-byte — the
    // (col + span) generalization collapses to (col + 1). Pinned across every cell of an 8×8/256² square
    // AND a non-square 4×2/128×64 (so a span_cols↔span_rows axis swap would redden it), against the pre-v1.2
    // formula inlined here as the oracle.
    for atlas in [
        AtlasGrid {
            cols: 8,
            rows: 8,
            px_width: 256,
            px_height: 256,
        },
        AtlasGrid {
            cols: 4,
            rows: 2,
            px_width: 128,
            px_height: 64,
        },
    ] {
        for sprite in 0..(atlas.cols * atlas.rows) as u16 {
            let col = u32::from(sprite) % atlas.cols;
            let row = u32::from(sprite) / atlas.cols;
            let cx = atlas.px_width / atlas.cols;
            let cy = atlas.px_height / atlas.rows;
            let (pw, ph) = (atlas.px_width as f32, atlas.px_height as f32);
            let single = [
                ((col * cx) as f32 + 0.5) / pw,
                ((row * cy) as f32 + 0.5) / ph,
                (((col + 1) * cx) as f32 - 0.5) / pw,
                (((row + 1) * cy) as f32 - 0.5) / ph,
            ];
            assert_eq!(
                grid_cell_uv(sprite, [1, 1], &atlas),
                single,
                "cellSpan [1,1] at sprite {sprite} must equal the single-cell rect byte-for-byte"
            );
        }
    }
}

#[test]
fn multicell_uv_insets_the_block_outer_edges_only() {
    // A 2×2 block from sprite 5 = (col 1, row 1) on a 4×4/256² atlas (64-texel cells). Its UV is the block's
    // OUTER rect: u0/v0 = the TOP-LEFT cell's (5) inset outer edge; u1/v1 = the BOTTOM-RIGHT cell's (10)
    // inset outer edge. The INTERIOR joins the block spans (the col-2 / row-2 boundaries) must NOT be inset —
    // else a seam-stripe. Asserted on BOTH axes (u AND v), not just one (advisor #2).
    let atlas = AtlasGrid {
        cols: 4,
        rows: 4,
        px_width: 256,
        px_height: 256,
    };
    let block = grid_cell_uv(5, [2, 2], &atlas); // [u0, v0, u1, v1]
    let tl = grid_cell_uv(5, [1, 1], &atlas); // the block's top-left cell
    let br = grid_cell_uv(10, [1, 1], &atlas); // the block's bottom-right cell (col 2, row 2)

    assert_eq!(
        [block[0], block[1]],
        [tl[0], tl[1]],
        "block u0/v0 = the top-left cell's inset outer edges"
    );
    assert_eq!(
        [block[2], block[3]],
        [br[2], br[3]],
        "block u1/v1 = the bottom-right cell's inset outer edges"
    );
    // The interior is NOT inset: were it, the block's right/bottom would equal the TOP-LEFT cell's inset
    // right/bottom (the seam-stripe). They must DIFFER — on both axes.
    assert_ne!(
        block[2], tl[2],
        "the interior vertical join must NOT be inset (u)"
    );
    assert_ne!(
        block[3], tl[3],
        "the interior horizontal join must NOT be inset (v)"
    );
    // Concrete (64-texel cells): u0 = (1·64 + ½)/256, u1 = (3·64 − ½)/256 — past the interior join at 128.
    let eps = 1e-6;
    assert!(
        (block[0] - 64.5 / 256.0).abs() < eps,
        "u0 = block left inset"
    );
    assert!(
        (block[2] - 191.5 / 256.0).abs() < eps,
        "u1 = block right inset, past the interior join at 128"
    );
}

#[test]
fn validate_scenery_accepts_a_fitting_cellspan_block() {
    // O7 accept: a cellSpan block that fits the grid passes. sprite 0 (col 0, row 0) + [2, 2] on a 4×4 grid
    // fits (0 + 2 ≤ 4); an object joins it so the whole config is well-formed end to end.
    let scenery = SceneryConfig {
        atlas: AtlasGrid {
            cols: 4,
            rows: 4,
            px_width: 256,
            px_height: 256,
        },
        sprites: vec![Sprite {
            sprite: 0,
            world_size: [12.0, 8.0],
            cell_span: [2, 2],
        }],
        objects: vec![SceneryObject {
            s: 50.0,
            lateral: 0.0,
            sprite: 0,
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
    };
    assert!(
        validate_scenery(scenery, 5000.0).is_ok(),
        "a cellSpan block that fits the grid passes O7"
    );
}
