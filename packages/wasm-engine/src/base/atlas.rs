//! The atlas grid sheet — one uniform cols × rows grid, shared by the scenery sprites and
//! the field's own atlas (`fields_atlas`, E5/E6), plus the ½-texel-inset cell-UV helper
//! both read through (`grid_cell_uv`).

/// The most cells a grid can hold. A sprite names its cell by a `u16` index (`Sprite::sprite`,
/// `SceneryObject::sprite`), so a cell at or past this one can never be drawn — a grid with more is an
/// authoring error, and its direct-address table (`SceneryLayer::sprite_index`, one u32 per cell) would
/// be mostly dead. Also the O1/E6 bound that keeps that table's allocation small.
pub const MAX_ATLAS_CELLS: u32 = u16::MAX as u32 + 1;

/// The atlas grid sheet (`atlasId 0`): a uniform `cols × rows` grid; a sprite is its cell index, its UV
/// rect computed with a ½-texel inset. `px_*` give the texel size that inset needs (§4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtlasGrid {
    pub cols: u32,
    pub rows: u32,
    pub px_width: u32,
    pub px_height: u32,
}

impl AtlasGrid {
    /// O1 / E6: a dimension below 1, a pixel size that is not a whole number of cells, or a grid with
    /// more cells than a sprite id can name (`MAX_ATLAS_CELLS`). One home for the rule, read by both
    /// validators (`validate_scenery` O1, `validate_field_atlas_cells` E6) so they cannot drift.
    /// `checked_mul`: an unbounded `cols · rows` would panic in a debug build and wrap in a release one.
    pub(crate) fn dims_bad(&self) -> bool {
        self.cols < 1
            || self.rows < 1
            || self.px_width < 1
            || self.px_height < 1
            || !self.px_width.is_multiple_of(self.cols)
            || !self.px_height.is_multiple_of(self.rows)
            || self
                .cols
                .checked_mul(self.rows)
                .is_none_or(|cells| cells > MAX_ATLAS_CELLS)
    }

    /// The grid's cell count, `cols · rows`. Validated grids hold at most `MAX_ATLAS_CELLS`, so the
    /// product always fits `u32` — call `dims_bad` first.
    pub(crate) fn cell_count(&self) -> u32 {
        self.cols * self.rows
    }
}

/// The ½-texel-inset UV rect of a sprite's cell — or of its `cell_span` BLOCK of cells (v1.2,
/// scenery-atlas-cells) — as `[u0, v0, u1, v1]` (top-left, bottom-right; `v = 0` is the atlas TOP row,
/// unflipped upload — engine-scenery-objects.v1 §4). The rect is the block's OUTER rectangle; each of the
/// four OUTER edges insets HALF a texel so `NEAREST` never samples a neighbour block's edge texel (the
/// grid-atlas bleed `NEAREST` does NOT dodge on its own). The INTERIOR cell joins a multi-cell block spans
/// are NOT inset — the formula computes only the outer `[u0, u1] × [v0, v1]`, so interior boundaries never
/// appear and the block reads as one continuous image (insetting each join would seam-stripe it). With
/// `cell_span = [1, 1]` the `(col + span)` collapses to `(col + 1)` — the single-cell rect BYTE-for-byte
/// (guarantee 11). A PURE fn of `(sprite, cell_span, atlas)`. Preconditions (all from `validate_scenery`):
/// O1 ⇒ `px % count == 0` (cell a whole number of texels), O2 ⇒ `sprite < cols*rows`, O7 ⇒ the block fits
/// the grid (`col0 + span_cols ≤ cols`, `row0 + span_rows ≤ rows`, each span ≥ 1) — so `(col + span)·cellPx
/// ≤ cols·cellPx = px_width`, no `u32` overflow.
pub fn grid_cell_uv(sprite: u16, cell_span: [u32; 2], atlas: &AtlasGrid) -> [f32; 4] {
    let col = u32::from(sprite) % atlas.cols;
    let row = u32::from(sprite) / atlas.cols;
    let cell_px_x = atlas.px_width / atlas.cols; // whole texels per cell (O1 ⇒ integral)
    let cell_px_y = atlas.px_height / atlas.rows;
    let pw = atlas.px_width as f32;
    let ph = atlas.px_height as f32;
    let [span_cols, span_rows] = cell_span; // v1.2 — the block extent; [1, 1] ⇒ a single cell
    [
        ((col * cell_px_x) as f32 + 0.5) / pw, // u0 — block LEFT edge, inset right ½ texel
        ((row * cell_px_y) as f32 + 0.5) / ph, // v0 — block TOP edge, inset down ½ texel
        (((col + span_cols) * cell_px_x) as f32 - 0.5) / pw, // u1 — block RIGHT edge, inset left ½ texel
        (((row + span_rows) * cell_px_y) as f32 - 0.5) / ph, // v1 — block BOTTOM edge, inset up ½ texel
    ]
}
