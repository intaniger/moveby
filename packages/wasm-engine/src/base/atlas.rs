//! The atlas grid sheet — one uniform cols × rows grid, shared by the scenery sprites and
//! the field's own atlas (`fields_atlas`, E5/E6). The cell-UV helper joins in Phase 3.

/// The atlas grid sheet (`atlasId 0`): a uniform `cols × rows` grid; a sprite is its cell index, its UV
/// rect computed with a ½-texel inset. `px_*` give the texel size that inset needs (§4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtlasGrid {
    pub cols: u32,
    pub rows: u32,
    pub px_width: u32,
    pub px_height: u32,
}

