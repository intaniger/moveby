//! The `Rows` construction path at the JS boundary, in node (`bun run test:wasm`): the methods a page
//! calls, the export that consumes the rows, the stable codes it throws, and the rows read back
//! through the Rust test fields. Runs in BOTH build flavors: `Rows` and the export are on both
//! (scene-wasm-handoff Phase 3).

#![cfg(target_arch = "wasm32")]

use std::f32::consts as math;
use wasm_bindgen::{JsCast, JsError, JsValue};
use wasm_bindgen_test::*;
use wasm_engine::consts::CAMERA_HEIGHT;
use wasm_engine::{
    AtlasGrid, Engine, EngineConfig, EngineTestExt, FontConfig, GlyphRecord, PlacedLabel,
    PlacedObject, RouteInput, Rows, SCENERY_FLOATS_PER_VERTEX, SceneryAsset, SceneryConfig,
    TextConfig, encode_config,
};

const POLYLINE: &str = "_p~iF~ps|U_ulLnnqC_mqNvxq`@";
const GRID: AtlasGrid = AtlasGrid {
    cols: 2,
    rows: 2,
    px_width: 64,
    px_height: 64,
};

/// A font with one glyph, `A`, at whole atlas pixels on a 256² sheet (the wire's px-derive).
fn font() -> FontConfig {
    FontConfig {
        scale_w: 256.0,
        scale_h: 256.0,
        line_height: 16.0,
        base: 12.0,
        glyphs: vec![GlyphRecord {
            id: 65,
            u0: 0.0,
            v0: 0.0,
            u1: 11.0 / 256.0,
            v1: 14.0 / 256.0,
            xoffset: -1.0,
            yoffset: -1.0,
            width: 11.0,
            height: 14.0,
            xadvance: 10.0,
        }],
    }
}

/// A track over the canonical polyline, with the two optional sections it is given, as bytes.
fn track(scenery: Option<SceneryConfig>, text: Option<TextConfig>) -> Vec<u8> {
    encode_config(&EngineConfig {
        route: RouteInput::Polyline {
            encoded: POLYLINE.to_owned(),
            elevation: None,
        },
        fields: Vec::new(),
        fields_atlas: None,
        lane_spans: Vec::new(),
        scenery,
        text,
        view_distance: None,
    })
    .expect("the track encodes")
}

/// The track a scene's page loads: the atlas grid and the font, and no placed part.
fn scene_track() -> Vec<u8> {
    track(
        Some(SceneryConfig {
            atlas: GRID,
            sprites: Vec::new(),
            objects: Vec::new(),
            assets: Vec::new(),
            placed: Vec::new(),
        }),
        Some(TextConfig {
            font: font(),
            labels: Vec::new(),
            placed: Vec::new(),
        }),
    )
}

/// The rows of a small scene, filled the way a page fills them: one asset (cell 1), one object on
/// it, one label.
fn scene_rows() -> Rows {
    let mut rows = Rows::new();
    rows.asset(1, 1, 1);
    rows.image(0);
    rows.text("A".to_owned());
    rows
}

/// One frame of that scene: the default seat, a 6×3 card 30 m ahead, and a label 20 m ahead — both
/// along the road's opening tangent, so each is in front of the seek-0 camera.
fn frame(engine: &Engine) -> Vec<f32> {
    let ahead = engine.sample(0.0);
    let (tx, tz) = (ahead.tangent_x(), ahead.tangent_z());
    vec![
        0.0,
        CAMERA_HEIGHT,
        6.0,
        3.0,
        // the object's record: x, y, z, yaw, pitch, roll, scale, origin_x, origin_y
        ahead.center.x + tx * 30.0,
        ahead.center.y,
        ahead.center.z + tz * 30.0,
        math::FRAC_PI_2,
        0.0,
        0.0,
        1.0,
        0.5,
        0.0,
        // the label's record: x, y, z, yaw, height, alpha, color_r, color_g, color_b
        ahead.center.x + tx * 20.0,
        ahead.center.y + 1.0,
        ahead.center.z + tz * 20.0,
        0.0,
        2.0,
        1.0,
        1.0,
        0.0,
        0.0,
    ]
}

/// The short stable code an engine error carries across the seam (the `absent_layer_wasm_test` idiom).
fn thrown_code<T>(result: Result<T, JsError>) -> String {
    let Err(error) = result else {
        panic!("this call must throw");
    };
    String::from(
        JsValue::from(error)
            .unchecked_into::<js_sys::Error>()
            .message(),
    )
}

/// The query that names an asset crosses the seam as a number: the index of the first asset whose
/// block leaves the grid, or −1. It consumes nothing — the same `Rows` still builds the engine — and
/// a bad track keeps its wire code.
#[wasm_bindgen_test]
fn first_asset_outside_grid_is_a_number_across_the_seam() {
    let track = scene_track(); // a 2×2 grid
    let rows = scene_rows();
    let outside = Engine::first_asset_outside_grid(&track, &rows);
    assert_eq!(outside.expect("the scene track decodes"), -1);
    Engine::from_config_bytes_with_rows(&track, rows, None).expect("the query consumed no rows");

    let mut rows = Rows::new();
    rows.asset(1, 1, 1);
    rows.asset(3, 2, 1); // the bottom-right cell, two columns wide: off the grid
    rows.image(0);
    let outside = Engine::first_asset_outside_grid(&track, &rows);
    assert_eq!(outside.expect("the scene track decodes"), 1);
    // The engine's own refusal of the same rows: a code that names no asset — the reason the
    // query exists.
    assert_eq!(
        thrown_code(Engine::from_config_bytes_with_rows(&track, rows, None)),
        "SCENERY_ASSET"
    );

    let mut rows = Rows::new();
    rows.asset(0, 1, 1);
    assert_eq!(
        thrown_code(Engine::first_asset_outside_grid(&[5], &rows)),
        "WIRE_ROUTE",
        "a track with no route keeps its wire code"
    );
}

/// A track whose atlas is no grid (a count of 0, which the wire carries) is not the query's to name.
/// It runs before any rule has refused the track, so it must not divide by zero: it answers −1, and
/// the construction refuses the track with O1's own code.
#[wasm_bindgen_test]
fn a_degenerate_atlas_is_refused_by_the_construction_not_named_by_the_query() {
    let degenerate = AtlasGrid { cols: 0, ..GRID };
    let track = track(
        Some(SceneryConfig {
            atlas: degenerate,
            sprites: Vec::new(),
            objects: Vec::new(),
            assets: Vec::new(),
            placed: Vec::new(),
        }),
        Some(TextConfig {
            font: font(),
            labels: Vec::new(),
            placed: Vec::new(),
        }),
    );
    let rows = scene_rows();
    let outside = Engine::first_asset_outside_grid(&track, &rows);
    assert_eq!(outside.expect("the track decodes"), -1);
    assert_eq!(
        thrown_code(Engine::from_config_bytes_with_rows(&track, rows, None)),
        "SCENERY_ATLAS"
    );
}

/// A page fills a `Rows` object with the methods it is given, and the export builds the engine from
/// the track bytes and those rows. The rows are the engine's rows — read back through the test
/// fields — and one frame draws.
#[wasm_bindgen_test]
fn the_page_fills_rows_and_the_export_builds_the_engine() {
    let track = scene_track();
    let mut engine = Engine::from_config_bytes_with_rows(&track, scene_rows(), None)
        .expect("the engine builds from the track and the rows");

    // ROUTE, SCENERY, TEXT: the section tags, ascending.
    assert_eq!(engine.layers(), vec![1, 4, 5]);
    assert_eq!(engine.value_block_len(), 2 + 2 + 9 + 9, "camera, one asset, one object, one label");
    let scenery = engine.scenery.as_ref().expect("the scene has a scenery layer");
    assert_eq!(
        scenery.config.assets,
        vec![SceneryAsset {
            cell: 1,
            cell_span: [1, 1]
        }]
    );
    assert_eq!(scenery.config.placed, vec![PlacedObject { asset: 0 }]);

    engine
        .set_value_block(&frame(&engine))
        .expect("the block passes the value check");
    engine.seek(0.0);
    assert_eq!(
        engine.scenery_buffer().len(),
        4 * SCENERY_FLOATS_PER_VERTEX as usize,
        "the object draws"
    );
    // The ranges are the by-product of a `fill_text_*`: read them after the native refill.
    engine.fill_text_buffer();
    assert_eq!(
        engine.text_draw_ranges().len(),
        6,
        "the label draws: one [start, count, r, g, b, a] tuple"
    );
}

/// The refusals cross the seam as the stable code `SCENE_TRACK`: a track with rows of its own (an
/// asset table or placed entries; placed labels), and a row without the section it needs.
#[wasm_bindgen_test]
fn a_track_that_does_not_fit_the_rows_throws_scene_track() {
    let own_objects = track(
        Some(SceneryConfig {
            atlas: GRID,
            sprites: Vec::new(),
            objects: Vec::new(),
            assets: vec![SceneryAsset {
                cell: 0,
                cell_span: [1, 1],
            }],
            placed: vec![PlacedObject { asset: 0 }],
        }),
        None,
    );
    let own_labels = track(
        None,
        Some(TextConfig {
            font: font(),
            labels: Vec::new(),
            placed: vec![PlacedLabel {
                text: "A".to_owned(),
            }],
        }),
    );
    for bytes in [own_objects, own_labels] {
        assert_eq!(
            thrown_code(Engine::from_config_bytes_with_rows(&bytes, Rows::new(), None)),
            "SCENE_TRACK",
            "the track brings its own rows"
        );
    }

    let bare = track(None, None);
    let mut label = Rows::new();
    label.text("A".to_owned());
    assert_eq!(
        thrown_code(Engine::from_config_bytes_with_rows(&bare, label, None)),
        "SCENE_TRACK",
        "a label needs the font"
    );
    let mut asset = Rows::new();
    asset.asset(1, 1, 1);
    assert_eq!(
        thrown_code(Engine::from_config_bytes_with_rows(&bare, asset, None)),
        "SCENE_TRACK",
        "an asset needs the atlas grid"
    );
}

/// The rows pass the same construction rules as a track's own placed part — O12, O13, T6 — and each
/// refusal keeps its own code.
#[wasm_bindgen_test]
fn the_rows_pass_the_construction_rules() {
    let track = scene_track();
    let mut outside_grid = Rows::new();
    outside_grid.asset(9, 1, 1); // cell 9 is outside the 2×2 grid
    assert_eq!(
        thrown_code(Engine::from_config_bytes_with_rows(&track, outside_grid, None)),
        "SCENERY_ASSET"
    );
    let mut no_asset = Rows::new();
    no_asset.image(0); // no `asset` call declared asset 0
    assert_eq!(
        thrown_code(Engine::from_config_bytes_with_rows(&track, no_asset, None)),
        "SCENERY_PLACED"
    );
    let mut no_glyph = Rows::new();
    no_glyph.text("Ω".to_owned()); // the font holds `A` only
    assert_eq!(
        thrown_code(Engine::from_config_bytes_with_rows(&track, no_glyph, None)),
        "TEXT_CODEPOINT"
    );
}

/// The rectangle query crosses the seam as numbers — the block's rectangle, then the grid's pixel
/// size — and as an empty list where there is nothing to name: past the asset table, and without
/// a scenery layer.
#[wasm_bindgen_test]
fn asset_cell_rect_crosses_the_seam_as_numbers_or_an_empty_list() {
    let scene_bytes = scene_track(); // a 2×2 grid of 64 px
    let mut rows = Rows::new();
    rows.asset(1, 1, 1);
    let engine = Engine::from_config_bytes_with_rows(&scene_bytes, rows, None)
        .expect("the engine builds from the rows");
    assert_eq!(engine.asset_cell_rect(0), vec![32, 0, 32, 32, 64, 64]);
    assert_eq!(engine.asset_cell_rect(1), Vec::<u32>::new());

    let bare_bytes = track(None, None);
    let engine = Engine::from_config_bytes_with_rows(&bare_bytes, Rows::new(), None)
        .expect("the bare engine builds");
    assert_eq!(engine.asset_cell_rect(0), Vec::<u32>::new());
}
