//! Construction CONTRACT — the envelope: `EngineConfig`, the one struct both decoders
//! produce and `from_parts` consumes (engine.rs). Each owner's types, rules and error enum
//! live with that owner: `route/schema` (the lanes), `layers/{field,scenery,text}/schema` (each layer's contract),
//! `base/atlas` (the grid) + `base/color` (the [0, 1] colour check). The top level may name
//! every owner; no layer names another.

use crate::base::atlas::AtlasGrid;
use crate::layers::field::schema::FieldSpan;
use crate::layers::scenery::schema::SceneryConfig;
use crate::layers::text::schema::TextConfig;
use crate::route::schema::{LaneSpan, RouteInput};
use crate::rows::Rows;

/// The whole construction config — what `decode.rs` produces from the JS object and `new` (engine.rs)
/// threads into `from_parts`. `pub` (+ `Debug`/`PartialEq`): the `tests/` idiom — the decoder round-trip
/// test asserts a decoded value `==` a hand-built one. Not `#[wasm_bindgen]`, so off the JS `.d.ts`.
#[derive(Debug, PartialEq)]
pub struct EngineConfig {
    /// The route, in one of its three forms (road-file, option B). `from_parts` calls `to_segments` on it.
    pub route: RouteInput,
    pub fields: Vec<FieldSpan>,
    /// v1.2 (field-owned atlas) — the grid an ATLAS-CELL `fields` entry's `sprite`/`cell_span` index into.
    /// A SEPARATE sheet from `scenery.atlas` (two independent images; fields render with zero scenery
    /// objects declared). `None` while every span is FILE mode or `fields` is empty; `Some` is REQUIRED
    /// the moment any span sets `sprite` (E5, `validate_field_atlas_cells`).
    pub fields_atlas: Option<AtlasGrid>,
    pub lane_spans: Vec<LaneSpan>,
    pub scenery: Option<SceneryConfig>,
    pub text: Option<TextConfig>,
    /// The track's own view distance in metres (view-distance.md, ROUTE section version 3). `None`
    /// for a version-1/2 track (or a JS-object config): the page's value, else the default, applies.
    /// A page value wins over this one (`from_config`'s one-line order rule).
    pub view_distance: Option<f32>,
}

/// Why a track and a scene's rows do not fit (scene-wasm-handoff, decision 8). A pure Rust error (not
/// `JsError`) so `EngineConfig::fit_scene_rows` is a `cargo test` seam to the EXACT rule;
/// `Engine::from_config` maps each one to the short stable code `SCENE_TRACK`.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum SceneTrackError {
    /// The track holds placed rows of its own: a version-2 SCENERY section (an asset table or placed
    /// entries) or a version-2 TEXT section (placed labels).
    TrackHoldsRows,
    /// An asset or an object needs the atlas grid, and the track has no SCENERY section.
    NoAtlasGrid,
    /// A label needs the font, and the track has no TEXT section.
    NoFont,
}

impl SceneTrackError {
    /// One code for all three: the page can tell them apart by building the track again.
    pub(crate) fn code(self) -> &'static str {
        match self {
            SceneTrackError::TrackHoldsRows => "SCENE_TRACK",
            SceneTrackError::NoAtlasGrid => "SCENE_TRACK",
            SceneTrackError::NoFont => "SCENE_TRACK",
        }
    }
}

impl EngineConfig {
    /// Put a scene's placed rows into a decoded track (scene-wasm-handoff, decision 76): the assets
    /// and the objects become the SCENERY section's placed part, the labels the TEXT section's. The
    /// rows are the track's ONE placed part, so the track must bring none of its own — a second
    /// source would drift with no message — and it must hold each section a row needs: the atlas
    /// grid for an asset or an object, the font for a label. On a fault nothing is written. The
    /// rows' own rules (O12, O13, T6) run later, in `from_parts`, as a track's do.
    pub fn fit_scene_rows(&mut self, rows: Rows) -> Result<(), SceneTrackError> {
        // The lights left the rows in `Engine::from_config`, before this ran.
        let Rows {
            assets,
            placed,
            labels,
            lights: _,
        } = rows;
        let track_holds_rows = self
            .scenery
            .as_ref()
            .is_some_and(|s| !(s.assets.is_empty() && s.placed.is_empty()))
            || self.text.as_ref().is_some_and(|t| !t.placed.is_empty());
        if track_holds_rows {
            return Err(SceneTrackError::TrackHoldsRows);
        }
        if !(assets.is_empty() && placed.is_empty()) && self.scenery.is_none() {
            return Err(SceneTrackError::NoAtlasGrid);
        }
        if !labels.is_empty() && self.text.is_none() {
            return Err(SceneTrackError::NoFont);
        }
        if let Some(scenery) = &mut self.scenery {
            scenery.assets = assets;
            scenery.placed = placed;
        }
        if let Some(text) = &mut self.text {
            text.placed = labels;
        }
        Ok(())
    }

    /// The first asset of `rows` whose cell block does not fit the track's atlas grid
    /// (`SceneryAsset::block_fits_grid`, the O12 rule): its index among the rows' assets, or none.
    /// A query that builds nothing. The engine's own refusal names no asset (a code crosses the
    /// seam, not a name); `loadTrack` asks this first, so it can name the record (`SCENE_ASSET`).
    /// A track whose atlas is itself no grid is not this query's to name: it finds nothing, and
    /// the construction refuses the track (O1).
    pub fn first_asset_outside_grid(&self, rows: &Rows) -> Option<usize> {
        let scenery = self.scenery.as_ref()?;
        if scenery.atlas.dims_bad() {
            return None;
        }
        rows.assets
            .iter()
            .position(|asset| !asset.block_fits_grid(&scenery.atlas))
    }
}
