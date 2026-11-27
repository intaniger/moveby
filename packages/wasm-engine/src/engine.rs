//! `struct Engine` and its WHOLE inherent `impl` (two blocks: the `#[wasm_bindgen]` JS surface + a
//! plain block for the Rust-only construction core / per-frame emit). The pure geometry leaves live in
//! geometry.rs, the construction schema + validators in contract.rs, the test-only API in test_ext.rs.

use crate::camera::Camera;
use crate::config_wire;
use crate::consts::{
    CAMERA_DEPTH, CULL_MAX_CZ, CULL_MIN_CZ, CULL_PAST_MARGIN_M, FIELD_FLOATS_PER_VERTEX,
    NEAR_PLANE, SCALE_FAR, SCALE_NEAR, SCENERY_FLOATS_PER_VERTEX, SEGMENT_LENGTH,
    SKY_PARALLAX_STRENGTH, TEXT_FLOATS_PER_VERTEX, VERTS_PER_QUAD_INDEXED, VIEW_DISTANCE,
};
use crate::contract::{
    AtlasGrid, Driver, FieldSpan, LaneSpan, PropKind, SHAPE_DOMAIN_SAMPLES, SHAPE_POSITION_SAMPLES,
    SceneryConfig, SceneryObject, ShapeVar, TextAnimation, TextConfig, TextPropKind, TextShape,
    resolve_and_validate_fields, validate_field_atlas_cells, validate_scenery, validate_text,
};
// `EngineConfig` is named only in the studio-only `Engine::new` (JS-object constructor); gate the import
// so the lean flavor has no unused-import warning (engine-build-flavors RFC).
#[cfg(feature = "studio")]
use crate::contract::EngineConfig;
use crate::expr::{eval_expr, span_over};
use crate::geometry::{
    GlyphQuad, cursor_advance, dash_anchor, emit_field_trapezoid, field_tile_anchor, grid_cell_uv,
    layout, max_field_floats, max_window_floats, sample_between, span_strip_range,
};
use crate::macros::{push_quad4, zero_copy_pass};
use crate::polyline;
use crate::spring::{chain_boundaries, eval_chain, eval_oscillation, s_reach};
use crate::track::{
    TrackPoint, assign_lane_types, assign_lane_widths, integrate_track, lane_breakpoints,
    split_segments_at, validate_lanes,
};
use crate::vec::Vec3;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Engine {
    /// Arc-length s along the track (m from start). Equals world Z on a straight, diverges on curves.
    /// `#[wasm_bindgen(skip)] pub`: off the JS surface, Rust-public so `tests/` can drive position.
    #[wasm_bindgen(skip)]
    pub position: f32,
    /// Wall-clock accumulator (seconds) — the `time`-driver animation clock (scenery-object-animation.v1.3
    /// §6.12 / Design §7a). `update(dt)` adds `dt` AFTER the `paused` guard (pause freezes it), INDEPENDENT
    /// of `velocity` (a standstill-but-playing vehicle still advances it — what lets a time spring finish at
    /// a stop). `seek` does NOT touch it. `#[wasm_bindgen(skip)] pub`: off the JS surface (the getter is
    /// `time()`), Rust-public so `tests/` can drive + assert it (the `position` twin).
    #[wasm_bindgen(skip)]
    pub time: f32,
    /// Forward speed in meters per second.
    velocity: f32,
    /// Viewport aspect ratio (canvasW / canvasH), threaded into every `Camera` via `camera_at` so the
    /// projection's ndc_x is aspect-corrected — no horizontal stretch on a non-square canvas. Set per
    /// frame by the binding (`set_aspect`); default 1.0 (square / the byte-identical baseline). Private:
    /// JS writes it via `set_aspect`, never reads it.
    aspect: f32,
    /// Transport pause flag — when true, `update` holds position (the preview freezes; `seek` still works).
    /// Private: JS toggles it via `set_paused`, never reads it directly.
    paused: bool,
    /// Precomputed sample table — one TrackPoint every SEGMENT_LENGTH m.
    /// `#[wasm_bindgen(skip)] pub`: not a JS type; Rust-public so `tests/` can read the table.
    #[wasm_bindgen(skip)]
    pub samples: Vec<TrackPoint>,
    /// Reused per-frame vertex scratch for the zero-copy upload (`fill_and_view`): sized once to
    /// `max_floats` (this track's densest-window worst case), only `clear()`ed + refilled, so it never
    /// reallocates ⇒ the `Float32Array::view` handed to JS keeps a stable backing pointer.
    /// `#[wasm_bindgen(skip)] pub`: not a JS type; Rust-public so `tests/` can assert against it.
    #[wasm_bindgen(skip)]
    pub vbuf: Vec<f32>,
    /// `max_window_floats(samples)` — this track's per-frame worst case, computed ONCE at construction
    /// (NOT derived on demand: the per-frame fill bound-assert reads it, and recomputing the O(n·log n)
    /// densest-window sweep every frame tanked dev FPS). Sizes both `vbuf` (above) and the GL store
    /// (`max_draw_bytes`), so neither reallocates nor overflows.
    pub(crate) max_floats: usize,
    /// The textured-ground field spans (engine-scenery-field.v1), validated + sorted by `start` at
    /// construction, immutable thereafter. `#[wasm_bindgen(skip)] pub`: not a JS type; Rust-public so
    /// `tests/` can assert the validated/resolved result.
    #[wasm_bindgen(skip)]
    pub field_spans: Vec<FieldSpan>,
    /// Reused per-frame FIELD vertex scratch for the zero-copy field upload (`fill_field_and_view`),
    /// sized once at construction to `max_field_floats`, so it never reallocates ⇒ the `Float32Array::view`
    /// keeps a stable backing pointer (the road `vbuf` twin). `#[wasm_bindgen(skip)] pub`: not a JS type;
    /// Rust-public so `tests/` can assert against it.
    #[wasm_bindgen(skip)]
    pub field_vbuf: Vec<f32>,
    /// Per-texture draw buckets `[texture_id, start_vertex, count, …]` from the LAST `fill_field_*` —
    /// cached so `field_draw_ranges()` need not re-emit (a re-emit would re-allocate a field-sized `Vec`
    /// every frame, the GC churn zero-copy kills). VALID ONLY after a `fill_field_*` for the current
    /// position; empty before the first fill. Reused (cleared + refilled), never reallocated.
    #[wasm_bindgen(skip)]
    pub field_ranges: Vec<u32>,
    /// v1.1 (scenery-atlas-cells) — ATLAS-CELL field draw buckets from the last `fill_field_*`: a flat
    /// `[u0, v0, u1, v1, start_vertex, count]` per atlas-cell span (f32 — the `text_ranges` index-as-f32
    /// idiom). The renderer sets `u_cellRect = [u0,v0,u1,v1]`, binds the field's OWN atlas, and fract-tiles.
    /// Empty for a file-only scene ⇒ byte-identical (the file `field_ranges` path is untouched).
    #[wasm_bindgen(skip)]
    pub field_atlas_ranges: Vec<f32>,
    /// `max_field_floats(samples, field_spans.len())` — the field's per-frame worst case, computed once
    /// at construction. Sizes `field_vbuf` AND the GL field store (`max_field_draw_bytes`). 0 ⇒ no spans.
    max_field_floats: usize,
    /// v1.2 (field-owned atlas) — the grid an ATLAS-CELL field span's `sprite`/`cell_span` index into.
    /// Independent of `scenery.atlas` (E5/E6, contract.rs) — set once at construction (`from_parts`),
    /// immutable thereafter. `None` ⇒ no atlas-cell field draws this frame (the file-tile path is
    /// unaffected). Private: not a JS type, read only by the per-frame field-atlas emit.
    fields_atlas: Option<AtlasGrid>,
    /// The validated, s-sorted scenery objects (engine-scenery-objects.v1), or `None` when no scenery is
    /// declared. `#[wasm_bindgen(skip)] pub`: not a JS type; Rust-public so `tests/` can assert the result.
    #[wasm_bindgen(skip)]
    pub scenery: Option<SceneryConfig>,
    /// Reused per-frame SCENERY vertex scratch for the zero-copy billboard upload (`fill_scenery_and_view`),
    /// sized once by `set_scenery` to `max_scenery_floats`, so it never reallocates ⇒ the `Float32Array::view`
    /// keeps a stable backing pointer (the field `field_vbuf` twin). `#[wasm_bindgen(skip)] pub`: not a JS
    /// type; Rust-public so `tests/` can assert against it.
    #[wasm_bindgen(skip)]
    pub scenery_vbuf: Vec<f32>,
    /// `N_objects · VERTS_PER_QUAD_INDEXED · SCENERY_FLOATS_PER_VERTEX` — the scenery's per-frame worst case,
    /// computed once by `set_scenery`. Sizes `scenery_vbuf` AND the GL scenery store (`max_scenery_draw_bytes`).
    /// 0 ⇒ no scenery declared (the `from_samples` default), so the renderer skips the whole pass.
    max_scenery_floats: usize,
    /// Per-object arm-slots for `time`-driven springs (scenery-object-animation.v1.3 Design §7b) — the ONE
    /// runtime animation state. Index-parallel to `scenery`'s s-sorted objects, sized ONCE by `set_scenery`
    /// (no per-frame alloc), all `None` until `update` arms a slot; `seek` reconciles it. Empty when no
    /// scenery. `#[wasm_bindgen(skip)] pub`: not a JS type; Rust-public so `tests/` can assert the arm state.
    #[wasm_bindgen(skip)]
    pub scenery_triggers: Vec<PropTriggers>,
    /// v1.4 — the max |rendered_s − anchor_s| over `s`-animated objects, computed once in `set_scenery`. The
    /// scenery cull widens its anchor-keyed binary-search window by this so an object whose `s` spring moves
    /// it INTO view (anchor outside, rendered inside) isn't wrongly culled ("fixed anchor, render moves",
    /// §6.12). 0 when no `s` animation ⇒ no widening (byte-identical cull).
    max_s_displacement: f32,
    /// emit-hotpath-bounds §② — direct-address table `sprite id → palette index` (into `scenery.sprites`),
    /// built ONCE by `set_scenery` so the per-frame billboard emit joins each object to its sprite in O(1)
    /// instead of an O(P) linear scan. Sized to the atlas grid (`cols·rows`); `u32::MAX` marks an empty cell.
    /// Empty when no scenery. Private engine state.
    scenery_sprite_index: Vec<u32>,
    /// The validated + laid-out text labels (engine-text.v1), or `None` when no text is declared. Glyph
    /// LAYOUT runs once here (set_text); per frame the emit only places + projects. Private engine state.
    text: Option<TextData>,
    /// Reused per-frame TEXT vertex scratch for the zero-copy glyph upload (`fill_text_and_view`), sized
    /// once by `set_text` to `max_text_floats`, so it never reallocates ⇒ the `Float32Array::view` keeps a
    /// stable backing pointer (the scenery `scenery_vbuf` twin). `#[wasm_bindgen(skip)] pub`: not a JS type;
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

/// The per-object `time`-driver arm-slots — one `Option<f32>` per animatable property (`None` = unarmed,
/// `Some(τ)` = armed at `self.time == τ`; Design §7b). Mirrors `SceneryAnimation`'s fields so `get`/`set`
/// stay a by-kind `match` (OQ4); `Default` (all `None`) is a distance-only / un-animated object's resting
/// state — one scalar per armed property, NOT an `(x, v)` integrator. `pub` fields: the `tests/` idiom.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct PropTriggers {
    pub rotation_deg: Option<f32>,
    pub pitch_deg: Option<f32>,
    pub roll_deg: Option<f32>,
    pub scale: Option<f32>,
    pub lateral: Option<f32>,
    pub elevation_m: Option<f32>,
    pub s: Option<f32>,
    /// v1.6 shape — the shared `t` track's arm slot (a TIME-driven `t` only; the ONE slot the RFC's
    /// Design §5 adds, the v1.3 pattern verbatim). NOT a `PropKind`: the track is per-OBJECT (shared by
    /// its bindings), not per-prop, so it sits beside the by-kind seven with its own arm/reconcile guard.
    pub shape_t: Option<f32>,
}

impl PropTriggers {
    /// This property's arm time (`None` = unarmed). The by-kind read (OQ4), mirroring `SceneryAnimation::get`.
    fn get(&self, kind: PropKind) -> Option<f32> {
        match kind {
            PropKind::RotationDeg => self.rotation_deg,
            PropKind::PitchDeg => self.pitch_deg,
            PropKind::RollDeg => self.roll_deg,
            PropKind::Scale => self.scale,
            PropKind::Lateral => self.lateral,
            PropKind::ElevationM => self.elevation_m,
            PropKind::S => self.s,
        }
    }
    /// Arm (`Some(τ)`) or un-arm (`None`) this property's slot.
    fn set(&mut self, kind: PropKind, value: Option<f32>) {
        match kind {
            PropKind::RotationDeg => self.rotation_deg = value,
            PropKind::PitchDeg => self.pitch_deg = value,
            PropKind::RollDeg => self.roll_deg = value,
            PropKind::Scale => self.scale = value,
            PropKind::Lateral => self.lateral = value,
            PropKind::ElevationM => self.elevation_m = value,
            PropKind::S => self.s = value,
        }
    }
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
    max_draw_bytes,
    fill_and_view,
    refill,
    vbuf,
    max_floats,
    emit_into,
    "vbuf is sized to this track's densest window and only clear()+refilled, so it never reallocates"
);
zero_copy_pass!(
    max_scenery_draw_bytes,
    fill_scenery_and_view,
    refill_scenery,
    scenery_vbuf,
    max_scenery_floats,
    emit_scenery_into,
    "set_scenery sized the store for every declared object, and the cull only DROPS objects"
);
zero_copy_pass!(
    max_field_draw_bytes,
    fill_field_and_view,
    refill_field,
    field_vbuf,
    field_ranges,
    field_atlas_ranges,
    max_field_floats,
    emit_field_into,
    "field_vbuf's worst case is verified by dense_track_field_view_fits_the_field_store"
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
    /// Build an Engine from an integrated sample table, sized for the zero-copy upload. Single-sources
    /// the `vbuf` ↔ `max_floats` invariant: if the two ever diverged, `fill_and_view`'s `unsafe` view
    /// could outrun the store. Private — `Vec<TrackPoint>` is not a JS type, so this is not exported.
    pub(crate) fn from_samples(
        samples: Vec<TrackPoint>,
        velocity: f32,
        field_spans: Vec<FieldSpan>,
        fields_atlas: Option<AtlasGrid>,
    ) -> Engine {
        let max_floats = max_window_floats(&samples);
        // Field store sized at construction — TRUE parity with the road's zero-copy seam, because the
        // spans are construction-known (engine-scenery-field.v1 §2). 0 floats ⇒ no field declared.
        let max_field_floats = max_field_floats(&samples, field_spans.len());
        Engine {
            position: 0.0,
            velocity,
            time: 0.0, // the time-driver clock — advanced by `update`, never by construction or `seek`
            aspect: 1.0, // no aspect correction until the binding reports the live canvasW/canvasH
            paused: false,
            samples,
            vbuf: Vec::with_capacity(max_floats),
            max_floats,
            field_spans,
            field_vbuf: Vec::with_capacity(max_field_floats),
            field_ranges: Vec::new(),
            field_atlas_ranges: Vec::new(),
            max_field_floats,
            fields_atlas,
            // Scenery is set by `set_scenery` (from_parts / demo_with_scenery) AFTER validation, which
            // also sizes the two below together; `demo`/`from_samples` carry no scenery (0 ⇒ pass skipped).
            scenery: None,
            scenery_vbuf: Vec::new(),
            max_scenery_floats: 0,
            scenery_triggers: Vec::new(), // sized by `set_scenery` to the object count (the scenery_vbuf twin)
            max_s_displacement: 0.0, // computed by `set_scenery` from the `s`-animation specs (cull margin)
            scenery_sprite_index: Vec::new(), // built by `set_scenery` (sprite id → palette index, §②)
            // Text is set by `set_text` (from_parts / demo_with_text) AFTER validation + layout, which sizes
            // the store below; `demo`/`from_samples` carry no text (0 ⇒ pass skipped).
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
        if aspect.is_finite() && aspect > 0.0 {
            self.aspect = aspect;
        }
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
        self.samples[self.samples.len() - 1].arc_length
    }

    /// Advance the simulation by `dt` seconds.
    /// Call once per animation frame before `vertex_buffer`.
    pub fn update(&mut self, dt: f32) {
        if self.paused {
            return; // transport paused — hold position AND time (seek still scrubs position)
        }
        self.position += self.velocity * dt;
        self.time += dt; // wall-clock — speed-INDEPENDENT, so a standstill (velocity 0) still advances it
        self.arm_time_triggers(); // level-triggered arming of time-driven springs (Design §7c)
    }

    pub fn position(&self) -> f32 {
        self.position
    }

    /// The wall-clock accumulator (seconds) — the `time`-driver clock + the studio transport readout (OQ10).
    pub fn time(&self) -> f32 {
        self.time
    }

    /// Jump the vehicle to `meters` along the track, clamped to `[0, track_length]` — the timeline-scrub
    /// seam. A pure position setter (CQS command); the next `update` resumes the auto-drive from here.
    pub fn seek(&mut self, meters: f32) {
        let end = self.track_length();
        self.position = meters.clamp(0.0, end); // time is NOT advanced — scrubbing the distance playhead
        self.reconcile_time_triggers(); // re-derive the time-driver arm store for the new position (Design §7d)
    }

    /// Transport: pause / resume the auto-drive. Paused holds position; `seek` still scrubs.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// Transport: set the forward speed (m/s) — the velocity slider. Clamped non-negative (no reverse;
    /// NaN → 0 via `f32::max`).
    pub fn set_velocity(&mut self, mps: f32) {
        self.velocity = mps.max(0.0);
    }

    /// The current forward speed (m/s) — the slider's initial value.
    pub fn velocity(&self) -> f32 {
        self.velocity
    }

    /// The two perspective-scale bounds the depth map brackets: `[SCALE_NEAR, SCALE_FAR]`.
    /// The renderer feeds these to the vertex shader's `u_scaleNear` / `u_scaleFar` uniforms so
    /// the GLSL depth map reads the SAME source as the Rust `depth_ndc` mirror — no GLSL↔Rust
    /// constant can drift (unlike the DASH_* duplication). Static (derived from camera consts),
    /// so the renderer reads this ONCE and caches it — no per-frame marshalling. See depth-test.md.
    pub fn depth_bounds(&self) -> Vec<f32> {
        vec![SCALE_NEAR, SCALE_FAR]
    }

    /// The live viewport aspect (canvasW / canvasH), for the scenery vertex shader's `u_aspect` — the
    /// ONLY place project-in-shader lets aspect enter the scenery projection (never baked into
    /// `camera_basis`, so a stray second divide can't creep in). JS already knows this value locally (it
    /// computed it to call `set_aspect`); this getter exists so the scenery pass can read it back the
    /// same way every other per-frame uniform is read, off `&self`.
    pub fn aspect(&self) -> f32 {
        self.aspect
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
        let cam = self.camera_at(&self.sample(self.position));
        vec![
            cam.pos.x,
            cam.pos.y,
            cam.pos.z,
            cam.forward.x,
            cam.forward.y,
            cam.forward.z,
        ]
    }

    /// The focal length (`CAMERA_DEPTH`, consts.rs) for the scenery vertex shader's `u_cameraDepth`
    /// uniform — sent so a FOV change in Rust can't silently desync from a hardcoded GLSL literal (OQ4,
    /// project-in-shader.md; the same precedent `depth_bounds` already set for `u_scaleNear/Far`).
    pub fn camera_depth(&self) -> f32 {
        CAMERA_DEPTH
    }

    /// Per-frame dash anchor for the road vertex shader's `u_dashAnchor` — the largest whole number of
    /// FULL dash periods at or below the PLAYER's road-SURFACE distance (not horizontal `position`: the
    /// dash ruler is `surface_length`, the slant distance, so a climbing road's stripes don't
    /// foreshorten). Thin wrapper on the existing free `dash_anchor` (geometry.rs) — not re-derived.
    pub fn dash_anchor(&self) -> f32 {
        dash_anchor(self.sample(self.position).surface_length)
    }

    /// The near-clip margin (`NEAR_PLANE`, consts.rs) for the scenery vertex shader's `u_nearPlane`
    /// uniform — the shader's per-vertex `step(u_nearPlane, cz)` defense-in-depth twin of the
    /// authoritative per-corner cull `emit_scenery_into` already applies before emitting a card at all
    /// (a GLSL vertex invocation can't see its quad's sibling corners, so it can't reject "if ANY corner
    /// is unsafe" — only flag its OWN). Sent as a uniform, not a GLSL literal, for the same reason
    /// `camera_depth()` is (OQ4) — a `NEAR_PLANE` tune in Rust can't silently desync from the shader.
    pub fn near_plane(&self) -> f32 {
        NEAR_PLANE
    }

    /// The screen height (ndc_y ∈ [-1, 1]) of the visible horizon: the HIGHEST point of the road
    /// ribbon (centre + both edges) over the visible window, projected. On a climb that is the far
    /// end; on a crest, the crest; on a descent, a near sample. The renderer fills the GROUND
    /// background up to this line and paints SKY above it — so the off-road region the field cannot
    /// reach (depth-capped, and folded on the inside of a bend) reads as ground, not as the sharp-bend
    /// sky slivers. Per-frame (depends on `position`) but cheap: ~3 projects per window sample, all
    /// flops, no allocation. Returns 0.0 when nothing is visible (player past the track end).
    pub fn horizon_ndc_y(&self) -> f32 {
        let player = self.sample(self.position);
        let cam = self.camera_at(&player);
        let Some((_, _, start, end)) = self.visible_window() else {
            return 0.0;
        };
        let last = self.samples.len() - 1;
        let mut max_y = f32::NEG_INFINITY;
        for p in &self.samples[start.saturating_sub(1)..=end.min(last)] {
            for corner in [p.center, p.edge(-1.0), p.edge(1.0)] {
                // A corner only defines the VISIBLE horizon if it projects INSIDE the horizontal screen
                // bounds (|ndc_x| ≤ 1). On a sharp bend the per-frame camera `forward` is fixed and does
                // not track the curve, so far down a tight turn the road loops out of the horizontal
                // field of view: its edge corners keep a healthy `cz` (0.25–1.85, verified) yet project
                // to `ndc_x` = 19…150 — far off the SIDE of the screen — while the perspective divide
                // lifts their `ndc_y` to 1…8. Those corners paint ZERO on-screen pixels, but a naive max
                // over all corners takes their inflated `ndc_y` as the horizon, pushing `groundRows` to
                // full height so the renderer skips the sky overpaint and the WHOLE sky reads ground-olive
                // (the s≈1171 bug, verified across the animated sweep 1170.3–1171.1). Gating on ndc_x — the
                // SAME box the GPU clips to — keeps only the road that is actually on screen; with the
                // dense per-sample walk the on-screen corner nearest the ndc_x=±1 edge captures the true
                // silhouette height there. A LEGIT full-screen fill (steep climb) is set by a FAR corner
                // pointing straight ahead (ndc_x ≈ 0, on screen), so this gate leaves it untouched. cz is
                // no longer the discriminator (a bend corner's cz stays healthy while it swings off-side),
                // so the earlier NEAR_PLANE floor is gone — this ONE screen-space gate covers both the
                // off-side loop AND the near-clip spike (that corner's ndc_x is off-screen too).
                if let Some((ndc_x, ndc_y, _)) = cam.project(corner) {
                    if ndc_x.abs() <= 1.0 {
                        max_y = max_y.max(ndc_y);
                    }
                }
            }
        }
        if max_y.is_finite() { max_y } else { 0.0 }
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
        -self.sample(self.position).tangent_x() * SKY_PARALLAX_STRENGTH
    }

    /// Per-texture field draw buckets from the LAST `fill_field_*`: a flat `[texture_id, start_vertex,
    /// count, …]` triple per non-empty bucket, ascending by id (the renderer binds `registry[id]` then
    /// draws `count` verts from `start_vertex`, once per ground texture). **CACHED, not re-emitted** —
    /// a query whose validity depends on a prior `fill_field_*` (re-emitting would re-allocate a
    /// field-sized buffer every frame, the GC churn zero-copy kills): the CURRENT frame's buckets only
    /// after this frame's fill, **empty before the first fill**. Per-frame order:
    /// `update → fill_field_and_view → bufferSubData → field_draw_ranges → bind+draw`.
    pub fn field_draw_ranges(&self) -> Vec<u32> {
        self.field_ranges.clone()
    }

    /// v1.1 (scenery-atlas-cells) — ATLAS-CELL field draw buckets from the last `fill_field_*`: a flat
    /// `[u0, v0, u1, v1, start_vertex, count]` per bucket (the sub-rect as a per-draw `u_cellRect` uniform +
    /// the vertex range). The renderer draws these with the fract-tile program on the SHARED atlas (NEAREST/
    /// no-mips). CACHED like `field_draw_ranges` — valid only after this frame's `fill_field_*`, empty before.
    pub fn field_atlas_draw_ranges(&self) -> Vec<f32> {
        self.field_atlas_ranges.clone()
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

    /// The visible arc-length window `[w_lo, w_hi]` and the bracketing sample indices `[start, end)`
    /// — the strips BOTH the road (`emit_into`) and the field (`emit_field_into`) walk, so they share
    /// identical breakpoints (the field's watertight inner edge depends on it). `w_lo = NEAR_PLANE`
    /// ahead of the player (the camera sits ON the road there, so the surface at the player is at
    /// depth 0 / projects to infinity; one near-plane ahead pins the near edge's cz to NEAR_PLANE,
    /// above the cull threshold — else a merged straight quad culls wholesale → a flash). `w_hi =
    /// w_lo + VIEW_DISTANCE` clamped to the track end. None when the player is past the track end.
    fn visible_window(&self) -> Option<(f32, f32, usize, usize)> {
        let track_end = self.samples[self.samples.len() - 1].arc_length;
        let w_lo = self.position + NEAR_PLANE;
        let w_hi = (w_lo + VIEW_DISTANCE).min(track_end);
        if w_hi <= w_lo {
            return None;
        }
        // start = first sample with arc_length > w_lo; end = first with arc_length ≥ w_hi. On a
        // sparse straight there are 0 interior samples ⇒ one quad spans it (the merge).
        let start = self.samples.partition_point(|p| p.arc_length <= w_lo);
        let end = self.samples.partition_point(|p| p.arc_length < w_hi);
        Some((w_lo, w_hi, start, end))
    }

    /// Shared per-frame emit body (DRY, §20) — the single source for both the `vertex_buffer` copy
    /// path and the `fill_and_view` zero-copy path, so the two are byte-identical by construction.
    /// Reads `&self`; `buf` is the lone sink. (`&mut Vec<f32>` is not a JS type ⇒ private, unexported.)
    pub(crate) fn emit_into(&self, buf: &mut Vec<f32>) {
        // project-in-shader: the FINAL per-vertex projection moved to GLSL (road.vert.glsl's per-vertex
        // branchless step()), and the dash anchor moved to `Engine::dash_anchor()`. But the WHOLE-QUAD
        // near-clip DECISION stays here, same as scenery's `emit_scenery_into` (see below) — a GLSL vertex
        // invocation sees only its own corner, never its quad's siblings, so it structurally cannot express
        // "drop the whole quad if any corner is unsafe": on a sharp bend the per-frame camera `forward` is
        // fixed and does not track the curve, so far down a tight turn one side's `cz = dot(ray, forward)`
        // can swing deeply negative while the other side stays positive at the same `s` — the shader's
        // per-vertex `step(1e-4, cz)` then culls only the bad corner, and the GPU rasterizes a wedge from
        // the surviving corner to the pushed-off-screen point instead of the whole quad vanishing. Verified
        // live: a real sharp S-bend put one edge's `cz` as low as -60 while the other edge stayed ≳0 at the
        // same `s`, producing exactly this wedge (bug report, s≈1048-1055).
        let cam = self.camera_at(&self.sample(self.position));

        // The visible window + strip breakpoints, shared with the field emit (see `visible_window`).
        let Some((w_lo, w_hi, start, end)) = self.visible_window() else {
            return; // player past the track end → nothing visible
        };
        let interior = end - start;

        // Forward sample cursor (emit-hotpath-bounds §①). The breakpoint sweep
        //   w_lo, samples[start].arc_length, …, samples[end-1].arc_length, w_hi
        // is monotone non-decreasing, so a cursor seeded at `start` (the index `visible_window` already
        // binary-searched) and advanced per breakpoint lands on the SAME bracket `sample()` would —
        // `cursor_advance` IS an incremental `partition_point`. So `sample_between` here is byte-identical to
        // the old per-quad `self.sample(s)`, minus the redundant per-quad O(log N) search ⇒ O(W) total.
        let advance = |samples: &[TrackPoint], c: &mut usize, s: f32| -> TrackPoint {
            *c = cursor_advance(samples, *c, s);
            let hi = (*c).min(samples.len() - 1); // clamp s-past-end to the last sample (sample()'s `.min`)
            sample_between(&samples[hi.saturating_sub(1)], &samples[hi], s)
        };
        let mut c = start;
        // Materialize each breakpoint ONCE: quad qi's far edge (`top`) becomes quad qi+1's near edge
        // (`bottom`) — kills the adjacent-quad shared-edge re-sample (‹R2›). The near edge starts at w_lo.
        let mut bottom = advance(&self.samples, &mut c, w_lo);

        // Quad qi (0..=interior) spans breakpoints [bottom, top]. Iterate near→far so quads enter
        // front-to-back (early-Z; the depth buffer, not draw order, resolves occlusion — depth-test.md).
        for qi in 0..=interior {
            // far edge: an interior table arc_length, or w_hi at the far end — `samples[end].arc_length ≥
            // w_hi` ⇒ `.min(w_hi)` clamps it there, exactly as the old per-quad `s_top` did. (The near edge
            // is carried in `bottom`; the old `.max(w_lo)` is subsumed by seeding the sweep at w_lo.)
            let s_top = self.samples[start + qi].arc_length.min(w_hi);
            let top = advance(&self.samples, &mut c, s_top);

            // 4 world-space corners of this strip's road surface — each corner inherits the
            // centreline's elevation via edge() (cross-section stays horizontal: no banking, a Non-goal).
            //   left  = centre − right × half_width
            //   right = centre + right × half_width
            //
            //   top_left ------- top_right     ← far edge (appears at screen top)
            //       |                 |
            //   bottom_left - bottom_right     ← near edge (appears at screen bottom)
            let bottom_left = bottom.edge(-1.0);
            let bottom_right = bottom.edge(1.0);
            let top_right = top.edge(1.0);
            let top_left = top.edge(-1.0);

            // Authoritative per-corner behind-camera cull (the scenery `emit_scenery_into` precedent,
            // feedback_near_clip_cull_needs_per_corner.md, adapted per
            // feedback_dont_mirror_fix_across_asymmetric_passes.md): drop the WHOLE quad if ANY of its 4
            // corners has `cz < CULL_MIN_CZ` — deliberately CULL_MIN_CZ (1e-4), NOT NEAR_PLANE (0.25).
            // Road's near edge sits EXACTLY at `w_lo = position + NEAR_PLANE` by construction (unlike a
            // scenery object's arbitrary placement), so its own near corners legitimately compute to
            // `cz ≈ NEAR_PLANE` — a strict `< NEAR_PLANE` threshold flickers on float noise right at that
            // boundary (confirmed: it dropped the merged-straight window wholesale in testing). CULL_MIN_CZ
            // is the SAME threshold the GLSL safety net already uses (`step(1e-4, cz)`, road.vert.glsl) and
            // sits comfortably below every legitimate near-edge corner (cz ≈ 0.25 ≫ 1e-4), so it only fires
            // for the actual hazard: a sharp bend where `cam.forward` (fixed per frame) does not track the
            // curve, so a far corner's cz can swing deeply negative while its quad-mate at the same `s`
            // stays positive — verified live (cz as low as -60 on a real S-bend, bug report s≈1048-1055).
            if [bottom_left, bottom_right, top_right, top_left]
                .iter()
                .any(|c| cam.depth(*c) < CULL_MIN_CZ)
            {
                bottom = top;
                continue;
            }

            // The quad's DIVIDER STYLE (indices 6–11) — taken from the NEAR (bottom) sample and written on
            // ALL 4 corners, so the discrete code is CONSTANT across the quad and never interpolates to a
            // phantom blended style. The split plants a vertex at EVERY span boundary (lane_breakpoints), so a
            // quad never straddles a style change ⇒ its surface lies wholly in the near sample's span, whose
            // style covers it. pattern: 0=Dashed/1=Solid/2=Double (the GLSL `v_pattern` codes).
            let pattern = bottom.divider_pattern as u8 as f32;
            let [col_r, col_g, col_b] = bottom.divider_color;
            let (dash_on, dash_gap) = (bottom.dash_on, bottom.dash_gap);

            // Emit one vertex: [cornerX, cornerY, cornerZ, lateral, half, s, pattern, dashOn, dashGap,
            // r, g, b] (top-of-file layout). 0–5 PER-CORNER; 6–11 the PER-QUAD style above (same on all 4).
            // ABSOLUTE WORLD-SPACE now (project-in-shader) — no projection, no dash-anchor subtraction:
            // the vertex shader forms sScaled/lateralScaled/scale itself from these raw inputs + its own
            // camera uniforms, the identical math this fn used to do (project-in-shader.md § Decision).
            //   corner = this quad corner's world position (y = the row's elevation; 0 on a flat road).
            //   lateral = sign · half_width (signed metres from the centreline) — RAW, not ·scale: the
            //     shader multiplies by its own computed `scale` (the old lateralScaled = lateral·scale).
            //   half = this corner's road half-width (m), per-vertex — the fragment uses it to skip edges.
            //   s = this corner's SURFACE arc-length (Scope A): near corners use bottom.surface_length,
            //     far corners top.surface_length — RAW, the shader subtracts u_dashAnchor and ·scales it.
            let vert = |corner: Vec3, lateral: f32, half: f32, s: f32| {
                [
                    corner.x, corner.y, corner.z, lateral, half, s, pattern, dash_on, dash_gap, col_r,
                    col_g, col_b,
                ]
            };
            // quad-index-buffer Phase 1: 4 unique corners (BL,BR,TR,TL) via push_quad4! — the JS pass
            // draws them with ELEMENT_ARRAY_BUFFER + the static index pattern [0,1,2,0,2,3], which
            // reproduces push_quad!'s exact BL,BR,TR|BL,TR,TL triangle split without duplicating BL/TR.
            // Each corner's L = sign · its row's half_width (left = −half, right = +half).
            push_quad4!(
                buf,
                &vert(
                    bottom_left,
                    -bottom.half_width,
                    bottom.half_width,
                    bottom.surface_length
                ),
                &vert(
                    bottom_right,
                    bottom.half_width,
                    bottom.half_width,
                    bottom.surface_length
                ),
                &vert(top_right, top.half_width, top.half_width, top.surface_length),
                &vert(
                    top_left,
                    -top.half_width,
                    top.half_width,
                    top.surface_length
                ),
            );

            bottom = top; // slide: this quad's far edge is the next quad's near edge (‹R2› materialize-once)
        }
    }
}

/// One scenery card's per-frame sort-order entry (`emit_scenery_into`'s `order`): the cz sort/cull key,
/// the object's absolute index, the object itself, its resolved `TrackPoint`, its shared `t` value (if
/// any), and its resolved `lateral` — the last three carried forward so the build pass below never
/// re-resolves what the sort pass already computed (both are pure, so a second call would be redundant).
type SceneryOrderEntry<'a> = (f32, usize, &'a SceneryObject, TrackPoint, Option<f32>, f32);

impl Engine {
    /// Build the per-frame camera at a track point, carrying the engine's current viewport `aspect` — the
    /// ONE place the aspect enters the projection, so every pass (road, field, scenery, text, the horizon
    /// probe) is aspect-corrected identically. Bare `Camera::at` stays aspect=1.0 (the test baseline);
    /// the live value arrives via `set_aspect`.
    fn camera_at(&self, point: &TrackPoint) -> Camera {
        Camera::at(point).with_aspect(self.aspect)
    }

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
        // Validate against the now-known track length, atomic + in order: field spans (E1–E4) then the
        // scenery config (O1–O5). Each typed error maps to its short stable JS code (apps/studio translates
        // it, like ELEV_MISMATCH). BOTH validate BEFORE any engine exists (samples still owned here).
        let track_length = samples[samples.len() - 1].arc_length;
        let field_spans = resolve_and_validate_fields(fields, track_length)
            .map_err(|e| JsError::new(e.code()))?;
        let scenery = scenery
            .map(|s| validate_scenery(s, track_length).map_err(|e| JsError::new(e.code())))
            .transpose()?;
        let text = text
            .map(|t| validate_text(t, track_length).map_err(|e| JsError::new(e.code())))
            .transpose()?;
        // E5/E6 (v1.2, field-owned atlas) — an ATLAS-CELL field span (`sprite` set) samples `fields_atlas`,
        // its OWN grid (independent of `scenery`) — so it needs one declared, that grid's own dims must be
        // sane, and its `cell_span` block must fit it (D-P2-b: also rejects sprite-set-without-atlas, the
        // §5 delta). No dependency on `scenery`/`validate_scenery` any more — `validate_field_atlas_cells`
        // checks `fields_atlas`'s own dims itself (E6).
        validate_field_atlas_cells(&field_spans, fields_atlas).map_err(|e| JsError::new(e.code()))?;
        // velocity (dev-toggle): 30 m/s here; 16.666667 ≈ 60 km/h is the deployed-route value.
        let mut engine = Engine::from_samples(samples, 10.0, field_spans, fields_atlas);
        if let Some(s) = scenery {
            engine.set_scenery(s); // validated + s-sorted; sizes the zero-copy store + stores it
        }
        if let Some(t) = text {
            engine.set_text(t); // validated + glyph-sorted; lays out + sizes the zero-copy store + stores it
        }
        Ok(engine)
    }

    /// Store the validated, s-sorted scenery config AND size its zero-copy upload store — the SINGLE site
    /// for the `scenery` ↔ `max_scenery_floats` ↔ `scenery_vbuf` invariant (§1: state confined behind one
    /// seam), shared by `from_parts` (the JS path) and `demo_with_scenery` (the `tests/` path). The store
    /// is sized to the per-frame worst case `N_objects · VERTS_PER_QUAD_INDEXED · SCENERY_FLOATS_PER_VERTEX`
    /// (every declared object visible at once — quad-index-buffer Phase 5: scenery emits 4 unique
    /// corners/object via `push_quad4!`, not 6), so `scenery_vbuf` never reallocates ⇒ the
    /// `fill_scenery_and_view` `unsafe` view's backing pointer is stable (the field `field_vbuf` twin).
    /// This is also OQ1's resolved capacity formula — the fail-loud Uint16 guard (Phase 6, JS) is what
    /// actually protects this count against the 16,383-quad index cap; this sizing is unaffected by it.
    pub(crate) fn set_scenery(&mut self, mut validated: SceneryConfig) {
        self.max_scenery_floats =
            validated.objects.len() * VERTS_PER_QUAD_INDEXED * SCENERY_FLOATS_PER_VERTEX;
        self.scenery_vbuf = Vec::with_capacity(self.max_scenery_floats);
        // One arm-slot record per object (Design §7b) — sized ONCE here, index-parallel to the s-sorted
        // objects, all `None`; only `update`/`seek` mutate it. Distance-only objects never touch their slot.
        self.scenery_triggers = vec![PropTriggers::default(); validated.objects.len()];
        // scenery-animation-keyframes — precompute each animated chain's per-boundary state ONCE (the pure fn
        // of the immutable spec; the `max_s_displacement`/`sprite_index` construction-time-derived-state grain,
        // NOT per-frame state — so emit stays `&self`). `eval_chain` then reads `boundaries` `&self` per frame.
        // The v1 two-state (`n = 1`) gets `boundaries[0] = (from, 0)` — no carry — so it stays byte-identical.
        for obj in validated.objects.iter_mut() {
            if let Some(anim) = &mut obj.animate {
                for kind in PropKind::ALL {
                    if let Some(spring) = anim.get_mut(kind) {
                        spring.boundaries = chain_boundaries(spring);
                    }
                }
            }
        }
        // v1.4 — the cull margin for `s`-animated objects: the max |rendered-s − anchor| so the anchor-keyed
        // emit window still catches an object whose rendered `s` moved it into view. Generalized to the keyframe
        // chain by SAMPLING `eval_chain` over the reachable driver range (`s_reach`) — a `reach + swing` analytic
        // pad is a v0 = 0 bound INVALID under carried momentum (`scenery-shape-equation`: "chain-sampled"). Read
        // AFTER the boundary fill above — `eval_chain` reads the precomputed `boundaries`. 0 ⇒ no `s`-animation.
        self.max_s_displacement = validated
            .objects
            .iter()
            .filter_map(|o| Some(s_reach(o.animate.as_ref()?.s.as_ref()?, o.s)))
            .fold(0.0_f32, f32::max);
        // v1.6 — a SHAPED `s` also renders off its anchor: widen by `max |f(vᵢ) − s|` over the same
        // per-source grid O10 already validated finite (§4 — one sweep, two facts: `span_over` is the
        // sampler behind `finite_over`, re-run here for its extrema). The `t` span is exact (`u ∈ [0,1]`,
        // loop or one-shot — no overshoot); `position` spans the whole track. Single-channel (O10) means
        // no object carries BOTH an `s` spring and an `s` shape, but different objects may — the shared
        // `fold(max)` covers the fleet either way. 0 ⇒ no widening (byte-identical cull).
        // NOTE (fleet-global saturation, named honestly): the margin is ONE global f32, so a single
        // track-spanning shaped `s` (e.g. a position-sourced binding whose extrema reach track scale)
        // admits EVERY object into the per-frame order pass — the sort/project-cull then runs O(N_total),
        // not O(in-window). Same structural property as the v1.4 `s_reach` (a big spring widens the whole
        // fleet's window); correct-by-over-admission, profiler-gated: per-OBJECT margins are the future
        // fix if a real scene ever pays for it.
        let track_length = self.track_length();
        let shape_reach = validated
            .objects
            .iter()
            .filter_map(|o| {
                let shape = o.shape.as_ref()?;
                let binding = shape.s.as_ref()?;
                let (lo, hi, n) = match binding.x {
                    ShapeVar::T => {
                        let range = shape.t.as_ref()?.range; // O10 pairing ⇒ Some for every T binding
                        (range[0], range[1], SHAPE_DOMAIN_SAMPLES)
                    }
                    ShapeVar::Position => (0.0, track_length, SHAPE_POSITION_SAMPLES),
                };
                let (min, max) = span_over(&binding.program, lo, hi, n)?; // Some — O10 validated finite
                Some((min - o.s).abs().max((max - o.s).abs()))
            })
            .fold(0.0_f32, f32::max);
        self.max_s_displacement = self.max_s_displacement.max(shape_reach);
        // emit-hotpath-bounds §② — the sprite-id → palette-index direct-address table (CLRS 11.1), built
        // ONCE so the per-frame emit's sprite join is O(1), not an O(P) `find()` scan. O2 bounds every id <
        // cols·rows and forbids duplicates ⇒ the table is exact; `u32::MAX` marks a grid cell with no sprite.
        let cell_count = (validated.atlas.cols * validated.atlas.rows) as usize;
        let mut sprite_index = vec![u32::MAX; cell_count];
        for (i, sp) in validated.sprites.iter().enumerate() {
            sprite_index[sp.sprite as usize] = i as u32;
        }
        self.scenery_sprite_index = sprite_index;
        self.scenery = Some(validated);
    }

    /// ARM every `time`-driven spring whose approach distance has reached its trigger (Design §7c). Folded
    /// into `update` AFTER the position/time advance — a `&mut self` step the `&self` emit cannot do.
    /// Level-triggered (the CONDITION `d ≥ at` while unarmed, not the edge) ⇒ robust to frame pacing; the
    /// `is_none()` guard leaves an already-armed in-region prop alone (it keeps settling). A no-op with no
    /// scenery / no time props. (Disjoint-field borrow: `scenery` borrows `self.scenery`, the slot writes
    /// `self.scenery_triggers` — different fields, with `position`/`time` copied out first.)
    fn arm_time_triggers(&mut self) {
        let Some(scenery) = &self.scenery else {
            return;
        };
        let (position, time) = (self.position, self.time);
        for (i, obj) in scenery.objects.iter().enumerate() {
            let d = position - obj.s;
            // v1.6 shape — the shared `t` track's arm: the SAME level-triggered rule as a per-prop
            // spring (time-driven ∧ unarmed ∧ d ≥ at ⇒ stamp the clock), on the track's own slot.
            // Checked BEFORE the `animate` guard below — a shape-only object has no `animate`.
            if let Some(param) = obj.shape.as_ref().and_then(|shape| shape.t.as_ref())
                && matches!(param.driver, Driver::Time)
                && self.scenery_triggers[i].shape_t.is_none()
                && d >= param.at
            {
                self.scenery_triggers[i].shape_t = Some(time);
            }
            let Some(anim) = &obj.animate else { continue };
            for kind in PropKind::ALL {
                let Some(spring) = anim.get(kind) else {
                    continue;
                };
                // time chains are single-keyframe (O8: n ≥ 2 ⇒ distance), so keyframes[0].at IS the arm threshold.
                if matches!(spring.driver, Driver::Time)
                    && self.scenery_triggers[i].get(kind).is_none()
                    && d >= spring.keyframes[0].at
                {
                    self.scenery_triggers[i].set(kind, Some(time));
                }
            }
        }
    }

    /// RECONCILE the trigger store after a `seek` jumped `position` without advancing `time` (Design §7d):
    /// `d < at` ⇒ un-arm (seeking back before the trigger rewinds it); `d ≥ at` & unarmed ⇒ arm at the
    /// current `self.time` (crossed in via the seek); `d ≥ at` & already armed ⇒ KEEP `τ` (an in-region
    /// nudge must NOT re-stamp the clock and snap a settling spring back to `from`). Deterministic given the
    /// update/seek history — but a crossing `seek` RE-TRIGGERS rather than replays (the owned scrub cost).
    fn reconcile_time_triggers(&mut self) {
        let Some(scenery) = &self.scenery else {
            return;
        };
        let (position, time) = (self.position, self.time);
        for (i, obj) in scenery.objects.iter().enumerate() {
            let d = position - obj.s;
            // v1.6 shape — reconcile the shared `t` track's slot by the SAME three-way rule as a
            // per-prop spring (before the `animate` guard: a shape-only object has no `animate`).
            if let Some(param) = obj.shape.as_ref().and_then(|shape| shape.t.as_ref())
                && matches!(param.driver, Driver::Time)
            {
                let slot = self.scenery_triggers[i].shape_t;
                self.scenery_triggers[i].shape_t = if d < param.at {
                    None // seeked back before the trigger ⇒ rewind (re-triggers on re-approach)
                } else if slot.is_none() {
                    Some(time) // crossed in via the seek ⇒ arm at the current clock
                } else {
                    slot // in-region nudge ⇒ KEEP τ (never re-stamp a running sweep)
                };
            }
            let Some(anim) = &obj.animate else { continue };
            for kind in PropKind::ALL {
                let Some(spring) = anim.get(kind) else {
                    continue;
                };
                if !matches!(spring.driver, Driver::Time) {
                    continue;
                }
                let slot = self.scenery_triggers[i].get(kind);
                let reconciled = if d < spring.keyframes[0].at {
                    None
                } else if slot.is_none() {
                    Some(time)
                } else {
                    slot
                };
                self.scenery_triggers[i].set(kind, reconciled);
            }
        }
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
    /// `unsafe` view's backing pointer is stable (the scenery `scenery_vbuf` twin).
    pub(crate) fn set_text(&mut self, validated: TextConfig) {
        let font = &validated.font;
        let labels: Vec<LaidLabel> = validated
            .labels
            .iter()
            .map(|label| {
                let mpp = 1.0 / font.line_height; // canonical unit — see the doc comment above
                let quads = layout(&label.text, &font.glyphs, font.base, mpp);
                // §8 — precompute each animated chain's per-boundary state ONCE (the set_scenery grain: a pure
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
        let track_length = self.track_length();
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

    /// Emit the textured-ground field for this frame, GROUPED by `texture_id` (ascending) so each
    /// ground texture is one contiguous, separately-drawable bucket (`ranges`: [id, start, count] per
    /// non-empty bucket). Rides the SAME visible window + strips as the road (`visible_window`), so
    /// the field's inner edge re-emits the road's own edge corners (watertight). Per id × strip ×
    /// span-of-that-id × side: cut the strip to the span's half-open `[start, end)` (merge-safe via
    /// `sample`) and emit one trapezoid. Single-texture is one bucket ⇒ byte-identical to ungrouped.
    pub(crate) fn emit_field_into(
        &self,
        buf: &mut Vec<f32>,
        ranges: &mut Vec<u32>,
        atlas_ranges: &mut Vec<f32>,
    ) {
        if self.field_spans.is_empty() {
            return; // road-only baseline: no field declared ⇒ nothing emitted
        }
        let player = self.sample(self.position);
        let cam = self.camera_at(&player);
        let tile_anchor = field_tile_anchor(player.surface_length);

        let Some(window) = self.visible_window() else {
            return;
        };

        // Emit buckets in ASCENDING texture_id (each id = one contiguous draw bucket) WITHOUT the old
        // per-frame `ids` Vec (collect + sort + dedup) — emit-hotpath-bounds §③: track the last id emitted
        // and find the next-larger present id by a single `min`. ZERO per-frame allocation; `buf` + `ranges`
        // are byte-identical to the old sort-then-filter (same ascending order, same within-id span order).
        // O(D·S) like the old per-id filter (D, S tiny ⇒ the alloc was the only realistic cost; a counting
        // sort would need a reusable scratch threaded through the `&self` emit for a sub-negligible compare
        // saving — not worth the plumbing, §③ rationale).
        let mut last: Option<u32> = None;
        loop {
            // The next distinct id strictly greater than `last` (None ⇒ the smallest) — the ascending walk.
            let next = self
                .field_spans
                .iter()
                .filter(|s| s.sprite.is_none()) // FILE spans only; ATLAS-CELL spans emit in the loop below
                .map(|s| s.texture_id)
                .filter(|&id| last.is_none_or(|l| id > l))
                .min();
            let Some(texture_id) = next else { break };
            last = Some(texture_id);

            let bucket_start = (buf.len() / FIELD_FLOATS_PER_VERTEX) as u32;
            // The id-filter runs ONCE per id (not per strip); each span walks only the strips it covers
            // (emit_field_span → span_strip_range), not the whole window. Within-id order = field_spans order.
            for span in self
                .field_spans
                .iter()
                .filter(|s| s.sprite.is_none() && s.texture_id == texture_id)
            {
                self.emit_field_span(buf, &cam, span, window, tile_anchor);
            }
            let count = (buf.len() / FIELD_FLOATS_PER_VERTEX) as u32 - bucket_start;
            if count > 0 {
                ranges.extend_from_slice(&[texture_id, bucket_start, count]);
            }
        }

        // ── ATLAS-CELL buckets (`sprite` set): one bucket per span, carrying its fields-atlas sub-rect
        // [u0,v0,u1,v1] (grid_cell_uv on `self.fields_atlas` — the objects' UV twin, against its OWN grid
        // rather than scenery's) + [start, count] as f32 (the `text_ranges` index-as-f32 idiom). The verts
        // are the SAME stride-5 records file spans emit (only the FRAGMENT differs — fract-tile vs REPEAT),
        // so `max_field_floats` is unchanged. NO panic on the emit path: skip if the atlas is absent — E5
        // guarantees `sprite` set ⟹ `fields_atlas` present, so this `else continue` is the §3 fail-safe,
        // never taken in a validated engine.
        let atlas = self.fields_atlas;
        for span in self.field_spans.iter().filter(|s| s.sprite.is_some()) {
            let (Some(sprite), Some(atlas)) = (span.sprite, atlas) else {
                continue;
            };
            let [u0, v0, u1, v1] = grid_cell_uv(sprite, span.cell_span, &atlas);
            let bucket_start = (buf.len() / FIELD_FLOATS_PER_VERTEX) as u32;
            self.emit_field_span(buf, &cam, span, window, tile_anchor);
            let count = (buf.len() / FIELD_FLOATS_PER_VERTEX) as u32 - bucket_start;
            if count > 0 {
                atlas_ranges.extend_from_slice(&[
                    u0,
                    v0,
                    u1,
                    v1,
                    bucket_start as f32,
                    count as f32,
                ]);
            }
        }
    }

    /// Emit one field span's trapezoids: the strips it covers × its side(s). Walks ONLY the contiguous
    /// `qi` sub-range the span overlaps (`span_strip_range`), not the whole window; each strip is cut to
    /// the span's half-open `[start, end)` (merge-safe via `sample`) then handed to `emit_field_trapezoid`.
    /// The bucket caller (`emit_field_into`) orders by `texture_id`; within a span this emits near→far.
    fn emit_field_span(
        &self,
        buf: &mut Vec<f32>,
        cam: &Camera,
        span: &FieldSpan,
        (w_lo, w_hi, start, end): (f32, f32, usize, usize),
        tile_anchor: f32,
    ) {
        // `end` is Some post-construction (resolve_and_validate_fields); unwrap_or(w_hi) is panic-free.
        let span_end = span.end.unwrap_or(w_hi);
        let (qi_lo, qi_hi) = span_strip_range(&self.samples[start..end], span.start, span_end);

        // Forward sample cursor (emit-hotpath-bounds §①), seeded ONCE per span (O(log N)) at the span's
        // effective start — every `cut_b`/`cut_t` below is ≥ this and the sequence is monotone
        // non-decreasing across the qi sweep, so `cursor_advance` only moves forward and lands on the same
        // bracket `partition_point` would ⇒ `sample_between` is byte-identical to the old per-strip
        // `self.sample(cut)`, minus the per-strip O(log N) search (now O(strips) per span). Monotone even
        // across a skipped strip: `cut_b(qi) ≥ cut_t(qi-1)` — both clamp `samples[start+qi-1].arc_length`
        // (one with `.min`, the other with `.max`), so the cut sequence never steps back.
        let span_lo = span.start.max(w_lo);
        let mut c = self.samples.partition_point(|p| p.arc_length <= span_lo);
        let materialize = |samples: &[TrackPoint], c: &mut usize, s: f32| -> TrackPoint {
            *c = cursor_advance(samples, *c, s);
            let hi = (*c).min(samples.len() - 1);
            sample_between(&samples[hi.saturating_sub(1)], &samples[hi], s)
        };

        for qi in qi_lo..=qi_hi {
            // strip qi = [samples[start+qi-1], samples[start+qi]], clamped to the window AND the span.
            let cut_b = self.samples[start + qi - 1]
                .arc_length
                .max(w_lo)
                .max(span.start);
            let cut_t = self.samples[start + qi].arc_length.min(w_hi).min(span_end);
            if cut_b >= cut_t {
                continue; // a boundary-touching strip contributes nothing
            }
            let bottom = materialize(&self.samples, &mut c, cut_b);
            let top = materialize(&self.samples, &mut c, cut_t);
            for &sign in span.side.signs() {
                emit_field_trapezoid(buf, cam, &bottom, &top, sign, tile_anchor);
            }
        }
    }

    /// Emit this frame's textured billboards. Reads the validated, s-sorted `scenery.objects`, culls them
    /// to the visible window (a binary-search slice — the road/field idiom), builds each card on the road
    /// frame (`base = C(s) + N(s)·lateral`, `base.y = sample(s).center.y + elevation`, size = `worldSize ·
    /// scale`), with its horizontal axis YAWED about world-up by `rotationDeg` (h = right·cos α + tangent·sin
    /// α; α=0 ⇒ down-road facing, the byte-identical baseline), projects its 4 corners with the SAME
    /// `Camera::project` the road uses (`w = 1`, Arch B), and writes the field's `·scale` perspective-UV
    /// payload (the fragment divides it back).
    ///
    /// Cards draw BACK-TO-FRONT (far→near) so the alpha blend (depthMask off) composites correctly. The
    /// sort key is `cz = (base − eye)·forward` — the buffer's OWN depth metric (`forward.y = 0` ⇒
    /// height-independent), NOT Euclidean distance, which disagrees at large lateral offset on a bend
    /// (contract guar. 6). `total_cmp` + a STABLE sort ⇒ equal-depth cards keep s-order ⇒ deterministic (§11).
    /// A card whose `cz` exceeds `CULL_MAX_CZ` is dropped (object-far-cull.md) — the `s`-window above is
    /// only an arc-length PROXY for camera distance; this is the actual camera-relative bound, using the
    /// SAME `cz` already computed for the sort key. A card whose RENDERED `s` has fallen more than
    /// `CULL_PAST_MARGIN_M` behind the player is also dropped (object-far-cull.md near/"past" cull
    /// amendment) — a road-position guard `cz` can't express, since a behind-in-`s` card can still have
    /// `cz > 0` on a bend.
    pub(crate) fn emit_scenery_into(&self, buf: &mut Vec<f32>) {
        let Some(scenery) = &self.scenery else {
            return; // no scenery declared ⇒ byte-identical road + field baseline (contract 6.1)
        };
        let Some((w_lo, w_hi, _, _)) = self.visible_window() else {
            return; // player past the track end → nothing visible
        };

        // Cull to the visible window — the s-sorted objects make this a binary-search slice (the road /
        // field walk). Strict bounds: a card exactly at an edge would project off-screen / unstably.
        // Widen the anchor-keyed window by the max `s`-animation displacement so an object whose rendered `s`
        // moved it INTO view (anchor outside, rendered inside) is still emitted (§6.12). 0 ⇒ no widening
        // (byte-identical to v1.3). The extra objects this admits get culled in the build below — behind
        // the camera via `Camera::project`'s CULL_MIN_CZ, or beyond it via CULL_MAX_CZ (object-far-cull.md).
        let margin = self.max_s_displacement;
        let lo = scenery.objects.partition_point(|o| o.s <= w_lo - margin);
        let hi = scenery.objects.partition_point(|o| o.s < w_hi + margin);
        if lo >= hi {
            return; // nothing in this frame's window
        }

        let cam = self.camera_at(&self.sample(self.position));

        // Back-to-front order (contract guar. 6). One small per-frame Vec over the in-view slice (bounded
        // by N_objects, small) — the same shape as emit_field_into's per-frame `ids` sort, and NOT the
        // zero-copy `scenery_vbuf` (that stays alloc-free). Each entry carries its TrackPoint AND its
        // resolved `lateral` (the shape_t/lp precedent, extended — `resolve_prop` is pure and deterministic
        // at a fixed (position, time, triggers), so re-calling it in the build loop below would recompute
        // the IDENTICAL value; carrying it here removes that redundant per-object call) so the card build
        // below need not re-derive either. cz is height-independent, so base.y here is immaterial to
        // the key; it is the true foot point for clarity.
        let mut order: Vec<SceneryOrderEntry> = scenery.objects[lo..hi]
            .iter()
            .enumerate()
            .filter_map(|(wi, obj)| {
                let index = lo + wi; // absolute index — `scenery.objects` ↔ `scenery_triggers` (Design §4/§7)
                // v1.6 — the shared `t` track is resolved ONCE per object per frame and carried in the
                // order tuple (the lp precedent), so every binding — sort pass AND build pass — reads
                // the SAME parametric value (guarantee 13).
                let shape_t = self.resolve_shape_t(obj, index);
                // The RENDERED position: `s`-animation springs it from the authored anchor `obj.s`. The
                // driver reads the ANCHOR (resolve_prop ⇒ d = position − obj.s), so `s` never self-references;
                // `sample` clamps an off-track rendered s. Cull/sort/build all use this lp (v1.4, §6.12).
                let rendered_s = self.resolve_prop(obj, index, PropKind::S, obj.s, shape_t);
                // Near/"past" cull (object-far-cull.md amendment): drop an object whose RENDERED `s` has
                // fallen more than CULL_PAST_MARGIN_M behind the player — "you have driven past it". Reads
                // rendered_s, never the authored anchor `obj.s`, so a spring/shape swinging the drawn
                // position back behind the player is caught even when its anchor is still ahead. `cz`
                // alone can't express "past" (a behind-in-`s` object can have cz > 0 on a bend), so this
                // is a road-position check, independent of the cz far-cull below.
                if rendered_s < self.position - CULL_PAST_MARGIN_M {
                    return None;
                }
                let lp = self.sample(rendered_s);
                // Animated `lateral` is resolved next: it (and only it) perturbs the cz sort key — forward.y
                // = 0 makes elevation cz-immaterial, and rotation/scale move only corner offsets (Design §4).
                // Carried forward in the tuple below so the build loop doesn't re-resolve it (see above).
                let lateral =
                    self.resolve_prop(obj, index, PropKind::Lateral, obj.lateral, shape_t);
                let base = Vec3 {
                    x: lp.center.x + lp.right_x() * lateral,
                    y: lp.center.y + obj.elevation_m, // cz-immaterial (forward.y = 0); the constant foot point
                    z: lp.center.z + lp.right_z() * lateral,
                };
                Some((
                    cam.depth(base),
                    index,
                    obj,
                    lp,
                    shape_t,
                    lateral,
                ))
            })
            // Camera-relative far cull (object-far-cull.md) AND near-clip cull: a card whose foot sits
            // closer than NEAR_PLANE has `scale = CAMERA_DEPTH / cz` blow up (cz→0⁺ ⇒ scale→∞) in the
            // vertex shader — NOT caught by its `step(1e-4, cz)` safety net (1e-4, tuned for the pure
            // behind-camera case, far too permissive for this). A sound but INCOMPLETE pre-filter: see
            // the authoritative per-corner check below (a wide/rotated card's corner can dip inside
            // NEAR_PLANE even when its foot clears it — this catches the common case cheaply).
            .filter(|entry| entry.0 >= NEAR_PLANE && entry.0 <= CULL_MAX_CZ)
            .collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0)); // descending cz: farthest card emitted first

        for (_, index, obj, lp, shape_t, lateral) in &order {
            // Resolve each animatable property at the current (position, time, trigger store) — the constant
            // path when un-animated (guar. 12). `lateral` was already resolved for the cz sort above and is
            // carried in the order tuple (not re-resolved — `resolve_prop` is pure, so a second call would
            // return the identical value; Design §4).
            let lateral = *lateral;
            let rotation_deg = self.resolve_prop(
                obj,
                *index,
                PropKind::RotationDeg,
                obj.rotation_deg,
                *shape_t,
            );
            // O5: gate on the RESOLVED scale (Tiger's call) — the live, per-frame value, not
            // `obj.scale` frozen at authoring time. `obj.scale == 0` is legitimate "starts hidden," but
            // if `animate.scale` is also declared (a pop-in), the object must stop being skipped the
            // moment the spring carries it away from 0 — checking the declared field would keep it
            // hidden FOREVER, since `resolve_prop`'s spring arm never even reads `obj.scale` again once
            // a spring exists. Gating here, after resolve_prop, reflects "is it visible RIGHT NOW", the
            // only question that matters while the player is actually driving past it.
            let scale = self.resolve_prop(obj, *index, PropKind::Scale, obj.scale, *shape_t);
            if scale == 0.0 {
                continue;
            }
            let elevation_m =
                self.resolve_prop(obj, *index, PropKind::ElevationM, obj.elevation_m, *shape_t);
            let pitch_deg =
                self.resolve_prop(obj, *index, PropKind::PitchDeg, obj.pitch_deg, *shape_t);
            let roll_deg =
                self.resolve_prop(obj, *index, PropKind::RollDeg, obj.roll_deg, *shape_t);
            // Join to the object's sprite (its world size + UV cell) via the §② direct-address table —
            // O(1), replacing the old O(P) `sprites.iter().find()`. O3 (validate_scenery) guarantees the
            // sprite is declared, so this never misses; the two `else continue` are the fail-loud-not-panic
            // backstop (§3 — no panic in the per-frame hot path), never hit: an out-of-grid id, or an
            // empty-cell SENTINEL (`u32::MAX`) indexing past `sprites`, both fall through to `continue`.
            let Some(&pi) = self.scenery_sprite_index.get(obj.sprite as usize) else {
                continue;
            };
            let Some(sprite) = scenery.sprites.get(pi as usize) else {
                continue;
            };
            // The ½-texel-inset UV rect of the sprite's grid cell: [u0, v0, u1, v1] = left, top, right,
            // bottom (v = 0 is the atlas TOP — unflipped upload, §4). ST2's `grid_cell_uv`.
            let [u0, v0, u1, v1] = grid_cell_uv(obj.sprite, sprite.cell_span, &scenery.atlas);

            // Scaled world extents: half the width along the card's horizontal axis, full height along world up.
            let half_w = sprite.world_size[0] * scale * 0.5;
            let height = sprite.world_size[1] * scale;
            let base_y = lp.center.y + elevation_m; // ride the graded surface (+ optional lift)

            // 3-axis rotation (v1.4, guar. 10): YAW about world-up, PITCH about the card's right axis, ROLL
            // about its facing normal. The card's local frame is ê_x = right = N(s), ê_y = world-up, ê_z =
            // tangent = T(s) (the facing). `rotate` turns a local offset (vx along right, vy up, vz facing) by
            // roll → pitch → yaw; we rotate the local card axes — (1,0,0) = right, (0,1,0) = up — then map them
            // to world via the frame → right'/up'. A corner is foot + lx·right' + ly·up' (lx the half-width,
            // ly the height), pivoting about the base foot-center. At pitch = roll = 0 this collapses to the
            // v1.1 yaw formula BYTE-for-byte (rotate ⇒ right' = right·cy + tangent·sy, up' = world-up).
            let (sy, cy) = rotation_deg.to_radians().sin_cos();
            let (sp, cp) = pitch_deg.to_radians().sin_cos();
            let (sr, cr) = roll_deg.to_radians().sin_cos();
            let rotate = |vx: f32, vy: f32, vz: f32| {
                let (x1, y1, z1) = (cr * vx - sr * vy, sr * vx + cr * vy, vz); // roll about ê_z (facing)
                let (x2, y2, z2) = (x1, cp * y1 - sp * z1, sp * y1 + cp * z1); // pitch about ê_x (right)
                (cy * x2 - sy * z2, y2, sy * x2 + cy * z2) // yaw about ê_y (up)
            };
            let (ax, ay, az) = rotate(1.0, 0.0, 0.0); // rotated card-RIGHT, in (ê_x, ê_y, ê_z) coords
            let (bx, by, bz) = rotate(0.0, 1.0, 0.0); // rotated card-UP
            // Map the rotated local axes to world via the frame (ê_x = right, ê_y = up, ê_z = tangent).
            let (rx, rz, tx, tz) = (lp.right_x(), lp.right_z(), lp.tangent_x(), lp.tangent_z());
            let right_w = Vec3 {
                x: ax * rx + az * tx,
                y: ay,
                z: ax * rz + az * tz,
            };
            let up_w = Vec3 {
                x: bx * rx + bz * tx,
                y: by,
                z: bx * rz + bz * tz,
            };
            let foot_x = lp.center.x + rx * lateral; // base foot-center (the v1.4 pivot)
            let foot_z = lp.center.z + rz * lateral;
            // Pivot the WHOLE 3-axis rotation about `rotationOrigin` (guar. 10). Rotating a rigid card about a
            // pivot P only TRANSLATES each corner by Δ = how far P's chosen local point moved under R:
            //   corner = corner_v14 + px·(N(s) − right_w) + py·(up − up_w)
            // where corner_v14 = foot + lx·right_w + ly·up_w is the v1.4 (foot-pivot) corner and (px, py) is
            // the origin in card-LOCAL metres. At zero rotation right_w = N(s) and up_w = up EXACTLY (the
            // `rotate` closure returns (1,0,0)/(0,1,0) with no rounding) ⇒ Δ = 0 ⇒ byte-identical for ANY
            // origin (the pivot moves only a ROTATED card); at the default [0.5,0], px = py = 0 ⇒ Δ = 0 ⇒ the
            // v1.4 emit byte-for-byte. Adding Δ LAST keeps corner_v14 the untouched v1.4 sum (sum + 0.0 == sum).
            let [origin_x, origin_y] = obj.rotation_origin; // [0,1]×[0,1], validated (O11)
            let px = (origin_x - 0.5) * 2.0 * half_w; // originX 0.5 = center ⇒ px 0; 0/1 = ∓half_w (card edges)
            let py = origin_y * height; // originY 0 = foot ⇒ py 0; 1 = top
            // Δ = px·(right_unrot − right_w) + py·(up_unrot − up_w). right_unrot = N(s) = (rx, 0, rz);
            // up_unrot = world-up = (0, 1, 0). Once per card (not per corner) — +6 mul / +6 add, negligible.
            let dx = px * (rx - right_w.x) + py * (0.0 - up_w.x);
            let dy = px * (0.0 - right_w.y) + py * (1.0 - up_w.y);
            let dz = px * (rz - right_w.z) + py * (0.0 - up_w.z);
            // A world corner at half-width offset `lx` (along right') and height `ly` (along up'), pivoted.
            let corner = |lx: f32, ly: f32| Vec3 {
                x: foot_x + lx * right_w.x + ly * up_w.x + dx,
                y: base_y + lx * right_w.y + ly * up_w.y + dy,
                z: foot_z + lx * right_w.z + ly * up_w.z + dz,
            };
            let off_l = -half_w; // left edge of the card (along right')
            let off_r = half_w; // right edge

            // project-in-shader: no per-corner PROJECTION here anymore — the vertex shader projects the
            // raw world-space corners (its behind-camera safety net is the per-vertex branchless step(),
            // the road/field twin). But the near-clip DECISION stays in Rust (the RFC's own architecture:
            // Rust resolves the cz-dependent decisions — the sort key, the far/"past" culls above — GPU
            // only does the final per-vertex projection). It has to: a GLSL vertex invocation sees ONE
            // vertex, not its quad's siblings, so it structurally cannot express "drop the WHOLE card if
            // ANY corner is unsafe" — only Rust, which builds all 4 corners together, can. Skipping this
            // would let a wide/rotated card blow up `scale = CAMERA_DEPTH / cz` in the shader for just
            // the one corner whose cz dipped inside NEAR_PLANE (the foot-only sort-pass filter above is
            // sound but incomplete — see `feedback_near_clip_cull_needs_per_corner.md`), splaying the
            // quad into a screen-spanning wedge instead of vanishing.
            let bl = corner(off_l, 0.0);
            let br = corner(off_r, 0.0);
            let tl = corner(off_l, height);
            let tr = corner(off_r, height);
            if [bl, br, tl, tr].iter().any(|c| cam.depth(*c) < NEAR_PLANE) {
                continue;
            }

            // record = [cornerX, cornerY, cornerZ, u, v] — WORLD-SPACE + RAW (unscaled) u/v; the shader
            // projects the corner and multiplies u/v by its own computed `scale` (the field ÷scale idiom,
            // OQ7 — same math, only relocated CPU → GPU). TOP corners carry v0 (atlas top), BOTTOM v1
            // (atlas bottom) — the unflipped upload, unchanged.
            let vert = |corner: Vec3, u: f32, v: f32| [corner.x, corner.y, corner.z, u, v];
            // quad-index-buffer Phase 5: 4 unique corners (BL,BR,TR,TL) via push_quad4! — TOP corners
            // carry v0 (atlas top), BOTTOM v1 (unflipped).
            push_quad4!(
                buf,
                &vert(bl, u0, v1),
                &vert(br, u1, v1),
                &vert(tr, u1, v0),
                &vert(tl, u0, v0),
            );
        }
    }

    /// The object's shared parameter value `t` for this frame, or `None` when it declares no `t` track —
    /// resolved ONCE per object per frame in the emit walk and THREADED to every `resolve_prop` call
    /// (guarantee 13: two+ bindings on one `t` read the SAME value — that shared value is what makes
    /// the pair a parametric point `(x(t), y(t))`). The sweep is LINEAR in the driver (Design §5):
    /// `raw = (drv − at)/over`; parked at `t0` before the trigger; then one-shot `min(raw, 1)` — holds
    /// `t1` — or `looped` `rem_euclid(1)` — wraps, `u ∈ [0, 1)`, seamless iff the curve is closed (OQ6).
    /// Distance (the default) reads the approach distance ⇒ pure in `position`, scrub-exact; time reads
    /// the v1.3 arm slot (`shape_t`, stamped by update/seek) — the 6.2 wall-clock carve-out. `&self` (pure).
    fn resolve_shape_t(&self, obj: &SceneryObject, index: usize) -> Option<f32> {
        let param = obj.shape.as_ref()?.t.as_ref()?;
        let raw = match param.driver {
            Driver::Distance => (self.position - obj.s - param.at) / param.over,
            Driver::Time => self.scenery_triggers[index]
                .shape_t
                .map_or(0.0, |armed_at| (self.time - armed_at) / param.over),
        };
        let u = if raw <= 0.0 {
            0.0 // before the trigger ⇒ parked at t0 (both modes)
        } else if param.looped {
            // LOOP: wraps forever — u ∈ [0, 1). `rem_euclid` births NaN from an INFINITE raw: O10
            // bounds the distance driver at construction, but the TIME driver's clock is unbounded,
            // so a wall-clock sweep can outgrow f32 under an O10-legal tiny `over`. Saturate to t1
            // (the one-shot arm's own saturation), never emit NaN (§7 — no silent garbled card).
            let wrapped = raw.rem_euclid(1.0);
            if wrapped.is_finite() { wrapped } else { 1.0 }
        } else {
            raw.min(1.0) // ONE-SHOT: holds t1 after one sweep (inf raw saturates here too)
        };
        Some(param.range[0] + u * (param.range[1] - param.range[0]))
    }

    /// The animated value of one scenery property at the current `(self.position, self.time, trigger store)`,
    /// or its constant `konst` when the property is not animated (engine-scenery-objects.v1.3 guar. 12). The
    /// closed-form `spring::eval` does the math; this just picks the driving variable: distance ⇒ approach
    /// distance `d = position − s`; time ⇒ `self.time − τ_trigger` (or `from` while unarmed). `&self` (pure).
    /// `shape_t` is the per-object memoized track value from `resolve_shape_t` (v1.6, guarantee 13).
    fn resolve_prop(
        &self,
        obj: &SceneryObject,
        index: usize,
        kind: PropKind,
        konst: f32,
        shape_t: Option<f32>,
    ) -> f32 {
        // v1.6 — the shape channel is the OUTERMOST rule (Design §5): a shaped positional prop is
        // DERIVED, y = f(variable). Single-channel (O10) bars animate/oscillate on a shaped prop, so
        // returning here never skips a live spring/LFO below.
        if let Some(binding) = obj.shape.as_ref().and_then(|shape| shape.get(kind)) {
            let v = match binding.x {
                // O10 pairs every x:"t" binding with a t spec ⇒ shape_t is Some here; the konst return
                // is the fail-soft never-hit backstop (§3: no panic on the per-frame hot path — the
                // sprite-index `else continue` precedent).
                ShapeVar::T => match shape_t {
                    Some(t) => t,
                    None => return konst,
                },
                ShapeVar::Position => self.position,
            };
            let y = eval_expr(&binding.program, v);
            // The OQ1 dev-build tripwire for the documented between-samples residual (a pole the O10
            // 257/1025-point sampler missed). Compiled out of the release .wasm — no shipped panic path.
            debug_assert!(
                y.is_finite(),
                "shape f(v) went non-finite between domain samples"
            );
            return y;
        }
        // base = the spring's value (or the authored constant) — engine-scenery-objects.v1.3.
        let base = match obj.animate.as_ref().and_then(|a| a.get(kind).as_ref()) {
            Some(spring) => match spring.driver {
                Driver::Distance => eval_chain(spring, self.position - obj.s),
                Driver::Time => self.scenery_triggers[index]
                    .get(kind)
                    .map_or(spring.from, |t0| eval_chain(spring, self.time - t0)),
            },
            None => konst,
        };
        // + the idle-oscillation OFFSET (C1 compose, scenery-idle-oscillation). No oscillator on this prop ⇒
        // return `base` EXACTLY — a `base + 0.0` would flip a `-0.0` base to `+0.0`, a byte change that would
        // break the byte-identical-when-absent baseline; so we branch, not add zero.
        match obj.oscillate.as_ref().and_then(|o| o.get(kind)) {
            Some(spec) => base + eval_oscillation(spec, self.time),
            None => base,
        }
    }

    /// The shared parameter-track value `t` for a shaped label's `x:"t"` bindings, or `None` if it has no
    /// `t` track (§8 — the scenery `resolve_shape_t` twin, DISTANCE-ONLY: `raw = (position − anchor_s −
    /// at)/over`, parked at `t0` before the trigger, then one-shot `min(raw,1)` (holds `t1`) or `looped`
    /// `rem_euclid` wrap). Memoized ONCE per label per frame so a parametric pair reads the SAME value. `&self`.
    fn resolve_text_shape_t(&self, label: &LaidLabel) -> Option<f32> {
        let param = label.shape.as_ref()?.t.as_ref()?;
        let raw = (self.position - label.s - param.at) / param.over; // distance-only (T8)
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

    /// The resolved value of one text-label property at `self.position`, or its constant `konst` when the
    /// property is neither shaped nor sprung (§8 — the scenery `resolve_prop` twin, distance-only). Shape is
    /// OUTERMOST: a shaped positional prop is DERIVED `y = f(variable)`; single-channel (T8) bars a spring on
    /// it, so the shape return never skips a live spring. `shape_t` is the label's memoized track value.
    /// No trigger store / `self.time` / oscillation (text is distance-only). `&self` (pure — scrub-exact, 6.2).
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
                ShapeVar::Position => self.position,
            };
            let y = eval_expr(&binding.program, v);
            debug_assert!(
                y.is_finite(),
                "text shape f(v) went non-finite between domain samples"
            );
            return y;
        }
        match label.animate.as_ref().and_then(|a| a.get(kind).as_ref()) {
            Some(spring) => eval_chain(spring, self.position - label.s),
            None => konst,
        }
    }

    /// Emit this frame's glyph billboards (engine-text.v1, 1.1.0 road-only). ONE draw group: ROAD-anchored
    /// (the scenery frame `R = N(s)`, no flip), blended + depth-TESTED, cz-sorted back-to-front. Layout ran
    /// at construction (set_text); here we resolve the §8 distance springs, place + project + emit. A label
    /// whose `cz` exceeds `CULL_MAX_CZ` is dropped (object-far-cull.md) — the scenery `emit_scenery_into`
    /// twin: the `s`-window below is only an arc-length proxy for camera distance, not the bound itself. A
    /// label whose RENDERED `s` has fallen more than `CULL_PAST_MARGIN_M` behind the player is also
    /// dropped (object-far-cull.md near/"past" cull amendment) — a road-position guard `cz` can't express.
    pub(crate) fn emit_text_into(&self, buf: &mut Vec<f32>, ranges: &mut Vec<f32>) {
        let Some(text) = &self.text else {
            return; // no text declared ⇒ byte-identical road + field + scenery baseline (contract 6.1)
        };
        let Some((w_lo, w_hi, _, _)) = self.visible_window() else {
            return; // no road window (player past the track end) ⇒ no road label visible
        };
        let cam = self.camera_at(&self.sample(self.position));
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
            if s_rendered < self.position - CULL_PAST_MARGIN_M {
                continue;
            }
            let lateral =
                self.resolve_text_prop(label, TextPropKind::Lateral, label.lateral, shape_t);
            let elevation =
                self.resolve_text_prop(label, TextPropKind::ElevationM, label.elevation_m, shape_t);
            let lp = self.sample(s_rendered);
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
    ///
    /// The sample table is sorted by arc_length but NOT uniformly spaced: a straight segment
    /// contributes a single entry, an arc one per SEGMENT_LENGTH. So it binary-searches the
    /// bracketing pair by arc_length rather than indexing by s / SEGMENT_LENGTH; on a uniform
    /// table this returns the identical pair + fraction as the old O(1) index.
    pub fn sample(&self, s: f32) -> TrackPoint {
        let s = s.max(0.0);

        // partition_point returns the first index whose arc_length is STRICTLY greater than s — the upper
        // bracket `hi` (clamped into range so s past the track end pins to the last entry via the t clamp in
        // `sample_between`). The lower bracket is hi − 1 (`hi` ≥ 1: samples[0].arc_length == 0 ≤ s). The
        // interpolation itself is the shared `sample_between` seam — the per-frame emit forward cursor
        // (emit_into / emit_field_span) reaches it WITHOUT this binary search (emit-hotpath-bounds §①).
        let hi = self
            .samples
            .partition_point(|p| p.arc_length <= s)
            .min(self.samples.len() - 1);
        let lo = hi.saturating_sub(1);
        sample_between(&self.samples[lo], &self.samples[hi], s)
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
