//! ROUTE wire — the ROUTE (tag 1) and LANES (tag 2) section codecs. ROUTE has two layouts: version 1
//! holds the studio's polyline strings; version 2 holds numbers (road-file, decision 3): form 1 the
//! points, form 2 the segments. The frame (`config_wire.rs`) calls both write sides. Nothing here
//! imports a TOP module: the route's input type is `route/schema.rs`'s.

use crate::base::varint::{write_svarint, write_uvarint};
use crate::base::wire::{
    METRE_SCALE, Reader, SECTION_VERSION_V1, SECTION_VERSION_V2, SECTION_VERSION_V3, WireError, qm,
    whole, write_i32, write_str,
};
use crate::route::schema::{DividerPattern, LaneSpan, RouteInput, RouteSegment};

// ── ROUTE ───────────────────────────────────────────────────────────────────────────────────────────
//
//   version 1   polyline string · elevation string ("" = level)
//   version 2   form u8 ─ 1 points:   flags u8 (bit 0 = a height per point) · count · per point
//   │                                lat i32 · lng i32 · [height svarint]
//   │             └ 2 segments: count · per segment length svarint · turn svarint · rise svarint
//   version 3   version 2's payload · the track's view distance, centimetres svarint
//               (written only when the road sets it — view-distance.md)
//
// Grains: a latitude and a longitude are `i32` in units of 1e-7°. A height, a length and a rise are
// centimetres (`qm`). A turn is in thousandths of a degree.

/// The two forms of ROUTE version 2.
pub(crate) const ROUTE_FORM_POINTS: u8 = 1;
pub(crate) const ROUTE_FORM_SEGMENTS: u8 = 2;
/// The one flag of the points form: a height follows each point. The other bits are reserved.
const FLAG_HEIGHTS: u8 = 1;
/// A turn's grain: thousandths of a degree. The frame's degree grain (`qd`, 0.1°) is too coarse for a
/// turn: 0.05° over a short segment is a visible curve.
const TURN_SCALE: f32 = 1000.0;
/// A point's coordinate on the wire is in units of 1e-7°; the polyline codec's is 1e-5°, 100 of them.
const E7: f64 = 1e7;
const UNITS_PER_POLYLINE_UNIT: i32 = 100;
/// A height on the wire is in centimetres; the polyline's elevation codec counts decimetres, 10 of them.
const CM_PER_DECIMETRE: i32 = 10;

/// Encode the ROUTE payload in the route's own form, and give the section's layout version back: 1
/// for a polyline, 2 for the two numeric forms, 3 for a numeric form that also carries the track's
/// view distance (`view_distance: Some`, appended in centimetres — view-distance.md). A route the
/// wire cannot carry — points whose heights are not one per point, or a value that needs the
/// version-1 layout a polyline has — is refused (`W5`), never written short.
pub(crate) fn write_route(
    buf: &mut Vec<u8>,
    route: &RouteInput,
    view_distance: Option<f32>,
) -> Result<u8, WireError> {
    match route {
        RouteInput::Polyline { encoded, elevation } => {
            // Version 1 cannot extend: a value here is a silent drop waiting to happen, so refuse.
            if view_distance.is_some() {
                return Err(WireError::Unsupported("route"));
            }
            write_str(buf, encoded);
            write_str(buf, elevation.as_deref().unwrap_or(""));
            Ok(SECTION_VERSION_V1)
        }
        RouteInput::Points { points, heights } => {
            if heights
                .as_ref()
                .is_some_and(|heights| heights.len() != points.len())
            {
                return Err(WireError::Unsupported("route"));
            }
            buf.push(ROUTE_FORM_POINTS);
            buf.push(u8::from(heights.is_some()));
            write_uvarint(buf, points.len() as u32);
            for (index, &(lat, lng)) in points.iter().enumerate() {
                write_i32(buf, (lat * E7).round() as i32);
                write_i32(buf, (lng * E7).round() as i32);
                if let Some(heights) = heights {
                    qm(buf, heights[index]); // one per point: checked above
                }
            }
            Ok(match view_distance {
                None => SECTION_VERSION_V2,
                Some(view) => {
                    qm(buf, view);
                    SECTION_VERSION_V3
                }
            })
        }
        RouteInput::Segments(segments) => {
            buf.push(ROUTE_FORM_SEGMENTS);
            write_uvarint(buf, segments.len() as u32);
            for segment in segments {
                qm(buf, segment.length);
                write_svarint(buf, (segment.turn * TURN_SCALE).round() as i32);
                qm(buf, segment.rise);
            }
            Ok(match view_distance {
                None => SECTION_VERSION_V2,
                Some(view) => {
                    qm(buf, view);
                    SECTION_VERSION_V3
                }
            })
        }
    }
}

/// Decode the ROUTE payload of layout `version`, and the track's view distance with it: `None` for
/// version 1 or 2 (a committed track carries none), `Some(metres)` for version 3's appended
/// centimetres. The frame lets only the versions it knows come here; an unknown form or a reserved
/// flag is a malformed value (`W1`), refused like an out-of-range enum.
pub(crate) fn read_route(
    reader: &mut Reader,
    version: u8,
) -> Result<(RouteInput, Option<f32>), WireError> {
    match version {
        SECTION_VERSION_V1 => {
            let encoded = reader.string()?;
            let elevation = Some(reader.string()?).filter(|encoded| !encoded.is_empty());
            Ok((
                RouteInput::Polyline { encoded, elevation },
                None,
            ))
        }
        SECTION_VERSION_V2 | SECTION_VERSION_V3 => {
            let input = match reader.u8()? {
                ROUTE_FORM_POINTS => read_points(reader)?,
                ROUTE_FORM_SEGMENTS => read_segments(reader)?,
                _ => return Err(WireError::Truncated(reader.i)),
            };
            let view_distance = match version {
                SECTION_VERSION_V3 => Some(reader.qm()?),
                _ => None,
            };
            Ok((input, view_distance))
        }
        _ => Err(WireError::Version(version)),
    }
}

// Counts drive a `for` loop over a `Vec::new()` (NOT `with_capacity(count)`): a hostile count can't
// pre-allocate — it just reads until the section runs short and fails loud (bound-before-alloc).
fn read_points(reader: &mut Reader) -> Result<RouteInput, WireError> {
    let flags = reader.u8()?;
    if flags & !FLAG_HEIGHTS != 0 {
        return Err(WireError::Truncated(reader.i));
    }
    let count = reader.uvarint()? as usize;
    let with_heights = flags & FLAG_HEIGHTS != 0;
    let mut points = Vec::new();
    let mut heights = Vec::new();
    for _ in 0..count {
        let lat = reader.i32()?;
        let lng = reader.i32()?;
        points.push((e7_to_degrees(lat), e7_to_degrees(lng)));
        if with_heights {
            heights.push(cm_to_metres(reader.svarint()?));
        }
    }
    Ok(RouteInput::Points {
        points,
        heights: with_heights.then_some(heights),
    })
}

fn read_segments(reader: &mut Reader) -> Result<RouteInput, WireError> {
    let count = reader.uvarint()? as usize;
    let mut segments = Vec::new();
    for _ in 0..count {
        let length = reader.qm()?;
        // The importer divides by the length (κ and the slope). A zero or negative length is a
        // malformed value, refused here: past this point it would be a NaN slope and a blank road.
        if length <= 0.0 {
            return Err(WireError::Truncated(reader.i));
        }
        segments.push(RouteSegment {
            length,
            turn: reader.svarint()? as f32 / TURN_SCALE,
            rise: reader.qm()?,
        });
    }
    Ok(RouteInput::Segments(segments))
}

/// Degrees of a coordinate the wire holds in units of 1e-7°. A road that was a polyline has its points
/// on the polyline's coarser grid, 1e-5°. For such a coordinate (`units` is a multiple of 100) this is
/// the polyline decoder's own arithmetic (`n as f64 * 1e-5`, `polyline::decode`), bit for bit: the
/// remainder's term is `0.0`, and `x + 0.0` is `x`. So one road gives the same track in both forms.
/// `units as f64 * 1e-7` would round differently in about half the cases.
fn e7_to_degrees(units: i32) -> f64 {
    let polyline_units = units.div_euclid(UNITS_PER_POLYLINE_UNIT);
    let remainder = units.rem_euclid(UNITS_PER_POLYLINE_UNIT);
    polyline_units as f64 * 1e-5 + remainder as f64 * 1e-7
}

/// Metres of a height the wire holds in centimetres. A road that was a polyline has its heights on the
/// elevation codec's coarser grid, the decimetre. For such a height (`cm` is a multiple of 10) this is
/// the elevation decoder's own arithmetic (`e as f32 * 1e-1`, `polyline::decode_elevation`), bit for
/// bit — the reason of `e7_to_degrees` again.
fn cm_to_metres(cm: i32) -> f32 {
    let decimetres = cm.div_euclid(CM_PER_DECIMETRE);
    let centimetres = cm.rem_euclid(CM_PER_DECIMETRE);
    decimetres as f32 * 1e-1 + centimetres as f32 * 1e-2
}

/// The route of a road file from the numbers of `readRoad` (road-file, decision 2):
/// `[form, flags, …records]`. The units are the wire's own (1e-7°, cm, 0.001°), so each integer converts
/// exactly as the ROUTE reader converts it. `None`: an unknown form or flag, a record cut short, or a
/// segment with no length.
pub(crate) fn route_from_numbers(numbers: &[i32]) -> Option<RouteInput> {
    let (&[form, flags], records) = numbers.split_first_chunk::<2>()?;
    let form = u8::try_from(form).ok()?;
    let flags = u8::try_from(flags).ok()?;
    match form {
        ROUTE_FORM_POINTS if flags & !FLAG_HEIGHTS == 0 => {
            let with_heights = flags == FLAG_HEIGHTS;
            let stride = if with_heights { 3 } else { 2 };
            let records = records.chunks_exact(stride);
            if !records.remainder().is_empty() {
                return None;
            }
            let points = records
                .clone()
                .map(|record| (e7_to_degrees(record[0]), e7_to_degrees(record[1])))
                .collect();
            let heights =
                with_heights.then(|| records.map(|record| cm_to_metres(record[2])).collect());
            Some(RouteInput::Points { points, heights })
        }
        ROUTE_FORM_SEGMENTS if flags == 0 => {
            let records = records.chunks_exact(3);
            if !records.remainder().is_empty() {
                return None;
            }
            records
                .map(|record| {
                    (record[0] > 0).then(|| RouteSegment {
                        length: record[0] as f32 / METRE_SCALE,
                        turn: record[1] as f32 / TURN_SCALE,
                        rise: record[2] as f32 / METRE_SCALE,
                    })
                })
                .collect::<Option<Vec<_>>>()
                .map(RouteInput::Segments)
        }
        _ => None,
    }
}

// ── LANES ───────────────────────────────────────────────────────────────────────────────────────────

/// The numbers of one lane span in `readRoad`'s `laneRecords`.
const LANE_RECORD: usize = 9;

/// The lane spans of a road file: `[start, end, lane_count, divider, r, g, b, dash_on, dash_gap]` per
/// span. An `end` of ∞ means "to the route's end" and takes `route_length`. `None`: a record cut short,
/// a `start` that is not finite, or a count or divider that is not one. The lane RULES (L1–L6) run
/// when the track is loaded.
pub(crate) fn lane_spans_from_records(records: &[f32], route_length: f32) -> Option<Vec<LaneSpan>> {
    let records = records.chunks_exact(LANE_RECORD);
    if !records.remainder().is_empty() {
        return None;
    }
    records
        .map(|record| {
            let &[start, end, lane_count, divider, red, green, blue, dash_on, dash_gap] = record
            else {
                return None; // unreachable: `chunks_exact` gives LANE_RECORD numbers
            };
            let end = if end == f32::INFINITY { route_length } else { end };
            if !start.is_finite() || !end.is_finite() {
                return None;
            }
            let divider = u8::try_from(whole(divider)?).ok()?;
            Some(LaneSpan {
                start,
                end,
                lane_count: whole(lane_count)?,
                divider_pattern: DividerPattern::try_from(divider).ok()?,
                divider_color: [red, green, blue],
                dash_on,
                dash_gap,
            })
        })
        .collect()
}

pub(crate) fn write_lanes(buf: &mut Vec<u8>, lane_spans: &[LaneSpan]) {
    write_uvarint(buf, lane_spans.len() as u32);
    for span in lane_spans {
        write_lane_span(buf, span);
    }
}

fn write_lane_span(buf: &mut Vec<u8>, span: &LaneSpan) {
    qm(buf, span.start);
    qm(buf, span.end);
    write_uvarint(buf, span.lane_count);
    buf.push(span.divider_pattern as u8);
    for &component in &span.divider_color {
        // colour → 8-bit (×255); the default white [1,1,1] round-trips exact (½-grain ≈ 1/510).
        buf.push((component.clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    qm(buf, span.dash_on);
    qm(buf, span.dash_gap);
}

/// Counts drive a `for` loop over a `Vec::new()` (NOT `with_capacity(count)`): a hostile count can't
/// pre-allocate — it just reads until the buffer runs short and fails loud (bound-before-alloc).
pub(crate) fn read_lanes(reader: &mut Reader) -> Result<Vec<LaneSpan>, WireError> {
    let count = reader.uvarint()? as usize;
    let mut lane_spans = Vec::new();
    for _ in 0..count {
        lane_spans.push(read_lane_span(reader)?);
    }
    Ok(lane_spans)
}

fn read_lane_span(reader: &mut Reader) -> Result<LaneSpan, WireError> {
    let start = reader.qm()?;
    let end = reader.qm()?;
    let lane_count = reader.uvarint()?;
    let pattern_byte = reader.u8()?;
    let divider_pattern =
        DividerPattern::try_from(pattern_byte).map_err(|_| WireError::Truncated(reader.i))?;
    let divider_color = [
        f32::from(reader.u8()?) / 255.0,
        f32::from(reader.u8()?) / 255.0,
        f32::from(reader.u8()?) / 255.0,
    ];
    let dash_on = reader.qm()?;
    let dash_gap = reader.qm()?;
    Ok(LaneSpan {
        start,
        end,
        lane_count,
        divider_pattern,
        divider_color,
        dash_on,
        dash_gap,
    })
}

