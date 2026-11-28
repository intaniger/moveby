//! Construction CONTRACT — the envelope: `EngineConfig`, the one struct both decoders
//! produce and `from_parts` consumes (engine.rs). Each owner's types, rules and error enum
//! live with that owner (this RFC): `anim/schema` (the shared animation types),
//! `route/schema` (the lanes), `layers/{field,scenery,text}/schema` (each layer's contract),
//! `base/atlas` (the grid) + `base/color` (the [0, 1] colour check). The top level may name
//! every owner; no layer names another.

use crate::base::atlas::AtlasGrid;
use crate::layers::field::schema::FieldSpan;
use crate::layers::scenery::schema::SceneryConfig;
use crate::layers::text::schema::TextConfig;
use crate::route::schema::LaneSpan;

/// The whole construction config — what `decode.rs` produces from the JS object and `new` (engine.rs)
/// threads into `from_parts`. `pub` (+ `Debug`/`PartialEq`): the `tests/` idiom — the decoder round-trip
/// test asserts a decoded value `==` a hand-built one. Not `#[wasm_bindgen]`, so off the JS `.d.ts`.
#[derive(Debug, PartialEq)]
pub struct EngineConfig {
    pub polyline: String,
    pub elevation: Option<String>,
    pub fields: Vec<FieldSpan>,
    /// v1.2 (field-owned atlas) — the grid an ATLAS-CELL `fields` entry's `sprite`/`cell_span` index into.
    /// A SEPARATE sheet from `scenery.atlas` (two independent images; fields render with zero scenery
    /// objects declared). `None` while every span is FILE mode or `fields` is empty; `Some` is REQUIRED
    /// the moment any span sets `sprite` (E5, `validate_field_atlas_cells`).
    pub fields_atlas: Option<AtlasGrid>,
    pub lane_spans: Vec<LaneSpan>,
    pub scenery: Option<SceneryConfig>,
    pub text: Option<TextConfig>,
}

