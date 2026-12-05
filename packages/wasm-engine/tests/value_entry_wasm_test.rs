//! The JS entry of the value block (lib-value-entry Phase 1), in node (`bun run test:wasm`): the
//! real `Float32Array` view, the commit, and what lands. `placed_test.rs` writes the staging block
//! through its field; here a typed array writes it, the way a page does. Runs in BOTH build flavors
//! (`test:wasm` runs the file twice), which is the proof that the entry is on the lean surface too.

#![cfg(target_arch = "wasm32")]

use wasm_bindgen_test::*;
use wasm_engine::consts::{CAMERA_HEIGHT, VALUES_CAMERA_SLOTS};
use wasm_engine::{
    AtlasGrid, Engine, EngineTestExt, PlacedObject, RouteInput, SCENERY_FLOATS_PER_VERTEX, SceneryAsset,
    SceneryConfig,
};

const POLYLINE: &str = "_p~iF~ps|U_ulLnnqC_mqNvxq`@";

/// One asset (cell 1) and one placed card bound to it, over the canonical polyline — built through
/// the production door (`from_parts`), so `install_layers` sizes the block exactly as a page's is.
fn placed_engine() -> Engine {
    Engine::from_parts(
        &RouteInput::from_polyline(POLYLINE, None),
        Vec::new(),
        None,
        Vec::new(),
        Some(SceneryConfig {
            atlas: AtlasGrid {
                cols: 2,
                rows: 2,
                px_width: 64,
                px_height: 64,
            },
            sprites: vec![],
            objects: vec![],
            assets: vec![SceneryAsset {
                cell: 1,
                cell_span: [1, 1],
            }],
            placed: vec![PlacedObject { asset: 0 }],
        }),
        None,
        None,
    )
    .expect("the placed engine builds")
}

/// The view IS the staging block: its whole length, at the default seat; a write through it lands in
/// the block. One frame written slot by slot commits, and Rust reads back the live block, the card
/// and the seat. A bad value written the same way rejects the frame and moves nothing.
#[wasm_bindgen_test]
fn the_view_is_the_staging_block_and_the_commit_lands_it() {
    let mut engine = placed_engine();
    let len = engine.value_block_len();
    assert_eq!(len, 2 + 2 + 9, "2 camera slots + 1 asset × 2 + 1 record × 9");

    let view = engine.value_view();
    let offset = view.byte_offset(); // the allocation the first frame's view aliases
    assert_eq!(view.length() as usize, len, "the view spans the staging block");
    assert_eq!(view.get_index(0), 0.0, "the default x");
    assert_eq!(view.get_index(1), CAMERA_HEIGHT, "the default y");
    view.set_index(2, 6.0);
    assert_eq!(engine.staging[2], 6.0, "a write through the view is a write to the block");

    // A frame, as a page's gather writes it: the seat (1.5, 3), a 6×3 card, the card's record
    // 30 m ahead of the player along the road's tangent (inside the camera-depth window), with the
    // default pivot at the record's end.
    let ahead = engine.sample(0.0);
    let record = [
        ahead.center.x + ahead.tangent_x() * 30.0,
        ahead.center.y,
        ahead.center.z + ahead.tangent_z() * 30.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.5,
        0.0,
    ];
    let frame = [1.5, 3.0, 6.0, 3.0, record[0], record[1], record[2], 0.0, 0.0, 0.0, 1.0, 0.5, 0.0];
    for (i, value) in frame.iter().enumerate() {
        view.set_index(i as u32, *value);
    }
    assert_eq!(engine.commit_value_block(), -1, "a good frame commits");

    // Read back through Rust: the live block holds the frame, the card draws, the camera took the
    // seat the frame named — the same basis `set_camera_offset(1.5, 3.0)` gives a twin.
    assert_eq!(engine.values, frame);
    engine.seek(0.0);
    assert_eq!(
        engine.scenery_buffer().len(),
        4 * SCENERY_FLOATS_PER_VERTEX as usize,
        "the committed card draws"
    );
    let mut twin = placed_engine();
    twin.set_camera_offset(1.5, 3.0);
    assert_eq!(engine.camera_basis(), twin.camera_basis());
    let seat = engine.camera_basis();

    // The next frame's view (a page takes a new one each frame) is the SAME allocation: the commit
    // moved nothing. A NaN at slot 4 rejects this frame — slot 4, the live block and the seat stay.
    let view = engine.value_view();
    assert_eq!(view.byte_offset(), offset, "the commit moved the staging block");
    view.set_index(4, f32::NAN);
    assert_eq!(engine.commit_value_block(), 4, "slot 4 is the record's x");
    assert_eq!(engine.values, frame, "the live block is the last good frame's");
    assert_eq!(engine.camera_basis(), seat, "so is the seat");
}

/// A track with no scenery and no text hands JS the two camera slots alone, at the default seat;
/// committed untouched, the frame is legal and the camera does not move.
#[wasm_bindgen_test]
fn a_bare_track_hands_js_the_two_camera_slots() {
    let mut engine = Engine::from_parts(
        &RouteInput::from_polyline(POLYLINE, None),
        Vec::new(),
        None,
        Vec::new(),
        None,
        None,
        None,
    )
        .expect("a road alone builds");
    let view = engine.value_view();
    assert_eq!(view.length() as usize, VALUES_CAMERA_SLOTS);
    assert_eq!(view.get_index(0), 0.0);
    assert_eq!(view.get_index(1), CAMERA_HEIGHT);
    let seat = engine.camera_basis();
    assert_eq!(engine.commit_value_block(), -1, "the untouched view is a legal frame");
    assert_eq!(engine.camera_basis(), seat, "at the seat it started from");
}

/// The camera scratch (frame-static-memory): `fill_camera` writes six floats, `camera_ptr` says where, and
/// `wasm_memory().buffer` is the memory that address is in. A view built once from those three reads each
/// later frame's camera, because the address does not move. The values are `camera_basis`'s, bit for bit.
#[wasm_bindgen_test]
fn the_camera_scratch_is_a_view_over_the_modules_memory() {
    let mut engine = placed_engine();
    let memory = engine.wasm_memory();
    let view = js_sys::Float32Array::new_with_byte_offset_and_length(&memory.buffer(), engine.camera_ptr(), 6);
    let mut seen = Vec::new();
    for position in [0.0_f32, 10.0, 40.0] {
        engine.seek(position);
        engine.fill_camera();
        assert_eq!(view.to_vec(), engine.camera_basis(), "the view reads the camera at s={position}");
        seen.push(view.to_vec());
    }
    assert_ne!(seen[0], seen[2], "the camera moved, so the view is not a stale copy");
}
