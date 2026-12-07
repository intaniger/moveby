//! The test-only Engine API, segregated off the inherent `impl Engine` into one extension trait.
//! These methods — the allocating vertex producers (`vertex_buffer`/`field_buffer`/`scenery_buffer`/
//! `text_buffer`), the native `fill_*_buffer` refill entries, and the `demo*` MOCK constructors — are the
//! `cargo test` surface (the byte-identical references the zero-copy path is checked against, plus the
//! known-geometry MOCK track). Rust-`pub` but never `#[wasm_bindgen]`, so they are absent from the JS
//! surface and DCE'd from the shipped `.wasm`. A `pub` trait (not `pub(crate)`): `tests/` are SEPARATE
//! crates, so the API they reach must be crate-`pub`; the internals it calls stay `pub(crate)`.

use crate::base::consts::{SEGMENT_LENGTH, ViewDistance};
use crate::base::atlas::AtlasGrid;
use crate::layers::field::schema::{resolve_and_validate_fields, validate_field_atlas_cells};
use crate::layers::scenery::schema::{SceneryConfig, SceneryObject};
use crate::layers::text::schema::TextConfig;
use crate::route::schema::LaneSpan;
use crate::core::Core;
use crate::layers::scenery::SceneryLayer;
use crate::layers::text::TextLayer;
use crate::route::track::{
    SegmentKind, TrackPoint, TrackSegment, assign_lane_types, assign_lane_widths,
    horizontal_length, integrate_track, lane_breakpoints, split_segments_at, validate_lanes,
};
use crate::{Engine, FieldSpan};
use wasm_bindgen::prelude::*;

/// The hand-authored demo track driven by `Engine::demo()`. (The deployed page builds from a polyline
/// instead — see `Engine::from_parts` / the `new(config)` constructor.) Kept as data, not inline in the constructor.
pub const MOCK_SEGMENTS: [TrackSegment; 8] = [
    TrackSegment {
        length: 50.0,
        kind: SegmentKind::Straight,
        slope: 0.0,
        slope_rate: 0.0,
    },
    TrackSegment {
        length: 30.0,
        kind: SegmentKind::Arc { curvature: 0.05 },
        slope: 0.2,
        slope_rate: 0.0,
    },
    TrackSegment {
        length: 50.0,
        kind: SegmentKind::Straight,
        slope: 0.06,
        slope_rate: 0.0,
    },
    TrackSegment {
        length: 30.0,
        kind: SegmentKind::Arc { curvature: -0.05 },
        slope: 0.2,
        slope_rate: 0.0,
    },
    TrackSegment {
        length: 100.0,
        kind: SegmentKind::Straight,
        slope: 0.08, // climb's slope EASES +8% → 0 by the crest (s=260), not a constant +8%…
        slope_rate: -0.0008, // r = (0 − 0.08)/100 ⇒ slope reaches 0 exactly at the crest (rounded approach)
    },
    TrackSegment {
        length: 50.0,
        kind: SegmentKind::Arc { curvature: -0.01 },
        slope: 0.0, // descent STARTS at the crest's 0 slope (C¹ — no roof-peak crease) and…
        slope_rate: -0.0016, // …eases 0 → −8% over 50 m: the down-slope of a smooth dome
    },
    TrackSegment {
        length: 100.0,
        kind: SegmentKind::Arc { curvature: -0.02 },
        slope: 0.0,
        slope_rate: 0.0,
    },
    TrackSegment {
        length: 1000.0,
        kind: SegmentKind::Straight,
        slope: -0.02, // long gentle runout descent
        slope_rate: 0.0,
    },
];

/// The test-only Engine API (see the module doc). `use wasm_engine::EngineTestExt;` in a `tests/` file
/// brings them all into scope; the `demo*` associated fns resolve as `Engine::demo()` only when imported.
pub trait EngineTestExt {
    fn demo() -> Engine;
    fn demo_with_fields(fields: Vec<FieldSpan>) -> Result<Engine, JsError>;
    fn demo_with_field_atlas(fields: Vec<FieldSpan>, atlas: AtlasGrid) -> Result<Engine, JsError>;
    fn demo_with_lanes(lane_spans: Vec<LaneSpan>) -> Result<Engine, JsError>;
    fn demo_with_scenery(scenery: SceneryConfig) -> Result<Engine, JsError>;
    fn demo_with_text(text: TextConfig) -> Result<Engine, JsError>;
    fn vertex_buffer(&self) -> Vec<f32>;
    /// The interpolated sample table the per-frame emit walks — the forward-cursor byte-identical pin (emit-hotpath-bounds §①).
    fn samples(&self) -> &[TrackPoint];
    fn field_buffer(&self) -> Vec<f32>;
    fn scenery_buffer(&self) -> Vec<f32>;
    fn text_buffer(&self) -> Vec<f32>;
    fn fill_vertex_buffer(&mut self) -> usize;
    fn fill_field_buffer(&mut self) -> usize;
    fn fill_scenery_buffer(&mut self) -> usize;
    fn fill_text_buffer(&mut self) -> usize;
    /// The camera `[pos.x, pos.y, pos.z, forward.x, forward.y, forward.z]` as a `Vec`: what `fill_camera`
    /// writes, read natively. The same values, the same order.
    fn camera_basis(&self) -> Vec<f32>;
    /// The three cached draw-range lists, copied out as `Vec`s. The JS surface returns views of them
    /// (`field_draw_ranges_view` and its two twins), which a native test cannot build.
    fn field_draw_ranges(&self) -> Vec<u32>;
    fn field_atlas_draw_ranges(&self) -> Vec<f32>;
    fn text_draw_ranges(&self) -> Vec<f32>;
    /// The frame's light uniforms as `fill_lights` wrote them, copied out. The JS surface gives the
    /// scratch's address (`lights_ptr`), which a native test cannot view the same way.
    fn light_uniforms(&self) -> Vec<f32>;
    /// The frame's glow quads, refilled as `fill_glow_and_view` refills them, and copied out.
    fn glow_buffer(&mut self) -> Vec<f32>;
}

impl EngineTestExt for Engine {
    /// The hand-authored MOCK demo track — a Rust-only helper (plain impl ⇒ off the JS surface, DCE'd
    /// from the shipped `.wasm`). The deployed page builds from a polyline via `new(config)`; only
    /// `cargo test` and local demos want the MOCK.
    fn demo() -> Engine {
        Self::demo_with_fields(Vec::new()).expect("the empty-field MOCK demo always builds")
    }

    /// The MOCK demo track WITH field spans (`demo()` is the no-field case). Validates the spans
    /// against the MOCK track length (E1–E6) exactly like `from_parts`, so `tests/` (and local demos)
    /// can build a known-geometry track — the long final straight, the κ=−0.02 arc — carrying a field.
    /// Plain impl: Rust-`pub` for `tests/`, off the JS surface.
    fn demo_with_fields(fields: Vec<FieldSpan>) -> Result<Engine, JsError> {
        let samples = integrate_track(&MOCK_SEGMENTS, SEGMENT_LENGTH);
        let track_length = samples[samples.len() - 1].arc_length;
        let field_spans = resolve_and_validate_fields(fields, track_length)
            .map_err(|e| JsError::new(e.code()))?;
        Ok(Engine::from_core(
            Core::new(samples, ViewDistance::DEFAULT),
            field_spans,
            None,
        ))
    }

    /// The MOCK demo track WITH ATLAS-CELL field spans + their OWN atlas grid (v1.2, field-owned atlas) —
    /// `demo_with_fields` is the FILE-mode-only case (no atlas to validate). Runs the SAME E5/E6 gate
    /// `from_parts` runs (`validate_field_atlas_cells`), so `tests/` can build a known-geometry track
    /// carrying atlas-cell ground independent of any scenery. Plain impl: Rust-`pub` for `tests/`, off the
    /// JS surface.
    fn demo_with_field_atlas(fields: Vec<FieldSpan>, atlas: AtlasGrid) -> Result<Engine, JsError> {
        let samples = integrate_track(&MOCK_SEGMENTS, SEGMENT_LENGTH);
        let track_length = samples[samples.len() - 1].arc_length;
        let field_spans = resolve_and_validate_fields(fields, track_length)
            .map_err(|e| JsError::new(e.code()))?;
        validate_field_atlas_cells(&field_spans, Some(atlas))
            .map_err(|e| JsError::new(e.code()))?;
        Ok(Engine::from_core(
            Core::new(samples, ViewDistance::DEFAULT),
            field_spans,
            Some(atlas),
        ))
    }

    /// The MOCK demo track WITH lane spans (`demo()` is the no-lane case) — runs the SAME lane pipeline as
    /// `from_parts` (validate L1–L6 → split at every span boundary + width taper → integrate → assign
    /// per-sample width AND divider style) on the MOCK segments, so `tests/` can emit the per-span divider
    /// STYLE on the known opening straight (seg 0). Plain impl: Rust-`pub` for `tests/`, off the JS surface.
    fn demo_with_lanes(lane_spans: Vec<LaneSpan>) -> Result<Engine, JsError> {
        let seg_total = horizontal_length(&MOCK_SEGMENTS);
        let lane_spans =
            validate_lanes(lane_spans, seg_total).map_err(|e| JsError::new(e.code()))?;
        // split_segments_at reconstructs the segments 1:1 when breakpoints are empty (no `to_vec`/Clone needed).
        let segments = split_segments_at(&MOCK_SEGMENTS, &lane_breakpoints(&lane_spans, seg_total));
        let mut samples = integrate_track(&segments, SEGMENT_LENGTH);
        if !lane_spans.is_empty() {
            assign_lane_widths(&mut samples, &lane_spans, seg_total);
            assign_lane_types(&mut samples, &lane_spans);
        }
        Ok(Engine::from_core(
            Core::new(samples, ViewDistance::DEFAULT),
            Vec::new(),
            None,
        ))
    }

    /// The MOCK demo track WITH scenery objects (`demo()` is the no-scenery case) — validates the config
    /// against the MOCK track length (O1–O11) exactly like `from_parts`, then sizes the zero-copy scenery
    /// store, so `tests/` (and local demos) can emit billboards on the known MOCK geometry (the flat early
    /// straight at seg 0, the crest). Plain impl: Rust-`pub` for `tests/`, off the JS surface.
    fn demo_with_scenery(scenery: SceneryConfig) -> Result<Engine, JsError> {
        let samples = integrate_track(&MOCK_SEGMENTS, SEGMENT_LENGTH);
        let mut engine = Engine::from_core(Core::new(samples, ViewDistance::DEFAULT), Vec::new(), None);
        let layer = SceneryLayer::new(&engine.core, scenery).map_err(|e| JsError::new(e.code()))?;
        engine.install_layers(Some(layer), None);
        Ok(engine)
    }

    /// Pure allocating vertex producer — the deterministic `cargo test` reference the zero-copy path is
    /// checked byte-identical against (both run the single shared `RoadLayer::emit`). Plain impl: Rust-`pub` for
    /// the `tests/` crate, NOT on the JS surface ⇒ unreachable from the `#[wasm_bindgen]` roots, so it is
    /// dead-code-eliminated from the shipped `.wasm` (production uploads via `fill_and_view`).
    fn vertex_buffer(&self) -> Vec<f32> {
        let mut buf = Vec::with_capacity(self.road.max_floats);
        self.road.emit(&self.core, &mut buf);
        buf
    }

    /// The interpolated sample table the per-frame emit walks (emit-hotpath-bounds §① cursor pin).
    fn samples(&self) -> &[TrackPoint] {
        &self.core.samples
    }

    /// Refill the reused `vbuf`; return the float count — the `cargo test` entry for the byte-identical
    /// contract (`vbuf[..n] == vertex_buffer()`). Plain impl: Rust-`pub` for `tests/`, off the JS surface
    /// (production uses `fill_and_view`).
    fn fill_vertex_buffer(&mut self) -> usize {
        self.refill();
        self.road.vbuf.len()
    }

    /// The MOCK demo track WITH text labels (`demo()` is the no-text case) — validates the config against
    /// the MOCK track length (T1–T6) exactly like `from_parts`, then lays out + sizes the zero-copy text
    /// store, so `tests/` can emit glyph billboards on the known MOCK geometry. Plain impl: Rust-`pub` for
    /// `tests/`, off the JS surface.
    fn demo_with_text(text: TextConfig) -> Result<Engine, JsError> {
        let samples = integrate_track(&MOCK_SEGMENTS, SEGMENT_LENGTH);
        let mut engine = Engine::from_core(Core::new(samples, ViewDistance::DEFAULT), Vec::new(), None);
        let layer = TextLayer::new(&engine.core, text).map_err(|e| JsError::new(e.code()))?;
        engine.install_layers(None, Some(layer));
        Ok(engine)
    }

    /// Pure allocating FIELD vertex producer — the `cargo test` seam for the textured-ground emit,
    /// mirroring `vertex_buffer` for the road. Grouped by `texture_id` (see `field_draw_ranges`).
    /// Empty when no spans are declared (the road-only baseline). Plain impl: Rust-`pub` for `tests/`,
    /// off the JS surface (production uploads via the zero-copy field view).
    fn field_buffer(&self) -> Vec<f32> {
        let mut buf = Vec::new();
        let mut ranges = Vec::new();
        let mut atlas_ranges = Vec::new(); // atlas-cell buckets — discarded here (this seam pins the VERTS);
        if let Some(field) = &self.field {
            field.emit(&self.core, &mut buf, &mut ranges, &mut atlas_ranges); // atlas-cell tests read field_atlas_draw_ranges()
        }
        buf
    }

    /// Refill the field layer’s `vbuf` + `ranges`; return the float count — the NATIVE `cargo test`
    /// entry to the production refill path (`fill_field_and_view` is wasm-only: it returns a `js_sys`
    /// type). After it, the layer's `vbuf[..n]` is this frame's field geometry and `field_draw_ranges()` its
    /// buckets. The road `fill_vertex_buffer` twin; off the JS surface (production uses the view).
    fn fill_field_buffer(&mut self) -> usize {
        self.refill_field();
        self.field.as_ref().map_or(0, |field| field.vbuf.len())
    }

    /// Refill the scenery layer’s `vbuf`; return the float count — the NATIVE `cargo test` entry to the
    /// production refill path (`fill_scenery_and_view` is wasm-only: it returns a `js_sys` type). After it,
    /// the layer's `vbuf[..n]` is this frame's billboard geometry. The field `fill_field_buffer` twin; plain
    /// impl ⇒ Rust-`pub` for `tests/`, off the JS surface (production uses the view).
    fn fill_scenery_buffer(&mut self) -> usize {
        self.refill_scenery();
        self.scenery
            .as_ref()
            .map_or(0, |scenery| scenery.vbuf.len())
    }

    /// Pure `cargo test` seam for the text emit — the deterministic glyph-billboard verts the GL pass
    /// uploads (the scenery `scenery_buffer` twin). Emits 4 unique corners per VISIBLE glyph quad
    /// (`[ndc_x, ndc_y, scale, uScaled, vScaled]`, stride TEXT_FLOATS_PER_VERTEX — text is the one pass
    /// still projected in Rust). The per-label draw ranges
    /// (color) ride `text_draw_ranges()` after a `fill_text_buffer`. Empty when no text is declared,
    /// or none is in view. Rust-`pub` for `tests/`, off the JS surface (production uploads via the view).
    fn text_buffer(&self) -> Vec<f32> {
        let mut buf = Vec::new();
        let mut ranges = Vec::new();
        let values = self.text_values().to_vec();
        if let Some(text) = &self.text {
            text.emit(&self.core, &values, &mut buf, &mut ranges);
        }
        buf
    }

    /// Refill the text layer’s `vbuf` (+ `ranges`); return the float count — the NATIVE `cargo test`
    /// entry to the production refill path (`fill_text_and_view` is wasm-only: it returns a `js_sys` type).
    /// After it, the layer's `vbuf[..n]` is this frame's glyph geometry and `text_draw_ranges()` its per-label
    /// buckets. The scenery `fill_scenery_buffer` twin; off the JS surface (production uses the view).
    fn fill_text_buffer(&mut self) -> usize {
        self.refill_text();
        self.text.as_ref().map_or(0, |text| text.vbuf.len())
    }

    fn camera_basis(&self) -> Vec<f32> {
        let mut camera = [0.0; 6];
        self.core.fill_camera_basis(&mut camera);
        camera.to_vec()
    }

    fn field_draw_ranges(&self) -> Vec<u32> {
        self.field.as_ref().map_or_else(Vec::new, |field| field.ranges.clone())
    }

    fn field_atlas_draw_ranges(&self) -> Vec<f32> {
        self.field.as_ref().map_or_else(Vec::new, |field| field.atlas_ranges.clone())
    }

    fn text_draw_ranges(&self) -> Vec<f32> {
        self.text.as_ref().map_or_else(Vec::new, |text| text.ranges.clone())
    }

    fn light_uniforms(&self) -> Vec<f32> {
        self.lighting
            .as_ref()
            .map_or_else(Vec::new, |light| light.uniforms.clone())
    }

    fn glow_buffer(&mut self) -> Vec<f32> {
        self.refill_glow();
        self.lighting
            .as_ref()
            .map_or_else(Vec::new, |light| light.glow_vbuf.clone())
    }

    /// Pure `cargo test` seam for the scenery emit — the deterministic billboard verts the GL pass
    /// uploads (the road `vertex_buffer` / field `field_buffer` twin). Emits 4 unique corners per VISIBLE
    /// card — road-frame AND placed (`[cornerX, cornerY, cornerZ, u, v]` — world-space corners + raw UV,
    /// the shader projects; stride SCENERY_FLOATS_PER_VERTEX), back-to-front.
    /// Empty when no scenery is declared, or none is in view. Rust-`pub` for `tests/`, off the JS surface
    /// (DCE'd from the shipped `.wasm` — production uploads via the zero-copy `fill_scenery_and_view`).
    fn scenery_buffer(&self) -> Vec<f32> {
        let mut buf = Vec::new();
        let values = self.scenery_values().to_vec();
        if let Some(scenery) = &self.scenery {
            scenery.emit(&self.core, &values, &mut buf);
        }
        buf
    }
}

/// lib-world-objects, "The conversion that proves equality": convert one road-frame object into the
/// 9-value placed record that draws the SAME card:
///
/// ```text
///   px = (originX − 0.5) · 2 · (width·scale / 2)
///   x  = C(s).x + N(s).x·lateral + px·(N(s).x − 1)
///   y  = C(s).y + elevationM
///   z  = C(s).z + N(s).z·lateral + px·N(s).z
///   yaw = θ(s) − rotationDeg.to_radians()   (the record's angles are RADIANS — decision 115;
///           CLOCKWISE world yaw — decision 34)
///   … then pitch, roll, scale, and the object's own pivot `rotationOrigin` (a value of each frame:
///   scene-wasm-handoff, decision 75)
/// ```
///
/// The `px·(N(s) − X̂)` term is the PIVOT: `emit_card` keeps each card's pivot point where it was at
/// rest, and the two paths rest on different bases — the road card lies along N(s), the placed card
/// along +X. Without the term a converted card with `originX ≠ 0.5` sits up to one card-width from
/// the road-frame card at every heading ≠ 0; at `originX = 0.5` the term is 0. Test-only: the shipped
/// path never converts — a scene places world values directly.
pub fn world_from_road(
    object: &SceneryObject,
    world_size: [f32; 2],
    lp: &TrackPoint,
) -> [f32; 9] {
    let half_width = world_size[0] * object.scale * 0.5;
    let px = (object.rotation_origin[0] - 0.5) * 2.0 * half_width;
    let (normal_x, normal_z) = (lp.right_x(), lp.right_z());
    [
        lp.center.x + normal_x * object.lateral + px * (normal_x - 1.0),
        lp.center.y + object.elevation_m,
        lp.center.z + normal_z * object.lateral + px * normal_z,
        lp.heading - object.rotation_deg.to_radians(),
        object.pitch_deg.to_radians(),
        object.roll_deg.to_radians(),
        object.scale,
        object.rotation_origin[0],
        object.rotation_origin[1],
    ]
}
