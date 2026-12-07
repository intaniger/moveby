//! The light at the `#[wasm_bindgen]` seam (light-sources), in node (`bun run test:wasm`): `fill_lights`
//! writes the engine's scratch, and a `Float32Array` view at `lights_ptr` reads it — the way the scene
//! reads it. `light_test.rs` pins the values natively; this pins the seam in the flavors `test:wasm` runs,
//! which is the proof that the light is on the lean surface too.

#![cfg(target_arch = "wasm32")]

use wasm_bindgen_test::*;
use wasm_engine::consts::{CAMERA_HEIGHT, VALUES_CAMERA_SLOTS};
use wasm_engine::{Engine, EngineConfig, RouteInput, RouteSegment, Rows, LIGHT_FIELD_SLOTS};

/// An engine whose scene declares two lamps and nothing else, over a 400 m straight from the origin.
fn lamp_engine() -> Engine {
    let config = EngineConfig {
        route: RouteInput::Segments(vec![RouteSegment {
            length: 400.0,
            turn: 0.0,
            rise: 0.0,
        }]),
        fields: Vec::new(),
        fields_atlas: None,
        lane_spans: Vec::new(),
        scenery: None,
        text: None,
        view_distance: None,
    };
    let mut rows = Rows::default();
    rows.light(false);
    rows.light(false);
    Engine::from_config(config, rows, None).expect("the track builds")
}

/// One frame of that scene, as a page's gather writes the staging block: the default seat, an ambient
/// colour of 0.5 with the sky at full colour, then two lamp records — a lamp 30 m ahead, and one 4 m to
/// the right and 10 m ahead. Each record: `x, y, z, radius, color_r, color_g, color_b, glow, 0, 0, 0`.
const FRAME: [f32; VALUES_CAMERA_SLOTS + LIGHT_FIELD_SLOTS + 22] = [
    0.0, CAMERA_HEIGHT, //
    0.5, 0.5, 0.5, 1.0, 1.0, 1.0, //
    0.0, 5.0, 30.0, 12.0, 1.0, 0.8, 0.5, 0.0, 0.0, 0.0, 0.0, //
    4.0, 5.0, 10.0, 12.0, 1.0, 0.6, 0.3, 0.0, 0.0, 0.0, 0.0,
];

/// The uniforms the frame must give: `[ambient rgb, 1][sky rgb, 1]`, then the nearest lamp — the one
/// 10 m ahead, in the first slot — then the other, each as place, colour and aim. An empty slot would
/// hold zeros. Two lights: each array is two `vec4`.
const UNIFORMS: [f32; 8 + 24] = [
    0.5, 0.5, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0, // the colours
    4.0, 3.0, 10.0, 1.0 / 12.0, 0.0, 3.0, 30.0, 1.0 / 12.0, // place: right, up, ahead, 1 / radius
    1.0, 0.6, 0.3, 0.0, 1.0, 0.8, 0.5, 0.0, // colour
    0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, // aim: a lamp shines in all directions
];

#[wasm_bindgen_test]
fn a_view_at_lights_ptr_reads_what_fill_lights_wrote() {
    let mut engine = lamp_engine();
    assert_eq!(engine.light_count(), 2, "the seam reports the scene's lights");
    let memory = engine.wasm_memory();
    let address = engine.lights_ptr();
    assert_eq!(address % 4, 0, "f32 words: a view over the scratch is legal");
    let buffer = js_sys::ArrayBuffer::from(memory.buffer());
    assert!(address as usize + UNIFORMS.len() * 4 <= buffer.byte_length() as usize);

    // The page writes the frame through the staging view and commits it.
    let view = engine.value_view();
    for (slot, value) in FRAME.iter().enumerate() {
        view.set_index(slot as u32, *value);
    }
    assert_eq!(engine.commit_value_block(), -1, "a frame in range lands");
    engine.fill_lights();

    let lights = js_sys::Float32Array::new(&buffer).subarray(
        address / 4,
        address / 4 + UNIFORMS.len() as u32,
    );
    for (index, expected) in UNIFORMS.iter().enumerate() {
        assert_eq!(lights.get_index(index as u32), *expected, "uniform {index}");
    }
}
