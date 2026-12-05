//! `Engine::layers` (lib-layer-composer): the section tags of the loaded track. The binding compares them
//! with the layers a page lists, so they must agree with what the track file holds.

use wasm_engine::{
    AtlasGrid, DividerPattern, Engine, EngineConfig, FieldSpan, FontConfig, LaneSpan, RouteInput,
    SceneryConfig, Side, TextConfig, encode_config,
};

/// A route long enough to build on, with no layer declared.
fn route_only() -> EngineConfig {
    EngineConfig {
        route: RouteInput::Polyline {
            encoded: "_p~iF~ps|U_ulLnnqC_mqNvxq`@".to_owned(),
            elevation: None,
        },
        fields: Vec::new(),
        fields_atlas: None,
        lane_spans: Vec::new(),
        scenery: None,
        text: None,
        view_distance: None,
    }
}

/// `route_only` plus the layers whose bit is set. Bit 0 lanes, 1 field, 2 scenery, 3 text. Scenery and
/// text are declared with nothing in them: a declared layer with no entry is still declared.
fn with_layers(mask: u8) -> EngineConfig {
    let grid = AtlasGrid {
        cols: 1,
        rows: 1,
        px_width: 4,
        px_height: 4,
    };
    let mut config = route_only();
    if mask & 0b0001 != 0 {
        config.lane_spans = vec![LaneSpan {
            start: 0.0,
            end: 100.0,
            lane_count: 2,
            divider_pattern: DividerPattern::Solid,
            divider_color: [1.0, 1.0, 1.0],
            dash_on: 3.0,
            dash_gap: 9.0,
        }];
    }
    if mask & 0b0010 != 0 {
        config.fields = vec![FieldSpan {
            start: 0.0,
            end: Some(50.0),
            side: Side::Both,
            texture_id: 0,
            sprite: Some(0),
            cell_span: [1, 1],
        }];
        config.fields_atlas = Some(grid);
    }
    if mask & 0b0100 != 0 {
        config.scenery = Some(SceneryConfig {
            atlas: grid,
            sprites: Vec::new(),
            objects: Vec::new(),
            assets: vec![],
            placed: vec![],
        });
    }
    if mask & 0b1000 != 0 {
        config.text = Some(TextConfig {
            font: FontConfig {
                scale_w: 256.0,
                scale_h: 256.0,
                line_height: 17.0,
                base: 12.0,
                glyphs: Vec::new(),
            },
            labels: Vec::new(),
            placed: vec![],
        });
    }
    config
}

#[test]
fn layers_are_the_declared_sections() {
    for mask in 0..16u8 {
        let bytes = encode_config(&with_layers(mask)).expect("encodes");
        let engine = Engine::from_config_bytes(&bytes).expect("builds");
        let optional = (0..4u8)
            .filter(|bit| mask & (1 << bit) != 0)
            .map(|bit| bit + 2);
        let expected: Vec<u8> = std::iter::once(1).chain(optional).collect();
        assert_eq!(engine.layers(), expected, "subset {mask:04b}");
    }
}

#[test]
fn the_committed_tracks_report_their_layers() {
    let layers = |bytes: &[u8]| Engine::from_config_bytes(bytes).expect("builds").layers();
    assert_eq!(layers(include_bytes!("fixtures/home.bin")), [1, 2, 3, 4]);
    assert_eq!(
        layers(include_bytes!("fixtures/track.bin")),
        [1, 2, 3, 4, 5]
    );
}
