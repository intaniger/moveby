//! FIELD wire — the FIELD (tag 3) section codecs: the spans + the field's own atlas grid.

// ── Fields (the FIELD section: spans + the field's own atlas grid) ─────────────────────────────────────
//
// ATLAS-CELL-only on the wire (OQ2): no mode bit like `scenery`'s sprite/atlas split has none either —
// every span here samples `fields_atlas` (its OWN grid, NOT `scenery.atlas`), so `sprite` is
// unconditionally written/read and `texture_id` (FILE mode) never crosses the seam. A FILE-mode span
// (`sprite: None`) refuses the WHOLE `fields` list fail-loud (`W5`) rather than silently dropping just
// that span (§7) — `encode` never partially encodes. Author order is preserved (the `lane_spans`
// precedent: a short, undelta-encoded list — unlike `scenery.objects`/`text.labels`, `start` here is
// plain `qm`, not a Δ from a previous SORTED entry, so there is no compactness reason to sort; the
// downstream `resolve_and_validate_fields` re-sorts by `start` regardless of wire order).
//
// `fields_atlas` rides RIGHT AFTER the spans, in the same section — REQUIRED the moment `fields` is
// non-empty (every span needs a grid to interpret its `sprite`/`cell_span` against). With no span there
// is no FIELD section at all. This is the wire twin of `EngineConfig.fields_atlas` (layers/field/schema.rs) / E5-E6
// (`validate_field_atlas_cells`).


use crate::base::atlas::AtlasGrid;
use crate::base::varint::write_uvarint;
use crate::base::wire::{qm, whole, write_u16, Reader, WireError};
use crate::layers::field::schema::{FieldSpan, Side};

/// Encode the `fields` section. Refuses fail-loud (`W5`) the moment ANY span is FILE mode — checked
/// BEFORE any span is written, so a rejected config never emits a partial section.
pub(crate) fn write_fields(buf: &mut Vec<u8>, fields: &[FieldSpan]) -> Result<(), WireError> {
    if fields.iter().any(|f| f.sprite.is_none()) {
        return Err(WireError::Unsupported("fields"));
    }
    write_uvarint(buf, fields.len() as u32);
    for span in fields {
        write_field_span(buf, span);
    }
    Ok(())
}

fn write_field_span(buf: &mut Vec<u8>, span: &FieldSpan) {
    let has_end = span.end.is_some();
    let has_cell_span = span.cell_span != [1, 1];
    let flags = u8::from(has_end) | (u8::from(has_cell_span) << 1);
    buf.push(flags);
    qm(buf, span.start);
    if let Some(end) = span.end {
        qm(buf, end);
    }
    buf.push(span.side as u8);
    // ATLAS-only (OQ2): `write_fields` already refused if `sprite` were `None` — always `Some` here.
    write_u16(
        buf,
        span.sprite
            .expect("write_fields already refused a FILE-mode span"),
    );
    if has_cell_span {
        write_uvarint(buf, span.cell_span[0]);
        write_uvarint(buf, span.cell_span[1]);
    }
}

/// Encode the `fields_atlas` grid — NO presence byte: its presence is IMPLIED by `fields` being non-empty
/// (an atlas-cell span is meaningless without a grid, so the two travel together). `fields` empty ⇒ write
/// nothing. `fields` non-empty ⇒ `atlas` MUST be `Some` (refuses fail-loud, `"fields_atlas"`), else the 4
/// uvarints (cols, rows, pxWidth, pxHeight) — the SAME 4 fields `write_scenery` writes for
/// `scenery.atlas`, just for a different, independent grid.
pub(crate) fn write_fields_atlas(
    buf: &mut Vec<u8>,
    fields: &[FieldSpan],
    atlas: Option<AtlasGrid>,
) -> Result<(), WireError> {
    if fields.is_empty() {
        return Ok(()); // nothing to interpret ⇒ nothing to write
    }
    let Some(atlas) = atlas else {
        return Err(WireError::Unsupported("fields_atlas"));
    };
    write_uvarint(buf, atlas.cols);
    write_uvarint(buf, atlas.rows);
    write_uvarint(buf, atlas.px_width);
    write_uvarint(buf, atlas.px_height);
    Ok(())
}

// ── Fields — decode ─────────────────────────────────────────────────────────────────────────────────

/// Decode the `fields` section — always ATLAS-CELL spans (the wire has no FILE-mode representation,
/// OQ2): `sprite` is unconditionally `Some`, `texture_id` defaults to 0 (unused — FILE mode never
/// reaches here). E1–E6 validation re-runs downstream in `from_parts`, not here — `decode` only
/// reconstructs the raw struct (mirrors `read_scenery`/`read_text`).
pub(crate) fn read_fields(reader: &mut Reader) -> Result<Vec<FieldSpan>, WireError> {
    let count = reader.uvarint()? as usize;
    let mut fields = Vec::new();
    for _ in 0..count {
        fields.push(read_field_span(reader)?);
    }
    Ok(fields)
}

fn read_field_span(reader: &mut Reader) -> Result<FieldSpan, WireError> {
    let flags = reader.u8()?;
    let start = reader.qm()?;
    let end = if flags & 0b1 != 0 {
        Some(reader.qm()?)
    } else {
        None
    };
    let side_byte = reader.u8()?;
    let side = Side::try_from(side_byte).map_err(|_| WireError::Truncated(reader.i))?;
    let sprite = reader.u16()?;
    let cell_span = if flags & 0b10 != 0 {
        [reader.uvarint()?, reader.uvarint()?]
    } else {
        [1, 1]
    };
    Ok(FieldSpan {
        start,
        end,
        side,
        texture_id: 0, // FILE mode cannot reach the wire (OQ2) — unused default
        sprite: Some(sprite),
        cell_span,
    })
}

/// Decode the `fields_atlas` grid — the `write_fields_atlas` twin: NO
/// presence byte, inferred from whether `fields` (just decoded) is empty. `fields` empty ⇒ nothing was
/// written ⇒ read nothing, `None`. `fields` non-empty ⇒ a validly-encoded blob always has the 4 uvarints
/// here (`encode` refused otherwise) — an adversarial/truncated blob short of them fails loud via the
/// underlying `uvarint()`'s own bound-before-read guard (W1), same as every other section. E5/E6
/// (`validate_field_atlas_cells`) re-validates the grid dims + cell fit downstream in `from_parts`, not
/// here — `decode` only reconstructs the raw value (mirrors `read_fields`).
pub(crate) fn read_fields_atlas(
    reader: &mut Reader,
    fields: &[FieldSpan],
) -> Result<Option<AtlasGrid>, WireError> {
    if fields.is_empty() {
        return Ok(None);
    }
    Ok(Some(AtlasGrid {
        cols: reader.uvarint()?,
        rows: reader.uvarint()?,
        px_width: reader.uvarint()?,
        px_height: reader.uvarint()?,
    }))
}

/// The numbers of one field span in `readRoad`'s `fieldRecords`.
const FIELD_RECORD: usize = 4;

/// The field spans of a road file: `[start, end, side, tile]` per span. An `end` of ∞ means "to the
/// route's end", which a field span says as `None`. A road file's field is one atlas cell per tile.
/// `None`: a record cut short, a bound that is not finite, or a side or tile that is not one. The field
/// RULES (E1–E6) run when the track is loaded.
pub(crate) fn field_spans_from_records(records: &[f32]) -> Option<Vec<FieldSpan>> {
    let records = records.chunks_exact(FIELD_RECORD);
    if !records.remainder().is_empty() {
        return None;
    }
    records
        .map(|record| {
            let &[start, end, side, tile] = record else {
                return None; // unreachable: `chunks_exact` gives FIELD_RECORD numbers
            };
            let end = (end != f32::INFINITY).then_some(end);
            if !start.is_finite() || end.is_some_and(|end| !end.is_finite()) {
                return None;
            }
            let side = u8::try_from(whole(side)?).ok()?;
            Some(FieldSpan {
                start,
                end,
                side: Side::try_from(side).ok()?,
                texture_id: 0,
                sprite: Some(u16::try_from(whole(tile)?).ok()?),
                cell_span: [1, 1],
            })
        })
        .collect()
}
