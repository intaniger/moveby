//! Integration tests for the engine's geometry seams. Tests live in `tests/` (a separate crate),
//! not in `#[cfg(test)] mod` blocks inside the source — so the crate exposes the geometry internals
//! these exercise as `pub` / `#[wasm_bindgen(skip)] pub` for cross-crate reach.

use wasm_engine::EngineTestExt;
use wasm_engine::consts::{DASH_FULL_PERIOD, SEGMENT_LENGTH};
use wasm_engine::{Engine, FLOATS_PER_VERTEX, RouteInput, VERTS_PER_QUAD_INDEXED, dash_anchor};

/// `seek` jumps the vehicle to an arc-length, clamped to `[0, track_length]` (the timeline-scrub seam).
#[test]
fn seek_clamps_to_track_bounds() {
    let mut engine = Engine::demo();
    let end = engine.track_length();
    engine.seek(end + 1000.0);
    assert_eq!(
        engine.position(),
        end,
        "past-end seek clamps to track_length"
    );
    engine.seek(-50.0);
    assert_eq!(engine.position(), 0.0, "negative seek clamps to 0");
    let mid = end * 0.5;
    engine.seek(mid);
    assert_eq!(
        engine.position(),
        mid,
        "in-range seek passes through unchanged"
    );
}

/// A NaN seek keeps the prior position. A NaN playhead garbles every later frame (the emits index the
/// sample table from it — reproduced: the whole track is drawn, every frame, until a valid seek), and
/// `clamp` does not remove a NaN, so the hold must be explicit. Same fail-soft family as `set_aspect`.
#[test]
fn seek_with_a_nan_target_keeps_the_position() {
    let mut engine = Engine::demo();
    engine.seek(100.0);
    let healthy = engine.fill_vertex_buffer();
    engine.seek(f32::NAN);
    assert_eq!(engine.position(), 100.0, "a NaN target keeps the prior position");
    assert_eq!(
        engine.fill_vertex_buffer(),
        healthy,
        "the frame after a NaN seek is byte-identical to the healthy one"
    );
}

mod straight_merge {
    use super::*;

    #[test]
    fn straight_window_emits_a_single_quad() {
        // End-to-end merge through the real sparse table + projection path: with the player
        // deep in the final Straight(1000 m), the whole visible window is one straight, so
        // the pair-walk emits exactly ONE quad (4 unique corners × 12 floats — quad-index-buffer
        // Phase 1: push_quad4!, no BL/TR duplication), not ~96.
        let mut engine = Engine::demo();
        engine.core.position = 500.0;
        let floats = engine.vertex_buffer().len();
        let quads = floats / (VERTS_PER_QUAD_INDEXED * FLOATS_PER_VERTEX);
        println!("straight window: {quads} quad(s), {floats} floats");
        assert_eq!(
            floats,
            VERTS_PER_QUAD_INDEXED * FLOATS_PER_VERTEX,
            "expected ONE merged quad, got {quads} quads"
        );
    }

    #[test]
    fn arc_window_is_not_merged() {
        // Contrast: inside the κ=−0.02 arc (s ∈ [280, 380]) the window is dense, so the
        // pair-walk tessellates into many quads — arcs are never merged.
        let mut engine = Engine::demo();
        engine.core.position = 300.0;
        let quads = engine.vertex_buffer().len() / (VERTS_PER_QUAD_INDEXED * FLOATS_PER_VERTEX);
        println!("arc window: {quads} quads (tessellated, not merged)");
        assert!(
            quads > 1,
            "arc must tessellate into many quads, got {quads}"
        );
    }

    #[test]
    fn no_empty_frames_while_on_track() {
        // Repro for the "flash": walk the whole track at the real 60 fps cadence (the MOCK's historic
        // 8 m/s cruise, per 1/60 s frame) and flag any frame where vertex_buffer() returns EMPTY while
        // still mid-track (road gone). The playhead moves by `seek` (lib-route-camera: `update` has no
        // integrator).
        let mut engine = Engine::demo();
        let track_end = engine.core.samples[engine.core.samples.len() - 1].arc_length;
        let dt = 1.0 / 60.0;

        let mut empties: Vec<(f32, f32)> = Vec::new();
        let mut s = 0.0_f32;
        while s < track_end - 1.0 {
            engine.seek(s);
            if engine.vertex_buffer().is_empty() {
                let p = engine.core.position;
                empties.push((p, p % SEGMENT_LENGTH));
            }
            s += 8.0 * dt;
        }

        println!(
            "empty frames: {} of them; first dozen (pos, pos%0.5):",
            empties.len()
        );
        for e in empties.iter().take(12) {
            println!("  pos={:.4}  f={:.5}", e.0, e.1);
        }
        assert!(
            empties.is_empty(),
            "{} empty frames (flash); first: {:?}",
            empties.len(),
            empties.first()
        );
    }
}

mod dash {
    // These guard the ANCHOR INVARIANT — the only dash property that is pure Rust (the full-period
    // change from 6 to 12 m moved it). The dash FORMULA itself lives in webgl.ts (GLSL) and is NOT
    // exercised here; `phase` below is a local mirror used only to express the invariant, never the
    // shipped shader.
    use super::*;

    fn phase(s: f32) -> f32 {
        s.rem_euclid(DASH_FULL_PERIOD)
    }

    #[test]
    fn dash_anchor_is_a_full_period_multiple() {
        // The anchor must land exactly on a full-period boundary — otherwise subtracting it
        // shifts the dash pattern. It must also never get ahead of the player.
        for &pos in &[0.0_f32, 0.1, 3.0, 5.9, 12.0, 12.5, 137.0, 999.9, 5000.0] {
            let a = dash_anchor(pos);
            assert!(a <= pos, "anchor {a} must not exceed pos {pos}");
            let periods = a / DASH_FULL_PERIOD;
            assert!(
                (periods - periods.round()).abs() < 1e-3,
                "anchor {a} is not a whole multiple of {DASH_FULL_PERIOD} (pos {pos})"
            );
        }
    }

    #[test]
    fn dash_anchor_preserves_phase() {
        // The whole point of the anchor: mod(s − anchor, P) == mod(s, P), so the world-anchored
        // pattern does not slide. Sweep (pos, s) pairs that cross many on/gap boundaries.
        for &pos in &[0.0_f32, 2.5, 11.0, 100.0, 250.0, 1000.0] {
            let a = dash_anchor(pos);
            for k in 0..40 {
                let s = pos + k as f32 * 0.7; // arbitrary stride ahead of the player
                let with_anchor = phase(s - a);
                let without_anchor = phase(s);
                assert!(
                    (with_anchor - without_anchor).abs() < 1e-2,
                    "phase slid: pos={pos} s={s} → {with_anchor} vs {without_anchor}"
                );
            }
        }
    }
}

mod field_config {
    //! The construction-config field domain (engine-scenery-field.v1 §5). E1/E2/E4 (no E3 — auto-width only) + the `end:null`
    //! resolution are tested against the PURE `resolve_and_validate_fields` seam (a synthetic
    //! `track_length`, no decode), plus one end-to-end `from_parts` build on the real fixture.
    use super::*;
    use wasm_engine::{FieldError, FieldSpan, Side, resolve_and_validate_fields};

    const POLYLINE: &str = include_str!("fixtures/polyline.txt");
    const ELEVATION: &str = include_str!("fixtures/elevation.txt");

    // A valid finite span; each test mutates ONE field to isolate the rule it trips.
    fn span(start: f32, end: Option<f32>, side: Side) -> FieldSpan {
        FieldSpan {
            start,
            end,
            side,
            texture_id: 0,
            sprite: None,
            cell_span: [1, 1],
        }
    }

    #[test]
    fn side_deserializes_from_the_ts_numeric_enum() {
        // wasm.Side.Both = 2 → serde reads the number via try_from; out-of-range rejects at the boundary.
        assert_eq!(Side::try_from(0u8), Ok(Side::Left));
        assert_eq!(Side::try_from(1u8), Ok(Side::Right));
        assert_eq!(Side::try_from(2u8), Ok(Side::Both));
        assert!(Side::try_from(3u8).is_err());
    }

    #[test]
    fn end_null_resolves_to_track_end() {
        let out = resolve_and_validate_fields(vec![span(0.0, None, Side::Both)], 5000.0)
            .expect("a whole-track auto-width apron is valid");
        assert_eq!(out[0].end, Some(5000.0)); // None → track end
    }

    /// The 2026-11-29 review's F1, at the FIELD seam: a NaN seek must leave both frames byte-identical
    /// to the healthy ones (the field emit walks the window with `position`, so a NaN there draws the
    /// whole track from s = 0 — reproduced before the fix).
    #[test]
    fn a_nan_seek_leaves_both_frames_byte_identical() {
        let mut engine = Engine::demo_with_fields(vec![span(0.0, None, Side::Both)])
            .expect("the empty-end MOCK field demo always builds");
        engine.seek(100.0);
        let healthy_road = engine.fill_vertex_buffer();
        let healthy_field = engine.fill_field_buffer();
        engine.seek(f32::NAN);
        assert_eq!(engine.position(), 100.0, "a NaN target keeps the prior position");
        assert_eq!(engine.fill_vertex_buffer(), healthy_road);
        assert_eq!(engine.fill_field_buffer(), healthy_field);
    }

    #[test]
    fn e1_rejects_inverted_or_negative_range() {
        assert_eq!(
            resolve_and_validate_fields(vec![span(100.0, Some(50.0), Side::Both)], 5000.0),
            Err(FieldError::Range) // start >= end
        );
        assert_eq!(
            resolve_and_validate_fields(vec![span(-1.0, Some(50.0), Side::Both)], 5000.0),
            Err(FieldError::Range) // start < 0
        );
    }

    #[test]
    fn e2_rejects_end_past_track_length() {
        assert_eq!(
            resolve_and_validate_fields(vec![span(0.0, Some(6000.0), Side::Both)], 5000.0),
            Err(FieldError::EndPastTrack)
        );
    }

    #[test]
    fn e4_same_side_overlap_rejected_opposite_and_abutting_ok() {
        // Both ∧ Right share a side and overlap → reject.
        assert_eq!(
            resolve_and_validate_fields(
                vec![
                    span(0.0, Some(2000.0), Side::Both),
                    span(1000.0, Some(3000.0), Side::Right),
                ],
                5000.0
            ),
            Err(FieldError::Overlap)
        );
        // Left vs Right never share a side → OK even fully overlapping.
        assert!(
            resolve_and_validate_fields(
                vec![
                    span(0.0, Some(2000.0), Side::Left),
                    span(0.0, Some(2000.0), Side::Right),
                ],
                5000.0
            )
            .is_ok()
        );
        // Same side, abutting half-open ranges (end_a == start_b) → no overlap → OK.
        assert!(
            resolve_and_validate_fields(
                vec![
                    span(0.0, Some(1000.0), Side::Both),
                    span(1000.0, Some(2000.0), Side::Both),
                ],
                5000.0
            )
            .is_ok()
        );
    }

    #[test]
    fn validated_spans_are_sorted_by_start() {
        let out = resolve_and_validate_fields(
            vec![
                span(2000.0, Some(3000.0), Side::Left),
                span(0.0, Some(1000.0), Side::Left),
            ],
            5000.0,
        )
        .expect("non-overlapping same-side spans are valid");
        assert_eq!(out[0].start, 0.0);
        assert_eq!(out[1].start, 2000.0);
    }

    #[test]
    fn from_parts_threads_validated_fields_through_the_real_seam() {
        // End-to-end on the deployed fixture: a whole-track auto-width apron → an engine whose
        // field_spans carry the resolved end (== track_length). (JsError isn't Debug under native
        // cargo test, so map Err to an explicit panic.)
        let engine = match Engine::from_parts(
            &RouteInput::from_polyline(POLYLINE.trim(), Some(ELEVATION.trim())),
            vec![span(0.0, None, Side::Both)],
            None,
            Vec::new(),
            None,
            None,
            None,
        ) {
            Ok(e) => e,
            Err(_) => panic!("a valid whole-track apron must build on the deployed fixture"),
        };
        assert_eq!(engine.field.as_ref().unwrap().spans.len(), 1);
        assert_eq!(
            engine.field.as_ref().unwrap().spans[0].end,
            Some(engine.track_length())
        );
    }
}

mod field_emit {
    //! The textured-ground emit: the road-only baseline (no spans ⇒ empty), determinism, the tile
    //! anchor, the watertight inner edge (== the road's own corners), the λ-clip, auto-width, the
    //! UV-foreshortening recovery, and texture-id bucketing.
    use super::*;
    use std::collections::HashSet;
    use wasm_engine::camera::Camera;
    use wasm_engine::consts::{
        CAMERA_DEPTH, CULL_MIN_CZ, FIELD_TILE_M, LANE_WIDTH, NEAR_PLANE, ViewDistance,
    };
    use wasm_engine::vec::Vec3;
    use wasm_engine::{FIELD_FLOATS_PER_VERTEX, FieldSpan, Side, clip_lambda, field_tile_anchor};

    const POLYLINE: &str = include_str!("fixtures/polyline.txt");
    const ELEVATION: &str = include_str!("fixtures/elevation.txt");

    fn engine_with_field(side: Side) -> Engine {
        // A whole-track auto-width apron ⇒ every strip is fully inside the span (no cut rows), so
        // inner corners are road-edge corners (watertight at shared rows).
        let field = FieldSpan {
            start: 0.0,
            end: None,
            side,
            texture_id: 0,
            sprite: None,
            cell_span: [1, 1],
        };
        match Engine::from_parts(
            &RouteInput::from_polyline(POLYLINE.trim(), Some(ELEVATION.trim())),
            vec![field],
            None,
            Vec::new(),
            None,
            None,
            None,
        ) {
            Ok(e) => e,
            Err(_) => panic!("a finite-width whole-track apron must build on the deployed fixture"),
        }
    }

    #[test]
    fn field_tile_anchor_is_a_whole_number_of_tiles() {
        // Subtracting the anchor must not shift the tiling phase ⇒ it's an exact multiple of the tile.
        for &pos in &[0.0_f32, 3.5, 8.0, 100.7, 1234.5] {
            let a = field_tile_anchor(pos);
            assert!(
                a <= pos && pos - a < FIELD_TILE_M,
                "pos={pos}: anchor in [pos-tile, pos]"
            );
            assert_eq!(
                a % FIELD_TILE_M,
                0.0,
                "pos={pos}: anchor must be a whole number of tiles"
            );
        }
    }

    #[test]
    fn no_spans_emits_an_empty_field_buffer() {
        let mut engine = Engine::demo(); // demo() declares no field spans
        engine.core.position = 40.0;
        assert!(engine.field_buffer().is_empty());
    }

    #[test]
    fn field_emit_is_deterministic() {
        let mut a = engine_with_field(Side::Both);
        a.core.position = 120.0;
        let mut b = engine_with_field(Side::Both);
        b.core.position = 120.0;
        let fa = a.field_buffer();
        assert!(
            !fa.is_empty(),
            "a whole-track apron must emit field geometry"
        );
        assert_eq!(fa, b.field_buffer(), "field emit must be deterministic");
    }

    #[test]
    fn inner_edge_corners_equal_the_road_edge_exactly() {
        // Watertight claim: with a whole-track span (no cut rows) every field INNER corner reuses the
        // road's edge corner (same edge()) ⇒ its WORLD position appears VERBATIM in the road buffer.
        // Inner corners have |lateral| == HALF_WIDTH ⇒ |u| == HALF/TILE.
        //
        // project-in-shader (2026-07-18, extended to road AND field): BOTH buffers are WORLD-SPACE now —
        // the watertight comparison is a direct world-corner match, no re-projection needed at all
        // (simpler than before the rewrite, not harder: there is no camera-dependent value left to key on).
        let mut engine = engine_with_field(Side::Both);
        engine.core.position = 120.0;
        let road = engine.vertex_buffer();
        let field = engine.field_buffer();
        assert!(!field.is_empty());

        // Road vertex = [cornerX, cornerY, cornerZ, lateral, half, s, …]; key on the world corner by bits.
        let road_corners: HashSet<[u32; 3]> = road
            .chunks_exact(FLOATS_PER_VERTEX)
            .map(|v| [v[0].to_bits(), v[1].to_bits(), v[2].to_bits()])
            .collect();

        let ratio = LANE_WIDTH / FIELD_TILE_M; // |u| (RAW now) at an inner corner
        let mut inner_checked = 0u32;
        for v in field.chunks_exact(FIELD_FLOATS_PER_VERTEX) {
            // field vertex = [cornerX, cornerY, cornerZ, u, v] — WORLD-SPACE + RAW UV now.
            let (x, y, z, u) = (v[0], v[1], v[2], v[3]);
            if (u.abs() - ratio).abs() < 1e-4 {
                assert!(
                    road_corners.contains(&[x.to_bits(), y.to_bits(), z.to_bits()]),
                    "field inner corner ({x}, {y}, {z}) is not a road corner — watertight broken"
                );
                inner_checked += 1;
            }
        }
        assert!(
            inner_checked > 0,
            "no inner corners were identified to check"
        );
    }

    #[test]
    fn field_uv_foreshortens_not_affine() {
        // A merged straight (the MOCK's final 1000 m, player at 500) ⇒ ONE field trapezoid per side.
        // With a single LEFT span, field_buffer is exactly 4 unique corners (quad-index-buffer Phase
        // 3: push_quad4!, no BL/TR — here inner_b/outer_t — duplication). Inner-bottom (vert 0, near)
        // and inner-top (vert 3, far) share lateral but sit ~one view distance apart in depth, so
        // recovering v at the screen midpoint via ÷scale must diverge sharply from the naive affine
        // average.
        //
        // project-in-shader (2026-07-18): the buffer is WORLD-SPACE + RAW (u, v) now — `scale` is no
        // longer stored (the GPU rasterizer's actual affine interpolation of it is untestable from cargo,
        // and is the browser visual gate's job, not this test's). What this test CAN still prove from
        // cargo: reconstructing `scale` at each corner via the still-pure, still-tested `Camera::project`
        // (fed by `camera_basis()`/`aspect()` — the same inputs the shader reads as uniforms) predicts a
        // scale-weighted (perspective-correct) midpoint that diverges sharply from the naive affine one —
        // i.e. the EMIT's world corners are the correct input for that foreshortening to occur once
        // projected, which is what a wrong ruler/anchor in the emit would break.
        let field = FieldSpan {
            start: 0.0,
            end: None,
            side: Side::Left,
            texture_id: 0,
            sprite: None,
            cell_span: [1, 1],
        };
        let mut engine = Engine::demo_with_fields(vec![field]).expect("MOCK + left apron builds");
        engine.core.position = 500.0;
        let basis = engine.camera_basis();
        let cam = Camera {
            pos: Vec3 {
                x: basis[0],
                y: basis[1],
                z: basis[2],
            },
            forward: Vec3 {
                x: basis[3],
                y: basis[4],
                z: basis[5],
            },
            aspect: engine.aspect(),
        };
        let f = engine.field_buffer();
        assert_eq!(
            f.len(),
            4 * FIELD_FLOATS_PER_VERTEX,
            "one merged-straight trapezoid, one side"
        );

        // vert layout [cornerX, cornerY, cornerZ, u, v]; vert 0 = inner_bottom, vert 3 = inner_top.
        let near = &f[..FIELD_FLOATS_PER_VERTEX]; // vert 0 = inner_bottom
        let far = &f[3 * FIELD_FLOATS_PER_VERTEX..]; // vert 3 = inner_top
        let world_b = Vec3 {
            x: near[0],
            y: near[1],
            z: near[2],
        };
        let world_t = Vec3 {
            x: far[0],
            y: far[1],
            z: far[2],
        };
        let (_, _, scale_b) = cam.project(world_b).expect("inner_bottom in front of the camera");
        let (_, _, scale_t) = cam.project(world_t).expect("inner_top in front of the camera");
        assert!(
            scale_b > scale_t,
            "the near corner has the larger scale (smaller cz)"
        );

        let (v_near, v_far) = (near[4], far[4]); // RAW v — no ÷scale needed, they ARE the recovered value
        let v_scaled_b = v_near * scale_b;
        let v_scaled_t = v_far * scale_t;
        // The w=1 rasterizer interpolates the SCALED channels affinely; recover at the screen midpoint:
        let v_mid_recovered = (v_scaled_b + v_scaled_t) / (scale_b + scale_t);
        let v_mid_affine = (v_near + v_far) / 2.0; // the WRONG, non-foreshortened midpoint
        // The recovery is the scale-weighted (∝ 1/cz) mean — perspective-correct — pulled toward the
        // NEAR corner, NOT the arithmetic mean. On a 200 m-deep straight the gap is many tiles wide.
        assert!(
            v_mid_recovered < v_mid_affine,
            "perspective midpoint sits nearer the near corner"
        );
        assert!(
            (v_mid_recovered - v_mid_affine).abs() > 1.0,
            "÷scale must foreshorten: recovered {v_mid_recovered} vs affine {v_mid_affine}"
        );
    }

    #[test]
    fn field_corner_v_equals_the_track_geometry() {
        // The emit sets only the CORNER (u, v); the rasterizer owns interpolation, so the emit is fully
        // characterised by its corners. `field_uv_foreshortens_not_affine` exercises the rasterizer's
        // ÷scale RECOVERY — but it scales recovered AND affine together, so a wrong ruler / divisor /
        // anchor in the emit (e.g. `vScaled = v·scale·2`, grass tiling twice as fast) slips past it
        // while the foreshorten ordering still holds. This pins each inner corner's recovered v to the
        // v computed INDEPENDENTLY from that corner's own surface_length — closing that absolute gap.
        let field = FieldSpan {
            start: 0.0,
            end: None,
            side: Side::Left,
            texture_id: 0,
            sprite: None,
            cell_span: [1, 1],
        };
        let mut engine = Engine::demo_with_fields(vec![field]).expect("MOCK + left apron builds");
        engine.core.position = 500.0;
        let f = engine.field_buffer();
        assert_eq!(
            f.len(),
            4 * FIELD_FLOATS_PER_VERTEX,
            "one merged-straight trapezoid, one side"
        );

        // Re-derive the trapezoid's near/far arc-lengths the SAME way `visible_window` does (w_lo =
        // player + NEAR_PLANE, w_hi = + the view distance, clamped to the track end) — with NO reference to
        // the emitted bytes. v = (surface_length − tile_anchor)/FIELD_TILE_M, the field's longitudinal
        // ruler (Scope A: SLANT distance, like the dash); computed here straight from the track.
        let track_end = engine.core.samples[engine.core.samples.len() - 1].arc_length;
        let s_near = engine.core.position + NEAR_PLANE;
        let s_far = (s_near + ViewDistance::DEFAULT.metres).min(track_end);
        let anchor = field_tile_anchor(engine.sample(engine.core.position).surface_length);
        let v_geom = |s: f32| (engine.sample(s).surface_length - anchor) / FIELD_TILE_M;

        // vert 0 = inner_bottom (near), vert 3 = inner_top (far) — quad-index-buffer Phase 3's 4
        // unique corners; v is RAW now (project-in-shader — no ÷scale needed).
        let near = &f[..FIELD_FLOATS_PER_VERTEX];
        let far = &f[3 * FIELD_FLOATS_PER_VERTEX..];
        let v_near = near[4];
        let v_far = far[4];
        assert!(
            (v_near - v_geom(s_near)).abs() < 1e-3,
            "near v {v_near} ≠ geometry {}",
            v_geom(s_near)
        );
        assert!(
            (v_far - v_geom(s_far)).abs() < 1e-3,
            "far v {v_far} ≠ geometry {}",
            v_geom(s_far)
        );
        // The SPAN (far − near) is anchor-free: it catches a wrong ruler (arc_length for surface_length)
        // or a scaled divisor even if an offset bug happened to cancel at one corner.
        let span_geom = (engine.sample(s_far).surface_length
            - engine.sample(s_near).surface_length)
            / FIELD_TILE_M;
        assert!(
            (v_far - v_near - span_geom).abs() < 1e-3,
            "v span {} ≠ geometry {span_geom}",
            v_far - v_near
        );
    }

    #[test]
    fn clip_lambda_drops_near_clipped_rows_and_caps_at_the_window() {
        // Auto-width ∞ always (width is gone): λ = min(λ_near, λ_cap).max(0).
        // Inside a bend (dot_f < 0). RFC §3 nearest inside row: cz_E ≈ 0.23 ⇒ λ_near = (0.23−0.25)/0.005
        // = −4 ⇒ clamped to 0 (the row drops; the inside ground is behind the camera).
        assert_eq!(clip_lambda(0.23, -0.005, ViewDistance::DEFAULT), 0.0);
        // Further along (cz_E > NEAR_PLANE): λ_near positive + finite, below the lateral cap ⇒ it binds.
        assert!((clip_lambda(0.40, -0.005, ViewDistance::DEFAULT) - 30.0).abs() < 1e-2); // (0.40−0.25)/0.005 = 30
        // Outside a bend (dot_f > 0) with a far-ish row: the depth-window FAR cap binds below
        // the lateral cap ⇒ λ = λ_far. Derived from the view distance: (far bound − 100)/0.5 =
        // (160.25−100)/0.5 = 120.5 at the default.
        let lambda_far =
            (ViewDistance::DEFAULT.cull_max_cz() - 100.0) / 0.5;
        assert!(
            (clip_lambda(100.0, 0.5, ViewDistance::DEFAULT) - lambda_far).abs() < 1e-2,
            "λ_far binds: {lambda_far}"
        );
        // Straight (dot_f = 0): nothing grows/shrinks cz ⇒ the absolute lateral cap
        // (`field_max_lateral`, derived from the same view distance).
        assert!(
            (clip_lambda(0.30, 0.0, ViewDistance::DEFAULT)
                - ViewDistance::DEFAULT.field_max_lateral())
            .abs()
                < 1e-2
        );
    }

    #[test]
    fn lambda_clip_keeps_outer_corners_in_the_depth_window_on_a_bend() {
        // The MOCK Arc(κ=−0.02) at s∈[310,410] (a LEFT turn ⇒ inside = left). A wide inside apron would
        // wrap behind the camera at the near rows WITHOUT the clip. With it: every OUTER corner stays
        // inside the depth window; INNER corners inherit the road's contract (cz ≥ CULL_MIN_CZ), so on
        // the bend they may sit nearer than NEAR_PLANE — checked separately.
        let field = FieldSpan {
            start: 0.0,
            end: None,
            side: Side::Left,
            texture_id: 0,
            sprite: None,
            cell_span: [1, 1],
        };
        let mut engine = Engine::demo_with_fields(vec![field]).expect("MOCK + left apron builds");
        engine.core.position = 350.0;
        let f = engine.field_buffer();
        assert!(
            !f.is_empty(),
            "the inside apron must still emit (clipped, not dropped wholesale)"
        );
        let ratio_inner = LANE_WIDTH / FIELD_TILE_M;
        for v in f.chunks_exact(FIELD_FLOATS_PER_VERTEX) {
            let (scale, u_scaled) = (v[2], v[3]);
            let cz = CAMERA_DEPTH / scale;
            if (u_scaled / scale).abs() > ratio_inner + 1e-4 {
                // an OUTER corner (λ > 0): the λ-clip keeps it inside the depth window
                assert!(
                    (NEAR_PLANE - 1e-3..=ViewDistance::DEFAULT.cull_max_cz() + 1e-2)
                        .contains(&cz),
                    "outer corner cz {cz} escaped the depth window"
                );
            } else {
                // inner / dropped corner: the road's own contract (may be nearer than NEAR_PLANE)
                assert!(
                    cz >= CULL_MIN_CZ,
                    "inner corner cz {cz} is behind the camera"
                );
            }
        }
    }

    #[test]
    fn field_draw_ranges_buckets_by_texture_id() {
        // The emit groups by texture_id so each ground texture is ONE contiguous, separately-drawable
        // range. Two abutting whole-width spans on DISTINCT textures (id 0 then id 1). At pos 150 the
        // visible window [150.25, 310.25) straddles the [0,200)/[200,400) seam, so BOTH buckets emit.
        // `field_draw_ranges` returns a flat [id, start, count] triple per non-empty bucket, ascending
        // by id.
        let spans = vec![
            FieldSpan {
                start: 0.0,
                end: Some(200.0),
                side: Side::Both,
                texture_id: 0,
                sprite: None,
                cell_span: [1, 1],
            },
            FieldSpan {
                start: 200.0,
                end: Some(400.0),
                side: Side::Both,
                texture_id: 1,
                sprite: None,
                cell_span: [1, 1],
            },
        ];
        let mut engine =
            Engine::demo_with_fields(spans).expect("two-texture abutting apron builds");
        engine.core.position = 150.0;

        let field = engine.field_buffer(); // standalone emit (deterministic ⇒ == the cached fill below)
        engine.fill_field_buffer(); // field_draw_ranges() is CACHED now — populate it for this frame
        let ranges = engine.field_draw_ranges();
        let total_verts = (field.len() / FIELD_FLOATS_PER_VERTEX) as u32;
        assert!(
            total_verts > 0,
            "both spans straddle the window ⇒ field must emit"
        );

        // Two distinct ids ⇒ exactly two [id, start, count] triples.
        assert_eq!(
            ranges.len(),
            6,
            "two non-empty buckets ⇒ two [id,start,count] triples"
        );
        let (id0, start0, count0) = (ranges[0], ranges[1], ranges[2]);
        let (id1, start1, count1) = (ranges[3], ranges[4], ranges[5]);

        assert_eq!(
            [id0, id1],
            [0, 1],
            "buckets are emitted ascending by texture_id"
        );
        assert!(
            count0 > 0 && count1 > 0,
            "both straddling spans emit geometry"
        );
        // Contiguous + total-covering ⇒ the buckets PARTITION the field buffer (no gap, no overlap):
        // the renderer can bind registry[id] and draw [start, start+count) with no leftover verts.
        assert_eq!(start0, 0, "first bucket starts at vertex 0");
        assert_eq!(
            start1, count0,
            "second bucket starts exactly where the first ends"
        );
        assert_eq!(
            count0 + count1,
            total_verts,
            "the buckets cover the whole field buffer"
        );

        // CORRESPONDENCE, not just partition: span 0 ([0,200), tex 0) sits entirely BEFORE span 1
        // ([200,400), tex 1) in arc-length, and v grows with surface_length, so every bucket-0 vertex
        // has a v (RAW now — project-in-shader, no ÷scale needed) at or below every bucket-1 vertex
        // (they touch only at the shared s=200 seam). A broken `filter` that mis-sorted spans into
        // buckets would scramble this.
        let split = (count0 as usize) * FIELD_FLOATS_PER_VERTEX;
        let bucket0_max_v = field[..split]
            .chunks_exact(FIELD_FLOATS_PER_VERTEX)
            .map(|vert| vert[4])
            .fold(f32::MIN, f32::max);
        let bucket1_min_v = field[split..]
            .chunks_exact(FIELD_FLOATS_PER_VERTEX)
            .map(|vert| vert[4])
            .fold(f32::MAX, f32::min);
        assert!(
            bucket0_max_v <= bucket1_min_v + 1e-3,
            "bucket 0 (tex 0, [0,200)) max v {bucket0_max_v} must not exceed bucket 1 (tex 1) min v {bucket1_min_v}"
        );
    }

    #[test]
    fn auto_width_on_a_straight_fills_the_screen() {
        // ∞-width (auto-width) on the MOCK's final straight over-extends to the absolute cap, so an
        // outer corner pushes past the screen edge (|ndc_x| ≥ 1; the GPU then clips).
        //
        // project-in-shader: the buffer is WORLD-SPACE + RAW u now — `u` no longer needs ÷scale to
        // identify an outer corner, but `ndc_x` no longer exists in the buffer at all, so it's
        // reconstructed via the still-pure, still-tested `Camera::project` (fed by `camera_basis()`/
        // `aspect()` — the same inputs the shader reads as uniforms).
        let field = FieldSpan {
            start: 0.0,
            end: None,
            side: Side::Both,
            texture_id: 0,
            sprite: None,
            cell_span: [1, 1],
        };
        let mut engine = Engine::demo_with_fields(vec![field]).expect("MOCK + ∞ apron builds");
        engine.core.position = 500.0;
        let basis = engine.camera_basis();
        let cam = Camera {
            pos: Vec3 {
                x: basis[0],
                y: basis[1],
                z: basis[2],
            },
            forward: Vec3 {
                x: basis[3],
                y: basis[4],
                z: basis[5],
            },
            aspect: engine.aspect(),
        };
        let f = engine.field_buffer();
        assert!(!f.is_empty(), "auto-width must now emit (F2.1 skipped it)");
        let ratio_inner = LANE_WIDTH / FIELD_TILE_M;
        let max_outer_ndcx = f
            .chunks_exact(FIELD_FLOATS_PER_VERTEX)
            .filter(|v| v[3].abs() > ratio_inner + 1e-4) // an OUTER corner (RAW |u| past HALF/TILE)
            .map(|v| {
                let world = Vec3 {
                    x: v[0],
                    y: v[1],
                    z: v[2],
                };
                let (ndc_x, _, _) = cam.project(world).expect("outer corner in front of the camera");
                ndc_x.abs()
            })
            .fold(0.0_f32, f32::max);
        assert!(
            max_outer_ndcx >= 1.0,
            "auto-width must push an outer corner to |ndc_x| ≥ 1 (got {max_outer_ndcx})"
        );
    }
}

mod zero_copy_seam {
    //! Layer-2 zero-copy upload guards. These drive the DENSE deployed fixture (from_polyline), not
    //! just the mock: a mock-only guard green-lights a capacity bound the real route violates.
    use super::*;
    use wasm_engine::consts::{NEAR_PLANE, ViewDistance};
    use wasm_engine::track::TrackPoint;
    use wasm_engine::{FIELD_FLOATS_PER_VERTEX, FieldSpan, Side};

    // The sample index whose [arc(i), arc(i)+view distance) window packs the most samples — the same
    // two-pointer sweep `max_window_floats` maximises over, re-derived here (independent of production
    // sizing on purpose, so the store guard stays non-circular). Shared by the road + field guards below.
    fn densest_window_start(samples: &[TrackPoint]) -> usize {
        let (mut argmax_i, mut max_count, mut j) = (0usize, 0usize, 0usize);
        for i in 0..samples.len() {
            if j < i {
                j = i;
            }
            while j < samples.len() && samples[j].arc_length < samples[i].arc_length + ViewDistance::DEFAULT.metres
            {
                j += 1;
            }
            if j - i > max_count {
                max_count = j - i;
                argmax_i = i;
            }
        }
        argmax_i
    }

    // The deployed track (same fixtures real_world_test.rs uses): from_polyline emits one segment per
    // GPS edge, so its densest view-distance window packs samples tighter than the uniform 0.5 m grid.
    const POLYLINE: &str = include_str!("fixtures/polyline.txt");
    const ELEVATION: &str = include_str!("fixtures/elevation.txt");

    fn deployed() -> Engine {
        // JsError isn't Debug-friendly under native cargo test, so map to a panic explicitly.
        match Engine::from_parts(
            &RouteInput::from_polyline(POLYLINE.trim(), Some(ELEVATION.trim())),
            Vec::new(),
            None,
            Vec::new(),
            None,
            None,
            None,
        ) {
            Ok(e) => e,
            Err(_) => panic!("from_parts failed on the deployed fixture"),
        }
    }

    /// Byte-identical contract: the production refill of the reused `vbuf` yields EXACTLY the floats
    /// the pure `vertex_buffer()` seam produces — both run the single shared `emit_into`. Swept on the
    /// mock track across merged-straight / arc / near-far-clamp windows.
    #[test]
    fn fill_vertex_buffer_is_byte_identical_to_vertex_buffer() {
        for &pos in &[0.0_f32, 40.0, 130.0, 260.0, 500.0] {
            let mut engine = Engine::demo();
            engine.core.position = pos;
            let expected = engine.vertex_buffer();
            let n = engine.fill_vertex_buffer();
            assert_eq!(n, expected.len(), "pos={pos}: float count");
            assert_eq!(
                &engine.road.vbuf[..n],
                expected.as_slice(),
                "pos={pos}: byte-identical"
            );
        }
    }

    /// The capacity fix's core guarantee, ON THE DENSE DEPLOYED TRACK. Two invariants, two sweeps:
    ///
    ///  (A) STABILITY over the whole 658 km route — a coarse full-track sweep proves that on EVERY
    ///      frame the reused `vbuf` neither reallocates (pointer stable ⇒ the `Float32Array::view`
    ///      never dangles) nor overflows the GL store (`max_draw_bytes` ⇒ bufferSubData fits).
    ///
    ///  (B) The guard actually BITES — a coarse even-step sweep can stride right over the densest
    ///      cluster, so (A) alone would still pass against the OLD uniform 321-quad bound that the bug
    ///      under-sized (it would simply never emit a >321 frame). So we first locate the densest
    ///      view-distance window with the same two-pointer `max_window_floats` uses, then drive the
    ///      player so that cluster fills the visible window and assert the emitted frame STRICTLY
    ///      exceeds 321 quads — i.e. the test provably exercises the regime the uniform estimate missed
    ///      (the deployed route peaks at ≈ 327), AND that very frame still fits the track-derived store.
    #[test]
    fn dense_track_view_is_stable_and_fits_the_store() {
        let mut engine = deployed();
        let track_end = engine.core.samples[engine.core.samples.len() - 1].arc_length;
        let store_floats = engine.max_draw_bytes() / 4;
        // quad-index-buffer Phase 1: road emits 4 unique corners/quad (push_quad4!), not 6.
        let floats_per_quad = VERTS_PER_QUAD_INDEXED * FLOATS_PER_VERTEX;

        // Locate the densest window: the sample index i whose [arc(i), arc(i)+view distance) span packs
        // the most samples — the same two-pointer `max_window_floats` maximises over. `center` is where
        // we'll park the cluster's near edge.
        let argmax_i = densest_window_start(&engine.core.samples);
        let center = engine.core.samples[argmax_i].arc_length;

        // Prime the buffer, then pin the pointer + capacity for both sweeps.
        engine.fill_vertex_buffer();
        let cap0 = engine.road.vbuf.capacity();
        let ptr0 = engine.road.vbuf.as_ptr();

        // Reusable per-position check for invariant (A): fill, return the emitted quad count, and assert
        // the store fits and the backing buffer never moved.
        let check = |engine: &mut Engine, pos: f32| -> usize {
            engine.core.position = pos;
            let n = engine.fill_vertex_buffer();
            assert!(
                n <= store_floats,
                "pos={pos:.1}m: {n} floats > GL store {store_floats} — bufferSubData would overflow"
            );
            assert_eq!(
                engine.road.vbuf.capacity(),
                cap0,
                "pos={pos:.1}m: vbuf reallocated (capacity moved)"
            );
            assert_eq!(
                engine.road.vbuf.as_ptr(),
                ptr0,
                "pos={pos:.1}m: vbuf pointer moved — view would dangle"
            );
            n / floats_per_quad
        };

        // (A) Coarse full-track stability sweep.
        let steps = 400usize;
        for k in 0..=steps {
            check(&mut engine, track_end * (k as f32) / (steps as f32));
        }

        // (B) Fine local sweep that marches the dense cluster across the visible window. The peak frame
        // sits when w_lo (= pos + NEAR_PLANE) is just below `center` (cluster at the near edge); a few
        // metres either side covers near/far-clamp boundaries and any far-quad culling on a switchback.
        let mut peak_quads = 0usize;
        let lo = (center - NEAR_PLANE - 4.0).max(0.0);
        let mut pos = lo;
        while pos <= center + 4.0 {
            peak_quads = peak_quads.max(check(&mut engine, pos));
            pos += NEAR_PLANE; // 0.25 m — fine enough to land on the peak window
        }

        let uniform = ((ViewDistance::DEFAULT.metres / SEGMENT_LENGTH) as usize + 1)
            * VERTS_PER_QUAD_INDEXED
            * FLOATS_PER_VERTEX;
        let uniform_quads = uniform / floats_per_quad;
        println!(
            "dense window: argmax_i={argmax_i} center={center:.0}m \
             peak_quads={peak_quads} store_quads={} uniform_quads={}",
            store_floats / floats_per_quad,
            uniform_quads
        );

        // The guard bites: the densest real frame emits MORE quads than the uniform 0.5 m estimate (321)
        // — the exact regime the bug under-sized — and the track-derived store still held it.
        assert!(
            peak_quads > uniform_quads,
            "densest frame emitted {peak_quads} quads — expected > {uniform_quads} (the uniform estimate the bug \
             under-sized); the sweep must provably exercise the dense regime, else it is a no-op guard"
        );
    }

    /// The FIELD twin of the road guard above. `max_field_floats` adds a brand-new per-side + `2·n_spans`
    /// term that NO other test drives, and `fill_field_and_view`'s bound is only a DEV `debug_assert` —
    /// in release an under-size silently reallocates `field_vbuf` (the `Float32Array::view` dangles) or
    /// overflows the GL store. So drive the dense deployed track with a whole-track `Both`/∞ apron and
    /// prove the emitted field NEVER exceeds the construction-time store, and `field_vbuf` never moves —
    /// a coarse full-track sweep (broad) + a fine sweep parking the densest window at the near edge (peak).
    #[test]
    fn dense_track_field_view_fits_the_field_store() {
        let span = FieldSpan {
            start: 0.0,
            end: None,
            side: Side::Both,
            texture_id: 0,
            sprite: None,
            cell_span: [1, 1],
        };
        let mut engine = match Engine::from_parts(
            &RouteInput::from_polyline(POLYLINE.trim(), Some(ELEVATION.trim())),
            vec![span],
            None,
            Vec::new(),
            None,
            None,
            None,
        ) {
            Ok(e) => e,
            Err(_) => panic!("deployed fixture + whole-track apron must build"),
        };
        let store_floats = engine.max_field_draw_bytes() / 4;
        assert!(store_floats > 0, "a declared span ⇒ a non-zero field store");
        let track_end = engine.core.samples[engine.core.samples.len() - 1].arc_length;

        // The densest view-distance window (same two-pointer `max_window_quads` maximises) — where the
        // field, riding the same strips, also peaks.
        let center = engine.core.samples[densest_window_start(&engine.core.samples)].arc_length;

        engine.fill_field_buffer(); // prime, then pin the pointer + capacity for the sweeps
        let cap0 = engine.field.as_ref().unwrap().vbuf.capacity();
        let ptr0 = engine.field.as_ref().unwrap().vbuf.as_ptr();

        let check = |engine: &mut Engine, pos: f32| -> usize {
            engine.core.position = pos;
            let n = engine.fill_field_buffer();
            assert!(
                n <= store_floats,
                "pos={pos:.1}m: field {n} floats > store {store_floats} — view would dangle / bufferSubData overflow"
            );
            assert_eq!(
                engine.field.as_ref().unwrap().vbuf.capacity(),
                cap0,
                "pos={pos:.1}m: field_vbuf reallocated"
            );
            assert_eq!(
                engine.field.as_ref().unwrap().vbuf.as_ptr(),
                ptr0,
                "pos={pos:.1}m: field_vbuf pointer moved — view dangles"
            );
            n
        };

        let mut peak = 0usize;
        // Coarse full-track stability sweep.
        let steps = 500usize;
        for k in 0..=steps {
            peak = peak.max(check(&mut engine, track_end * (k as f32) / (steps as f32)));
        }
        // Fine sweep marching the dense cluster across the visible window (w_lo = pos + NEAR_PLANE just
        // below `center` ⇒ the cluster sits at the near edge — the peak field frame).
        let mut pos = (center - NEAR_PLANE - 4.0).max(0.0);
        while pos <= center + 4.0 {
            peak = peak.max(check(&mut engine, pos));
            pos += NEAR_PLANE;
        }
        println!(
            "dense field: store_floats={store_floats} peak_floats={peak} ({} verts)",
            peak / FIELD_FLOATS_PER_VERTEX
        );
        assert!(
            peak > 0,
            "the whole-track apron must emit field geometry somewhere"
        );
    }
}

mod horizon_backstop {
    //! The sliver-fix guard (Core Principle 1 — test the riskiest geometry behind a seam).
    //! `horizon_ndc_y()` is the per-frame ground/sky split the renderer paints to: ground below it,
    //! sky above. The load-bearing invariant is that a climb LIFTS the horizon above 0 and a flat
    //! track keeps it at ~0 — the s≈649 bug it fixes is the road silhouette on a CLIMB projecting
    //! ABOVE the geometric horizon (ndc_y > 0) while the auto-width field folds slivers open beneath
    //! it. The bun GL-spy only fakes the value (`() => 0.02`); this guards the computation.
    //! These run NATIVE (`cargo test`); the shipped wasm computes the SAME value — `horizon_ndc_y` is
    //! deterministic pure-f32 and IEEE-754 makes wasm == native bit-for-bit, so there is no separate
    //! wasm-target horizon test (not a gap).
    use super::*;
    use wasm_engine::track::{SegmentKind, TrackSegment, integrate_track};

    // A valid engine (demo()) whose sample table is replaced by one long Straight at `slope`.
    // `samples` is `pub` for exactly this test seam; horizon_ndc_y reads only samples + position (no
    // cached construction field), so the swap is sound. The player sits near the foot, a full window
    // of road climbing ahead — the far sample projects through `project` (no far-cull, camera.rs:77).
    fn climbing_engine(slope: f32) -> Engine {
        let mut e = Engine::demo();
        e.core.samples = integrate_track(
            &[TrackSegment {
                length: 220.0,
                kind: SegmentKind::Straight,
                slope,
                slope_rate: 0.0,
            }],
            SEGMENT_LENGTH,
        );
        e.core.position = 10.0;
        e
    }

    #[test]
    fn a_climb_lifts_the_horizon_above_the_flat_baseline() {
        let flat = climbing_engine(0.0).horizon_ndc_y();
        let climb = climbing_engine(0.15).horizon_ndc_y();

        // Flat: the far road meets the geometric horizon from below ⇒ ndc_y ≈ 0, never strongly
        // positive (the eye is CAMERA_HEIGHT above a y=0 road, so Δy < 0 ⇒ ndc_y just under 0).
        assert!(
            flat < 0.02,
            "flat horizon must sit at ~0 (the geometric horizon), got {flat}"
        );
        assert!(
            flat > -0.2,
            "flat horizon must stay near 0, not plunge, got {flat}"
        );
        // Climb: the rising road projects its far silhouette ABOVE the horizon ⇒ ndc_y > 0. This is
        // exactly the band the two-coat backstop must paint as GROUND, else the sky slivers leak.
        assert!(
            climb > 0.0,
            "a climbing road must lift the horizon above 0, got {climb}"
        );
        assert!(
            climb > flat,
            "a climb's horizon must exceed the flat baseline ({climb} !> {flat})"
        );
    }

    #[test]
    fn past_the_track_end_falls_back_to_a_safe_zero() {
        // No visible window (player beyond the road) ⇒ the documented 0.0 fallback — never NaN or
        // −inf, which the renderer would turn into a mis-scissored sky band over the whole canvas.
        let mut e = climbing_engine(0.15);
        e.core.position = e.track_length() + 50.0;
        assert_eq!(
            e.horizon_ndc_y(),
            0.0,
            "past the track end horizon_ndc_y must return 0.0"
        );
    }

    // A sharp bend must NOT spike the horizon off-screen. From roadproject (93).json around s≈1171 the
    // WHOLE sky rendered ground-olive: far down the tight right bend the road loops out of the horizontal
    // field of view, so its edge corners keep a healthy `cz` (0.25–1.85) yet project to `ndc_x` = 19…150
    // — off the SIDE of the screen — while the perspective divide lifts their `ndc_y` to as high as 8.2.
    // A naive max over ALL corners took that as the horizon, pushing `groundRows` to full height so
    // webgl.ts skipped the sky overpaint. The fix gates the horizon on `|ndc_x| ≤ 1` (on-screen only).
    // Swept, NOT sampled at s=1171.0: the animated playhead ranges ~1170.3–1171.1 (display rounds to
    // 1171), and 1171.0 alone is a clean spot that masked the spike (it hit ndc_y=8.2 at s≈1171.08).
    // Re-encoded from that project via the studio codec; aspect 2.2 ≈ the studio's wide viewport (a wider
    // aspect divides ndc_x less ⇒ admits corners further along the curve ⇒ the strictest test).
    #[test]
    fn a_sharp_bend_does_not_spike_the_horizon_off_screen() {
        const POLYLINE: &str = "krtrA{p`fRtJhBvCd@|@Nb@Rb@f@Nd@Dd@Ht@T~BHv@FLFDRDR?JEHIDKl@qJBQFWH[DOJSR]R[TWRQ\\YTMXM\\OLCVIHGAOIEs@BwB@?MHI~As@pAm@hHaD";
        const ELEVATION: &str = "???????{m@zm@?SR??????????????????????b@tA`AjA?z@f@?kJ?";
        let mut e = Engine::from_parts(
            &RouteInput::from_polyline(POLYLINE, Some(ELEVATION)),
            Vec::new(),
            None,
            Vec::new(),
            None,
            None,
            None,
        )
        .expect("build engine from the bug-report route");
        e.set_aspect(2.2);
        // Fine sweep across the whole animated range, not one lucky point.
        let mut worst = f32::NEG_INFINITY;
        let mut at = 0.0;
        let mut s = 1160.0;
        while s < 1185.0 {
            e.seek(s);
            let h = e.horizon_ndc_y();
            if h > worst {
                worst = h;
                at = s;
            }
            s += 0.05;
        }
        // Pre-fix this range peaked at ndc_y ≈ 8.2 (whole sky olive); on-screen the road tops out ~+0.11.
        assert!(
            worst < 1.0,
            "no frame in the s≈1171 bend may fill the screen with ground; worst {worst:.3} @ s={at:.2}"
        );
    }

    // The complementary side: the on-screen gate must NOT eat a LEGITIMATE full-screen ground fill. A road
    // steep enough to fill the screen (horizon ≥ 1 — webgl.ts's "steep climb ⇒ zero-height sky band ⇒
    // no-op") sets its high horizon from a FAR corner pointing STRAIGHT AHEAD (ndc_x ≈ 0, on screen), so
    // the `|ndc_x| ≤ 1` gate keeps it. slope 4.0 (a ~76° wall) ⇒ ndc_y ≈ CAMERA_DEPTH·slope > 1.
    #[test]
    fn a_steep_climb_full_screen_fill_survives_the_gate() {
        let h = climbing_engine(4.0).horizon_ndc_y();
        assert!(
            h >= 1.0,
            "a ~76° wall legitimately fills the screen (horizon ≥ 1, set by a straight-ahead corner); got {h}"
        );
    }
}

mod sky_parallax {
    //! sky-cloud.md Decision 5 — `Engine::sky_parallax()` is the camera-YAW parallax offset
    //! (`u_skyOffset`), the tested twin of `horizon_ndc_y()` (`mod horizon_backstop` above). It uses
    //! `-sin(heading)`: bounded in [-1,1], monotonic while `heading` stays inside (-90°, 90°) — but
    //! `heading` is an ACCUMULATED absolute angle (track.rs), and MOCK's own `κ = -0.02` arc at
    //! `s ∈ [310,410]` swings clean through -90° partway across (`heading` runs -28.6° → -143.2° over
    //! that one segment) — past the pole, `sin` reverses. So this module tests monotonicity on the
    //! MOCK's OTHER two arcs (`κ = ±0.05`, whose ±86° swing stays just inside the safe range) and pins
    //! a tripwire on the ACTUAL shipped route (deployment-service/trackbin.ts) rather than asserting a
    //! universal guarantee the v1 sketch does not make (sky-cloud.md § Sub-tasks: the exact scale is a
    //! tuning spike; this module documents its CURRENT safe envelope, not a promise to extend it).
    use super::*;

    #[test]
    fn a_straight_road_holds_the_offset_constant() {
        let mut e = Engine::demo();
        e.seek(10.0);
        let a = e.sky_parallax();
        e.seek(40.0);
        let b = e.sky_parallax();
        assert_eq!(
            a, b,
            "one constant heading on a straight ⇒ one constant offset"
        );
    }

    #[test]
    fn a_right_turn_sweeps_the_offset_negative_and_monotonically() {
        // MOCK segment 1: Arc{curvature: 0.05} (κ>0 = a RIGHT turn, track.rs) at s∈[50,80): heading
        // sweeps 0 → 1.5 rad (≈86°) — inside (-90°,90°), so sin stays monotonic across the WHOLE arc.
        let mut e = Engine::demo();
        e.seek(50.0);
        let start = e.sky_parallax();
        assert!(
            start.abs() < 1e-4,
            "heading 0 at the arc's start ⇒ offset ≈ 0, got {start}"
        );

        let mut prev = start;
        let mut s = 51.0;
        while s < 80.0 {
            e.seek(s);
            let cur = e.sky_parallax();
            assert!(
                cur <= prev + 1e-6,
                "a right turn must sweep the offset monotonically negative (non-increasing); \
                 at s={s} got {cur} after {prev}"
            );
            prev = cur;
            s += 1.0;
        }
        assert!(
            prev < -0.1,
            "a ~86° right turn must move the offset clearly negative, got {prev}"
        );
    }

    #[test]
    fn a_left_turn_sweeps_the_offset_positive_and_monotonically() {
        // MOCK segment 3: Arc{curvature: -0.05} (a LEFT turn) at s∈[130,160): heading sweeps 1.5 → 0
        // rad — the RETURN leg of the same heading swing segment 1 walked outward, still fully inside
        // the safe (-90°,90°) range. The offset starts clearly negative (heading ≈86°, mirroring where
        // the right turn ended) and recovers monotonically back toward 0 (heading 0).
        let mut e = Engine::demo();
        e.seek(130.0);
        let start = e.sky_parallax();
        assert!(
            start < -0.1,
            "heading ≈86° at the arc's start ⇒ offset clearly negative, got {start}"
        );

        let mut prev = start;
        let mut s = 131.0;
        while s < 160.0 {
            e.seek(s);
            let cur = e.sky_parallax();
            assert!(
                cur >= prev - 1e-6,
                "a left turn must sweep the offset monotonically positive (non-decreasing) — the \
                 opposite direction of a right turn; at s={s} got {cur} after {prev}"
            );
            prev = cur;
            s += 1.0;
        }
        assert!(
            prev.abs() < 0.1,
            "a left turn back to heading 0 must recover the offset near 0, got {prev}"
        );
    }

    /// The mutation-killed tripwire (DO_AND_DONTS.md "a correct-today gap is ADVISORY + a
    /// mutation-killed tripwire"): `sky_parallax`'s v1 formula (`-sin(heading)`) is monotonic only
    /// inside `heading ∈ (-90°, 90°)` — past it, `sin` reverses and the cloud would sweep backward
    /// mid-turn (see the module doc). This pins the ACTUAL shipped route (deployment-service's
    /// `trackbin.ts` — the exact `fixture()` polyline from `core_flavor_wasm_test.rs`, reused verbatim)
    /// well inside that safe range (measured max |heading| ≈ 22.2°). If a future route ever approaches
    /// the bound, THIS test reds first — before a player ever sees the reversal — and is the signal to
    /// revisit the formula (e.g. heading itself as the offset, with an x-periodic lobe field).
    #[test]
    fn the_shipped_route_heading_stays_well_inside_the_safe_sin_range() {
        let e = Engine::from_parts(
            &RouteInput::from_polyline("_p~iF~ps|U_ulLnnqC_mqNvxq`@", None), // deployment-service/trackbin.ts's exact polyline
            Vec::new(),
            None,
            Vec::new(),
            None,
            None,
            None,
        )
        .expect("build the shipped route");
        let safe_bound_rad = 60.0_f32.to_radians(); // 60° — well short of the 90° pole
        for p in e.samples() {
            assert!(
                p.heading.abs() < safe_bound_rad,
                "shipped route heading {} rad ({:.1}°) approaches the sin() pole — revisit \
                 sky_parallax's formula",
                p.heading,
                p.heading.to_degrees()
            );
        }
    }
}

// ── span_strip_range (the field A+B restructure's strip-index search) ────────────────────────────────
mod span_strip_range_tests {
    use wasm_engine::span_strip_range;
    use wasm_engine::track::TrackPoint;
    use wasm_engine::vec::Vec3;

    // A synthetic window of interior breakpoints at the given arc-lengths (span_strip_range reads only
    // arc_length; the other fields are immaterial).
    fn win_at(arcs: &[f32]) -> Vec<TrackPoint> {
        arcs.iter()
            .map(|&a| TrackPoint {
                arc_length: a,
                center: Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: a,
                },
                heading: 0.0,
                curvature: 0.0,
                surface_length: a,
                half_width: 4.0, // immaterial here (span_strip_range reads only arc_length)
                divider_pattern: wasm_engine::DividerPattern::Dashed, // immaterial too (style unused here)
                divider_color: [1.0, 1.0, 1.0],
                dash_on: 3.0,
                dash_gap: 9.0,
            })
            .collect()
    }

    #[test]
    fn pins_the_overlapping_strip_index_range() {
        // win = the window's interior breakpoints; strip qi spans [B[qi], B[qi+1]) with
        // B = [w_lo, win.., w_hi] (len+1 strips, qi 0..=len). span_strip_range is independent of the outer
        // edges: qi_lo = #{win.arc ≤ a}, qi_hi = min(#{win.arc < b}, len). Hand-derived cases lock the
        // ≤/< boundary handling (an off-by-one in either predicate flips one of these):
        let win = win_at(&[150.0, 200.0, 250.0]); // len 3 ⇒ strips qi 0..=3
        let cases: &[(f32, f32, (usize, usize))] = &[
            (170.0, 240.0, (1, 2)), // the draft's worked example — strips 1 and 2
            (50.0, 240.0, (0, 2)),  // starts before win[0] ⇒ strip 0; reaches into strip 2
            (170.0, 500.0, (1, 3)), // ends past win[last] ⇒ through strip 3 (= interior)
            (50.0, 500.0, (0, 3)),  // the whole window
            (300.0, 350.0, (3, 3)), // past the last breakpoint ⇒ degenerate [3,3] (emit_field_span's cut drops it)
            (10.0, 40.0, (0, 0)),   // before win[0] ⇒ degenerate [0,0] (the cut drops it)
            (200.0, 200.0, (2, 1)), // empty span (a == b) ⇒ qi_lo > qi_hi ⇒ the `..=` loop is empty
        ];
        for &(a, b, expected) in cases {
            assert_eq!(span_strip_range(&win, a, b), expected, "span [{a}, {b})");
        }
    }
}

mod field_atlas_cells {
    //! v1.1 atlas-cell ground (scenery-atlas-cells P2) → v1.2 (field-owned atlas): a `sprite`-set field
    //! span samples `fields_atlas` — its OWN grid, independent of `scenery.atlas` (fields render with zero
    //! scenery declared at all) — fract-tiled into the ½-texel-inset sub-rect, instead of a REPEAT tile.
    //! Rust gates: a FILE-only scene emits NO atlas buckets (the byte-identical file path is untouched —
    //! the existing `field_emit`/`field_config` tests carry the rest of that proof); an atlas-cell span
    //! records the sub-rect from `grid_cell_uv` (the objects' UV twin, against `fields_atlas` instead of
    //! `scenery.atlas`); the fract-tile FRAGMENT formula (the GLSL mirror) stays inside the inset sub-rect
    //! AND tiles; and E5/E6 rejects a bad block / a missing atlas / bad atlas dims.
    use super::*;
    use wasm_engine::{AtlasGrid, FieldError, FieldSpan, Side, grid_cell_uv, validate_field_atlas_cells};

    const POLYLINE: &str = include_str!("fixtures/polyline.txt");
    // The field's OWN 4×4 / 256² atlas (64-texel cells) — independent of any scenery atlas (v1.2).
    const ATLAS: AtlasGrid = AtlasGrid {
        cols: 4,
        rows: 4,
        px_width: 256,
        px_height: 256,
    };

    /// A field span in ATLAS-CELL mode: samples cell `sprite` (block `cell_span`) of `fields_atlas`.
    fn atlas_field(sprite: u16, cell_span: [u32; 2]) -> FieldSpan {
        FieldSpan {
            start: 0.0,
            end: None,
            side: Side::Both,
            texture_id: 0,
            sprite: Some(sprite),
            cell_span,
        }
    }

    fn file_field(side: Side, end: Option<f32>) -> FieldSpan {
        FieldSpan {
            start: 0.0,
            end,
            side,
            texture_id: 0,
            sprite: None,
            cell_span: [1, 1],
        }
    }

    /// Build with NO scenery at all — proving atlas-cell ground needs none (the whole point of the
    /// field-owned-atlas decoupling: the old cross-member design required a `SceneryConfig` just to carry
    /// the shared grid; this one carries its own).
    fn build(fields: Vec<FieldSpan>, fields_atlas: Option<AtlasGrid>) -> Engine {
        Engine::from_parts(
            &RouteInput::from_polyline(POLYLINE.trim(), None),
            fields,
            fields_atlas,
            Vec::new(),
            None,
            None,
            None,
        )
        .expect("a valid atlas-cell field config must build")
    }

    #[test]
    fn file_only_scene_emits_no_atlas_buckets() {
        // (Gate a, thin layer) A file-mode span (sprite None) fills the FILE ranges and leaves the atlas
        // ranges EMPTY — the file path is untouched (the existing field tests carry the byte-for-byte pins).
        let mut e = build(vec![file_field(Side::Both, None)], None);
        e.core.position = 0.0;
        e.fill_field_buffer();
        assert!(
            !e.field_draw_ranges().is_empty(),
            "a file span emits FILE buckets"
        );
        assert!(
            e.field_atlas_draw_ranges().is_empty(),
            "a file-only scene emits NO atlas buckets"
        );
    }

    #[test]
    fn atlas_cell_span_emits_its_grid_cell_uv_sub_rect() {
        // An atlas-cell span records [u0, v0, u1, v1, start, count] where the sub-rect = grid_cell_uv(sprite,
        // cell_span, atlas) — the SAME formula the objects use, against `fields_atlas` (NO scenery declared
        // at all). A 2×2 block at cell 5.
        let mut e = build(vec![atlas_field(5, [2, 2])], Some(ATLAS));
        e.core.position = 0.0;
        e.fill_field_buffer();
        let atlas = e.field_atlas_draw_ranges();
        assert!(
            e.field_draw_ranges().is_empty(),
            "an atlas-cell span emits NO file buckets"
        );
        assert_eq!(
            atlas.len(),
            6,
            "one atlas-cell span ⇒ one [u0,v0,u1,v1,start,count] bucket"
        );
        let [u0, v0, u1, v1] = grid_cell_uv(5, [2, 2], &ATLAS);
        assert_eq!(
            &atlas[..4],
            &[u0, v0, u1, v1],
            "the sub-rect = grid_cell_uv(sprite, cell_span, atlas)"
        );
        assert_eq!(atlas[4], 0.0, "the first bucket starts at vertex 0");
        assert!(
            atlas[5] > 0.0,
            "the bucket emitted field geometry (count > 0)"
        );
    }

    #[test]
    fn file_and_atlas_spans_coexist_in_one_scene() {
        // Mixing: a file span (Left) + an atlas-cell span (Right, cell 3), non-overlapping sides. The FILE
        // bucket goes to field_draw_ranges, the ATLAS bucket to field_atlas_draw_ranges — separate seams, one buf.
        let mut atlas_span = atlas_field(3, [1, 1]);
        atlas_span.side = Side::Right;
        atlas_span.end = Some(2000.0);
        let mut e = build(
            vec![file_field(Side::Left, Some(2000.0)), atlas_span],
            Some(ATLAS),
        );
        e.core.position = 0.0;
        e.fill_field_buffer();
        assert!(
            !e.field_draw_ranges().is_empty(),
            "the file span ⇒ a file bucket"
        );
        assert!(
            !e.field_atlas_draw_ranges().is_empty(),
            "the atlas-cell span ⇒ an atlas bucket"
        );
    }

    #[test]
    fn atlas_cell_fract_tiles_within_the_inset_sub_rect() {
        // (Gate b) The fragment MIRROR: cellUV = mix(rect.xy, rect.zw, fract(worldUV)) must stay INSIDE the
        // ½-texel-inset sub-rect for ANY world-tile coord AND actually TILE (fract wraps 1→0). Mirrors the
        // GLSL in field-atlas.frag.glsl (the Double-stripe Rust-unit precedent — no GL needed).
        let [u0, v0, u1, v1] = grid_cell_uv(5, [2, 2], &ATLAS);
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let fract = |x: f32| x - x.floor();
        // Sweep world UVs across dozens of tiles (foreshortened ground reaches large coords near the horizon).
        for i in 0..200 {
            let cu = mix(u0, u1, fract(i as f32 * 0.37));
            let cv = mix(v0, v1, fract(i as f32 * 0.19));
            assert!(
                cu >= u0 - 1e-6 && cu <= u1 + 1e-6,
                "cellU {cu} left the inset sub-rect [{u0}, {u1}]"
            );
            assert!(
                cv >= v0 - 1e-6 && cv <= v1 + 1e-6,
                "cellV {cv} left the inset sub-rect [{v0}, {v1}]"
            );
        }
        // It TILES: world coords 0.0 and 1.0 map to the SAME cellU (fract wraps) — the repeat the mode needs.
        assert!(
            (mix(u0, u1, fract(0.0)) - mix(u0, u1, fract(1.0))).abs() < 1e-6,
            "fract tiles: u=0 ≡ u=1"
        );
        // The sub-rect is a PROPER inset (u0 < u1, v0 < v1) ⇒ tiling fills a real cell, not a degenerate point.
        assert!(u0 < u1 && v0 < v1, "the inset sub-rect is non-degenerate");
    }

    #[test]
    fn e5_rejects_no_atlas_and_overflow_and_accepts_a_fit() {
        // E5 (pure, v1.2: fields_atlas is the field's OWN grid, no scenery involved): an atlas-cell span
        // with NO atlas (the D-P2-b delta) rejects; a block off the grid rejects; a fitting block passes;
        // a FILE span (sprite None) is atlas-agnostic.
        let fits = atlas_field(0, [2, 2]); // cell 0 + 2×2 fits the 4×4 grid
        let overflow = atlas_field(3, [2, 1]); // cell 3 = col 3; col 3 + 2 = 5 > cols 4 ⇒ off the grid
        let zero_span = atlas_field(0, [0, 1]); // a zero span component
        assert_eq!(
            validate_field_atlas_cells(&[fits], None),
            Err(FieldError::AtlasCell),
            "sprite-set span + no atlas ⇒ E5 (the D-P2-b delta)"
        );
        assert_eq!(
            validate_field_atlas_cells(&[file_field(Side::Both, None)], None),
            Ok(()),
            "a file span needs no atlas"
        );
        assert_eq!(
            validate_field_atlas_cells(&[fits], Some(ATLAS)),
            Ok(()),
            "a block that fits passes E5"
        );
        assert_eq!(
            validate_field_atlas_cells(&[overflow], Some(ATLAS)),
            Err(FieldError::AtlasCell),
            "a block off the grid ⇒ E5"
        );
        assert_eq!(
            validate_field_atlas_cells(&[zero_span], Some(ATLAS)),
            Err(FieldError::AtlasCell),
            "a zero cellSpan component ⇒ E5"
        );
    }

    #[test]
    fn e6_rejects_a_declared_atlas_with_bad_dims() {
        // E6 (v1.2, the `SceneryError::AtlasDims`/O1 twin, now against `fields_atlas` instead of
        // `scenery.atlas`): checked BEFORE any per-span cell math, so a degenerate declared grid never
        // reaches the `sprite % cols` division — bounds ARE the guard against a div-by-zero, not luck.
        // The cell-count bound is the same O1 rule (one home: `AtlasGrid::dims_bad`) — a grid past
        // `MAX_ATLAS_CELLS`, and one whose cols·rows would overflow u32, reject here too.
        let zero_cols = AtlasGrid { cols: 0, rows: 4, px_width: 256, px_height: 256 };
        let zero_rows = AtlasGrid { cols: 4, rows: 0, px_width: 256, px_height: 256 };
        let non_divisible = AtlasGrid { cols: 3, rows: 4, px_width: 256, px_height: 256 }; // 256 % 3 ≠ 0
        let too_many_cells = AtlasGrid { cols: 257, rows: 257, px_width: 257, px_height: 257 };
        let overflow = AtlasGrid { cols: 3_000_000_000, rows: 2, px_width: 3_000_000_000, px_height: 2 };
        for bad in [zero_cols, zero_rows, non_divisible, too_many_cells, overflow] {
            assert_eq!(
                validate_field_atlas_cells(&[], Some(bad)),
                Err(FieldError::AtlasDims),
                "{bad:?} is a degenerate/non-divisible/oversized grid ⇒ E6, even with zero field spans to check"
            );
        }
        assert_eq!(
            validate_field_atlas_cells(&[], Some(ATLAS)),
            Ok(()),
            "a sane declared grid passes E6 even unused (no spans) — the validate_scenery O1 precedent"
        );
        // The bound does not tighten the grid it protects: exactly MAX_ATLAS_CELLS cells is valid.
        let at_cap = AtlasGrid { cols: 256, rows: 256, px_width: 256, px_height: 256 };
        assert_eq!(
            validate_field_atlas_cells(&[], Some(at_cap)),
            Ok(()),
            "a 256×256 grid (65,536 cells = MAX_ATLAS_CELLS) passes E6"
        );
    }
}

/// The view distance is a setting of the engine (view-distance.md): the road/field window's
/// reach, the two stores' size and every far bound derive from the one value an engine is built
/// with. `None` = the default, 200 m; the old 160 m is requested explicitly and keeps the committed
/// stores' base size.
mod view_distance_setting {
    use wasm_engine::consts::ViewDistance;
    use wasm_engine::{Engine, decode_config};

    /// Two engines from `track.bin`'s own config — route, lanes, fields, scenery and text exactly
    /// as the committed file declares them — differing in the view distance alone. The lane spans'
    /// segment splits are part of the sample table, so a store size is a property of the WHOLE
    /// config, not of its route alone.
    fn engines(view: Option<f32>) -> (Engine, Engine) {
        let build = |view: Option<f32>| {
            let cfg =
                decode_config(include_bytes!("fixtures/track.bin")).expect("track.bin decodes");
            Engine::from_parts(
                &cfg.route,
                cfg.fields,
                cfg.fields_atlas,
                cfg.lane_spans,
                cfg.scenery,
                cfg.text,
                view,
            )
            .expect("track.bin's config builds")
        };
        (build(Some(160.0)), build(view))
    }

    #[test]
    fn the_stores_grow_with_the_view_distance() {
        // The 160 m sizes are the COMMITTED stores (the baseline gate's `stores` line derives from
        // them: 62,784 B = 327 quads × 4 × 12 floats × 4 B).
        let (base, default) = engines(None);
        assert_eq!(
            base.max_draw_bytes(),
            62_784,
            "the road store at an explicit 160 m"
        );
        assert_eq!(
            base.max_field_draw_bytes(),
            57_440,
            "the field store at an explicit 160 m"
        );
        // The default (200 m) and the RFC's measured 200 m stores are the same: 327 → 407 road
        // quads, the field +22.3 %.
        assert_eq!(
            default.max_draw_bytes(),
            78_144,
            "the road store at the 200 m default"
        );
        assert_eq!(
            default.max_field_draw_bytes(),
            70_240,
            "the field store at the 200 m default"
        );
    }

    #[test]
    fn a_view_distance_that_is_not_a_positive_number_is_refused() {
        // The rule's ONE home is the checked constructor: each refusal IS the stable code, typed.
        // (The refusal through `from_parts` — nothing is built — is pinned at the SEAM, in
        // absent_layer_wasm_test: `JsError::new` needs the wasm intrinsics, so a native test cannot
        // construct or read an error path of the engine at all.)
        for view in [f32::NAN, f32::INFINITY, 0.0, -1.0] {
            assert_eq!(
                ViewDistance::metres(view),
                Err("VIEW_DISTANCE"),
                "a view distance of {view} is refused with the code"
            );
        }
        // A finite positive value passes the same constructor.
        assert_eq!(
            ViewDistance::metres(200.0),
            Ok(ViewDistance { metres: 200.0 })
        );
    }
}
