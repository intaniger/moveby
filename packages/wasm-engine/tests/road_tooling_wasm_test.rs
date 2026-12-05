//! The TOOLING flavor's one export at the JS boundary (road-file, decision 79). Runs ONLY under
//! `wasm-pack test --node -- --no-default-features --features tooling`.
#![cfg(all(target_arch = "wasm32", feature = "tooling"))]

use wasm_bindgen::JsValue;
use wasm_bindgen_test::*;
use wasm_engine::encode_track_bytes;

/// The numbers of the approved example road, the grid `config_wire_test.rs` encodes it with, and no
/// sprite grid and no font (moveby-build, decision 82): the bytes did not change with the widening.
#[wasm_bindgen_test]
fn encode_track_bytes_gives_the_committed_bytes() {
    let route = [2, 0, 12000, 0, 0, 8000, 45000, 400, 20000, -30000, 0];
    let lanes = [300.0, f32::INFINITY, 3.0, 1.0, 1.0, 1.0, 1.0, 3.0, 9.0];
    let fields = [
        0.0, 250.0, 2.0, 0.0, 250.0, f32::INFINITY, 0.0, 9.0, 250.0, f32::INFINITY, 1.0, 0.0,
    ];
    let bytes = encode_track_bytes(&route, &lanes, &fields, 4, 4, 512, 512, &[], &[], None)
        .ok()
        .expect("the example road encodes");
    assert_eq!(bytes, include_bytes!("fixtures/road/example.road.bin"));

    let refused = encode_track_bytes(&[], &[], &[], 4, 4, 512, 512, &[], &[], None)
        .err()
        .expect("no route is refused");
    let message = js_sys::Reflect::get(&JsValue::from(refused), &JsValue::from_str("message"))
        .ok()
        .and_then(|message| message.as_string());
    assert_eq!(message.as_deref(), Some("WIRE_UNSUPPORTED"));
}
