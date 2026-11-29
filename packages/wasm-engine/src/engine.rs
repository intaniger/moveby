//! `struct Engine`, the one `#[wasm_bindgen]` façade, and its WHOLE inherent `impl` (two blocks: the JS
//! surface + a plain block for the Rust-only construction path). It holds one `Core` and one struct per
//! layer, each with its whole `impl` in its own file: core.rs, layers/road.rs, layers/field.rs,
//! layers/scenery.rs, layers/text.rs. A layer reads the core and never another layer. The pure geometry
//! leaves live beside their owners (route/sample, base/atlas, layers/field/mesh, layers/text/layout),
//! each owner's schema + rules beside it, the shared animation types in anim/, and the test-only API in
//! test_ext.rs.

use crate::config_wire::{self, SectionTag};
use crate::base::consts::{SEGMENT_LENGTH, VALUES_CAMERA_SLOTS};
use crate::base::atlas::AtlasGrid;
use crate::layers::field::schema::{
    FieldSpan, resolve_and_validate_fields, validate_field_atlas_cells,
};
use crate::layers::scenery::schema::SceneryConfig;
use crate::layers::text::schema::TextConfig;
use crate::route::schema::LaneSpan;
// `EngineConfig` is named only in the studio-only `Engine::new` (JS-object constructor); gate the import
// so the lean flavor has no unused-import warning (engine-build-flavors RFC).
#[cfg(feature = "studio")]
use crate::contract::EngineConfig;
use crate::core::Core;
use crate::layers::field::FieldLayer;
use crate::macros::zero_copy_pass;
use crate::route::polyline;
use crate::layers::road::RoadLayer;
use crate::layers::scenery::SceneryLayer;
use crate::layers::text::TextLayer;
use crate::route::track::{
    TrackPoint, assign_lane_types, assign_lane_widths, integrate_track, lane_breakpoints,
    split_segments_at, validate_lanes,
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Engine {
    /// The state every layer reads: the route, the playhead, the transport and the aspect (core.rs).
    /// `#[wasm_bindgen(skip)] pub`: off the JS surface, Rust-public so `tests/` can drive and read it.
    #[wasm_bindgen(skip)]
    pub core: Core,
    /// The road ribbon: always there, because every track has a route (layers/road.rs).
    #[wasm_bindgen(skip)]
    pub road: RoadLayer,
    /// The textured ground (layers/field.rs). `None` when the track has no field spans.
    #[wasm_bindgen(skip)]
    pub field: Option<FieldLayer>,
    /// The roadside billboards and their animation state (layers/scenery.rs). `None` when the track
    /// declares no scenery.
    #[wasm_bindgen(skip)]
    pub scenery: Option<SceneryLayer>,
    /// The road-anchored labels (layers/text.rs). `None` when the track declares no text.
    #[wasm_bindgen(skip)]
    pub text: Option<TextLayer>,
    /// The frame's ONE value block (lib-world-objects, Decision 7): `[camera 2][asset sizes
    /// 2·A][placed object records 7·O][label records 6·L]`, in the track's order. Sized ONCE by
    /// `install_layers` from the declared layers (a copy never allocates), written all-or-nothing by
    /// `set_value_block` (the Rust-only entry; the JS entry is `scene-wasm-handoff`'s), read by each
    /// layer's emit through its slice. `#[wasm_bindgen(skip)]`: off the JS surface.
    #[wasm_bindgen(skip)]
    pub values: Vec<f32>,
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
    values_before [],
    emit,
    "SceneryLayer::new sized the store for every declared object (road-frame and placed), and the cull only DROPS objects"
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
    optional text,
    max_text_draw_bytes,
    fill_text_and_view,
    refill_text,
    vbuf,
    [ranges],
    max_floats,
    values_before [scenery],
    emit,
    "TextLayer::new sized the store for every declared label's glyph quads (road-frame and placed); the per-frame cull only DROPS labels/glyphs"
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
            scenery: None, // set by the caller: this layer is validated against the core before it exists here
            text: None,    // set by the caller, like the scenery
            values: Vec::new(), // sized by `install_layers` when the layers are set
        }
    }

    /// Set the viewport aspect ratio (canvasW / canvasH). The binding calls this each frame from the live
    /// canvas size so the projection corrects ndc_x (aspect-ratio-correction RFC). Fail-soft on a
    /// degenerate value (non-finite / ≤ 0, e.g. a 0-height frame): keep the prior aspect rather than
    /// poison the projection with NaN/∞.
    pub fn set_aspect(&mut self, aspect: f32) {
        self.core.set_aspect(aspect);
    }

    /// Set the camera's ride offsets — `x` metres along the road's right vector, `y` metres above the
    /// route's surface (decisions 25–27, lib-route-camera). The camera's heading stays the road's
    /// tangent; only the eye's seat moves. The library calls this each frame with the scene's camera
    /// block; a host that never calls it gets the centreline camera. Fail-soft on a non-finite value
    /// (either one): keep the prior offsets — a NaN here would put a NaN in the eye and garble every
    /// later frame (the `set_aspect` contract).
    pub fn set_camera_offset(&mut self, x: f32, y: f32) {
        self.core.set_camera_offset(x, y);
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

    /// The layers this track declares, as the track file's section tags, ascending: 1 ROUTE (always),
    /// 2 LANES, 3 FIELD, 4 SCENERY, 5 TEXT. A track built from a JS object answers the same way. The
    /// binding compares this list with the layers a page lists.
    pub fn layers(&self) -> Vec<u8> {
        let optional = [
            (SectionTag::Lanes, self.road.declares_lanes),
            (SectionTag::Field, self.field.is_some()),
            (SectionTag::Scenery, self.scenery.is_some()),
            (SectionTag::Text, self.text.is_some()),
        ];
        let declared = optional
            .into_iter()
            .filter_map(|(tag, declared)| declared.then_some(tag));
        std::iter::once(SectionTag::Route)
            .chain(declared)
            .map(|tag| tag as u8)
            .collect()
    }

    /// Total HORIZONTAL arc length of the loaded track (metres) — the upper bound of any field
    /// span's `end` (contract §3.1). Pure query (CQS): the table is built once at construction and
    /// is never empty (`from_parts`/`demo` guarantee ≥ 1 sample), so the index never underflows.
    pub fn track_length(&self) -> f32 {
        self.core.track_length()
    }

    /// Advance the simulation by `dt` seconds.
    /// Call once per animation frame, before the `fill_*_and_view` calls.
    /// A `dt` that is negative or not finite does nothing: the playhead and the clock hold.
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
    /// A NaN target is ignored: the playhead keeps its position.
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
    /// foreshorten). Thin wrapper on the existing free `dash_anchor` (layers/road.rs) — not re-derived.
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

    /// Per-label text draw ranges from the LAST `fill_text_*`: a flat `[start_vertex, count, r, g, b, a]`
    /// 6-tuple per emitted label (road-anchored, depth-tested; `r,g,b,a` = the label's `u_color` —
    /// road labels carry a = 1.0, a placed label's `alpha` arrives in its record, lib-world-objects
    /// Decision 2). The renderer sets `u_color` and draws `count` verts from `start_vertex`. **CACHED, not re-emitted** (the
    /// `field_draw_ranges` idiom — re-emitting would re-allocate a text-sized buffer every frame): valid only
    /// after THIS frame's `fill_text_*`, **empty before the first fill**. Per-frame order:
    /// `update → fill_text_and_view → bufferSubData → text_draw_ranges → draw`.
    /// sets `u_color` and draws `count` verts from `start_vertex`. **CACHED, not re-emitted** (the
    /// `field_draw_ranges` idiom — re-emitting would re-allocate a text-sized buffer every frame): valid only
    /// after THIS frame's `fill_text_*`, **empty before the first fill**. Per-frame order:
    /// `update → fill_text_and_view → bufferSubData → text_draw_ranges → draw`.
    pub fn text_draw_ranges(&self) -> Vec<f32> {
        self.text
            .as_ref()
            .map_or_else(Vec::new, TextLayer::draw_ranges)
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
        // integrated one the field/scenery validators use. validate (L1–L6) → split at span/taper boundaries.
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
            .map(|config| TextLayer::new(&core, config).map_err(|e| JsError::new(e.code())))
            .transpose()?;
        // E5/E6 (v1.2, field-owned atlas) — an ATLAS-CELL field span (`sprite` set) samples `fields_atlas`,
        // its OWN grid (independent of `scenery`) — so it needs one declared, that grid's own dims must be
        // sane, and its `cell_span` block must fit it (D-P2-b: also rejects sprite-set-without-atlas, the
        // §5 delta). It runs even with no field span: a declared grid is checked on its own.
        validate_field_atlas_cells(&field_spans, fields_atlas)
            .map_err(|e| JsError::new(e.code()))?;
        let mut engine = Engine::from_core(core, field_spans, fields_atlas); // the road and the field
        engine.road.declares_lanes = !lane_spans.is_empty();
        engine.install_layers(scenery, text);
        Ok(engine)
    }

    /// Set the scenery and text layers and size the frame's value block (lib-world-objects,
    /// Decision 7) — the SINGLE site for the `layers ↔ values` invariant: the block is sized ONCE
    /// from the declared layers (2 camera slots + each layer's slice), so a copy never allocates
    /// (rule 2 of `07-one-frame.md`). Every construction path lands here.
    pub(crate) fn install_layers(&mut self, scenery: Option<SceneryLayer>, text: Option<TextLayer>) {
        let mut len = VALUES_CAMERA_SLOTS;
        if let Some(layer) = &scenery {
            len += layer.value_len();
        }
        if let Some(layer) = &text {
            len += layer.value_len();
        }
        self.values = vec![0.0; len];
        self.scenery = scenery;
        self.text = text;
    }

    /// The scenery layer's slice of the frame's value block — what `SceneryLayer::emit` reads.
    /// Private plumbing for the refill macro and `test_ext`; the offsets' only other home is
    /// `install_layers` (Decision 7: one order — camera, scenery, text). Empty when the layer is
    /// absent (an absent layer emits nothing and reads nothing).
    pub(crate) fn scenery_values(&self) -> &[f32] {
        match &self.scenery {
            None => &[],
            Some(layer) => {
                let len = layer.value_len();
                &self.values[VALUES_CAMERA_SLOTS..VALUES_CAMERA_SLOTS + len]
            }
        }
    }

    /// The text layer's slice — the `scenery_values` twin; it starts AFTER scenery's slice. Empty
    /// when the layer is absent (or it declares no placed labels — then the slice is 0 long).
    pub(crate) fn text_values(&self) -> &[f32] {
        match &self.text {
            None => &[],
            Some(layer) => {
                let start = VALUES_CAMERA_SLOTS
                    + self.scenery.as_ref().map_or(0, SceneryLayer::value_len);
                let len = layer.value_len();
                &self.values[start..start + len]
            }
        }
    }

    /// The frame's value block's expected length (lib-world-objects, Decision 7): 2 camera slots +
    /// each declared layer's slice.
    pub fn value_block_len(&self) -> usize {
        self.values.len()
    }

    /// The Rust-only entry to the frame's value block (lib-world-objects, Decision 6/8; the JS entry
    /// is `scene-wasm-handoff`'s). ALL-OR-NOTHING: a wrong length or any bad value writes nothing, so
    /// a rejected frame leaves the previous frame's block untouched — the next draw never mixes two
    /// frames' values. Returns `SCENE_VALUE`'s index: the first bad value's index in the block, or —
    /// for a wrong length — the EXPECTED length (there is no offending value; the fault is the size).
    pub fn set_value_block(&mut self, values: &[f32]) -> Result<(), usize> {
        if values.len() != self.values.len() {
            return Err(self.values.len());
        }
        self.check_value_block(values)?;
        self.values.copy_from_slice(values);
        Ok(())
    }

    /// Validate a would-be block against this track's layout (lib-world-objects, Decision 8):
    /// the camera offsets finite (their consumer is `lib-route-camera`; the rule is decision 36's —
    /// a scene value must be finite), then each declared layer's slice. Returns the first bad
    /// value's index in the block. Pure — reads nothing but the input and the layer configs.
    pub(crate) fn check_value_block(&self, values: &[f32]) -> Result<(), usize> {
        debug_assert_eq!(values.len(), self.values.len());
        for (i, value) in values.iter().take(VALUES_CAMERA_SLOTS).enumerate() {
            if !value.is_finite() {
                return Err(i);
            }
        }
        let mut base = VALUES_CAMERA_SLOTS;
        if let Some(layer) = &self.scenery {
            layer.check_values(&values[base..base + layer.value_len()], base)?;
            base += layer.value_len();
        }
        if let Some(layer) = &self.text {
            layer.check_values(&values[base..base + layer.value_len()], base)?;
        }
        Ok(())
    }

    /// Look up the interpolated TrackPoint at arc-length `s`. In a plain (non-`wasm_bindgen`)
    /// impl so it is NOT exported to JS — it returns a `TrackPoint`, not a JS type — yet is
    /// Rust-`pub` so the integration tests in `tests/` can sample the table.
    pub fn sample(&self, s: f32) -> TrackPoint {
        self.core.sample(s)
    }
}
