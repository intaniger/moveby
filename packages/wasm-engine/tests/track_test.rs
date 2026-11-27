//! Track-geometry unit tests — read these as a specification.
//!
//! Each test names the geometric scenario, derives its expected values from the integral formula
//! in plain arithmetic, and asserts the geometric claim — not just "output matches numbers".

use wasm_engine::consts::SEGMENT_LENGTH;
use wasm_engine::track::{SegmentKind, TrackSegment, integrate_arc, integrate_track};

mod tests {
    use super::*;
    use std::f32::consts as math;

    // ── integrate_arc ──────────────────────────────────────────────────────────

    #[test]
    fn straight_travels_exactly_in_heading_direction() {
        // k=0, θ=0: road faces +Z. After 5 m the road must be directly ahead —
        // no lateral drift, heading unchanged.
        //
        //  Z↑
        //   │  5 m
        //   │
        //   ● (0,0) θ=0

        let (x, z, theta) = integrate_arc(0.0, 0.0, 0.0, 0.0, 5.0);

        assert!(x.abs() < 1e-6, "no lateral drift: x = {x}");
        assert!((z - 5.0).abs() < 1e-6, "advances full distance: z = {z}");
        assert!(theta.abs() < 1e-6, "heading unchanged: θ = {theta}");
    }

    #[test]
    fn right_arc_quarter_circle_ends_northeast_facing_east() {
        // κ=0.1 → R=10 m, right turn (κ>0). Start (0,0) heading +Z (north).
        // Sweep 90°. Road now faces +X (east).
        //
        //  Z↑
        //   │              ●(10,10) → θ=π/2
        //   │          ╭───╯
        //   │        ╭─╯
        //   │       │
        //   ●───────┴──────→ X
        //  (0,0)        10
        //
        // From the integral ∫ sin/cos dθ:
        //   arc length L = R·π/2 = 10·π/2
        //   x = (cos 0 − cos π/2) / κ = (1 − 0) / 0.1 = 10
        //   z = (sin π/2 − sin 0) / κ = (1 − 0) / 0.1 = 10
        //   θ = π/2

        let kappa = 0.1_f32;
        let radius = 1.0 / kappa;
        let arc_len = radius * math::FRAC_PI_2;

        let (x, z, theta) = integrate_arc(0.0, 0.0, 0.0, kappa, arc_len);

        assert!(
            (x - 10.0).abs() < 0.001,
            "x = {x:.4}, expected 10.0 (one radius east)"
        );
        assert!(
            (z - 10.0).abs() < 0.001,
            "z = {z:.4}, expected 10.0 (one radius north)"
        );
        assert!(
            (theta - math::FRAC_PI_2).abs() < 0.001,
            "θ = {theta:.4}, expected π/2 (facing east)"
        );
    }

    #[test]
    fn left_arc_quarter_circle_ends_northwest_facing_west() {
        // κ=−0.1 → R=10 m, left turn (κ<0). Start (0,0) heading +Z (north).
        // Mirror of the right-arc test — confirms the κ sign convention.
        //
        //     Z↑
        //      │
        // ←(−10,10)●
        //      ╰──╮  │
        //        ╰─╮ │
        //          ╰─●──→ X
        //           (0,0)
        //
        // From the integral:
        //   x = (cos 0 − cos(−π/2)) / (−0.1) = (1 − 0) / (−0.1) = −10
        //   z = (sin(−π/2) − sin 0) / (−0.1) = (−1 − 0) / (−0.1) = 10
        //   θ = −π/2  (facing west)

        let kappa = -0.1_f32;
        let radius = 1.0 / kappa.abs();
        let arc_len = radius * math::FRAC_PI_2;

        let (x, z, theta) = integrate_arc(0.0, 0.0, 0.0, kappa, arc_len);

        assert!(
            (x - (-10.0)).abs() < 0.001,
            "x = {x:.4}, expected −10.0 (one radius west)"
        );
        assert!(
            (z - 10.0).abs() < 0.001,
            "z = {z:.4}, expected 10.0 (one radius north)"
        );
        assert!(
            (theta - (-math::FRAC_PI_2)).abs() < 0.001,
            "θ = {theta:.4}, expected −π/2 (facing west)"
        );
    }

    // ── integrate_track ───────────────────────────────────────────────────

    #[test]
    fn empty_segment_list_yields_empty_table() {
        // The exact invariant from_polyline's is_empty() guard relies on: 0 segments → the loop
        // never runs and no final endpoint is pushed → empty table. (integrate_track never returns
        // exactly 1 sample: 0 segs → 0, ≥1 seg → ≥2.)
        assert!(integrate_track(&[], SEGMENT_LENGTH).is_empty());
    }

    #[test]
    fn segment_boundary_position_and_heading_are_seamless() {
        // The arc in segment 2 must begin exactly where segment 1 ended.
        // This verifies that integrate_track threads (x0, z0, θ0) across
        // the boundary correctly — not from the origin, not from an approximation.
        //
        //  Z↑   ·· straight ··●(0,5) ╭─ arc sample at (0.612, 7.397)
        //   │                  ╰──╮
        //   ●────────────────────→ X
        //  (0,0)
        //
        // Track: Straight(5 m) → Arc{κ=0.2, 5 m}, ds=2.5 m.
        //
        // Straight ends at (0, 5), θ=0.
        // Arc sample at u=2.5 m from that boundary:
        //   θ = 0 + 0.2×2.5 = 0.5 rad
        //   x = (cos 0 − cos 0.5) / 0.2 = (1 − 0.8776) / 0.2 ≈ 0.612
        //   z = 5 + (sin 0.5 − sin 0) / 0.2 = 5 + 0.4794/0.2 ≈ 7.397
        //
        // If the boundary were wrong (arc started from origin), x and z would differ.

        let samples = integrate_track(
            &[
                TrackSegment {
                    length: 5.0,
                    kind: SegmentKind::Straight,
                    slope: 0.0,
                    slope_rate: 0.0,
                },
                TrackSegment {
                    length: 5.0,
                    kind: SegmentKind::Arc { curvature: 0.2 },
                    slope: 0.0,
                    slope_rate: 0.0,
                },
            ],
            2.5,
        );

        // Sparse straights: the Straight emits ONE sample (s=0); the Arc emits s=5.0 and
        // s=7.5; then the explicit final endpoint (s=10). So the arc sample at u=2.5 m is
        // samples[2], not samples[3].
        let arc_mid = &samples[2];

        assert!(
            (arc_mid.heading - 0.5).abs() < 0.001,
            "θ = {:.4}, expected 0.5 rad",
            arc_mid.heading
        );
        assert!(
            (arc_mid.center.x - 0.612).abs() < 0.001,
            "x = {:.4}, expected ≈0.612",
            arc_mid.center.x
        );
        assert!(
            (arc_mid.center.z - 7.397).abs() < 0.001,
            "z = {:.4}, expected ≈7.397",
            arc_mid.center.z
        );
    }

    #[test]
    fn straight_emits_one_sample_arc_steps_per_ds() {
        // Adaptive sampling (the merge): each Straight → 1 sample (its start), each Arc →
        // ⌈len/ds⌉ samples, plus ONE explicit final endpoint closing the whole track.
        let samples = integrate_track(
            &[
                TrackSegment {
                    length: 20.0,
                    kind: SegmentKind::Straight,
                    slope: 0.0,
                    slope_rate: 0.0,
                },
                TrackSegment {
                    length: 30.0,
                    kind: SegmentKind::Arc { curvature: 0.05 },
                    slope: 0.0,
                    slope_rate: 0.0,
                },
                TrackSegment {
                    length: 50.0,
                    kind: SegmentKind::Straight,
                    slope: 0.0,
                    slope_rate: 0.0,
                },
            ],
            0.5,
        );

        // straight(1) + arc(⌈30/0.5⌉=60) + straight(1) + final(1) = 63
        assert_eq!(samples.len(), 63, "sample count");
        assert_eq!(samples[0].arc_length, 0.0); // straight 1 → one entry at its start
        assert_eq!(samples[1].arc_length, 20.0); // arc start (straight 1 closed by this)
        assert_eq!(samples[60].arc_length, 49.5); // arc last interior step = 20 + 59·0.5
        assert_eq!(samples[61].arc_length, 50.0); // straight 2 → one entry (closes the arc)
        assert_eq!(samples[62].arc_length, 100.0); // explicit final endpoint (20+30+50)
        assert_eq!(samples[62].curvature, 0.0); // last segment is a straight
    }

    // ── Elevation (slope integration + surface_length) ───────────────────────────

    #[test]
    fn constant_slope_integrates_rise_and_surface_length() {
        // A 50 m HORIZONTAL straight at slope g = 0.08 (rise per horizontal metre):
        //   rise           = g · L        = 0.08 · 50  = 4.0 m
        //   surface_length = √(1+g²) · L  = √1.0064 · 50 ≈ 50.16 m   (the slant hypotenuse)
        // A Straight emits only its start (s=0); the explicit final endpoint (s=50) carries
        // the integrated y and surface_length.
        let g = 0.08_f32;
        let len = 50.0_f32;
        let samples = integrate_track(
            &[TrackSegment {
                length: len,
                kind: SegmentKind::Straight,
                slope: g,
                slope_rate: 0.0,
            }],
            SEGMENT_LENGTH,
        );

        let end = samples.last().unwrap();
        assert_eq!(end.arc_length, len, "arc_length stays HORIZONTAL (= L)");
        assert!(
            (end.center.y - g * len).abs() < 1e-4,
            "rise = g·L = 4.0, got {}",
            end.center.y
        );
        let expected_surface = len * (1.0 + g * g).sqrt(); // ≈ 50.16
        assert!(
            (end.surface_length - expected_surface).abs() < 1e-3,
            "surface_length = √(1+g²)·L ≈ {expected_surface}, got {}",
            end.surface_length
        );
        assert!(
            end.surface_length > end.arc_length,
            "a climb's surface distance exceeds its horizontal run"
        );
    }

    #[test]
    fn level_segment_keeps_y_zero_and_surface_equals_arc() {
        // g = 0 ⇒ √(1+0²) = 1: the road stays flat and the two rulers coincide —
        // y ≡ 0 and surface_length ≡ arc_length everywhere (the flat-road invariant that
        // keeps every existing slope-0.0 site byte-identical).
        let samples = integrate_track(
            &[TrackSegment {
                length: 50.0,
                kind: SegmentKind::Straight,
                slope: 0.0,
                slope_rate: 0.0,
            }],
            SEGMENT_LENGTH,
        );
        for p in &samples {
            assert!(p.center.y.abs() < 1e-6, "level road stays at y=0");
            assert!(
                (p.surface_length - p.arc_length).abs() < 1e-6,
                "level road: surface_length == arc_length"
            );
        }
    }

    #[test]
    fn climb_then_descend_returns_to_base_elevation() {
        // +0.08 for 50 m, then −0.08 for 50 m: a symmetric hill.
        //   crest (end of seg 1, s=50):  y = +0.08·50          = +4.0 m
        //   base  (end of seg 2, s=100): y = 4.0 + (−0.08·50)  =  0.0 m   (telescopes to net 0,
        //                                                       like the heading sum)
        // Two straights ⇒ samples = [s=0 y=0, s=50 y=+4 (crest), s=100 y=0 (base)].
        let samples = integrate_track(
            &[
                TrackSegment {
                    length: 50.0,
                    kind: SegmentKind::Straight,
                    slope: 0.08,
                    slope_rate: 0.0,
                },
                TrackSegment {
                    length: 50.0,
                    kind: SegmentKind::Straight,
                    slope: -0.08,
                    slope_rate: 0.0,
                },
            ],
            SEGMENT_LENGTH,
        );

        let crest = &samples[1]; // start of seg 2 = far end of the climb
        let base = samples.last().unwrap(); // explicit final endpoint
        assert_eq!(crest.arc_length, 50.0);
        assert!(
            (crest.center.y - 4.0).abs() < 1e-4,
            "crest y = +4.0, got {}",
            crest.center.y
        );
        assert_eq!(base.arc_length, 100.0);
        assert!(
            base.center.y.abs() < 1e-4,
            "returns to base y = 0, got {}",
            base.center.y
        );
        // surface_length never decreases — it sums the slant of BOTH segments (a descent is
        // still positive distance travelled): 2 · √(1+g²) · 50 ≈ 100.32 m.
        let expected_surface = 100.0_f32 * (1.0 + 0.08_f32 * 0.08).sqrt();
        assert!(
            (base.surface_length - expected_surface).abs() < 1e-3,
            "surface_length = 2·√(1+g²)·50 ≈ {expected_surface}, got {}",
            base.surface_length
        );
    }

    // ── SlopeRamp (slope_rate ramps the slope ⇒ quadratic y, the parabolic vertical curve) ──

    #[test]
    fn slope_rate_ramps_slope_into_a_parabolic_crest() {
        // A 40 m straight whose slope RAMPS: g(u) = 0.08 − 0.004·u (slope_rate = −0.004 /m).
        //   y(u) = 0.08·u − 0.002·u²   (closed-form quadratic — the parabolic vertical curve)
        //   peak where g(u)=0:  u = 0.08/0.004 = 20 m  →  y(20) = 1.6 − 0.8 = 0.8 m
        //   far end:            y(40) = 3.2 − 3.2 = 0.0 m  (symmetric crest, descends back to 0)
        // Because y is QUADRATIC the straight must TESSELLATE (a single chord would cut the curve),
        // so it emits ⌈40/0.5⌉ interior samples — NOT the one merged sample a flat straight emits.
        let samples = integrate_track(
            &[TrackSegment {
                length: 40.0,
                kind: SegmentKind::Straight,
                slope: 0.08,
                slope_rate: -0.004,
            }],
            SEGMENT_LENGTH,
        );

        // It tessellated: a ramped straight is NOT merged to a single (start) sample.
        assert!(
            samples.len() > 3,
            "a ramped straight tessellates, got {} samples",
            samples.len()
        );

        // y(u) matches the closed-form quadratic at u = 0, 10 (mid-climb), 20 (crest), 40 (far end).
        let y_quad = |u: f32| 0.08 * u - 0.002 * u * u;
        let at = |s: f32| {
            samples
                .iter()
                .find(|p| (p.arc_length - s).abs() < 1e-3)
                .unwrap_or_else(|| panic!("no sample at s = {s}"))
        };
        for u in [0.0_f32, 10.0, 20.0, 40.0] {
            let got = at(u).center.y;
            assert!(
                (got - y_quad(u)).abs() < 1e-3,
                "y({u}) = {got}, expected {} (quadratic)",
                y_quad(u)
            );
        }
        assert!(
            (at(20.0).center.y - 0.8).abs() < 1e-3,
            "crest peaks at y(20) = 0.8"
        );
        assert!(
            at(40.0).center.y.abs() < 1e-3,
            "symmetric crest returns to y = 0 at u = 40"
        );

        // surface_length is monotonic non-decreasing (slant distance only grows along the ramp).
        for w in samples.windows(2) {
            assert!(
                w[1].surface_length >= w[0].surface_length - 1e-6,
                "surface_length monotonic: {} → {}",
                w[0].surface_length,
                w[1].surface_length
            );
        }

        // …and lands at the TRUE slant length: strictly above the 40 m horizontal run, yet below
        // the all-steepest envelope 40·√(1+0.08²) ≈ 40.13 m (|slope| ≤ 0.08 everywhere). This is the
        // assert with teeth — a wrong du or g(u) in the accumulator escapes "monotonic" but not this
        // band. (Exact ∫₀⁴⁰√(1+g²)du ≈ 40.043 m; the per-step left-endpoint sum lands inside it.)
        let end = samples.last().unwrap();
        assert!(
            end.surface_length > end.arc_length
                && end.surface_length < 40.0 * (1.0 + 0.08_f32 * 0.08).sqrt(),
            "ramp surface {} must sit in (40, 40.13)",
            end.surface_length
        );
    }

    #[allow(clippy::float_cmp)] // the regression asserts BIT-for-bit equality on purpose
    #[test]
    fn zero_slope_rate_is_byte_identical_to_constant_slope() {
        // slope_rate = 0 must reproduce hills EXACTLY: a Straight stays merged (1 start sample +
        // 1 final endpoint = 2), y is the linear g·L, surface the closed form √(1+g²)·L — bit-for-
        // bit, not merely within tolerance (the regression that protects every existing flat site).
        let g = 0.08_f32;
        let len = 50.0_f32;
        let samples = integrate_track(
            &[TrackSegment {
                length: len,
                kind: SegmentKind::Straight,
                slope: g,
                slope_rate: 0.0,
            }],
            SEGMENT_LENGTH,
        );

        assert_eq!(
            samples.len(),
            2,
            "a constant-slope straight stays merged (start + endpoint)"
        );
        let end = samples.last().unwrap();
        assert_eq!(end.center.y, g * len, "y = g·L bit-for-bit");
        assert_eq!(
            end.surface_length,
            len * (1.0 + g * g).sqrt(),
            "surface = √(1+g²)·L bit-for-bit"
        );
    }

    #[test]
    fn a_slope_rate_crest_is_smooth_no_roof_peak() {
        // A slope_rate crest is C¹-smooth — no sharp slope jump across the top. A climb whose slope
        // eases +0.08 → 0 by its end, then a descent easing 0 → −0.08: the boundary slopes MATCH (both
        // 0), so the per-sample slope changes GRADUALLY across the crest. A constant +0.08 → −0.08
        // boundary would instead show a ~0.16 discontinuity in the discrete slope.
        let segs = [
            TrackSegment {
                length: 100.0,
                kind: SegmentKind::Straight,
                slope: 0.08,
                slope_rate: -0.0008, // eases +8% → 0 over 100 m
            },
            TrackSegment {
                length: 50.0,
                kind: SegmentKind::Straight,
                slope: 0.0,
                slope_rate: -0.0016, // eases 0 → −8% over 50 m
            },
        ];
        let s = integrate_track(&segs, SEGMENT_LENGTH);

        // Largest change in discrete slope (Δy/Δs) between ADJACENT steps. On a rounded crest each
        // step's slope differs from its neighbour by ≈ slope_rate·ds ≤ 0.0016·0.5 = 0.0008 — far
        // below a roof-peak's 0.16. A small bound proves "smooth, no crease" numerically.
        let mut prev_slope: Option<f32> = None;
        let mut max_jump = 0.0_f32;
        for w in s.windows(2) {
            let ds_arc = w[1].arc_length - w[0].arc_length;
            if ds_arc < 1e-6 {
                continue;
            }
            let slope = (w[1].center.y - w[0].center.y) / ds_arc;
            if let Some(p) = prev_slope {
                max_jump = max_jump.max((slope - p).abs());
            }
            prev_slope = Some(slope);
        }
        assert!(
            max_jump < 0.01,
            "rounded crest: adjacent-step slope jump must be < 0.01 (a roof-peak is ~0.16), got {max_jump}"
        );
    }

    #[allow(clippy::float_cmp)]
    #[test]
    fn constant_slope_arc_is_byte_identical_per_step() {
        // A constant-slope ARC must stay bit-for-bit on the closed form — y = g·u, surface =
        // √(1+g²)·u — at EVERY step. This is the multi-step case an always-accumulate integrator breaks.
        let g = 0.2_f32;
        let slant = (1.0 + g * g).sqrt();
        let arc = integrate_track(
            &[TrackSegment {
                length: 30.0,
                kind: SegmentKind::Arc { curvature: 0.05 },
                slope: g,
                slope_rate: 0.0,
            }],
            SEGMENT_LENGTH,
        );
        assert_eq!(
            arc.len(),
            61,
            "⌈30/0.5⌉ interior steps + the explicit endpoint"
        );
        for (i, p) in arc.iter().enumerate() {
            let u = (i as f32 * SEGMENT_LENGTH).min(30.0);
            assert_eq!(p.center.y, g * u, "closed-form y bit-for-bit at every step");
            assert_eq!(
                p.surface_length,
                slant * u,
                "closed-form surface bit-for-bit at every step"
            );
        }
    }

    #[test]
    fn subthreshold_ramp_rise_is_integrated_not_dropped() {
        // A sub-threshold ramp (|r| < RAMP_EPSILON) must still integrate its rise — RAMP_EPSILON gates
        // the surface form and merge, NEVER the height. The dropped ½·r·L² is significant because L is
        // large: r = -5e-7 over L = 3000 m ⇒ ½·5e-7·3000² = 2.25 m.
        let l = 3000.0_f32;
        let r = -5e-7_f32;
        let segs = [TrackSegment {
            length: l,
            kind: SegmentKind::Straight,
            slope: 0.05,
            slope_rate: r,
        }];
        let s = integrate_track(&segs, SEGMENT_LENGTH);
        let got = s.last().unwrap().center.y;
        let want = 0.05 * l + 0.5 * r * l * l; // closed-form quadratic rise
        assert!(
            (got - want).abs() < 0.05,
            "sub-threshold ramp rise must be integrated: got {got}, want {want}"
        );
    }
}
