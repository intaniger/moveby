//! SCENERY schema — the billboard contract (engine-scenery-objects.v1 §4/§5): `Sprite`,
//! `SceneryObject`, `SceneryConfig`, the O-rules and their error type, behind the pure
//! `validate_scenery` seam. The numbers O8–O10 are retired (lib-retire-animation).

use crate::base::atlas::AtlasGrid;

/// One sprite USED by the scene: a grid INDEX into the atlas + the world size the grid cannot give
/// (engine-scenery-objects.v1 §4). `pub` fields: the `tests/` idiom + read by the emit. A missing
/// required key throws at decode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// grid index, `0 ≤ sprite < cols*rows` — identity AND (via the grid) the UV rect.
    pub sprite: u16,
    /// `[width_m, height_m]` — author-set semantic size (a tree ≠ a cone ≠ a gantry).
    pub world_size: [f32; 2],
    /// v1.2 (scenery-atlas-cells) — the `[span_cols, span_rows]` BLOCK of cells this sprite spans from its
    /// `sprite` (top-left) cell; default `[1, 1]` = a single cell (byte-identical to v1.1). UV = the block's
    /// OUTER rect, ½-texel inset on the outer edges only (`grid_cell_uv`). O7: the block must fit the grid.
    pub cell_span: [u32; 2],
}

/// One billboard, placed individually by JS (engine-scenery-objects.v1 §4). The SAME record for every
/// object — overhead is just `lateral 0` + `elevationM = clearance` + a wide sprite (§1b; no enum).
/// Every property is a constant: the engine has no animation (lib-retire-animation).
#[derive(Clone, Debug, PartialEq)]
pub struct SceneryObject {
    /// arc-length along the road (m), `0 ≤ s ≤ track_length`.
    pub s: f32,
    /// SIGNED metres from the centreline (− left, + right; 0 = over the road).
    pub lateral: f32,
    /// grid index into the atlas — joins to a `Sprite` (the declared-index check, O3).
    pub sprite: u16,
    /// lift above the shoulder ground (m); default 0 = on the graded surface; signed.
    pub elevation_m: f32,
    /// multiplier on the sprite's `worldSize`; default 1.0.
    pub scale: f32,
    /// yaw about world-up (degrees); default 0 = down-road facing (today). Positive = clockwise from
    /// above (`right → tangent`). Validated finite (O6); any finite degree is legal (heading wraps).
    pub rotation_deg: f32,
    /// v1.4 — pitch about the card's right axis (degrees); default 0 = upright. Validated finite (O6).
    pub pitch_deg: f32,
    /// v1.4 — roll about the card's facing normal (degrees); default 0 = upright. Validated finite (O6).
    pub roll_deg: f32,
    /// v1.x (scenery-rotation-origin) — the PIVOT the 3-axis rotation turns about, in the card's own plane,
    /// CSS `transform-origin` convention: `originX ∈ [0,1]` (0 left edge, 0.5 center, 1 right), `originY ∈
    /// [0,1]` (0 foot, 1 top). Default `[0.5, 0]` = bottom-center = the v1.4 foot pivot ⇒ byte-identical (the
    /// origin cancels at zero rotation — it perturbs only a ROTATED card). Bounded to the card (O11) so the
    /// off-foot translation stays ≤ card-size (the accepted cull residual).
    pub rotation_origin: [f32; 2],
}

/// One LOOK a placed object binds to (lib-world-objects, Decision 1): the atlas cell and block
/// span an asset gives its objects, WITHOUT a size — a placed object's size is per-frame values
/// (`width`, `height` in the value block), so unlike `Sprite` there is no `world_size` here.
/// `pub` fields: the `tests/` idiom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneryAsset {
    /// grid index of the block's TOP-LEFT cell — identity AND (via the grid) the UV rect.
    pub cell: u16,
    /// `[span_cols, span_rows]` — the block this asset covers (the `Sprite::cell_span` twin;
    /// O12: the block must fit the grid).
    pub cell_span: [u32; 2],
}

impl SceneryAsset {
    /// Whether the asset's cell block fits the grid: each span is at least 1, and the block that
    /// starts at the asset's cell ends inside the grid. O12's rule, in its one home —
    /// `validate_scenery` reads it, and so does the query that names an asset for a scene
    /// (`EngineConfig::first_asset_outside_grid`). The sums are in u64 so a hostile huge span fails
    /// loud here rather than overflowing u32 (`span_*` is caller-supplied up to u32::MAX).
    /// A grid with no column or no row fits nothing: the query runs before O1 refuses such a track,
    /// so this must not divide by zero.
    pub fn block_fits_grid(&self, atlas: &AtlasGrid) -> bool {
        if atlas.cols == 0 || atlas.rows == 0 {
            return false;
        }
        let col0 = u32::from(self.cell) % atlas.cols;
        let row0 = u32::from(self.cell) / atlas.cols;
        let [span_cols, span_rows] = self.cell_span;
        span_cols >= 1
            && span_rows >= 1
            && u64::from(col0) + u64::from(span_cols) <= u64::from(atlas.cols)
            && u64::from(row0) + u64::from(span_rows) <= u64::from(atlas.rows)
    }

    /// The asset's cell block as `[x, y, width, height]`, in texels of the sheet the grid
    /// describes: the rectangle a page image fills when the library writes it into the sheet
    /// the GPU already holds (`Scene.setAssetImage`, asset-image.md). A pure fn of
    /// `(self, atlas)`, beside `block_fits_grid` — one home for where a block sits, as the UV
    /// has its one home in `grid_cell_uv` (`base/atlas.rs`). Preconditions are `grid_cell_uv`'s
    /// own (O1 and O12 ran): each cell is a whole number of texels and the block fits the grid,
    /// so `x + width ≤ px_width` and `y + height ≤ px_height` hold by construction.
    pub fn cell_rect(&self, atlas: &AtlasGrid) -> [u32; 4] {
        let col = u32::from(self.cell) % atlas.cols;
        let row = u32::from(self.cell) / atlas.cols;
        let cell_px_x = atlas.px_width / atlas.cols;
        let cell_px_y = atlas.px_height / atlas.rows;
        [
            col * cell_px_x,
            row * cell_px_y,
            self.cell_span[0] * cell_px_x,
            self.cell_span[1] * cell_px_y,
        ]
    }
}

/// One PLACED object's static row (lib-world-objects, Decision 1): which asset it binds to.
/// Everything else arrives PER FRAME in the value block — `x, y, z, yaw, pitch, roll, scale`, and
/// the pivot `origin_x, origin_y` (9 `f32` per record; scene-wasm-handoff, decision 75) — so there is
/// no `s`, no lateral, no animation: the scene owns the values, the engine only culls, sorts and draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedObject {
    /// index into `SceneryConfig::assets` — the join key (the `SceneryObject::sprite` → `Sprite`
    /// twin; O13: the asset must be declared).
    pub asset: u16,
}

/// The `scenery` construction-config member (engine-scenery-objects.v1 §4): the one grid atlas, the
/// per-used-index world sizes, and the flat JS-authored object list. Validated + s-sorted at construction
/// (`validate_scenery`). `lib-world-objects` adds the placed path beside it: `assets` (the looks) and
/// `placed` (the static rows) — Decision 1; `resume-on-moveby` deletes the road-frame part later.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneryConfig {
    pub atlas: AtlasGrid,
    pub sprites: Vec<Sprite>,
    pub objects: Vec<SceneryObject>,
    /// The placed path's asset table (Decision 1). Empty ⇒ no placed entry can be declared (O13).
    pub assets: Vec<SceneryAsset>,
    /// The placed entries in track order (Decision 1) — the order the value block's records follow
    /// (Decision 7: the engine's slices follow the track's order).
    pub placed: Vec<PlacedObject>,
}

/// Why a `scenery` config was rejected (O1–O13, engine-scenery-objects.v1 §5; O7 reuses O2's code). A pure
/// Rust error (not `JsError`) so
/// `validate_scenery` is a `cargo test` seam to the EXACT rule; `from_parts` maps it to a short STABLE
/// JS code (no `.wasm` prose — apps/studio translates it, like FieldError).
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum SceneryError {
    AtlasDims, // O1: cols/rows/px < 1, px not a whole number of cells, or more cells than a u16 sprite id can name
    Sprite,    // O2: a sprites[] entry — index out of grid / duplicate / non-positive or non-finite size
    ObjectSprite, // O3: an object's sprite not declared in sprites[] (the join key)
    ObjectS,   // O4: object.s out of [0, track_length] / non-finite; or lateral|elevationM non-finite
    Scale,     // O5: object.scale < 0 or non-finite (0 is legal: "hidden" — the emit skips its draw)
    RotationNotFinite, // O6: object.rotationDeg non-finite (NaN / ±∞)
    // (O7 = the v1.2 cellSpan block-fits-grid check; it REUSES the SCENERY_SPRITE code by extending
    // the O2 sprite-entry loop, so it is no enum variant of its own.)
    Origin, // O11 (scenery-rotation-origin): rotationOrigin non-finite, OR originX / originY outside [0, 1]
            // (the pivot must lie ON the card). Unlike O5/O6 this is NOT a convenience range — the bound is
            // load-bearing: an off-foot pivot translates the card off its foot-keyed cz sort/cull anchor, and
            // [0,1]×[0,1] keeps that translation ≤ card-size (the residual a yawed card already lives with).
    Asset,  // O12 (lib-world-objects): a SceneryAsset — its cell out of the grid, or its block not
            // fitting (the O2/O7 twins, on the asset's own table).
    Placed, // O13 (lib-world-objects): a PlacedObject — its asset not declared (the join key, the O3
            // twin). Its pivot is a value of each frame, bounded by `check_values` (decision 75).
}

impl SceneryError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            SceneryError::AtlasDims => "SCENERY_ATLAS",
            SceneryError::Sprite => "SCENERY_SPRITE",
            SceneryError::ObjectSprite => "SCENERY_OBJECT_SPRITE",
            SceneryError::ObjectS => "SCENERY_OBJECT_S",
            SceneryError::Scale => "SCENERY_SCALE",
            SceneryError::RotationNotFinite => "SCENERY_ROTATION",
            SceneryError::Origin => "SCENERY_ORIGIN",
            SceneryError::Asset => "SCENERY_ASSET",
            SceneryError::Placed => "SCENERY_PLACED",
        }
    }
}

/// Validate the `scenery` config (O1–O13 — the FIRST failure returns, atomic, contract §5) and SORT its
/// objects by `s` (so the per-frame window is a binary-search slice, like the road/field).
/// A PURE fn of `(scenery, track_length)` — the `cargo test` seam for the error model (§1: validation
/// behind a pure fn). `pub`: the `tests/` idiom, not a JS export.
pub fn validate_scenery(
    mut scenery: SceneryConfig,
    track_length: f32,
) -> Result<SceneryConfig, SceneryError> {
    let atlas = scenery.atlas;
    // O1 — atlas dims ≥ 1, px a whole number of cells (cells must be whole texels — the ½-texel inset,
    // ST2, needs cellPx = px / count to be integral), and no more cells than a sprite id can name.
    // `AtlasGrid::dims_bad` is the rule's one home (E6 reads it too).
    if atlas.dims_bad() {
        return Err(SceneryError::AtlasDims);
    }
    let cell_count = atlas.cell_count();
    // O2 — each sprite: index in the grid, no duplicate (an earlier entry with the same index), and a
    // positive finite world size.
    for (i, sp) in scenery.sprites.iter().enumerate() {
        let duplicate = scenery.sprites[..i].iter().any(|o| o.sprite == sp.sprite);
        let bad_size = sp.world_size.iter().any(|&d| !d.is_finite() || d <= 0.0);
        // O7 (v1.2, scenery-atlas-cells) — the cellSpan block must FIT the grid from the sprite's cell:
        // each span ≥ 1, and col0 + span_cols ≤ cols ∧ row0 + span_rows ≤ rows. O7 REUSES SCENERY_SPRITE
        // (it extends this O2 sprite-entry check — no enum variant of its own). The sums are in u64 so a
        // hostile huge span FAILS LOUD here rather than overflowing u32 (col0 < cols by O1's cols ≥ 1, but
        // span_* is caller-supplied up to u32::MAX). `[1, 1]` (the default) always fits ⇒ no new rejection.
        let [span_cols, span_rows] = sp.cell_span;
        let col0 = u32::from(sp.sprite) % atlas.cols;
        let row0 = u32::from(sp.sprite) / atlas.cols;
        let bad_span = span_cols < 1
            || span_rows < 1
            || u64::from(col0) + u64::from(span_cols) > u64::from(atlas.cols)
            || u64::from(row0) + u64::from(span_rows) > u64::from(atlas.rows);
        if u32::from(sp.sprite) >= cell_count || duplicate || bad_size || bad_span {
            return Err(SceneryError::Sprite);
        }
    }
    // O3–O6 — each object, table order.
    for obj in &scenery.objects {
        // O3 — its sprite is declared in sprites[] (the join key, so the emit can read its worldSize).
        if !scenery.sprites.iter().any(|sp| sp.sprite == obj.sprite) {
            return Err(SceneryError::ObjectSprite);
        }
        // O4 — s within [0, track_length], and no non-finite in s / lateral / elevation. ±∞ is caught
        // here, not just NaN: an infinite position reaches the emit as inf/NaN corners the culls do not
        // drop (NaN comparisons are false), the O6 rule's own reason.
        if !obj.s.is_finite()
            || obj.s < 0.0
            || obj.s > track_length
            || !obj.lateral.is_finite()
            || !obj.elevation_m.is_finite()
        {
            return Err(SceneryError::ObjectS);
        }
        // O5 — a non-negative finite scale. 0 is legal (settled 2026-08-05): an author who wants an
        // object hidden by default authors scale = 0 directly, instead of a workaround value like 0.01 that
        // still draws a (tiny) card. `SceneryLayer::emit` reads this same invariant to skip the draw
        // entirely on scale == 0 — no division by scale exists in the scenery path (world_size · scale is a
        // product, not a ratio), so a zero-area quad was already the harmless fallback; the explicit skip
        // just makes that intent visible instead of relying on a degenerate quad. +∞ would put the card's
        // corners at infinity (O6's garbage), so the check is `is_finite`, not `is_nan`.
        if !obj.scale.is_finite() || obj.scale < 0.0 {
            return Err(SceneryError::Scale);
        }
        // O6 — finite rotation angles (yaw / pitch / roll). Any finite degree is legal (wraps mod 360, no
        // range clamp); a non-finite value would make sincos NaN ⇒ garbage corners, so fail loud (§5).
        if !obj.rotation_deg.is_finite() || !obj.pitch_deg.is_finite() || !obj.roll_deg.is_finite()
        {
            return Err(SceneryError::RotationNotFinite);
        }
        // O11 (scenery-rotation-origin) — the pivot must lie ON the card: finite AND originX, originY ∈ [0,1].
        // The bound is load-bearing (not a convenience clamp like O5/O6): an off-foot pivot TRANSLATES the
        // rendered card off its foot-keyed cz sort/cull anchor, and [0,1]×[0,1] keeps that translation ≤
        // card-size — the residual a yawed card already lives with. Out of range ⇒ fail loud (§5), not clamp.
        let [origin_x, origin_y] = obj.rotation_origin;
        if !origin_x.is_finite()
            || !origin_y.is_finite()
            || !(0.0..=1.0).contains(&origin_x)
            || !(0.0..=1.0).contains(&origin_y)
        {
            return Err(SceneryError::Origin);
        }
    }
    // O12 (lib-world-objects) — each ASSET: its cell in the grid and its block fitting, the O2/O7
    // twins on the asset's own table (every placed entry's `asset` index joins here, so a bad asset
    // would poison every card that binds it). The block rule is `SceneryAsset::block_fits_grid`.
    for asset in &scenery.assets {
        if u32::from(asset.cell) >= cell_count || !asset.block_fits_grid(&atlas) {
            return Err(SceneryError::Asset);
        }
    }
    // O13 (lib-world-objects) — each PLACED entry: its asset declared (the join key, the O3 twin).
    // The pivot left this row for the value block (scene-wasm-handoff, decision 75): the frame's
    // `check_values` bounds it as it bounds `alpha`, and a bad value rejects that frame.
    for placed in &scenery.placed {
        if placed.asset as usize >= scenery.assets.len() {
            return Err(SceneryError::Placed);
        }
    }
    // Sort by s — the per-frame window is then a binary-search slice (the road/field idiom). total_cmp
    // is a total order on f32 (NaN already rejected by O4), so the sort is deterministic. The PLACED
    // entries keep track order: they have no `s`, and their block records follow this order (Decision 7).
    scenery.objects.sort_by(|x, y| x.s.total_cmp(&y.s));
    Ok(scenery)
}
