//! FACT pins for the scenery SHAPE channel (engine-scenery-objects v1.6-draft, scenery-shape-equation
//! P2 gate): (f) the identity-trick rainbow — a parametric pair reads ONE `t`, pointwise — · (g) the
//! heart against its in-test oracle · (h) a shaped object never perturbs its unshaped neighbour ·
//! (i) a shaped `lateral` feeds the cz-sort on the divergent bend · (j) a shaped `s` widens the cull ·
//! (k) time-`t` arm/hold/re-trigger across update/seek · (l) the `loop` wrap, park, and scrub-exact
//! pins · the O10 validation table. The workhorse oracle is the CONTROL-ENGINE byte-equality idiom
//! (the `animated_lateral_feeds_the_emit_and_sort` pattern): a shaped engine must emit byte-for-byte
//! what a constant engine emits at the resolved values — projection math never re-derived by hand.

// The authored fixture range `[0, 6.2832]` mirrors the RFC's user-typed decimal (an author writes a
// rounded constant into the config string) — it is NOT a stand-in for the exact `f32::consts::TAU`.
#![allow(clippy::approx_constant)]

use wasm_engine::expr::{eval_expr, parse};
use wasm_engine::{
    AtlasGrid, Driver, EngineTestExt, Oscillation, PropertyAnimation, SCENERY_FLOATS_PER_VERTEX,
    SceneryAnimation, SceneryConfig, SceneryError, SceneryObject, SceneryOscillation, SceneryShape,
    ShapeBinding, ShapeParam, ShapeVar, Sprite, Waveform, validate_scenery,
};
use wasm_engine::{Engine, KEYFRAMES_MAX, Keyframe, Preset};

const STRIDE: usize = SCENERY_FLOATS_PER_VERTEX;

const MOCK_ATLAS: AtlasGrid = AtlasGrid {
    cols: 2,
    rows: 2,
    px_width: 64,
    px_height: 64,
};

/// One plain object (the scenery_test `one_object_scenery` baseline constants).
fn base_object(s: f32) -> SceneryObject {
    SceneryObject {
        s,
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
    }
}

fn scenery_with(objects: Vec<SceneryObject>) -> SceneryConfig {
    SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![Sprite {
            sprite: 1,
            world_size: [6.0, 9.0],
            cell_span: [1, 1],
        }],
        objects,
        assets: vec![],
        placed: vec![],
    }
}

/// A compiled binding — the native-test twin of the decode boundary (parse runs here in the test).
fn bind(x: ShapeVar, expr: &str) -> ShapeBinding {
    ShapeBinding {
        x,
        program: parse(expr).expect("test expr must parse"),
    }
}

/// A distance-driven `t` track (the default driver — `t` advances with the player's position).
fn t_dist(range: [f32; 2], at: f32, over: f32, looped: bool) -> ShapeParam {
    ShapeParam {
        range,
        driver: Driver::Distance,
        at,
        over,
        looped,
    }
}

/// The in-test `t` oracle — the SAME operations `resolve_shape_t` runs, so the value is bit-exact.
fn t_of(p: f32, obj_s: f32, param: &ShapeParam) -> f32 {
    let raw = (p - obj_s - param.at) / param.over;
    let u = if raw <= 0.0 {
        0.0
    } else if param.looped {
        raw.rem_euclid(1.0)
    } else {
        raw.min(1.0)
    };
    param.range[0] + u * (param.range[1] - param.range[0])
}

// ── (f) the identity-trick rainbow: a parametric pair reads ONE t, pointwise ─────────────────────────

/// `lateral = t` + `elevationM = 9 − 0.25t²` over `[−6, 6]`: at EVERY sampled position the emitted
/// card is byte-identical to a constant card at `(t, f(t))` for the SAME resolved `t` — both bindings
/// read the one memoized track value (guarantee 13), so the point sits ON the authored curve, exactly.
#[test]
fn rainbow_parametric_pair_reads_one_t_pointwise() {
    let param = t_dist([-6.0, 6.0], -40.0, 40.0, false);
    let lat_prog = parse("t").unwrap();
    let elev_prog = parse("9 - 0.25*t^2").unwrap();
    for position in [30.0_f32, 40.0, 50.0] {
        // u = (position − 20)/40 ∈ {0.25, 0.5, 0.75} ⇒ t ∈ {−3, 0, +3}, all exact in f32.
        let t = t_of(position, 60.0, &param);
        let (lat, elev) = (eval_expr(&lat_prog, t), eval_expr(&elev_prog, t));
        // the human-readable curve relation (the identity pair really is y = f(x)):
        assert!(
            (elev - (9.0 - 0.25 * lat * lat)).abs() < 1e-4,
            "off the curve at t = {t}"
        );

        let mut shaped = base_object(60.0);
        shaped.shape = Some(SceneryShape {
            t: Some(param),
            lateral: Some(bind(ShapeVar::T, "t")),
            elevation_m: Some(bind(ShapeVar::T, "9 - 0.25*t^2")),
            ..Default::default()
        });
        let mut ea = Engine::demo_with_scenery(scenery_with(vec![shaped])).unwrap();
        ea.core.position = position;

        let mut control = base_object(60.0);
        control.lateral = lat;
        control.elevation_m = elev;
        let mut eb = Engine::demo_with_scenery(scenery_with(vec![control])).unwrap();
        eb.core.position = position;

        let buf = ea.scenery_buffer();
        assert_eq!(
            buf.len(),
            4 * STRIDE,
            "the card must be visible at {position}"
        );
        assert_eq!(
            buf,
            eb.scenery_buffer(),
            "shaped pair must equal the constant card at t = {t}"
        );
    }
}

// ── (g) the heart, against its in-test parametric oracle ─────────────────────────────────────────────

/// The §Context heart (scaled ×0.4, lifted +8 m) at three sweep points. The emit is byte-identical to
/// the constant card at the resolved `(x(t), y(t))`, and those constants match the closed-form oracle
/// computed HERE (t = 0 → (0, 10) top dip · π/2 → (6.4, 9.6) · π → (0, 1.2) bottom tip).
#[test]
fn heart_traces_its_parametric_oracle() {
    let param = t_dist([0.0, 6.2832], -40.0, 40.0, false);
    let x_expr = "0.4 * 16*sin(t)^3";
    let y_expr = "0.4*(13*cos(t) - 5*cos(2t) - 2*cos(3t) - cos(4t)) + 8";
    let (x_prog, y_prog) = (parse(x_expr).unwrap(), parse(y_expr).unwrap());
    // (position, closed-form oracle lateral, oracle elevation) — u ∈ {0, .25, .5} ⇒ t ∈ {0, ~π/2, ~π}
    let cases = [
        (20.0_f32, 0.0_f32, 10.0_f32),
        (30.0, 6.4, 9.6),
        (40.0, 0.0, 1.2),
    ];
    for (position, oracle_lat, oracle_elev) in cases {
        let t = t_of(position, 60.0, &param);
        let (lat, elev) = (eval_expr(&x_prog, t), eval_expr(&y_prog, t));
        assert!(
            (lat - oracle_lat).abs() < 2e-3,
            "x({t}) = {lat}, oracle {oracle_lat}"
        );
        assert!(
            (elev - oracle_elev).abs() < 2e-3,
            "y({t}) = {elev}, oracle {oracle_elev}"
        );

        let mut shaped = base_object(60.0);
        shaped.shape = Some(SceneryShape {
            t: Some(param),
            lateral: Some(bind(ShapeVar::T, x_expr)),
            elevation_m: Some(bind(ShapeVar::T, y_expr)),
            ..Default::default()
        });
        let mut ea = Engine::demo_with_scenery(scenery_with(vec![shaped])).unwrap();
        ea.core.position = position;

        let mut control = base_object(60.0);
        control.lateral = lat;
        control.elevation_m = elev;
        let mut eb = Engine::demo_with_scenery(scenery_with(vec![control])).unwrap();
        eb.core.position = position;

        let buf = ea.scenery_buffer();
        assert_eq!(
            buf.len(),
            4 * STRIDE,
            "the card must be visible at {position}"
        );
        assert_eq!(
            buf,
            eb.scenery_buffer(),
            "heart point at t = {t} must equal its constant card"
        );
    }
}

// ── (h) a shaped object never perturbs its unshaped neighbour ────────────────────────────────────────

/// Two objects, one shaped (a `position`-sourced elevation) — the WHOLE buffer, neighbour included,
/// is byte-identical to the constant control. The absent-`shape` ⇒ byte-identical-baseline guarantee
/// (6.1/13) is discharged by the pre-existing suite running green with `shape: None` fixtures — and
/// that discharge is ABSOLUTE, not control-vs-control: it includes independent-oracle pins whose
/// expected bytes never pass through the refactored resolve path (scenery_test's corner pin computes
/// expectations from `Camera::project` first principles; the keyframes-session GOLDEN emit literals
/// were frozen BEFORE this change), so a drift on the unshaped path could not hide in shared code.
#[test]
fn shaped_object_leaves_the_unshaped_neighbour_byte_identical() {
    let position = 10.0;
    let prog = parse("0.01*s").unwrap();
    let elev = eval_expr(&prog, position); // the position source reads the vehicle arc-length raw

    let mut shaped = base_object(40.0);
    shaped.shape = Some(SceneryShape {
        elevation_m: Some(bind(ShapeVar::Position, "0.01*s")),
        ..Default::default()
    });
    let mut ea = Engine::demo_with_scenery(scenery_with(vec![shaped, base_object(80.0)])).unwrap();
    ea.core.position = position;

    let mut control = base_object(40.0);
    control.elevation_m = elev;
    let mut eb = Engine::demo_with_scenery(scenery_with(vec![control, base_object(80.0)])).unwrap();
    eb.core.position = position;

    let buf = ea.scenery_buffer();
    assert_eq!(buf.len(), 8 * STRIDE, "both cards must be visible");
    assert_eq!(
        buf,
        eb.scenery_buffer(),
        "the unshaped neighbour must be untouched, byte-for-byte"
    );
}

// ── (i) a shaped lateral feeds the cz-sort (the divergent bend, where cz-order ≠ s-order) ────────────

/// On the MOCK bend the cz-sort test's geometry (player 249; cards at s = 380 / 408) makes view-depth
/// FOLD — the sort pass must read the RESOLVED lateral. Byte-equality against the constant control
/// proves both passes (sort key + card build) read the shaped value.
#[test]
fn shaped_lateral_feeds_the_emit_and_cz_sort() {
    let position = 249.0;
    let prog = parse("s/100").unwrap();
    let lat = eval_expr(&prog, position); // 2.49

    let mut shaped = base_object(380.0);
    shaped.shape = Some(SceneryShape {
        lateral: Some(bind(ShapeVar::Position, "s/100")),
        ..Default::default()
    });
    let mut ea = Engine::demo_with_scenery(scenery_with(vec![shaped, base_object(408.0)])).unwrap();
    ea.core.position = position;

    let mut control = base_object(380.0);
    control.lateral = lat;
    let mut eb =
        Engine::demo_with_scenery(scenery_with(vec![control, base_object(408.0)])).unwrap();
    eb.core.position = position;

    let buf = ea.scenery_buffer();
    assert_eq!(buf.len(), 8 * STRIDE, "both bend cards must be visible");
    assert_eq!(
        buf,
        eb.scenery_buffer(),
        "shaped lateral must sort + emit as its constant control"
    );
}

// ── (j) a shaped `s` renders off its anchor and the widened cull keeps it visible ───────────────────

/// The v1.4 anchor model, reused: the authored `s` (30) sits AT the near edge — without the widening,
/// `o.s ≤ w_lo` culls it — while the shaped `s` (position-sourced `s + 30` ⇒ rendered 60) moves the
/// card INTO view. Byte-identical to a constant card sitting at the rendered s.
#[test]
fn shaped_s_renders_at_f_and_the_widened_cull_keeps_it() {
    let position = 30.0;
    let prog = parse("s + 30").unwrap();
    let rendered_s = eval_expr(&prog, position); // 60

    let mut shaped = base_object(30.0);
    shaped.shape = Some(SceneryShape {
        s: Some(bind(ShapeVar::Position, "s + 30")),
        ..Default::default()
    });
    let mut ea = Engine::demo_with_scenery(scenery_with(vec![shaped])).unwrap();
    ea.core.position = position;

    let mut eb = Engine::demo_with_scenery(scenery_with(vec![base_object(rendered_s)])).unwrap();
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
        "shaped s renders the card at f(position), not the anchor"
    );
}

// ── (k) time-driven t: arm on approach, advance at a standstill, reconcile across seek ──────────────

/// The v1.3 trigger-store pattern, verbatim, on the track's ONE added slot: level-triggered arm when
/// `d ≥ at`; the sweep then paces on the WALL CLOCK (advances at a standstill — the 6.2 carve-out);
/// `seek` back before the trigger REWINDS it (parked at t0), crossing back in RE-ARMS at the current
/// clock. Values are pinned by control-engine byte-equality at each step (elevation = t, identity).
#[test]
fn time_t_arms_advances_while_stopped_and_reconciles_on_seek() {
    let param = ShapeParam {
        range: [0.0, 10.0],
        driver: Driver::Time,
        at: -60.0,
        over: 2.0,
        looped: false,
    };
    let mut shaped = base_object(100.0);
    shaped.shape = Some(SceneryShape {
        t: Some(param),
        elevation_m: Some(bind(ShapeVar::T, "t")),
        ..Default::default()
    });
    let mut e = Engine::demo_with_scenery(scenery_with(vec![shaped])).unwrap();

    let control_at = |elev: f32, position: f32| {
        let mut c = base_object(100.0);
        c.elevation_m = elev;
        let mut eb = Engine::demo_with_scenery(scenery_with(vec![c])).unwrap();
        eb.core.position = position;
        eb.scenery_buffer()
    };

    // drive to d = −60 (the arm threshold): the playhead stands at 40, and the first playing tick
    // arms it, at its own clock.
    e.core.position = 40.0;
    e.update(5.0); // time → 5; d = −60 ⇒ arms at τ = 5.0
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[0].shape_t,
        Some(5.0),
        "arms exactly when d reaches at"
    );
    // one more second: position 48, time 6 ⇒ raw = (6−5)/2 = 0.5 ⇒ t = 5.
    e.core.position = 48.0;
    e.update(1.0);
    assert_eq!(
        e.scenery_buffer(),
        control_at(5.0, 48.0),
        "t sweeps on the clock after arming"
    );
    // the playhead holds (update has no integrator): +2 s ⇒ raw = 1.5 ⇒ one-shot holds t1 = 10.
    e.update(2.0);
    assert_eq!(
        e.scenery_buffer(),
        control_at(10.0, 48.0),
        "time-t advances while stopped; holds t1"
    );
    // seek BACK before the trigger: d = −70 < −60 ⇒ the slot rewinds ⇒ parked at t0.
    e.seek(30.0);
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[0].shape_t,
        None,
        "seek before the trigger un-arms the track"
    );
    assert_eq!(
        e.scenery_buffer(),
        control_at(0.0, 30.0),
        "un-armed ⇒ parked at t0"
    );
    // seek forward across the trigger: re-arms at the CURRENT clock (8 s) — the owned re-trigger cost.
    e.seek(48.0);
    assert_eq!(
        e.scenery.as_ref().unwrap().triggers[0].shape_t,
        Some(8.0),
        "crossing in via seek re-arms at now"
    );
    e.update(1.0); // the playhead holds: position stays 48, time 9 ⇒ raw = 0.5 ⇒ t = 5 again
    assert_eq!(
        e.scenery_buffer(),
        control_at(5.0, 48.0),
        "the re-armed sweep replays from t0"
    );
}

// ── (l) loop: the rem_euclid wrap, the pre-trigger park, and scrub-exactness ─────────────────────────

/// Two objects IDENTICAL except their `at` differs by exactly `over` (32 m): raw and raw + 1. With
/// `loop: true` the wrap makes their `t` bit-equal, so their 6-vert blocks in ONE frame (same s, same
/// camera) are byte-identical.
#[test]
fn loop_wraps_byte_identically_at_raw_plus_one() {
    let make = |at: f32| {
        let mut o = base_object(60.0);
        o.shape = Some(SceneryShape {
            t: Some(t_dist([0.0, 10.0], at, 32.0, true)),
            elevation_m: Some(bind(ShapeVar::T, "t")),
            ..Default::default()
        });
        o
    };
    // position 28: raw_a = (28−60+40)/32 = 0.25 · raw_b = (28−60+72)/32 = 1.25 → rem_euclid → 0.25
    let mut e = Engine::demo_with_scenery(scenery_with(vec![make(-40.0), make(-72.0)])).unwrap();
    e.core.position = 28.0;
    let buf = e.scenery_buffer();
    assert_eq!(buf.len(), 8 * STRIDE, "both cards must be visible");
    assert_eq!(
        buf[..4 * STRIDE],
        buf[4 * STRIDE..],
        "raw and raw + 1 must wrap to the SAME t ⇒ byte-identical cards"
    );
}

/// Before the trigger a looped track is PARKED at t0 (raw ≤ 0 short-circuits ahead of the wrap — a
/// bare rem_euclid would wrap a negative raw into (0, 1) and start the curve early).
#[test]
fn loop_parks_at_t0_before_the_trigger() {
    let mut shaped = base_object(60.0);
    shaped.shape = Some(SceneryShape {
        t: Some(t_dist([0.0, 10.0], -8.0, 32.0, true)),
        elevation_m: Some(bind(ShapeVar::T, "t")),
        ..Default::default()
    });
    let mut ea = Engine::demo_with_scenery(scenery_with(vec![shaped])).unwrap();
    ea.core.position = 28.0; // raw = (28 − 60 + 8)/32 = −0.75 < 0 ⇒ parked
    let mut control = base_object(60.0);
    control.elevation_m = 0.0; // f(t0) = t0 = 0
    let mut eb = Engine::demo_with_scenery(scenery_with(vec![control])).unwrap();
    eb.core.position = 28.0;
    let buf = ea.scenery_buffer();
    assert_eq!(buf.len(), 4 * STRIDE);
    assert_eq!(
        buf,
        eb.scenery_buffer(),
        "a looped track before its trigger parks at t0"
    );
}

/// A distance-driven loop is a PURE function of `position` — scrubbing away (through updates that also
/// advance the clock) and seeking back reproduces the frame byte-for-byte (contract 6.2).
#[test]
fn distance_loop_is_scrub_exact() {
    let mut shaped = base_object(60.0);
    shaped.shape = Some(SceneryShape {
        t: Some(t_dist([0.0, 10.0], -40.0, 32.0, true)),
        elevation_m: Some(bind(ShapeVar::T, "t")),
        lateral: Some(bind(ShapeVar::T, "t - 5")),
        ..Default::default()
    });
    let mut e = Engine::demo_with_scenery(scenery_with(vec![shaped])).unwrap();
    e.seek(28.0);
    let before = e.scenery_buffer();
    assert_eq!(before.len(), 4 * STRIDE);
    e.update(3.0); // drive away — position AND clock both advance
    e.seek(95.0);
    e.update(1.5);
    e.seek(28.0); // …and back
    assert_eq!(
        e.scenery_buffer(),
        before,
        "distance-t is pure in position: scrub-exact"
    );
}

// ── O10 — the validation table (native seam: validate_scenery → SceneryError::Shape) ────────────────

fn shaped_cfg(shape: SceneryShape) -> SceneryConfig {
    let mut o = base_object(50.0);
    o.shape = Some(shape);
    scenery_with(vec![o])
}

const LEN: f32 = 500.0;

/// Spelling must MATCH the declared source (OQ4 strict): position ⇒ `s`, t-track ⇒ `t`; `x` is
/// sourceless in v1 (it returns with the reserved coupling). A constant expression binds anywhere.
#[test]
fn o10_rejects_source_mismatched_spelling() {
    // a position binding spelled `t`
    let cfg = shaped_cfg(SceneryShape {
        elevation_m: Some(bind(ShapeVar::Position, "2t")),
        ..Default::default()
    });
    assert_eq!(validate_scenery(cfg, LEN), Err(SceneryError::Shape));
    // a t binding spelled `s`
    let cfg = shaped_cfg(SceneryShape {
        t: Some(t_dist([0.0, 1.0], 0.0, 10.0, false)),
        lateral: Some(bind(ShapeVar::T, "s + 1")),
        ..Default::default()
    });
    assert_eq!(validate_scenery(cfg, LEN), Err(SceneryError::Shape));
    // the sourceless `x` spelling on either source
    let cfg = shaped_cfg(SceneryShape {
        t: Some(t_dist([0.0, 1.0], 0.0, 10.0, false)),
        lateral: Some(bind(ShapeVar::T, "x^2")),
        ..Default::default()
    });
    assert_eq!(validate_scenery(cfg, LEN), Err(SceneryError::Shape));
    // a CONSTANT expr records no spelling ⇒ legal on any source
    let cfg = shaped_cfg(SceneryShape {
        elevation_m: Some(bind(ShapeVar::Position, "3 + pi")),
        ..Default::default()
    });
    assert!(validate_scenery(cfg, LEN).is_ok());
}

/// A shaped prop is single-channel: its own spring OR its own LFO alongside the shape is rejected
/// (other props on the same object stay free).
#[test]
fn o10_rejects_single_channel_violations() {
    let spring = || {
        let mut kf = [Keyframe {
            at: 0.0,
            value: 0.0,
        }; KEYFRAMES_MAX];
        kf[0] = Keyframe {
            at: -15.0,
            value: 3.0,
        };
        PropertyAnimation {
            driver: Driver::Distance,
            from: 0.0,
            keyframes: kf,
            n: 1,
            preset: Preset::Gentle,
            response_distance: 15.0,
            response_duration: 1.0,
            boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
        }
    };
    let osc = Oscillation {
        waveform: Waveform::Sine,
        amplitude: 1.0,
        period: 2.0,
        phase: 0.0,
    };
    let shape = || SceneryShape {
        lateral: Some(bind(ShapeVar::Position, "s/10")),
        ..Default::default()
    };
    // shaped lateral + animate.lateral ⇒ reject
    let mut cfg = shaped_cfg(shape());
    cfg.objects[0].animate = Some(SceneryAnimation {
        lateral: Some(spring()),
        ..Default::default()
    });
    assert_eq!(validate_scenery(cfg, LEN), Err(SceneryError::Shape));
    // shaped lateral + oscillate.lateral ⇒ reject
    let mut cfg = shaped_cfg(shape());
    cfg.objects[0].oscillate = Some(SceneryOscillation {
        lateral: Some(osc),
        ..Default::default()
    });
    assert_eq!(validate_scenery(cfg, LEN), Err(SceneryError::Shape));
    // a spring/LFO on a DIFFERENT prop composes freely beside the shape
    let mut cfg = shaped_cfg(shape());
    cfg.objects[0].animate = Some(SceneryAnimation {
        rotation_deg: Some(spring()),
        ..Default::default()
    });
    cfg.objects[0].oscillate = Some(SceneryOscillation {
        elevation_m: Some(osc),
        ..Default::default()
    });
    assert!(validate_scenery(cfg, LEN).is_ok());
}

/// The `t` spec and the `x:"t"` bindings must PAIR: either alone is dead / dangling config.
#[test]
fn o10_rejects_unpaired_t() {
    // a t spec with no consumer
    let cfg = shaped_cfg(SceneryShape {
        t: Some(t_dist([0.0, 1.0], 0.0, 10.0, false)),
        elevation_m: Some(bind(ShapeVar::Position, "s/10")),
        ..Default::default()
    });
    assert_eq!(validate_scenery(cfg, LEN), Err(SceneryError::Shape));
    // an x:"t" binding with no t spec
    let cfg = shaped_cfg(SceneryShape {
        lateral: Some(bind(ShapeVar::T, "sin(t)")),
        ..Default::default()
    });
    assert_eq!(validate_scenery(cfg, LEN), Err(SceneryError::Shape));
    // an all-None shape object is a harmless no-op (the empty `animate` precedent)
    assert!(validate_scenery(shaped_cfg(SceneryShape::default()), LEN).is_ok());
}

/// The ShapeParam numeric domain: finite range with t0 < t1, finite `at`, positive finite `over` —
/// each would otherwise poison `resolve_shape_t` into NaN (a silent garble — §7 fail-loud).
#[test]
fn o10_rejects_bad_t_spec_numerics() {
    let with_param = |param: ShapeParam| {
        shaped_cfg(SceneryShape {
            t: Some(param),
            elevation_m: Some(bind(ShapeVar::T, "t")),
            ..Default::default()
        })
    };
    for bad in [
        t_dist([2.0, 2.0], 0.0, 10.0, false), // t0 ≥ t1 (degenerate)
        t_dist([3.0, 1.0], 0.0, 10.0, false), // t0 > t1 (reversed)
        t_dist([f32::NAN, 1.0], 0.0, 10.0, false), // NaN range
        t_dist([0.0, f32::INFINITY], 0.0, 10.0, false), // ∞ range
        t_dist([0.0, 1.0], f32::NAN, 10.0, false), // NaN at
        t_dist([0.0, 1.0], 0.0, 0.0, false),  // over = 0 (the divide guard)
        t_dist([0.0, 1.0], 0.0, -5.0, false), // over < 0
        t_dist([0.0, 1.0], 0.0, f32::INFINITY, false), // over = ∞
    ] {
        assert_eq!(
            validate_scenery(with_param(bad), LEN),
            Err(SceneryError::Shape),
            "{bad:?}"
        );
    }
    assert!(validate_scenery(with_param(t_dist([0.0, 1.0], 0.0, 10.0, false)), LEN).is_ok());
}

/// Per-source sampled domain safety (OQ1): a pole ON the 257-point grid rejects; the folium rejected
/// AS AUTHORED over an on-grid-pole range, and accepted once range-restricted away from t = −1.
#[test]
fn o10_rejects_non_finite_sampled_domain() {
    // 1/(t−2) over [0, 4]: the grid step is 4/256 ⇒ t = 2 IS sample 128 ⇒ ∞ caught.
    let cfg = shaped_cfg(SceneryShape {
        t: Some(t_dist([0.0, 4.0], 0.0, 10.0, false)),
        elevation_m: Some(bind(ShapeVar::T, "1/(t-2)")),
        ..Default::default()
    });
    assert_eq!(validate_scenery(cfg, LEN), Err(SceneryError::Shape));
    // the folium x(t) = 3t/(1+t³) has a pole at t = −1: over [−9, 7] the step is 16/256 = 0.0625 ⇒
    // −1 lands exactly on sample 128 ⇒ REJECTED as authored…
    let folium = "3*t/(1+t^3)";
    let cfg = shaped_cfg(SceneryShape {
        t: Some(t_dist([-9.0, 7.0], 0.0, 10.0, false)),
        lateral: Some(bind(ShapeVar::T, folium)),
        ..Default::default()
    });
    assert_eq!(validate_scenery(cfg, LEN), Err(SceneryError::Shape));
    // …and ACCEPTED once the author picks a pole-free range (the §4 "controllable pole").
    let cfg = shaped_cfg(SceneryShape {
        t: Some(t_dist([0.0, 10.0], 0.0, 10.0, false)),
        lateral: Some(bind(ShapeVar::T, folium)),
        ..Default::default()
    });
    assert!(validate_scenery(cfg, LEN).is_ok());
    // the position source samples [0, track_length]: sqrt(s − 100) is NaN below s = 100 ⇒ caught.
    let cfg = shaped_cfg(SceneryShape {
        s: Some(bind(ShapeVar::Position, "sqrt(s - 100)")),
        ..Default::default()
    });
    assert_eq!(validate_scenery(cfg, LEN), Err(SceneryError::Shape));
}

/// The OQ3 DENSITY tripwire (mutation-killed): the position source must sample at N = 1025, not 257.
/// The pole 0.9765625 = 500·(2/1024) sits EXACTLY on the 1025-grid's sample 2 (binary-exact) but
/// strictly BETWEEN the 257-grid's samples 0 and 1.953125 — so O10 catches it ONLY at the ratified
/// density. Collapsing SHAPE_POSITION_SAMPLES to 257 (or swapping the two consts) reds exactly this
/// test; the second assert demonstrates the counterfactual escape at 257 in-test.
#[test]
fn o10_position_source_samples_at_1025_not_257() {
    let pole = "1/(s - 0.9765625)";
    let cfg = shaped_cfg(SceneryShape {
        elevation_m: Some(bind(ShapeVar::Position, pole)),
        ..Default::default()
    });
    assert_eq!(
        validate_scenery(cfg, LEN),
        Err(SceneryError::Shape),
        "on the 1025-grid ⇒ caught"
    );
    // the SAME pole escapes a 257-point sweep of the same span — the mutation this test kills.
    assert!(wasm_engine::expr::finite_over(
        &parse(pole).unwrap(),
        0.0,
        LEN,
        257
    ));
}

/// A distance sweep whose worst-case raw OVERFLOWS f32 is O10-rejected at construction: over = 1e-40
/// is finite and > 0 (it passes the naive numeric row), but (track_length + |at|)/over = ∞ — and an
/// infinite raw through the looped `rem_euclid` wrap is NaN, a silent garbled card in release.
/// (Found by the fail-loud review dimension's live repro; the time driver is unbounded at
/// construction and is guarded at the wrap instead — the test below.)
#[test]
fn o10_rejects_a_distance_sweep_that_overflows_raw() {
    for looped in [true, false] {
        let cfg = shaped_cfg(SceneryShape {
            t: Some(t_dist([0.0, 6.2832], -40.0, 1e-40, looped)),
            elevation_m: Some(bind(ShapeVar::T, "t")),
            ..Default::default()
        });
        assert_eq!(
            validate_scenery(cfg, LEN),
            Err(SceneryError::Shape),
            "a raw-overflowing distance sweep (looped = {looped}) must reject"
        );
    }
}

/// The TIME driver's clock is unbounded, so its overflow cannot be construction-rejected: a looped
/// time track under an O10-legal tiny `over` reaches raw = ∞ once time/over outgrows f32 — the wrap
/// SATURATES to t1 (the one-shot arm's own saturation) instead of emitting NaN into the buffer.
#[test]
fn looped_time_wrap_saturates_to_t1_instead_of_nan() {
    let param = ShapeParam {
        range: [0.0, 10.0],
        driver: Driver::Time,
        at: -60.0,
        over: 1e-30,
        looped: true,
    };
    let mut shaped = base_object(100.0);
    shaped.shape = Some(SceneryShape {
        t: Some(param),
        elevation_m: Some(bind(ShapeVar::T, "t")),
        ..Default::default()
    });
    let mut e = Engine::demo_with_scenery(scenery_with(vec![shaped])).unwrap();
    e.core.position = 48.0;
    e.update(6.0); // d = −52 ≥ −60 ⇒ armed at τ = 6
    e.update(4.0e8); // time ≈ 4e8 s ⇒ raw = (time − τ)/1e-30 overflows to +∞
    let mut control = base_object(100.0);
    control.elevation_m = 10.0; // t saturates to t1
    let mut eb = Engine::demo_with_scenery(scenery_with(vec![control])).unwrap();
    eb.core.position = 48.0;
    let buf = e.scenery_buffer();
    assert_eq!(
        buf.len(),
        4 * STRIDE,
        "the card must still emit (no NaN cull-garble)"
    );
    assert!(
        buf.iter().all(|v| v.is_finite()),
        "no NaN reaches the buffer"
    );
    assert_eq!(
        buf,
        eb.scenery_buffer(),
        "an overflowed looped time wrap holds t1"
    );
}

/// The full heart validates end-to-end (the P2 acceptance fixture).
#[test]
fn o10_accepts_the_heart() {
    let cfg = shaped_cfg(SceneryShape {
        t: Some(t_dist([0.0, 6.2832], -40.0, 40.0, false)),
        lateral: Some(bind(ShapeVar::T, "0.4 * 16*sin(t)^3")),
        elevation_m: Some(bind(
            ShapeVar::T,
            "0.4*(13*cos(t) - 5*cos(2t) - 2*cos(3t) - cos(4t)) + 8",
        )),
        ..Default::default()
    });
    assert!(validate_scenery(cfg, LEN).is_ok());
}
