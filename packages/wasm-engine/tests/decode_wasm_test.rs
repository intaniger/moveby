//! The gate for the JS-boundary config decoder (decode.rs). The decoder reads a live `JsValue`, so it
//! can't run under native `cargo test` — `wasm-pack test --node` runs it in node-wasm where js-sys works.
//! Gated to wasm32 so native `cargo test` compiles it to nothing. The config object is built with
//! `JSON::parse` (the exact shape `apps/studio` ships); the struct-level `assert_eq!` pins WHICH field
//! decoded wrong, where an engine-state check would only say "something differs". All JSON numbers are
//! f32/f64-exact (integers, halves, quarters) so the f64→f32 cast round-trips byte-identically.
// `studio` feature: this drives the JS-object decoder (`EngineConfig::decode`), which exists only in the
// full flavor — so the lean `--no-default-features` wasm leg (engine-build-flavors P3) compiles it away.
#![cfg(all(target_arch = "wasm32", feature = "studio"))]

use js_sys::JSON;
use wasm_bindgen::JsValue;
use wasm_bindgen_test::*;
use wasm_engine::{
    AtlasGrid, DividerPattern, Engine, EngineConfig, FieldSpan, FontConfig, GlyphRecord, LaneSpan,
    RoadLabel, RouteInput, SceneryConfig, SceneryObject, Side, Sprite, TextConfig,
};

// The canonical Google-polyline example (3 points, large span ⇒ any small `s` is in range).
const POLYLINE: &str = "_p~iF~ps|U_ulLnnqC_mqNvxq`@";

fn parse(json: &str) -> JsValue {
    JSON::parse(json).expect("the test JSON is valid")
}

/// The `message` of a thrown error: the stable code, or the failing key.
fn message_of(error: impl Into<JsValue>) -> String {
    js_sys::Reflect::get(&error.into(), &JsValue::from_str("message"))
        .ok()
        .and_then(|message| message.as_string())
        .expect("a thrown error carries a message")
}

#[wasm_bindgen_test]
fn decodes_full_config_to_expected_structs() {
    // Every field, two road labels (the 2nd exercises the elevationM default) — the decode-correctness pin.
    let json = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "elevation": "BBB",
      "fields": [{ "start": 0.0, "end": 100.0, "side": 2, "textureId": 1 }],
      "laneSpans": [{ "start": 0.0, "end": 400.0, "laneCount": 3, "dividerPattern": 2, "dividerColor": [1.0, 1.0, 0.0], "dashOn": 2.0, "dashGap": 6.0 }],
      "scenery": {
        "atlas": { "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 },
        "sprites": [{ "sprite": 5, "worldSize": [6.0, 9.0] }],
        "objects": [{ "s": 30.0, "lateral": 4.0, "sprite": 5, "elevationM": 0.5, "scale": 2.0, "rotationDeg": 45.0, "rotationOrigin": [0.25, 0.75] }]
      },
      "text": {
        "font": {
          "scaleW": 256.0, "scaleH": 256.0, "lineHeight": 32.0, "base": 26.0,
          "glyphs": [{ "id": 65, "u0": 0.0, "v0": 0.0, "u1": 0.5, "v1": 0.5,
                       "xoffset": 1.0, "yoffset": 2.0, "width": 10.0, "height": 12.0, "xadvance": 11.0 }]
        },
        "labels": [
          { "s": 10.0, "lateral": 3.0, "elevationM": 1.0, "heightM": 2.0,
            "color": [1.0, 0.5, 0.0], "text": "A" },
          { "s": 20.0, "lateral": -2.0, "heightM": 1.5, "color": [0.0, 1.0, 0.0], "text": "A" }
        ]
      }
    }"#;

    let expected = EngineConfig {
        route: RouteInput::Polyline {
            encoded: POLYLINE.to_string(),
            elevation: Some("BBB".to_string()),
        },
        fields: vec![FieldSpan {
            start: 0.0,
            end: Some(100.0),
            side: Side::Both,
            texture_id: 1,
            sprite: None,
            cell_span: [1, 1],
        }],
        fields_atlas: None, // no "fieldsAtlas" key in the JSON below — FILE mode needs none
        lane_spans: vec![LaneSpan {
            start: 0.0,
            end: 400.0,
            lane_count: 3,
            divider_pattern: DividerPattern::Double,
            divider_color: [1.0, 1.0, 0.0],
            dash_on: 2.0,
            dash_gap: 6.0,
        }],
        scenery: Some(SceneryConfig {
            atlas: AtlasGrid {
                cols: 8,
                rows: 8,
                px_width: 1024,
                px_height: 1024,
            },
            sprites: vec![Sprite {
                sprite: 5,
                world_size: [6.0, 9.0],
                cell_span: [1, 1],
            }],
            objects: vec![SceneryObject {
                s: 30.0,
                lateral: 4.0,
                sprite: 5,
                elevation_m: 0.5,
                scale: 2.0,
                rotation_deg: 45.0,
                pitch_deg: 0.0,
                roll_deg: 0.0,
                rotation_origin: [0.25, 0.75], // present in the JSON ⇒ decoded via opt_f32_array::<2>
            }],
            assets: vec![],
            placed: vec![],
        }),
        text: Some(TextConfig {
            font: FontConfig {
                scale_w: 256.0,
                scale_h: 256.0,
                line_height: 32.0,
                base: 26.0,
                glyphs: vec![GlyphRecord {
                    id: 65,
                    u0: 0.0,
                    v0: 0.0,
                    u1: 0.5,
                    v1: 0.5,
                    xoffset: 1.0,
                    yoffset: 2.0,
                    width: 10.0,
                    height: 12.0,
                    xadvance: 11.0,
                }],
            },
            labels: vec![
                RoadLabel {
                    s: 10.0,
                    lateral: 3.0,
                    elevation_m: 1.0,
                    height_m: 2.0,
                    color: [1.0, 0.5, 0.0],
                    text: "A".to_string(),
                },
                RoadLabel {
                    s: 20.0,
                    lateral: -2.0,
                    elevation_m: 0.0,
                    height_m: 1.5,
                    color: [0.0, 1.0, 0.0],
                    text: "A".to_string(),
                },
            ],
            placed: vec![],
        }),
        view_distance: None,
    };

    let decoded = EngineConfig::decode(&parse(json)).expect("a valid full config decodes");
    assert_eq!(decoded, expected);
}

#[wasm_bindgen_test]
fn a_label_with_an_animation_key_throws_text_anim() {
    // lib-retire-animation: the engine has no animation, so a label that asks for it must not load as a
    // static label. Either key is enough.
    for key in [r#""animate": { "heightM": { "from": 1.0, "to": 3.0 } }"#, r#""shape": {}"#] {
        let json = format!(
            r#"{{
          "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
          "text": {{
            "font": {{ "scaleW": 256.0, "scaleH": 256.0, "lineHeight": 32.0, "base": 26.0, "glyphs": [] }},
            "labels": [{{ "s": 10.0, "lateral": 0.0, "heightM": 2.0, "color": [1.0, 1.0, 1.0], "text": "A", {key} }}]
          }}
        }}"#
        );
        let error = EngineConfig::decode(&parse(&json)).expect_err("an animation key must not load");
        assert_eq!(message_of(error), "TEXT_ANIM", "{key}");
    }
}

#[wasm_bindgen_test]
fn omitted_optionals_take_their_defaults() {
    // Only required fields present ⇒ every optional falls back to its default.
    let json = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "fields": [{ "start": 0.0, "side": 0 }],
      "laneSpans": [{ "start": 0.0, "end": 400.0, "laneCount": 2 }],
      "scenery": {
        "atlas": { "cols": 2, "rows": 2, "pxWidth": 64, "pxHeight": 64 },
        "sprites": [{ "sprite": 1, "worldSize": [6.0, 9.0] }],
        "objects": [{ "s": 30.0, "lateral": 0.0, "sprite": 1 }]
      }
    }"#;
    let cfg = EngineConfig::decode(&parse(json)).expect("a valid minimal config decodes");

    assert_eq!(cfg.route, RouteInput::from_polyline(POLYLINE, None)); // omitted `elevation` ⇒ None
    assert_eq!(cfg.text, None); // omitted Option<TextConfig>
    let span = cfg.fields[0];
    assert_eq!(span.end, None); // omitted Option<f32>
    assert_eq!(span.texture_id, 0); // default 0
    assert_eq!(span.sprite, None); // v1.1 — omitted sprite ⇒ FILE mode
    assert_eq!(span.cell_span, [1, 1]); // v1.1 — omitted cellSpan ⇒ single cell
    let obj = &cfg.scenery.as_ref().unwrap().objects[0]; // by-ref: SceneryObject is not Copy
    assert_eq!(obj.elevation_m, 0.0); // default 0.0
    assert_eq!(obj.scale, 1.0); // default 1.0
    assert_eq!(obj.rotation_deg, 0.0); // default 0.0 (omitted rotationDeg ⇒ down-road facing)
    assert_eq!(obj.rotation_origin, [0.5, 0.0]); // omitted rotationOrigin ⇒ foot-center (byte-identical)
    let sprite = cfg.scenery.as_ref().unwrap().sprites[0]; // Sprite is Copy
    assert_eq!(sprite.cell_span, [1, 1]); // omitted cellSpan ⇒ single cell (byte-identical default)
    let lane = cfg.lane_spans[0];
    assert_eq!(lane.divider_pattern, DividerPattern::Dashed); // omitted dividerPattern ⇒ Dashed
    assert_eq!(lane.divider_color, [1.0, 1.0, 1.0]); // omitted dividerColor ⇒ white
    assert_eq!(lane.dash_on, 3.0); // omitted dashOn ⇒ DASH_ON_LENGTH
    assert_eq!(lane.dash_gap, 9.0); // omitted dashGap ⇒ DASH_GAP_LENGTH
}

#[wasm_bindgen_test]
fn sprite_cellspan_wrong_length_throws() {
    // The new `u32_array` length check: cellSpan must be exactly [cols, rows]; a 1- or 3-element array
    // throws at decode (the codec-twin edge-case pin — not just the happy round-trip).
    let json = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": {
        "atlas": { "cols": 4, "rows": 4, "pxWidth": 256, "pxHeight": 256 },
        "sprites": [{ "sprite": 0, "worldSize": [6.0, 9.0], "cellSpan": [2] }],
        "objects": []
      }
    }"#;
    assert!(
        EngineConfig::decode(&parse(json)).is_err(),
        "a cellSpan not of length 2 must throw at decode"
    );
}

#[wasm_bindgen_test]
fn sprite_cellspan_decodes_the_pair() {
    // A SET cellSpan round-trips as [cols, rows] IN ORDER (the happy path for opt_u32_array + u32_array).
    let json = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": {
        "atlas": { "cols": 4, "rows": 4, "pxWidth": 256, "pxHeight": 256 },
        "sprites": [{ "sprite": 0, "worldSize": [6.0, 9.0], "cellSpan": [2, 3] }],
        "objects": []
      }
    }"#;
    let cfg = EngineConfig::decode(&parse(json)).expect("a valid cellSpan config decodes");
    assert_eq!(
        cfg.scenery.unwrap().sprites[0].cell_span,
        [2, 3],
        "cellSpan [2,3] round-trips in order"
    );
}

#[wasm_bindgen_test]
fn field_span_atlas_cell_decodes() {
    // A field span in ATLAS-CELL mode: `sprite` (opt_u16_or_none) + `cellSpan` (opt_u32_array) decode;
    // the absent ⇒ FILE-mode (None) / [1,1] defaults are covered by omitted_optionals_take_their_defaults.
    let json = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "fields": [{ "start": 0.0, "side": 2, "sprite": 5, "cellSpan": [2, 3] }]
    }"#;
    let cfg = EngineConfig::decode(&parse(json)).expect("a valid atlas-cell field config decodes");
    let span = cfg.fields[0];
    assert_eq!(span.sprite, Some(5), "sprite set ⇒ atlas-cell mode");
    assert_eq!(
        span.cell_span,
        [2, 3],
        "cellSpan [2,3] round-trips in order"
    );
}

#[wasm_bindgen_test]
fn extra_keys_are_ignored() {
    // OQ1-B: no `deny_unknown_fields` — a stray key is tolerated (machine-generated config).
    let json = r#"{ "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@", "bogusExtra": 42 }"#;
    assert!(EngineConfig::decode(&parse(json)).is_ok());
}

#[wasm_bindgen_test]
fn missing_required_field_throws() {
    let json = r#"{ "fields": [] }"#; // no polyline
    assert!(EngineConfig::decode(&parse(json)).is_err());
}

#[wasm_bindgen_test]
fn wrong_typed_field_throws() {
    let json = r#"{ "polyline": 123 }"#; // polyline is a number, not a string
    assert!(EngineConfig::decode(&parse(json)).is_err());
}

#[wasm_bindgen_test]
fn out_of_range_divider_pattern_throws() {
    // dividerPattern 3 is outside {0,1,2} ⇒ DividerPattern::TryFrom<u8> rejects it at DECODE (the Side
    // precedent — its validity IS the type). A bad colour/dash is a CONSTRUCTION error (L5/L6), not a decode one.
    let json = r#"{ "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "laneSpans": [{ "start": 0.0, "end": 100.0, "laneCount": 2, "dividerPattern": 3 }] }"#;
    assert!(EngineConfig::decode(&parse(json)).is_err());
}

#[wasm_bindgen_test]
fn nested_missing_required_throws() {
    // atlas.cols missing — a required field two levels deep.
    let json = r#"{ "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": { "atlas": { "rows": 2, "pxWidth": 64, "pxHeight": 64 }, "sprites": [], "objects": [] } }"#;
    assert!(EngineConfig::decode(&parse(json)).is_err());
}

#[wasm_bindgen_test]
fn non_integer_where_int_required_throws() {
    // pxWidth must be a whole number — 64.5 is rejected (the u32 coercion serde gave for free).
    let json = r#"{ "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": { "atlas": { "cols": 2, "rows": 2, "pxWidth": 64.5, "pxHeight": 64 }, "sprites": [], "objects": [] } }"#;
    assert!(EngineConfig::decode(&parse(json)).is_err());
}

#[wasm_bindgen_test]
fn unknown_anchor_throws() {
    let json = r#"{ "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "text": { "font": { "scaleW": 1.0, "scaleH": 1.0, "lineHeight": 1.0, "base": 0.0, "glyphs": [] },
                "labels": [{ "anchor": "bogus", "s": 0.0 }] } }"#;
    assert!(EngineConfig::decode(&parse(json)).is_err());
}

#[wasm_bindgen_test]
fn engine_new_builds_from_decoded_config() {
    // End-to-end through the real `#[wasm_bindgen]` constructor: decode → from_parts → a live engine.
    let engine = Engine::new(parse(r#"{ "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@" }"#))
        .expect("a valid bare-road config builds");
    assert!(engine.track_length() > 0.0);
}

#[wasm_bindgen_test]
fn engine_new_builds_full_config_through_validators() {
    // The whole boundary: decode threads scenery + text into from_parts, and every validator (O1–O5,
    // T1–T6) passes for this well-formed config.
    let json = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": {
        "atlas": { "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 },
        "sprites": [{ "sprite": 5, "worldSize": [6.0, 9.0] }],
        "objects": [{ "s": 30.0, "lateral": 4.0, "sprite": 5 }]
      },
      "text": {
        "font": { "scaleW": 256.0, "scaleH": 256.0, "lineHeight": 32.0, "base": 26.0,
          "glyphs": [{ "id": 65, "u0": 0.0, "v0": 0.0, "u1": 0.5, "v1": 0.5,
                       "xoffset": 1.0, "yoffset": 2.0, "width": 10.0, "height": 12.0, "xadvance": 11.0 }] },
        "labels": [
          { "s": 10.0, "lateral": 3.0, "heightM": 2.0, "color": [1.0, 1.0, 1.0], "text": "A" },
          { "s": 20.0, "lateral": -3.0, "heightM": 1.5, "color": [1.0, 0.0, 0.0], "text": "A" }
        ]
      }
    }"#;
    assert!(Engine::new(parse(json)).is_ok());
}

#[wasm_bindgen_test]
fn engine_new_rejects_malformed_config() {
    assert!(Engine::new(parse(r#"{}"#)).is_err()); // no polyline ⇒ throws before any state exists
}

#[wasm_bindgen_test]
fn an_object_with_an_animation_key_throws_scenery_anim() {
    // lib-retire-animation: the engine has no animation, so an object that asks for it must not load as
    // a static object. Each of the three keys is enough.
    for key in [
        r#""animate": { "rotationDeg": { "from": 0.0, "to": 30.0 } }"#,
        r#""oscillate": {}"#,
        r#""shape": {}"#,
    ] {
        let json = format!(
            r#"{{ "polyline": "{POLYLINE}",
              "scenery": {{ "atlas": {{ "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 }},
                "sprites": [{{ "sprite": 3, "worldSize": [6.0, 9.0] }}],
                "objects": [{{ "s": 30.0, "lateral": 0.0, "sprite": 3, {key} }}] }} }}"#
        );
        let error = EngineConfig::decode(&parse(&json)).expect_err("an animation key must not load");
        assert_eq!(message_of(error), "SCENERY_ANIM", "{key}");
    }
}

/// A track built from a JS object reports its layers like a track from a file (lib-layer-composer).
#[wasm_bindgen_test]
fn js_object_track_reports_its_layers() {
    let layers = |json: &str| Engine::new(parse(json)).expect("builds").layers();
    assert_eq!(
        layers(r#"{ "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@" }"#),
        [1]
    );
    let with_lanes = r#"{ "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
        "laneSpans": [{ "start": 0.0, "end": 100.0, "laneCount": 2 }] }"#;
    assert_eq!(layers(with_lanes), [1, 2]);
}
