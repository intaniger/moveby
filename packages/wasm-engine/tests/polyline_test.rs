//! Polyline-importer unit tests. All tests live in `tests/`, so the test-only helpers — the f64
//! centreline integrator `centerline_xz` and the Stage-4b run-merge — live here too rather than in
//! `src/`.

use wasm_engine::polyline::{
    decode, decode_elevation, dedupe, encoded_to_segments, xz_to_segments,
};
use wasm_engine::track::{SegmentKind, TrackSegment};

// f64 version of track::integrate_arc, for centerline_xz. Identical math; the shipped f32 version
// feeds the render pipeline, this f64 one keeps the reconstruction tests precise.
fn integrate_arc_f64(x0: f64, z0: f64, theta0: f64, k: f64, u: f64) -> (f64, f64, f64) {
    if k.abs() < 1e-9 {
        (x0 + theta0.sin() * u, z0 + theta0.cos() * u, theta0)
    } else {
        let theta = theta0 + k * u;
        (
            x0 + (theta0.cos() - theta.cos()) / k,
            z0 + (theta.sin() - theta0.sin()) / k,
            theta,
        )
    }
}

// Uniformly sample a track's centreline at a fixed arc-length step `ds`, on a uniform grid the
// importer can recover accurately — unlike integrate_track, which is adaptive (one point per Straight).
// Returns (x, z) in f64 to avoid ULP blowup at large coordinates: at x≈20 m the f32 ULP is ~2e-6 m,
// which can make a 0.05 m chord measure above 0.05 m in f32 and break n_steps=ceil(chord/ds) in the
// reconstruction tests.
fn centerline_xz(segments: &[TrackSegment], ds: f32) -> Vec<(f64, f64)> {
    let mut pts = Vec::new();
    let mut x0 = 0.0_f64;
    let mut z0 = 0.0_f64;
    let mut th0 = 0.0_f64;
    let ds = ds as f64;

    pts.push((x0, z0));

    for seg in segments {
        let k = match seg.kind {
            SegmentKind::Straight => 0.0_f64,
            SegmentKind::Arc { curvature } => curvature as f64,
        };
        let seg_len = seg.length as f64;
        let n_steps = (seg_len / ds).ceil() as usize;
        for step in 1..=n_steps {
            let u = (step as f64 * ds).min(seg_len);
            let (x, z, _) = integrate_arc_f64(x0, z0, th0, k, u);
            pts.push((x, z));
        }
        let (xe, ze, the) = integrate_arc_f64(x0, z0, th0, k, seg_len);
        x0 = xe;
        z0 = ze;
        th0 = the;
    }

    pts
}

// Stage 4b — merge consecutive same-class edges into runs (compact, lossy).
//
// Each run's curvature = total-turn / total-length, which conserves heading at any threshold.
// kappa_straight_max: |κ| below this → treated as straight for merge purposes.
fn stage_4b_run_merge(segments: &[TrackSegment], kappa_straight_max: f32) -> Vec<TrackSegment> {
    #[derive(PartialEq, Clone, Copy)]
    enum Class {
        Straight,
        Left,
        Right,
    }

    fn classify(kappa: f32, max: f32) -> Class {
        if kappa.abs() < max {
            Class::Straight
        } else if kappa < 0.0 {
            Class::Left
        } else {
            Class::Right
        }
    }

    fn kappa_of(seg: &TrackSegment) -> f32 {
        match seg.kind {
            SegmentKind::Straight => 0.0,
            SegmentKind::Arc { curvature } => curvature,
        }
    }

    fn make_seg(cls: Class, length: f32, turn: f32) -> TrackSegment {
        let kappa = if length > 1e-6 { turn / length } else { 0.0 };
        TrackSegment {
            length,
            kind: match cls {
                Class::Straight => SegmentKind::Straight,
                _ => SegmentKind::Arc { curvature: kappa },
            },
            slope: 0.0,
            slope_rate: 0.0,
        }
    }

    if segments.is_empty() {
        return Vec::new();
    }

    let mut result = Vec::new();
    let mut run_length = 0.0_f32;
    let mut run_turn = 0.0_f32;
    let mut run_class = classify(kappa_of(&segments[0]), kappa_straight_max);

    for seg in segments {
        let k = kappa_of(seg);
        let cls = classify(k, kappa_straight_max);
        if cls != run_class {
            result.push(make_seg(run_class, run_length, run_turn));
            run_length = 0.0;
            run_turn = 0.0;
            run_class = cls;
        }
        run_length += seg.length;
        run_turn += k * seg.length;
    }
    result.push(make_seg(run_class, run_length, run_turn));

    result
}

// ── Stage 0b: elevation channel (decode_elevation) test scaffolding ────────────────────────────
// The cross-language contract — the RFC's "one shared fixture", whose inverse the TS producer asserts.
const CONFORMANCE_PROFILE: [f32; 4] = [0.0, 4.4, 4.4, 2.0];
const CONFORMANCE_STRING: &str = "?wA?n@";

// Test-only inverse of the channel, existing only to drive the round-trip property over many profiles.
// The SHIPPED encoder is the TypeScript producer; this one is pinned to the conformance fixture
// (`the_test_encoder_matches_the_conformance_string`) so it cannot silently drift from it.
fn encode_elevation(elevs: &[f32]) -> String {
    let mut out = String::new();
    let mut prev = 0i64;
    for &m in elevs {
        let dm = (m * 10.0).round() as i64;
        let d = dm - prev;
        prev = dm;
        let mut v = (d << 1) ^ (d >> 63); // zigzag → non-negative
        while v >= 0x20 {
            out.push(((0x20 | (v & 0x1f)) as u8 + 63) as char);
            v >>= 5;
        }
        out.push((v as u8 + 63) as char);
    }
    out
}

// Assert two elevation profiles agree within a tolerance — in metres, so failures read in metres.
fn assert_profile(actual: Vec<f32>, expected: &[f32], tol_m: f32, what: &str) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "{what}: expected {} points, got {}",
        expected.len(),
        actual.len()
    );
    for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
        assert!(
            (a - e).abs() <= tol_m,
            "{what}: point {i} = {a} m, expected {e} m (±{tol_m} m)"
        );
    }
}

// Total heading change Σ κ_i·L_i over a track, in radians (f64, for the reconstruction tests). A
// Straight contributes 0; an Arc contributes curvature·length. One named sum so a SegmentKind change
// touches one place. (Stage-4b's merge-conservation sum is NOT this — it sums in f32 to mirror the
// merge's own arithmetic.)
fn total_turn(segments: &[TrackSegment]) -> f64 {
    segments
        .iter()
        .map(|s| match s.kind {
            SegmentKind::Straight => 0.0_f64,
            SegmentKind::Arc { curvature } => curvature as f64 * s.length as f64,
        })
        .sum()
}

mod tests {
    use super::*;
    use std::f64::consts as math;

    // ── Stage 0: decoder ─────────────────────────────────────────────────────────

    #[test]
    fn decodes_polyline_algorithm_example() {
        // Google's published encode/decode example (polyline algorithm page).
        // Encoded string for (38.5, -120.2), (40.7, -120.95), (43.252, -126.453).
        let pts = decode("_p~iF~ps|U_ulLnnqC_mqNvxq`@");
        assert_eq!(pts.len(), 3, "expected 3 points");
        assert!((pts[0].0 - 38.5).abs() < 1e-5, "pt0 lat={:.5}", pts[0].0);
        assert!(
            (pts[0].1 - (-120.2)).abs() < 1e-5,
            "pt0 lng={:.5}",
            pts[0].1
        );
        assert!((pts[1].0 - 40.7).abs() < 1e-5, "pt1 lat={:.5}", pts[1].0);
        assert!(
            (pts[1].1 - (-120.95)).abs() < 1e-5,
            "pt1 lng={:.5}",
            pts[1].1
        );
        assert!((pts[2].0 - 43.252).abs() < 1e-5, "pt2 lat={:.5}", pts[2].0);
        assert!(
            (pts[2].1 - (-126.453)).abs() < 1e-5,
            "pt2 lng={:.5}",
            pts[2].1
        );
    }

    #[test]
    fn decode_does_not_panic_on_truncated_varint() {
        // Fail-loud (§3) on untrusted input whose final varint is truncated mid-chunk: decode() must
        // keep the complete point and drop the truncated one, never index past the end and panic.
        // Here the trailing '_' (0x5F → b = 32, continuation bit set) has no following byte. A loop that
        // breaks only on `b < 32` would read one byte past the end and panic — reachable from
        // #[wasm_bindgen] Engine::from_polyline(untrusted_str), poisoning the instance.
        let pts = decode("_p~iF~ps|U_");
        assert_eq!(
            pts.len(),
            1,
            "kept the complete point, dropped the truncated trailing one"
        );
    }

    #[test]
    fn decode_ends_at_an_over_long_varint_and_at_a_coordinate_overflow() {
        // The 2026-11-29 review (F3): the string also arrives inside an UNTRUSTED track file (the ROUTE
        // section), so an over-long varint must not shift by 65 — that panicked in a debug build
        // (`polyline.rs`, the shift) and mis-decoded in a release one (latitudes of −9.2e13°). It now
        // ends the decode exactly where a truncated varint always has, and a delta that overflows the
        // accumulated i64 coordinate ends it the same way (`checked_add`).
        //
        // A 14-chunk varint: 14 '_' (0x5F → b = 32, continuation set), then 'p' (b = 47, also
        // continued), then '?' (b = 0, terminator). Before the fix, the 14th chunk shifted by 65.
        let good = "_p~iF~ps|U"; // one clean point, (38.5, −120.2)
        let over_long = "_".repeat(14) + "p?";
        assert_eq!(
            decode(&(good.to_owned() + &over_long)),
            decode(good),
            "an over-long varint ends the decode — the clean point is kept, the garbage is dropped"
        );
        // Three deltas of −2^62: lat goes 0 → −2^62 → −2^63, and the third add overflows i64
        // (panicked "attempt to add with overflow" in a debug build before the fix).
        let big = format!("{}G?", "_".repeat(12)); // 12 continued zeros, then chunk 8, then lng 0
        assert_eq!(
            decode(&big.repeat(3)),
            decode(&big.repeat(2)),
            "a coordinate overflow ends the decode — the first two (huge) points are kept"
        );
        // The elevation channel rides the same reader: it truncates, never panics, and its shortened
        // length is what makes a mismatched channel reject downstream (ELEV_MISMATCH).
        assert_eq!(
            decode_elevation(&over_long),
            decode_elevation(""),
            "an over-long elevation varint yields nothing"
        );
    }

    #[test]
    fn encoded_to_segments_empty_input_yields_no_segments() {
        // The seam from_polyline's is_empty() guard relies on: empty / <2-point input decodes
        // to no segments, so integrate_track builds an empty table → the guard fires.
        assert!(encoded_to_segments("", None).unwrap().is_empty());
    }

    // ── Stage 2: bearing ──────────────────────────────────────────────────────────

    #[test]
    fn bearing_is_compass_from_north() {
        // atan2(Δx_east, Δz_north) gives compass bearing from north (clockwise).
        //
        //   N↑          bearing
        //   │  ← due north  →  0
        //   └─→ E  ← due east  →  π/2
        //
        // Due south: atan2(0, -1) = π (or -π on some platforms); both are correct.
        // Due west:  atan2(-1, 0) = -π/2.
        let bearing = |dx: f64, dz: f64| -> f64 { dx.atan2(dz) };

        assert!((bearing(0.0, 1.0)).abs() < 1e-10, "north = 0");
        assert!(
            (bearing(1.0, 0.0) - math::FRAC_PI_2).abs() < 1e-10,
            "east = π/2"
        );
        assert!(
            (bearing(0.0, -1.0).abs() - math::PI).abs() < 1e-10,
            "south = ±π"
        );
        assert!(
            (bearing(-1.0, 0.0) + math::FRAC_PI_2).abs() < 1e-10,
            "west = -π/2"
        );
    }

    // ── Stage 4a: curvature recovery ─────────────────────────────────────────────

    #[test]
    fn curvature_recovers_circle_radius() {
        // Synthesize a quarter-circle right arc: R=100 m, κ=+0.01.
        // Starting at origin heading north, turning clockwise (right).
        //
        //  Z↑
        //   │●─────────────────────────────────────────────────●(100,100)
        //   │(0,0)           arc: x=R(1−cosα), z=R·sinα
        //   └─────────────────────────────────────────────────→ X
        //
        // Heading at arc-length s: θ = s/R. Endpoint: (R, R) heading π/2 (east). ✓
        let r = 100.0_f64;
        let kappa = 1.0 / r; // 0.01
        let arc_len = r * math::FRAC_PI_2; // ≈157 m
        let ds = 1.0_f64;
        let n = (arc_len / ds).ceil() as usize + 1;

        let pts: Vec<(f64, f64)> = (0..n)
            .map(|i| {
                let s = (i as f64 * ds).min(arc_len);
                let alpha = s / r; // sweep angle = heading at s
                (r * (1.0 - alpha.cos()), r * alpha.sin())
            })
            .collect();

        let segments = xz_to_segments(&pts, &vec![0.0; pts.len()]);

        // Heading conservation: Σ κ_i·L_i must equal π/2 (quarter circle).
        let total_turn = total_turn(&segments);
        let total_len: f64 = segments.iter().map(|s| s.length as f64).sum();
        let avg_kappa = total_turn / total_len;

        let kappa_err = (avg_kappa - kappa).abs();
        println!("circle R={r} m: avg κ={avg_kappa:.6} expected {kappa:.6}, err={kappa_err:.2e}");
        assert!(avg_kappa > 0.0, "right-arc κ must be positive");
        // At ds=1 m on R=100 m the endpoint-half-turn effect introduces ~0.3% error;
        // 1% is a generous cap that still catches a sign flip or wrong formula.
        assert!(
            kappa_err < kappa * 0.01,
            "κ recovery error {kappa_err:.2e} > 1% of {kappa:.6}"
        );
    }

    // ── Round-trip ────────────────────────────────────────────────────────────────

    #[test]
    fn round_trips_engine_track() {
        // Known two-arc track: right bend then sharper left bend.
        // Net heading = 0.05·30 + (−0.08)·30 = +1.5 − 2.4 = −0.9 rad. Total = 60 m.
        //
        // Pipeline:
        //   known segments
        //     → centerline_xz at ds=0.5 m → 121 uniformly-spaced XZ points
        //     → xz_to_segments (importer stages 2–4a) → 120 recovered segments
        //     → centerline_xz at ds=0.5 m → reconstruction
        //   Check heading conservation and max pointwise error < 0.2 m.
        let known = [
            TrackSegment {
                length: 30.0,
                kind: SegmentKind::Arc { curvature: 0.05 },
                slope: 0.0,
                slope_rate: 0.0,
            },
            TrackSegment {
                length: 30.0,
                kind: SegmentKind::Arc { curvature: -0.08 },
                slope: 0.0,
                slope_rate: 0.0,
            },
        ];

        // ds=0.05 m: at endpoint edges the half-turn effect gives a heading deficit of
        // κ₁·ds/2 = 0.05·0.05/2 = 0.00125 rad → max lateral drift ≈ 0.00125·60 ≈ 0.075 m < 0.2 m.
        // (At ds=0.5 m the deficit would be 0.0125 rad → ~0.75 m drift, exceeding threshold.)
        // f64 arithmetic in centerline_xz avoids ULP chord-inflation (f32 at x≈20 m has
        // ULP≈2e-6, which can push a 0.05 m chord above ds and create phantom extra steps).
        let ds = 0.05_f32;

        // centerline_xz returns f64 — uniform ds steps, no adaptive gaps.
        let pts = centerline_xz(&known, ds);
        let recovered = xz_to_segments(&pts, &vec![0.0; pts.len()]);

        // Importer's Σ κ_i·L_i = (last-edge bearing − first-edge bearing) ≠ original Σκ·L
        // (endpoint edges get only half their turn). Just log for reference.
        let recovered_heading = total_turn(&recovered);
        println!("recovered heading: {recovered_heading:.5} rad (original arc Σκ·L = -0.90000)");

        // Reconstruct in f64 at the same ds. Point counts must match (both use same ds and
        // f64 chords are always < ds, so n_steps=1 per recovered segment guaranteed).
        let recon = centerline_xz(&recovered, ds);
        println!(
            "pts.len()={} recon.len()={} recovered_segs={}",
            pts.len(),
            recon.len(),
            recovered.len()
        );
        assert_eq!(
            pts.len(),
            recon.len(),
            "point count mismatch — n_steps>1 in reconstruction"
        );

        let max_err = pts
            .iter()
            .zip(recon.iter())
            .map(|(&(x1, z1), &(x2, z2))| ((x1 - x2).powi(2) + (z1 - z2).powi(2)).sqrt())
            .fold(0.0_f64, f64::max);

        println!("round-trip max reconstruction error: {max_err:.4} m (ds={ds} m)");
        assert!(
            max_err < 0.2,
            "reconstruction error {max_err:.4} m exceeds 0.2 m"
        );
    }

    // ── Stage 4b: run-merge ───────────────────────────────────────────────────────

    #[test]
    fn run_merge_groups_same_class_and_conserves_heading() {
        // Three straight + one arc + three straight: merge should produce 3 segments
        // (S-runs collapse, single arc stays), and total heading = Σ κ·L is unchanged.
        let segments = [
            TrackSegment {
                length: 10.0,
                kind: SegmentKind::Straight,
                slope: 0.0,
                slope_rate: 0.0,
            },
            TrackSegment {
                length: 10.0,
                kind: SegmentKind::Straight,
                slope: 0.0,
                slope_rate: 0.0,
            },
            TrackSegment {
                length: 20.0,
                kind: SegmentKind::Arc { curvature: 0.05 },
                slope: 0.0,
                slope_rate: 0.0,
            },
            TrackSegment {
                length: 10.0,
                kind: SegmentKind::Straight,
                slope: 0.0,
                slope_rate: 0.0,
            },
        ];
        let merged = stage_4b_run_merge(&segments, 1e-3);
        assert_eq!(
            merged.len(),
            3,
            "S+S → 1 Straight, Arc, Straight = 3 segments"
        );

        let total_turn_orig: f32 = 0.05 * 20.0; // only the arc contributes
        let total_turn_merged: f32 = merged
            .iter()
            .map(|s| match s.kind {
                SegmentKind::Straight => 0.0,
                SegmentKind::Arc { curvature } => curvature * s.length,
            })
            .sum();
        assert!(
            (total_turn_merged - total_turn_orig).abs() < 1e-5,
            "heading conserved"
        );
    }

    // ── Highway 101 polyline ──────────────────────────────────────────────────────
    // 242 GPS points (241 chord edges), ~12 125 m.  Even varint count — clean, no truncation.
    const HIGHWAY_101_ENCODED: &str = r"ev`oBixkcRQoAQqBI_@m@wAmAeCYy@Kq@@g@Ju@vBoG\_BD}@[{JIwFK}AMcAa@sA[u@c@u@s@w@e@_@oAu@sCsAq@o@a@m@a@oAKm@Ey@A}GCwLIuAIy@YgBeBeHQiAIaAAuA?_ARaCPeALi@`B{ELw@LsAHuFBa@L{@TeAbA}C|AkGNw@B[A_ASaA{EaM]u@k@{@sBuBa@g@e@aAQy@MoA?qAJ_Ab@wBDm@@a@Ck@O_AQc@e@y@{@kAa@}@a@kAsBiHQc@Ye@gEaF]Ue@OWGc@Aq@Fm@P{@l@m@x@a@`@s@f@YNcAXyGn@{@Cc@Mc@Se@e@Q_@Os@Aa@?e@TaAb@kANq@F_@Dy@@oBMaAIYe@s@USYQk@Qc@GqBBc@G[I]Sa@W[g@Qk@Io@Am@B]Je@pBwD\aAR_APyA^qA\q@r@y@p@s@b@u@Pq@Fe@AsAScAc@{@SWo@g@k@WaASoAE[Ei@SWOWYOYOc@Eu@Bg@Pu@`CkGT_@n@s@l@]ZMh@Kd@CfDAf@I\M`@]Xc@Lk@Bm@Ca@QkAyBeLs@aDUy@Yo@Ya@_@_@_Am@gC{Ao@e@oAmA_AqA_@w@e@}AYuAIm@IwA@qAVuCTwAlB{GJi@PeBX}D@o@G_AUeA}D}IaBcDY}@McAQaKEc@Mk@Wm@wDiG_@a@o@[yA[s@_@[[MQO]Oq@CW@u@F]fAwDz@{B^m@r@s@v@i@fCuAt@g@tBeAvBmAX_@Z{@J]Fw@DcB@_ECkE?gEEo@UqAa@iAg@w@wB{Bw@_Au@aA}EkH{CyEoA{AyCeC";

    #[test]
    fn decodes_known_highway_101_points() {
        let pts = decode(HIGHWAY_101_ENCODED);
        assert_eq!(pts.len(), 242, "expected 242 GPS points");
        assert!(
            (pts[0].0 - 18.35891).abs() < 1e-5,
            "pt[0] lat={:.5}",
            pts[0].0
        );
        assert!(
            (pts[0].1 - 100.33557).abs() < 1e-5,
            "pt[0] lng={:.5}",
            pts[0].1
        );
        assert!(
            (pts[241].0 - 18.37831).abs() < 1e-5,
            "pt[241] lat={:.5}",
            pts[241].0
        );
        assert!(
            (pts[241].1 - 100.42689).abs() < 1e-5,
            "pt[241] lng={:.5}",
            pts[241].1
        );
    }

    #[test]
    fn imports_real_highway_101_polyline() {
        let segments = encoded_to_segments(HIGHWAY_101_ENCODED, None).unwrap();
        assert_eq!(
            segments.len(),
            241,
            "expected 241 edges (242 GPS points → 241 chords)"
        );

        let total_len: f32 = segments.iter().map(|s| s.length).sum();
        assert!(
            (total_len - 12125.0).abs() < 200.0,
            "total length {total_len:.0} m, expected ~12125 m"
        );

        // run-merge at kappa_straight_max = 1/500 (R ≥ 500 m → straight)
        let merged = stage_4b_run_merge(&segments, 1.0 / 500.0);
        assert_eq!(
            merged.len(),
            85,
            "expected 85 merged runs at R=500 m threshold"
        );

        // Total length must be exactly conserved by run-merge (it only groups, never drops).
        let orig_total: f32 = segments.iter().map(|s| s.length).sum();
        let merged_total: f32 = merged.iter().map(|s| s.length).sum();
        assert!(
            (orig_total - merged_total).abs() < 0.1,
            "total length not conserved by merge: orig={orig_total:.1} merged={merged_total:.1}"
        );
    }

    // ── Stage 0b: elevation channel (decode_elevation) ─────────────────────────────────────────

    #[test]
    fn an_omitted_channel_decodes_to_no_points() {
        // The channel is OPTIONAL: an empty string carries no elevation, so the road stays flat.
        assert!(decode_elevation("").is_empty());
    }

    #[test]
    fn the_conformance_string_decodes_to_the_conformance_profile() {
        // The cross-language contract — the TypeScript producer asserts the exact inverse of this.
        assert_profile(
            decode_elevation(CONFORMANCE_STRING),
            &CONFORMANCE_PROFILE,
            1e-4,
            "conformance",
        );
    }

    #[test]
    fn decoded_heights_are_absolute_metres_not_relative_deltas() {
        // Deltas are a wire detail. A road that climbs then returns must report the SAME absolute
        // height it started at — not a running difference.
        let road = [10.0, 12.0, 15.0, 12.0, 10.0];
        assert_profile(
            decode_elevation(&encode_elevation(&road)),
            &road,
            0.05,
            "absolute heights",
        );
    }

    #[test]
    fn downhill_and_below_sea_level_heights_survive() {
        // Negative deltas (downhill) and negative absolute heights (below the datum) round-trip — the
        // zig-zag step is what keeps a small negative step one byte.
        let road = [5.0, 0.0, -3.4, -3.4, -20.0];
        assert_profile(
            decode_elevation(&encode_elevation(&road)),
            &road,
            0.05,
            "below sea level",
        );
    }

    #[test]
    fn heights_are_stored_to_the_nearest_decimetre() {
        // The accepted precision tradeoff: 0.1 m steps, so round-trip error is ~half a decimetre
        // (≤0.05 m for these terrestrial values; the f32 product adds <1 mm at extreme altitude, e.g.
        // ~0.051 m near 8800 m) — far finer than the source DEM, so no real terrain detail is lost.
        let road = [0.04, 4.47, 4.42, 100.06, -7.99]; // none land on an exact decimetre
        assert_profile(
            decode_elevation(&encode_elevation(&road)),
            &road,
            0.05,
            "decimetre precision",
        );
    }

    #[test]
    fn a_truncated_channel_drops_the_cut_off_point_and_never_panics() {
        // FAIL-LOUD hygiene on the build-time-baked input (reaches Engine::from_polyline). A final varint
        // whose continuation bit is set but whose next byte is missing is DROPPED, not a panic.
        assert_eq!(decode_elevation("?_"), vec![0.0]); // "?" = one good point (0 m); "_" opens a varint that never closes
        assert!(decode_elevation("_").is_empty()); // a lone truncated varint yields nothing — still no panic
    }

    #[test]
    fn encode_then_decode_is_an_identity_within_a_decimetre_for_every_profile() {
        // THE headline property. Whatever the producer is handed, decoding what it encoded returns the
        // same road within tolerance — empty, flat, steep climbs, dives, and below zero.
        for road in [
            vec![],
            vec![0.0],
            vec![3.3, 3.3, 3.3, 3.3],        // flat
            vec![0.0, 100.0, 250.5, 1000.0], // big climbs → multi-byte varints
            vec![0.0, -50.0, -50.0, 7.7],    // dive, hold, rise
        ] {
            assert_profile(
                decode_elevation(&encode_elevation(&road)),
                &road,
                0.05,
                "round trip",
            );
        }
    }

    #[test]
    fn the_test_encoder_matches_the_conformance_string() {
        // Pins the test-only encoder to the SAME fixture as the shipped producer, so the round-trip
        // property above cannot pass on a self-consistent but wrong codec.
        assert_eq!(encode_elevation(&CONFORMANCE_PROFILE), CONFORMANCE_STRING);
    }

    // ── Stage 4: elevation → per-edge slope, dedupe in lockstep ──────────────────────

    #[test]
    fn xz_to_segments_smooths_elevation_into_c1_ramps_preserving_net_rise() {
        // Smoothing turns raw per-edge rises into C¹ ramps: each edge's slope is the smoothed VERTEX
        // tangent ḡ (plain-secant construction), ramping to the next vertex's. East line, 10 m edges;
        // raw edge rises +1, +2, 0.
        //   vertex tangents:  ḡ0 = 1/10 = 0.10,   ḡ1 = (103−100)/20 = 0.15,
        //                     ḡ2 = (103−101)/20 = 0.10,   ḡ3 = 0.0
        //   ⇒ edge0 ramps 0.10→0.15, edge1 0.15→0.10, edge2 0.10→0.0  (each end == next start: C¹)
        let pts = [(0.0, 0.0), (10.0, 0.0), (20.0, 0.0), (30.0, 0.0)];
        let elevs = [100.0_f32, 101.0, 103.0, 103.0]; // absolute base +100 m cancels in every diff
        let segs = xz_to_segments(&pts, &elevs);
        assert_eq!(segs.len(), 3);

        // Segment slopes are the vertex tangents (start-of-edge), NOT the raw per-edge slopes.
        assert!(
            (segs[0].slope - 0.10).abs() < 1e-5,
            "ḡ0 = 0.10, got {}",
            segs[0].slope
        );
        assert!(
            (segs[1].slope - 0.15).abs() < 1e-5,
            "ḡ1 = 0.15, got {}",
            segs[1].slope
        );
        assert!(
            (segs[2].slope - 0.10).abs() < 1e-5,
            "ḡ2 = 0.10, got {}",
            segs[2].slope
        );

        // C¹: each edge's END slope (slope + slope_rate·L) equals the NEXT edge's START slope.
        for i in 0..segs.len() - 1 {
            let end = segs[i].slope + segs[i].slope_rate * segs[i].length;
            assert!(
                (end - segs[i + 1].slope).abs() < 1e-5,
                "C¹ at boundary {i}: edge end {end} ≠ next start {}",
                segs[i + 1].slope
            );
        }

        // Net rise telescopes to e_last − e_first = +3 m, though smoothing redistributes it — the
        // per-edge rise is now the QUADRATIC integral slope·L + ½·slope_rate·L², not slope·L.
        let net: f32 = segs
            .iter()
            .map(|s| s.slope * s.length + 0.5 * s.slope_rate * s.length * s.length)
            .sum();
        assert!(
            (net - 3.0).abs() < 1e-4,
            "net rise telescopes to +3 m, got {net}"
        );
    }

    #[test]
    fn xz_to_segments_with_no_elevation_is_flat() {
        // A missing channel must give a backward-compatible flat road: None → every slope AND
        // slope_rate 0.0, because the secant construction's tangents are all zero, so there is no ramp.
        let pts = [(0.0, 0.0), (10.0, 0.0), (20.0, 0.0)];
        let segs = xz_to_segments(&pts, &vec![0.0; pts.len()]);
        assert!(
            segs.iter().all(|s| s.slope == 0.0 && s.slope_rate == 0.0),
            "None elevation must give an all-level, un-ramped track"
        );
    }

    #[test]
    fn an_already_smooth_profile_recovers_near_zero_slope_rate() {
        // An already-smooth route degenerates to the hills constant-slope road. On a constant-grade
        // climb (perfectly LINEAR elevation) every vertex tangent equals the one edge slope, so the
        // secant construction finds nothing to smooth — slope_rate ≈ 0.
        let pts = [(0.0, 0.0), (10.0, 0.0), (20.0, 0.0), (30.0, 0.0)];
        let elevs = [0.0_f32, 1.0, 2.0, 3.0]; // +1 m per 10 m edge ⇒ a uniform 0.1 grade
        let segs = xz_to_segments(&pts, &elevs);
        for s in &segs {
            assert!(
                (s.slope - 0.1).abs() < 1e-5,
                "uniform grade → slope 0.1, got {}",
                s.slope
            );
            assert!(
                s.slope_rate.abs() < 1e-5,
                "already smooth → slope_rate ≈ 0, got {}",
                s.slope_rate
            );
        }
    }

    #[test]
    fn dedupe_drops_elevation_in_lockstep_with_its_point() {
        // The chief importer hazard. Vertex index 2 is coincident with index 1, so dedupe drops
        // point[2] — and MUST drop elev[2] (999.0) with it, leaving the surviving elevations 1:1 with
        // the surviving points. If elevation were not dropped in lockstep, the kept points would pair
        // with shifted elevations and slopes would attach to the wrong edges.
        let pts = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 0.0), (20.0, 0.0)]; // index 2 == index 1
        let elevs = vec![0.0_f32, 5.0, 999.0, 7.0]; // 999.0 is the duplicate's elevation

        let (dp, de) = dedupe(pts, elevs);
        assert_eq!(
            dp,
            vec![(0.0, 0.0), (10.0, 0.0), (20.0, 0.0)],
            "the coincident point is dropped"
        );
        assert_eq!(
            de,
            vec![0.0, 5.0, 7.0],
            "the DUPLICATE's elevation (999.0) is dropped in lockstep — not 5.0 or 7.0"
        );
    }

    #[test]
    fn mismatched_elevation_channel_is_surfaced_not_silently_flattened() {
        // Fail loud (§7): a present-but-misaligned channel is REPORTED, never silently flattened to a
        // wrong-edge road. The 3-point algorithm-example polyline + the 4-value conformance channel
        // mismatch (3 ≠ 4) → Err with the counts (the JS seam maps this to "ELEV_MISMATCH").
        // `let Err(..) else` (not expect_err) — expect_err would require the Ok type
        // Vec<TrackSegment> to impl Debug, which it deliberately does not.
        let Err(err) = encoded_to_segments("_p~iF~ps|U_ulLnnqC_mqNvxq`@", Some(CONFORMANCE_STRING))
        else {
            panic!("a present-but-misaligned channel must be reported, never silently flattened");
        };
        assert_eq!((err.vertices, err.elevations), (3, 4));
    }
}
