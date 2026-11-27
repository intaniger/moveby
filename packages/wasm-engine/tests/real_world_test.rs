//! Real-data smoke test for the elevation channel. Decodes the ACTUAL deployed
//! strings — `fixtures/polyline.txt` (raw Google polyline) and
//! `fixtures/elevation.txt` (raw `encodeElevation` output), copied from
//! `.claude/resources/` so this crate is self-contained — with the shipped Rust
//! codec, and validates the `hills` importer assumptions on real terrain: 1:1
//! vertex alignment, dedupe-in-lockstep, and the real per-edge slope profile
//! (which also answers the steep-slope-slant Open Question empirically).
//!
//! This is NOT a unit test of the codec (that is `polyline_test.rs`); it asks
//! "does the codec survive real input and produce sane geometry." The two strings
//! ARE the caller-level (`page.tsx`) inputs, decoded the way the engine will.

use wasm_engine::consts::SEGMENT_LENGTH;
use wasm_engine::polyline::{decode, decode_elevation, encoded_to_segments};
use wasm_engine::track::integrate_track;

const POLYLINE: &str = include_str!("fixtures/polyline.txt");
const ELEVATION: &str = include_str!("fixtures/elevation.txt");

const EARTH_RADIUS: f64 = 6_371_000.0;

// Mirror of `src/polyline.rs::project_enu` (private there): equirectangular ENU,
// rooted at the first point. Gives horizontal (x=east, z=north) metres.
fn enu(latlng: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let (lat0, lng0) = latlng[0];
    let cos_lat0 = lat0.to_radians().cos();
    latlng
        .iter()
        .map(|&(lat, lng)| {
            let x = EARTH_RADIUS * cos_lat0 * (lng - lng0).to_radians();
            let z = EARTH_RADIUS * (lat - lat0).to_radians();
            (x, z)
        })
        .collect()
}

#[test]
fn real_world_polyline_and_elevation_align_and_yield_sane_slopes() {
    let pts = decode(POLYLINE.trim());
    let elevs = decode_elevation(ELEVATION.trim());

    println!("\n=== REAL-DATA elevation-channel smoke test ===");
    println!(
        "polyline  : {} chars -> {} points",
        POLYLINE.trim().len(),
        pts.len()
    );
    println!(
        "elevation : {} chars -> {} samples",
        ELEVATION.trim().len(),
        elevs.len()
    );

    // (1) 1:1 vertex alignment — the producer fetches one elevation per polyline
    //     vertex (Mode-1 positional). The PRE-dedupe counts must match.
    println!(
        "aligned 1:1 (pre-dedupe)? {}   (Δ = {})",
        pts.len() == elevs.len(),
        pts.len() as i64 - elevs.len() as i64
    );

    // Elevation sanity: real terrain, not garbage.
    let (mut emin, mut emax) = (f32::INFINITY, f32::NEG_INFINITY);
    for &e in &elevs {
        emin = emin.min(e);
        emax = emax.max(e);
    }
    println!(
        "elevation range: {:.1} .. {:.1} m  (span {:.1} m)",
        emin,
        emax,
        emax - emin
    );
    if let (Some(&first), Some(&last)) = (elevs.first(), elevs.last()) {
        println!("net rise (last - first): {:.1} m", last - first);
    }

    // (2) Dedupe POINT + ELEVATION in lockstep (the importer's chief hazard:
    //     drop elev[i] exactly when point[i] is dropped). Then derive the
    //     per-edge slope = rise / run on the surviving sequence.
    let n = pts.len().min(elevs.len());
    let xz = enu(&pts[..n]);
    let mut dxz: Vec<(f64, f64)> = Vec::new();
    let mut delev: Vec<f32> = Vec::new();
    for i in 0..n {
        let keep = dxz.last().map_or(true, |l: &(f64, f64)| {
            (l.0 - xz[i].0).hypot(l.1 - xz[i].1) >= 1e-9
        });
        if keep {
            dxz.push(xz[i]);
            delev.push(elevs[i]);
        }
    }
    println!(
        "after dedupe : {} points ({} coincident dropped)",
        dxz.len(),
        n - dxz.len()
    );

    // Per-edge horizontal length + slope (skip any zero-length edge).
    let mut total_len = 0.0_f64;
    let mut slopes: Vec<f32> = Vec::new();
    for i in 0..dxz.len().saturating_sub(1) {
        let l = (dxz[i + 1].0 - dxz[i].0).hypot(dxz[i + 1].1 - dxz[i].1);
        total_len += l;
        if l > 1e-6 {
            slopes.push(((delev[i + 1] - delev[i]) as f64 / l) as f32);
        }
    }
    println!(
        "route length : {:.2} km ({} usable edges)",
        total_len / 1000.0,
        slopes.len()
    );

    // Slope magnitude distribution — and the steep-slope-slant answer.
    let mut abss: Vec<f32> = slopes.iter().map(|s| s.abs()).collect();
    abss.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pick = |q: usize| abss.get(abss.len() * q / 100).copied().unwrap_or(0.0);
    let max_slope = abss.last().copied().unwrap_or(0.0);
    println!(
        "slope |g|    : median {:.1}%  p95 {:.1}%  p99 {:.1}%  max {:.1}%",
        pick(50) * 100.0,
        pick(95) * 100.0,
        pick(99) * 100.0,
        max_slope * 100.0
    );
    let over = |t: f32| abss.iter().filter(|&&s| s > t).count();
    println!(
        "edges over   : 6% -> {}   10% -> {}   15% -> {}   30% -> {}",
        over(0.06),
        over(0.10),
        over(0.15),
        over(0.30)
    );

    // (3) Answers the steep-slope-slant question on REAL data: the dash error is
    //     sqrt(1+g^2) - 1 at the worst real slope.
    let slant_err = ((1.0 + (max_slope as f64).powi(2)).sqrt() - 1.0) * 100.0;
    println!(
        "worst-case dash slant error (sqrt(1+g^2)-1) at max slope: {:.2}%",
        slant_err
    );
    println!("=== end ===\n");

    // Hard assertions: the codec survives real input and the channels align.
    assert!(!pts.is_empty(), "polyline decoded to nothing");
    assert!(!elevs.is_empty(), "elevation decoded to nothing");
    assert_eq!(
        pts.len(),
        elevs.len(),
        "1:1 vertex alignment broken: {} polyline points vs {} elevations",
        pts.len(),
        elevs.len()
    );
}

#[test]
fn importer_builds_a_hilly_track_with_telescoping_net_rise() {
    // Exercises the SHIPPED importer end-to-end on the real strings — `polyline::encoded_to_segments`
    // WITH the elevation channel, via construction A (per-edge slope_rate, C¹-smoothed) — proving the
    // built track is finite, genuinely hilly, slope CONTINUOUS across every boundary, and that Σ of the
    // quadratic per-edge rise telescopes to net rise. (The smoke test above only prototypes the
    // dedupe+slope logic; this is the real importer.)
    let segs = encoded_to_segments(POLYLINE.trim(), Some(ELEVATION.trim())).unwrap();
    assert!(
        segs.len() > 1,
        "real route → many segments, got {}",
        segs.len()
    );
    assert!(
        segs.iter()
            .all(|s| s.slope.is_finite() && s.slope_rate.is_finite()),
        "every slope AND slope_rate is finite on real input (no NaN/inf)"
    );
    assert!(
        segs.iter().any(|s| s.slope.abs() > 0.01),
        "real terrain → real slopes (the route is not flat)"
    );

    // C¹ continuity — construction A's whole point: each edge's END slope (slope + slope_rate·L) matches
    // the NEXT edge's START slope, so the slope never jumps (no crease). ε is generous for f32 over a
    // ~4438-edge route; a genuine crease (the constant-slope model) would jump by O(0.1).
    let max_jump = segs
        .windows(2)
        .map(|w| (w[0].slope + w[0].slope_rate * w[0].length - w[1].slope).abs())
        .fold(0.0_f32, f32::max);
    println!("max C¹ slope jump across boundaries: {max_jump:.2e}");
    assert!(
        max_jump < 1e-3,
        "slope must be C¹-continuous, got max boundary jump {max_jump:.2e}"
    );

    // Σ of the QUADRATIC per-edge rise (slope·L + ½·slope_rate·L²) telescopes to net rise —
    // construction A redistributes slope around each vertex but never changes the integral.
    let net_rise: f64 = segs
        .iter()
        .map(|s| {
            s.slope as f64 * s.length as f64 + 0.5 * s.slope_rate as f64 * (s.length as f64).powi(2)
        })
        .sum();
    let elevs = decode_elevation(ELEVATION.trim());
    // The deployed route has 0 coincident vertices, so deduped first/last == raw first/last.
    let raw_net = (elevs.last().unwrap() - elevs.first().unwrap()) as f64;
    println!(
        "importer net rise: Σ(slope·L + ½·slope_rate·L²) = {net_rise:.2} m vs e_last−e_first = {raw_net:.2} m"
    );
    assert!(
        (net_rise - raw_net).abs() < 2.0,
        "net rise must telescope: {net_rise:.2} m vs {raw_net:.2} m"
    );
}

#[test]
fn real_route_elevation_integrates_to_survey_net_rise() {
    // Guards the EMITTED integrated center.y (not the segment-field sum) on the DEPLOYED route —
    // closing the §1 seam-gap that let a −3.857 m drift ship green. (Before the fix this read 203.743 m
    // vs survey 207.600 m; the `ramped`-gated linear branch dropped ½·r·L² on sub-threshold edges.)
    let segs = encoded_to_segments(POLYLINE.trim(), Some(ELEVATION.trim())).unwrap();
    let integrated = integrate_track(&segs, SEGMENT_LENGTH)
        .last()
        .unwrap()
        .center
        .y;
    let elevs = decode_elevation(ELEVATION.trim());
    let survey = elevs.last().unwrap() - elevs.first().unwrap();
    assert!(
        (integrated - survey).abs() < 0.5,
        "integrated rise {integrated} must match survey net {survey}"
    );
}

#[test]
fn real_route_surface_tracks_f64_reference() {
    // Pins the f32 surface_length to an f64 left-endpoint reference on the DEPLOYED route — the SAME
    // algorithm in f64, so any gap is pure f32 roundoff. The per-segment base+offset fix keeps it at the
    // per-segment floor; the old per-step accumulation drifted −84.84 m.
    let segs = encoded_to_segments(POLYLINE.trim(), Some(ELEVATION.trim())).unwrap();
    let f32_surface = integrate_track(&segs, SEGMENT_LENGTH)
        .last()
        .unwrap()
        .surface_length;
    let ds = SEGMENT_LENGTH as f64;
    let mut ref64 = 0.0_f64;
    for seg in &segs {
        let (g0, r, l) = (seg.slope as f64, seg.slope_rate as f64, seg.length as f64);
        if r.abs() > 1e-6 {
            let steps = (l / ds).ceil() as usize;
            let mut u_prev = 0.0_f64;
            for step in 0..steps {
                let u = (step as f64 * ds).min(l);
                ref64 += (1.0 + (g0 + r * u_prev).powi(2)).sqrt() * (u - u_prev);
                u_prev = u;
            }
            ref64 += (1.0 + (g0 + r * u_prev).powi(2)).sqrt() * (l - u_prev);
        } else {
            ref64 += (1.0 + g0 * g0).sqrt() * l;
        }
    }
    assert!(
        (f32_surface as f64 - ref64).abs() < 1.0,
        "C-5: f32 surface {f32_surface} must track f64 reference {ref64} within 1 m"
    );
}
