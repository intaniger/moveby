//! P2 wasm-boundary gate for `Engine::from_config_bytes` (config_wire, engine-config-wire.md +
//! engine-text-wire.md + config-wire-fields.md). The X2 bytes path is compared against the LIVE
//! JS-object path (`Engine::new`) at the real `#[wasm_bindgen]` seam: `EngineConfig::decode(json)`
//! yields the JS decoder's OWN struct, which we X2-round-trip and rebuild — a byte-identical
//! `vertex_buffer`/`scenery_buffer`/`text_buffer`/`field_buffer` proves the two constructors converge
//! (only field EXTRACTION differs). Also pins the fail-loud stable code crossing the seam on a
//! truncated blob and on an atlas-cell field with no atlas (E5), and that a FILE-mode `fields` entry
//! (narrowed `W5`, config-wire-fields v1.1) still fail-loud-rejects while an all-atlas-cell `fields`
//! list and `text` (v2, `W4` lifted) now round-trip through the studio export. Gated to wasm32 (native
//! `cargo test` compiles it away); runs under `wasm-pack test --node`.
// `studio` feature: this drives `encode_config_bytes` + `Engine::new(JsValue)`, both full-flavor-only — so
// the lean `--no-default-features` wasm leg (engine-build-flavors P3) compiles it away.
#![cfg(all(target_arch = "wasm32", feature = "studio"))]

use js_sys::JSON;
use wasm_bindgen::JsValue;
use wasm_bindgen_test::*;
use wasm_engine::{Engine, EngineConfig, EngineTestExt, encode_config, encode_config_bytes};

// Scenery-only config on the canonical polyline (large span ⇒ small-`s` objects in range). Object 2 uses
// the LEGACY `{from,to}` animation (no `at`) — decode desugars it to `at = −responseDistance`, so this
// also exercises the desugar default surviving an X2 round-trip. Object 1's `rotationOrigin` (v4,
// config-wire-rotation-origin) is a non-default HUB pivot — has_origin=true, so its two `qo` bytes are
// on the wire, exercised by `bytes_path_matches_js_object_path`'s convergence check below.
const CONFIG_JSON: &str = r#"{
  "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
  "scenery": {
    "atlas": { "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 },
    "sprites": [{ "sprite": 5, "worldSize": [6.0, 9.0] }],
    "objects": [
      { "s": 30.0, "lateral": 4.0, "sprite": 5, "elevationM": 0.5, "scale": 2.0, "rotationDeg": 45.0, "rotationOrigin": [0.5, 0.5] },
      { "s": 60.0, "lateral": -3.0, "sprite": 5, "animate": { "rotationDeg": { "from": 0.0, "to": 30.0, "config": { "preset": "wobbly" } } } }
    ]
  }
}"#;

// Text-only config (engine-text-wire v2). Grid-aligned label values (qm's 1 cm grain) and a glyph whose
// UV rect is exactly {x,y,x+w,y+h}/256 — the byte-identity scope: glyph geometry is proven bit-exact via
// px-derive; label placement/animation is the SAME lossy-but-bounded grain as scenery, so a non-aligned
// value here would need a within-grain assert, not exact equality.
const TEXT_CONFIG_JSON: &str = r#"{
  "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
  "text": {
    "font": {
      "scaleW": 256.0, "scaleH": 256.0, "lineHeight": 17.0, "base": 12.0,
      "glyphs": [
        { "id": 65, "u0": 0.11328125, "v0": 0.12109375, "u1": 0.15625, "v1": 0.17578125,
          "xoffset": -1.0, "yoffset": -1.0, "width": 11.0, "height": 14.0, "xadvance": 10.0 }
      ]
    },
    "labels": [
      { "s": 40.0, "lateral": 2.0, "heightM": 2.0, "color": [1.0, 1.0, 1.0], "text": "A" }
    ]
  }
}"#;

// Atlas-cell fields config (config-wire-fields v1.1 → v1.2 field-owned atlas). Paired with a `scenery`
// block to prove the two atlases are genuinely INDEPENDENT (a `scenery` present is no longer what makes
// ATLAS-only fields valid — `fieldsAtlas`, its own declared grid, is) — ATLAS-only still means every wire
// field implies AN atlas (E5), just its own, not the shared one.
const FIELDS_CONFIG_JSON: &str = r#"{
  "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
  "scenery": {
    "atlas": { "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 },
    "sprites": [{ "sprite": 5, "worldSize": [6.0, 9.0] }],
    "objects": [ { "s": 30.0, "lateral": 4.0, "sprite": 5 } ]
  },
  "fields": [
    { "start": 0.0, "end": 80.0, "side": 2, "sprite": 3, "cellSpan": [2, 2] }
  ],
  "fieldsAtlas": { "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 }
}"#;

fn parse(json: &str) -> JsValue {
    JSON::parse(json).expect("the test JSON is valid")
}

// The REAL production font (`apps/studio/public/minecraft_fnt.json`, 95 printable-ASCII glyphs
// id 32..=126) run through the studio's actual `bmfontToGlyphTable` (`apps/studio/lib/font.ts`) —
// this file IS that function's literal output on the real BMFont, not a hand-derived stand-in.
// Every other text fixture above is a 1-2 glyph mock; `W7`'s reconstruction guard is encode-only
// and brand new, so without this, no real glyph had ever reached `write_glyph`. A false rejection
// here would silently break every production sign export while every other gate stayed green.
const REAL_FONT_JSON: &str = include_str!("fixtures/minecraft_glyph_table.json");

#[wasm_bindgen_test]
fn bytes_path_matches_js_object_path() {
    // Take the JS-object decoder's OWN output struct, round-trip it through X2, and rebuild.
    let cfg = EngineConfig::decode(&parse(CONFIG_JSON)).expect("JS-object decode succeeds");
    let bytes = encode_config(&cfg).expect("in-scope config encodes");
    let mut engine_js = Engine::new(parse(CONFIG_JSON)).expect("JS-object path builds");
    let mut engine_bytes = Engine::from_config_bytes(&bytes).expect("X2 bytes path builds");
    for &s in &[0.0_f32, 20.0, 45.0] {
        engine_js.seek(s);
        engine_bytes.seek(s);
        assert_eq!(
            engine_js.vertex_buffer(),
            engine_bytes.vertex_buffer(),
            "road geometry is byte-identical to the JS-object path at s={s}"
        );
        assert_eq!(
            engine_js.scenery_buffer(),
            engine_bytes.scenery_buffer(),
            "scenery geometry is byte-identical to the JS-object path at s={s}"
        );
    }
}

#[wasm_bindgen_test]
fn text_bytes_path_matches_js_object_path() {
    // The `text` twin of `bytes_path_matches_js_object_path` — font + label convergence, not just scenery.
    let cfg = EngineConfig::decode(&parse(TEXT_CONFIG_JSON)).expect("JS-object decode succeeds");
    let bytes = encode_config(&cfg).expect("in-scope config encodes (text is v2, no longer W4)");
    let mut engine_js = Engine::new(parse(TEXT_CONFIG_JSON)).expect("JS-object path builds");
    let mut engine_bytes = Engine::from_config_bytes(&bytes).expect("X2 bytes path builds");
    for &s in &[0.0_f32, 20.0, 45.0] {
        engine_js.seek(s);
        engine_bytes.seek(s);
        assert_eq!(
            engine_js.text_buffer(),
            engine_bytes.text_buffer(),
            "text geometry is byte-identical to the JS-object path at s={s}"
        );
        assert_eq!(
            engine_js.text_draw_ranges(),
            engine_bytes.text_draw_ranges(),
            "text draw ranges are byte-identical to the JS-object path at s={s}"
        );
    }
}

#[wasm_bindgen_test]
fn bytes_path_fields_matches_js_object_path() {
    // The `fields` twin of `bytes_path_matches_js_object_path` / `text_bytes_path_matches_js_object_path`
    // — atlas-cell field geometry + draw-range convergence, not just scenery/text.
    let cfg = EngineConfig::decode(&parse(FIELDS_CONFIG_JSON)).expect("JS-object decode succeeds");
    let bytes = encode_config(&cfg).expect("an all-atlas-cell fields config encodes");
    let mut engine_js = Engine::new(parse(FIELDS_CONFIG_JSON)).expect("JS-object path builds");
    let mut engine_bytes = Engine::from_config_bytes(&bytes).expect("X2 bytes path builds");
    for &s in &[0.0_f32, 20.0, 45.0] {
        engine_js.seek(s);
        engine_bytes.seek(s);
        // Both sides empty would make the equality below pass vacuously — pin non-empty so a
        // regression that silently stops emitting field geometry fails loud, not quiet.
        assert!(
            !engine_bytes.field_buffer().is_empty(),
            "field span [0,80) must emit real geometry at s={s}, got an empty buffer"
        );
        assert_eq!(
            engine_js.field_buffer(),
            engine_bytes.field_buffer(),
            "field geometry is byte-identical to the JS-object path at s={s}"
        );
        // `field_atlas_draw_ranges` is CACHED from the last fill — refill both before comparing.
        engine_js.fill_field_buffer();
        engine_bytes.fill_field_buffer();
        assert!(
            !engine_bytes.field_atlas_draw_ranges().is_empty(),
            "atlas-cell draw ranges must be non-empty at s={s}, got an empty vec"
        );
        assert_eq!(
            engine_js.field_atlas_draw_ranges(),
            engine_bytes.field_atlas_draw_ranges(),
            "field atlas-cell draw ranges are byte-identical to the JS-object path at s={s}"
        );
    }
}

#[wasm_bindgen_test]
fn text_encode_export_round_trips_via_the_engine() {
    // The `text` twin of `encode_export_round_trips_via_the_engine` — export→import now succeeds for text.
    let bytes = encode_config_bytes(parse(TEXT_CONFIG_JSON))
        .expect("export encodes a text-carrying config");
    let mut engine_export =
        Engine::from_config_bytes(&bytes).expect("the exported blob re-imports");
    let mut engine_js = Engine::new(parse(TEXT_CONFIG_JSON)).expect("JS-object path builds");
    for &s in &[0.0_f32, 20.0, 45.0] {
        engine_export.seek(s);
        engine_js.seek(s);
        assert_eq!(
            engine_export.text_buffer(),
            engine_js.text_buffer(),
            "export→import round-trips identical to the JS-object path at s={s}"
        );
    }
}

#[wasm_bindgen_test]
fn text_encodes_the_real_production_font() {
    // The production-data twin of `text_bytes_path_matches_js_object_path`: same convergence
    // proof, but on the real 95-glyph font instead of a mock, through the real export entry
    // point (`encode_config_bytes`, what `ExportPanel`'s Download .bin button calls).
    let config = format!(
        r#"{{ "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
          "text": {{ "font": {REAL_FONT_JSON},
            "labels": [
              {{ "s": 20.0, "lateral": 1.0, "heightM": 2.0, "color": [1.0, 1.0, 1.0], "text": "Hello, World!" }}
            ] }} }}"#
    );
    let bytes = encode_config_bytes(parse(&config)).expect(
        "the real 95-glyph production font encodes — a rejection here means W7 would break every production .bin export",
    );
    let mut engine_bytes =
        Engine::from_config_bytes(&bytes).expect("the real font's bytes re-import");
    let mut engine_js =
        Engine::new(parse(&config)).expect("JS-object path builds with the real font");
    for &s in &[0.0_f32, 20.0, 45.0] {
        engine_bytes.seek(s);
        engine_js.seek(s);
        assert_eq!(
            engine_bytes.text_buffer(),
            engine_js.text_buffer(),
            "real-font text geometry is byte-identical to the JS-object path at s={s}"
        );
        assert_eq!(
            engine_bytes.text_draw_ranges(),
            engine_js.text_draw_ranges(),
            "real-font draw ranges are byte-identical to the JS-object path at s={s}"
        );
    }
}

#[wasm_bindgen_test]
fn encode_export_round_trips_via_the_engine() {
    // The studio EXPORT seam (P3-B): encode the LIVE JS object to bytes, then re-import through the
    // engine — the result must render identically to the JS-object path (one Rust codec, both directions).
    let bytes =
        encode_config_bytes(parse(CONFIG_JSON)).expect("export encodes the JS-object config");
    let mut engine_export =
        Engine::from_config_bytes(&bytes).expect("the exported blob re-imports");
    let mut engine_js = Engine::new(parse(CONFIG_JSON)).expect("JS-object path builds");
    for &s in &[0.0_f32, 20.0, 45.0] {
        engine_export.seek(s);
        engine_js.seek(s);
        assert_eq!(
            engine_export.scenery_buffer(),
            engine_js.scenery_buffer(),
            "export→import round-trips identical to the JS-object path at s={s}"
        );
    }
}

#[wasm_bindgen_test]
fn fields_encode_export_round_trips_via_the_engine() {
    // The `fields` twin of `encode_export_round_trips_via_the_engine` / `text_encode_export_round_trips_
    // via_the_engine` — the studio EXPORT seam (`ExportPanel`'s Download .bin button) now succeeds for an
    // all-atlas-cell fields project (config-wire-fields v1.1; was blanket-refused before this RFC).
    let bytes = encode_config_bytes(parse(FIELDS_CONFIG_JSON))
        .expect("export encodes an all-atlas-cell fields config");
    let mut engine_export =
        Engine::from_config_bytes(&bytes).expect("the exported blob re-imports");
    let mut engine_js = Engine::new(parse(FIELDS_CONFIG_JSON)).expect("JS-object path builds");
    for &s in &[0.0_f32, 20.0, 45.0] {
        engine_export.seek(s);
        engine_js.seek(s);
        assert_eq!(
            engine_export.field_buffer(),
            engine_js.field_buffer(),
            "export→import round-trips identical to the JS-object path at s={s}"
        );
    }
}

#[wasm_bindgen_test]
fn encode_export_rejects_file_mode_field() {
    // ATLAS-only wire (config-wire-fields v1.1, OQ2): `text` is no longer out-of-scope as of v2
    // (engine-text-wire) — see `text_encode_export_round_trips_via_the_engine`. A FILE-mode field
    // (`sprite` absent from the JSON) still is — narrowed from "any non-empty `fields`", not lifted —
    // the studio export throws the stable code, never a silent drop.
    let with_file_mode_field = format!(
        r#"{{ "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
          "fields": [ {{ "start": 0.0, "end": 50.0, "side": 2 }} ] }}"#
    );
    let err: JsValue = encode_config_bytes(parse(&with_file_mode_field))
        .err()
        .expect("a FILE-mode field is out of wire scope")
        .into();
    let message = js_sys::Reflect::get(&err, &JsValue::from_str("message"))
        .ok()
        .and_then(|m| m.as_string())
        .unwrap_or_default();
    assert_eq!(
        message, "WIRE_UNSUPPORTED",
        "a FILE-mode field → fail-loud across the seam"
    );
}

#[wasm_bindgen_test]
fn atlas_cell_field_without_atlas_throws_field_atlas_cell() {
    // ATLAS-only (OQ2), v1.2 field-owned atlas: a `sprite`-set field span needs `fieldsAtlas` declared —
    // its OWN grid, no longer `scenery.atlas`. Exercised via the JS-OBJECT path (`Engine::new`), not the
    // wire: `encode_config` now refuses to even PRODUCE bytes missing a required `fieldsAtlas` (see
    // `encode_config_refuses_atlas_cell_fields_with_no_fields_atlas` below), so this exact invalid state
    // is unreachable over `.bin` — the JS-object constructor is the one door E5 still guards it at. Also
    // has NO `scenery` at all — proving the throw is about the missing FIELDS atlas, not a missing scenery
    // block (the two were ONE THING pre-v1.2; this fixture would have been ambiguous evidence back then).
    let fields_no_atlas = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "fields": [ { "start": 0.0, "end": 50.0, "side": 2, "sprite": 3 } ]
    }"#;
    let err: JsValue = Engine::new(parse(fields_no_atlas))
        .err()
        .expect("an atlas-cell field with no fields_atlas must throw")
        .into();
    let message = js_sys::Reflect::get(&err, &JsValue::from_str("message"))
        .ok()
        .and_then(|m| m.as_string())
        .unwrap_or_default();
    assert_eq!(
        message, "FIELD_ATLAS_CELL",
        "E5 fires over the JS-object seam for a fields-carrying config"
    );
}

#[wasm_bindgen_test]
fn atlas_cell_field_throws_even_with_scenery_present_but_no_fields_atlas() {
    // The v1.2 independence proof: the OLD architecture would have accepted this (scenery WAS the atlas
    // source); the new one must still throw, because `scenery` is no longer consulted for fields at all —
    // only `fieldsAtlas` is. A `scenery` block present but no `fieldsAtlas` declared must still fail-loud.
    let fields_with_scenery_no_fields_atlas = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": {
        "atlas": { "cols": 8, "rows": 8, "pxWidth": 1024, "pxHeight": 1024 },
        "sprites": [{ "sprite": 5, "worldSize": [6.0, 9.0] }],
        "objects": [ { "s": 30.0, "lateral": 4.0, "sprite": 5 } ]
      },
      "fields": [ { "start": 0.0, "end": 50.0, "side": 2, "sprite": 3 } ]
    }"#;
    let err: JsValue = Engine::new(parse(fields_with_scenery_no_fields_atlas))
        .err()
        .expect("scenery's atlas must NOT satisfy a field's atlas requirement")
        .into();
    let message = js_sys::Reflect::get(&err, &JsValue::from_str("message"))
        .ok()
        .and_then(|m| m.as_string())
        .unwrap_or_default();
    assert_eq!(
        message, "FIELD_ATLAS_CELL",
        "scenery.atlas is NOT a substitute for fields_atlas (the two are independent, v1.2)"
    );
}

#[wasm_bindgen_test]
fn encode_config_refuses_atlas_cell_fields_with_no_fields_atlas() {
    // The WIRE-specific half of the v1.2 story: `encode_config` refuses to produce a `.bin` at all for a
    // fields-non-empty config with no `fieldsAtlas` — the sibling of `encode_export_rejects_file_mode_field`
    // (same `WIRE_UNSUPPORTED` family, distinct string tag `"fields_atlas"` Rust-side). This is WHY the two
    // tests above can no longer reach the missing-atlas case through `.bin` — it never gets that far.
    let fields_no_atlas = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "fields": [ { "start": 0.0, "end": 50.0, "side": 2, "sprite": 3 } ]
    }"#;
    let cfg = EngineConfig::decode(&parse(fields_no_atlas)).expect("JS-object decode succeeds");
    let err = encode_config(&cfg)
        .err()
        .expect("encode must refuse a fields-carrying config with no fieldsAtlas");
    assert_eq!(
        err.code(),
        "WIRE_UNSUPPORTED",
        "the same fail-loud family as a FILE-mode field, just a different missing-piece"
    );
}

#[wasm_bindgen_test]
fn truncated_blob_throws_stable_code() {
    let cfg = EngineConfig::decode(&parse(CONFIG_JSON)).unwrap();
    let bytes = encode_config(&cfg).unwrap();
    // A truncated blob must throw a JsError carrying the SHORT STABLE code (no prose) across the seam.
    // One byte short always cuts a section; a cut between two sections would be a legal file.
    let err: JsValue = Engine::from_config_bytes(&bytes[..bytes.len() - 1])
        .err()
        .expect("a truncated blob must throw")
        .into();
    let message = js_sys::Reflect::get(&err, &JsValue::from_str("message"))
        .ok()
        .and_then(|m| m.as_string())
        .unwrap_or_default();
    assert_eq!(message, "WIRE_TRUNCATED", "the W1 code crosses the seam");
}

#[wasm_bindgen_test]
fn a_blob_whose_route_polyline_is_malformed_throws_track_empty() {
    // The 2026-11-29 review (F3): the ROUTE section carries the polyline string, and the blob is
    // untrusted — so the string can hold an over-long varint (a 14th continued chunk, which used to
    // shift by 65 and panic in a debug build). The decode must arrive as a SHORT STABLE code at the
    // seam, never a panic: fewer than 2 decodable points ⇒ `TRACK_EMPTY`, the same code an empty route
    // already raises (errors.ts: "fewer than 2 points, or its text is cut short").
    let cfg = EngineConfig {
        polyline: "_".repeat(14) + "p?",
        elevation: None,
        fields: Vec::new(),
        fields_atlas: None,
        lane_spans: Vec::new(),
        scenery: None,
        text: None,
    };
    let bytes = encode_config(&cfg).expect("a config of a malformed polyline still encodes (the wire is structural)");
    let err: JsValue = Engine::from_config_bytes(&bytes)
        .err()
        .expect("fewer than 2 decodable points must throw")
        .into();
    let message = js_sys::Reflect::get(&err, &JsValue::from_str("message"))
        .ok()
        .and_then(|m| m.as_string())
        .unwrap_or_default();
    assert_eq!(message, "TRACK_EMPTY", "the malformed route reaches the seam as TRACK_EMPTY");
}

#[wasm_bindgen_test]
fn hostile_origin_byte_throws_scenery_origin_across_seam() {
    // config-wire-rotation-origin (v4): `config_wire::decode` does NOT range-check a decoded origin (the
    // native `wire_hostile_origin_byte_passes_through_decode_unvalidated` proves that in isolation) — this
    // is the wasm-seam proof that `Engine::from_config_bytes`'s downstream `from_parts` DOES catch it, via
    // the EXISTING `SceneryError::Origin` (no new WireError variant needed). Mirrors
    // `atlas_cell_field_without_atlas_throws_field_atlas_cell`'s shape for a different validator.
    let origin_json = r#"{
      "polyline": "_p~iF~ps|U_ulLnnqC_mqNvxq`@",
      "scenery": {
        "atlas": { "cols": 1, "rows": 1, "pxWidth": 1, "pxHeight": 1 },
        "sprites": [{ "sprite": 0, "worldSize": [1.0, 1.0] }],
        "objects": [ { "s": 30.0, "lateral": 0.0, "sprite": 0, "rotationOrigin": [1.0, 1.0] } ]
      }
    }"#;
    let cfg = EngineConfig::decode(&parse(origin_json)).expect("JS-object decode succeeds");
    let mut bytes = encode_config(&cfg).expect("in-scope config encodes");
    // SCENERY is the last section, and this object has no animate/oscillate/shape/elevation/scale/
    // rotation/pitch/roll, so its two origin bytes end the blob (the offset the native test verifies).
    let origin_byte_index = bytes.len() - 2;
    assert_eq!(
        bytes[origin_byte_index], 254,
        "sanity: this is really the originX byte (1.0 * 254 = 254)"
    );
    bytes[origin_byte_index] = 255; // hostile: out of the valid u8 range this format ever emits
    let err: JsValue = Engine::from_config_bytes(&bytes)
        .err()
        .expect("an out-of-[0,1] decoded origin must throw at construction")
        .into();
    let message = js_sys::Reflect::get(&err, &JsValue::from_str("message"))
        .ok()
        .and_then(|m| m.as_string())
        .unwrap_or_default();
    assert_eq!(
        message, "SCENERY_ORIGIN",
        "the EXISTING O11 code catches it downstream — no new WireError variant"
    );
}
