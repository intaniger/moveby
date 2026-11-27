//! `struct Engine` and its WHOLE inherent `impl` (two blocks: the `#[wasm_bindgen]` JS surface + a
//! plain block for the Rust-only construction core / per-frame emit). The pure geometry leaves live in
//! geometry.rs, the construction schema + validators in contract.rs, the test-only API in test_ext.rs.

use crate::camera::Camera;
use crate::config_wire;
use crate::consts::{
    CULL_MAX_CZ, CULL_PAST_MARGIN_M, NEAR_PLANE, SEGMENT_LENGTH, TEXT_FLOATS_PER_VERTEX,
    VERTS_PER_QUAD_INDEXED,
};
use crate::contract::{
    AtlasGrid, FieldSpan, LaneSpan, SHAPE_DOMAIN_SAMPLES, SHAPE_POSITION_SAMPLES, SceneryConfig,
    ShapeVar, TextAnimation, TextConfig, TextPropKind, TextShape, resolve_and_validate_fields,
    validate_field_atlas_cells, validate_text,
};
// `EngineConfig` is named only in the studio-only `Engine::new` (JS-object constructor); gate the import
// so the lean flavor has no unused-import warning (engine-build-flavors RFC).
#[cfg(feature = "studio")]
use crate::contract::EngineConfig;
use crate::core::Core;
use crate::expr::{eval_expr, span_over};
use crate::field_layer::FieldLayer;
use crate::geometry::{GlyphQuad, layout};
use crate::macros::{push_quad4, zero_copy_pass};
use crate::polyline;
use crate::road_layer::RoadLayer;
use crate::scenery_layer::SceneryLayer;
use crate::spring::{chain_boundaries, eval_chain, s_reach};
use crate::track::{
    TrackPoint, assign_lane_types, assign_lane_widths, integrate_track, lane_breakpoints,
    split_segments_at, validate_lanes,
};
use crate::vec::Vec3;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Engine {
    /// The state every layer reads: the route, the playhead, the transport and the aspect (core.rs).
    /// `#[wasm_bindgen(skip)] pub`: off the JS surface, Rust-public so `tests/` can drive and read it.
    #[wasm_bindgen(skip)]
    pub core: Core,
    /// The road ribbon: always there, because every track has a route (road_layer.rs).
    #[wasm_bindgen(skip)]
    pub road: RoadLayer,
    /// The textured ground (field_layer.rs). `None` when the track has no field spans.
    #[wasm_bindgen(skip)]
    pub field: Option<FieldLayer>,
    /// The roadside billboards and their animation state (scenery_layer.rs). `None` when the track
    /// declares no scenery.
    #[wasm_bindgen(skip)]
    pub scenery: Option<SceneryLayer>,
    /// The validated + laid-out text labels (engine-text.v1), or `None` when no text is declared. Glyph
    /// LAYOUT runs once here (set_text); per frame the emit only places + projects. Private engine state.
    text: Option<TextData>,
    /// Reused per-frame TEXT vertex scratch for the zero-copy glyph upload (`fill_text_and_view`), sized
    /// once by `set_text` to `max_text_floats`, so it never reallocates ⇒ the `Float32Array::view` keeps a
    /// stable backing pointer (the scenery layer's `vbuf` twin). `#[wasm_bindgen(skip)] pub`: not a JS type;
    /// Rust-public so `tests/` can assert against it.
    #[wasm_bindgen(skip)]
    pub text_vbuf: Vec<f32>,
    /// Per-label text draw ranges `[group, start_vertex, count, r, g, b, …]` from the LAST `fill_text_*` —
    /// ONE 6-tuple per emitted label (`group` 0 = road-anchored / depth-tested, 1 = camera-anchored /
    /// always-on-top; `r,g,b` = the label's `u_color`). CACHED (a re-emit would re-allocate every frame, the
    /// GC churn zero-copy kills); VALID ONLY after a `fill_text_*`, empty before. `#[wasm_bindgen(skip)] pub`:
    /// not a JS type; Rust-public so `tests/` can assert against it (the production getter is `text_draw_ranges`).
    #[wasm_bindgen(skip)]
    pub text_ranges: Vec<f32>,
    /// `Σ labels (glyph_quads · VERTS_PER_QUAD_INDEXED · TEXT_FLOATS_PER_VERTEX)` — text's per-frame worst case
    /// (every label's every glyph visible at once), computed once by `set_text`. Sizes `text_vbuf` AND the GL
    /// text store (`max_text_draw_bytes`). 0 ⇒ no text declared, so the renderer skips the whole pass.
    max_text_floats: usize,
    /// The max |rendered_s − anchor_s| over `s`-animated text labels (the scenery `max_s_displacement` twin),
    /// computed once by `set_text`. The emit's anchor-keyed cull window widens by this so a label whose `s`
    /// spring moved it into view isn't dropped ("fixed anchor, render moves"). 0 ⇒ no `s`-animation.
    text_max_s_displacement: f32,
}

/// A label after construction-time layout (engine-text.v1 §1/§8): its road placement params + `u_color` +
/// the optional §8 animation specs + the laid-out glyph quads. Quads are laid out ONCE in `set_text` at the
/// AUTHORED `mpp = height_m / lineHeight`; the per-frame emit places (`base = C(s)+N(s)·lateral`), resolves
/// the distance springs (an animated `heightM` re-scales the quads), and projects.
struct LaidLabel {
    /// authored `s` — the cull / cz-sort / driver ANCHOR (an animated `s` renders off it, §8).
    s: f32,
    /// authored constants — the spring rest values + the resolve konsts.
    lateral: f32,
    elevation_m: f32,
    height_m: f32,
    color: [f32; 3],
    /// §8 — per-property distance spring/keyframe, `boundaries` filled by `set_text`. None ⇒ all constant.
    animate: Option<TextAnimation>,
    /// §8 — equation-shaped positional props (s/lateral/elevationM) + the shared distance `t` track. None ⇒ none.
    shape: Option<TextShape>,
    quads: Vec<GlyphQuad>,
}

/// The validated + laid-out text state. Road labels are cz-sorted back-to-front per frame.
struct TextData {
    labels: Vec<LaidLabel>,
}

zero_copy_pass!(
    required road,
    max_draw_bytes,
    fill_and_view,
    refill,
    vbuf,
    max_floats,
    emit,
    "road.vbuf is sized to this track's densest window and only clear()+refilled, so it never reallocates"
);
zero_copy_pass!(
    optional scenery,
    max_scenery_draw_bytes,
    fill_scenery_and_view,
    refill_scenery,
    vbuf,
    [],
    max_floats,
    emit,
    "SceneryLayer::new sized the store for every declared object, and the cull only DROPS objects"
);
zero_copy_pass!(
    optional field,
    max_field_draw_bytes,
    fill_field_and_view,
    refill_field,
    vbuf,
    [ranges, atlas_ranges],
    max_floats,
    emit,
    "field.vbuf's worst case is verified by dense_track_field_view_fits_the_field_store"
);
zero_copy_pass!(
    max_text_draw_bytes,
    fill_text_and_view,
    refill_text,
    text_vbuf,
    text_ranges,
    max_text_floats,
    emit_text_into,
    "set_text sized the store for every declared label's glyph quads; the per-frame cull only DROPS labels/glyphs"
);

#[wasm_bindgen]
impl Engine {
    /// Assemble an Engine around a core: the road layer and, when there are field spans, the field layer,
    /// each with its store sized. Scenery and text are set by the caller. Private — `Core` is not a JS
    /// type, so this is not exported.
    pub(crate) fn from_core(
        core: Core,
        field_spans: Vec<FieldSpan>,
        fields_atlas: Option<AtlasGrid>,
    ) -> Engine {
        let road = RoadLayer::new(&core);
        let field = FieldLayer::new(&core, field_spans, fields_atlas);
        Engine {
            core,
            road,
            field,
            scenery: None, // set by the caller: a layer is validated against the core before it exists here
            // Text is set by `set_text` (from_parts / demo_with_text) AFTER validation + layout, which sizes
            // the store below; `demo`/`from_core` carry no text (0 ⇒ pass skipped).
            text: None,
            text_vbuf: Vec::new(),
            text_ranges: Vec::new(),
            max_text_floats: 0,
            text_max_s_displacement: 0.0, // computed by `set_text` from the `s`-animation specs (cull margin)
        }
    }

    /// Set the viewport aspect ratio (canvasW / canvasH). The binding calls this each frame from the live
    /// canvas size so the projection corrects ndc_x (aspect-ratio-correction RFC). Fail-soft on a
    /// degenerate value (non-finite / ≤ 0, e.g. a 0-height frame): keep the prior aspect rather than
    /// poison the projection with NaN/∞.
    pub fn set_aspect(&mut self, aspect: f32) {
        self.core.set_aspect(aspect);
    }

    /// The `#[wasm_bindgen(constructor)]` — `new wasm.Engine(config)` from JS. Decodes the JS config
    /// object at the boundary via the hand-rolled `decode.rs` (js-sys, no serde — Core Principle 1), then
    /// delegates to the dep-free Rust core `from_parts`. Fail-loud + atomic: a missing required field or a
    /// wrong-typed value throws HERE (the failing key as the message), before any engine state exists; an
    /// unknown key is ignored (OQ1-B). Contract: engine-scenery-field.v1 §3.2.
    ///
    /// **Studio-flavor only** (engine-build-flavors RFC): the JS-object constructor + its `mod decode`
    /// extraction path are gated to the `studio` feature. The lean `dist-core` production flavor drops it —
    /// its sole constructor is `from_config_bytes` below (a prebuilt X2 `.bin`); the shared `from_parts`
    /// core both call is unchanged, so the two constructors + the two flavors converge byte-identically.
    #[cfg(feature = "studio")]
    #[wasm_bindgen(constructor)]
    pub fn new(config: JsValue) -> Result<Engine, JsError> {
        let cfg = EngineConfig::decode(&config)?;
        Engine::from_parts(
            &cfg.polyline,
            cfg.elevation.as_deref(),
            cfg.fields,
            cfg.fields_atlas,
            cfg.lane_spans,
            cfg.scenery,
            cfg.text,
        )
    }

    /// Construction from the **X2 binary wire** (`config_wire`, engine-config-wire.md) — the byte twin of
    /// `new`'s JS-object path, coexisting with it (additive, non-breaking). Decodes the (possibly
    /// UNTRUSTED) blob into the SAME `EngineConfig` and runs the SAME `from_parts` — so the two
    /// constructors CONVERGE by construction: ONLY field EXTRACTION differs (a bounds-checked byte cursor
    /// vs `Reflect::get`); the O-table validation + sizing + build are shared verbatim. A byte fault
    /// crosses the seam as a short STABLE code (`WireError::code()`, e.g. `WIRE_TRUNCATED`) — never a
    /// panic, never an empty-as-success render (Core Principle 3 / PRINCIPLES §7). A fetched blob is
    /// untrusted (unlike the build-baked polyline), so this is adversarial hardening
    /// (feedback_build_time_input_not_untrusted). `bytes` is a `Uint8Array` at the JS seam.
    pub fn from_config_bytes(bytes: &[u8]) -> Result<Engine, JsError> {
        let cfg = config_wire::decode(bytes).map_err(|error| JsError::new(error.code()))?;
        Engine::from_parts(
            &cfg.polyline,
            cfg.elevation.as_deref(),
            cfg.fields,
            cfg.fields_atlas,
            cfg.lane_spans,
            cfg.scenery,
            cfg.text,
        )
    }

    /// Total HORIZONTAL arc length of the loaded track (metres) — the upper bound of any field
    /// span's `end` (contract §3.1). Pure query (CQS): the table is built once at construction and
    /// is never empty (`from_parts`/`demo` guarantee ≥ 1 sample), so the index never underflows.
    pub fn track_length(&self) -> f32 {
        self.core.track_length()
    }

    /// Advance the simulation by `dt` seconds.
    /// Call once per animation frame before `vertex_buffer`.
    pub fn update(&mut self, dt: f32) {
        if self.core.is_paused() {
            return; // transport paused — hold position AND time (seek still scrubs position)
        }
        self.core.advance(dt);
        if let Some(scenery) = &mut self.scenery {
            scenery.arm(&self.core); // level-triggered arming of time-driven springs (Design §7c)
        }
    }

    pub fn position(&self) -> f32 {
        self.core.position
    }

    /// The wall-clock accumulator (seconds) — the `time`-driver clock + the studio transport readout (OQ10).
    pub fn time(&self) -> f32 {
        self.core.time
    }

    /// Jump the vehicle to `meters` along the track, clamped to `[0, track_length]` — the timeline-scrub
    /// seam. A pure position setter (CQS command); the next `update` resumes the auto-drive from here.
    pub fn seek(&mut self, meters: f32) {
        self.core.seek(meters);
        if let Some(scenery) = &mut self.scenery {
            scenery.reconcile(&self.core); // re-derive the arm store for the new position (Design §7d)
        }
    }

    /// Transport: pause / resume the auto-drive. Paused holds position; `seek` still scrubs.
    pub fn set_paused(&mut self, paused: bool) {
        self.core.set_paused(paused);
    }

    /// Transport: set the forward speed (m/s) — the velocity slider. Clamped non-negative (no reverse;
    /// NaN → 0 via `f32::max`).
    pub fn set_velocity(&mut self, mps: f32) {
        self.core.set_velocity(mps);
    }

    /// The current forward speed (m/s) — the slider's initial value.
    pub fn velocity(&self) -> f32 {
        self.core.velocity()
    }

    /// The two perspective-scale bounds the depth map brackets: `[SCALE_NEAR, SCALE_FAR]`.
    /// The renderer feeds these to the vertex shader's `u_scaleNear` / `u_scaleFar` uniforms so
    /// the GLSL depth map reads the SAME source as the Rust `depth_ndc` mirror — no GLSL↔Rust
    /// constant can drift (unlike the DASH_* duplication). Static (derived from camera consts),
    /// so the renderer reads this ONCE and caches it — no per-frame marshalling. See depth-test.md.
    pub fn depth_bounds(&self) -> Vec<f32> {
        self.core.depth_bounds()
    }

    /// The live viewport aspect (canvasW / canvasH), for the scenery vertex shader's `u_aspect` — the
    /// ONLY place project-in-shader lets aspect enter the scenery projection (never baked into
    /// `camera_basis`, so a stray second divide can't creep in). JS already knows this value locally (it
    /// computed it to call `set_aspect`); this getter exists so the scenery pass can read it back the
    /// same way every other per-frame uniform is read, off `&self`.
    pub fn aspect(&self) -> f32 {
        self.core.aspect()
    }

    /// The per-frame camera basis for the scenery vertex shader's projection: `[pos.x,y,z, forward.x,y,z]`
    /// (6 floats — NOT the 12 a naive `{pos,forward,right,up}` flattening would send). `right` and
    /// world-`up` are deliberately NOT included: `Camera::right()` DERIVES right from forward
    /// (`(forward.z, 0, −forward.x)`, camera.rs) rather than storing it, and `Camera::project`'s `cy` is
    /// just `ray.y` (world-up is the constant (0,1,0), never dotted). Sending only the minimal
    /// independent basis means the GLSL `project()` must derive `right` the same way — which is exactly
    /// what keeps it an auditable line-for-line mirror of `Camera::project` (camera.rs) rather than a
    /// second copy that could silently drift out of orthogonality.
    pub fn camera_basis(&self) -> Vec<f32> {
        self.core.camera_basis()
    }

    /// The focal length (`CAMERA_DEPTH`, consts.rs) for the scenery vertex shader's `u_cameraDepth`
    /// uniform — sent so a FOV change in Rust can't silently desync from a hardcoded GLSL literal (OQ4,
    /// project-in-shader.md; the same precedent `depth_bounds` already set for `u_scaleNear/Far`).
    pub fn camera_depth(&self) -> f32 {
        self.core.camera_depth()
    }

    /// Per-frame dash anchor for the road vertex shader's `u_dashAnchor` — the largest whole number of
    /// FULL dash periods at or below the PLAYER's road-SURFACE distance (not horizontal `position`: the
    /// dash ruler is `surface_length`, the slant distance, so a climbing road's stripes don't
    /// foreshorten). Thin wrapper on the existing free `dash_anchor` (geometry.rs) — not re-derived.
    pub fn dash_anchor(&self) -> f32 {
        self.road.dash_anchor(&self.core)
    }

    /// The near-clip margin (`NEAR_PLANE`, consts.rs) for the scenery vertex shader's `u_nearPlane`
    /// uniform — the shader's per-vertex `step(u_nearPlane, cz)` defense-in-depth twin of the
    /// authoritative per-corner cull `SceneryLayer::emit` already applies before emitting a card at all
    /// (a GLSL vertex invocation can't see its quad's sibling corners, so it can't reject "if ANY corner
    /// is unsafe" — only flag its OWN). Sent as a uniform, not a GLSL literal, for the same reason
    /// `camera_depth()` is (OQ4) — a `NEAR_PLANE` tune in Rust can't silently desync from the shader.
    pub fn near_plane(&self) -> f32 {
        self.core.near_plane()
    }

    /// The screen height (ndc_y ∈ [-1, 1]) of the visible horizon: the HIGHEST point of the road
    /// ribbon (centre + both edges) over the visible window, projected. On a climb that is the far
    /// end; on a crest, the crest; on a descent, a near sample. The renderer fills the GROUND
    /// background up to this line and paints SKY above it — so the off-road region the field cannot
    /// reach (depth-capped, and folded on the inside of a bend) reads as ground, not as the sharp-bend
    /// sky slivers. Per-frame (depends on `position`) but cheap: ~3 projects per window sample, all
    /// flops, no allocation. Returns 0.0 when nothing is visible (player past the track end).
    pub fn horizon_ndc_y(&self) -> f32 {
        self.core.horizon_ndc_y()
    }

    /// The sky pass's horizontal parallax offset (`u_skyOffset`, sky-cloud.md Decision 5) — a pure
    /// function of the camera's YAW (heading), never the wall clock (Core Principle 13), so `cargo
    /// test` can pin it exactly like `horizon_ndc_y()`.
    ///
    /// `heading` is the track's absolute turn angle (θ, `track.rs`: `tangent_x = sin θ`, `κ > 0` = a
    /// right turn increases θ). A cloud "at infinity" in a FIXED world direction has true screen
    /// position `-CAMERA_DEPTH·tan(θ)/aspect` (the same `Camera::project` limit as any far point) — this
    /// uses the bounded first-order term `-sin(θ)` instead: identical SIGN (a right turn still yaws the
    /// cloud negative ⇒ left on screen, matching the shader's `p = v_uv - vec2(u_skyOffset, 0)`
    /// convention), no pole at θ = ±90°, and `sin`/`tan` agree to within 3% under 30° — comfortably
    /// inside the shipped route's heading swing (`lib_test.rs`'s `sky_parallax` mod pins it with a tripwire).
    pub fn sky_parallax(&self) -> f32 {
        self.core.sky_parallax()
    }

    /// Per-texture field draw buckets from the LAST `fill_field_*`: a flat `[texture_id, start_vertex,
    /// count, …]` triple per non-empty bucket, ascending by id (the renderer binds `registry[id]` then
    /// draws `count` verts from `start_vertex`, once per ground texture). **CACHED, not re-emitted** —
    /// a query whose validity depends on a prior `fill_field_*` (re-emitting would re-allocate a
    /// field-sized buffer every frame, the GC churn zero-copy kills): the CURRENT frame's buckets only
    /// after this frame's fill, **empty before the first fill**. Per-frame order:
    /// `update → fill_field_and_view → bufferSubData → field_draw_ranges → bind+draw`.
    pub fn field_draw_ranges(&self) -> Vec<u32> {
        self.field
            .as_ref()
            .map_or_else(Vec::new, FieldLayer::draw_ranges)
    }

    /// v1.1 (scenery-atlas-cells) — ATLAS-CELL field draw buckets from the last `fill_field_*`: a flat
    /// `[u0, v0, u1, v1, start_vertex, count]` per bucket (the sub-rect as a per-draw `u_cellRect` uniform +
    /// the vertex range). The renderer draws these with the fract-tile program on the SHARED atlas (NEAREST/
    /// no-mips). CACHED like `field_draw_ranges` — valid only after this frame's `fill_field_*`, empty before.
    pub fn field_atlas_draw_ranges(&self) -> Vec<f32> {
        self.field
            .as_ref()
            .map_or_else(Vec::new, FieldLayer::atlas_draw_ranges)
    }

    /// Per-label text draw ranges from the LAST `fill_text_*`: a flat `[start_vertex, count, r, g, b]`
    /// 5-tuple per emitted label (road-anchored, depth-tested; `r,g,b` = the label's `u_color`). The renderer
    /// sets `u_color` and draws `count` verts from `start_vertex`. **CACHED, not re-emitted** (the
    /// `field_draw_ranges` idiom — re-emitting would re-allocate a text-sized buffer every frame): valid only
    /// after THIS frame's `fill_text_*`, **empty before the first fill**. Per-frame order:
    /// `update → fill_text_and_view → bufferSubData → text_draw_ranges → draw`.
    pub fn text_draw_ranges(&self) -> Vec<f32> {
        self.text_ranges.clone()
    }
}

impl Engine {
    /// The dep-free construction CORE. `new(config)` calls this after decoding the JS config; the
    /// `cargo test` suites call it DIRECTLY with plain Rust args, so the JS boundary never enters the test
    /// path (the boundary/core split — contract §3.2 / Core Principle 1). Builds the sample table from the
    /// encoded polyline (+ optional elevation) and rejects fail-loud across the seam:
    ///   • "ELEV_MISMATCH" — a present-but-length-mismatched elevation channel (a short STABLE code, no
    ///     `.wasm` prose; the JS binding translates it).
    ///   • empty / truncated / <2-point polyline → an empty table that would underflow `sample()` on the
    ///     first frame — rejected here by the `is_empty` guard.
    /// Plain impl: Rust-`pub` for `tests/`, never exported (`&str` args are not the JS shape).
    pub fn from_parts(
        encoded: &str,
        elevation: Option<&str>,
        fields: Vec<FieldSpan>,
        fields_atlas: Option<AtlasGrid>,
        lane_spans: Vec<LaneSpan>,
        scenery: Option<SceneryConfig>,
        text: Option<TextConfig>,
    ) -> Result<Engine, JsError> {
        let segments = polyline::encoded_to_segments(encoded, elevation)
            .map_err(|_| JsError::new("ELEV_MISMATCH"))?;
        // Lanes are the ONE validator that runs BEFORE integration — the (b) segment-split rewrites the
        // segment list `integrate_track` consumes, so it validates against the up-front HORIZONTAL length
        // Σ seg.length (= the post-integration track_length; the split is length-preserving), not the
        // integrated one the field/scenery validators use. validate (L1–L4) → split at span/taper boundaries.
        let seg_total_length: f32 = segments.iter().map(|s| s.length).sum();
        let lane_spans =
            validate_lanes(lane_spans, seg_total_length).map_err(|e| JsError::new(e.code()))?;
        let segments = if lane_spans.is_empty() {
            segments // no spans ⇒ no split ⇒ half_width stays the LANE_WIDTH default (byte-identical baseline)
        } else {
            split_segments_at(&segments, &lane_breakpoints(&lane_spans, seg_total_length))
        };
        let mut samples = Some(integrate_track(&segments, SEGMENT_LENGTH))
            .filter(|s| !s.is_empty())
            // Short STABLE code, no .wasm prose (apps/studio translates it, like ELEV_MISMATCH).
            .ok_or_else(|| JsError::new("TRACK_EMPTY"))?;
        // Overwrite each sample's half_width AND divider style from the span profile — ONLY when spans
        // exist; with none, the integrate_track defaults stand (numerically-identical baseline). Width
        // smoothsteps across tapers (continuous); style (pattern/colour/dash) is the DISCRETE per-span
        // covering value (no smoothstep), constant within a span (lane-divider-type.md §A).
        if !lane_spans.is_empty() {
            assign_lane_widths(&mut samples, &lane_spans, seg_total_length);
            assign_lane_types(&mut samples, &lane_spans);
        }
        // velocity (dev-toggle): 30 m/s here; 16.666667 ≈ 60 km/h is the deployed-route value.
        let core = Core::new(samples, 10.0);
        // The checks run atomically and IN THIS ORDER, which decides the code a config with two faults
        // reports: field spans (E1–E4), the scenery config (O-codes), text (T-codes), and the field atlas
        // (E5/E6) last. Each typed error maps to its short stable JS code (apps/studio translates it, like
        // ELEV_MISMATCH). Nothing is handed out before all of them pass.
        let field_spans = resolve_and_validate_fields(fields, core.track_length())
            .map_err(|e| JsError::new(e.code()))?;
        let scenery = scenery
            .map(|config| SceneryLayer::new(&core, config).map_err(|e| JsError::new(e.code())))
            .transpose()?;
        let text = text
            .map(|t| validate_text(t, core.track_length()).map_err(|e| JsError::new(e.code())))
            .transpose()?;
        // E5/E6 (v1.2, field-owned atlas) — an ATLAS-CELL field span (`sprite` set) samples `fields_atlas`,
        // its OWN grid (independent of `scenery`) — so it needs one declared, that grid's own dims must be
        // sane, and its `cell_span` block must fit it (D-P2-b: also rejects sprite-set-without-atlas, the
        // §5 delta). It runs even with no field span: a declared grid is checked on its own.
        validate_field_atlas_cells(&field_spans, fields_atlas)
            .map_err(|e| JsError::new(e.code()))?;
        let mut engine = Engine::from_core(core, field_spans, fields_atlas);
        engine.scenery = scenery;
        if let Some(t) = text {
            engine.set_text(t); // validated + glyph-sorted; lays out + sizes the zero-copy store + stores it
        }
        Ok(engine)
    }

    /// Lay out every label's glyph quads (ONCE, deterministically — §13) AND size text's zero-copy upload
    /// store: the SINGLE site for the `text` ↔ `max_text_floats` ↔ `text_vbuf` invariant (§1), shared by
    /// `from_parts` (the JS path) and `demo_with_text` (the `tests/` path). Every label lays out at the SAME
    /// canonical `mpp = 1 / lineHeight` (the "camera" convention, §4 — 1 m/line, unit-scale) — NOT at its own
    /// `height_m`, since `height_m` (2026-08-05, Tiger's call: the O5 `scale` precedent) is now legal at 0
    /// ("starts hidden"), and baking a per-label mpp off it would freeze a 0-authored label's quads at
    /// permanent zero size, un-recoverable by any later animation. Baking a fixed unit size instead and
    /// letting the per-frame `height_scale` (`emit_text_into`) do ALL the sizing means "how big" is decided
    /// fresh every frame from the RESOLVED height — 0 is then just an ordinary multiplier (a degenerate,
    /// harmless zero-size quad, the O5 scale precedent again), never a division. Byte-identical for every
    /// PRE-EXISTING (nonzero, static-or-animated) label: `dx_px · (1/lineHeight) · resolved` is the same
    /// product as the old `dx_px · (height_m/lineHeight) · (resolved/height_m)` — same 3 factors, different
    /// grouping. The per-frame emit only places + projects.  The store is sized to the per-frame worst case
    /// (every label's every glyph visible at once), so `text_vbuf` never reallocates ⇒ the `fill_text_and_view`
    /// `unsafe` view's backing pointer is stable (the scenery layer's `vbuf` twin).
    pub(crate) fn set_text(&mut self, validated: TextConfig) {
        let font = &validated.font;
        let labels: Vec<LaidLabel> = validated
            .labels
            .iter()
            .map(|label| {
                let mpp = 1.0 / font.line_height; // canonical unit — see the doc comment above
                let quads = layout(&label.text, &font.glyphs, font.base, mpp);
                // §8 — precompute each animated chain's per-boundary state ONCE (the `SceneryLayer::new` grain: a pure
                // fn of the immutable spec, so emit stays &self). The n=1 two-state gets boundaries[0]=(from,0),
                // byte-identical. TextAnimation is Copy ⇒ this copies the spec off the config.
                let mut animate = label.animate;
                if let Some(anim) = &mut animate {
                    for kind in TextPropKind::ALL {
                        if let Some(spring) = anim.get_mut(kind) {
                            spring.boundaries = chain_boundaries(spring);
                        }
                    }
                }
                LaidLabel {
                    s: label.s,
                    lateral: label.lateral,
                    elevation_m: label.elevation_m,
                    height_m: label.height_m,
                    color: label.color,
                    animate,
                    shape: label.shape.clone(),
                    quads,
                }
            })
            .collect();
        // §8 — the cull margin for `s`-animated labels: max |rendered_s − anchor| (the scenery `s_reach` twin,
        // read AFTER the boundary fill above — `s_reach` samples `eval_chain`, which reads `boundaries`).
        self.text_max_s_displacement = labels
            .iter()
            .filter_map(|l| Some(s_reach(l.animate.as_ref()?.s.as_ref()?, l.s)))
            .fold(0.0_f32, f32::max);
        // §8 — a SHAPED `s` also renders off its anchor: widen by max |f(vᵢ) − s| over the T8-validated grid
        // (`span_over` is the sampler behind `finite_over`, re-run for its extrema). Single-channel (T8) ⇒ no
        // label carries BOTH an `s` spring and an `s` shape, but different labels may — `fold(max)` covers either.
        let track_length = self.core.track_length();
        let shape_reach = labels
            .iter()
            .filter_map(|l| {
                let shape = l.shape.as_ref()?;
                let binding = shape.s.as_ref()?;
                let (lo, hi, n) = match binding.x {
                    ShapeVar::T => {
                        let range = shape.t.as_ref()?.range; // T8 pairing ⇒ Some for every T binding
                        (range[0], range[1], SHAPE_DOMAIN_SAMPLES)
                    }
                    ShapeVar::Position => (0.0, track_length, SHAPE_POSITION_SAMPLES),
                };
                let (min, max) = span_over(&binding.program, lo, hi, n)?; // Some — T8 validated finite
                Some((min - l.s).abs().max((max - l.s).abs()))
            })
            .fold(0.0_f32, f32::max);
        self.text_max_s_displacement = self.text_max_s_displacement.max(shape_reach);
        // quad-index-buffer Phase 7: text emits 4 unique corners/glyph-quad via push_quad4!, not 6 —
        // this is also OQ2's resolved capacity formula (the Uint16 guard, Phase 8 JS, is the actual
        // protection against the 16,383-quad index cap; this sizing is unaffected by it).
        self.max_text_floats = labels.iter().map(|l| l.quads.len()).sum::<usize>()
            * VERTS_PER_QUAD_INDEXED
            * TEXT_FLOATS_PER_VERTEX;
        self.text_vbuf = Vec::with_capacity(self.max_text_floats);
        self.text = Some(TextData { labels });
    }

    /// The shared parameter-track value `t` for a shaped label's `x:"t"` bindings, or `None` if it has no
    /// `t` track (§8 — the scenery `resolve_shape_t` twin, DISTANCE-ONLY: `raw = (position − anchor_s −
    /// at)/over`, parked at `t0` before the trigger, then one-shot `min(raw,1)` (holds `t1`) or `looped`
    /// `rem_euclid` wrap). Memoized ONCE per label per frame so a parametric pair reads the SAME value. `&self`.
    fn resolve_text_shape_t(&self, label: &LaidLabel) -> Option<f32> {
        let param = label.shape.as_ref()?.t.as_ref()?;
        let raw = (self.core.position - label.s - param.at) / param.over; // distance-only (T8)
        let u = if raw <= 0.0 {
            0.0 // before the trigger ⇒ parked at t0
        } else if param.looped {
            // a wrap past f32 resolution births NaN from rem_euclid; saturate to t1 (never a garbled quad, §7).
            let wrapped = raw.rem_euclid(1.0);
            if wrapped.is_finite() { wrapped } else { 1.0 }
        } else {
            raw.min(1.0) // one-shot: holds t1 after one sweep
        };
        Some(param.range[0] + u * (param.range[1] - param.range[0]))
    }

    /// The resolved value of one text-label property at `self.core.position`, or its constant `konst` when the
    /// property is neither shaped nor sprung (§8 — the scenery `resolve_prop` twin, distance-only). Shape is
    /// OUTERMOST: a shaped positional prop is DERIVED `y = f(variable)`; single-channel (T8) bars a spring on
    /// it, so the shape return never skips a live spring. `shape_t` is the label's memoized track value.
    /// No trigger store / `self.core.time` / oscillation (text is distance-only). `&self` (pure — scrub-exact, 6.2).
    fn resolve_text_prop(
        &self,
        label: &LaidLabel,
        kind: TextPropKind,
        konst: f32,
        shape_t: Option<f32>,
    ) -> f32 {
        if let Some(binding) = label.shape.as_ref().and_then(|shape| shape.get(kind)) {
            let v = match binding.x {
                // T8 pairs every x:"t" binding with a t spec ⇒ shape_t is Some; konst is the never-hit backstop.
                ShapeVar::T => match shape_t {
                    Some(t) => t,
                    None => return konst,
                },
                ShapeVar::Position => self.core.position,
            };
            let y = eval_expr(&binding.program, v);
            debug_assert!(
                y.is_finite(),
                "text shape f(v) went non-finite between domain samples"
            );
            return y;
        }
        match label.animate.as_ref().and_then(|a| a.get(kind).as_ref()) {
            Some(spring) => eval_chain(spring, self.core.position - label.s),
            None => konst,
        }
    }

    /// Emit this frame's glyph billboards (engine-text.v1, 1.1.0 road-only). ONE draw group: ROAD-anchored
    /// (the scenery frame `R = N(s)`, no flip), blended + depth-TESTED, cz-sorted back-to-front. Layout ran
    /// at construction (set_text); here we resolve the §8 distance springs, place + project + emit. A label
    /// whose `cz` exceeds `CULL_MAX_CZ` is dropped (object-far-cull.md) — the `SceneryLayer::emit`
    /// twin: the `s`-window below is only an arc-length proxy for camera distance, not the bound itself. A
    /// label whose RENDERED `s` has fallen more than `CULL_PAST_MARGIN_M` behind the player is also
    /// dropped (object-far-cull.md near/"past" cull amendment) — a road-position guard `cz` can't express.
    pub(crate) fn emit_text_into(&self, buf: &mut Vec<f32>, ranges: &mut Vec<f32>) {
        let Some(text) = &self.text else {
            return; // no text declared ⇒ byte-identical road + field + scenery baseline (contract 6.1)
        };
        let Some((w_lo, w_hi, _, _)) = self.core.visible_window() else {
            return; // no road window (player past the track end) ⇒ no road label visible
        };
        let cam = self.core.camera_at(&self.core.sample(self.core.position));
        // §8 — the anchor-keyed window widens by the max `s`-displacement so a label whose `s` spring moved it
        // into view (authored `s` outside, rendered inside) isn't culled ("fixed anchor, render moves"); 0 for
        // no `s`-animation ⇒ byte-identical cull.
        let margin = self.text_max_s_displacement;

        // Cull to the visible window — `text.labels` is s-sorted at construction (`validate_text`, the
        // scenery precedent), so this is a binary-search slice instead of a linear scan over every
        // declared label. Same strict bounds + widening as the old per-label `continue` check.
        let lo = text.labels.partition_point(|l| l.s <= w_lo - margin);
        let hi = text.labels.partition_point(|l| l.s < w_hi + margin);

        // The pass blends with depthMask off, so a later draw composites over an earlier ⇒ emit farthest
        // first. (cz, label, base, R = N(s), height_scale) — one small per-frame Vec over the in-view labels.
        let mut order: Vec<(f32, &LaidLabel, Vec3, Vec3, f32)> = Vec::new();
        for label in &text.labels[lo..hi] {
            // resolve the shared `t` track ONCE per label — a parametric pair (two shaped props on one `t`)
            // reads the SAME value, so it traces a point (x(t), y(t)); None for a label with no `t` track.
            let shape_t = self.resolve_text_shape_t(label);
            // T4: `height_scale` is now a DIRECT multiplier (§ construction-time doc, set_text) — the
            // quads are baked at a fixed canonical unit, not at `label.height_m`, so this is just the
            // §8 animated-heightM resolve, no division. O5's `scale` precedent, mirrored: gate on the
            // RESOLVED value (not the declared `label.height_m`, which would freeze a pop-in label
            // hidden forever the instant `animate.heightM` exists — `resolve_text_prop`'s spring arm
            // never reads `konst` again once a spring is present), checked first so a permanently- or
            // currently-invisible label skips the rest of its per-label work too.
            let height_scale =
                self.resolve_text_prop(label, TextPropKind::HeightM, label.height_m, shape_t);
            if height_scale == 0.0 {
                continue;
            }
            // Resolve the §8 animated props (distance springs). Authored `s` is the driver ANCHOR; the RENDERED
            // `s` (spring value) is where the base is sampled. lateral / elevationM shift the base.
            let s_rendered = self.resolve_text_prop(label, TextPropKind::S, label.s, shape_t);
            // Near/"past" cull (object-far-cull.md amendment) — the scenery near-cull's twin, expressed
            // as a `continue` (this loop isn't an iterator chain). Checked before the far-cull `cz` block
            // below so a dropped label skips the rest of its per-label work too. Reads the RENDERED s,
            // never the authored anchor `label.s` — a spring/shape swinging the drawn position back
            // behind the player is caught even when its anchor is still ahead.
            if s_rendered < self.core.position - CULL_PAST_MARGIN_M {
                continue;
            }
            let lateral =
                self.resolve_text_prop(label, TextPropKind::Lateral, label.lateral, shape_t);
            let elevation =
                self.resolve_text_prop(label, TextPropKind::ElevationM, label.elevation_m, shape_t);
            let lp = self.core.sample(s_rendered);
            let base = Vec3 {
                x: lp.center.x + lp.right_x() * lateral,
                y: lp.center.y + elevation,
                z: lp.center.z + lp.right_z() * lateral,
            };
            // Camera-relative far cull (object-far-cull.md) AND near-clip cull — the scenery
            // `.filter(cz >= NEAR_PLANE && cz <= CULL_MAX_CZ)` twin, just expressed as a `continue` since
            // this loop isn't an iterator chain. The near half guards against `scale = CAMERA_DEPTH / cz`
            // blowing up as cz→0⁺ (a glyph corner splaying into a screen-spanning wedge instead of
            // vanishing) — the vertex shader has no such guard for text (text stayed CPU-projected in the
            // scenery-only project-in-shader cut); a label has no window guarantee once `s`/shape
            // animation can carry it arbitrarily close to the camera. Computed before the near-cull-
            // equivalent `r`/push so a dropped label skips the rest of its work too.
            let cz = cam.depth(base);
            if !(NEAR_PLANE..=CULL_MAX_CZ).contains(&cz) {
                continue;
            }
            // R = N(s) = right(s) = (cos θ, −sin θ): the scenery sprite frame verbatim (no facing flip —
            // backface culling is off, so the approaching driver reads the row, u0 landing screen-left).
            let r = Vec3 {
                x: lp.right_x(),
                y: 0.0,
                z: lp.right_z(),
            };
            order.push((cz, label, base, r, height_scale));
        }
        order.sort_by(|a, b| b.0.total_cmp(&a.0)); // descending cz: farthest label emitted first
        for (_, label, base, r, height_scale) in &order {
            emit_label(buf, ranges, &cam, label, *base, *r, *height_scale);
        }
    }

    /// Look up the interpolated TrackPoint at arc-length `s`. In a plain (non-`wasm_bindgen`)
    /// impl so it is NOT exported to JS — it returns a `TrackPoint`, not a JS type — yet is
    /// Rust-`pub` so the integration tests in `tests/` can sample the table.
    pub fn sample(&self, s: f32) -> TrackPoint {
        self.core.sample(s)
    }
}

/// Emit one laid-out label's glyph quads at the road billboard frame `(base, R = N(s))` with world-up `U` —
/// one quad per visible glyph (4 unique corners × the 5-float scenery stride via `push_quad4!`), then
/// record the label's draw range. A glyph corner behind the camera drops the whole glyph quad (the all-or-nothing
/// road/scenery quad cull); a label that emits ≥ 1 quad appends `[start, count, r, g, b]` to `ranges` (its
/// `u_color`; road-anchored, depth-tested). UV winding matches scenery: TOP corners carry v0 (atlas top),
/// BOTTOM v1 (unflipped upload). A free fn — it needs `LaidLabel` (engine-private), so it lives here, not in
/// geometry.rs (the scenery/field emit helpers' home).
fn emit_label(
    buf: &mut Vec<f32>,
    ranges: &mut Vec<f32>,
    cam: &Camera,
    label: &LaidLabel,
    base: Vec3,
    r: Vec3,
    height_scale: f32,
) {
    const U: Vec3 = Vec3 {
        x: 0.0,
        y: 1.0,
        z: 0.0,
    }; // world up — the glyph row stands vertical
    let start = (buf.len() / TEXT_FLOATS_PER_VERTEX) as f32;
    for q in &label.quads {
        // A local glyph corner (dx along R, dy along U, both metres at the AUTHORED heightM) → world. An
        // animated heightM scales the row UNIFORMLY — applied to `dx`/`dy` FIRST so `height_scale == 1.0`
        // (the un-animated case) leaves the expression byte-for-byte identical (`dx * 1.0 == dx`), keeping the
        // byte-identical-when-absent baseline (6.1) exact — not merely ≈.
        let corner = |dx: f32, dy: f32| {
            let (dx, dy) = (dx * height_scale, dy * height_scale);
            Vec3 {
                x: base.x + r.x * dx + U.x * dy,
                y: base.y + r.y * dx + U.y * dy,
                z: base.z + r.z * dx + U.z * dy,
            }
        };
        let glyph_corners = [
            corner(q.dx_l, q.dy_b),
            corner(q.dx_r, q.dy_b),
            corner(q.dx_r, q.dy_t),
            corner(q.dx_l, q.dy_t),
        ];
        // Per-CORNER near-clip cull — the scenery `corners.iter().any(cz < NEAR_PLANE)` twin. The label-level
        // `cz` check in `emit_text_into` only guards the label's BASE point; a long label's glyphs run far
        // along `r` (= N(s), not generally ⊥ cam.forward on a bend), so a glyph many characters into the row
        // can have a corner cz well below the base's even when the base cleared NEAR_PLANE. Drop just this
        // glyph quad (the existing per-glyph granularity), not the whole label.
        if glyph_corners.iter().any(|c| cam.depth(*c) < NEAR_PLANE) {
            continue;
        }
        let Some((p_bl, p_br, p_tr, p_tl)) = crate::projects!(
            cam,
            (
                glyph_corners[0],
                glyph_corners[1],
                glyph_corners[2],
                glyph_corners[3],
            )
        ) else {
            continue; // a glyph corner behind the camera ⇒ drop this glyph quad
        };
        // record = [ndc_x, ndc_y, scale, uScaled, vScaled]; the fragment ÷scale recovers (u, v) — the
        // scenery/field ÷scale idiom. quad-index-buffer Phase 7 (the LAST push_quad! call site): 4
        // unique corners (BL, BR, TR, TL) via push_quad4!.
        let vert =
            |(x, y, scale): (f32, f32, f32), u: f32, v: f32| [x, y, scale, u * scale, v * scale];
        push_quad4!(
            buf,
            &vert(p_bl, q.u0, q.v1),
            &vert(p_br, q.u1, q.v1),
            &vert(p_tr, q.u1, q.v0),
            &vert(p_tl, q.u0, q.v0),
        );
    }
    let count = (buf.len() / TEXT_FLOATS_PER_VERTEX) as f32 - start;
    if count > 0.0 {
        ranges.extend_from_slice(&[start, count, label.color[0], label.color[1], label.color[2]]);
    }
}
