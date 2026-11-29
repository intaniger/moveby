//! TEXT wire — the TEXT (tag 5) section codecs: the px-derive font + the labels. TEXT: the
//! glyph UV rect is PX-DERIVE, not quantized like everything else — atlas-px `x,y` ride as
//! `u8`, and `u0,v0,u1,v1` are recomputed at decode via `{x,y,x+width,y+height}/scale`. This
//! is BYTE-EXACT (not merely bounded), because a POT (power-of-two) `scaleW`/`scaleH`
//! divides/multiplies an f32 with NO mantissa rounding — `encode` proves this per font
//! (`is_pot_scale`) and per glyph (an integer, in-range `x,y`, and that the stored
//! `u1`/`v1` is EXACTLY what the derive formula reconstructs), refusing fail-loud (`W7`,
//! `GlyphMetric`) when a font doesn't fit the scheme. Everything else on a label is the
//! same metre grain as scenery, reusing its leaf codecs (`write_prop_anim`/`write_program`)
//! behind a `TextPropKind`-iterating wrapper.

use crate::anim::schema::{ShapeParam, TextAnimation, TextPropKind, TextShape};
use crate::anim::wire::{
    driver_bit, driver_from, read_binding, read_prop_anim, shape_var_byte, write_program,
    write_prop_anim,
};
use crate::base::varint::{write_svarint, write_uvarint};
use crate::base::wire::{
    qm, write_f32, write_str, Grain, Reader, WireError, SECTION_VERSION_V2,
};
use crate::layers::text::schema::{FontConfig, GlyphRecord, PlacedLabel, RoadLabel, TextConfig};

/// A font's `scaleW`/`scaleH` is POT (power of two) iff px-derive's round-trip is provably byte-exact —
/// dividing/multiplying by a power-of-two f32 is EXACT (no mantissa rounding), so `x/scale` then
/// `(x/scale)*scale` reconstructs `x` bit-for-bit. A non-POT scale has no such guarantee.
fn is_pot_scale(n: f32) -> bool {
    n > 0.0 && n.fract() == 0.0 && (n as u32).is_power_of_two()
}

/// Encode one glyph under px-derive (OQ2): store atlas-px `x,y` as `u8` (derived from `u0,v0` — the
/// caller already proved `scaleW`/`scaleH` POT), the 5 remaining metrics as bare `sv` (no scale — they
/// are already whole atlas-px integers, so a scale factor would only cost a byte for no gain). Fails
/// loud (`W7`) rather than silently truncating/wrapping when a glyph does not fit this scheme:
/// non-integer / out-of-u8-range `x,y`, a non-integer metric, or — the byte-identity proof — a stored
/// `u1`/`v1` that the derive formula `(x+width)/scaleW` would NOT reconstruct exactly (a glyph whose
/// UV rect wasn't itself built by that formula would otherwise silently drift under px-derive).
fn write_glyph(
    buf: &mut Vec<u8>,
    g: &GlyphRecord,
    scale_w: f32,
    scale_h: f32,
    index: usize,
) -> Result<(), WireError> {
    let metrics = [g.xoffset, g.yoffset, g.width, g.height, g.xadvance];
    if metrics.iter().any(|m| !m.is_finite() || m.fract() != 0.0) {
        return Err(WireError::GlyphMetric(index));
    }
    let x_f = g.u0 * scale_w;
    let y_f = g.v0 * scale_h;
    let bad_atlas_px = |v: f32| !v.is_finite() || v.fract() != 0.0 || !(0.0..=255.0).contains(&v);
    if bad_atlas_px(x_f) || bad_atlas_px(y_f) {
        return Err(WireError::GlyphMetric(index));
    }
    if g.u1 != (x_f + g.width) / scale_w || g.v1 != (y_f + g.height) / scale_h {
        return Err(WireError::GlyphMetric(index));
    }
    write_uvarint(buf, g.id);
    buf.push(x_f as u8);
    buf.push(y_f as u8);
    for &m in &metrics {
        write_svarint(buf, m.round() as i32);
    }
    Ok(())
}

/// Encode the font: `scaleW`/`scaleH` ride as raw `f32` (px-derive needs the EXACT divisor, so these
/// are never quantized), `lineHeight`/`base` as bare `sv` (the SAME atlas-px-integer category as a
/// glyph's `width`/`height` — not the `qd` degree-grain a first sketch of this RFC used, which would
/// have been both semantically wrong and 1 byte more expensive for no gain), then the glyph table.
fn write_font(buf: &mut Vec<u8>, font: &FontConfig) -> Result<(), WireError> {
    if !is_pot_scale(font.scale_w) || !is_pot_scale(font.scale_h) {
        return Err(WireError::GlyphMetric(usize::MAX));
    }
    write_f32(buf, font.scale_w);
    write_f32(buf, font.scale_h);
    if !font.line_height.is_finite()
        || font.line_height.fract() != 0.0
        || !font.base.is_finite()
        || font.base.fract() != 0.0
    {
        return Err(WireError::GlyphMetric(usize::MAX));
    }
    write_svarint(buf, font.line_height.round() as i32);
    write_svarint(buf, font.base.round() as i32);
    write_uvarint(buf, font.glyphs.len() as u32);
    for (i, g) in font.glyphs.iter().enumerate() {
        write_glyph(buf, g, font.scale_w, font.scale_h, i)?;
    }
    Ok(())
}

/// The per-label animation bundle wrapper — the `write_animate` twin, iterating `TextPropKind::ALL`
/// (4 bits, not 7) but calling the SAME `write_prop_anim` leaf.
fn write_text_animate(buf: &mut Vec<u8>, animate: &TextAnimation) {
    let mut mask = 0u8;
    for (bit, &kind) in TextPropKind::ALL.iter().enumerate() {
        if animate.get(kind).is_some() {
            mask |= 1 << bit;
        }
    }
    buf.push(mask);
    for &kind in TextPropKind::ALL.iter() {
        if let Some(anim) = animate.get(kind) {
            write_prop_anim(buf, anim, Grain::Metre);
        }
    }
}

/// The shape-channel wrapper — the `write_shape` twin (identical flag layout, `TextShape` and
/// `SceneryShape` share the same 4 slots: `t`/`s`/`lateral`/`elevationM`), calling the SAME
/// `write_program`/`driver_bit`/`shape_var_byte` leaves. A parallel fn, not a shared one — see
/// `feedback_twin_boundary_dry_vs_relocate`; unifying the two shape structs behind a trait is a
/// deliberate non-goal here (the RFC scopes this as "wrappers", not a scenery-codec refactor).
fn write_text_shape(buf: &mut Vec<u8>, shape: &TextShape) {
    let flags = u8::from(shape.t.is_some())
        | (u8::from(shape.s.is_some()) << 1)
        | (u8::from(shape.lateral.is_some()) << 2)
        | (u8::from(shape.elevation_m.is_some()) << 3);
    buf.push(flags);
    if let Some(param) = &shape.t {
        buf.push(driver_bit(param.driver) | (u8::from(param.looped) << 1));
        write_f32(buf, param.range[0]);
        write_f32(buf, param.range[1]);
        qm(buf, param.over);
        qm(buf, param.at);
    }
    for binding in [&shape.s, &shape.lateral, &shape.elevation_m]
        .into_iter()
        .flatten()
    {
        buf.push(shape_var_byte(binding.x));
        write_program(buf, &binding.program);
    }
}

/// Encode one road label: the `write_object` idiom (a presence-byte header + Δ-`s` from the previous
/// SORTED label — OQ3), minus the conditionally-elided scenery-only fields (a label's 4 positional/size
/// props have no "default" to elide, so they are always written).
fn write_road_label(buf: &mut Vec<u8>, label: &RoadLabel, prev_s: f32) {
    let header = u8::from(label.animate.is_some()) | (u8::from(label.shape.is_some()) << 1);
    buf.push(header);
    qm(buf, label.s - prev_s);
    qm(buf, label.lateral);
    qm(buf, label.elevation_m);
    qm(buf, label.height_m);
    for &c in &label.color {
        buf.push((c.clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    write_str(buf, &label.text);
    if let Some(animate) = &label.animate {
        write_text_animate(buf, animate);
    }
    if let Some(shape) = &label.shape {
        write_text_shape(buf, shape);
    }
}

/// The section layout version a text config needs (lib-world-objects Phase 3): version 2 when
/// placed labels are present, version 1 otherwise — a committed version-1 track re-encodes
/// byte-identical. The reader accepts both for this tag.
pub(crate) fn section_version(text: &TextConfig) -> u8 {
    if text.placed.is_empty() {
        crate::base::wire::SECTION_VERSION_V1
    } else {
        SECTION_VERSION_V2
    }
}

/// The placed part (lib-world-objects, Decision 2): the placed labels in track order (the block's
/// record order, Decision 7) — text, then the colour (the `write_road_label` colour bytes' twin).
/// Written ONLY by a version-2 section (`section_version`).
pub(crate) fn write_text_placed(buf: &mut Vec<u8>, text: &TextConfig) {
    write_uvarint(buf, text.placed.len() as u32);
    for placed in &text.placed {
        for &c in &placed.color {
            buf.push((c.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
        write_str(buf, &placed.text);
    }
}

/// Encode the `text` section: the font, then the labels SORTED by `s` (the encoder canonicalizes order,
/// `write_scenery`'s `encode_sorts_objects` precedent — author order is free).
pub(crate) fn write_text(buf: &mut Vec<u8>, text: &TextConfig) -> Result<(), WireError> {
    write_font(buf, &text.font)?;
    write_uvarint(buf, text.labels.len() as u32);
    let mut order: Vec<&RoadLabel> = text.labels.iter().collect();
    order.sort_by(|a, b| a.s.total_cmp(&b.s));
    let mut prev_s = 0.0;
    for label in order {
        write_road_label(buf, label, prev_s);
        prev_s = label.s;
    }
    Ok(())
}

// ── Text — decode ───────────────────────────────────────────────────────────────────────────────────

/// Decode one glyph: `id` + atlas-px `x,y` (`u8`) derive the UV rect via the SAME formula `write_glyph`
/// proved exact (`{x,y,x+width,y+height}/scale`); the 5 remaining metrics are bare `sv`.
fn read_glyph(reader: &mut Reader, scale_w: f32, scale_h: f32) -> Result<GlyphRecord, WireError> {
    let id = reader.uvarint()?;
    let x = f32::from(reader.u8()?);
    let y = f32::from(reader.u8()?);
    let xoffset = reader.svarint()? as f32;
    let yoffset = reader.svarint()? as f32;
    let width = reader.svarint()? as f32;
    let height = reader.svarint()? as f32;
    let xadvance = reader.svarint()? as f32;
    Ok(GlyphRecord {
        id,
        u0: x / scale_w,
        v0: y / scale_h,
        u1: (x + width) / scale_w,
        v1: (y + height) / scale_h,
        xoffset,
        yoffset,
        width,
        height,
        xadvance,
    })
}

fn read_font(reader: &mut Reader) -> Result<FontConfig, WireError> {
    let scale_w = reader.f32()?;
    let scale_h = reader.f32()?;
    let line_height = reader.svarint()? as f32;
    let base = reader.svarint()? as f32;
    let count = reader.uvarint()? as usize;
    let mut glyphs = Vec::new();
    for _ in 0..count {
        glyphs.push(read_glyph(reader, scale_w, scale_h)?);
    }
    Ok(FontConfig {
        scale_w,
        scale_h,
        line_height,
        base,
        glyphs,
    })
}

/// The `read_animate` twin — iterates `TextPropKind::ALL` (4 bits), calling the SAME `read_prop_anim` leaf.
fn read_text_animate(reader: &mut Reader) -> Result<TextAnimation, WireError> {
    let mask = reader.u8()?;
    let mut animate = TextAnimation::default();
    for (bit, &kind) in TextPropKind::ALL.iter().enumerate() {
        if mask & (1 << bit) != 0 {
            *animate.get_mut(kind) = Some(read_prop_anim(reader, Grain::Metre)?);
        }
    }
    Ok(animate)
}

/// The `read_shape` twin (identical flag layout to `SceneryShape` — see `write_text_shape`); reuses
/// `read_binding`/`driver_from` verbatim.
fn read_text_shape(reader: &mut Reader) -> Result<TextShape, WireError> {
    let flags = reader.u8()?;
    let mut shape = TextShape::default();
    if flags & 0b1 != 0 {
        let param_flags = reader.u8()?;
        let range = [reader.f32()?, reader.f32()?];
        let over = reader.qm()?;
        let at = reader.qm()?;
        shape.t = Some(ShapeParam {
            range,
            driver: driver_from(param_flags),
            at,
            over,
            looped: param_flags & 0b10 != 0,
        });
    }
    if flags & 0b10 != 0 {
        shape.s = Some(read_binding(reader)?);
    }
    if flags & 0b100 != 0 {
        shape.lateral = Some(read_binding(reader)?);
    }
    if flags & 0b1000 != 0 {
        shape.elevation_m = Some(read_binding(reader)?);
    }
    Ok(shape)
}

fn read_road_label(reader: &mut Reader, prev_s: f32) -> Result<RoadLabel, WireError> {
    let header = reader.u8()?;
    let s = prev_s + reader.qm()?;
    let lateral = reader.qm()?;
    let elevation_m = reader.qm()?;
    let height_m = reader.qm()?;
    let color = [
        f32::from(reader.u8()?) / 255.0,
        f32::from(reader.u8()?) / 255.0,
        f32::from(reader.u8()?) / 255.0,
    ];
    let text = reader.string()?;
    let animate = if header & 0b1 != 0 {
        Some(read_text_animate(reader)?)
    } else {
        None
    };
    let shape = if header & 0b10 != 0 {
        Some(read_text_shape(reader)?)
    } else {
        None
    };
    Ok(RoadLabel {
        s,
        lateral,
        elevation_m,
        height_m,
        color,
        text,
        animate,
        shape,
    })
}

pub(crate) fn read_text(reader: &mut Reader, version: u8) -> Result<TextConfig, WireError> {
    let font = read_font(reader)?;
    let label_count = reader.uvarint()? as usize;
    let mut labels = Vec::new();
    let mut prev_s = 0.0;
    for _ in 0..label_count {
        let label = read_road_label(reader, prev_s)?;
        prev_s = label.s;
        labels.push(label);
    }
    // lib-world-objects: the placed labels ride a version-2 section (text + colour, in track
    // order); a version-1 section has none.
    let placed = if version >= 2 {
        let placed_count = reader.uvarint()? as usize;
        let mut placed = Vec::new();
        for _ in 0..placed_count {
            let color = [
                f32::from(reader.u8()?) / 255.0,
                f32::from(reader.u8()?) / 255.0,
                f32::from(reader.u8()?) / 255.0,
            ];
            let text = reader.string()?;
            placed.push(PlacedLabel { color, text });
        }
        placed
    } else {
        Vec::new()
    };
    Ok(TextConfig { font, labels, placed })
}

