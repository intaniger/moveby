//! P3 gate for the LEAN production flavor (`dist-core`, engine-build-flavors.md). Runs ONLY under
//! `wasm-pack test --node -- --no-default-features` — the `not(feature = "studio")` gate is the standing
//! proof that the lean artifact (the future `apps/resume` dependency `@repo/wasm-engine/core`) actually
//! constructs + renders + fails loud with the WHOLE authoring surface gated out: `Engine::new(JsValue)`,
//! `encode_config_bytes`, and `mod decode` do not exist here, so this file must reach the engine through
//! its ONLY production door, `Engine::from_config_bytes(&[u8])`. The pure `config_wire::encode` (an
//! unconditional codec, DCE'd from the shipped lean `.wasm` but linkable into a test) mints the fixture
//! bytes exactly as the studio exporter would — production then only ever DECODES them.
//!
//! Cross-flavor byte-identity is guaranteed BY CONSTRUCTION: the `studio` feature places `#[cfg]` only on
//! the JS-object extraction path — it never touches `from_config_bytes` or the shared `from_parts` — so the
//! lean render output is bit-for-bit the full flavor's, which `config_wire_wasm_test.rs`
//! (`from_config_bytes == Engine::new`) already pins. This file proves the lean flavor is not a stub: it
//! renders real, position-dependent geometry and rejects a hostile blob with the stable seam code.
#![cfg(all(
    target_arch = "wasm32",
    not(feature = "studio"),
    not(feature = "tooling")
))]

use wasm_bindgen::JsValue;
use wasm_bindgen_test::*;
use wasm_engine::{
    AtlasGrid, DividerPattern, Engine, EngineConfig, EngineTestExt, FLOATS_PER_VERTEX, LaneSpan,
    RouteInput, SCENERY_FLOATS_PER_VERTEX, SceneryConfig, SceneryObject, Sprite, encode_config,
};

/// A valid, render-exercising config: the canonical polyline (long enough that early-`s` objects sit in
/// the visible window), one 8×8 atlas sprite, and two objects — one at `s = 20` (in range from `s = 0`,
/// so scenery actually emits) and one further along. All fields default/valid ⇒ passes the O-table.
fn fixture() -> EngineConfig {
    let object = |s: f32, lateral: f32| SceneryObject {
        s,
        lateral,
        sprite: 0,
        elevation_m: 0.0,
        scale: 1.0,
        rotation_deg: 0.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
        rotation_origin: [0.5, 0.0],
    };
    EngineConfig {
        route: RouteInput::Polyline {
            encoded: "_p~iF~ps|U_ulLnnqC_mqNvxq`@".to_owned(),
            elevation: None,
        },
        fields: Vec::new(),
        fields_atlas: None,
        lane_spans: vec![LaneSpan {
            start: 0.0,
            end: 100.0,
            lane_count: 2,
            divider_pattern: DividerPattern::Solid,
            divider_color: [1.0, 1.0, 1.0],
            dash_on: 3.0,
            dash_gap: 9.0,
        }],
        scenery: Some(SceneryConfig {
            atlas: AtlasGrid {
                cols: 8,
                rows: 8,
                px_width: 1024,
                px_height: 1024,
            },
            sprites: vec![Sprite {
                sprite: 0,
                world_size: [6.0, 9.0],
                cell_span: [1, 1],
            }],
            objects: vec![object(20.0, 4.0), object(60.0, -3.0)],
            assets: vec![],
            placed: vec![],
        }),
        text: None,
        view_distance: None,
    }
}

/// The production door: a prebuilt `.bin` constructs an engine on the lean flavor and renders real road +
/// scenery geometry. Not a stub — buffers are non-empty, finite, stride-aligned, and position-dependent.
#[wasm_bindgen_test]
fn lean_flavor_constructs_and_renders_from_bytes() {
    let bytes = encode_config(&fixture()).expect("in-scope fixture encodes");
    let mut engine =
        Engine::from_config_bytes(&bytes).expect("the lean flavor builds from a prebuilt .bin");

    assert!(
        engine.track_length() > 0.0,
        "the track decoded to a real length"
    );

    // Road geometry: non-empty, stride-aligned, every float finite.
    engine.seek(0.0);
    let road_near = engine.vertex_buffer();
    assert!(!road_near.is_empty(), "the lean flavor emits road geometry");
    assert_eq!(
        road_near.len() % FLOATS_PER_VERTEX as usize,
        0,
        "road buffer is a whole number of {FLOATS_PER_VERTEX}-float vertices"
    );
    assert!(
        road_near.iter().all(|f| f.is_finite()),
        "no NaN/inf in road geometry"
    );

    // Scenery: the `s = 20` object is in the visible window from `s = 0`, so scenery emits — and it is a
    // whole number of scenery vertices, all finite (the shared emit path is intact under DCE).
    let scenery = engine.scenery_buffer();
    assert!(
        !scenery.is_empty(),
        "the in-range object emits scenery geometry"
    );
    assert_eq!(
        scenery.len() % SCENERY_FLOATS_PER_VERTEX as usize,
        0,
        "scenery buffer is a whole number of {SCENERY_FLOATS_PER_VERTEX}-float vertices"
    );
    assert!(
        scenery.iter().all(|f| f.is_finite()),
        "no NaN/inf in scenery geometry"
    );

    // Position-dependent: seeking down the track changes the road geometry ⇒ it is really projecting the
    // curve per position, not returning a constant stub.
    engine.seek(engine.track_length() * 0.5);
    assert_ne!(
        engine.vertex_buffer(),
        road_near,
        "road geometry tracks the player position (not a constant stub)"
    );

    // The production zero-copy seam (`seek` → fill) runs and produces a non-empty frame.
    engine.seek(0.0);
    assert!(
        engine.fill_vertex_buffer() > 0,
        "the zero-copy road fill emits floats"
    );
    assert!(
        engine.fill_scenery_buffer() > 0,
        "the zero-copy scenery fill emits floats for the in-range object"
    );
}

/// Fail-loud on the lean flavor too: a truncated blob throws the stable `WIRE_TRUNCATED` code across the
/// seam — production's untrusted-input hardening survives the DCE (the `W*` codes are not authoring code).
#[wasm_bindgen_test]
fn lean_flavor_truncated_blob_throws_stable_code() {
    let bytes = encode_config(&fixture()).expect("fixture encodes");
    // One byte short always cuts a section; a cut between two sections would be a legal file.
    let err: JsValue = Engine::from_config_bytes(&bytes[..bytes.len() - 1])
        .err()
        .expect("a truncated blob must throw, never a blank render")
        .into();
    let message = js_sys::Reflect::get(&err, &JsValue::from_str("message"))
        .ok()
        .and_then(|m| m.as_string())
        .unwrap_or_default();
    assert_eq!(
        message, "WIRE_TRUNCATED",
        "the W1 code crosses the seam on the lean flavor"
    );
}
