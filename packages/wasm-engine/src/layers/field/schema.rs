//! FIELD schema — the ground-span contract (engine-scenery-field.v1 §3.2/§5): `Side`,
//! `FieldSpan`, the E-rules and their error type, behind the pure
//! `resolve_and_validate_fields` / `validate_field_atlas_cells` seams. `Side` is the one
//! `#[wasm_bindgen]` JS export among the schema types.

use crate::base::atlas::AtlasGrid;
// Off with its attributes in the `tooling` flavor, which exports `encode_track_bytes` only.
#[cfg(not(feature = "tooling"))]
use wasm_bindgen::prelude::*;

/// Which side(s) of the road a field span covers, in driving direction. `#[wasm_bindgen]` exports
/// it to TS as a NUMERIC enum (`Side.Left = 0`, `Right = 1`, `Both = 2`), so the JS config writes
/// `side: wasm.Side.Both`. The decoder reads that number and maps it through `TryFrom<u8>` below, which
/// rejects an out-of-range value at the boundary (contract §5: `side` has no domain-error row; its
/// validity IS the type).
#[cfg_attr(not(feature = "tooling"), wasm_bindgen)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Left,
    Right,
    Both,
}

impl TryFrom<u8> for Side {
    type Error = &'static str; // &'static (no format!): the decoder maps any Err to a field-key JsError
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Side::Left),
            1 => Ok(Side::Right),
            2 => Ok(Side::Both),
            _ => Err("invalid Side (expected 0=Left, 1=Right, 2=Both)"),
        }
    }
}

impl Side {
    /// The road-right sign(s) this side emits a field on: Left → [−1], Right → [+1], Both → both.
    /// `sign = ±1` selects the lateral direction exactly as `TrackPoint::edge` / `lateral_point`.
    pub(crate) fn signs(self) -> &'static [f32] {
        match self {
            Side::Left => &[-1.0],
            Side::Right => &[1.0],
            Side::Both => &[-1.0, 1.0],
        }
    }
}

/// One textured-ground span (engine-scenery-field.v1 §3.2). JS sends a plain object (the hand-authored
/// `FieldSpan` TS interface, NOT wasm-bindgen-exported); `decode.rs` reads it (camelCase keys). `pub`
/// fields: the `tests/` idiom (cross-crate reach) AND read by the field emit. An unknown key is ignored
/// (OQ1-B: machine-generated config); a missing REQUIRED key still throws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldSpan {
    /// arc-length where the span begins (m).
    pub start: f32,
    /// arc-length where it ends (m), half-open `[start, end)`. `None` (absent) = to track end,
    /// resolved at construction once the polyline is decoded.
    pub end: Option<f32>,
    /// which side(s) it covers.
    pub side: Side,
    /// which bound ground texture surfaces it (renderer registry index); absent ⇒ 0. FILE mode only
    /// (used when `sprite` is absent).
    pub texture_id: u32,
    /// v1.1 (scenery-atlas-cells) → v1.2 (field-owned atlas) — `Some` ⇒ ATLAS-CELL mode: the ground
    /// samples the FIELDS' OWN atlas (`EngineConfig.fields_atlas` — a dedicated sheet, distinct from
    /// `scenery.atlas`) at this cell (fract-tiled into the ½-texel-inset sub-rect, NEAREST/no-mips)
    /// instead of a `texture_id` REPEAT tile. `None` ⇒ FILE mode (unchanged, byte-identical). Mutually
    /// exclusive with `texture_id`.
    pub sprite: Option<u16>,
    /// v1.1 — the `[cols, rows]` block for `sprite` (the objects' `cell_span` twin); default `[1, 1]`.
    /// Ignored when `sprite` is absent. E5: the block must fit the fields atlas grid (`fields_atlas`).
    pub cell_span: [u32; 2],
}

/// Why a field-span config was rejected (E1–E6, contract §5; E3 is a retired row). A pure Rust error (not
/// `JsError`) so the
/// validator below is a `cargo test` seam to the EXACT rule; `from_parts`/`new` map it to a short STABLE
/// JS code (no `.wasm` prose — apps/studio translates it).
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum FieldError {
    Range,        // E1: start < 0, start ≥ end, or NaN
    EndPastTrack, // E2: end > track_length
    Overlap,      // E4: same-side overlap
    AtlasCell, // E5 (v1.2): a `sprite`-set span with NO `fields_atlas` declared, or a cellSpan block off its grid
    AtlasDims, // E6 (v1.2, the `SceneryError::AtlasDims` twin): a declared `fields_atlas` with cols/rows < 1
    // or px dims not a whole multiple of the cell count.
}

impl FieldError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            FieldError::Range => "FIELD_RANGE",
            FieldError::EndPastTrack => "FIELD_END",
            FieldError::Overlap => "FIELD_OVERLAP",
            FieldError::AtlasCell => "FIELD_ATLAS_CELL",
            FieldError::AtlasDims => "FIELD_ATLAS_DIMS",
        }
    }
}

/// Resolve ONE span's `end: None` → the track end and check E1–E2 (range, end-past-track). Returns the
/// resolved span (`end` now `Some`) or the first failing rule. E4 (cross-span overlap) is NOT here — it is
/// pairwise, so it can only run once every span is resolved.
fn resolve_and_check_field(
    mut span: FieldSpan,
    track_length: f32,
) -> Result<FieldSpan, FieldError> {
    let end = span.end.unwrap_or(track_length);
    span.end = Some(end);
    // E1 — range: 0 ≤ start < end, no NaN.
    if span.start.is_nan() || end.is_nan() || span.start < 0.0 || span.start >= end {
        return Err(FieldError::Range);
    }
    // E2 — end within the track (only an EXPLICIT end can exceed; None resolved to track_length).
    if end > track_length {
        return Err(FieldError::EndPastTrack);
    }
    Ok(span)
}

/// Resolve each span's `end: None` → the track end, validate E1, E2 and E4 (the FIRST failure
/// returns — atomic construction, contract §5), then sort by `start`. A PURE fn of `(fields,
/// track_length)` — the `cargo test` seam for the error model (§1: validation behind a pure fn).
/// `pub`: the `tests/` idiom, not a JS export (free fn, `FieldError`/`FieldSpan` are not wasm-bindgen).
pub fn resolve_and_validate_fields(
    fields: Vec<FieldSpan>,
    track_length: f32,
) -> Result<Vec<FieldSpan>, FieldError> {
    // E1–E2 + resolve, per span, table order — `collect::<Result<…>>` short-circuits on the FIRST `Err`
    // (atomic, §5) and otherwise yields the resolved Vec.
    let mut fields: Vec<FieldSpan> = fields
        .into_iter()
        .map(|span| resolve_and_check_field(span, track_length))
        .collect::<Result<_, _>>()?;
    // E4 — same-side overlap. `Both` occupies BOTH sides, so it shares with anything; Left/Right
    // share only with their own kind. Half-open [start, end): abutting spans (end_a == start_b) do
    // NOT overlap. O(n²) over the handful of declared spans, in declaration order. (`end` is
    // `Some(..)` after the resolve loop above.)
    for (i, a) in fields.iter().enumerate() {
        for b in &fields[i + 1..] {
            let shares_side = a.side == b.side || a.side == Side::Both || b.side == Side::Both;
            let ranges_overlap = a.start < b.end.unwrap() && b.start < a.end.unwrap();
            if shares_side && ranges_overlap {
                return Err(FieldError::Overlap);
            }
        }
    }
    fields.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(fields)
}

/// E5/E6 (v1.1 scenery-atlas-cells → v1.2 field-owned atlas). A field span in ATLAS-CELL mode (`sprite`
/// set) sources its ground from `EngineConfig.fields_atlas` — its OWN grid, independent of `scenery.atlas`
/// (fields render with zero scenery objects declared) — so it needs one declared (E5), the declared grid
/// itself must have sane dims (E6, the `SceneryError::AtlasDims`/O1 twin — checked HERE rather than by a
/// separate `validate_scenery`-style pass, since `fields_atlas` has no other validator), AND its
/// `cell_span` block must FIT that grid (E5, the objects' O7 twin). A file-mode span (`sprite` None) is
/// untouched. All arithmetic is `u64` so a hostile huge `cell_span` fails loud, never overflows. A PURE fn
/// of `(fields, atlas)` — the `cargo test` seam to the exact rule.
pub fn validate_field_atlas_cells(
    fields: &[FieldSpan],
    atlas: Option<AtlasGrid>,
) -> Result<(), FieldError> {
    // E6 — dims sane BEFORE any per-span cell math (no div-by-zero in `sprite % cols` below). Runs
    // whenever a grid is declared at all, even if (today) no span ends up referencing it — the
    // `validate_scenery` O1 precedent: a declared grid is validated on its own, not only when used.
    // `AtlasGrid::dims_bad` is the O1 rule's one home.
    if let Some(a) = atlas
        && a.dims_bad()
    {
        return Err(FieldError::AtlasDims);
    }
    for span in fields.iter() {
        let Some(sprite) = span.sprite else { continue }; // FILE mode ⇒ E5 does not apply
        // No fields atlas to sample ⇒ reject (the D-P2-b contract delta: §5 drafted E5 as block-fit only).
        let Some(atlas) = atlas else {
            return Err(FieldError::AtlasCell);
        };
        let (cols, rows) = (u64::from(atlas.cols), u64::from(atlas.rows));
        let (s, [sc, sr]) = (u64::from(sprite), span.cell_span);
        let (col0, row0) = (s % cols, s / cols); // cols ≥ 1 — E6 above guarantees it
        let fits = s < cols * rows
            && sc >= 1
            && sr >= 1
            && col0 + u64::from(sc) <= cols
            && row0 + u64::from(sr) <= rows;
        if !fits {
            return Err(FieldError::AtlasCell);
        }
    }
    Ok(())
}

