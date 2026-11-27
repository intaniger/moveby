//! What a track answers for a layer it does not have. The baseline gate's two tracks both declare a field
//! and scenery, so the gate never sees an absent one. Written before `lib-core-and-layers` made each of
//! these layers an `Option`, with the values the one-struct engine gave. The JS side of the same facts is
//! in `absent_layer_wasm_test.rs`.

#![cfg(not(target_arch = "wasm32"))]

use wasm_engine::{Engine, EngineTestExt};

#[test]
fn an_absent_field_scenery_and_text_need_no_store_and_emit_nothing() {
    let mut engine = Engine::demo(); // the road alone
    engine.update(1.0); // with no scenery there is no time animation to arm …
    engine.seek(40.0); // … or to reconcile

    assert_eq!(engine.max_field_draw_bytes(), 0);
    assert_eq!(engine.max_scenery_draw_bytes(), 0);
    assert_eq!(engine.max_text_draw_bytes(), 0);

    assert_eq!(engine.fill_field_buffer(), 0);
    assert_eq!(engine.fill_scenery_buffer(), 0);
    assert_eq!(engine.fill_text_buffer(), 0);

    assert!(engine.field_buffer().is_empty());
    assert!(engine.scenery_buffer().is_empty());
    assert!(engine.text_buffer().is_empty());

    assert!(engine.field_draw_ranges().is_empty());
    assert!(engine.field_atlas_draw_ranges().is_empty());
    assert!(engine.text_draw_ranges().is_empty());

    assert!(
        engine.fill_vertex_buffer() > 0,
        "the road is there, so the zeros above are about the absent layers"
    );
}
