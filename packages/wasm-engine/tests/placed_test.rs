//! Cargo-tests the placed-card path (lib-world-objects Phase 2) behind the pure `scenery_buffer()`
//! seam: the conversion that proves equality (road-frame card ↔ placed record, including the pivot
//! term), the clockwise yaw sign (decision 34), the `SCENE_VALUE` rules (decisions 36 + 60, applied
//! all-or-nothing), drawing past the track's end (Q30 (a)), and the one merged back-to-front sort
//! (Decision 4). The riskiest geometry is verified here, not in GL (Core Principle 1).

use std::f32::consts as math;
use wasm_engine::camera::Camera;
use wasm_engine::consts::{CAMERA_DEPTH, CAMERA_HEIGHT, NEAR_PLANE, VALUES_CAMERA_SLOTS};
use wasm_engine::test_ext::world_from_road;
use wasm_engine::vec::Vec3;
use wasm_engine::{
    AtlasGrid, Engine, EngineTestExt, PlacedObject, RouteInput, RouteSegment,
    SCENERY_FLOATS_PER_VERTEX, SceneryAsset, SceneryConfig, SceneryObject, Sprite,
    VERTS_PER_QUAD_INDEXED,
};

const STRIDE: usize = SCENERY_FLOATS_PER_VERTEX;

/// The mock atlas the fixtures share (the `scenery_test` twin): a 2×2 / 64² sheet ⇒ 32-texel cells.
const MOCK_ATLAS: AtlasGrid = AtlasGrid {
    cols: 2,
    rows: 2,
    px_width: 64,
    px_height: 64,
};

/// One road-frame object with no animation (the conversion's input), its sprite beside it.
fn static_object(s: f32, lateral: f32, origin: [f32; 2]) -> (SceneryObject, Sprite) {
    (
        SceneryObject {
            s,
            lateral,
            sprite: 1,
            elevation_m: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
            rotation_origin: origin,
        },
        Sprite {
            sprite: 1,
            world_size: [6.0, 3.0],
            cell_span: [1, 1],
        },
    )
}

/// A placed-only engine over the MOCK track: one asset (cell 1), one placed card bound to it. The
/// caller writes the block per frame, the card's pivot included (scene-wasm-handoff, decision 75).
fn placed_engine() -> Engine {
    Engine::demo_with_scenery(SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![],
        objects: vec![],
        assets: vec![SceneryAsset {
            cell: 1,
            cell_span: [1, 1],
        }],
        placed: vec![PlacedObject { asset: 0 }],
    })
    .expect("the placed MOCK engine builds")
}

/// A placed-only engine over a 400 m straight, built with `view` metres of view distance — the
/// far-bound tests' engine. A straight keeps the camera's forward axis trivial: a foot at
/// `eye + forward · d` has cz exactly `d`.
fn placed_engine_with_view(view: f32) -> Engine {
    Engine::from_parts(
        &RouteInput::Segments(vec![RouteSegment {
            length: 400.0,
            turn: 0.0,
            rise: 0.0,
        }]),
        Vec::new(),
        None,
        Vec::new(),
        Some(SceneryConfig {
            atlas: MOCK_ATLAS,
            sprites: vec![],
            objects: vec![],
            assets: vec![SceneryAsset {
                cell: 1,
                cell_span: [1, 1],
            }],
            placed: vec![PlacedObject { asset: 0 }],
        }),
        None,
        Some(view),
    )
    .expect("the placed straight engine builds")
}

/// The block for one asset + one placed card:
/// `[camera 0, CAMERA_HEIGHT][width, height][x, y, z, yaw, pitch, roll, scale, origin_x, origin_y]`
/// (Decision 7's order; the record is 9 `f32`, decision 75). The camera slots carry the DEFAULT
/// seat: a block now seats the camera from its first two slots (lib-value-entry, decision 62), so
/// `0, 0` here would drop the eye onto the road surface.
fn one_card_block(size: [f32; 2], record: [f32; 9]) -> Vec<f32> {
    let mut block = vec![0.0, CAMERA_HEIGHT, size[0], size[1]];
    block.extend_from_slice(&record);
    block
}

/// The road-frame twin's engine: one road object + its sprite, nothing else.
fn road_engine(object: &SceneryObject, sprite: &Sprite) -> Engine {
    Engine::demo_with_scenery(SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![*sprite],
        objects: vec![object.clone()],
        assets: vec![],
        placed: vec![],
    })
    .expect("the road MOCK engine builds")
}

fn corner(quads: &[f32], k: usize) -> Vec3 {
    let base = k * STRIDE;
    Vec3 {
        x: quads[base],
        y: quads[base + 1],
        z: quads[base + 2],
    }
}

fn uv_of(quads: &[f32], k: usize) -> (f32, f32) {
    (quads[k * STRIDE + 3], quads[k * STRIDE + 4])
}

/// `Camera::project`'s exact math (camera.rs), re-derived in the test — the tests/ seam re-derives
/// NDC via the same three dot products; aspect = 1.0 (the test baseline).
fn ndc(cam: &Camera, world: Vec3) -> (f32, f32) {
    let ray = world.sub(cam.pos);
    let right = Vec3 {
        x: cam.forward.z,
        y: 0.0,
        z: -cam.forward.x,
    };
    let scale = CAMERA_DEPTH / ray.dot(cam.forward);
    (scale * ray.dot(right), scale * ray.y)
}

/// The largest NDC gap between two one-quad buffers, corner by corner (x and y).
fn max_ndc_gap(a: &[f32], b: &[f32], cam: &Camera) -> f32 {
    let mut gap = 0.0_f32;
    for k in 0..4 {
        let (anx, any) = ndc(cam, corner(a, k));
        let (bnx, bny) = ndc(cam, corner(b, k));
        gap = gap.max((anx - bnx).abs()).max((any - bny).abs());
    }
    gap
}

/// The conversion proves equality: for every static object of the real `track.bin`, the converted
/// placed record draws the SAME 4 corners as the road-frame card (within 1e-4 NDC), at 20 frames.
#[test]
fn placed_object_matches_road_object() {
    let cfg = wasm_engine::decode_config(include_bytes!("fixtures/track.bin")).expect("track.bin decodes");
    let config = cfg.scenery.clone().expect("track.bin declares scenery");
    let build = |scenery: SceneryConfig| {
        Engine::from_parts(
            &cfg.route,
            Vec::new(),
            None,
            Vec::new(),
            Some(scenery),
            None,
            None,
        )
        .expect("the single-card engine builds")
    };
    let track_length = build(SceneryConfig {
        atlas: config.atlas,
        sprites: vec![],
        objects: vec![],
        assets: vec![],
        placed: vec![],
    })
    .track_length();
    let static_objects: Vec<&SceneryObject> = config
        .objects
        .iter()
        .collect();
    assert!(
        !static_objects.is_empty(),
        "the fixture must carry static objects for the sweep to compare anything"
    );

    let mut compared_frames = 0;
    for object in &static_objects {
        if object.scale == 0.0 {
            continue; // hidden on both paths — nothing to compare
        }
        let sprite = config
            .sprites
            .iter()
            .find(|s| s.sprite == object.sprite)
            .expect("O3: the object's sprite is declared");
        // The road twin: the object ALONE, so the quad (when admitted) is attributable.
        let mut road = build(SceneryConfig {
            atlas: config.atlas,
            sprites: vec![*sprite],
            objects: vec![(*object).clone()],
            assets: vec![],
            placed: vec![],
        });
        // The placed twin: the object's sprite becomes its asset, with `world_size` as fixed
        // width/height; the static row keeps the object's origin.
        let mut placed = build(SceneryConfig {
            atlas: config.atlas,
            sprites: vec![],
            objects: vec![],
            assets: vec![SceneryAsset {
                cell: sprite.sprite,
                cell_span: sprite.cell_span,
            }],
            placed: vec![PlacedObject { asset: 0 }],
        });
        let lp = road.sample(object.s);
        let record = world_from_road(object, sprite.world_size, &lp);
        placed
            .set_value_block(&one_card_block(sprite.world_size, record))
            .expect("the converted record passes the value check");

        for k in 0..20 {
            let position = (k as f32 + 0.5) * track_length / 20.0;
            road.seek(position);
            placed.seek(position);
            let road_quads = road.scenery_buffer();
            let placed_quads = placed.scenery_buffer();
            // Admission is per-path by design: a road card the `s` window dropped has no road twin to
            // compare (the placed path has no `s` window). The claim is:
            // WHERE BOTH draw, the cards agree.
            if road_quads.len() != 4 * STRIDE || placed_quads.len() != 4 * STRIDE {
                continue;
            }
            let cam = Camera::at(&road.sample(position), 0.0, CAMERA_HEIGHT);
            let gap = max_ndc_gap(&road_quads, &placed_quads, &cam);
            assert!(
                gap < 1e-4,
                "object at s = {} (origin {:?}): the converted card moved {gap:.3e} NDC at position {position}",
                object.s,
                object.rotation_origin,
            );
            for corner_index in 0..4 {
                assert_eq!(
                    uv_of(&road_quads, corner_index),
                    uv_of(&placed_quads, corner_index),
                    "the asset's UV must be the sprite's"
                );
            }
            compared_frames += 1;
        }
    }
    assert!(
        compared_frames > 0,
        "the sweep must compare at least one admitted (object, position) pair"
    );
}

/// The pivot term keeps the card's PIVOT in place: with `originX` at an edge and a heading ≠ 0 (the
/// κ = +0.05 arc turns ~86°), the converted card lands exactly on the road-frame card — and the
/// UNCORRECTED record (the term dropped) moves it by metres, which is what the term exists to stop.
#[test]
fn placed_pivot_keeps_the_road_card_in_place() {
    let (object, sprite) = static_object(60.0, 2.0, [1.0, 0.0]); // pivot at the card's right edge
    let mut road = road_engine(&object, &sprite);
    let lp = road.sample(object.s);
    // The pivot reaches the engine through the BLOCK (decision 75): the record's last two values.
    let record = world_from_road(&object, sprite.world_size, &lp);
    assert_eq!(&record[7..], &[1.0, 0.0], "the record carries the object's pivot");
    let mut placed = placed_engine();
    placed
        .set_value_block(&one_card_block(sprite.world_size, record))
        .expect("the corrected record passes the value check");

    road.seek(45.0); // the player 15 m back down the arc: the card ahead, both paths admit it
    placed.seek(45.0);
    let road_quads = road.scenery_buffer();
    let placed_quads = placed.scenery_buffer();
    assert_eq!(road_quads.len(), 4 * STRIDE, "the road card is admitted");
    assert_eq!(placed_quads.len(), 4 * STRIDE, "so is the converted card");
    let cam = Camera::at(&road.sample(45.0), 0.0, CAMERA_HEIGHT);
    let gap = max_ndc_gap(&road_quads, &placed_quads, &cam);
    assert!(
        gap < 1e-4,
        "the converted card moved {gap:.3e} NDC — the pivot term failed to hold the pivot"
    );

    // The mutation-killed half: the SAME record with the pivot term dropped (the draft RFC's
    // formula) must move the card in WORLD metres — measured here corner by corner, since a 1.5 m
    // sideways shift at depth can read small in NDC but is never under half a metre in world.
    let px = (object.rotation_origin[0] - 0.5) * sprite.world_size[0] * object.scale;
    let (normal_x, normal_z) = (lp.right_x(), lp.right_z());
    let mut uncorrected = record;
    uncorrected[0] -= px * (normal_x - 1.0);
    uncorrected[2] -= px * normal_z;
    placed
        .set_value_block(&one_card_block(sprite.world_size, uncorrected))
        .expect("the uncorrected record is still well-formed");
    let moved = placed.scenery_buffer();
    assert_eq!(moved.len(), 4 * STRIDE, "the moved card still draws");
    let mut moved_m = 0.0_f32;
    for k in 0..4 {
        let r = corner(&road_quads, k);
        let m = corner(&moved, k);
        moved_m = moved_m
            .max((r.x - m.x).abs())
            .max((r.y - m.y).abs())
            .max((r.z - m.z).abs());
    }
    assert!(
        moved_m > 0.5,
        "dropping the pivot term must move the card — the corners moved only {moved_m:.3} m"
    );
}

/// Decision 34: a placed card at yaw +π/2 faces +X — its corners' plane is ⟂ X and its normal
/// points down +X. The control at yaw 0 faces +Z (decision 20's rest orientation). The card stands
/// 30 m ahead of the player at seek 0 — inside the camera-depth window (a card at cz > 160 m is
/// legitimately culled, Decision 5).
#[test]
fn placed_yaw_turns_the_card() {
    let mut engine = placed_engine();
    // The record is `x, y, z, yaw, pitch, roll, scale, origin_x, origin_y`; 30 m down +Z of the
    // seek-0 camera, the default pivot.
    let record = [0.0, 0.0, 30.0, math::FRAC_PI_2, 0.0, 0.0, 1.0, 0.5, 0.0];
    engine
        .set_value_block(&one_card_block([6.0, 3.0], record))
        .expect("the record passes the value check");
    engine.seek(0.0);
    let quads = engine.scenery_buffer();
    assert_eq!(quads.len(), 4 * STRIDE, "the card draws wherever it stands");

    // The card plane: all four corners share x ≈ 0 (⟂ X), and the winding (bl→br × bl→tl)
    // points down +X — the facing decision 34 names.
    for k in 0..4 {
        let c = corner(&quads, k);
        assert!(
            c.x.abs() < 1e-4,
            "a +π/2 card lies in a plane ⟂ X; corner {k} drifted to x = {}",
            c.x
        );
    }
    let (bl, br, tl) = (corner(&quads, 0), corner(&quads, 1), corner(&quads, 2));
    let across = br.sub(bl);
    let up = tl.sub(bl);
    let normal = Vec3 {
        x: across.y * up.z - across.z * up.y,
        y: across.z * up.x - across.x * up.z,
        z: across.x * up.y - across.y * up.x,
    };
    assert!(normal.x > 0.0, "the +π/2 card's normal faces +X");

    // The control: yaw 0 faces +Z (the card spans X, its plane ⟂ Z, normal down +Z).
    let mut engine = placed_engine();
    let record = [0.0, 0.0, 30.0, 0.0, 0.0, 0.0, 1.0, 0.5, 0.0];
    engine
        .set_value_block(&one_card_block([6.0, 3.0], record))
        .expect("the record passes the value check");
    engine.seek(0.0);
    let quads = engine.scenery_buffer();
    assert_eq!(quads.len(), 4 * STRIDE);
    for k in 0..4 {
        let c = corner(&quads, k);
        assert!(
            (c.z - 30.0).abs() < 1e-4,
            "a yaw-0 card lies in a plane ⟂ Z; corner {k} drifted to z = {}",
            c.z
        );
    }
}

/// Decisions 36 + 60: a value that is not finite, an asset size below 0, a `scale` below 0, and a
/// block of the wrong length each fail loud with `SCENE_VALUE`'s index — and a rejected block writes
/// NOTHING, so the next draw never mixes two frames' values. A size of 0 and a `scale` of 0 are
/// legal and hide the card.
#[test]
fn a_bad_value_fails_loud() {
    let (object, sprite) = static_object(60.0, 2.0, [0.5, 0.0]);
    let mut engine = placed_engine();
    let len = engine.value_block_len();
    assert_eq!(len, 2 + 2 + 9, "2 camera slots + 1 asset × 2 + 1 record × 9");

    // A good block draws one card; this is the frame a rejected block must leave untouched.
    let lp = engine.sample(object.s);
    let record = world_from_road(&object, sprite.world_size, &lp);
    let good = one_card_block(sprite.world_size, record);
    engine.set_value_block(&good).expect("the good block passes");
    engine.seek(45.0);
    assert_eq!(engine.scenery_buffer().len(), 4 * STRIDE);

    // NaN x (the record's first value) — the index is the BLOCK index: 2 camera + 2 asset + 0.
    let mut nan_x = good.clone();
    nan_x[4] = f32::NAN;
    assert_eq!(engine.set_value_block(&nan_x), Err(4));
    // An asset size below 0 — block index 2 (the width slot).
    let mut negative_size = good.clone();
    negative_size[2] = -1.0;
    assert_eq!(engine.set_value_block(&negative_size), Err(2));
    // A `scale` below 0 — block index 2 + 2 + 6 = 10.
    let mut negative_scale = good.clone();
    negative_scale[10] = -0.5;
    assert_eq!(engine.set_value_block(&negative_scale), Err(10));
    // A wrong length — the index is the EXPECTED length, and nothing is written.
    assert_eq!(engine.set_value_block(&good[..len - 1]), Err(len));
    assert_eq!(engine.set_value_block(&[0.0; 12]), Err(len));

    // Every rejection above left the good frame untouched: the draw is still exactly the good card —
    // a fresh engine over the SAME good block emits the identical buffer.
    let mut fresh = placed_engine();
    fresh.set_value_block(&good).expect("the good block passes");
    fresh.seek(45.0);
    assert_eq!(engine.scenery_buffer(), fresh.scenery_buffer());
}

/// Decision 75: the pivot's bound moved from construction to the frame. A pivot part outside 0..=1
/// is `SCENE_VALUE` at its own slot — never clamped — and the rejected block writes nothing, like
/// every other bad value.
#[test]
fn a_pivot_off_the_card_fails_loud_at_its_slot() {
    let (object, sprite) = static_object(60.0, 2.0, [0.5, 0.0]);
    let mut engine = placed_engine();
    let lp = engine.sample(object.s);
    let good = one_card_block(sprite.world_size, world_from_road(&object, sprite.world_size, &lp));
    assert_eq!(engine.set_value_block(&good), Ok(()));
    engine.seek(45.0);
    let frame = engine.scenery_buffer();

    // The block index of `origin_x` and of `origin_y`: 2 camera + 2 asset + the record's 7th, 8th.
    for (k, value) in [(11, 1.5), (11, -0.25), (12, f32::NAN), (12, 2.0)] {
        let mut bad = good.clone();
        bad[k] = value;
        assert_eq!(engine.set_value_block(&bad), Err(k), "slot {k} holds {value}");
    }
    // The edges 0 and 1 are ON the card: both pass.
    for (k, value) in [(11, 0.0), (11, 1.0), (12, 0.0), (12, 1.0)] {
        let mut edge = good.clone();
        edge[k] = value;
        assert_eq!(engine.set_value_block(&edge), Ok(()), "slot {k} holds {value}");
    }
    engine.set_value_block(&good).expect("the good block passes again");
    engine.seek(45.0);
    assert_eq!(engine.scenery_buffer(), frame, "no bad block reached the draw");
}

/// Decision 75: the pivot is a value of EACH FRAME. One engine, one record, and `origin_x` 0 then
/// 1: the ROTATED card turns about a different point each frame, so the two buffers differ — while
/// the UNROTATED card does not move (the pivot moves only a rotated card, `emit_card`).
#[test]
fn a_pivot_in_the_block_moves_the_next_frame() {
    let rotated = [12.0, 0.0, 60.0, math::FRAC_PI_2, 0.0, 0.0, 1.0, 0.0, 0.0]; // yaw π/2, pivot at the left edge
    let mut engine = placed_engine();
    engine
        .set_value_block(&one_card_block([6.0, 3.0], rotated))
        .expect("the record passes the value check");
    engine.seek(45.0);
    let left_edge = engine.scenery_buffer();
    assert_eq!(left_edge.len(), 4 * STRIDE, "the rotated card draws");

    // The same record with the pivot at the RIGHT edge: only the block's slot 11 changes.
    let mut right_edge = one_card_block([6.0, 3.0], rotated);
    right_edge[11] = 1.0;
    engine
        .set_value_block(&right_edge)
        .expect("the record passes the value check");
    let moved = engine.scenery_buffer();
    assert_eq!(moved.len(), 4 * STRIDE, "the card still draws");
    assert_ne!(
        left_edge, moved,
        "a pivot of 0 and a pivot of 1 turn the rotated card about two different points"
    );

    // The control: at yaw 0 the pivot cannot move the card, so the two buffers are equal.
    let upright = [12.0, 0.0, 60.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let upright_frame = |origin_x: f32| {
        let mut engine = placed_engine();
        let mut block = one_card_block([6.0, 3.0], upright);
        block[11] = origin_x;
        engine.set_value_block(&block).expect("the record passes the value check");
        engine.seek(45.0);
        engine.scenery_buffer()
    };
    assert_eq!(upright_frame(0.0), upright_frame(1.0));
}

/// Q30 (a): the player past the track's end — the road-frame part draws nothing (no `s` window) and
/// the placed card ahead STILL draws from its values.
#[test]
fn placed_object_draws_past_the_track_end() {
    let mut engine = placed_engine();
    let end = engine.track_length();
    let lp_end = engine.sample(end);
    // A finish arch 30 m beyond the route's last sample, along its tangent.
    let record = [
        lp_end.center.x + lp_end.tangent_x() * 30.0,
        lp_end.center.y,
        lp_end.center.z + lp_end.tangent_z() * 30.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.5,
        0.0,
    ];
    engine
        .set_value_block(&one_card_block([6.0, 3.0], record))
        .expect("the record passes the value check");
    engine.seek(end); // w_hi = min(w_lo + the view distance, track_end) ≤ w_lo ⇒ no road window
    let quads = engine.scenery_buffer();
    assert_eq!(
        quads.len(),
        4 * STRIDE,
        "the placed card must draw past the track's end"
    );
}

/// The view distance is the engine's far bound (view-distance.md): a card at the gacha defect's
/// peak depth — cz 170.4 m, the capsule_2 number today's 160.25 m bound drops mid-flight —
/// draws on an engine built with 200 m. The card sits ON the camera's forward axis, so its camera
/// depth IS the distance.
#[test]
fn placed_card_draws_at_170_m() {
    const VIEW: f32 = 200.0;
    const DEPTH: f32 = 170.4;
    let mut engine = placed_engine_with_view(VIEW);
    // Setup guard: the depth the card sits at is inside THIS engine's bound — the test proves the
    // bound moved, not that the card is magic.
    assert!(
        (NEAR_PLANE..=NEAR_PLANE + VIEW).contains(&DEPTH),
        "setup must place the card inside the {VIEW} m bound"
    );
    let cam = engine.camera_basis();
    let [px, py, pz, fx, fy, fz] = cam[..] else {
        unreachable!("camera_basis is six floats")
    };
    let record = [
        px + fx * DEPTH,
        py + fy * DEPTH,
        pz + fz * DEPTH,
        0.0,
        0.0,
        0.0,
        1.0,
        0.5,
        0.0,
    ];
    engine
        .set_value_block(&one_card_block([6.0, 3.0], record))
        .expect("the record passes the value check");
    let quads = engine.scenery_buffer();
    assert_eq!(
        quads.len(),
        4 * STRIDE,
        "a card at cz 170.4 m on a 200 m engine draws one quad"
    );
}

/// One metre past the bound — `NEAR_PLANE + view + 1` — the same card draws nothing: the far cull
/// is the engine's own value, and it fails closed (PRINCIPLES §7's twin: nothing leaks past it).
#[test]
fn placed_card_past_the_far_bound_is_dropped() {
    const VIEW: f32 = 200.0;
    let depth = NEAR_PLANE + VIEW + 1.0;
    let mut engine = placed_engine_with_view(VIEW);
    assert!(
        depth > NEAR_PLANE + VIEW,
        "setup must place the card past the {VIEW} m bound"
    );
    let cam = engine.camera_basis();
    let [px, py, pz, fx, fy, fz] = cam[..] else {
        unreachable!("camera_basis is six floats")
    };
    let record = [
        px + fx * depth,
        py + fy * depth,
        pz + fz * depth,
        0.0,
        0.0,
        0.0,
        1.0,
        0.5,
        0.0,
    ];
    engine
        .set_value_block(&one_card_block([6.0, 3.0], record))
        .expect("the record passes the value check");
    let quads = engine.scenery_buffer();
    assert_eq!(
        quads.len(),
        0,
        "a card past the 200 m bound draws nothing"
    );
}


/// The GL store holds every card a frame can draw, placed ones included (scene-wasm-handoff
/// Phase 5). The binding builds the scenery pass only when `max_scenery_draw_bytes` is not 0, so a
/// track whose cards are all placed drew no image when the store counted the road-frame objects only.
#[test]
fn the_store_counts_placed_objects() {
    let (object, sprite) = static_object(40.0, 2.0, [0.5, 0.0]);
    let quad_bytes = VERTS_PER_QUAD_INDEXED * STRIDE * 4;
    let placed_only = placed_engine();
    assert_eq!(
        placed_only.max_scenery_draw_bytes(),
        quad_bytes,
        "one placed card"
    );
    let mixed = Engine::demo_with_scenery(SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![sprite],
        objects: vec![object],
        assets: vec![SceneryAsset {
            cell: 1,
            cell_span: [1, 1],
        }],
        placed: vec![PlacedObject { asset: 0 }, PlacedObject { asset: 0 }],
    })
    .expect("the mixed MOCK engine builds");
    assert_eq!(
        mixed.max_scenery_draw_bytes(),
        3 * quad_bytes,
        "one road card and two placed cards"
    );
}

/// Decision 4: road-frame and placed cards sort together, farthest first — the buffer's first quad
/// is the one with the larger camera depth, whichever kind it is.
#[test]
fn placed_and_road_objects_sort_together() {
    let (object, sprite) = static_object(40.0, 2.0, [0.5, 0.0]);
    let mut engine = Engine::demo_with_scenery(SceneryConfig {
        atlas: MOCK_ATLAS,
        sprites: vec![sprite],
        objects: vec![object.clone()],
        assets: vec![SceneryAsset {
            cell: 1,
            cell_span: [1, 1],
        }],
        placed: vec![PlacedObject { asset: 0 }],
    })
    .expect("the mixed MOCK engine builds");

    // The placed card stands at the road card's spot, 5 m closer to the player (along the tangent;
    // seg 0 is the MOCK track's straight, heading 0 ⇒ +Z forward).
    let lp = engine.sample(object.s);
    let record = [
        lp.center.x + lp.right_x() * object.lateral - lp.tangent_x() * 5.0,
        lp.center.y,
        lp.center.z + lp.right_z() * object.lateral - lp.tangent_z() * 5.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.5,
        0.0,
    ];
    engine
        .set_value_block(&one_card_block(sprite.world_size, record))
        .expect("the record passes the value check");
    engine.seek(20.0);
    let quads = engine.scenery_buffer();
    assert_eq!(quads.len(), 8 * STRIDE, "both cards draw");

    // On the straight, seg 0's heading is 0: each card's right axis is (1, 0, 0), exactly ⟂ the
    // camera's forward — so a quad's FIRST corner has the card foot's own camera depth. The placed
    // card was placed 5 m closer (cz ≈ 15) than the road card (cz ≈ 20), and the buffer must read
    // far → near: road card = corners 0–3, placed card = corners 4–7.
    let cam = Camera::at(&engine.sample(20.0), 0.0, CAMERA_HEIGHT);
    let road_cz = cam.depth(corner(&quads, 0));
    let placed_cz = cam.depth(corner(&quads, 4));
    assert!(
        (road_cz - 20.0).abs() < 1.0,
        "the road-frame card (cz ≈ 20) must come first in the buffer (got {road_cz})"
    );
    assert!(
        (placed_cz - 15.0).abs() < 1.0,
        "the placed card (cz ≈ 15) must come second in the buffer (got {placed_cz})"
    );
}

// ── lib-value-entry Phase 1: the staging block and its commit ────────────────────────────────────

/// Write a block the way the page does — into the staging block `value_view` is a view of — then
/// commit. The native twin of `view.set_index(i, v)` per slot +
/// `engine.commit_value_block()` (`value_entry_wasm_test.rs` runs the real view).
fn stage(engine: &mut Engine, block: &[f32]) -> i32 {
    engine.staging.copy_from_slice(block);
    engine.commit_value_block()
}

/// The two entries run one body, so the Rust tests cover what the page runs: a commit of a good
/// block lands the same frame as `set_value_block` of that block — the live block, the emitted
/// cards and the camera basis are equal. The staging block survives the commit as written.
#[test]
fn a_commit_equals_set_value_block() {
    let (object, sprite) = static_object(60.0, 2.0, [0.5, 0.0]);
    let mut committed = placed_engine();
    let mut set = placed_engine();
    let lp = set.sample(object.s);
    let good = one_card_block(sprite.world_size, world_from_road(&object, sprite.world_size, &lp));

    assert_eq!(stage(&mut committed, &good), -1, "a good block commits");
    set.set_value_block(&good).expect("the good block passes");

    assert_eq!(committed.values, good, "the commit copied the block into the live block");
    assert_eq!(committed.values, set.values);
    assert_eq!(committed.staging, good, "the staging block comes back as written");
    committed.seek(45.0);
    set.seek(45.0);
    assert_eq!(committed.scenery_buffer().len(), 4 * STRIDE, "the committed card draws");
    assert_eq!(committed.scenery_buffer(), set.scenery_buffer());
    assert_eq!(committed.camera_basis(), set.camera_basis());
}

/// All-or-nothing through the commit: a NaN at slot `k` (the record's `x`, block index 4) returns
/// `k` and leaves the live block — and so the next draw — exactly the last good frame's.
#[test]
fn a_rejected_commit_changes_nothing() {
    let (object, sprite) = static_object(60.0, 2.0, [0.5, 0.0]);
    let mut engine = placed_engine();
    let lp = engine.sample(object.s);
    let good = one_card_block(sprite.world_size, world_from_road(&object, sprite.world_size, &lp));
    assert_eq!(stage(&mut engine, &good), -1);
    engine.seek(45.0);
    let frame = engine.scenery_buffer();

    let mut nan_x = good.clone();
    nan_x[4] = f32::NAN;
    assert_eq!(stage(&mut engine, &nan_x), 4, "the fault names its slot");
    assert_eq!(engine.values, good, "the live block is the last good frame's");
    assert_eq!(engine.scenery_buffer(), frame, "so is the draw");
}

/// The camera is inside the all-or-nothing deal (decision 62): a bad camera slot rejects the WHOLE
/// frame and moves the camera not at all. `set_camera_offset`'s fail-soft silence does not reach
/// this path — the fault names slot 1.
#[test]
fn a_bad_camera_slot_rejects_the_frame_and_keeps_the_seat() {
    let (object, sprite) = static_object(60.0, 2.0, [0.5, 0.0]);
    let mut engine = placed_engine();
    let lp = engine.sample(object.s);
    let good = one_card_block(sprite.world_size, world_from_road(&object, sprite.world_size, &lp));
    assert_eq!(stage(&mut engine, &good), -1);
    let seat = engine.camera_basis();

    let mut nan_y = good.clone();
    nan_y[1] = f32::NAN;
    assert_eq!(stage(&mut engine, &nan_y), 1, "slot 1 is the camera's y");
    assert_eq!(engine.camera_basis(), seat, "the camera keeps its seat");
    assert_eq!(engine.values, good, "and the block keeps the last good frame");
}

/// A good commit seats the camera from slots 0 and 1 (decision 62): the same basis
/// `set_camera_offset(1.5, 3.0)` gives on a twin. At `s = 0` the MOCK track is the flat straight
/// (heading 0 ⇒ N = (1, 0, 0)), so the eye is `(1.5, 3.0, 0)` — 1.5 m right of, and 1 m above, the
/// default seat `(0, 2, 0)`.
#[test]
fn a_commit_seats_the_camera_from_the_block() {
    let (object, sprite) = static_object(60.0, 2.0, [0.5, 0.0]);
    let mut committed = placed_engine();
    let mut twin = placed_engine();
    let lp = committed.sample(object.s);
    let mut block = one_card_block(sprite.world_size, world_from_road(&object, sprite.world_size, &lp));
    block[0] = 1.5;
    block[1] = 3.0;

    assert_eq!(stage(&mut committed, &block), -1);
    twin.set_camera_offset(1.5, 3.0);
    assert_eq!(committed.camera_basis(), twin.camera_basis());
    let basis = committed.camera_basis();
    for (got, want, axis) in [(basis[0], 1.5, "x"), (basis[1], 3.0, "y"), (basis[2], 0.0, "z")] {
        assert!(
            (got - want).abs() < 1e-6,
            "the eye's {axis} is {got}, not the block's seat {want}"
        );
    }
}

/// A track with no scenery and no text has the two camera slots alone: the staging block is
/// `VALUES_CAMERA_SLOTS` long, starts at the default seat, and commits untouched — the camera does
/// not move, and the live block takes the seat. (The view's own length is
/// `value_entry_wasm_test.rs`'s to pin.)
#[test]
fn a_bare_track_commits_its_untouched_view() {
    let mut engine = Engine::demo();
    assert_eq!(engine.value_block_len(), VALUES_CAMERA_SLOTS);
    assert_eq!(engine.staging.len(), VALUES_CAMERA_SLOTS);
    assert_eq!(engine.staging, vec![0.0, CAMERA_HEIGHT], "the default seat");

    let seat = engine.camera_basis();
    assert_eq!(engine.commit_value_block(), -1, "the untouched view is a legal frame");
    assert_eq!(engine.camera_basis(), seat, "at the seat it started from");
    assert_eq!(engine.values, vec![0.0, CAMERA_HEIGHT]);
}
