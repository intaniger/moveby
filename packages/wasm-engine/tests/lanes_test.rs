//! Lane spans → per-sample road width (engine-lanes.v1 / adjustable-lanes.md). Tests the PURE seams
//! (`validate_lanes` · `split_segments_at` · `lane_breakpoints` · `assign_lane_widths` · `integrate_track`)
//! — the `cargo test` path with no JS boundary (Core Principle 1 / §1). The byte-identical NO-SPANS
//! baseline is covered by the whole existing suite (that path is unchanged); here we pin the WIDTH model:
//! zone widths + edge corners, the C¹ smoothstep taper, merge-vs-tessellate, L1–L4, and the split's
//! geometry-preserving slope carry.

use wasm_engine::camera::Camera;
use wasm_engine::consts::{DOUBLE_GAP, LANE_WIDTH, SEGMENT_LENGTH};
use wasm_engine::track::{
    SegmentKind, TrackPoint, TrackSegment, assign_lane_types, assign_lane_widths, integrate_track,
    lane_breakpoints, split_segments_at, validate_lanes,
};
use wasm_engine::vec::Vec3;
use wasm_engine::{DividerPattern, Engine, EngineTestExt, LaneError, LaneSpan, RouteInput, RouteSegment};

const TRACK_LEN: f32 = 1000.0;

fn straight(length: f32) -> Vec<TrackSegment> {
    vec![TrackSegment {
        length,
        kind: SegmentKind::Straight,
        slope: 0.0,
        slope_rate: 0.0,
    }]
}

/// The `from_parts` lane pipeline on plain Rust args: validate → split at breakpoints → integrate →
/// assign per-sample width. (Empty spans ⇒ `lane_breakpoints` is empty ⇒ the split reconstructs the
/// segments 1:1 ⇒ the integrate matches the no-spans path.)
fn resolve(segments: &[TrackSegment], spans: Vec<LaneSpan>, total: f32) -> Vec<TrackPoint> {
    let spans = validate_lanes(spans, total).expect("valid spans");
    let segs = split_segments_at(segments, &lane_breakpoints(&spans, total));
    let mut samples = integrate_track(&segs, SEGMENT_LENGTH);
    assign_lane_widths(&mut samples, &spans, total);
    samples
}

/// The `half_width` of the sample nearest arc-length `s`.
fn width_at(samples: &[TrackPoint], s: f32) -> f32 {
    samples
        .iter()
        .min_by(|a, b| {
            (a.arc_length - s)
                .abs()
                .total_cmp(&(b.arc_length - s).abs())
        })
        .unwrap()
        .half_width
}

#[test]
fn no_spans_is_the_uniform_two_lane_default() {
    let samples = resolve(&straight(TRACK_LEN), vec![], TRACK_LEN);
    assert!(
        samples
            .iter()
            .all(|p| (p.half_width - LANE_WIDTH).abs() < 1e-6),
        "no spans ⇒ every sample is the LANE_WIDTH default"
    );
    // On a straight (heading 0 ⇒ right = (1, 0)) the road edge sits at ±LANE_WIDTH.
    assert!((samples[0].edge(1.0).x - LANE_WIDTH).abs() < 1e-4);
    assert!((samples[0].edge(-1.0).x + LANE_WIDTH).abs() < 1e-4);
}

#[test]
fn a_span_sets_its_zone_width_default_elsewhere_and_edge_corners() {
    let samples = resolve(
        &straight(TRACK_LEN),
        vec![span(300.0, 700.0, 3)], // 3 lanes ⇒ half-width = 3 × LANE_WIDTH / 2 = 1.5·LANE_WIDTH
        TRACK_LEN,
    );
    // Deep interior of the 3-lane span (clear of the tapers centered on 300 / 700) = 1.5·LANE_WIDTH.
    assert!(
        (width_at(&samples, 500.0) - 1.5 * LANE_WIDTH).abs() < 1e-3,
        "3-lane interior half-width = 1.5·LANE_WIDTH"
    );
    // Uncovered arc-length = the 2-lane default (half 4).
    assert!((width_at(&samples, 100.0) - LANE_WIDTH).abs() < 1e-3);
    assert!((width_at(&samples, 900.0) - LANE_WIDTH).abs() < 1e-3);
    // The road edge at the 3-lane interior is ±6 (right = (1, 0) on a straight).
    let mid = samples
        .iter()
        .min_by(|a, b| {
            (a.arc_length - 500.0)
                .abs()
                .total_cmp(&(b.arc_length - 500.0).abs())
        })
        .unwrap();
    assert!(
        (mid.edge(1.0).x - 1.5 * LANE_WIDTH).abs() < 1e-3,
        "3-lane right edge = +1.5·LANE_WIDTH"
    );
    assert!(
        (mid.edge(-1.0).x + 1.5 * LANE_WIDTH).abs() < 1e-3,
        "3-lane left edge = −1.5·LANE_WIDTH"
    );
}

#[test]
fn the_taper_is_smoothstep_c1_no_corner() {
    let samples = resolve(&straight(TRACK_LEN), vec![span(300.0, 700.0, 3)], TRACK_LEN);
    // The taper is CENTERED on the 300 boundary → [285, 315], smoothstep LANE_WIDTH → 1.5·LANE_WIDTH.
    assert!(
        (width_at(&samples, 285.0) - LANE_WIDTH).abs() < 0.05,
        "taper start ≈ 2-lane width"
    );
    assert!(
        (width_at(&samples, 300.0) - 1.25 * LANE_WIDTH).abs() < 0.05,
        "taper midpoint = smoothstep(0.5) = halfway = 1.25·LANE_WIDTH"
    );
    assert!(
        (width_at(&samples, 315.0) - 1.5 * LANE_WIDTH).abs() < 0.05,
        "taper end ≈ 3-lane width"
    );
    // C¹: smoothstep's zero END-slope ⇒ the width's rate at the taper START is ≪ the LINEAR rate
    // (a straight ramp would change at (1.5·LANE_WIDTH−LANE_WIDTH)/30 per metre). The no-edge-corner guarantee.
    let edge_rate = (width_at(&samples, 286.0) - width_at(&samples, 285.0)).abs();
    let linear_rate = (1.5 * LANE_WIDTH - LANE_WIDTH) / 30.0;
    assert!(
        edge_rate < 0.3 * linear_rate,
        "smoothstep edge slope {edge_rate} ≪ linear {linear_rate} (C¹, no corner)"
    );
}

#[test]
fn constant_zones_merge_and_tapers_tessellate() {
    let samples = resolve(&straight(TRACK_LEN), vec![span(300.0, 700.0, 3)], TRACK_LEN);
    // The constant 3-lane interior (between the taper-in end 315 and the taper-out start 685) has NO
    // interior samples — a straight there stays ONE merged quad (Foundations §5).
    let interior = samples
        .iter()
        .filter(|p| p.arc_length > 316.0 && p.arc_length < 684.0)
        .count();
    assert_eq!(
        interior, 0,
        "constant 3-lane zone is one merged quad (no interior samples)"
    );
    // Each taper zone is densely tessellated (~30 m / 0.5 m ≈ 60 samples) so the cubic edge is captured.
    let taper_in = samples
        .iter()
        .filter(|p| (285.0..=315.0).contains(&p.arc_length))
        .count();
    assert!(taper_in >= 50, "taper tessellated, got {taper_in} samples");
}

#[test]
fn validate_lanes_enforces_l1_through_l4() {
    let total = TRACK_LEN;
    // L1 — laneCount ∉ 1..=8.
    assert_eq!(
        validate_lanes(vec![span(0.0, 100.0, 0)], total),
        Err(LaneError::Count)
    );
    assert_eq!(
        validate_lanes(vec![span(0.0, 100.0, 9)], total),
        Err(LaneError::Count)
    );
    // L2 — start ≥ end, and end past the track.
    assert_eq!(
        validate_lanes(vec![span(100.0, 50.0, 3)], total),
        Err(LaneError::Bounds)
    );
    assert_eq!(
        validate_lanes(vec![span(0.0, 2.0 * total, 3)], total),
        Err(LaneError::Bounds)
    );
    // L3 — overlapping spans (half-open; abutting would be fine).
    assert_eq!(
        validate_lanes(vec![span(0.0, 400.0, 3), span(300.0, 600.0, 2)], total),
        Err(LaneError::Overlap)
    );
    // L4 — two width-change boundaries closer than LANE_TAPER_M (30 m): 3→2 at 100, 2→4 at 110.
    assert_eq!(
        validate_lanes(vec![span(0.0, 100.0, 3), span(110.0, 200.0, 4)], total),
        Err(LaneError::Taper)
    );
    // A valid set builds.
    assert!(validate_lanes(vec![span(300.0, 700.0, 3)], total).is_ok());
}

/// A LaneSpan with the v1.1 style at its defaults (Dashed white 3/9). Tests that exercise a non-default
/// style set the field on the returned value (`let mut s = span(..); s.divider_pattern = ..`).
fn span(start: f32, end: f32, lane_count: u32) -> LaneSpan {
    LaneSpan {
        start,
        end,
        lane_count,
        divider_pattern: DividerPattern::Dashed,
        divider_color: [1.0, 1.0, 1.0],
        dash_on: 3.0,
        dash_gap: 9.0,
    }
}

#[test]
fn split_preserves_geometry_across_a_slope_ramp() {
    // A vertical curve (slope_rate ≠ 0) — the riskiest case for the split's slope carry: the later
    // piece's start slope must be advanced (slope + slope_rate·len) or the elevation drifts.
    let segs = vec![TrackSegment {
        length: 100.0,
        kind: SegmentKind::Straight,
        slope: 0.1,
        slope_rate: -0.001,
    }];
    let unsplit = integrate_track(&segs, SEGMENT_LENGTH);
    let split = integrate_track(&split_segments_at(&segs, &[37.0, 62.0]), SEGMENT_LENGTH);
    let (eu, es) = (unsplit.last().unwrap(), split.last().unwrap());
    assert!(
        (eu.center.y - es.center.y).abs() < 1e-4,
        "split preserves elevation: {} vs {}",
        eu.center.y,
        es.center.y
    );
    assert!(
        (eu.center.x - es.center.x).abs() < 1e-4,
        "split preserves position x"
    );
    assert!(
        (eu.center.z - es.center.z).abs() < 1e-4,
        "split preserves position z"
    );
    assert!(
        (eu.surface_length - es.surface_length).abs() < 1e-3,
        "split preserves surface length"
    );
}

// ── P3: the divider emit + fragment math (the gated shader spike) ───────────────────────────────────

#[test]
fn road_stride_is_12_baseline_style_defaults_and_lateral_scaled_equals_ndc_x_on_a_straight() {
    // project-in-shader (2026-07-18) retired the road's Rust-side projection: `vertex_buffer()` now
    // emits WORLD-SPACE corners, not NDC — a `cargo test` can't execute the vertex shader that now owns
    // the projection, so this reconstructs exactly what it will compute: re-project each world corner
    // through the still-pure, still-tested `Camera::project` (camera.rs), fed by `camera_basis()` +
    // `aspect()` — the SAME inputs road.vert.glsl's `project()` reads as uniforms (u_camPos/u_camForward/
    // u_aspect). This proves the world-space buffer + camera basis are correct INPUTS to the geometry
    // contract; it does not (cannot, from cargo test alone) prove the shipped GLSL is byte-identical to
    // this math — that equivalence rests on the GLSL being a hand-verified line-for-line mirror (checked
    // at pickup) plus the browser's visual 6°/86° arc gate (project-in-shader.md § Decision).
    //
    // The MOCK demo track OPENS with a straight (centreline x = 0), where the camera-right axis aligns
    // with the road lateral ⇒ cx == L, so ndc_x = scale·cx == L·scale = lateralScaled. That equality is
    // the kink-free FACT: the divider isoline is the proven-kink-free ndc_x isoline, byte-for-byte, on a
    // straight (the un-divided `sign·scale` form would bend it; the ÷scale recovery does not). Also pins the
    // v1.1 stride-12 BASELINE: no lane spans ⇒ every road vertex carries the {Dashed=0, dashOn=3, dashGap=9,
    // white} default style ⇒ the divider is numerically-identical to today's dashed-white centre line.
    let engine = Engine::demo();
    let basis = engine.camera_basis();
    let cam = Camera {
        pos: Vec3 {
            x: basis[0],
            y: basis[1],
            z: basis[2],
        },
        forward: Vec3 {
            x: basis[3],
            y: basis[4],
            z: basis[5],
        },
        aspect: engine.aspect(),
    };
    let v = engine.vertex_buffer();
    assert_eq!(
        v.len() % 12,
        0,
        "road stride is now 12 floats per vertex (v1.1)"
    );
    // vertex = [cornerX, cornerY, cornerZ, lateral, half, s, pattern, dashOn, dashGap, r, g, b].
    for vtx in v.chunks_exact(12).take(6) {
        let corner = Vec3 {
            x: vtx[0],
            y: vtx[1],
            z: vtx[2],
        };
        let (lateral, half) = (vtx[3], vtx[4]);
        assert!(
            (half - LANE_WIDTH).abs() < 1e-6,
            "no lanes ⇒ half_width = LANE_WIDTH, got {half}"
        );
        assert!(
            (lateral.abs() - LANE_WIDTH).abs() < 1e-3,
            "corner lateral = ±LANE_WIDTH, got {lateral}"
        );
        let (ndc_x, _ndc_y, scale) = cam
            .project(corner)
            .expect("every emitted corner is in front of the camera (window starts at NEAR_PLANE)");
        let lateral_scaled = lateral * scale;
        // The FACT: ndc_x == lateralScaled on a straight ⇒ kink-free (identical to the old `offset`),
        // now reconstructed via the shader's own math instead of read pre-baked from the buffer.
        assert!(
            (ndc_x - lateral_scaled).abs() < 1e-4,
            "ndc_x == lateralScaled on a straight (kink-free): {ndc_x} vs {lateral_scaled}"
        );
        // v1.1 baseline style: Dashed (0) · dash 3/9 · white — the numerically-identical default divider.
        assert_eq!(vtx[6], 0.0, "baseline pattern = Dashed (0)");
        assert!(
            (vtx[7] - 3.0).abs() < 1e-6 && (vtx[8] - 9.0).abs() < 1e-6,
            "baseline dash = 3/9"
        );
        assert_eq!(
            [vtx[9], vtx[10], vtx[11]],
            [1.0, 1.0, 1.0],
            "baseline colour = white"
        );
    }
}

/// Reproduce `road.frag.glsl`'s divider test AT a lane boundary (GLSL `mod` = the non-negative remainder
/// ⇒ `rem_euclid`). Returns whether a fragment at signed lateral `lat` (road half-width `half`) paints.
fn divider_painted(lat: f32, half: f32) -> bool {
    let lane_width = 4.0_f32; // LANE_WIDTH (the GLSL const mirrors the Rust const)
    let m = (lat + half).rem_euclid(lane_width);
    let dist = m.min(lane_width - m);
    let on_div = dist < 1e-3; // at a boundary (the real band is ~0.1 m; test the boundary itself)
    let interior = (half - lat.abs()) >= 0.1; // 0 on the two road edges, 1 strictly inside
    on_div && interior
}

#[test]
fn the_divider_fragment_paints_interior_boundaries_only() {
    // 2 lanes (half 4): boundaries at L = −4, 0, +4; only the interior L = 0 paints ⇒ today's centre stripe.
    assert!(divider_painted(0.0, 4.0), "2-lane: centre divider at L=0");
    assert!(!divider_painted(-4.0, 4.0), "2-lane: left EDGE unpainted");
    assert!(!divider_painted(4.0, 4.0), "2-lane: right EDGE unpainted");
    assert!(
        !divider_painted(2.0, 4.0),
        "2-lane: mid-lane (not a boundary) unpainted"
    );
    // 3 lanes (half 6): boundaries at −6, −2, +2, +6; interior dividers at ±2; edges ±6 unpainted; no
    // centre divider (odd lane count ⇒ L=0 is mid-lane, not a boundary).
    assert!(divider_painted(-2.0, 6.0), "3-lane: divider at L=−2");
    assert!(divider_painted(2.0, 6.0), "3-lane: divider at L=+2");
    assert!(!divider_painted(-6.0, 6.0), "3-lane: left EDGE unpainted");
    assert!(!divider_painted(6.0, 6.0), "3-lane: right EDGE unpainted");
    assert!(
        !divider_painted(0.0, 6.0),
        "3-lane: centre is mid-lane, no divider"
    );
}

/// Perpendicular NDC distance from point `p` to the line through `a`,`b`.
fn perp_dist(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-9 {
        return 0.0;
    }
    ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / len
}

#[test]
fn the_l0_divider_isoline_is_kink_free_across_the_diagonal_on_a_curve() {
    // The straight-road FACT (lateralScaled == ndc_x) above proves kink-freeness only on a STRAIGHT. This is
    // the CURVE proof the RFC flags as prove-not-assert: the L=0 (centreline) divider isoline crosses each
    // road quad's near edge, far edge, AND the BL–TR triangle DIAGONAL. If the ÷scale recovery kinked (the
    // [[feedback-quad-diagonal-artifact]] scar the rejected un-divided `sign·scale` form hit), the diagonal
    // crossing Qd would lie OFF the straight line through the two edge crossings. Measure that deviation
    // (NDC) over the demo window at a position ON the MOCK arc (κ=0.05) — which mixes the merged STRAIGHT
    // quad (provably kink-free) with tessellated ARC quads. Sub-pixel ⇒ kink-free in practice (the merge
    // keeps LONG quads straight, and arc quads are ≤ SEGMENT_LENGTH so their perspective asymmetry is tiny).
    // project-in-shader (2026-07-18): the buffer is now WORLD-SPACE, not NDC — reproject each corner
    // through the still-pure, still-tested `Camera::project` (fed by `camera_basis()`/`aspect()`, the
    // same inputs the vertex shader reads as uniforms) to reconstruct (ndc_x, ndc_y, lateralScaled)
    // before re-running the exact same diagonal-kink measurement as before the rewrite.
    let mut engine = Engine::demo();
    engine.core.position = 58.0; // mid-way through MOCK seg 2 (Arc κ=0.05, s ∈ [50, 80])
    let basis = engine.camera_basis();
    let cam = Camera {
        pos: Vec3 {
            x: basis[0],
            y: basis[1],
            z: basis[2],
        },
        forward: Vec3 {
            x: basis[3],
            y: basis[4],
            z: basis[5],
        },
        aspect: engine.aspect(),
    };
    let v = engine.vertex_buffer();
    let mut max_kink = 0.0_f32;
    let mut curved_quads = 0u32;
    // One quad = VERTS_PER_QUAD_INDEXED(4) × FLOATS_PER_VERTEX(12) = 48 floats; verts BL,BR,TR,TL
    // (quad-index-buffer Phase 1: push_quad4! emits the 4 unique corners, no BL/TR duplication).
    for q in v.chunks_exact(48) {
        // corner i → world (x, y, z) = floats (i·12 + {0, 1, 2}); lateral (RAW) = i·12 + 3. Reproject to
        // get (ndc_x, ndc_y, lateralScaled) — exactly what the vertex shader computes.
        let corner = |i: usize| -> (f32, f32, f32) {
            let world = Vec3 {
                x: q[i * 12],
                y: q[i * 12 + 1],
                z: q[i * 12 + 2],
            };
            let lateral = q[i * 12 + 3];
            let (ndc_x, ndc_y, scale) = cam
                .project(world)
                .expect("every emitted corner is in front of the camera (window starts at NEAR_PLANE)");
            (ndc_x, ndc_y, lateral * scale)
        };
        let (bl, br, tr, tl) = (corner(0), corner(1), corner(2), corner(3));
        // A road quad straddles L=0: left corners lateralScaled < 0, right corners > 0.
        if !(bl.2 < 0.0 && tl.2 < 0.0 && br.2 > 0.0 && tr.2 > 0.0) {
            continue;
        }
        // A quad is "curved" (not the kink-free straight) when its two rows have a different ndc_x midpoint.
        if ((bl.0 + br.0) - (tl.0 + tr.0)).abs() > 1e-4 {
            curved_quads += 1;
        }
        let cross = |a: (f32, f32, f32), b: (f32, f32, f32)| {
            let t = a.2 / (a.2 - b.2); // lateralScaled zero-crossing along a→b
            (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1))
        };
        let q1 = cross(bl, br); // L=0 on the near edge
        let qd = cross(bl, tr); // L=0 on the BL–TR diagonal
        let q2 = cross(tr, tl); // L=0 on the far edge
        max_kink = max_kink.max(perp_dist(qd, q1, q2));
    }
    assert!(
        curved_quads > 0,
        "the window must contain curved arc quads to actually stress the recovery"
    );
    // Sub-pixel at 1080p (1 px ≈ 2/1080 ≈ 0.00185 NDC).
    assert!(
        max_kink < 1e-3,
        "L=0 divider isoline diagonal kink {max_kink} NDC must be sub-pixel ({curved_quads} curved quads)"
    );
}

// ── P1 v1.1: divider STYLE (pattern / colour / dash) — validation, per-sample resolve, per-quad emit ─────

#[test]
fn validate_lanes_l5_dash_and_l6_color() {
    let total = TRACK_LEN;
    // L5 — a Dashed divider with a non-positive dash length fails loud.
    let mut bad_dash = span(0.0, 100.0, 2);
    bad_dash.dash_on = 0.0;
    assert_eq!(validate_lanes(vec![bad_dash], total), Err(LaneError::Dash));
    // L5 is IGNORED on a non-Dashed pattern — Solid/Double don't read dash, so a bad dash there is harmless.
    let mut solid_bad_dash = span(0.0, 100.0, 2);
    solid_bad_dash.divider_pattern = DividerPattern::Solid;
    solid_bad_dash.dash_gap = -1.0;
    assert!(
        validate_lanes(vec![solid_bad_dash], total).is_ok(),
        "Solid/Double ignore dash ⇒ a bad dash there is not an L5"
    );
    // L6 — a colour component outside [0,1] fails loud (colour applies to EVERY pattern).
    let mut bad_color = span(0.0, 100.0, 2);
    bad_color.divider_color = [2.0, 0.0, 0.0];
    assert_eq!(
        validate_lanes(vec![bad_color], total),
        Err(LaneError::Color)
    );
    // A fully-specified valid style builds.
    let mut ok = span(0.0, 100.0, 2);
    ok.divider_pattern = DividerPattern::Double;
    ok.divider_color = [1.0, 1.0, 0.0];
    ok.dash_on = 2.0;
    ok.dash_gap = 6.0;
    assert!(validate_lanes(vec![ok], total).is_ok());
}

#[test]
fn assign_lane_types_resolves_per_span_default_where_uncovered() {
    let mut s = span(300.0, 700.0, 2);
    s.divider_pattern = DividerPattern::Double;
    s.divider_color = [1.0, 1.0, 0.0];
    s.dash_on = 2.0;
    s.dash_gap = 6.0;
    let spans = validate_lanes(vec![s], TRACK_LEN).expect("valid");
    let segs = split_segments_at(&straight(TRACK_LEN), &lane_breakpoints(&spans, TRACK_LEN));
    let mut samples = integrate_track(&segs, SEGMENT_LENGTH);
    assign_lane_types(&mut samples, &spans);
    let nearest = |s: f32| {
        samples
            .iter()
            .min_by(|a, b| {
                (a.arc_length - s)
                    .abs()
                    .total_cmp(&(b.arc_length - s).abs())
            })
            .unwrap()
    };
    // A sample deep inside [300,700) carries the span's full style.
    let inside = nearest(500.0);
    assert_eq!(
        inside.divider_pattern,
        DividerPattern::Double,
        "covered ⇒ span pattern"
    );
    assert_eq!(
        inside.divider_color,
        [1.0, 1.0, 0.0],
        "covered ⇒ span colour"
    );
    assert!((inside.dash_on - 2.0).abs() < 1e-6 && (inside.dash_gap - 6.0).abs() < 1e-6);
    // An uncovered sample keeps the {Dashed, white, 3/9} default.
    let outside = nearest(100.0);
    assert_eq!(
        outside.divider_pattern,
        DividerPattern::Dashed,
        "uncovered ⇒ default"
    );
    assert_eq!(outside.divider_color, [1.0, 1.0, 1.0]);
    assert!((outside.dash_on - 3.0).abs() < 1e-6 && (outside.dash_gap - 9.0).abs() < 1e-6);
}

#[test]
fn divider_style_is_constant_per_quad_and_switches_at_a_style_only_boundary() {
    // Two CONTIGUOUS spans, SAME laneCount (2 ⇒ no width change ⇒ no taper — the phantom-risk case), with a
    // DIFFERENT pattern each: Solid [10,30) then Double-yellow [30,50), on the opening MOCK straight (flat).
    // The boundary at s=30 has NO width discontinuity, so ONLY the v1.1 every-span-boundary breakpoint plants
    // a vertex there. Without it the merged straight carries ONE span's style across 30 (so neither Solid nor
    // Double appears in s-order) — this test fails. With it (+ the per-quad NEAR-sample emit) every quad's
    // style is constant across its 4 corners and switches AT the boundary.
    let mut a = span(10.0, 30.0, 2);
    a.divider_pattern = DividerPattern::Solid; // pattern 1
    let mut b = span(30.0, 50.0, 2);
    b.divider_pattern = DividerPattern::Double; // pattern 2
    b.divider_color = [1.0, 1.0, 0.0]; // yellow
    let engine = Engine::demo_with_lanes(vec![a, b]).expect("valid style spans");
    let v = engine.vertex_buffer();
    assert_eq!(v.len() % 12, 0, "road stride is 12 floats per vertex");
    let mut patterns_seen = std::collections::BTreeSet::new();
    let mut first_double_quad: Option<usize> = None;
    let mut last_solid_quad: Option<usize> = None;
    for (qi, q) in v.chunks_exact(48).enumerate() {
        // The 6 STYLE floats (indices 6..12) must be IDENTICAL across the 4 DISTINCT corners (verts
        // BL=0, BR=1, TR=2, TL=3 — quad-index-buffer Phase 1: push_quad4! emits 4 unique corners, no
        // BL/TR duplication) — the per-quad invariant; a per-corner emit would differ at a boundary quad.
        let style = |vert: usize| &q[vert * 12 + 6..vert * 12 + 12];
        for vert in [1usize, 2, 3] {
            assert_eq!(
                style(0),
                style(vert),
                "quad {qi}: style must be identical across all 4 corners"
            );
        }
        let pattern = q[6]; // index 6 of vert 0 = the quad's pattern code
        assert!(
            pattern == 0.0 || pattern == 1.0 || pattern == 2.0,
            "quad {qi}: pattern {pattern} must be an exact code (no interpolation)"
        );
        patterns_seen.insert(pattern as u32);
        if pattern == 2.0 {
            assert_eq!(
                [q[9], q[10], q[11]],
                [1.0, 1.0, 0.0],
                "Double quad ⇒ the span's yellow"
            );
            first_double_quad.get_or_insert(qi);
        }
        if pattern == 1.0 {
            last_solid_quad = Some(qi);
        }
    }
    // Resolution reached the buffer through the split: the default (0), Solid (1) AND Double (2) all appear —
    // impossible without the every-span-boundary vertex (the straight would stay one Dashed quad).
    assert!(
        patterns_seen.contains(&0) && patterns_seen.contains(&1) && patterns_seen.contains(&2),
        "expected Dashed(0)+Solid(1)+Double(2) quads, saw {patterns_seen:?}"
    );
    // Spatial order: every Solid quad precedes every Double quad (span A [10,30) is before span B [30,50)).
    assert!(
        last_solid_quad.unwrap() < first_double_quad.unwrap(),
        "the Solid span must emit before the Double span (the style switches at s=30)"
    );
}

// ── P2 v1.1: the fragment look per pattern (the numerical mirror of road.frag.glsl's divider math) ──────

fn step_f(edge: f32, x: f32) -> f32 {
    if x < edge { 0.0 } else { 1.0 }
}
fn mix_f(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}
fn smoothstep_f(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Mirror of road.frag.glsl's divider COVERAGE (the `lineOn · band · interior` the fragment mixes the colour
/// in with) at signed lateral `lat` (m), half-width `half`, surface `s`, pattern (0=Dashed/1=Solid/2=Double),
/// per-span dash on/gap. `v_scale` cancels in the band (smoothstep(a·sc, b·sc, x·sc) = smoothstep(a,b,x)), so
/// it is omitted (the WORLD-distance form). Returns coverage ∈ [0,1]; the fragment paints `v_color` there.
fn divider_coverage(lat: f32, half: f32, pattern: f32, dash_on: f32, dash_gap: f32, s: f32) -> f32 {
    let period = dash_on + dash_gap;
    let dash = 1.0 - step_f(dash_on, s.rem_euclid(period)); // GLSL mod = rem_euclid
    let is_cont = step_f(0.5, pattern);
    let is_double = step_f(1.5, pattern);
    let line_on = mix_f(dash, 1.0, is_cont);
    let m = (lat + half).rem_euclid(LANE_WIDTH);
    let dist = m.min(LANE_WIDTH - m);
    let on_single = 1.0 - smoothstep_f(0.075, 0.1, dist); // halfBand 0.1, coreBand 0.075 (world; scale cancels)
    let on_double = 1.0 - smoothstep_f(0.075, 0.1, (dist - DOUBLE_GAP).abs());
    let band = mix_f(on_single, on_double, is_double);
    let interior = step_f(DOUBLE_GAP + 0.1, half - lat.abs());
    line_on * band * interior
}

#[test]
fn divider_fragment_dashed_solid_double_and_custom_dash() {
    let half = LANE_WIDTH; // 2-lane half-width: the one interior boundary is the centre at lat = 0
    let painted = |c: f32| c > 0.5;
    // 1. Dashed DEFAULT (3/9) = today's centre stripe: paints in the dash-ON zone, a gap in the dash-OFF zone.
    assert!(
        painted(divider_coverage(0.0, half, 0.0, 3.0, 9.0, 1.0)),
        "Dashed paints at s=1 (dash on)"
    );
    assert_eq!(
        divider_coverage(0.0, half, 0.0, 3.0, 9.0, 6.0),
        0.0,
        "Dashed gap at s=6 (dash off)"
    );
    // 2. Solid forces the line continuous (paints even in what would be the dash-off zone).
    assert!(
        painted(divider_coverage(0.0, half, 1.0, 3.0, 9.0, 6.0)),
        "Solid paints continuously"
    );
    // 3. CUSTOM per-span dash (2 on / 6 off, period 8): on for s∈[0,2), off for s∈[2,8).
    assert!(
        painted(divider_coverage(0.0, half, 0.0, 2.0, 6.0, 1.0)),
        "custom dash on at s=1 (<2)"
    );
    assert_eq!(
        divider_coverage(0.0, half, 0.0, 2.0, 6.0, 4.0),
        0.0,
        "custom dash off at s=4 (∈[2,8))"
    );
    // 4. DOUBLE: EXACTLY two stripes at lat = ±DOUBLE_GAP, the boundary itself UNPAINTED, none spurious.
    assert!(
        painted(divider_coverage(DOUBLE_GAP, half, 2.0, 3.0, 9.0, 6.0)),
        "Double stripe at +DOUBLE_GAP"
    );
    assert!(
        painted(divider_coverage(-DOUBLE_GAP, half, 2.0, 3.0, 9.0, 6.0)),
        "Double stripe at −DOUBLE_GAP"
    );
    assert_eq!(
        divider_coverage(0.0, half, 2.0, 3.0, 9.0, 6.0),
        0.0,
        "Double: the boundary itself is unpainted"
    );
    assert_eq!(
        divider_coverage(0.5, half, 2.0, 3.0, 9.0, 6.0),
        0.0,
        "Double: no spurious stripe past +DOUBLE_GAP"
    );
    assert_eq!(
        divider_coverage(-0.5, half, 2.0, 3.0, 9.0, 6.0),
        0.0,
        "Double: no spurious stripe (other side)"
    );
    // 5. The two road EDGES never paint, ANY pattern — incl. a Double line's inner flank (the edge-flank fix).
    assert_eq!(
        divider_coverage(half, half, 1.0, 3.0, 9.0, 6.0),
        0.0,
        "right EDGE unpainted (Solid)"
    );
    assert_eq!(
        divider_coverage(-half, half, 0.0, 3.0, 9.0, 1.0),
        0.0,
        "left EDGE unpainted (Dashed)"
    );
    assert_eq!(
        divider_coverage(half - DOUBLE_GAP, half, 2.0, 3.0, 9.0, 6.0),
        0.0,
        "Double's inner edge-flank (edge − DOUBLE_GAP) is killed — no spurious near-edge stripe"
    );
}

/// A span that ends at the route's end covers the last sample (road-file). A level straight has two
/// samples, so an uncovered last sample narrows the road over the WHOLE segment: 6.5 → 3.25 m of half
/// width for 4 lanes on 200 m. An end within 1 cm of the length, on either side, means the same: the
/// wire holds centimetres, and the length is an `f32` sum.
#[test]
fn a_lane_span_that_ends_at_the_routes_end_covers_the_last_sample() {
    let route = RouteInput::Segments(vec![RouteSegment {
        length: 200.0,
        turn: 0.0,
        rise: 0.0,
    }]);
    let four_lanes = 4.0 * LANE_WIDTH / 2.0;
    for end in [200.0, 199.995, 200.005] {
        let span = LaneSpan {
            start: 0.0,
            end,
            lane_count: 4,
            divider_pattern: DividerPattern::Solid,
            divider_color: [1.0, 1.0, 0.0],
            dash_on: 3.0,
            dash_gap: 9.0,
        };
        // `JsError` is not `Debug` natively, so no `expect` on the `Result`.
        let Ok(engine) = Engine::from_parts(&route, Vec::new(), None, vec![span], None, None, None) else {
            panic!("end {end}: the span is within the route");
        };
        for s in [0.0, 100.0, 199.0, 200.0] {
            let sample = engine.sample(s);
            assert_eq!(sample.half_width, four_lanes, "end {end}, s {s}");
            assert_eq!(sample.divider_pattern, DividerPattern::Solid, "end {end}, s {s}");
        }
    }
    // Two grains short of the end is a real end: the road is the default after it. Past one grain over
    // the end is still a fault (L2).
    let total = 200.0;
    let span = |end| LaneSpan {
        start: 0.0,
        end,
        lane_count: 4,
        divider_pattern: DividerPattern::Dashed,
        divider_color: [1.0; 3],
        dash_on: 3.0,
        dash_gap: 9.0,
    };
    let short = validate_lanes(vec![span(199.98)], total).expect("valid");
    assert_eq!(short[0].end, 199.98);
    assert_eq!(
        validate_lanes(vec![span(200.02)], total),
        Err(LaneError::Bounds)
    );
}
