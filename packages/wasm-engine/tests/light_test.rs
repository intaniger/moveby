//! Cargo-tests the light layer (light-sources): its slice of the frame's value block, the rules of its
//! values, and the uniforms `fill_lights` writes from them — the colours, and each light's place,
//! colour and aim in camera space. The JS entry of the block (`commit_value_block`) and the Rust-only
//! entry (`set_value_block`) share `adopt_value_block`, so a rule pinned here is the rule the page
//! meets. The seam itself — the view at `lights_ptr` — is `light_wasm_test.rs`.

use std::f32::consts as math;
use wasm_engine::consts::{CAMERA_HEIGHT, NEAR_PLANE, VALUES_CAMERA_SLOTS};
use wasm_engine::vec::Vec3;
use wasm_engine::{
    Engine, EngineConfig, EngineTestExt, LIGHT_FIELD_SLOTS, LIGHT_RECORD_SLOTS, RouteInput,
    RouteSegment, Rows,
};

/// An engine over a route, with the layers the `rows` ask for.
fn engine_over(route: RouteInput, rows: Rows) -> Engine {
    let config = EngineConfig {
        route,
        fields: Vec::new(),
        fields_atlas: None,
        lane_spans: Vec::new(),
        scenery: None,
        text: None,
        view_distance: None,
    };
    Engine::from_config(config, rows, None).expect("the track builds")
}

/// An engine over a 400 m straight road from the origin, with the layers the `rows` ask for. On a
/// straight from the origin the camera sits at `(0, CAMERA_HEIGHT, position)` and looks along `+Z`, so
/// a world place is its camera-space place with the eye taken off `y` and `z`.
fn straight_engine(rows: Rows) -> Engine {
    engine_over(
        RouteInput::Segments(vec![RouteSegment {
            length: 400.0,
            turn: 0.0,
            rise: 0.0,
        }]),
        rows,
    )
}

mod ambient {
    use super::*;

    /// A starry night: the road dark, the sky at full colour.
    const NIGHT: [f32; LIGHT_FIELD_SLOTS] = [0.10, 0.12, 0.25, 1.0, 1.0, 1.0];

    /// The block of a scene with no other layer: the camera's two slots, then the light slice.
    fn block(parts: [f32; LIGHT_FIELD_SLOTS]) -> Vec<f32> {
        let mut values = vec![0.0, CAMERA_HEIGHT];
        values.extend_from_slice(&parts);
        values
    }

    /// An engine whose scene writes a light value and nothing else.
    fn lit() -> Engine {
        let mut rows = Rows::default();
        rows.lighting();
        straight_engine(rows)
    }

    /// `light_uniforms` after one frame of `parts` was committed.
    fn uniforms_after(parts: [f32; LIGHT_FIELD_SLOTS]) -> Vec<f32> {
        let mut engine = lit();
        engine.set_value_block(&block(parts)).expect("a frame in range is accepted");
        engine.fill_lights();
        engine.light_uniforms()
    }

    #[test]
    fn the_light_slice_ends_the_block_and_starts_at_full_light() {
        let mut engine = lit();
        // The camera's two slots, then the slice: the scene declares nothing else.
        assert_eq!(engine.value_block_len(), VALUES_CAMERA_SLOTS + LIGHT_FIELD_SLOTS);
        assert_eq!(engine.layers(), [1u8, 6]);
        // Before any commit, the live block and the staging block both hold ambient 1 and sky 1.
        assert_eq!(&engine.values[VALUES_CAMERA_SLOTS..], &[1.0; LIGHT_FIELD_SLOTS]);
        assert_eq!(&engine.staging[VALUES_CAMERA_SLOTS..], &[1.0; LIGHT_FIELD_SLOTS]);
        // So a draw before the first commit is a frame at full light, not a black one.
        engine.fill_lights();
        assert_eq!(engine.light_uniforms(), vec![1.0; 8]);
    }

    #[test]
    fn a_scene_with_no_light_value_has_no_light_layer() {
        let engine = straight_engine(Rows::default());
        assert_eq!(engine.value_block_len(), VALUES_CAMERA_SLOTS);
        assert_eq!(engine.layers(), [1u8]);
        assert_eq!(engine.light_uniforms(), Vec::<f32>::new());
        assert_eq!(engine.lights_ptr(), 0);
    }

    #[test]
    fn a_frame_writes_its_two_colours_into_the_uniforms_each_as_one_vec4() {
        // `[ambient rgb, 1][sky rgb, 1]`: the shader's `u_ambient` and `u_sky`.
        assert_eq!(uniforms_after(NIGHT), vec![0.10, 0.12, 0.25, 1.0, 1.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn a_colour_part_outside_0_to_1_is_refused_with_its_slot_on_all_six_slots() {
        for slot in 0..LIGHT_FIELD_SLOTS {
            for bad in [-0.01, 1.01, f32::NAN, f32::INFINITY] {
                let mut engine = lit();
                engine.set_value_block(&block(NIGHT)).expect("a frame in range is accepted");
                engine.fill_lights();
                let mut parts = NIGHT;
                parts[slot] = bad;
                // The index is the slot's place in the BLOCK: after the camera's two slots.
                let refused = engine.set_value_block(&block(parts));
                assert_eq!(refused, Err(VALUES_CAMERA_SLOTS + slot), "slot {slot} with {bad}");
                // All-or-nothing: the live block and the uniforms still hold the frame before.
                assert_eq!(&engine.values[VALUES_CAMERA_SLOTS..], &NIGHT);
                assert_eq!(engine.light_uniforms(), vec![0.10, 0.12, 0.25, 1.0, 1.0, 1.0, 1.0, 1.0]);
            }
        }
    }

    #[test]
    fn both_ends_of_the_range_are_colours() {
        // Black is a colour too: 0 lands, and each vec4 keeps its fourth part of 1.
        assert_eq!(uniforms_after([0.0; LIGHT_FIELD_SLOTS]), vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn the_js_entry_refuses_the_same_slot_and_leaves_the_frame_as_it_was() {
        let mut engine = lit();
        // A page writes each frame into the staging block, then commits it.
        engine.staging[VALUES_CAMERA_SLOTS..].copy_from_slice(&NIGHT);
        assert_eq!(engine.commit_value_block(), -1);
        engine.fill_lights();
        assert_eq!(engine.light_uniforms(), vec![0.10, 0.12, 0.25, 1.0, 1.0, 1.0, 1.0, 1.0]);

        // The next frame puts 2 into `sky_g`: refused, with its slot, and the frame before stands.
        engine.staging[VALUES_CAMERA_SLOTS + 4] = 2.0;
        assert_eq!(engine.commit_value_block(), (VALUES_CAMERA_SLOTS + 4) as i32);
        assert_eq!(&engine.values[VALUES_CAMERA_SLOTS..], &NIGHT);
        engine.fill_lights();
        assert_eq!(engine.light_uniforms(), vec![0.10, 0.12, 0.25, 1.0, 1.0, 1.0, 1.0, 1.0]);

        // The page corrects the one value and commits again: the frame lands.
        engine.staging[VALUES_CAMERA_SLOTS + 4] = 0.75;
        assert_eq!(engine.commit_value_block(), -1);
        engine.fill_lights();
        assert_eq!(engine.light_uniforms(), vec![0.10, 0.12, 0.25, 1.0, 1.0, 0.75, 1.0, 1.0]);
    }
}

mod lamp {
    use super::*;
    use wasm_engine::consts::LIGHT_UNIFORM_MAX;

    /// One lamp's record: its place, its reach, a warm colour, no halo. The three a beam declares hold 0.
    fn lamp(x: f32, y: f32, z: f32, radius: f32) -> [f32; LIGHT_RECORD_SLOTS] {
        [x, y, z, radius, 1.0, 0.8, 0.5, 0.0, 0.0, 0.0, 0.0]
    }

    /// An engine whose scene declares `lights` lamps and nothing else.
    pub fn lamp_engine(lights: usize) -> Engine {
        let mut rows = Rows::default();
        for _ in 0..lights {
            rows.light(false);
        }
        straight_engine(rows)
    }

    /// The block of one frame: the camera's two slots, the six colours at full light, then the records.
    pub fn block(records: &[[f32; LIGHT_RECORD_SLOTS]]) -> Vec<f32> {
        let mut values = vec![0.0, CAMERA_HEIGHT];
        values.extend_from_slice(&[1.0; LIGHT_FIELD_SLOTS]);
        for record in records {
            values.extend_from_slice(record);
        }
        values
    }

    /// One light slot of the uniforms, as the shader reads it: three `vec4`.
    #[derive(Debug, Default, PartialEq)]
    pub struct Slot {
        pub place: [f32; 4],
        pub colour: [f32; 4],
        pub aim: [f32; 4],
    }

    /// Every light slot after one frame of `records` was committed: nearest light first, as the shader
    /// loops over them.
    pub fn slots_after(engine: &mut Engine, records: &[[f32; LIGHT_RECORD_SLOTS]]) -> Vec<Slot> {
        engine
            .set_value_block(&block(records))
            .expect("a frame in range is accepted");
        engine.fill_lights();
        let count = records.len();
        let uniforms = engine.light_uniforms();
        let vec4 = |array: usize, slot: usize| {
            // Past the head's two `vec4`: each array holds one `vec4` per light of the scene.
            let at = 8 + 4 * (array * count + slot);
            [uniforms[at], uniforms[at + 1], uniforms[at + 2], uniforms[at + 3]]
        };
        (0..count)
            .map(|slot| Slot {
                place: vec4(0, slot),
                colour: vec4(1, slot),
                aim: vec4(2, slot),
            })
            .collect()
    }

    #[test]
    fn the_block_ends_with_one_record_per_light() {
        let engine = lamp_engine(3);
        assert_eq!(engine.value_block_len(), VALUES_CAMERA_SLOTS + LIGHT_FIELD_SLOTS + 3 * LIGHT_RECORD_SLOTS);
        assert_eq!(engine.layers(), [1u8, 6]);
        assert_eq!(engine.light_count(), 3);
        // A `light` call alone gives the scene its light layer: the page lists `lighting()` for it.
        assert_eq!(straight_engine(Rows::default()).light_count(), 0);
    }

    #[test]
    fn a_lamp_on_a_turned_road_has_the_right_camera_space_place() {
        // 50 m straight, a 30 m arc turning 90° to the right, then 100 m straight.
        let route = RouteInput::Segments(vec![
            RouteSegment { length: 50.0, turn: 0.0, rise: 0.0 },
            RouteSegment { length: 30.0, turn: 90.0, rise: 0.0 },
            RouteSegment { length: 100.0, turn: 0.0, rise: 0.0 },
        ]);
        let mut rows = Rows::default();
        rows.light(false);
        let mut engine = engine_over(route, rows);
        // The camera stands 10 m into the arc: the road has turned 30° there.
        engine.seek(60.0);
        let here = engine.sample(60.0);
        assert!((here.heading - math::FRAC_PI_6).abs() < 1e-3, "the camera's heading is 30°, not 0");
        // The lamp: 5 m up, 4 m to the road's right, where the road is 20 m further along.
        let there = engine.sample(80.0);
        let lamp_place = Vec3 {
            x: there.center.x + there.right_x() * 4.0,
            y: there.center.y + 5.0,
            z: there.center.z + there.right_z() * 4.0,
        };
        let slots = slots_after(&mut engine, &[lamp(lamp_place.x, lamp_place.y, lamp_place.z, 12.0)]);

        // By hand, from the camera's convention (camera.rs): the eye on the centreline, CAMERA_HEIGHT
        // up, looking along the tangent. Camera space is metres along the road's right vector, metres
        // up, and metres along the tangent.
        let eye = Vec3 { x: here.center.x, y: here.center.y + CAMERA_HEIGHT, z: here.center.z };
        let right = Vec3 { x: here.right_x(), y: 0.0, z: here.right_z() };
        let forward = Vec3 { x: here.tangent_x(), y: 0.0, z: here.tangent_z() };
        let ray = lamp_place.sub(eye);
        assert_eq!(slots[0].place, [ray.dot(right), 5.0 - CAMERA_HEIGHT, ray.dot(forward), 1.0 / 12.0]);
        // The lamp's colour, and a lamp's cone: closed nowhere.
        assert_eq!(slots[0].colour, [1.0, 0.8, 0.5, 0.0]);
        assert_eq!(slots[0].aim, [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn a_lamp_5_m_behind_the_camera_stays_and_one_13_m_behind_leaves() {
        let mut engine = lamp_engine(2);
        // Both lamps stand behind the eye, which is at z = 0 and looks along +Z. The scene lists the
        // far one first.
        let slots = slots_after(&mut engine, &[lamp(0.0, 5.0, -13.0, 12.0), lamp(0.0, 5.0, -5.0, 12.0)]);
        // The lamp 5 m behind reaches 7 m ahead of the eye, so it lights the road: it takes the first
        // slot, nearest first. The lamp 13 m behind reaches only to 1 m behind the eye: it is not sent.
        assert_eq!(slots[0].place, [0.0, 5.0 - CAMERA_HEIGHT, -5.0, 1.0 / 12.0]);
        assert_eq!(slots[1], Slot::default());

        // The edge of the rule: a sphere that reaches exactly NEAR_PLANE touches the window.
        let mut engine = lamp_engine(1);
        let touches = slots_after(&mut engine, &[lamp(0.0, CAMERA_HEIGHT, NEAR_PLANE - 12.0, 12.0)]);
        assert_eq!(touches[0].place[2], NEAR_PLANE - 12.0);
        let short = slots_after(&mut engine, &[lamp(0.0, CAMERA_HEIGHT, NEAR_PLANE - 12.0 - 0.01, 12.0)]);
        assert_eq!(short[0], Slot::default());
    }

    #[test]
    fn a_lamp_beside_the_view_leaves_and_takes_no_slot_from_one_in_view() {
        // 10 m ahead, a square canvas shows 10 / CAMERA_DEPTH = 37.3 m to each side, and a 16 : 9 one
        // 66.3 m. A lamp 60 m to the side with a radius of 12 m is off the square canvas: its sphere
        // stays (60 · 0.268 − 10) / 1.035 = 5.9 m outside the edge, so 12 m still touches it. At 120 m
        // it is 21.4 m outside.
        let mut engine = lamp_engine(2);
        let in_view = lamp(0.0, 5.0, 40.0, 12.0);
        let slots = slots_after(&mut engine, &[lamp(120.0, 5.0, 10.0, 12.0), in_view]);
        assert_eq!(slots[0].place[2], 40.0, "the lamp in view takes the first slot");
        assert_eq!(slots[1], Slot::default());
        let slots = slots_after(&mut engine, &[lamp(60.0, 5.0, 10.0, 12.0), in_view]);
        assert_eq!(slots[0].place[0], 60.0, "a sphere over the edge lights pixels of the view");
        // The wide canvas shows more to the side: (120 · 0.268 − 17.8) / 1.798 = 8.0 m outside.
        engine.set_aspect(16.0 / 9.0);
        let slots = slots_after(&mut engine, &[lamp(120.0, 5.0, 10.0, 12.0), in_view]);
        assert_eq!(slots[0].place[0], 120.0);
        // The same above: 120 m up and 10 m ahead is off the top of any canvas.
        let slots = slots_after(&mut engine, &[lamp(0.0, 120.0, 10.0, 12.0), in_view]);
        assert_eq!(slots[0].place[2], 40.0);
    }

    #[test]
    fn equal_depths_keep_the_scenes_order_and_other_depths_sort_nearest_first() {
        let mut engine = lamp_engine(4);
        // Three lamps across the road in one plane, 40 m ahead: one depth. Then one 20 m ahead.
        let slots = slots_after(&mut engine, &[
            lamp(3.0, 5.0, 40.0, 10.0),
            lamp(-3.0, 5.0, 40.0, 10.0),
            lamp(0.0, 5.0, 40.0, 10.0),
            lamp(0.0, 5.0, 20.0, 10.0),
        ]);
        let metres_right = |slot: &Slot| slot.place[0];
        let metres_ahead = |slot: &Slot| slot.place[2];
        // The nearest light takes the first slot. The three at one depth keep the order of the scene.
        assert_eq!(slots.iter().map(metres_right).collect::<Vec<_>>(), [0.0, 3.0, -3.0, 0.0]);
        assert_eq!(slots.iter().map(metres_ahead).collect::<Vec<_>>(), [20.0, 40.0, 40.0, 40.0]);
    }

    #[test]
    fn a_lamp_with_radius_0_lights_nothing_and_every_float_sent_to_the_shader_is_finite() {
        // A radius of 0 never enters the set: its `1 / radius` would be infinite.
        let mut engine = lamp_engine(1);
        assert_eq!(slots_after(&mut engine, &[lamp(0.0, 5.0, 30.0, 0.0)])[0], Slot::default());

        // A radius too small for a float to divide, one too large for a road, and a light far past the
        // view distance in every axis.
        let mut engine = lamp_engine(3);
        let slots = slots_after(&mut engine, &[
            lamp(4.0, 5.0, 30.0, 1e-30),
            lamp(-4.0, 5.0, 30.0, 1e30),
            lamp(1e6, -1e6, 1e6, 12.0),
        ]);
        // The small radius is capped at `LIGHT_UNIFORM_MAX`: the light reaches 0.12 mm. The large one
        // divides to a finite number. The far light cannot reach the window: it is not sent.
        assert_eq!(slots[0].place, [4.0, 5.0 - CAMERA_HEIGHT, 30.0, LIGHT_UNIFORM_MAX]);
        assert_eq!(slots[1].place[3], 1e-30);
        assert_eq!(slots[2], Slot::default());
        assert!(engine.light_uniforms().iter().all(|value| value.is_finite()));
    }

    #[test]
    fn a_record_value_out_of_range_is_refused_with_its_slot_and_the_frame_stands() {
        // (the value's offset in its record, a bad value): the place, the radius, the colour, the glow.
        for (offset, bad) in [
            (0, f32::NAN),
            (3, -1.0),
            (3, f32::NAN),
            (4, 1.5),
            (5, -0.5),
            (6, f32::INFINITY),
            (7, -0.1),
        ] {
            let mut engine = lamp_engine(2);
            let good = [lamp(0.0, 5.0, 30.0, 12.0), lamp(4.0, 5.0, 30.0, 12.0)];
            slots_after(&mut engine, &good);
            let before = engine.light_uniforms();
            let mut frame = good;
            frame[1][offset] = bad;
            // The second record starts after the camera's slots, the six colours and the first record.
            let at = VALUES_CAMERA_SLOTS + LIGHT_FIELD_SLOTS + LIGHT_RECORD_SLOTS + offset;
            assert_eq!(
                engine.set_value_block(&block(&frame)),
                Err(at),
                "offset {offset} with {bad}"
            );
            // All-or-nothing: the live block still holds the frame before, and so do the uniforms.
            assert_eq!(engine.values, block(&good));
            engine.fill_lights();
            assert_eq!(engine.light_uniforms(), before);
        }
    }
}

mod beam {
    use super::lamp::{Slot, block, slots_after};
    use super::*;

    /// A beam 5 m up and 30 m ahead of the camera, with a reach of 40 m.
    fn beam(yaw: f32, pitch: f32, cone: f32) -> [f32; LIGHT_RECORD_SLOTS] {
        [0.0, 5.0, 30.0, 40.0, 1.0, 1.0, 1.0, 0.0, yaw, pitch, cone]
    }

    /// An engine whose scene declares one beam.
    fn beam_engine() -> Engine {
        let mut rows = Rows::default();
        rows.light(true);
        straight_engine(rows)
    }

    /// The aim of one beam, in the camera space of a camera that looks along `+Z`: right, up, ahead.
    fn aim_of(yaw: f32, pitch: f32) -> [f32; 3] {
        let [right, up, ahead, _] = slots_after(&mut beam_engine(), &[beam(yaw, pitch, 0.5)])[0].aim;
        [right, up, ahead]
    }

    /// `edge` as `light.glsl` computes it, `angle` radians off the aim.
    fn edge(slot: &Slot, angle: f32) -> f32 {
        (angle.cos() * slot.colour[3] + slot.aim[3]).clamp(0.0, 1.0)
    }

    fn assert_near(got: [f32; 3], expected: [f32; 3]) {
        let near = got.iter().zip(expected).all(|(got, expected)| (got - expected).abs() < 1e-6);
        assert!(near, "{got:?}, expected {expected:?}");
    }

    #[test]
    fn the_aim_turns_as_an_image_turns() {
        assert_near(aim_of(0.0, 0.0), [0.0, 0.0, 1.0]); // along +Z, the road
        assert_near(aim_of(math::FRAC_PI_2, 0.0), [1.0, 0.0, 0.0]); // along +X, to the right
        assert_near(aim_of(0.0, math::FRAC_PI_6), [0.0, -0.5, 0.75_f32.sqrt()]); // a positive pitch: down
    }

    #[test]
    fn the_aim_is_a_world_direction_seen_from_the_camera() {
        // A road that turned 90° to the right: the camera looks along +X there.
        let route = RouteInput::Segments(vec![
            RouteSegment { length: 30.0, turn: 90.0, rise: 0.0 },
            RouteSegment { length: 100.0, turn: 0.0, rise: 0.0 },
        ]);
        let mut rows = Rows::default();
        rows.light(true);
        let mut engine = engine_over(route, rows);
        engine.seek(50.0);
        let here = engine.sample(50.0).center;
        let mut record = beam(math::FRAC_PI_2, 0.0, 0.5);
        (record[0], record[2]) = (here.x + 10.0, here.z);
        let [right, up, ahead, _] = slots_after(&mut engine, &[record])[0].aim;
        assert_near([right, up, ahead], [0.0, 0.0, 1.0]); // +X is straight ahead of this camera
    }

    #[test]
    fn the_inner_80_percent_of_the_cone_is_full_and_the_outside_is_dark() {
        for cone in [0.1, 0.35, 1.0, math::FRAC_PI_2, math::PI] {
            let slot = &slots_after(&mut beam_engine(), &[beam(0.0, 0.0, cone)])[0];
            assert_eq!(edge(slot, 0.0), 1.0, "cone {cone}");
            assert!((edge(slot, 0.8 * cone) - 1.0).abs() < 1e-3, "cone {cone}");
            let fading = edge(slot, 0.9 * cone);
            assert!(fading > 0.0 && fading < 1.0, "cone {cone}: {fading}");
            assert!(edge(slot, cone) < 1e-3, "cone {cone}");
        }
    }

    #[test]
    fn a_cone_of_0_lights_nothing_and_no_cone_sends_a_float_that_is_not_finite() {
        let mut engine = beam_engine();
        assert_eq!(slots_after(&mut engine, &[beam(0.3, 0.2, 0.0)])[0], Slot::default());
        // The two cosines of a tiny cone are one float: the division is capped, and the beam is dark.
        for cone in [1e-30, 1e-5, 1e-3, 0.01, math::PI] {
            let slots = slots_after(&mut engine, &[beam(1e30, -1e30, cone)]);
            assert!(engine.light_uniforms().iter().all(|value| value.is_finite()), "cone {cone}");
            assert!(cone > 1e-3 || edge(&slots[0], 0.0) < 0.01, "cone {cone}");
        }
    }

    #[test]
    fn a_cone_outside_0_to_pi_and_an_aim_that_is_not_finite_are_refused_with_their_slot() {
        for (offset, bad) in [(8, f32::NAN), (9, f32::INFINITY), (10, -0.1), (10, 3.2), (10, f32::NAN)] {
            let mut engine = beam_engine();
            let mut record = beam(0.0, 0.0, 0.5);
            record[offset] = bad;
            assert_eq!(
                engine.set_value_block(&block(&[record])),
                Err(VALUES_CAMERA_SLOTS + LIGHT_FIELD_SLOTS + offset),
                "offset {offset} with {bad}"
            );
        }
    }
}

mod glow {
    use super::lamp::{block, lamp_engine};
    use super::*;
    use wasm_engine::consts::{CAMERA_DEPTH, GLOW_FLOATS_PER_VERTEX};

    const QUAD_FLOATS: usize = 4 * GLOW_FLOATS_PER_VERTEX;

    /// A light that lights nothing and shows a halo: a warm colour, at the camera's height.
    fn halo(x: f32, z: f32, glow: f32) -> [f32; LIGHT_RECORD_SLOTS] {
        [x, CAMERA_HEIGHT, z, 0.0, 1.0, 0.8, 0.5, glow, 0.0, 0.0, 0.0]
    }

    /// The glow quads of one frame of `records`.
    fn quads(records: &[[f32; LIGHT_RECORD_SLOTS]]) -> Vec<f32> {
        let mut engine = lamp_engine(records.len());
        engine.set_value_block(&block(records)).expect("a frame in range is accepted");
        assert_eq!(engine.max_glow_draw_bytes(), records.len() * QUAD_FLOATS * 4);
        engine.glow_buffer()
    }

    #[test]
    fn a_glow_is_a_quad_round_its_light_even_with_radius_0() {
        // 20 m ahead and 3 m to the right, 2 m of halo: scale = 0.268 / 20.
        let scale = CAMERA_DEPTH / 20.0;
        let quad = quads(&[halo(3.0, 20.0, 2.0)]);
        let corner = |x: f32, y: f32| [scale * (3.0 + x * 2.0), scale * (y * 2.0), scale, x, y, 1.0, 0.8, 0.5];
        let expected = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
        assert_eq!(quad, expected.concat());
    }

    #[test]
    fn a_glow_of_0_emits_no_quad_and_forty_lights_emit_forty() {
        assert_eq!(quads(&[halo(0.0, 20.0, 0.0)]), Vec::<f32>::new());
        let row: Vec<_> = (0..40).map(|lamp| halo(4.0, 5.0 + 4.0 * lamp as f32, 2.0)).collect();
        assert_eq!(quads(&row).len(), 40 * QUAD_FLOATS);
    }

    #[test]
    fn a_glow_whose_depth_is_half_its_radius_has_half_its_brightness() {
        let colour = |z: f32| quads(&[halo(0.0, z, 4.0)])[5..8].to_vec();
        assert_eq!(colour(2.0), [0.5, 0.4, 0.25]);
        assert_eq!(colour(4.0), [1.0, 0.8, 0.5]);
        assert_eq!(colour(40.0), [1.0, 0.8, 0.5]);
    }

    #[test]
    fn a_glow_outside_the_view_is_dropped() {
        let shown = |x: f32, z: f32| !quads(&[halo(x, z, 2.0)]).is_empty();
        assert!(shown(0.0, NEAR_PLANE) && !shown(0.0, NEAR_PLANE - 0.01), "the near plane");
        assert!(shown(0.0, 200.0) && !shown(0.0, 200.5), "the view distance");
        // 10 m ahead, a square canvas shows 37.3 m to the side; the halo's 2 m reach over the edge.
        assert!(shown(39.0, 10.0) && !shown(60.0, 10.0), "the side");
    }
}
