//! `struct Engine`, the one `#[wasm_bindgen]` façade, and its WHOLE inherent `impl` (two blocks: the JS
//! surface + a plain block for the Rust-only construction path). It holds one `Core` and one struct per
//! layer, each with its whole `impl` in its own file: core.rs, layers/road.rs, layers/field.rs,
//! layers/scenery.rs, layers/text.rs, layers/light.rs. A layer reads the core and never another layer.
//! The pure geometry leaves live beside their owners (route/sample, base/atlas, layers/field/mesh,
//! layers/text/layout), each owner's schema + rules beside it, and the test-only API in test_ext.rs.

use crate::config_wire::{self, SectionTag};
use crate::base::consts::{
    CAMERA_HEIGHT, SEGMENT_LENGTH, VALUES_CAMERA_SLOTS, ViewDistance,
};
use crate::base::atlas::AtlasGrid;
use crate::contract::EngineConfig;
use crate::layers::field::schema::{
    FieldSpan, resolve_and_validate_fields, validate_field_atlas_cells,
};
use crate::layers::scenery::schema::SceneryConfig;
use crate::layers::text::schema::TextConfig;
use crate::route::schema::{LaneSpan, RouteInput};
use crate::core::Core;
use crate::layers::field::FieldLayer;
use crate::layers::light::LightLayer;
use crate::macros::zero_copy_pass;
use crate::rows::Rows;
use crate::layers::road::RoadLayer;
use crate::layers::scenery::SceneryLayer;
use crate::layers::text::TextLayer;
use crate::route::track::{
    TrackPoint, assign_lane_types, assign_lane_widths, integrate_track, lane_breakpoints,
    split_segments_at, validate_lanes, horizontal_length,
};
use wasm_bindgen::prelude::*;

#[cfg_attr(not(feature = "tooling"), wasm_bindgen)]
pub struct Engine {
    /// The state every layer reads: the route, the playhead, the transport and the aspect (core.rs).
    /// `#[wasm_bindgen(skip)] pub`: off the JS surface, Rust-public so `tests/` can drive and read it.
    #[cfg_attr(not(feature = "tooling"), wasm_bindgen(skip))]
    pub core: Core,
    /// The road ribbon: always there, because every track has a route (layers/road.rs).
    #[cfg_attr(not(feature = "tooling"), wasm_bindgen(skip))]
    pub road: RoadLayer,
    /// The textured ground (layers/field.rs). `None` when the track has no field spans.
    #[cfg_attr(not(feature = "tooling"), wasm_bindgen(skip))]
    pub field: Option<FieldLayer>,
    /// The roadside billboards (layers/scenery.rs). `None` when the track declares no scenery.
    #[cfg_attr(not(feature = "tooling"), wasm_bindgen(skip))]
    pub scenery: Option<SceneryLayer>,
    /// The road-anchored labels (layers/text.rs). `None` when the track declares no text.
    #[cfg_attr(not(feature = "tooling"), wasm_bindgen(skip))]
    pub text: Option<TextLayer>,
    /// The light of the frame (layers/light.rs): the ambient colour, the sky colour and the scene's
    /// lights. `None` when the scene writes no light value.
    #[cfg_attr(not(feature = "tooling"), wasm_bindgen(skip))]
    pub lighting: Option<LightLayer>,
    /// The frame's ONE value block (lib-world-objects, Decision 7): `[camera 2][asset sizes
    /// 2·A][placed object records 9·O][label records 9·L][light]`, in the track's order, the light
    /// slice last (light-sources: no offset before it moves). Sized ONCE by
    /// `install_layers` from the declared layers (a copy never allocates), written all-or-nothing by
    /// its two entries — `set_value_block` (Rust-only, the tests) and `commit_value_block` (the JS
    /// entry, lib-value-entry), both through `adopt_value_block` — and read by each layer's emit
    /// through its slice. `#[wasm_bindgen(skip)]`: off the JS surface.
    #[cfg_attr(not(feature = "tooling"), wasm_bindgen(skip))]
    pub values: Vec<f32>,
    /// The frame's STAGING block (lib-value-entry): the same length as `values`, the block JavaScript
    /// writes through `value_view`. `commit_value_block` checks it, copies it into `values` and seats
    /// the camera from its slots 0–1 (decision 62). One copy inside the engine, no allocation per
    /// frame: a `&[f32]` argument would make the generated glue call `__wbindgen_malloc` on every
    /// call (`from_config_bytes`'s glue does). Its two camera slots start at the default seat, so a
    /// commit that wrote only the layer slots keeps the camera. `#[wasm_bindgen(skip)] pub`: off the
    /// JS surface (the view is `value_view`), Rust-public so `tests/` can write it natively.
    #[cfg_attr(not(feature = "tooling"), wasm_bindgen(skip))]
    pub staging: Vec<f32>,
    /// The camera of the frame, `[pos.x, pos.y, pos.z, forward.x, forward.y, forward.z]`, written by
    /// `fill_camera` and read by JavaScript through two views over this array (`camera_ptr`). Engine-owned
    /// scratch, so a frame makes no `Vec` for the camera (frame-static-memory). Private: off the JS
    /// surface, and valid only after a `fill_camera` for the current position.
    camera: [f32; 6],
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
zero_copy_pass!(
    optional lighting,
    max_glow_draw_bytes,
    fill_glow_and_view,
    refill_glow,
    glow_vbuf,
    [],
    max_glow_floats,
    values_before [scenery, text],
    emit_glow,
    "LightLayer::new sized the store for one quad per light, and the cull only DROPS lights"
);

#[cfg_attr(not(feature = "tooling"), wasm_bindgen)]
impl Engine {
    /// Assemble an Engine around a core: the road layer and, when there are field spans, the field layer,
    /// each with its store sized. Scenery and text are set by the caller. The value block is sized
    /// HERE to a bare track's two camera slots (`install_layers(None, None)`), so every engine has
    /// one — a caller that then sets scenery or text re-sizes it through the same function. Private
    /// — `Core` is not a JS type, so this is not exported.
    pub(crate) fn from_core(
        core: Core,
        field_spans: Vec<FieldSpan>,
        fields_atlas: Option<AtlasGrid>,
    ) -> Engine {
        let road = RoadLayer::new(&core);
        let field = FieldLayer::new(&core, field_spans, fields_atlas);
        let mut engine = Engine {
            core,
            road,
            field,
            scenery: None, // set by the caller: this layer is validated against the core before it exists here
            text: None,    // set by the caller, like the scenery
            lighting: None, // set by the caller from the scene's rows (`from_config`), if the scene writes light
            values: Vec::new(), // sized below, then by `install_layers` when the layers are set
            staging: Vec::new(), // the same length as `values`, always
            camera: [0.0; 6],    // written by `fill_camera`, never read before it
        };
        engine.install_layers(None, None);
        engine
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
    /// tangent; only the eye's seat moves. A scene seats the camera through the value block:
    /// `commit_value_block` reads slots 0–1 (lib-value-entry, decision 62) and calls this. This
    /// method stays for a page with no scene; the last write of either wins, and a host that writes
    /// neither gets the centreline camera. Fail-soft on a non-finite value (either one): keep the
    /// prior offsets — a NaN here would put a NaN in the eye and garble every later frame (the
    /// `set_aspect` contract).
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
    #[cfg_attr(not(feature = "tooling"), wasm_bindgen(constructor))]
    pub fn new(config: JsValue) -> Result<Engine, JsError> {
        let cfg = EngineConfig::decode(&config)?;
        Engine::from_parts(
            &cfg.route,
            cfg.fields,
            cfg.fields_atlas,
            cfg.lane_spans,
            cfg.scenery,
            cfg.text,
            cfg.view_distance,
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
            &cfg.route,
            cfg.fields,
            cfg.fields_atlas,
            cfg.lane_spans,
            cfg.scenery,
            cfg.text,
            cfg.view_distance,
        )
    }

    /// Construction from the track bytes AND the scene's placed rows (scene-wasm-handoff, decision
    /// 76). `rows` holds what a scene module declares: its assets, its objects and its labels. The
    /// track holds the rest — the route, the atlas grid, the font. The engine consumes `rows`. The
    /// track must declare no placed rows of its own, and must hold each section a row needs (the
    /// atlas grid for an asset or an object, the font for a label): else `SCENE_TRACK`. Then the same
    /// rules apply as for `from_config_bytes` (O12, O13, T6). `bytes` is a `Uint8Array`.
    /// `view_distance` is the page's override (view-distance.md): `Some(metres)` replaces what the
    /// track carries; `None` leaves the track's own value, or the default when the track names none.
    pub fn from_config_bytes_with_rows(
        bytes: &[u8],
        rows: Rows,
        view_distance: Option<f32>,
    ) -> Result<Engine, JsError> {
        let config = config_wire::decode(bytes).map_err(|error| JsError::new(error.code()))?;
        Engine::from_config(config, rows, view_distance)
    }

    /// The first asset of `rows` whose cell block does not fit the atlas grid of the track in
    /// `bytes`: its index among the rows' assets, or −1 when every one fits. A query: it builds
    /// nothing and consumes nothing. Construction refuses such an asset too (O12), with a code that
    /// names no asset; this lets the library name the record. `bytes` is a `Uint8Array`.
    pub fn first_asset_outside_grid(bytes: &[u8], rows: &Rows) -> Result<i32, JsError> {
        let config = config_wire::decode(bytes).map_err(|error| JsError::new(error.code()))?;
        Ok(config
            .first_asset_outside_grid(rows)
            .map_or(-1, |index| index as i32))
    }

    /// The cell block of the asset `asset` on the sheet the track's atlas grid describes:
    /// `[x, y, width, height, px_width, px_height]` — the block's rectangle in texels, then the
    /// pixel size of the grid. Empty when the track has no scenery layer, or `asset` is past
    /// the asset table. The engine owns the grid, so the rectangle is the engine's answer, and
    /// the grid's pixel size rides it so the library can compare it with its sheet's own before
    /// it writes a page image into the block (`Scene.setAssetImage`, asset-image.md). A query a
    /// page makes once, so a `Vec` is the `layers()` idiom; it is not on the frame path.
    pub fn asset_cell_rect(&self, asset: u32) -> Vec<u32> {
        let Some(scenery) = &self.scenery else {
            return Vec::new();
        };
        let Some(record) = scenery.config.assets.get(asset as usize) else {
            return Vec::new();
        };
        let [x, y, width, height] = record.cell_rect(&scenery.config.atlas);
        vec![
            x,
            y,
            width,
            height,
            scenery.config.atlas.px_width,
            scenery.config.atlas.px_height,
        ]
    }

    /// The layers this track declares, as the track file's section tags, ascending: 1 ROUTE (always),
    /// 2 LANES, 3 FIELD, 4 SCENERY, 5 TEXT — and 6 LIGHTING, which is no section of the file: the
    /// scene's rows bring it. A track built from a JS object answers the same way. The binding
    /// compares this list with the layers a page lists.
    pub fn layers(&self) -> Vec<u8> {
        /// The light's place in this list: 6, past every section's tag. No `SectionTag`: the track
        /// file has no section for it.
        const LIGHTING_TAG: u8 = 6;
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
            // Last, as its tag says.
            .chain(self.lighting.as_ref().map(|_| LIGHTING_TAG))
            .collect()
    }

    /// Total HORIZONTAL arc length of the loaded track (metres) — the upper bound of any field
    /// span's `end` (contract §3.1). Pure query (CQS): the table is built once at construction and
    /// is never empty (`from_parts`/`demo` guarantee ≥ 1 sample), so the index never underflows.
    pub fn track_length(&self) -> f32 {
        self.core.track_length()
    }

    pub fn position(&self) -> f32 {
        self.core.position
    }

    /// Jump the vehicle to `meters` along the track, clamped to `[0, track_length]` — the timeline-scrub
    /// seam. The ONE way the playhead moves (lib-route-camera removed the integrator): a pure position
    /// setter (CQS command). A NaN target is ignored: the playhead keeps its position.
    pub fn seek(&mut self, meters: f32) {
        self.core.seek(meters);
    }

    /// The two perspective-scale bounds the depth map brackets: `[SCALE_NEAR, the far scale]`.
    /// The renderer feeds these to the vertex shader's `u_scaleNear` / `u_scaleFar` uniforms so
    /// the GLSL depth map reads the SAME source as the Rust `depth_ndc` mirror — no GLSL↔Rust
    /// constant can drift (unlike the DASH_* duplication). The far scale derives from this
    /// engine's own view distance (`ViewDistance::scale_far`), set at construction — so the pair
    /// is static for one engine and the renderer reads this ONCE and caches it — no per-frame
    /// marshalling. See depth-test.md.
    pub fn depth_bounds(&self) -> Vec<f32> {
        self.core.depth_bounds()
    }

    /// The live viewport aspect (canvasW / canvasH), for the scenery vertex shader's `u_aspect` — the
    /// ONLY place project-in-shader lets aspect enter the scenery projection (never baked into
    /// the camera that `fill_camera` writes, so a stray second divide can't creep in). JS already knows this value locally (it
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
    ///
    /// This writes the six floats into the engine's own scratch; it returns nothing. JavaScript reads
    /// them through two views over that scratch (`camera_ptr`, `wasm_memory`), and calls this once per
    /// frame, after the frame's position is set. The views stay valid until WebAssembly memory grows.
    pub fn fill_camera(&mut self) {
        self.core.fill_camera_basis(&mut self.camera);
    }

    /// The byte address of the camera scratch in WebAssembly memory: six `f32`, written by `fill_camera`.
    /// A query (`&self`). The address does not move for the life of the engine, so JavaScript reads it
    /// once.
    pub fn camera_ptr(&self) -> u32 {
        self.camera.as_ptr() as u32
    }

    /// Write the frame's light uniforms into the engine's own scratch: the ambient colour and the sky
    /// colour of the frame's value block, then the scene's lights that can reach the view, nearest first,
    /// in camera space. The scene calls this once per frame, after the frame's values are committed and
    /// before the first pass reads them. Like `fill_camera`, it returns nothing, and a frame allocates
    /// nothing for the light. Nothing is done for a scene with no light value.
    pub fn fill_lights(&mut self) {
        // The slice's bounds first: they borrow the layers, and the fill then borrows the light layer,
        // the core and the block, which are other fields of `self` (E0502 otherwise).
        let Some(len) = self.lighting.as_ref().map(LightLayer::value_len) else {
            return;
        };
        let start = self.values.len() - len; // the light slice is the last of the block
        self.lighting
            .as_mut()
            .expect("the layer was there a line above")
            .fill(&self.core, &self.values[start..]);
    }

    /// How many lights the scene declares, in `light()` calls. The programs of a lit scene loop over the
    /// nearest of them: this count, the page's `maxLights` and what the device holds, whichever is least.
    pub fn light_count(&self) -> u32 {
        self.lighting
            .as_ref()
            .map_or(0, |light| light.light_count() as u32)
    }

    /// The byte address of the light scratch in WebAssembly memory: what `fill_lights` writes, as
    /// the light uniforms read it. JavaScript builds views over it (`wasm_memory`), made again
    /// when the memory grows (the `camera_ptr` contract). 0 when the engine has no light layer: the
    /// scene refuses a page that lists `lighting()` over such an engine before it asks.
    pub fn lights_ptr(&self) -> u32 {
        self.lighting
            .as_ref()
            .map_or(0, |light| light.uniforms.as_ptr() as u32)
    }

    /// The memory of the WebAssembly module that this engine lives in. JavaScript builds views over its
    /// `buffer` (`camera_ptr`); the `buffer` is replaced when the memory grows, and the views of the old one
    /// then have length 0. A method, not a free function, so a scene reads it from the engine it was
    /// given and imports no module.
    pub fn wasm_memory(&self) -> js_sys::WebAssembly::Memory {
        wasm_bindgen::memory().unchecked_into()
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
    /// `seek → fill_field_and_view → bufferSubData → field_draw_ranges → bind+draw`.
    ///
    /// A VIEW of the cached list, not a copy (frame-static-memory): it aliases WebAssembly memory and is
    /// valid until the next call into WebAssembly. Read it at once, and take no engine call while a loop
    /// reads it. The Rust name has `_view` because the `cargo test` seam `EngineTestExt::field_draw_ranges`
    /// keeps the plain name and returns a `Vec`.
    #[cfg_attr(not(feature = "tooling"), wasm_bindgen(js_name = field_draw_ranges))]
    pub fn field_draw_ranges_view(&self) -> js_sys::Uint32Array {
        // SAFETY (the three range views): the lists are cleared and refilled only by a `fill_*`, which is a
        // call into WebAssembly, so a list does not move while JavaScript reads the view before its next
        // call. An absent layer gives an empty view.
        match &self.field {
            Some(field) => unsafe { js_sys::Uint32Array::view(&field.ranges) },
            None => unsafe { js_sys::Uint32Array::view(&[]) },
        }
    }

    /// v1.1 (scenery-atlas-cells) — ATLAS-CELL field draw buckets from the last `fill_field_*`: a flat
    /// `[u0, v0, u1, v1, start_vertex, count]` per bucket (the sub-rect as a per-draw `u_cellRect` uniform +
    /// the vertex range). The renderer draws these with the fract-tile program on the SHARED atlas (NEAREST/
    /// no-mips). CACHED like `field_draw_ranges` — valid only after this frame's `fill_field_*`, empty before.
    ///
    /// A VIEW, like `field_draw_ranges`: valid until the next call into WebAssembly.
    #[cfg_attr(not(feature = "tooling"), wasm_bindgen(js_name = field_atlas_draw_ranges))]
    pub fn field_atlas_draw_ranges_view(&self) -> js_sys::Float32Array {
        match &self.field {
            Some(field) => unsafe { js_sys::Float32Array::view(&field.atlas_ranges) },
            None => unsafe { js_sys::Float32Array::view(&[]) },
        }
    }

    /// Per-label text draw ranges from the LAST `fill_text_*`: a flat `[start_vertex, count, r, g, b, a]`
    /// 6-tuple per emitted label (road-anchored, depth-tested; `r,g,b,a` = the label's `u_color` —
    /// road labels carry a = 1.0, a placed label's `alpha` arrives in its record, lib-world-objects
    /// Decision 2). The renderer sets `u_color` and draws `count` verts from `start_vertex`. **CACHED, not re-emitted** (the
    /// `field_draw_ranges` idiom — re-emitting would re-allocate a text-sized buffer every frame): valid only
    /// after THIS frame's `fill_text_*`, **empty before the first fill**. Per-frame order:
    /// `seek → fill_text_and_view → bufferSubData → text_draw_ranges → draw`.
    /// sets `u_color` and draws `count` verts from `start_vertex`. **CACHED, not re-emitted** (the
    /// `field_draw_ranges` idiom — re-emitting would re-allocate a text-sized buffer every frame): valid only
    /// after THIS frame's `fill_text_*`, **empty before the first fill**. Per-frame order:
    /// `seek → fill_text_and_view → bufferSubData → text_draw_ranges → draw`.
    ///
    /// A VIEW, like `field_draw_ranges`: valid until the next call into WebAssembly.
    #[cfg_attr(not(feature = "tooling"), wasm_bindgen(js_name = text_draw_ranges))]
    pub fn text_draw_ranges_view(&self) -> js_sys::Float32Array {
        match &self.text {
            Some(text) => unsafe { js_sys::Float32Array::view(&text.ranges) },
            None => unsafe { js_sys::Float32Array::view(&[]) },
        }
    }

    /// A `Float32Array` view of the frame's STAGING block (lib-value-entry) — the JS entry's write
    /// side. JavaScript writes one frame of values into it (`value_block_len()` long, the layout of
    /// `values`), then calls `commit_value_block`. A pure query (`&self`): it changes nothing. The
    /// view aliases WebAssembly memory and dies when that memory grows, so JavaScript takes a new
    /// view each frame (the `fill_*_and_view` contract). The block was sized by `install_layers`, so
    /// the view allocates nothing in WebAssembly memory.
    pub fn value_view(&self) -> js_sys::Float32Array {
        unsafe { js_sys::Float32Array::view(&self.staging) }
    }

    /// The JS entry of the frame's value block (lib-value-entry): check the staging block that
    /// `value_view` handed out; on success copy it into the live block and seat the camera from its
    /// slots 0 and 1 (decision 62). ALL-OR-NOTHING, like `set_value_block`: a bad value changes
    /// nothing — the live block AND the camera — so the next draw never mixes two frames' values and
    /// never rides a seat no good frame named. Returns −1 on success, else the first bad value's
    /// index in the block. A number only: the binding names the fault (`SCENE_VALUE`); the engine
    /// sends no prose across the seam.
    pub fn commit_value_block(&mut self) -> i32 {
        // Take the staging block OUT so `adopt_value_block` can hold `&mut self` and the block
        // disjointly (E0502 — the refill macro's idiom). It goes back on both paths, allocation
        // untouched: a view JavaScript took earlier still aliases it.
        let staging = std::mem::take(&mut self.staging);
        let result = self.adopt_value_block(&staging);
        self.staging = staging;
        match result {
            Ok(()) => -1,
            Err(index) => index as i32,
        }
    }
}

impl Engine {
    /// The dep-free construction CORE. `new(config)` calls this after decoding the JS config; the
    /// `cargo test` suites call it DIRECTLY with plain Rust args, so the JS boundary never enters the test
    /// path (the boundary/core split — contract §3.2 / Core Principle 1). Builds the sample table from the
    /// route, in whichever of its three forms it came (`RouteInput::to_segments`), and rejects fail-loud
    /// across the seam:
    ///   • "ELEV_MISMATCH" — a present-but-length-mismatched elevation channel (a short STABLE code, no
    ///     `.wasm` prose; the JS binding translates it).
    ///   • empty / truncated / <2-point route → an empty table that would underflow `sample()` on the
    ///     first frame — rejected here by the `is_empty` guard.
    /// Plain impl: Rust-`pub` for `tests/`, never exported (`RouteInput` is not a JS type).
    ///
    /// `view_distance` is the page's or the track's view distance in metres (view-distance.md);
    /// `None` = the default. The value is checked HERE, at the one construction core: anything that
    /// is not a finite number above 0 fails with the short stable code `VIEW_DISTANCE`, and nothing
    /// is built.
    pub fn from_parts(
        route: &RouteInput,
        fields: Vec<FieldSpan>,
        fields_atlas: Option<AtlasGrid>,
        lane_spans: Vec<LaneSpan>,
        scenery: Option<SceneryConfig>,
        text: Option<TextConfig>,
        view_distance: Option<f32>,
    ) -> Result<Engine, JsError> {
        let segments = route
            .to_segments()
            .map_err(|_| JsError::new("ELEV_MISMATCH"))?;
        // Lanes are the ONE validator that runs BEFORE integration — the (b) segment-split rewrites the
        // segment list `integrate_track` consumes, so it validates against the up-front HORIZONTAL length
        // Σ seg.length (= the post-integration track_length; the split is length-preserving), not the
        // integrated one the field/scenery validators use. validate (L1–L6) → split at span/taper boundaries.
        let seg_total_length = horizontal_length(&segments);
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
        // The view distance, checked once (the type's constructor is the check's ONE home); the
        // page's or track's value when given, the default otherwise.
        let view_distance = view_distance
            .map_or(Ok(ViewDistance::DEFAULT), ViewDistance::metres)
            .map_err(JsError::new)?;
        let core = Core::new(samples, view_distance);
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

    /// Build an engine from a DECODED track and the scene's placed rows (scene-wasm-handoff,
    /// decision 76) — the core of `from_config_bytes_with_rows`, and its `cargo test` seam.
    /// `EngineConfig::fit_scene_rows` puts the rows into the track's placed part; its refusals cross
    /// as `SCENE_TRACK` (the rule itself is a pure fn, tested natively). Then `from_parts` runs, so
    /// the existing rules apply (O12, O13, T6). `view_distance` is the page's override; the ORDER
    /// RULE (view-distance.md, Decision 3) decides in one line: the page's value, else the track's
    /// own (`config.view_distance`, ROUTE version 3), else the default. Plain impl:
    /// Rust-`pub` for `tests/`, never exported
    /// (`EngineConfig` is not a JS type). The light is the rows' alone — no track file carries it — so
    /// it leaves the rows before the fit and seats after `from_parts`, which builds the track's layers.
    pub fn from_config(
        config: EngineConfig,
        mut rows: Rows,
        view_distance: Option<f32>,
    ) -> Result<Engine, JsError> {
        let mut config = config;
        let lights = std::mem::take(&mut rows.lights);
        config
            .fit_scene_rows(rows)
            .map_err(|error| JsError::new(error.code()))?;
        let mut engine = Engine::from_parts(
            &config.route,
            config.fields,
            config.fields_atlas,
            config.lane_spans,
            config.scenery,
            config.text,
            // The order rule: the page's value, else the track's, else the default (from_parts).
            view_distance.or(config.view_distance),
        )?;
        engine.install_lighting(lights);
        Ok(engine)
    }

    /// Seat the light layer over the scene's lights, then size the value block again with it: the block
    /// is sized by `install_layers` from the layers the engine holds, and the light layer arrives after
    /// `from_parts`. `None` — a scene with no light value — seats nothing.
    fn install_lighting(&mut self, lights: Option<Vec<bool>>) {
        if let Some(beams) = lights {
            self.lighting = Some(LightLayer::new(beams));
            let scenery = self.scenery.take();
            let text = self.text.take();
            self.install_layers(scenery, text);
        }
    }

    /// Set the scenery and text layers and size the frame's value block (lib-world-objects,
    /// Decision 7) — the SINGLE site for the `layers ↔ values` invariant: the block is sized ONCE
    /// from the layers the engine will hold (2 camera slots + each layer's slice), so a copy never
    /// allocates (rule 2 of `07-one-frame.md`). The staging block (lib-value-entry) gets the same length.
    /// Every construction path lands here: `from_core` for a bare track, then `from_parts` or a
    /// `demo*` constructor when it sets scenery or text — and `install_lighting` for the light, which
    /// seats its layer BEFORE it calls this.
    pub(crate) fn install_layers(&mut self, scenery: Option<SceneryLayer>, text: Option<TextLayer>) {
        let mut len = VALUES_CAMERA_SLOTS;
        if let Some(layer) = &scenery {
            len += layer.value_len();
        }
        if let Some(layer) = &text {
            len += layer.value_len();
        }
        // The light slice is the last of the block, so no offset before it moves.
        len += self.lighting.as_ref().map_or(0, LightLayer::value_len);
        self.values = vec![0.0; len];
        // The staging block starts at the default seat (lib-value-entry): a page that writes only the
        // layer slots and commits keeps the centreline camera. `values` stays all zeros — the camera
        // moves at a commit, never at a draw (its slots are read by `adopt_value_block` alone).
        let mut staging = vec![0.0; len];
        staging[1] = CAMERA_HEIGHT;
        // The light slice starts at full light in both blocks: a `draw()` before the scene's first
        // commit is not black (light-sources).
        if let Some(light) = &self.lighting {
            let at = len - light.value_len();
            light.start(&mut self.values[at..]);
            light.start(&mut staging[at..]);
        }
        self.staging = staging;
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
    /// is `commit_value_block`, lib-value-entry — both run `adopt_value_block`). ALL-OR-NOTHING: a
    /// wrong length or any bad value writes nothing, so a rejected frame leaves the previous frame's
    /// block AND the camera untouched — the next draw never mixes two frames' values. Returns
    /// `SCENE_VALUE`'s index: the first bad value's index in the block, or — for a wrong length — the
    /// EXPECTED length (there is no offending value; the fault is the size). The staging block is
    /// always the right length, so only this entry can report a length fault.
    pub fn set_value_block(&mut self, values: &[f32]) -> Result<(), usize> {
        if values.len() != self.values.len() {
            return Err(self.values.len());
        }
        self.adopt_value_block(values)
    }

    /// The body of both entries (lib-value-entry, decision 62): check, copy, seat the camera — in
    /// that order, so a rejected block moves neither the live block nor the camera. Slots 0 and 1
    /// are the camera's ride offsets (`lib-route-camera`); the check made them finite, so
    /// `set_camera_offset` applies them and its fail-soft branch cannot fire here. The caller has
    /// matched the length (`set_value_block`) or holds the staging block, sized to it.
    fn adopt_value_block(&mut self, values: &[f32]) -> Result<(), usize> {
        self.check_value_block(values)?;
        self.values.copy_from_slice(values);
        self.core.set_camera_offset(values[0], values[1]);
        Ok(())
    }

    /// Validate a would-be block against this track's layout (lib-world-objects, Decision 8):
    /// the camera offsets finite (a commit seats the camera from them — decision 62,
    /// `adopt_value_block`; the rule is decision 36's — a scene value must be finite), then each
    /// declared layer's slice. Returns the first bad value's index in the block. Pure — reads
    /// nothing but the input and the layer configs.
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
            base += layer.value_len();
        }
        if let Some(layer) = &self.lighting {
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
