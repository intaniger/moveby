//! Cargo-tests the `Rows` construction path (scene-wasm-handoff Phase 3): a scene's placed rows come
//! from a `Rows` object, and the rest from the track bytes. The same rows through a version-2 track
//! draw the same buffers. A track that brings its own rows, or lacks a section a row needs, is
//! refused: the rule is the pure `EngineConfig::fit_scene_rows`, pinned here to its exact reason. The
//! code `SCENE_TRACK` crosses the seam in `rows_wasm_test.rs`.

use std::f32::consts as math;
use wasm_engine::consts::CAMERA_HEIGHT;
use wasm_engine::{
    AtlasGrid, Engine, EngineConfig, EngineTestExt, FontConfig, GlyphRecord, PlacedLabel,
    PlacedObject, RouteInput, Rows, SCENERY_FLOATS_PER_VERTEX, SceneTrackError, SceneryAsset,
    SceneryConfig, SceneryError, TEXT_FLOATS_PER_VERTEX, TextConfig, decode_config, encode_config,
    validate_scenery,
};

const POLYLINE: &str = "_p~iF~ps|U_ulLnnqC_mqNvxq`@";
/// A 2×2 sheet of 64² pixels: 32-texel cells, four of them.
const GRID: AtlasGrid = AtlasGrid {
    cols: 2,
    rows: 2,
    px_width: 64,
    px_height: 64,
};
const SCENERY_STRIDE: usize = SCENERY_FLOATS_PER_VERTEX;
const TEXT_STRIDE: usize = TEXT_FLOATS_PER_VERTEX;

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

/// The SCENERY section a scene's track carries: the atlas grid alone.
fn grid() -> SceneryConfig {
    SceneryConfig {
        atlas: GRID,
        sprites: Vec::new(),
        objects: Vec::new(),
        assets: Vec::new(),
        placed: Vec::new(),
    }
}

/// The TEXT section a scene's track carries: the font alone.
fn font_only() -> TextConfig {
    TextConfig {
        font: font(),
        labels: Vec::new(),
        placed: Vec::new(),
    }
}

/// A track over the canonical polyline, with the two optional sections it is given.
fn track(scenery: Option<SceneryConfig>, text: Option<TextConfig>) -> EngineConfig {
    EngineConfig {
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
    }
}

/// A track for a scene: the atlas grid and the font, and no placed part (both sections version 1).
fn scene_track() -> Vec<u8> {
    encode_config(&track(Some(grid()), Some(font_only()))).expect("the scene track encodes")
}

/// The rows of a small scene: one asset (cell 1), one object on it, one label.
fn scene_rows() -> Rows {
    let mut rows = Rows::default();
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

/// The same rows draw the same: an engine from the scene's track and a `Rows` object, and one from a
/// version-2 track with the same asset, the same asset per object and the same text per label, given
/// the same block.
#[test]
fn rows_draw_what_a_version_2_track_draws() {
    let mut from_rows = Engine::from_config(
        decode_config(&scene_track()).expect("the scene track decodes"),
        scene_rows(),
        None,
    )
    .expect("the engine builds from the rows");
    let version_2 = track(
        Some(SceneryConfig {
            assets: vec![SceneryAsset {
                cell: 1,
                cell_span: [1, 1],
            }],
            placed: vec![PlacedObject { asset: 0 }],
            ..grid()
        }),
        Some(TextConfig {
            placed: vec![PlacedLabel {
                text: "A".to_owned(),
            }],
            ..font_only()
        }),
    );
    let mut from_track = Engine::from_config_bytes(&encode_config(&version_2).expect("it encodes"))
        .expect("the engine builds from the version-2 track");

    // ROUTE, SCENERY, TEXT: the section tags, ascending.
    assert_eq!(from_rows.layers(), from_track.layers());
    assert_eq!(from_rows.layers(), vec![1, 4, 5]);
    assert_eq!(
        from_rows.value_block_len(),
        from_track.value_block_len()
    );
    assert_eq!(from_rows.value_block_len(), 2 + 2 + 9 + 9, "camera, one asset, one object, one label");

    let block = frame(&from_rows);
    for engine in [&mut from_rows, &mut from_track] {
        engine
            .set_value_block(&block)
            .expect("the block passes the value check");
        engine.seek(0.0);
    }
    assert_eq!(from_rows.scenery_buffer().len(), 4 * SCENERY_STRIDE, "the object draws");
    assert_eq!(from_rows.scenery_buffer(), from_track.scenery_buffer());
    assert!(!from_rows.text_buffer().is_empty(), "the label draws");
    assert_eq!(from_rows.text_buffer(), from_track.text_buffer());
    // The ranges are the by-product of a `fill_text_*`: read them after the native refill.
    from_rows.fill_text_buffer();
    from_track.fill_text_buffer();
    assert_eq!(from_rows.text_draw_ranges(), from_track.text_draw_ranges());
    assert_eq!(
        from_rows.text_draw_ranges().len(),
        6,
        "one label, one [start, count, r, g, b, a] tuple ({TEXT_STRIDE} floats per glyph corner)"
    );
}

/// The rows are the engine's rows, in the order of the calls: the asset table and the objects where
/// the test can read them, and every row in the block's length.
#[test]
fn the_rows_reach_the_engine() {
    let mut rows = Rows::default();
    rows.asset(1, 1, 1);
    rows.asset(0, 2, 2);
    rows.image(1);
    rows.image(0);
    rows.text("A".to_owned());
    rows.text("A".to_owned());
    rows.text("A".to_owned());
    let engine = Engine::from_config(
        decode_config(&scene_track()).expect("the scene track decodes"),
        rows,
        None,
    )
    .expect("the engine builds from the rows");

    let scenery = engine.scenery.as_ref().expect("the scene has a scenery layer");
    assert_eq!(
        scenery.config.assets,
        vec![
            SceneryAsset {
                cell: 1,
                cell_span: [1, 1]
            },
            SceneryAsset {
                cell: 0,
                cell_span: [2, 2]
            },
        ]
    );
    assert_eq!(
        scenery.config.placed,
        vec![PlacedObject { asset: 1 }, PlacedObject { asset: 0 }]
    );
    // 2 camera + 2 assets × 2 + 2 objects × 9 + 3 labels × 9.
    assert_eq!(engine.value_block_len(), 2 + 4 + 18 + 27);
}

// ── `SCENE_TRACK`: the rule, to its exact reason ───────────────────────────────────────────────────

/// The rows are the track's ONE placed part. A track that brings its own is refused — an asset table
/// alone, placed entries, or placed labels — whatever the rows hold, even none. Nothing is written.
#[test]
fn a_track_with_its_own_rows_is_refused() {
    let own_rows = [
        track(
            Some(SceneryConfig {
                assets: vec![SceneryAsset {
                    cell: 0,
                    cell_span: [1, 1],
                }],
                ..grid()
            }),
            None,
        ),
        track(
            Some(SceneryConfig {
                assets: vec![SceneryAsset {
                    cell: 0,
                    cell_span: [1, 1],
                }],
                placed: vec![PlacedObject { asset: 0 }],
                ..grid()
            }),
            Some(font_only()),
        ),
        track(
            Some(grid()),
            Some(TextConfig {
                placed: vec![PlacedLabel {
                    text: "A".to_owned(),
                }],
                ..font_only()
            }),
        ),
    ];
    for own in own_rows {
        let bytes = encode_config(&own).expect("the track encodes");
        let mut empty = decode_config(&bytes).expect("the track decodes");
        assert_eq!(
            empty.fit_scene_rows(Rows::default()),
            Err(SceneTrackError::TrackHoldsRows)
        );
        assert_eq!(empty, decode_config(&bytes).expect("it decodes again"), "a fault writes nothing");

        let mut full = decode_config(&bytes).expect("the track decodes");
        assert_eq!(
            full.fit_scene_rows(scene_rows()),
            Err(SceneTrackError::TrackHoldsRows)
        );
        assert_eq!(full, empty, "a fault writes nothing");
    }
}

/// An asset or an object needs the atlas grid. A track with no SCENERY section is refused for either.
#[test]
fn an_asset_or_an_object_without_the_grid_is_refused() {
    let bytes = encode_config(&track(None, Some(font_only()))).expect("the track encodes");
    let asset_only = {
        let mut rows = Rows::default();
        rows.asset(1, 1, 1);
        rows
    };
    let object_only = {
        let mut rows = Rows::default();
        rows.image(0);
        rows
    };
    for rows in [asset_only, object_only, scene_rows()] {
        let mut config = decode_config(&bytes).expect("the track decodes");
        assert_eq!(config.fit_scene_rows(rows), Err(SceneTrackError::NoAtlasGrid));
    }
}

/// A label needs the font. A track with no TEXT section is refused for one — and a label alone, as
/// for the grid.
#[test]
fn a_label_without_the_font_is_refused() {
    let bytes = encode_config(&track(Some(grid()), None)).expect("the track encodes");
    let label_only = {
        let mut rows = Rows::default();
        rows.text("A".to_owned());
        rows
    };
    for rows in [label_only, scene_rows()] {
        let mut config = decode_config(&bytes).expect("the track decodes");
        assert_eq!(config.fit_scene_rows(rows), Err(SceneTrackError::NoFont));
    }
}

/// No rows fit any track: a scene with neither an image nor a label needs neither section. And a
/// track with the grid and the font fits every row: the rows land in its placed part, and nothing
/// else of the track moves.
#[test]
fn no_rows_fit_any_track_and_a_scene_track_fits_every_row() {
    let bare = encode_config(&track(None, None)).expect("the track encodes");
    let mut config = decode_config(&bare).expect("the track decodes");
    assert_eq!(config.fit_scene_rows(Rows::default()), Ok(()));
    assert_eq!(config, decode_config(&bare).expect("it decodes again"));

    let mut config = decode_config(&scene_track()).expect("the scene track decodes");
    assert_eq!(config.fit_scene_rows(scene_rows()), Ok(()));
    let scenery = config.scenery.as_ref().expect("the scenery section is there");
    assert_eq!(
        scenery.assets,
        vec![SceneryAsset {
            cell: 1,
            cell_span: [1, 1]
        }]
    );
    assert_eq!(scenery.placed, vec![PlacedObject { asset: 0 }]);
    assert!(scenery.sprites.is_empty() && scenery.objects.is_empty(), "the road-frame part is untouched");
    let text = config.text.as_ref().expect("the text section is there");
    assert_eq!(
        text.placed,
        vec![PlacedLabel {
            text: "A".to_owned()
        }]
    );
    assert!(text.labels.is_empty(), "the road-frame part is untouched");
}

// ── The query that names an asset O12 refuses ──────────────────────────────────────────────────────

/// Assets over the 2×2 grid, each `(cell, [span_cols, span_rows])`, as the engine's own rows.
fn scenery_assets(specs: &[(u16, [u32; 2])]) -> Vec<SceneryAsset> {
    specs
        .iter()
        .map(|&(cell, span)| SceneryAsset {
            cell,
            cell_span: span,
        })
        .collect()
}

/// The same assets, as a page fills them.
fn assets(specs: &[(u16, [u32; 2])]) -> Rows {
    let mut rows = Rows::default();
    for &(cell, span) in specs {
        rows.asset(cell, span[0], span[1]);
    }
    rows
}

/// `first_asset_outside_grid` gives the index of the first asset whose block leaves the grid — a
/// block too wide, too tall, a cell past the grid's last, an empty span — or none when every block
/// fits. Its verdict is O12's own: it finds an asset exactly when `validate_scenery` refuses one.
#[test]
fn first_asset_outside_grid_is_o12_with_an_index() {
    let config = decode_config(&scene_track()).expect("the scene track decodes");
    // A 2×2 block from the first cell, and a one-by-two block from the top-right cell.
    let fits = [(0, [1, 1]), (3, [1, 1]), (0, [2, 2]), (1, [1, 2])];
    assert_eq!(config.first_asset_outside_grid(&assets(&fits)), None, "every block fits the 2×2 grid");

    let too_wide = [(0, [1, 1]), (3, [2, 1]), (1, [1, 1])]; // cell 3 is the bottom-right: 2 cols run off
    let too_tall = [(1, [1, 1]), (3, [1, 2])]; // … and 2 rows run off
    let past_the_grid = [(0, [1, 1]), (4, [1, 1])]; // four cells: 0, 1, 2, 3
    let empty_span = [(0, [1, 1]), (1, [0, 1])];
    for specs in [&too_wide[..], &too_tall[..], &past_the_grid[..], &empty_span[..]] {
        assert_eq!(config.first_asset_outside_grid(&assets(specs)), Some(1), "{specs:?}");
        // O12 itself, on the same assets: refused.
        let scenery = SceneryConfig {
            assets: scenery_assets(specs),
            ..grid()
        };
        assert_eq!(
            validate_scenery(scenery, 100.0),
            Err(SceneryError::Asset),
            "the query and O12 read one rule"
        );
    }
    let scenery = SceneryConfig {
        assets: scenery_assets(&fits),
        ..grid()
    };
    assert!(validate_scenery(scenery, 100.0).is_ok(), "and both accept every fitting block");

    // No SCENERY section: no grid to leave. The construction refuses such rows (`SCENE_TRACK`).
    let bare = decode_config(&encode_config(&track(None, None)).expect("the bare track encodes"))
        .expect("the bare track decodes");
    assert_eq!(bare.first_asset_outside_grid(&assets(&past_the_grid)), None);
}

/// The query runs before `from_parts`, so no rule has yet refused the track: a degenerate atlas (a
/// count of 0, which the wire carries) must not make it divide by zero. It finds nothing to name;
/// the construction refuses the track itself (`SCENERY_ATLAS`).
#[test]
fn first_asset_outside_grid_survives_a_degenerate_atlas() {
    for atlas in [
        AtlasGrid {
            cols: 0,
            rows: 2,
            px_width: 64,
            px_height: 64,
        },
        AtlasGrid {
            cols: 2,
            rows: 0,
            px_width: 64,
            px_height: 64,
        },
    ] {
        let bytes = encode_config(&track(
            Some(SceneryConfig {
                atlas,
                ..grid()
            }),
            None,
        ))
        .expect("the track encodes");
        let config = decode_config(&bytes).expect("the track decodes");
        assert_eq!(config.first_asset_outside_grid(&assets(&[(0, [1, 1])])), None, "{atlas:?}");
    }
}

// ── The rectangle of a block, for the page's image write ───────────────────────────────────────────

/// `cell_rect` is the block in texels of the sheet the grid describes: the top-left cell's corner,
/// then the span. On the 2×2 grid of 64 px a cell is 32 texels, so cell 1 is the top-right block
/// and a block of 2 × 2 from cell 0 is the whole sheet.
#[test]
fn cell_rect_is_the_block_in_texels_of_the_sheet() {
    let at = |cell: u16, span: [u32; 2]| SceneryAsset { cell, cell_span: span }.cell_rect(&GRID);
    assert_eq!(at(1, [1, 1]), [32, 0, 32, 32]);
    assert_eq!(at(0, [2, 2]), [0, 0, 64, 64]);
    assert_eq!(at(1, [1, 2]), [32, 0, 32, 64]);
}

/// The engine's query: six numbers — the block's rectangle, then the grid's pixel size — for an
/// asset of the table, an empty list past it, and an empty list when the track has no scenery
/// layer at all.
#[test]
fn asset_cell_rect_is_empty_past_the_table_and_without_a_scenery_layer() {
    let engine = Engine::from_config(
        decode_config(&scene_track()).expect("the scene track decodes"),
        assets(&[(1, [1, 1])]),
        None,
    )
    .expect("the engine builds from the rows");
    assert_eq!(engine.asset_cell_rect(0), vec![32, 0, 32, 32, 64, 64]);
    assert_eq!(engine.asset_cell_rect(1), Vec::<u32>::new());

    let bare = Engine::from_config(
        decode_config(&encode_config(&track(None, None)).expect("the bare track encodes"))
            .expect("the bare track decodes"),
        Rows::default(),
        None,
    )
    .expect("the bare engine builds");
    assert_eq!(bare.asset_cell_rect(0), Vec::<u32>::new());
}
