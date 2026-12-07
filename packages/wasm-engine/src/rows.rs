//! `struct Rows` and its whole `impl`: the placed rows of a scene, as the page fills them before the
//! engine exists (scene-wasm-handoff, decision 76). JavaScript fills it by method calls, and
//! `Engine::from_config_bytes_with_rows` consumes it. The engine's own row types ride inside
//! (`SceneryAsset`, `PlacedObject`, `PlacedLabel`); their rules run at construction, in `from_parts`.

use crate::layers::scenery::schema::{PlacedObject, SceneryAsset};
use crate::layers::text::schema::PlacedLabel;
// Off with its attributes in the `tooling` flavor, which exports `encode_track_bytes` only.
#[cfg(not(feature = "tooling"))]
use wasm_bindgen::prelude::*;

/// The placed rows of a scene before the engine is built: the assets, the placed objects in the
/// engine's record order, and the placed labels in theirs. Each method appends one row, so an index
/// is the order of the calls. The arguments inside a call are positional.
#[cfg_attr(not(feature = "tooling"), wasm_bindgen)]
#[derive(Default)]
pub struct Rows {
    pub(crate) assets: Vec<SceneryAsset>,
    pub(crate) placed: Vec<PlacedObject>,
    pub(crate) labels: Vec<PlacedLabel>,
    /// The scene's lights, in the order of the `light` calls: `true` for a beam, `false` for a lamp.
    /// `None` while the scene writes no light value (light-sources.md).
    pub(crate) lights: Option<Vec<bool>>,
}

#[cfg_attr(not(feature = "tooling"), wasm_bindgen)]
impl Rows {
    /// No rows.
    #[cfg_attr(not(feature = "tooling"), wasm_bindgen(constructor))]
    pub fn new() -> Rows {
        Rows::default()
    }

    /// The scene writes a light value: an ambient colour, a sky colour, or a light. The engine then
    /// holds a light layer, and the page must list `lighting()`. A `light` call implies it.
    pub fn lighting(&mut self) {
        self.lights.get_or_insert_with(Vec::new);
    }

    /// One light of the scene. `beam` is `true` when the scene declares `yaw`, `pitch` and `cone` on
    /// it: it shines inside a cone. `false` is a lamp: it shines in all directions. Its record (11 values
    /// a frame) follows the order of the `light` calls.
    pub fn light(&mut self, beam: bool) {
        self.lights.get_or_insert_with(Vec::new).push(beam);
    }

    /// One asset: the atlas cell at its block's top-left, and the block's span in cells. Its index
    /// is the order of the `asset` calls — what an `image` call names, and what the scene module
    /// holds for it.
    pub fn asset(&mut self, cell: u16, cols: u32, rows: u32) {
        self.assets.push(SceneryAsset {
            cell,
            cell_span: [cols, rows],
        });
    }

    /// One placed object, bound to the asset at index `asset`. Its record (9 values a frame) follows
    /// the order of the `image` calls.
    pub fn image(&mut self, asset: u16) {
        self.placed.push(PlacedObject { asset });
    }

    /// One placed label with its text. Its record (9 values a frame) follows the order of the `text`
    /// calls.
    pub fn text(&mut self, text: String) {
        self.labels.push(PlacedLabel { text });
    }
}
