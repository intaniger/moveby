//! ROUTE schema — the route contract (`RouteInput`: a polyline, GPS points or road segments) and the
//! lane contract (engine-lanes.v1, OQ3: Route): the divider shape, `LaneSpan` and `LaneError`. The
//! lane GEOMETRY (split + per-sample width and style) lives in `route/track.rs`; the route IMPORTER
//! (`RouteInput::to_segments`) lives in `route/polyline.rs`. The data + the error types live here.

// Off with its attributes in the `tooling` flavor, which exports `encode_track_bytes` only.
#[cfg(not(feature = "tooling"))]
use wasm_bindgen::prelude::*;

/// The SHAPE of a lane divider (engine-lanes.v1.1 §4, lane-divider-type.md). `#[wasm_bindgen]` exports it to
/// TS as a NUMERIC enum (`DividerPattern.Dashed = 0`, `Solid = 1`, `Double = 2`), so the JS config writes
/// `dividerPattern: wasm.DividerPattern.Double`. The decoder reads that number through `TryFrom<u8>` (rejects
/// out-of-range at the boundary — its validity IS the type, the `Side` precedent, no domain-error row). COLOUR
/// and dash lengths are SEPARATE `LaneSpan` axes, not folded into this enum (option B of OQ#3).
#[cfg_attr(not(feature = "tooling"), wasm_bindgen)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DividerPattern {
    Dashed, // 0 — the default: a dashed stripe (today's centre line); dash_on/dash_gap set the cadence
    Solid,  // 1 — a continuous stripe
    Double, // 2 — two parallel stripes straddling the boundary (the no-passing centreline)
}

impl TryFrom<u8> for DividerPattern {
    type Error = &'static str; // &'static (no format!): the decoder maps any Err to a field-key JsError
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(DividerPattern::Dashed),
            1 => Ok(DividerPattern::Solid),
            2 => Ok(DividerPattern::Double),
            _ => Err("invalid DividerPattern (expected 0=Dashed, 1=Solid, 2=Double)"),
        }
    }
}

/// One lane span (engine-lanes.v1 §4): a distance range `[start, end)` at a constant `lane_count`. The road
/// half-width there is `lane_count × LANE_WIDTH / 2`; uncovered arc-length defaults to 2 lanes. JS sends a
/// plain object (camelCase `laneCount`); `decode.rs` reads it. `pub` fields: the `tests/` idiom + read by
/// `track::validate_lanes`/`assign_lane_widths`. The lane GEOMETRY (split + per-sample width) lives in
/// `track.rs`; only the data + error type live here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaneSpan {
    /// arc-length where the span begins (m).
    pub start: f32,
    /// arc-length where it ends (m), half-open `[start, end)`. An end within 1 cm of the route's length
    /// means "to the route's end": `validate_lanes` makes it ∞.
    pub end: f32,
    /// lanes in this span; `1..=8` (L1). Road width = `lane_count × LANE_WIDTH`.
    pub lane_count: u32,
    /// v1.1 — the divider SHAPE for every interior divider in this span (absent ⇒ `Dashed`).
    pub divider_pattern: DividerPattern,
    /// v1.1 — the divider COLOUR, RGB 0..1 (absent ⇒ `[1, 1, 1]` white). Applies to EVERY pattern (L6).
    pub divider_color: [f32; 3],
    /// v1.1 — dash painted / gap lengths (m) for a `Dashed` pattern (absent ⇒ `DASH_ON_LENGTH` / `DASH_GAP_LENGTH`,
    /// 3 / 9). Ignored by Solid/Double; validated `> 0` finite only when `Dashed` (L5).
    pub dash_on: f32,
    pub dash_gap: f32,
}

/// Why a `laneSpans` config was rejected (L1–L6, engine-lanes.v1 §5). A pure Rust error (not `JsError`) so
/// `track::validate_lanes` is a `cargo test` seam to the EXACT rule; `from_parts` maps it to a short STABLE
/// JS code (no `.wasm` prose — apps/studio translates it, like FieldError).
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum LaneError {
    Count,   // L1: lane_count ∉ 1..=8
    Bounds,  // L2: start/end non-finite, start < 0, start ≥ end, or end > track_length
    Overlap, // L3: two spans overlap (half-open; abutting is fine)
    Taper,   // L4: two width-change boundaries closer than LANE_TAPER_M (centered tapers collide)
    Dash, // L5 (v1.1): a Dashed span's dash_on/dash_gap ≤ 0 or non-finite (Solid/Double ignore them)
    Color, // L6 (v1.1): a divider_color component non-finite or outside [0, 1]
}

impl LaneError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            LaneError::Count => "LANE_COUNT",
            LaneError::Bounds => "LANE_BOUNDS",
            LaneError::Overlap => "LANE_OVERLAP",
            LaneError::Taper => "LANE_TAPER",
            LaneError::Dash => "LANE_DASH",
            LaneError::Color => "LANE_COLOR",
        }
    }
}

/// One segment of a road file's `segments` route (road-file, decision 11): `length` metres, `turn`
/// degrees over the segment (positive clockwise, the sign of `SegmentKind::Arc`), `rise` metres.
/// `pub` fields + `Debug`/`PartialEq`: the `tests/` idiom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteSegment {
    pub length: f32,
    pub turn: f32,
    pub rise: f32,
}

/// The route of an `EngineConfig`: one of three forms (road-file, option B). One input, so a track with
/// no route, or with two routes, cannot be written. `to_segments` (in `polyline.rs`, the importer) gives
/// the `TrackSegment`s of each form. `Debug`/`PartialEq`: the `tests/` idiom, the wire round-trip.
#[derive(Debug, PartialEq)]
pub enum RouteInput {
    /// A Google polyline and its optional elevation string: the studio's form, ROUTE section version 1.
    Polyline {
        encoded: String,
        elevation: Option<String>,
    },
    /// GPS points as `(lat, lng)` in degrees, with a height in metres on every point or on none.
    Points {
        points: Vec<(f64, f64)>,
        heights: Option<Vec<f32>>,
    },
    /// Road segments.
    Segments(Vec<RouteSegment>),
}

impl RouteInput {
    /// A polyline route from borrowed strings: how the `tests/` build the route they hand to
    /// `from_parts`. `pub` for that reach; not a JS type.
    pub fn from_polyline(encoded: &str, elevation: Option<&str>) -> RouteInput {
        RouteInput::Polyline {
            encoded: encoded.to_owned(),
            elevation: elevation.map(str::to_owned),
        }
    }
}
