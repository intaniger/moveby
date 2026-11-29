//! Closed-form damped-spring evaluator — the pure, ISOLATED curve engine (engine-scenery-objects.v1.3
//! guarantee 12; scenery-object-animation.md Design §1–§3). A developer fine-tunes the preset `(k, c)`
//! table and the settle convention HERE, in this one module, with NO ripple into decode / emit / studio
//! (OQ5 separation directive). The risky math lives behind the pure `eval` seam — the §1 "test behind a
//! seam", BLOCKING (Core Principle 1); its FACT pins are `tests/spring_test.rs`.
//!
//! The damped harmonic oscillator `m·x″ = −k(x−to) − c·x′` (m = 1) has a closed-form solution per regime
//! (research §4). We evaluate it directly — never numerically stepped (Design §2) — in a DIMENSIONLESS
//! progress `u = (drv − at)/scale`, normalized so the envelope `e^(−γ_u·u)` decays to ≈ 2 % at `u = 1`
//! (γ_u = 4: "four decay-constants ≈ settled"; OQ5). The preset sets only the shape via ζ; the spatial /
//! temporal scale is the caller's `response_distance` / `response_duration`.

use crate::anim::schema::{
    Driver, KEYFRAMES_MAX, Keyframe, Oscillation, Preset, PropertyAnimation, Waveform,
};

use std::f32::consts as math;

/// Decay-constants-to-settle convention: with `γ_u = 4`, the envelope `e^(−γ_u·u)` is `e^(−4) ≈ 1.8 %` at
/// `u = 1`, so a property is ≈ settled after one `response_distance` / `response_duration` (OQ5 ratified 4).
const GAMMA_U: f32 = 4.0;

/// Snap-to-target threshold on the displacement `|x − to|`: beyond it the decayed far tail is returned as
/// exactly `to`, so a settled object sits at rest and no vanishing exponential is evaluated needlessly.
const SETTLE_EPS: f32 = 1e-4;

/// A damping ratio within this band of 1 routes to the CRITICAL branch: the under-/over-damped forms are
/// ill-conditioned as their frequency vanishes at ζ = 1 (`Ω_u → 0` / `Γ_u → 0`). Outside it each dedicated
/// branch is well-behaved — `noWobble` (ζ ≈ 0.997, `|Δζ| ≈ 3e-3 >` this) stays under-damped, with a
/// sub-`SETTLE_EPS` overshoot (Phase-1 test (d)).
const CRITICAL_BAND: f32 = 1e-3;

impl Preset {
    /// `(stiffness k, damping c)` — THE curve table (react-motion presets, research §2.2). A developer
    /// re-tunes preset *feel* by editing only these numbers (OQ5: the table's single home).
    fn kc(self) -> (f32, f32) {
        match self {
            Preset::Gentle => (120.0, 14.0),
            Preset::Wobbly => (180.0, 12.0),
            Preset::Stiff => (210.0, 20.0),
            Preset::NoWobble => (170.0, 26.0),
        }
    }

    /// Damping ratio `ζ = c / (2√k)` — the dimensionless overshoot character that selects the regime
    /// (ζ < 1 oscillates, ζ = 1 critical, ζ > 1 crawls). NOT `c`, NOT the decay rate `γ` (the §2.2 hazard).
    fn zeta(self) -> f32 {
        let (k, c) = self.kc();
        c / (2.0 * k.sqrt())
    }
}

/// The homogeneous displacement `y = x − target` AND its derivative `dy/du`, at dimensionless progress `u`,
/// for a segment launched from `(y0, v0)` — displacement + velocity (in `u`-units) at `u = 0`. Generalizes the
/// v1 two-state solve (which fixed `v0 = 0`) to an ARBITRARY boundary velocity: the momentum carried across a
/// keyframe boundary. All frequencies are in the γ_u = 4 normalization (module header); `ω0_u = γ_u/ζ`. The
/// `v0` term is added in the SAME operation order the v1 code used, so a `v0 = 0.0` launch is BYTE-IDENTICAL to
/// the old `eval` (separate `.cos()`/`.sin()`, not `sin_cos()`, for the same reason). Returns `(y, y′)`.
fn eval_segment(y0: f32, v0: f32, zeta: f32, u: f32) -> (f32, f32) {
    if (zeta - 1.0).abs() < CRITICAL_BAND {
        // CRITICALLY damped: y = (A + B·u)·e^(−γu), A = y0, B = v0 + γ·y0 (v0 = 0 ⇒ B = γ·y0, the v1 form).
        // y′ = (B − γ(A + B·u))·e^(−γu). Monotone when launched from rest; no overshoot.
        let b = v0 + GAMMA_U * y0;
        let ramp = y0 + b * u;
        let env = (-GAMMA_U * u).exp();
        (ramp * env, (b - GAMMA_U * ramp) * env)
    } else if zeta < 1.0 {
        // UNDER-damped (every shipped preset): decaying oscillation. Ω = ω0_u·√(1−ζ²); A = y0,
        // B = (v0 + γ·y0)/Ω (v0 = 0 ⇒ B = γ·y0/Ω, the v1 form). y′ per the differentiated §4.1 form.
        let omega = (GAMMA_U / zeta) * (1.0 - zeta * zeta).sqrt();
        let a = y0;
        let b = (v0 + GAMMA_U * y0) / omega;
        let env = (-GAMMA_U * u).exp();
        let cos = (omega * u).cos();
        let sin = (omega * u).sin();
        let y = env * (a * cos + b * sin);
        let yp = env * ((-GAMMA_U * a + omega * b) * cos - (omega * a + GAMMA_U * b) * sin);
        (y, yp)
    } else {
        // OVER-damped (only a dev-tuned (k,c) reaches it — OQ5): two real roots λ± = −γ ± Γ, Γ = γ·√(1−1/ζ²).
        // C₊ = (v0 + (γ+Γ)y0)/(2Γ), C₋ = ((−γ+Γ)y0 − v0)/(2Γ) (v0 = 0 ⇒ the v1 constants). y′ = λ₊C₊e^ + λ₋C₋e^.
        let gamma_d = GAMMA_U * (1.0 - 1.0 / (zeta * zeta)).sqrt(); // Γ
        let lam_p = -GAMMA_U + gamma_d;
        let lam_m = -GAMMA_U - gamma_d;
        let c_plus = (v0 + (GAMMA_U + gamma_d) * y0) / (2.0 * gamma_d);
        let c_minus = ((-GAMMA_U + gamma_d) * y0 - v0) / (2.0 * gamma_d);
        let ep = (lam_p * u).exp();
        let em = (lam_m * u).exp();
        (
            c_plus * ep + c_minus * em,
            lam_p * c_plus * ep + lam_m * c_minus * em,
        )
    }
}

/// The active segment index for driving-value `drv`: the largest `k` with `keyframes[k].at < drv`, or `None`
/// when `drv ≤ keyframes[0].at` (before the first release ⇒ the rest hold). `partition_point` is O(log K) over
/// the strictly-ascending `at`s (O8). The `<` (not `≤`) matches v1's `u ≤ 0 ⇒ from`: exactly AT a keyframe
/// `at` the value is the carried boundary `bₖ` (segment k−1's right end = segment k's left start, C⁰), so the
/// tie-break is a measure-zero float detail either way — `<` reproduces the two-state byte-for-byte.
fn active_segment(keyframes: &[Keyframe], drv: f32) -> Option<usize> {
    let count = keyframes.partition_point(|k| k.at < drv);
    (count > 0).then(|| count - 1)
}

/// The precomputed per-boundary spring state `(bₖ, ḃₖ)` = (value, velocity `dy/du`) at each release `at_k` —
/// the forward carry from the rest state `(from, 0)`. A PURE fn of the immutable spec, run ONCE at construction
/// (`SceneryLayer::new`); `boundaries[k]` seeds segment `k`. Segment `k−1` (target `value_{k−1}`,
/// launched from its
/// own boundary) is evaluated at its right end `du = (at_k − at_{k−1})/L` to seed segment `k`; because every
/// segment shares one `L` (OQ3), the carried `dy/du` transfers with NO rescale. NO settle-snap here — the raw
/// carry preserves the momentum (a snap at a mere zero-crossing would kill it); the per-frame snap is in
/// `eval_chain`. `boundaries[n..]` stay `(0, 0)` (canonical zero, `PartialEq`).
pub fn chain_boundaries(a: &PropertyAnimation) -> [(f32, f32); KEYFRAMES_MAX] {
    let mut b = [(0.0_f32, 0.0_f32); KEYFRAMES_MAX];
    let n = a.n as usize;
    if n == 0 {
        return b; // defensive: O8 guarantees n ≥ 1, but never index an empty chain
    }
    let zeta = a.preset.zeta();
    // The distance chain paces each segment over `response_distance` m; a time chain is single-segment (O8:
    // n ≥ 2 ⇒ distance), so the carry loop below never runs for `time` and `response_duration` is unused here.
    let scale = a.response_distance;
    b[0] = (a.from, 0.0); // segment 0 launches from rest toward keyframes[0].value
    for k in 1..n {
        let target = a.keyframes[k - 1].value;
        let (b_prev, v_prev) = b[k - 1];
        let du = (a.keyframes[k].at - a.keyframes[k - 1].at) / scale;
        let (y, yp) = eval_segment(b_prev - target, v_prev, zeta, du);
        b[k] = (target + y, yp);
    }
    b
}

/// The animated value of a keyframe chain at driving-value `drv` (scenery-animation-keyframes). PURE fn of
/// `(spec, drv)` — reads the precomputed `boundaries`, no state/time. Selects the active segment (O(log K)),
/// then evaluates ONE closed-form segment from its boundary seed `(bₖ − value_k, ḃₖ)`: the carried `ḃₖ` is the
/// segment's launch velocity ⇒ C¹ momentum a two-state (always `v0 = 0`) can't make. Settle-snap: within
/// SETTLE_EPS the target is returned BYTE-EXACT (so the FINAL keyframe, held forever, is reached exactly). The
/// v1 two-state is the `n = 1` case — byte-identical to the old `eval` (the desugar). `distance`:
/// `drv = position − s`, each segment released at its `at`. `time`: single segment released at `drv = 0`.
pub fn eval_chain(a: &PropertyAnimation, drv: f32) -> f32 {
    let n = a.n as usize;
    // The driver picks the settle scale + how the release point is read (the v1 (at, scale) swap): `distance`
    // releases each segment at its keyframe `at`; `time` releases the single segment at drv = 0 (arm instant),
    // NOT at the arm-threshold `keyframes[0].at`.
    let (scale, seg) = match a.driver {
        Driver::Distance => (a.response_distance, active_segment(&a.keyframes[..n], drv)),
        Driver::Time => (a.response_duration, (drv > 0.0).then_some(0)),
    };
    let Some(k) = seg else {
        return a.from; // before the first release ⇒ rest at `from` (v1 `u ≤ 0 ⇒ from`)
    };
    let at_k = match a.driver {
        Driver::Distance => a.keyframes[k].at,
        Driver::Time => 0.0,
    };
    let u = (drv - at_k) / scale;
    let (b_k, v_k) = a.boundaries[k];
    // Mirror the v1 POST-divide gate `u ≤ 0 ⇒ from` EXACTLY: `active_segment` selects PRE-divide (`at_k < drv`),
    // so a `drv − at_k` that UNDERFLOWS to `+0.0` under `scale` would otherwise evaluate the segment at `u = 0`
    // and return `target + (b_k − target)` — a sub-ULP drift off `b_k` the golden's normal samples can't catch.
    // At `u ≤ 0` the value IS the carried boundary `b_k` (= `from` for the `n = 1` desugar) — return it bit-exact.
    if u <= 0.0 {
        return b_k;
    }
    let target = a.keyframes[k].value;
    let (y, _) = eval_segment(b_k - target, v_k, a.preset.zeta(), u);
    if y.abs() < SETTLE_EPS {
        target
    } else {
        target + y
    }
}

/// The cull reach for an `s`-animation anchored at `anchor` (v1.4 `max_s_displacement`, generalized to the
/// keyframe chain): the max `|rendered_s − anchor|` the object can reach, so the anchor-keyed emit window widens
/// enough to still catch it when momentum moves its render into view (contract guarantee 12). It **SAMPLES**
/// `eval_chain` over the reachable driver range rather than using a `reach + swing` analytic pad — that pad is a
/// v0 = 0 bound (safe for the two-state) but INVALID under a chain's carried momentum (`scenery-shape-equation`:
/// a keyframe-chain source is "chain-sampled … the v0=0 pad is invalid under carried momentum"). The chain holds
/// `from` before `at₀` and `value_{n-1}` after the last segment settles (≈ 6 `L`), so those two endpoints plus a
/// dense sweep of the transient `[at₀, at_{n-1} + 6L]` bound the whole trajectory. A small ×1.02 covers the
/// inter-sample gap (over-widening the cull is cheap — a few extra projected-then-culled objects; UNDER-widening
/// silently drops a visible one). Called ONCE at `SceneryLayer::new`, AFTER the boundaries are filled
/// (eval reads them).
pub fn s_reach(a: &PropertyAnimation, anchor: f32) -> f32 {
    let n = a.n as usize;
    // the two held-value endpoints (exact — no momentum there): rest `from`, and the final settled target.
    let mut peak = (a.from - anchor)
        .abs()
        .max((a.keyframes[n - 1].value - anchor).abs());
    // sample the transient span (where momentum overshoot lives).
    let l = a.response_distance;
    let (at0, at_last) = (a.keyframes[0].at, a.keyframes[n - 1].at);
    let span = (at_last + 6.0 * l) - at0;
    const SAMPLES: usize = 512;
    for i in 0..=SAMPLES {
        let drv = at0 + span * (i as f32 / SAMPLES as f32);
        peak = peak.max((eval_chain(a, drv) - anchor).abs());
    }
    peak * 1.02
}

/// Idle-oscillator OFFSET at wall-clock `time` (scenery-idle-oscillation). PURE fn of `(spec, time)` — no
/// state, no arm. Folds `time` into a phase `u ∈ [0, 1)` with `rem_euclid` (handles a negative `time + phase`,
/// and `period > 0` is guaranteed by O9 so the divide is safe), then a SEAMLESS periodic waveform
/// (`wave(0) == wave(1)`, so the `mod` wrap never snaps). Returns `amplitude · wave` — the caller adds it to
/// the property's base value (C1 compose). NOT the property value itself.
pub fn eval_oscillation(spec: &Oscillation, time: f32) -> f32 {
    let u = (time + spec.phase).rem_euclid(spec.period) / spec.period; // ∈ [0, 1)
    let w = match spec.waveform {
        // 0 at u=0 (ascending), +1 at .25, −1 at .75 — C∞ seamless.
        Waveform::Sine => (math::TAU * u).sin(),
        // SAME phase convention as Sine (0 at u=0 asc, peak .25, trough .75); C⁰ seamless. The `+ .25` shift
        // is what aligns it with Sine — the naïve `1 − 4|u − .5|` would start at the trough (OQ3).
        Waveform::Triangle => 1.0 - 4.0 * ((u + 0.25).rem_euclid(1.0) - 0.5).abs(),
    };
    spec.amplitude * w
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RK4-integrate the normalized homogeneous ODE `y″ = −ω0²·y − 2γ·y′` (γ = `GAMMA_U`, ω0 = γ/ζ; `y = x −
    /// target`) from `(y0, v0)` to `u_end`, in f64 — the independent oracle for `eval_segment` in the regimes
    /// no shipped `Preset` reaches. Returns `(y, dy/du)` at `u_end`.
    fn rk4_segment(y0: f64, v0: f64, zeta: f64, u_end: f64) -> (f64, f64) {
        let gamma = GAMMA_U as f64;
        let w2 = (gamma / zeta).powi(2);
        let accel = |y: f64, v: f64| -w2 * y - 2.0 * gamma * v;
        let (mut y, mut v) = (y0, v0);
        let h = u_end / 40_000.0;
        for _ in 0..40_000 {
            let (k1y, k1v) = (v, accel(y, v));
            let (k2y, k2v) = (
                v + 0.5 * h * k1v,
                accel(y + 0.5 * h * k1y, v + 0.5 * h * k1v),
            );
            let (k3y, k3v) = (
                v + 0.5 * h * k2v,
                accel(y + 0.5 * h * k2y, v + 0.5 * h * k2v),
            );
            let (k4y, k4v) = (v + h * k3v, accel(y + h * k3y, v + h * k3v));
            y += h / 6.0 * (k1y + 2.0 * k2y + 2.0 * k3y + k4y);
            v += h / 6.0 * (k1v + 2.0 * k2v + 2.0 * k3v + k4v);
        }
        (y, v)
    }

    /// The CRITICAL (ζ = 1) and OVER-damped (ζ > 1) branches of `eval_segment` are unreachable by any shipped
    /// `Preset` (all four are under-damped), so `spring_test.rs` can't exercise them via the public API. Pin the
    /// GENERALIZED math (value AND derivative, arbitrary `v0`) directly against the RK4 oracle — so a dev who
    /// retunes the `(k, c)` table into ζ ≥ 1 (the module's stated intended use) ships tested closed forms.
    /// (Review NOTE `wf_025ec148`, momentum dimension.)
    #[test]
    fn eval_segment_matches_rk4_in_critical_and_over_damped_regimes() {
        // ζ = 1.0 → critical (|ζ−1| < CRITICAL_BAND); ζ = 1.5 / 3.0 → the two real roots (over-damped).
        for &zeta in &[1.0_f32, 1.5, 3.0] {
            for &(y0, v0) in &[(90.0_f32, 0.0_f32), (50.0, 40.0), (-30.0, -25.0)] {
                for &u in &[0.05_f32, 0.2, 0.5, 1.0, 2.0] {
                    let (y, yp) = eval_segment(y0, v0, zeta, u);
                    let (oy, ov) = rk4_segment(y0 as f64, v0 as f64, zeta as f64, u as f64);
                    assert!(
                        (y as f64 - oy).abs() < 0.05,
                        "ζ={zeta} (y0={y0},v0={v0}) y({u}) = {y} vs RK4 {oy}"
                    );
                    assert!(
                        (yp as f64 - ov).abs() < 0.1,
                        "ζ={zeta} (y0={y0},v0={v0}) y'({u}) = {yp} vs RK4 {ov}"
                    );
                }
            }
        }
    }

    /// `y′(0) == v0` in EVERY regime — the boundary-carry invariant that makes the chain C¹ (the launch
    /// derivative IS the carried velocity). Covers under- (ζ<1), critical (ζ=1), over-damped (ζ>1).
    #[test]
    fn eval_segment_launch_derivative_is_v0() {
        for &zeta in &[0.5_f32, 1.0, 2.0] {
            for &(y0, v0) in &[(10.0_f32, 0.0_f32), (10.0, 7.0), (-4.0, 3.0)] {
                let (_, yp) = eval_segment(y0, v0, zeta, 0.0);
                assert!(
                    (yp - v0).abs() < 1e-3,
                    "ζ={zeta}: y′(0) = {yp} must equal v0 = {v0}"
                );
            }
        }
    }

    /// The `s`-cull safety guarantee (contract guar. 12): `max_s_displacement = s_reach` must bound the TRUE
    /// `|rendered_s − anchor|` over the whole reachable driver range, INCLUDING momentum overshoot — else an
    /// s-animated object whose render moved it into view is dropped (a few-frame visual glitch). `s_reach`
    /// SAMPLES the trajectory (not a v0=0 `reach + swing` pad, invalid under carried momentum); this pins that
    /// its 512-sample + ×1.02 margin bounds an INDEPENDENT finer (0.02 m) sweep of high-momentum chains (big
    /// swings, short dwells, wobbliest preset) — OBSERVED, not assumed. (advisor + scenery-shape-equation.)
    #[test]
    fn s_reach_bounds_the_true_momentum_excursion() {
        use crate::anim::schema::{Driver, KEYFRAMES_MAX, Keyframe, Preset, PropertyAnimation};
        let anchor = 50.0_f32;
        let cases: &[&[(f32, f32)]] = &[
            &[(-30.0, 100.0), (-28.0, 0.0), (-26.0, 100.0)], // 2 m dwells, ±100 swings
            &[(-40.0, 150.0), (-38.5, -50.0), (-37.0, 120.0)], // 1.5 m dwells, larger swings
            &[(-20.0, 200.0), (-19.0, -100.0)], // 1 m dwell, 300 swing — near-max momentum carry
            &[(-10.0, -80.0), (-9.5, 160.0), (-9.0, -120.0), (-8.5, 90.0)], // 0.5 m dwells, alternating
        ];
        for kfs in cases {
            let mut kf = [Keyframe {
                at: 0.0,
                value: 0.0,
            }; KEYFRAMES_MAX];
            for (slot, &(at, value)) in kf.iter_mut().zip(*kfs) {
                *slot = Keyframe { at, value };
            }
            let mut a = PropertyAnimation {
                driver: Driver::Distance,
                from: 0.0, // ≠ value₀ ⇒ segment 0 is in motion at the first boundary (real momentum carry)
                keyframes: kf,
                n: kfs.len() as u8,
                preset: Preset::Wobbly, // ζ ≈ 0.447 — the most overshoot of the shipped presets
                response_distance: 15.0,
                response_duration: 1.0,
                boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
            };
            a.boundaries = chain_boundaries(&a);
            let margin = s_reach(&a, anchor);
            // Sweep the reachable driver: before the first release → well past the last (6 response-distances
            // to fully settle), finely enough to catch the overshoot peak.
            let (start, end) = (kfs[0].0 - 5.0, kfs[kfs.len() - 1].0 + 6.0 * 15.0);
            let mut peak = 0.0_f32;
            let mut drv = start;
            while drv <= end {
                peak = peak.max((eval_chain(&a, drv) - anchor).abs());
                drv += 0.02;
            }
            assert!(
                peak <= margin,
                "cull margin {margin} must bound the true excursion {peak} (kfs = {kfs:?})",
            );
        }
    }
}
