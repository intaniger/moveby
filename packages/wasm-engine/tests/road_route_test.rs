//! The road file's route in the engine (road-file, decision 4): a `segments` route gives the
//! `TrackSegment`s directly. A segment with `turn` 0 is a straight; another is an arc with
//! `κ = turn·π/180 / length`, positive clockwise (ST1). The rises go through the same vertical smoothing
//! as a GPS hill, so a hill has no crease and the road keeps its net rise. The points form must give the
//! track that the same road gives as a polyline, bit for bit.

use std::f32::consts as math;
use wasm_engine::polyline::{decode, decode_elevation};
use wasm_engine::track::{SegmentKind, TrackSegment};
use wasm_engine::{Engine, EngineConfig, RouteInput, RouteSegment, decode_config, encode_config};

fn segment(length: f32, turn: f32, rise: f32) -> RouteSegment {
    RouteSegment { length, turn, rise }
}

/// A road from a `segments` route, with no lane, field, scenery or text.
fn road(segments: Vec<RouteSegment>) -> Engine {
    Engine::from_parts(
        &RouteInput::Segments(segments),
        Vec::new(),
        None,
        Vec::new(),
        None,
        None,
        None,
    )
    .expect("a segments route builds")
}

/// ST1, the straight: 100 m and no turn is one straight of 100 m, level, along +Z.
#[test]
fn segments_straight_100m_gives_a_100m_track() {
    let engine = road(vec![segment(100.0, 0.0, 0.0)]);
    assert_eq!(engine.track_length(), 100.0);
    // A level straight has two samples: its start and the closing end.
    assert_eq!(engine.core.samples.len(), 2);
    let end = engine.sample(engine.track_length());
    assert_eq!(end.center.x, 0.0);
    assert_eq!(end.center.z, 100.0);
}

/// ST1, the arc: a 90° turn over 157.08 m is κ = (π/2) / 157.08 ≈ 0.01, a radius of about 100 m. The
/// heading at the end is π/2.
///
///   Z ↑  start (0, 0), facing +Z
///   │ │   ╭──────────● end (R, R), facing +X
///   │ │  ╱           heading π/2
///   │ │ ●  centre (R, 0)
///   │ ╰─────────────────→ X   (a positive turn is clockwise seen from above: a right turn)
#[test]
fn segments_turn_90_over_157_08m_ends_at_heading_pi_over_2() {
    let engine = road(vec![segment(157.08, 90.0, 0.0)]);
    let end = engine.sample(engine.track_length());
    assert!(
        (end.heading - math::FRAC_PI_2).abs() < 1e-4,
        "heading {}",
        end.heading
    );
    // The quarter circle ends at (R, R): the road bends toward +X from a +Z start.
    assert!((end.center.x - 100.0).abs() < 1e-2, "x {}", end.center.x);
    assert!((end.center.z - 100.0).abs() < 1e-2, "z {}", end.center.z);
}

/// The rise: 4 m over 80 m is one segment with slope 0.05 and no rate. The end is 4 m up.
#[test]
fn segments_rise_4_over_80m_ends_4m_up() {
    let engine = road(vec![segment(80.0, 0.0, 4.0)]);
    let end = engine.sample(engine.track_length());
    assert!((end.center.y - 4.0).abs() < 1e-4, "y {}", end.center.y);
}

/// A hill keeps its net rise. 4 m up over 80 m, then 200 m flat. The smoothed slopes at the three
/// vertices are 0.05, 4/280 ≈ 0.0143 and 0: the first segment no longer reaches the crest alone, the
/// road still climbs in the "flat" segment, and the whole road ends 4 m up.
///
///   y ↑        literal:  ●━━━━━━━━━ 4 m          smoothed:  ○ · · · · · ● 4 m
///   │        ╱                              2.57 m ○         (the slope is the same on
///   │   1.64 m○  (at 40 m, under the              ╱            both sides of 80 m)
///   │       ╱        literal 2.0 m)            ╱
///   └───────┬──────────┬──────────────→ s
///          40 m       80 m          280 m
#[test]
fn segments_keep_the_net_rise_over_a_hill() {
    let engine = road(vec![segment(80.0, 0.0, 4.0), segment(200.0, 0.0, 0.0)]);
    let crest = engine.sample(80.0).center.y;
    assert!((engine.sample(40.0).center.y - 1.6429).abs() < 1e-3, "under the literal slope");
    assert!((crest - 2.5714).abs() < 1e-3, "the crest is shared with the flat segment");
    assert!(engine.sample(100.0).center.y > crest, "the road still climbs after 80 m");
    assert!((engine.sample(engine.track_length()).center.y - 4.0).abs() < 1e-4, "the net rise");
}

/// A negative turn is a left turn: the road bends toward −X, and the heading at the end is −π/2.
#[test]
fn segments_negative_turn_turns_left() {
    let engine = road(vec![segment(157.08, -90.0, 0.0)]);
    let end = engine.sample(engine.track_length());
    assert!(end.center.x < -99.0, "x {}", end.center.x);
    assert!((end.heading + math::FRAC_PI_2).abs() < 1e-4, "heading {}", end.heading);
}

/// Every bit of a segment, so two importers are compared exactly.
fn bits(segment: &TrackSegment) -> [u32; 4] {
    let curvature = match segment.kind {
        SegmentKind::Straight => 0.0,
        SegmentKind::Arc { curvature } => curvature,
    };
    [segment.length, curvature, segment.slope, segment.slope_rate].map(f32::to_bits)
}

/// The points form (road-file, decision 3): a committed road, held as numbers in the track file, gives
/// the segments of its polyline bit for bit. The numbers are integers on the wire (1e-7°, cm), so the
/// reader must convert them with the polyline decoder's own arithmetic.
#[test]
fn points_route_gives_the_segments_of_the_same_polyline() {
    let polyline = include_str!("fixtures/polyline.txt").trim();
    let elevation = include_str!("fixtures/elevation.txt").trim();
    let config = EngineConfig {
        route: RouteInput::Points {
            points: decode(polyline),
            heights: Some(decode_elevation(elevation)),
        },
        fields: Vec::new(),
        fields_atlas: None,
        lane_spans: Vec::new(),
        scenery: None,
        text: None,
        view_distance: None,
    };
    let bytes = encode_config(&config).expect("a points route encodes");
    let route = decode_config(&bytes).expect("it decodes").route;
    assert_eq!(route, config.route, "the numbers come back equal");

    let expected = RouteInput::from_polyline(polyline, Some(elevation))
        .to_segments()
        .expect("the committed road");
    let actual = route.to_segments().expect("one height per point");
    assert!(expected.len() > 100, "a real road, {} segments", expected.len());
    assert_eq!(actual.len(), expected.len());
    for (index, (actual, expected)) in actual.iter().zip(&expected).enumerate() {
        assert_eq!(bits(actual), bits(expected), "segment {index}");
    }
}
