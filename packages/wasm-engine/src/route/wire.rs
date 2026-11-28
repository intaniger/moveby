//! ROUTE wire — the ROUTE (tag 1) and LANES (tag 2) section codecs: the polyline +
//! elevation strings and the lane spans. The frame lives in `config_wire.rs`.

use crate::base::varint::write_uvarint;
use crate::base::wire::{qm, write_str, Reader, WireError};
use crate::contract::EngineConfig;
use crate::route::schema::{DividerPattern, LaneSpan};

/// The route payload: the polyline string, then the elevation string (`""` = no elevation channel, the
/// engine's own absent → level canonicalization).
pub(crate) fn write_route(buf: &mut Vec<u8>, config: &EngineConfig) {
    write_str(buf, &config.polyline);
    write_str(buf, config.elevation.as_deref().unwrap_or(""));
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

pub(crate) fn read_route(reader: &mut Reader) -> Result<(String, Option<String>), WireError> {
    let polyline = reader.string()?;
    let elevation = Some(reader.string()?).filter(|encoded| !encoded.is_empty());
    Ok((polyline, elevation))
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

