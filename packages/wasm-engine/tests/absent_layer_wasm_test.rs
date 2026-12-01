//! The JS side of `absent_layer_test.rs`, in node (`bun run test:wasm`): what JS gets from a layer the
//! track does not have, and which error code a config with a fault throws. The error order is what
//! `from_parts` does today: field spans, then scenery, then text, and the field atlas check last.

#![cfg(target_arch = "wasm32")]

use wasm_bindgen::{JsCast, JsError, JsValue};
use wasm_bindgen_test::*;
use wasm_engine::{AtlasGrid, Engine, FontConfig, RouteInput, SceneryConfig, TextConfig};

const POLYLINE: &str = "_p~iF~ps|U_ulLnnqC_mqNvxq`@";

/// A grid no atlas can have (zero columns).
const BAD_GRID: AtlasGrid = AtlasGrid {
    cols: 0,
    rows: 8,
    px_width: 1024,
    px_height: 1024,
};

fn build(
    fields_atlas: Option<AtlasGrid>,
    scenery: Option<SceneryConfig>,
    text: Option<TextConfig>,
) -> Result<Engine, JsError> {
    Engine::from_parts(
        &RouteInput::from_polyline(POLYLINE, None),
        Vec::new(),
        fields_atlas,
        Vec::new(),
        scenery,
        text,
    )
}

fn thrown_code(result: Result<Engine, JsError>) -> String {
    let Err(error) = result else {
        panic!("this config must throw");
    };
    String::from(
        JsValue::from(error)
            .unchecked_into::<js_sys::Error>()
            .message(),
    )
}

fn bad_scenery() -> SceneryConfig {
    SceneryConfig {
        atlas: BAD_GRID,
        sprites: Vec::new(),
        objects: Vec::new(),
        assets: vec![],
        placed: vec![],
    }
}

fn bad_text() -> TextConfig {
    TextConfig {
        font: FontConfig {
            scale_w: 0.0, // a font page with no width
            scale_h: 256.0,
            line_height: 32.0,
            base: 26.0,
            glyphs: Vec::new(),
        },
        labels: Vec::new(),
        placed: vec![],
    }
}

#[wasm_bindgen_test]
fn an_absent_layer_hands_js_an_empty_view() {
    let Ok(mut engine) = build(None, None, None) else {
        panic!("a road alone builds");
    };
    assert_eq!(engine.fill_field_and_view().length(), 0);
    assert_eq!(engine.fill_scenery_and_view().length(), 0);
    assert_eq!(engine.fill_text_and_view().length(), 0);
    assert!(engine.fill_and_view().length() > 0, "the road is there");
}

#[wasm_bindgen_test]
fn a_bad_field_atlas_throws_even_with_no_field_spans() {
    let result = build(Some(BAD_GRID), None, None);
    assert_eq!(thrown_code(result), "FIELD_ATLAS_DIMS");
}

#[wasm_bindgen_test]
fn a_scenery_fault_is_reported_before_a_field_atlas_fault() {
    let result = build(Some(BAD_GRID), Some(bad_scenery()), None);
    assert_eq!(thrown_code(result), "SCENERY_ATLAS");
}

#[wasm_bindgen_test]
fn a_text_fault_is_reported_before_a_field_atlas_fault() {
    let result = build(Some(BAD_GRID), None, Some(bad_text()));
    assert_eq!(thrown_code(result), "TEXT_FONT");
}

#[wasm_bindgen_test]
fn a_scenery_fault_is_reported_before_a_text_fault() {
    let result = build(None, Some(bad_scenery()), Some(bad_text()));
    assert_eq!(thrown_code(result), "SCENERY_ATLAS");
}
