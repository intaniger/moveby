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
    AtlasGrid, DividerPattern, Driver, Engine, EngineConfig, FieldSpan, FontConfig, GlyphRecord,
    KEYFRAMES_MAX, Keyframe, LaneSpan, Oscillation, Preset, PropertyAnimation, RoadLabel,
    SceneryConfig, SceneryObject, SceneryOscillation, ShapeVar, Side, Sprite, TextConfig, Waveform,
};

/// The EXPECTED decoded shape of a v1 two-state spec — the `n = 1` chain `from` + one keyframe `{at, to}`,
/// with `boundaries` ZEROED (decode does not fill them — `set_scenery` does), so the round-trip `PartialEq`
/// against a freshly decoded value holds (the canonical-zero discipline, advisor #3).
fn decoded_two_state(
    driver: Driver,
    from: f32,
    to: f32,
    at: f32,
    preset: Preset,
    rd: f32,
    rdur: f32,
) -> PropertyAnimation {
    let mut keyframes = [Keyframe {
        at: 0.0,
        value: 0.0,
    }; KEYFRAMES_MAX];
    keyframes[0] = Keyframe { at, value: to };
    PropertyAnimation {
        driver,
        from,
        keyframes,
        n: 1,
        preset,
        response_distance: rd,
        response_duration: rdur,
        boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
    }
}

// The canonical Google-polyline example (3 points, large span ⇒ any small `s` is in range).
const POLYLINE: &str = "_p~iF~ps|U_ulLnnqC_mqNvxq`@";

fn parse(json: &str) -> JsValue {
    JSON::parse(json).expect("the test JSON is valid")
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
        polyline: POLYLINE.to_string(),
        elevation: Some("BBB".to_string()),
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
                animate: None,
                oscillate: None,
                shape: None,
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
                    animate: None,
                    shape: None,
                },
                RoadLabel {
                    s: 20.0,
                    lateral: -2.0,
                    elevation_m: 0.0,
                    height_m: 1.5,
                    color: [0.0, 1.0, 0.0],
                    text: "A".to_string(),
                    animate: None,
                    shape: None,
                },
            ],
            placed: vec![],
        }),
    };

    let decoded = EngineConfig::decode(&parse(json)).expect("a valid full config decodes");
    assert_eq!(decoded, expected);
}

#[wasm_bindgen_test]
fn decodes_text_animate_and_shape() {
    // P2 — a road label's §8 `animate` (legacy from/to/at desugars to the n=1 chain — the shared
    // PropertyAnimation::decode) + `shape` (a position-sourced equation compiled at the boundary).
    let json = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "text": {
        "font": { "scaleW": 256.0, "scaleH": 256.0, "lineHeight": 32.0, "base": 26.0,
          "glyphs": [{ "id": 65, "u0": 0.0, "v0": 0.0, "u1": 0.5, "v1": 0.5,
                       "xoffset": 1.0, "yoffset": 2.0, "width": 10.0, "height": 12.0, "xadvance": 11.0 }] },
        "labels": [
          { "s": 10.0, "lateral": 0.0, "heightM": 2.0, "color": [1.0, 1.0, 1.0], "text": "A",
            "animate": { "heightM": { "from": 1.0, "to": 3.0, "at": -10.0 } },
            "shape": { "elevationM": { "x": "position", "expr": "sin(s)" } } }
        ]
      }
    }"#;
    let cfg = EngineConfig::decode(&parse(json)).expect("valid text animate+shape decodes");
    let label = &cfg.text.as_ref().unwrap().labels[0];
    let h = label
        .animate
        .as_ref()
        .expect("animate decoded")
        .height_m
        .as_ref()
        .expect("heightM spring decoded");
    assert_eq!(h.from, 1.0);
    assert_eq!(h.n, 1, "legacy from/to/at desugars to the n=1 chain");
    assert_eq!(h.keyframes[0].at, -10.0);
    assert_eq!(h.keyframes[0].value, 3.0, "the single target = `to`");
    let shape = label.shape.as_ref().expect("shape decoded");
    assert!(shape.elevation_m.is_some(), "elevationM binding decoded");
    assert!(shape.t.is_none(), "position source ⇒ no `t` track");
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

    assert_eq!(cfg.elevation, None); // omitted Option<String>
    assert_eq!(cfg.text, None); // omitted Option<TextConfig>
    let span = cfg.fields[0];
    assert_eq!(span.end, None); // omitted Option<f32>
    assert_eq!(span.texture_id, 0); // default 0
    assert_eq!(span.sprite, None); // v1.1 — omitted sprite ⇒ FILE mode
    assert_eq!(span.cell_span, [1, 1]); // v1.1 — omitted cellSpan ⇒ single cell
    let obj = &cfg.scenery.as_ref().unwrap().objects[0]; // by-ref: SceneryObject is no longer Copy (v1.6)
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
    // T1–T8) passes for this well-formed config.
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
fn decodes_animation_spec_with_defaults_and_drivers() {
    // rotationDeg: a TIME spring, explicit preset + responseDuration (responseDistance defaults 15; the
    // time `at` defaults 0). lateral: a DISTANCE spring with NO `config` (⇒ Gentle / 15 / 1.0) + explicit
    // `at`. scale / elevationM: absent ⇒ None. Pins the config-flatten + driver-dependent defaults.
    let json = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": {
        "atlas": { "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 },
        "sprites": [{ "sprite": 5, "worldSize": [6.0, 9.0] }],
        "objects": [{ "s": 30.0, "lateral": 4.0, "sprite": 5, "animate": {
          "rotationDeg": { "driver": "time", "from": 90.0, "to": 0.0,
                           "config": { "preset": "wobbly", "responseDuration": 2.0 } },
          "lateral":     { "from": 0.0, "to": -3.0, "at": -10.0 }
        } }]
      }
    }"#;
    let scenery = EngineConfig::decode(&parse(json))
        .expect("a valid animate config decodes")
        .scenery
        .expect("scenery present");
    let anim = scenery.objects[0].animate.expect("animate present");
    // The legacy {from,to} desugars to the n = 1 chain {at, to} (time `at` default 0), byte-identical shape.
    assert_eq!(
        anim.rotation_deg,
        Some(decoded_two_state(
            Driver::Time,
            90.0,
            0.0,
            0.0,
            Preset::Wobbly,
            15.0,
            2.0
        )),
    );
    assert_eq!(
        anim.lateral,
        Some(decoded_two_state(
            Driver::Distance,
            0.0,
            -3.0,
            -10.0,
            Preset::Gentle,
            15.0,
            1.0
        )),
    );
    assert_eq!(anim.scale, None);
    assert_eq!(anim.elevation_m, None);
}

#[wasm_bindgen_test]
fn distance_at_defaults_to_negative_response_distance() {
    // No `at`, distance driver, responseDistance = 20 ⇒ at = −20 (settles ≈ at the object).
    let json = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": {
        "atlas": { "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 },
        "sprites": [{ "sprite": 5, "worldSize": [6.0, 9.0] }],
        "objects": [{ "s": 30.0, "lateral": 0.0, "sprite": 5, "animate": {
          "scale": { "from": 0.0, "to": 1.0, "config": { "responseDistance": 20.0 } }
        } }]
      }
    }"#;
    let anim = EngineConfig::decode(&parse(json))
        .unwrap()
        .scenery
        .unwrap()
        .objects[0]
        .animate
        .unwrap();
    assert_eq!(
        anim.scale.unwrap().keyframes[0].at,
        -20.0,
        "distance `at` defaults to −responseDistance (the single keyframe's release point)"
    );
}

#[wasm_bindgen_test]
fn decodes_a_keyframe_chain() {
    // The NEW authoring shape (scenery-animation-keyframes): `from` + a `keyframes` array decodes directly to
    // the chain (n = live count), the sorted targets carried verbatim. `boundaries` stay zeroed (set_scenery fills).
    let json = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": {
        "atlas": { "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 },
        "sprites": [{ "sprite": 5, "worldSize": [6.0, 9.0] }],
        "objects": [{ "s": 30.0, "lateral": 0.0, "sprite": 5, "animate": {
          "rotationDeg": { "from": 0.0,
            "keyframes": [{ "at": -20.0, "value": 90.0 }, { "at": -8.0, "value": -45.0 }, { "at": 0.0, "value": 30.0 }],
            "config": { "preset": "wobbly", "responseDistance": 12.0 } }
        } }]
      }
    }"#;
    let chain = EngineConfig::decode(&parse(json))
        .expect("a valid keyframe chain decodes")
        .scenery
        .unwrap()
        .objects[0]
        .animate
        .unwrap()
        .rotation_deg
        .unwrap();
    assert_eq!(chain.n, 3, "three live keyframes");
    assert_eq!(chain.from, 0.0);
    assert_eq!(
        chain.keyframes[0],
        Keyframe {
            at: -20.0,
            value: 90.0
        }
    );
    assert_eq!(
        chain.keyframes[1],
        Keyframe {
            at: -8.0,
            value: -45.0
        }
    );
    assert_eq!(
        chain.keyframes[2],
        Keyframe {
            at: 0.0,
            value: 30.0
        }
    );
    assert_eq!(
        chain.keyframes[3],
        Keyframe {
            at: 0.0,
            value: 0.0
        },
        "unused slots canonically zeroed"
    );
    assert_eq!(chain.preset, Preset::Wobbly);
    assert_eq!(chain.response_distance, 12.0);
    assert_eq!(
        chain.boundaries,
        [(0.0, 0.0); KEYFRAMES_MAX],
        "boundaries filled at set_scenery, not decode"
    );
}

#[wasm_bindgen_test]
fn keyframes_over_k_max_throws_at_decode() {
    // The proven bound (scenery-repeat-primitive discipline): a chain of > K_max keyframes is rejected at the
    // DECODE boundary — BEFORE the elements are decoded — so a hostile config cannot unbounded-allocate.
    let frames = (0..(KEYFRAMES_MAX + 1))
        .map(|i| format!("{{\"at\": {i}.0, \"value\": 1.0}}"))
        .collect::<Vec<_>>()
        .join(","); // no trailing comma — JSON forbids it
    let json = format!(
        r#"{{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": {{
        "atlas": {{ "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 }},
        "sprites": [{{ "sprite": 5, "worldSize": [6.0, 9.0] }}],
        "objects": [{{ "s": 30.0, "lateral": 0.0, "sprite": 5, "animate": {{
          "rotationDeg": {{ "from": 0.0, "keyframes": [{frames}] }}
        }} }}]
      }}
    }}"#
    );
    assert!(
        EngineConfig::decode(&parse(&json)).is_err(),
        "> K_max keyframes throws at the decode boundary (the bounded-config guard)"
    );
}

#[wasm_bindgen_test]
fn unknown_driver_or_preset_throws_at_decode() {
    // Path B (the Side/anchor precedent): an unknown enum string is rejected at the DECODE boundary, not
    // as an O8 SCENERY_ANIM. Both must throw before any engine state exists.
    let bad_driver = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": {
        "atlas": { "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 },
        "sprites": [{ "sprite": 5, "worldSize": [6.0, 9.0] }],
        "objects": [{ "s": 30.0, "lateral": 0.0, "sprite": 5, "animate": {
          "scale": { "driver": "frames", "from": 0.0, "to": 1.0 }
        } }]
      }
    }"#;
    assert!(
        EngineConfig::decode(&parse(bad_driver)).is_err(),
        "an unknown driver string throws at the decode boundary"
    );
    let bad_preset = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": {
        "atlas": { "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 },
        "sprites": [{ "sprite": 5, "worldSize": [6.0, 9.0] }],
        "objects": [{ "s": 30.0, "lateral": 0.0, "sprite": 5, "animate": {
          "scale": { "from": 0.0, "to": 1.0, "config": { "preset": "bouncy" } }
        } }]
      }
    }"#;
    assert!(
        EngineConfig::decode(&parse(bad_preset)).is_err(),
        "an unknown preset string throws at the decode boundary"
    );
}

#[wasm_bindgen_test]
fn decodes_an_oscillator() {
    // The `oscillate` js-sys boundary (scenery-idle-oscillation P2): a SIX-slot map, `waveform` defaults to
    // sine, `phase` to 0; amplitude/period required. The `s` key is not a slot (ignored).
    let json = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": {
        "atlas": { "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 },
        "sprites": [{ "sprite": 5, "worldSize": [6.0, 9.0] }],
        "objects": [{ "s": 30.0, "lateral": 0.0, "sprite": 5,
          "oscillate": {
            "rotationDeg": { "waveform": "triangle", "amplitude": 12.0, "period": 3.0, "phase": 0.5 },
            "lateral": { "amplitude": 2.0, "period": 4.0 }
          } }]
      } }"#;
    let decoded = EngineConfig::decode(&parse(json)).expect("a config with an oscillator decodes");
    let osc = decoded.scenery.unwrap().objects[0]
        .oscillate
        .expect("the oscillate map decoded");
    assert_eq!(
        osc.rotation_deg,
        Some(Oscillation {
            waveform: Waveform::Triangle,
            amplitude: 12.0,
            period: 3.0,
            phase: 0.5
        }),
        "explicit waveform/amplitude/period/phase round-trip"
    );
    assert_eq!(
        osc.lateral,
        Some(Oscillation {
            waveform: Waveform::Sine,
            amplitude: 2.0,
            period: 4.0,
            phase: 0.0
        }),
        "waveform defaults to sine, phase to 0"
    );
    assert_eq!(osc.scale, None, "an unset slot stays None");
}

#[wasm_bindgen_test]
fn engine_new_rejects_bad_oscillation() {
    let base = |osc: &str| {
        format!(
            r#"{{ "polyline": "{POLYLINE}",
              "scenery": {{ "atlas": {{ "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 }},
                "sprites": [{{ "sprite": 5, "worldSize": [6.0, 9.0] }}],
                "objects": [{{ "s": 30.0, "lateral": 0.0, "sprite": 5, "scale": 1.0, "oscillate": {osc} }}] }} }}"#
        )
    };
    // O9 — period ≤ 0 (the `mod period` guard).
    assert!(
        Engine::new(parse(&base(
            r#"{ "rotationDeg": { "amplitude": 5.0, "period": 0.0 } }"#
        )))
        .is_err(),
        "period 0 must throw"
    );
    // O9 — scale single-channel: scale oscillating with base − |amplitude| ≤ 0 (scale 1.0, amplitude 1.0).
    assert!(
        Engine::new(parse(&base(
            r#"{ "scale": { "amplitude": 1.0, "period": 2.0 } }"#
        )))
        .is_err(),
        "an oscillating scale that dips to ≤ 0 must throw"
    );
    // a well-formed oscillator builds.
    assert!(
        Engine::new(parse(&base(
            r#"{ "rotationDeg": { "amplitude": 10.0, "period": 2.0 } }"#
        )))
        .is_ok(),
        "a valid oscillator builds"
    );
}

// ── v1.6 shape (scenery-shape-equation) — decode round-trip + boundary rejects + the O10 seam ────────

#[wasm_bindgen_test]
fn decodes_a_shape_channel() {
    // The parametric heart pair + a position-sourced `s` + the shared looped `t` track — every shape
    // field exercised. The programs must equal `expr::parse` of the same strings (the decode compiles
    // at the boundary; the string never enters the engine).
    let json = format!(
        r#"{{ "polyline": "{POLYLINE}",
          "scenery": {{ "atlas": {{ "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 }},
            "sprites": [{{ "sprite": 3, "worldSize": [6.0, 9.0] }}],
            "objects": [{{ "s": 30.0, "lateral": 0.0, "sprite": 3, "shape": {{
              "t": {{ "range": [0.0, 6.25], "over": 40.0, "at": -40.0, "loop": true }},
              "lateral": {{ "x": "t", "expr": "16*sin(t)^3" }},
              "elevationM": {{ "x": "t", "expr": "9 - 0.25*t^2" }},
              "s": {{ "x": "position", "expr": "s + 30" }}
            }} }}] }} }}"#
    );
    let cfg = EngineConfig::decode(&parse(&json)).expect("a well-formed shape must decode");
    let obj = &cfg.scenery.as_ref().unwrap().objects[0];
    let shape = obj.shape.as_ref().expect("shape decoded");
    let t = shape.t.expect("t track decoded");
    assert_eq!(t.range, [0.0, 6.25]);
    assert_eq!(
        t.driver,
        Driver::Distance,
        "omitted driver defaults to distance"
    );
    assert_eq!(t.at, -40.0);
    assert_eq!(t.over, 40.0);
    assert!(
        t.looped,
        "loop: true decodes onto the renamed `looped` field"
    );
    let lat = shape.lateral.as_ref().unwrap();
    assert_eq!(lat.x, ShapeVar::T);
    assert_eq!(
        lat.program,
        wasm_engine::expr::parse("16*sin(t)^3").unwrap()
    );
    let elev = shape.elevation_m.as_ref().unwrap();
    assert_eq!(elev.x, ShapeVar::T);
    assert_eq!(
        elev.program,
        wasm_engine::expr::parse("9 - 0.25*t^2").unwrap()
    );
    let s_bind = shape.s.as_ref().unwrap();
    assert_eq!(s_bind.x, ShapeVar::Position);
    assert_eq!(s_bind.program, wasm_engine::expr::parse("s + 30").unwrap());
}

#[wasm_bindgen_test]
fn shape_t_optionals_take_their_defaults() {
    let json = format!(
        r#"{{ "polyline": "{POLYLINE}",
          "scenery": {{ "atlas": {{ "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 }},
            "sprites": [{{ "sprite": 3, "worldSize": [6.0, 9.0] }}],
            "objects": [{{ "s": 30.0, "lateral": 0.0, "sprite": 3, "shape": {{
              "t": {{ "range": [0.0, 1.0], "over": 10.0 }},
              "lateral": {{ "x": "t", "expr": "t" }}
            }} }}] }} }}"#
    );
    let cfg = EngineConfig::decode(&parse(&json)).unwrap();
    let t = cfg.scenery.as_ref().unwrap().objects[0]
        .shape
        .as_ref()
        .unwrap()
        .t
        .unwrap();
    assert_eq!(t.at, 0.0, "omitted at defaults to 0");
    assert_eq!(t.driver, Driver::Distance);
    assert!(!t.looped, "omitted loop defaults to one-shot");
}

/// A malformed / over-cap / mixed-spelling expression throws AT THE DECODE BOUNDARY (the bounded-config
/// guard, the O8 `> 8`-keyframes precedent) — before any engine state exists.
#[wasm_bindgen_test]
fn shape_expr_rejects_at_the_decode_boundary() {
    let with_expr = |expr: &str| {
        format!(
            r#"{{ "polyline": "{POLYLINE}",
              "scenery": {{ "atlas": {{ "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 }},
                "sprites": [{{ "sprite": 3, "worldSize": [6.0, 9.0] }}],
                "objects": [{{ "s": 30.0, "lateral": 0.0, "sprite": 3, "shape": {{
                  "elevationM": {{ "x": "position", "expr": "{expr}" }}
                }} }}] }} }}"#
        )
    };
    assert!(
        EngineConfig::decode(&parse(&with_expr("foo(s)"))).is_err(),
        "unknown fn"
    );
    assert!(
        EngineConfig::decode(&parse(&with_expr("x + t"))).is_err(),
        "mixed spelling"
    );
    assert!(
        EngineConfig::decode(&parse(&with_expr("((s"))).is_err(),
        "unbalanced"
    );
    // One `1`, then `+1` pairs: an odd token count. `pairs` pairs make the first odd count past the cap.
    let pairs = wasm_engine::expr::MAX_TOKENS.div_ceil(2);
    let too_many = format!("1{}", "+1".repeat(pairs));
    assert!(
        EngineConfig::decode(&parse(&with_expr(&too_many))).is_err(),
        "token cap"
    );
    // The control: one pair less is inside the cap, so the rejection above is the cap and not the shape.
    let within = format!("1{}", "+1".repeat(pairs - 1));
    assert!(
        EngineConfig::decode(&parse(&with_expr(&within))).is_ok(),
        "one pair under the cap decodes"
    );
    assert!(
        EngineConfig::decode(&parse(&with_expr("s/1000"))).is_ok(),
        "a valid expr decodes"
    );
}

#[wasm_bindgen_test]
fn shape_unknown_source_and_bad_loop_throw() {
    let json = format!(
        r#"{{ "polyline": "{POLYLINE}",
          "scenery": {{ "atlas": {{ "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 }},
            "sprites": [{{ "sprite": 3, "worldSize": [6.0, 9.0] }}],
            "objects": [{{ "s": 30.0, "lateral": 0.0, "sprite": 3, "shape": {{
              "lateral": {{ "x": "q", "expr": "1" }}
            }} }}] }} }}"#
    );
    assert!(
        EngineConfig::decode(&parse(&json)).is_err(),
        "unknown source string"
    );
    let json = format!(
        r#"{{ "polyline": "{POLYLINE}",
          "scenery": {{ "atlas": {{ "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 }},
            "sprites": [{{ "sprite": 3, "worldSize": [6.0, 9.0] }}],
            "objects": [{{ "s": 30.0, "lateral": 0.0, "sprite": 3, "shape": {{
              "t": {{ "range": [0.0, 1.0], "over": 10.0, "loop": 5 }},
              "lateral": {{ "x": "t", "expr": "t" }}
            }} }}] }} }}"#
    );
    assert!(
        EngineConfig::decode(&parse(&json)).is_err(),
        "a non-boolean loop throws"
    );
}

/// The OQ4 source-match fires through the CONSTRUCTOR (O10, code SCENERY_SHAPE): a `position` binding
/// whose expression is spelled `t` decodes fine (parse is context-free) but must throw at `new Engine`.
#[wasm_bindgen_test]
fn engine_new_rejects_source_mismatched_spelling() {
    let json = format!(
        r#"{{ "polyline": "{POLYLINE}",
          "scenery": {{ "atlas": {{ "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 }},
            "sprites": [{{ "sprite": 3, "worldSize": [6.0, 9.0] }}],
            "objects": [{{ "s": 30.0, "lateral": 0.0, "sprite": 3, "shape": {{
              "elevationM": {{ "x": "position", "expr": "2t" }}
            }} }}] }} }}"#
    );
    assert!(
        EngineConfig::decode(&parse(&json)).is_ok(),
        "the mismatch is cross-field — decode alone accepts it"
    );
    let err: JsValue = Engine::new(parse(&json))
        .err()
        .expect("O10 must throw")
        .into();
    let message = js_sys::Reflect::get(&err, &JsValue::from_str("message"))
        .ok()
        .and_then(|m| m.as_string())
        .unwrap_or_default();
    assert_eq!(
        message, "SCENERY_SHAPE",
        "the stable O10 code crosses the seam"
    );
}

#[wasm_bindgen_test]
fn engine_new_accepts_a_parametric_shape() {
    let json = format!(
        r#"{{ "polyline": "{POLYLINE}",
          "scenery": {{ "atlas": {{ "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 }},
            "sprites": [{{ "sprite": 3, "worldSize": [6.0, 9.0] }}],
            "objects": [{{ "s": 30.0, "lateral": 0.0, "sprite": 3, "shape": {{
              "t": {{ "range": [0.0, 6.25], "over": 40.0, "at": -40.0, "loop": true }},
              "lateral": {{ "x": "t", "expr": "16*sin(t)^3" }},
              "elevationM": {{ "x": "t", "expr": "9 - 0.25*t^2" }}
            }} }}] }} }}"#
    );
    assert!(
        Engine::new(parse(&json)).is_ok(),
        "the parametric pair builds end-to-end"
    );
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
