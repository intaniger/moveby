//! TEXT layout — the one-time string → glyph-quad layout (`TextLayer::new`) and the quad
//! record it produces (engine-text.v1 §1).

use crate::layers::text::schema::GlyphRecord;

/// One laid-out glyph quad (engine-text.v1 §1), in the label's LOCAL billboard frame: `dx_*` are offsets
/// along the horizontal axis `R`, `dy_*` along the vertical axis `U` (world-up) — both METRES, already
/// scaled by `mpp`. The emit places a corner at `base + R·dx + U·dy` and projects it. `dy_t > dy_b`
/// (the top edge sits higher above the baseline). UV is the glyph's atlas rect (v0 = atlas top, unflipped).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphQuad {
    pub dx_l: f32,
    pub dx_r: f32,
    pub dy_b: f32,
    pub dy_t: f32,
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

/// Lay out one label's string into local glyph quads (engine-text.v1 §1) — run ONCE at construction
/// (`TextLayer::new`), deterministically (§13). Walk the string with a pen cursor in atlas px (pure `xadvance`
/// accumulation — no kerning table in this face), place each glyph's quad from its `GlyphRecord`, scale
/// px → metre by `mpp` (the caller's per-label `height_m/lineHeight`, or `1/lineHeight` for a camera label).
///
/// Vertical: a glyph spans `[yoffset, yoffset+height]` px measured DOWN from the line top; `(base − y_px)`
/// is px ABOVE the baseline, so `(base − y_px)·mpp` is the up-axis metre offset (top edge higher).
/// `xoffset`/`yoffset` are placement deltas (may be negative). A blank glyph advances the pen but emits NO
/// quad (engine-text.v1 §1) — skipped when it is **whitespace** (`char::is_whitespace`; e.g. space — a
/// principled rule, no hardcoded codepoint) OR has a degenerate cell (`width`/`height` 0). Skipping
/// whitespace matters under mipmapping: a space's tiny packed atlas cell would otherwise bleed neighbour
/// glyph coverage at coarse mip levels — a faint `u_color` smudge at mid distance (RTR §6.2.5). `glyphs`
/// MUST be id-sorted (validate_text sorts); a codepoint with no glyph is unreachable post-T6 — defensively
/// skipped (no quad, no advance). `pub`: the `tests/` seam.
pub fn layout(text: &str, glyphs: &[GlyphRecord], base: f32, mpp: f32) -> Vec<GlyphQuad> {
    let mut quads = Vec::new();
    let mut pen = 0.0_f32; // pen.x in atlas px, accumulated by xadvance
    for ch in text.chars() {
        let Ok(idx) = glyphs.binary_search_by(|g| g.id.cmp(&(ch as u32))) else {
            continue; // post-T6 unreachable; defensive — no quad, no advance
        };
        let g = &glyphs[idx];
        if g.width > 0.0 && g.height > 0.0 && !ch.is_whitespace() {
            let dx_l = (pen + g.xoffset) * mpp;
            let dx_r = (pen + g.xoffset + g.width) * mpp;
            let dy_t = (base - g.yoffset) * mpp; // fewer px down ⇒ higher above the baseline
            let dy_b = (base - (g.yoffset + g.height)) * mpp;
            quads.push(GlyphQuad {
                dx_l,
                dx_r,
                dy_b,
                dy_t,
                u0: g.u0,
                v0: g.v0,
                u1: g.u1,
                v1: g.v1,
            });
        }
        pen += g.xadvance;
    }
    quads
}
