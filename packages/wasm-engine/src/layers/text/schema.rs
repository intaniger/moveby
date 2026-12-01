//! TEXT schema — the label contract (engine-text.v1 §4/§5): `GlyphRecord`, `FontConfig`,
//! `RoadLabel`, `TextConfig`, the T-rules and their error type, behind the pure
//! `validate_text` seam.

use crate::base::color::color_bad;

// ── Text (engine-text.v1) ───────────────────────────────────────────────────────────────────────
//
// Bitmap glyph billboards: a label is a row of textured glyph quads from a pre-baked BMFont atlas, in
// one of two anchor frames (road / camera) + an optional fall modifier. The font table + labels arrive
// from the JS object (decode.rs) or from the track file (layers/text/wire.rs); layout (string → local
// quads) runs once at construction in
// TextLayer::new (layers/text.rs).

/// One glyph's atlas record — the BMFont `chars[]` entry transformed JS-side into the thin engine shape
/// (UV rect already divided by scaleW/scaleH; v0 = atlas TOP, unflipped). `pub` fields: the `tests/`
/// idiom + read by `layout`. A missing required key throws at decode; T2 is the domain check.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphRecord {
    /// codepoint (the BMFont `id`).
    pub id: u32,
    /// atlas UV rect, 0..1 — `u0,v0` = top-left, `u1,v1` = bottom-right (v0 = atlas top, unflipped).
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    /// placement offset from the pen, in atlas px (may be negative).
    pub xoffset: f32,
    pub yoffset: f32,
    /// glyph quad size, atlas px.
    pub width: f32,
    pub height: f32,
    /// pen step after this glyph, atlas px.
    pub xadvance: f32,
}

/// The font: atlas dims + line box + the glyph table (engine-text.v1 §4). `glyphs` is sorted by `id` at
/// validation so layout / T6 can binary-search it (deterministic — no HashMap iteration, §11).
#[derive(Clone, Debug, PartialEq)]
pub struct FontConfig {
    pub scale_w: f32,
    pub scale_h: f32,
    pub line_height: f32,
    pub base: f32,
    pub glyphs: Vec<GlyphRecord>,
}

/// One label — the road-anchored glyph billboard (engine-text.v1 §4, 1.1.0 road-only). `decode.rs` reads
/// its camelCase fields directly — the `anchor` union collapsed (the camera anchor + `fall` were removed
/// 2026-07-05). A missing REQUIRED field throws; a stray extra key is ignored, except `animate` and
/// `shape`, which are refused (lib-retire-animation). The roadside-object billboard
/// (track `N(s)`, world-up, no facing flip). Every property is a constant.
#[derive(Clone, Debug, PartialEq)]
pub struct RoadLabel {
    pub s: f32,
    pub lateral: f32,
    pub elevation_m: f32,
    pub height_m: f32,
    pub color: [f32; 3],
    pub text: String,
}

/// One PLACED label's static row (lib-world-objects, Decision 2): the sign's text and its colour.
/// Everything positional — `x, y, z, yaw, height, alpha` — arrives PER FRAME in the value block
/// (6 `f32` per record, Decision 7), and the glyph line runs along the card's OWN right vector
/// (from the record's yaw), not N(s). No `s`, no lateral, no animation: the scene owns the values.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedLabel {
    /// the sign's text — every codepoint must have a glyph in the font (the T6 twin).
    pub text: String,
    /// the label's `u_color` tint — the T4 colour rule's twin (finite, [0,1]³).
    pub color: [f32; 3],
}

/// The `text` construction-config member (engine-text.v1 §4): the font table + the label list. Validated
/// (T1–T6) + glyphs sorted at construction (`validate_text`), laid out + stored inert (`TextLayer::new`).
/// `lib-world-objects` adds the placed path beside it (Decision 2); `resume-on-moveby` deletes the
/// road-frame part later.
#[derive(Clone, Debug, PartialEq)]
pub struct TextConfig {
    pub font: FontConfig,
    pub labels: Vec<RoadLabel>,
    /// The placed path's label rows, in track order (Decision 2) — the order the value block's
    /// records follow (Decision 7).
    pub placed: Vec<PlacedLabel>,
}

/// Why a `text` config was rejected (T1–T6, engine-text.v1 §5). A pure Rust error (not `JsError`) so
/// `validate_text` is a `cargo test` seam to the EXACT rule; `from_parts` maps it to a short STABLE JS
/// code (no `.wasm` prose — apps/studio translates it, like FieldError / SceneryError).
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum TextError {
    FontDims,    // T1: scaleW/scaleH/lineHeight non-finite or ≤ 0, base non-finite or < 0
    Glyph, // T2: a glyph rect — u/v outside [0,1], u0 ≥ u1 / v0 ≥ v1, a negative size, or a non-finite metric
    DuplicateId, // T3: a duplicate glyph id
    Label, // T4: heightM non-finite or < 0, or color outside [0,1] (heightM == 0 is legal: "hidden")
    RoadS, // T5: a label s out of [0, track_length] / non-finite, or a lateral / elevation non-finite
    Codepoint, // T6: a label's text has a codepoint with no glyph in the font
}

impl TextError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            TextError::FontDims => "TEXT_FONT",
            TextError::Glyph => "TEXT_GLYPH",
            TextError::DuplicateId => "TEXT_GLYPH_DUP",
            TextError::Label => "TEXT_LABEL",
            TextError::RoadS => "TEXT_ROAD_S",
            TextError::Codepoint => "TEXT_CODEPOINT",
        }
    }
}

/// Every codepoint in `text` has a glyph in the (id-sorted) font (T6). Binary-search — deterministic,
/// no HashMap iteration (§11). `glyphs` MUST already be sorted by id (validate_text sorts before this).
fn all_codepoints_present(text: &str, glyphs: &[GlyphRecord]) -> bool {
    text.chars()
        .all(|ch| glyphs.binary_search_by(|g| g.id.cmp(&(ch as u32))).is_ok())
}

/// Validate the `text` config (T1–T6, table order — the FIRST failure returns, atomic, contract §5) and
/// SORT its glyphs by `id` (so layout / T6 binary-search, deterministic). A PURE fn of `(text,
/// track_length)` — the `cargo test` seam for the error model (§1: validation behind a pure fn). `pub`:
/// the `tests/` idiom, not a JS export.
pub fn validate_text(mut text: TextConfig, track_length: f32) -> Result<TextConfig, TextError> {
    let f = &text.font;
    // T1 — font dims: scaleW/scaleH/lineHeight finite and > 0, base finite and ≥ 0. ±∞ is caught here,
    // not just NaN: an infinite lineHeight would lay every quad out at a zero or infinite metre-per-px.
    if !f.scale_w.is_finite()
        || !f.scale_h.is_finite()
        || !f.line_height.is_finite()
        || !f.base.is_finite()
        || f.scale_w <= 0.0
        || f.scale_h <= 0.0
        || f.line_height <= 0.0
        || f.base < 0.0
    {
        return Err(TextError::FontDims);
    }
    // T2 — each glyph rect: UVs in [0,1], a non-empty rect (u0 < u1, v0 < v1), and every metric
    // (size, offset, advance) finite with the sizes non-negative. A NaN offset or advance lays out
    // NaN corners that reach the buffer (reproduced: every float of the emit); ±∞ sizes the same way.
    for g in &f.glyphs {
        let bad_uv = [g.u0, g.v0, g.u1, g.v1]
            .iter()
            .any(|&c| c.is_nan() || !(0.0..=1.0).contains(&c));
        let bad_metric = [g.xoffset, g.yoffset, g.width, g.height, g.xadvance]
            .iter()
            .any(|&m| !m.is_finite());
        if bad_uv
            || bad_metric
            || g.u0 >= g.u1
            || g.v0 >= g.v1
            || g.width < 0.0
            || g.height < 0.0
        {
            return Err(TextError::Glyph);
        }
    }
    // T3 — duplicate id (an earlier glyph with the same codepoint). O(n²) over the handful of glyphs.
    for (i, g) in f.glyphs.iter().enumerate() {
        if f.glyphs[..i].iter().any(|o| o.id == g.id) {
            return Err(TextError::DuplicateId);
        }
    }
    // Sort glyphs by id — layout + T6 binary-search this (deterministic; id is u32, a total order).
    text.font.glyphs.sort_by(|a, b| a.id.cmp(&b.id));

    // T4–T6 per label, table order (road-only, 1.1.0). The first failure returns (atomic, §5).
    for label in &text.labels {
        // T4 — heightM finite and ≥ 0 (0 is legal: "hidden", the O5 scale precedent), color in [0,1].
        // `TextLayer::new` (layers/text.rs) bakes the glyph quads at a fixed canonical unit and the emit
        // multiplies by the height, so 0 is just an ordinary multiplier: no division, no NaN trap.
        if !label.height_m.is_finite() || label.height_m < 0.0 || color_bad(&label.color) {
            return Err(TextError::Label);
        }
        // T5 — s in [0, track_length], lateral / elevation finite (±∞ as well as NaN: the base is
        // `C(s) + N(s)·lateral`, so an infinite one reaches the emit as infinite corners).
        if !label.s.is_finite()
            || label.s < 0.0
            || label.s > track_length
            || !label.lateral.is_finite()
            || !label.elevation_m.is_finite()
        {
            return Err(TextError::RoadS);
        }
        // T6 — every codepoint has a glyph.
        if !all_codepoints_present(&label.text, &text.font.glyphs) {
            return Err(TextError::Codepoint);
        }
    }
    // lib-world-objects — each PLACED label (Decision 2): its colour in [0,1]³ (the T4 colour
    // rule's twin) and its text fully covered by the font (the T6 twin). No `s` rules: a placed
    // label has no `s`, and its position arrives per frame in the value block.
    for placed in &text.placed {
        if color_bad(&placed.color) {
            return Err(TextError::Label);
        }
        if !all_codepoints_present(&placed.text, &text.font.glyphs) {
            return Err(TextError::Codepoint);
        }
    }
    // Sort by s — the scenery precedent (`validate_scenery`, in layers/scenery/schema.rs): the per-frame
    // cull is then a
    // binary-search slice instead of a linear scan over every declared label. total_cmp is a total order
    // on f32 (NaN already rejected by T5), so the sort is deterministic. The PLACED labels keep track
    // order: they have no `s`, and their block records follow this order (Decision 7).
    text.labels.sort_by(|a, b| a.s.total_cmp(&b.s));
    Ok(text)
}
