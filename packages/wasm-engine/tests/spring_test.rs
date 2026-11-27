//! Cargo-tests the closed-form damped-spring evaluator (`spring::eval_chain`) behind its pure-fn seam — the
//! BLOCKING "test behind a seam" (Core Principle 1; scenery-object-animation.md §1 / contract §6.12).
//! The v1 two-state pins (the `gentle` worked fixture, `noWobble` monotonicity, the far-tail snap,
//! determinism, distance ≡ time) run through the `n = 1` desugar. The keyframe pins (scenery-animation-keyframes
//! P1): GOLDEN desugar-equivalence (`assert_eq` vs values frozen from the v1 `eval` BEFORE the refactor — the
//! external oracle, advisor #1), the momentum carry cross-checked vs an independent RK4 integrator (advisor #2
//! — the `exp(−ζπ/√(1−ζ²))` overshoot is a from-rest formula, invalid for the `v0 ≠ 0` carry), settle-then-hold,
//! and final-value-exact. All numbers are in the engine's γ_u = 4 normalization (recomputed + cross-checked).

use std::f32::consts as math;
use wasm_engine::{
    Driver, KEYFRAMES_MAX, Keyframe, Oscillation, Preset, PropertyAnimation, Waveform,
    chain_boundaries, eval_chain, eval_oscillation,
};

/// A distance chain from `from` + a list of `(at, value)` keyframes, with `boundaries` precomputed exactly as
/// `set_scenery` would (`response_distance = 1` ⇒ the driving-value IS the progress). The generalization of
/// `spec`; a test drives `eval_chain`'s driver argument directly.
fn chain(preset: Preset, from: f32, keyframes: &[(f32, f32)]) -> PropertyAnimation {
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
        preset,
        response_distance: 1.0,
        response_duration: 1.0,
        boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
    };
    a.boundaries = chain_boundaries(&a);
    a
}

/// The v1 two-state spec — now the `n = 1` chain `from` + one keyframe `{at: 0, to}` (`response_distance = 1`
/// ⇒ `u = drv`). The desugar target: this MUST evaluate byte-identically to the old two-state `eval`.
fn spec(preset: Preset, from: f32, to: f32) -> PropertyAnimation {
    chain(preset, from, &[(0.0, to)])
}

#[test]
fn before_release_holds_from() {
    let a = spec(Preset::Gentle, 90.0, 0.0);
    assert_eq!(eval_chain(&a, -1.0), 90.0, "u < 0 ⇒ from");
    assert_eq!(
        eval_chain(&a, 0.0),
        90.0,
        "u = 0 ⇒ from (the release boundary is closed below)"
    );
}

#[test]
fn far_past_settle_snaps_to_target() {
    let a = spec(Preset::Gentle, 90.0, 0.0);
    assert_eq!(
        eval_chain(&a, 20.0),
        0.0,
        "u → ∞ ⇒ to (SETTLE_EPS snap, exact)"
    );
    // snaps to `to` whatever it is — not to 0:
    let b = spec(Preset::Gentle, 1.0, 5.0);
    assert_eq!(eval_chain(&b, 20.0), 5.0, "snaps to `to`");
}

#[test]
fn gentle_fixture_crosses_overshoots_and_decays() {
    // gentle (k,c) = (120,14) ⇒ ζ = 14/(2√120) = 0.63901. Normalized γ_u = 4 ⇒ Ω_u = (4/ζ)√(1−ζ²) = 4.815,
    // A = y0 = 90, B = 4·90/Ω_u = 74.77 ⇒ x(u) = e^(−4u)[90·cos(4.815u) + 74.77·sin(4.815u)]. Hand-computed
    // + advisor-checked landmarks (Design §3, recomputed in the γ_u = 4 normalization).
    let a = spec(Preset::Gentle, 90.0, 0.0);

    // descends from 90, still above target before the ~u=0.47 crossing:
    assert!(
        (eval_chain(&a, 0.25) - 37.55).abs() < 0.3,
        "x(0.25) ≈ 37.55, got {}",
        eval_chain(&a, 0.25)
    );
    // zero crossing bracketed in (0.40, 0.55):
    assert!(
        eval_chain(&a, 0.40) > 1.0,
        "above target just before the crossing: {}",
        eval_chain(&a, 0.40)
    );
    assert!(
        eval_chain(&a, 0.55) < 0.0,
        "below target just after the crossing: {}",
        eval_chain(&a, 0.55)
    );

    // OVERSHOOT: the global minimum over u ≥ 0 matches the INDEPENDENT oracle
    // overshoot = −exp(−ζπ/√(1−ζ²)) · swing (peak-overshoot of a step response). Sweep finds the trough.
    let zeta = 14.0_f32 / (2.0 * 120.0_f32.sqrt());
    let oracle = -90.0 * (-zeta * math::PI / (1.0 - zeta * zeta).sqrt()).exp();
    let mut min = f32::INFINITY;
    let mut u = 0.0_f32;
    while u <= 2.0 {
        min = min.min(eval_chain(&a, u));
        u += 0.005;
    }
    assert!(
        (oracle - (-6.62)).abs() < 0.1,
        "oracle sanity: overshoot ≈ −6.62°, got {oracle}"
    );
    assert!(
        (min - oracle).abs() < 0.2,
        "overshoot min ≈ {oracle} (oracle), got {min}"
    );

    // within the decaying envelope by u = 1 (|x(1)| ≈ 1.19, well under the ~2.14 envelope):
    assert!(
        (eval_chain(&a, 1.0) - (-1.19)).abs() < 0.25,
        "x(1.0) ≈ −1.19, got {}",
        eval_chain(&a, 1.0)
    );
}

#[test]
fn nowobble_is_monotone_within_tol() {
    // noWobble ζ ≈ 0.997 routes to the UNDER-damped branch (|Δζ| ≈ 3e-3 > CRITICAL_BAND); its overshoot is
    // exp(−ζπ/√(1−ζ²)) ≈ 3e-18 of swing — monotone within tol (the Phase-1 (d) branch-policy pin).
    let a = spec(Preset::NoWobble, 90.0, 0.0);
    let mut prev = eval_chain(&a, 0.0);
    let mut u = 0.01_f32;
    while u <= 2.5 {
        let x = eval_chain(&a, u);
        assert!(
            x >= -1e-3,
            "no meaningful overshoot below `to`: x({u}) = {x}"
        );
        assert!(
            x <= prev + 1e-4,
            "monotonically non-increasing: x({u}) = {x} > prev {prev}"
        );
        prev = x;
        u += 0.01;
    }
}

#[test]
fn deterministic() {
    let a = spec(Preset::Wobbly, 12.0, -3.0);
    assert_eq!(
        eval_chain(&a, 0.37),
        eval_chain(&a, 0.37),
        "pure fn: same (spec, drv) ⇒ identical output"
    );
}

#[test]
fn time_driver_is_the_same_shape_as_distance() {
    // The driver is an (at, scale) swap, not new math: a time spec (response_duration = 1) and a distance
    // spec (at = 0, response_distance = 1) evaluate IDENTICALLY at the same drv (both u = drv).
    let dist = spec(Preset::Stiff, 0.0, 45.0);
    let time = PropertyAnimation {
        driver: Driver::Time,
        ..dist
    };
    for &drv in &[0.1_f32, 0.3, 0.6, 1.0, 1.5] {
        assert_eq!(
            eval_chain(&dist, drv),
            eval_chain(&time, drv),
            "distance ≡ time at drv = {drv}"
        );
    }
}

// ── Keyframe chain (scenery-animation-keyframes P1 FACT pins) ──────────────────────────────────────

/// Assert `eval_chain(a, drv) == expected` BYTE-EXACT for each pair (`assert_eq`, not a tolerance).
fn assert_golden(a: &PropertyAnimation, pairs: &[(f32, f32)]) {
    for &(drv, expected) in pairs {
        let got = eval_chain(a, drv);
        assert_eq!(
            got, expected,
            "eval_chain(_, {drv}) = {got:?}, golden = {expected:?}"
        );
    }
}

#[test]
fn desugar_is_byte_identical_to_v1_eval() {
    // (a) GOLDEN: the values on the RHS were captured from the v1 two-state `eval` BEFORE this refactor (the
    // external oracle — the new code cannot be its own oracle). The `n = 1` desugar MUST reproduce them
    // bit-for-bit, so the general `eval_segment` collapses to the v1 form at `v0 = 0` (advisor #1). assert_eq.
    assert_golden(
        &spec(Preset::Gentle, 90.0, 0.0),
        &[
            (-0.5, 90.0),
            (0.1, 76.6795),
            (0.25, 37.555096),
            (0.47, 0.017554522),
            (0.6, -6.2101316),
            (1.0, -1.1934606),
            (5.0, 0.0),
            (20.0, 0.0),
        ],
    );
    assert_golden(
        &spec(Preset::Wobbly, 12.0, -3.0),
        &[
            (-0.5, 12.0),
            (0.1, 7.611683),
            (0.25, -2.7875392),
            (0.47, -5.52843),
            (0.6, -3.558709),
            (1.0, -2.9040685),
            (5.0, -3.0),
            (20.0, -3.0),
        ],
    );
    assert_golden(
        &spec(Preset::Stiff, 0.0, 45.0),
        &[
            (-0.5, 0.0),
            (0.1, 5.736431),
            (0.25, 23.063635),
            (0.47, 41.652332),
            (0.6, 46.036255),
            (1.0, 46.090576),
            (5.0, 45.0),
            (20.0, 45.0),
        ],
    );
    assert_golden(
        &spec(Preset::NoWobble, 90.0, 0.0),
        &[
            (-0.5, 90.0),
            (0.1, 84.42796),
            (0.25, 66.08775),
            (0.47, 39.318104),
            (0.6, 27.509834),
            (1.0, 8.061073),
            (5.0, 0.0),
            (20.0, 0.0),
        ],
    );
    // A non-unit response_distance + a nonzero `at` (the realistic emit spec: at = −10, rd = 20) — exercises
    // the `u = (drv − at)/scale` path, not just `u = drv`.
    let mut emit = chain(Preset::Gentle, 90.0, &[(-10.0, 0.0)]);
    emit.response_distance = 20.0;
    emit.boundaries = chain_boundaries(&emit);
    assert_golden(
        &emit,
        &[
            (-0.5, -0.4040716),
            (0.1, -2.5882938),
            (0.25, -3.0463655),
            (0.47, -3.6584613),
            (0.6, -3.9879057),
            (1.0, -4.8594728),
            (5.0, -5.6803164),
            (20.0, 0.28129333),
        ],
    );
    // The time driver desugars the same way (release at drv = 0, paced over response_duration = 1).
    let time = PropertyAnimation {
        driver: Driver::Time,
        ..spec(Preset::Stiff, 0.0, 45.0)
    };
    assert_golden(
        &time,
        &[
            (-0.5, 0.0),
            (0.1, 5.736431),
            (0.25, 23.063635),
            (0.47, 41.652332),
            (0.6, 46.036255),
            (1.0, 46.090576),
            (5.0, 45.0),
            (20.0, 45.0),
        ],
    );
}

/// Independent oracle (advisor #2): RK4-integrate the SAME piecewise ODE `x″ = −ω0²(x−target) − 2γ·x′`
/// (γ = 4, ω0 = γ/ζ; derivatives in the dimensionless `u = (drv − at)/L`) that `eval_chain` solves in closed
/// form — segment by segment, carrying `(x, dx/du)` across each keyframe boundary. f64, 40 000 steps/segment;
/// returns `x(u_query)`. Valid for an ARBITRARY boundary velocity, unlike the from-rest overshoot formula.
fn rk4_chain(zeta: f64, from: f64, keyframes: &[(f64, f64)], l: f64, u_query: f64) -> f64 {
    let (gamma, w2) = (4.0_f64, (4.0 / zeta).powi(2));
    if u_query <= keyframes[0].0 {
        return from;
    }
    let (mut x, mut v) = (from, 0.0_f64); // (x, dx/du) — released from rest at keyframes[0].at
    for (k, &(at, target)) in keyframes.iter().enumerate() {
        let seg_end = keyframes.get(k + 1).map_or(f64::INFINITY, |kf| kf.0);
        let u_hi = seg_end.min(u_query);
        if u_hi <= at {
            continue;
        }
        let accel = |x: f64, v: f64| -w2 * (x - target) - 2.0 * gamma * v;
        let h = ((u_hi - at) / l) / 40_000.0;
        for _ in 0..40_000 {
            let (k1x, k1v) = (v, accel(x, v));
            let (k2x, k2v) = (
                v + 0.5 * h * k1v,
                accel(x + 0.5 * h * k1x, v + 0.5 * h * k1v),
            );
            let (k3x, k3v) = (
                v + 0.5 * h * k2v,
                accel(x + 0.5 * h * k2x, v + 0.5 * h * k2v),
            );
            let (k4x, k4v) = (v + h * k3v, accel(x + h * k3x, v + h * k3v));
            x += h / 6.0 * (k1x + 2.0 * k2x + 2.0 * k3x + k4x);
            v += h / 6.0 * (k1v + 2.0 * k2v + 2.0 * k3v + k4v);
        }
        if u_query <= seg_end {
            break;
        }
    }
    x
}

#[test]
fn momentum_carries_across_a_boundary() {
    // (b) A 3-keyframe chain whose FIRST segment has NOT settled at the 2nd `at` (short dwell 0.3) ⇒ the
    // boundary carries a nonzero velocity ⇒ the value overshoots the 2nd target (0) more than a from-rest
    // spring could. Cross-checked against the independent RK4 integrator of the same piecewise ODE.
    let kf = [(0.0_f32, 100.0_f32), (0.3, 0.0), (1.0, 50.0)];
    let a = chain(Preset::Wobbly, 0.0, &kf);
    let zeta = 12.0_f64 / (2.0 * 180.0_f64.sqrt()); // wobbly (k,c) = (180,12)

    // 1. momentum EXISTS — the carried velocity ḃ₁ at the 2nd boundary is far from 0.
    let b = chain_boundaries(&a);
    assert!(
        b[1].1.abs() > 10.0,
        "boundary velocity ḃ₁ carried across at₁: {}",
        b[1].1
    );

    // 2. the closed form MATCHES the independent RK4 oracle across all three segments (v0 ≠ 0 included).
    let kf64: Vec<(f64, f64)> = kf.iter().map(|&(a, v)| (a as f64, v as f64)).collect();
    for &drv in &[0.15_f32, 0.3, 0.5, 0.7, 1.0, 1.5, 3.0] {
        let got = eval_chain(&a, drv) as f64;
        let oracle = rk4_chain(zeta, 0.0, &kf64, 1.0, drv as f64);
        assert!(
            (got - oracle).abs() < 0.3,
            "eval_chain({drv}) = {got}, RK4 = {oracle}"
        );
    }

    // 3. the momentum drives an OVERSHOOT below the 2nd target (0) somewhere in segment 1.
    let mut min = f32::INFINITY;
    let mut u = 0.3_f32;
    while u < 1.0 {
        min = min.min(eval_chain(&a, u));
        u += 0.005;
    }
    assert!(
        min < -1.0,
        "segment 1 overshoots below its target 0 (momentum): min = {min}"
    );
}

#[test]
fn intermediate_settle_then_hold_launches_from_rest() {
    // (c) A long first dwell (5 response-distances) lets segment 0 FULLY settle before the 2nd `at`, so the
    // boundary carries ≈ (target, 0): the next segment launches with no momentum (OQ6).
    let a = chain(Preset::Gentle, 0.0, &[(0.0, 100.0), (5.0, 0.0)]);
    let b = chain_boundaries(&a);
    assert!(
        (b[1].0 - 100.0).abs() < 1e-2,
        "settled onto the target: b₁ = {}",
        b[1].0
    );
    assert!(
        b[1].1.abs() < 1e-2,
        "no momentum carried after a full settle: ḃ₁ = {}",
        b[1].1
    );
    // and the value is holding the target right up to the boundary.
    assert!(
        (eval_chain(&a, 4.99) - 100.0).abs() < 1e-2,
        "held at the target before the 2nd release"
    );
}

#[test]
fn final_keyframe_reached_exactly_once_arrived() {
    // (d) The guarantee Tiger asked to pin: the FINAL keyframe value is reached BYTE-EXACT once the driver
    // passes the last segment's settle distance (the held-forever target + the SETTLE_EPS snap). Discriminated
    // by an assert_ne just past the last `at`, where the spring is still mid-flight (can't pass trivially).
    let a = chain(Preset::Gentle, 0.0, &[(0.0, 100.0), (2.0, 50.0)]);
    assert_eq!(
        eval_chain(&a, 12.0),
        50.0,
        "final value reached exactly (settle-snap)"
    );
    assert_ne!(
        eval_chain(&a, 2.1),
        50.0,
        "still mid-flight just past the last release (not trivially 50)"
    );
}

#[test]
fn release_boundary_underflow_returns_the_boundary_exact() {
    // `active_segment` gates PRE-divide (`at < drv`), but the value at `u ≤ 0` must be the carried boundary `bₖ`
    // — matching v1's POST-divide `u ≤ 0 ⇒ from`. A `drv − at` that UNDERFLOWS to +0.0 under a huge scale would
    // otherwise eval at u = 0 and drift off `from` (review wf_025ec148, byteid dimension). Pin the exact return.
    let mut a = chain(Preset::Gentle, 1.0, &[(0.0, 1.0e8)]);
    a.response_distance = 1.0e10; // u = (drv − 0)/1e10 → subnormal-underflow to +0.0 while at (0) < drv
    a.boundaries = chain_boundaries(&a);
    let tiny = f32::MIN_POSITIVE; // 1.18e-38 / 1e10 → +0.0
    assert_eq!(
        eval_chain(&a, tiny),
        1.0,
        "at u ≤ 0 (underflow) ⇒ the boundary value `from`, bit-exact"
    );
}

// ── Idle oscillation (scenery-idle-oscillation P1 FACT pins) ───────────────────────────────────────
// `eval_oscillation` is the LFO OFFSET (amplitude·wave), a pure fn of (spec, time). Oracle computed in-test.

fn osc(waveform: Waveform, amplitude: f32, period: f32, phase: f32) -> Oscillation {
    Oscillation {
        waveform,
        amplitude,
        period,
        phase,
    }
}

#[test]
fn oscillation_is_seamless_at_the_wrap() {
    // The one load-bearing rule (OQ3): NO JUMP at the `mod` wrap. As `u → 1⁻` the value returns to `wave(0)`
    // (the waveform is periodic + continuous, `wave(0) == wave(1)`). It is NOT byte-exact across a full period
    // — `(t + period).rem_euclid(period)` differs from `t.rem_euclid(period)` by fp rounding — so the real
    // guarantee is *continuity* (no snap) within a tight tol, not bit-equality.
    for wf in [Waveform::Sine, Waveform::Triangle] {
        let o = osc(wf, 10.0, 2.0, 0.0);
        // continuity across the wrap: just-before-wrap ≈ at-zero (no snap).
        let just_before = eval_oscillation(&o, 2.0 - 1e-4);
        let at_zero = eval_oscillation(&o, 0.0);
        assert!(
            (just_before - at_zero).abs() < 1e-2,
            "{wf:?}: the wrap must not snap ({just_before} vs {at_zero})"
        );
        // periodicity within fp tol.
        for &t in &[0.3_f32, 0.7, 1.234] {
            assert!(
                (eval_oscillation(&o, t) - eval_oscillation(&o, t + 2.0)).abs() < 1e-3,
                "{wf:?} periodic at t = {t}"
            );
        }
    }
}

#[test]
fn sine_shape_matches_the_oracle() {
    let o = osc(Waveform::Sine, 10.0, 2.0, 0.0); // u = t / 2
    assert!(eval_oscillation(&o, 0.0).abs() < 1e-5, "0 at u=0 (sin 0)");
    assert!(
        (eval_oscillation(&o, 0.5) - 10.0).abs() < 1e-4,
        "+amp at u=.25 (sin π/2)"
    );
    assert!(eval_oscillation(&o, 1.0).abs() < 1e-4, "0 at u=.5 (sin π)");
    assert!(
        (eval_oscillation(&o, 1.5) + 10.0).abs() < 1e-4,
        "−amp at u=.75 (sin 3π/2)"
    );
}

#[test]
fn triangle_shares_sines_phase_convention() {
    // 0 at u=0 (ASCENDING), +amp at .25, 0 at .5, −amp at .75 — rules out the naïve `1−4|u−.5|` (trough at u=0).
    let o = osc(Waveform::Triangle, 8.0, 4.0, 0.0); // u = t / 4
    assert!(eval_oscillation(&o, 0.0).abs() < 1e-5, "0 at u=0");
    assert!(
        (eval_oscillation(&o, 1.0) - 8.0).abs() < 1e-5,
        "+amp at u=.25"
    );
    assert!(eval_oscillation(&o, 2.0).abs() < 1e-5, "0 at u=.5");
    assert!(
        (eval_oscillation(&o, 3.0) + 8.0).abs() < 1e-5,
        "−amp at u=.75"
    );
    assert!(
        eval_oscillation(&o, 0.5) > 0.0,
        "ascending out of u=0 (the convention's defining trait)"
    );
}

#[test]
fn phase_is_a_time_shift() {
    let base = osc(Waveform::Sine, 5.0, 2.0, 0.0);
    let shifted = osc(Waveform::Sine, 5.0, 2.0, 0.3);
    for &t in &[0.0_f32, 0.4, 1.1] {
        assert!((eval_oscillation(&shifted, t) - eval_oscillation(&base, t + 0.3)).abs() < 1e-5);
    }
}

#[test]
fn amplitude_and_period_scale() {
    let a = osc(Waveform::Sine, 10.0, 2.0, 0.0);
    let double_amp = osc(Waveform::Sine, 20.0, 2.0, 0.0);
    assert!(
        (eval_oscillation(&double_amp, 0.5) - 2.0 * eval_oscillation(&a, 0.5)).abs() < 1e-4,
        "double amplitude ⇒ double offset"
    );
    // half the period ⇒ double the frequency: eval(t, period/2) == eval(2t, period).
    let half_period = osc(Waveform::Sine, 10.0, 1.0, 0.0);
    for &t in &[0.1_f32, 0.37] {
        assert!((eval_oscillation(&half_period, t) - eval_oscillation(&a, 2.0 * t)).abs() < 1e-4);
    }
}

#[test]
fn negative_time_plus_phase_stays_bounded() {
    // rem_euclid guards a negative (time + phase): finite, bounded by amplitude (no NaN, no runaway).
    let o = osc(Waveform::Sine, 10.0, 2.0, -5.0);
    let v = eval_oscillation(&o, 0.0);
    assert!(v.is_finite() && v.abs() <= 10.0 + 1e-4);
}
