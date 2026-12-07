
// ── Simulation ────────────────────────────────────────────────────────────────

/// Arc-length step between consecutive TrackPoints (m) — also the per-frame road tessellation density.
pub const SEGMENT_LENGTH: f32 = 0.5;

/// The frame's value block's leading camera-offset slots (lib-world-objects, Decision 7): 2 `f32`
/// (`x`, `y` — the route-relative offsets of `lib-route-camera`, decisions 25–27) ahead of each
/// layer's slice. A commit seats the camera from them (lib-value-entry, decision 62). ONE home for
/// the number: the engine's slicing (`install_layers`, the refill macro, `check_value_block`) reads it.
pub const VALUES_CAMERA_SLOTS: usize = 2;

/// Curvature κ below which a segment is treated as straight (avoids `integrate_arc`'s 1/k blow-up near
/// k = 0). Shared by `integrate_arc` and the importer (`xz_to_segments`) so the two can't diverge.
pub const STRAIGHT_CURVATURE_EPSILON: f32 = 1e-6;

/// |slope_rate| below which a segment keeps the constant-slope SURFACE form (√(1+g₀²)·u) and may merge
/// if Straight — the vertical twin of STRAIGHT_CURVATURE_EPSILON. Gates the surface form + merge ONLY,
/// never the height `y` (always the quadratic, so a sub-threshold ramp still rises). See `VerticalProfile`.
pub const RAMP_EPSILON: f32 = 1e-6;

/// Held-constant lane width (m). Road width = laneCount × LANE_WIDTH; the per-sample road half-width is
/// laneCount × LANE_WIDTH / 2 (`TrackPoint::half_width`). Replaces the former global TRACK_HALF_WIDTH
/// (= 4.0): the default laneCount = 2 ⇒ half-width 3.25, the 6.5 m road the sample table carries.
/// Authored as lane spans (`EngineConfig::lane_spans`), resolved per-sample. adjustable-lanes.md / engine-lanes.v1.
pub const LANE_WIDTH: f32 = 3.25;

/// Length (m) of a lane-add/drop taper — the road half-width smoothsteps (C¹) over this distance where
/// `laneCount` changes between adjacent spans. Two width-change boundaries closer than this collide (L4).
/// 30 m is a typical real lane-drop taper. adjustable-lanes.md §B / engine-lanes.v1 §1.
pub const LANE_TAPER_M: f32 = 30.0;

/// How far ahead the engine draws (m) — the view-distance setting. ONE value per engine, given at
/// construction (`Core::new`) and never changed after (Fork 5 of view-distance.md): the stores are
/// sized once and the depth-map far edge rides the shader's uniforms, so a per-frame change would be
/// a different design. Three sources give it, in order: the page's `viewDistance` in `loadTrack`, the
/// track's `viewDistance` in `road.json`, and `DEFAULT`. Every bound derives from it here —
/// `cull_max_cz` (the objects' far cull), `field_max_lateral` (the ground's outward cap), `scale_far`
/// (the depth map's far edge) — and the road/field window plus the two store sizes read `metres` raw.
/// This type replaces the four constants `VIEW_DISTANCE`, `CULL_MAX_CZ`, `FIELD_MAX_LATERAL` and
/// `SCALE_FAR`; the one-name rule of object-far-cull.md keeps exactly ONE derivation of the far
/// bound: `cull_max_cz`. A store's capacity is NOT the uniform ⌈metres / SEGMENT_LENGTH⌉ estimate
/// (that underflows the polyline path of `Engine::from_parts`, one segment per GPS edge) — it is the
/// densest such window (`max_window_floats`, layers/road.rs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewDistance {
    /// The value, in metres. Rust-public (a `Core` reads it raw for the window math); not a JS type.
    pub metres: f32,
}

impl ViewDistance {
    /// The engine's default: 200 m (Tiger's answer to view-distance.md's Fork 4, 2026-12-05). It
    /// leaves 29.6 m above the gacha capsule_2's measured peak (cz 170.4 m — today's 160 m bound
    /// dropped it mid-flight). The cost, accepted at T3: every page that sets nothing now draws to
    /// 200 m, so every frame of the three goldens was re-blessed in Phase 2.
    pub const DEFAULT: ViewDistance = ViewDistance { metres: 200.0 };

    /// The checked constructor — the value's ONE home for its rule: a finite number above 0, else
    /// the short stable code `VIEW_DISTANCE` (fail loud across the seam, PRINCIPLES §7; the JS
    /// binding owns the sentence). 0 or below is refused because the depth map divides by
    /// `SCALE_NEAR − scale_far`, whose view-distance term IS the value: at 0 the map inverts.
    pub fn metres(value: f32) -> Result<ViewDistance, &'static str> {
        if value.is_finite() && value > 0.0 {
            Ok(ViewDistance { metres: value })
        } else {
            Err("VIEW_DISTANCE")
        }
    }

    /// Maximum forward depth cz (m) an OBJECT (scenery card / text glyph) may have and still be
    /// drawn — `NEAR_PLANE + self.metres`. The camera-relative twin of `CULL_MIN_CZ`, closing the
    /// far side `Camera::project` leaves open (it culls only `cz < CULL_MIN_CZ`; nothing bounds a
    /// large cz there — camera.rs). The ROAD needs no such check: its own vertices are never built
    /// past the window (M4, `visible_window` in core.rs), so cz is already bounded by construction.
    /// Scenery/text are instead pre-filtered on their `s` — an arc-length proxy for camera distance
    /// that can diverge from the true cz on a bend (object-far-cull.md). This is the SAME bound the
    /// depth map's far edge (`scale_far`) and the field's outward clip cap (`field_max_lateral`,
    /// `clip_lambda`'s far term in layers/field/mesh.rs) sit at — this method is that ONE name, so
    /// a 4th re-spelling doesn't creep in.
    pub fn cull_max_cz(&self) -> f32 {
        NEAR_PLANE + self.metres
    }

    /// Absolute lateral cap for a roadside-field's outward extension (m) — the extent that fills the
    /// FAR screen row, `cull_max_cz() / CAMERA_DEPTH` (≈ 747 m at the default). The λ-clip uses it
    /// when cz does NOT grow with λ (a straight, or the inside of a bend): over-extend to this and
    /// let the GPU clip `|ndc_x| > 1` (engine-scenery-field.v1 §3.2 — the exact screen-edge solve is
    /// dead weight for opaque ground).
    pub fn field_max_lateral(&self) -> f32 {
        self.cull_max_cz() / CAMERA_DEPTH
    }

    /// The depth map's far scale — `CAMERA_DEPTH / cull_max_cz()`, the smallest perspective scale
    /// still drawn (it maps to z = +1). Replaces the `SCALE_FAR` constant.
    pub fn scale_far(&self) -> f32 {
        CAMERA_DEPTH / self.cull_max_cz()
    }
}

/// Roadside-field ground-texture tile size (m) — the texture repeats every FIELD_TILE_M along BOTH the
/// longitudinal (surface_length) and lateral road-frame axes (square tiles; sets texel density,
/// engine-scenery-field.v1 §4). `tile_anchor` steps in whole multiples of this so subtracting it never
/// slides the grass (mirrors DASH_FULL_PERIOD).
pub const FIELD_TILE_M: f32 = 8.0;

/// Centre-line dash: metres painted, then metres skipped (set either freely).
/// The default dash of a track sample (track.rs) and of an absent `dashOn`/`dashGap` (decode.rs). Each
/// quad carries its own dash to the shader (road.vert.glsl `a_divider`).
pub const DASH_ON_LENGTH: f32 = 3.0;
pub const DASH_GAP_LENGTH: f32 = 9.0;

/// One full dash cycle = one dash + one gap. The dash anchor (layers/road.rs) steps in whole multiples
/// of this so subtracting it never slides the pattern's phase.
pub const DASH_FULL_PERIOD: f32 = DASH_ON_LENGTH + DASH_GAP_LENGTH; // 12.0

/// Double-line stripe offset (m): each of a `Double` divider's two parallel stripes sits ±DOUBLE_GAP from
/// the lane boundary (the boundary itself unpainted). MUST equal `DOUBLE_GAP` in road.frag.glsl — duplicated
/// across Rust + GLSL, kept in sync by hand (the DASH-const twin). Used only by the P2 fragment-math test
/// mirror; the engine emit doesn't read it (the double stripe is a pure fragment computation). lane-divider-type.md §D.
pub const DOUBLE_GAP: f32 = 0.2;

// ── Camera ────────────────────────────────────────────────────────────────────

/// Camera height above the road surface (meters).
pub const CAMERA_HEIGHT: f32 = 2.0;

/// Default clearance (m) a gantry / overhead sign is lifted above the road — the height you drive UNDER
/// it. A per-object `elevationM` overrides it; the client default for an overhead placement
/// (engine-scenery-objects.v1 §1b: overhead = lateral 0 + this lift + a wide sprite).
pub const OVERHEAD_CLEARANCE_M: f32 = 5.5;

/// Minimum forward depth cz (m) a vertex may have and still be drawn — at or below it the perspective
/// scale CAMERA_DEPTH/cz blows up (point at/behind the camera) and `Camera::project` returns None.
/// NEAR_PLANE must exceed this (see below).
pub const CULL_MIN_CZ: f32 = 1e-4;

/// Distance ahead of the camera where road drawing begins (m) — the near clip plane. The camera sits
/// ON the road at the player, so the surface at the player is at depth 0 (projects to infinity); drawing
/// starts one near-plane ahead. MUST exceed CULL_MIN_CZ — else the near edge culls, and since a straight
/// is one merged quad the whole road vanishes that frame (the "flash"). Kept below ~0.54 m so the near
/// edge stays at/below the screen bottom (no gap).
pub const NEAR_PLANE: f32 = 0.25;

// tan(75°) for FOV = 75°, precomputed (f32::sqrt is not const fn). Identity: tan(45°+30°) = 2 + √3.
// To change FOV: set this to 1/tan(new_fov° · π/180).
const TAN_75_DEG: f32 = 3.732_051; // 2 + √3

/// Focal length = 1 / tan(75°).  Large = narrow FOV; small = wide FOV.
pub const CAMERA_DEPTH: f32 = 1.0 / TAN_75_DEG;

// ── Depth map ───────────────────────────────────────────────────────────────────
//
// gl_Position.z (what the GPU depth-tests on) is written in the vertex shader from
// a_scale = CAMERA_DEPTH / cz, keeping w = 1. a_scale ∝ 1/cz is EXACTLY linear in screen space, so a
// LINEAR map of a_scale gives the exact per-pixel perspective depth — no mid-triangle error. `depth_ndc`
// is that map; the GLSL `depthNdc` of each `.vert.glsl` mirrors it line-for-line, fed the two bounds below as
// uniforms (Engine::depth_bounds) so no constant drifts between Rust and GLSL.
//
// The bounds bracket the visible cz window so the road fills NDC depth [-1, 1]:
//   nearest cz = NEAR_PLANE            → a_scale = SCALE_NEAR (largest) → z = -1
//   farthest cz = the far bound — NEAR_PLANE + the engine's view distance
//                     (`ViewDistance::scale_far`) → a_scale smallest → z = +1
pub const SCALE_NEAR: f32 = CAMERA_DEPTH / NEAR_PLANE;

/// Map a vertex's perspective scale (CAMERA_DEPTH / cz) to NDC depth z ∈ [-1, 1], given the window's
/// far scale. Linear in `scale`, so under w = 1 it interpolates to the exact perspective depth.
/// Smaller scale (farther) → larger z, so with clear-to-1.0 + depthFunc LEQUAL the nearest fragment
/// wins. `.clamp(-1, 1)` is a branchless backstop: a far vertex whose cz rounds a hair past the window
/// maps to exactly +1 instead of being GPU far-clipped (a one-pixel horizon sliver). Mirrored EXACTLY
/// by GLSL `depthNdc` (each `.vert.glsl`). The far scale is an argument, as the GLSL takes
/// `u_scaleFar` as a uniform: the engine's own view distance decides it (`ViewDistance::scale_far`).
pub fn depth_ndc(scale: f32, scale_far: f32) -> f32 {
    (-1.0 + 2.0 * (SCALE_NEAR - scale) / (SCALE_NEAR - scale_far)).clamp(-1.0, 1.0)
}

// ── Light ───────────────────────────────────────────────────────────────────────
//
// light-sources.md. The light maths runs in the fragment shader (`light.glsl`), which a device with no
// `highp` there runs in `mediump`.

/// The cap on the two light uniforms that come from a division: `1 / radius`, and a beam's `k` (the slope
/// of its edge). `mediump` guarantees a range that ends at 2^14 (GLSL ES 1.00 §4.5.2), and a value past it
/// would read as infinity. So a radius under 0.12 mm reaches 0.12 mm, and a beam whose `cone` is under
/// 0.0156 rad (0.9°) gets dimmer as it narrows, to nothing at 0.
pub const LIGHT_UNIFORM_MAX: f32 = 8192.0;


// ── Vertex layout ─────────────────────────────────────────────────────────────
//
// Each road vertex is 12 floats packed tightly (stride = 48 bytes). Indices 0–5 are PER-CORNER (they vary
// across a quad — projection + the tapering half-width); indices 6–11 are the v1.1 divider STYLE, emitted
// PER-QUAD (identical on all 4 corners, taken from the quad's NEAR sample) so a discrete code never
// interpolates across a quad — the split plants a vertex at every span boundary, so a quad never straddles a
// style change (lane-divider-type.md §A/§C). GL binds 6–8 as one vec3 `a_divider` + 9–11 as `a_color` ⇒ 8
// attributes, the WebGL-1 MAX_VERTEX_ATTRIBS baseline floor (Foundations §8):
//
//   index 0  cornerX — world-space X of this quad corner
//   index 1  cornerY — world-space Y (elevation) of this quad corner — 0 on a flat road
//   index 2  cornerZ — world-space Z of this quad corner
//   index 3  lateral — signed metres from the centreline (= sign · half_width at a corner), RAW — the
//                      vertex shader multiplies by its own computed `scale` (the old lateralScaled =
//                      lateral·scale), then the fragment recovers L perspective-correctly as
//                      lateralScaled / scale (the dash ÷scale form: ∝ L/cz over ∝ 1/cz), then paints a
//                      divider at every INTERIOR lane boundary — the divide keeps the isoline kink-free
//                      (the un-divided `sign·scale` form bent it — adjustable-lanes.md §C).
//   index 4  half   — road half-width at this vertex (m). Per-vertex (varies along a taper); the fragment
//                     needs it to tell road EDGES (k=0, k=laneCount — unpainted) from interior dividers.
//   index 5  s      — road-SURFACE arc-length (m) at this corner, RAW — the vertex shader subtracts
//                     `u_dashAnchor` and multiplies by its own computed `scale` to form `sScaled`, which
//                     the fragment recovers as sScaled / scale for the dash phase.
//   index 6  pattern — DividerPattern code (0=Dashed, 1=Solid, 2=Double). Per-quad (constant across it).
//   index 7  dashOn  — dash painted length (m) for a Dashed pattern (the per-span dashOn; default 3).
//   index 8  dashGap — dash gap length (m); period = dashOn + dashGap. Ignored by Solid/Double (default 9).
//   index 9  r  ┐
//   index 10 g  ├ divider COLOUR, RGB 0..1 (the per-span dividerColor; default white). Per-quad.
//   index 11 b  ┘
//
// project-in-shader: projection now runs in the vertex shader (road.vert.glsl) — Rust emits absolute
// world-space corners + the raw per-corner lateral/half/arc-length; the shader re-derives
// sScaled/lateralScaled/scale itself from its own camera uniforms (the identical math this used to do
// in Rust, only relocated CPU → GPU). The WHOLE-QUAD near-clip decision stays in Rust (`RoadLayer::emit`),
// mirroring `SceneryLayer::emit` — a GLSL vertex invocation can't see its quad's siblings.

pub const FLOATS_PER_VERTEX: usize = 12;

/// Field vertex stride: [cornerX, cornerY, cornerZ, u, v] (engine-scenery-field.v1 §4) — project-in-shader:
/// world-space corner + raw UV, the vertex shader projects the corner (`Camera::project`'s exact math,
/// relocated CPU → GPU) and multiplies u/v by its own computed `scale`. Same float count as before
/// (ndc_x/ndc_y/scale swap for cornerX/Y/Z 1-for-1).
pub const FIELD_FLOATS_PER_VERTEX: usize = 5;

/// Scenery (textured-billboard) vertex stride: [cornerX, cornerY, cornerZ, u, v]
/// (engine-scenery-objects.v1 §4) — project-in-shader: world-space corner + raw UV, the vertex shader
/// projects the corner (`Camera::project`'s exact math, relocated CPU → GPU) and multiplies u/v by its
/// own computed `scale`. Same float COUNT as before (ndc_x/ndc_y/scale swap for cornerX/Y/Z 1-for-1).
/// Named distinctly from FIELD_FLOATS_PER_VERTEX (equal today) so a future change to one can't silently
/// shift the other.
pub const SCENERY_FLOATS_PER_VERTEX: usize = 5;

/// Text (glyph-billboard) vertex stride: [ndc_x, ndc_y, scale, uScaled, vScaled] (engine-text.v1 §4) —
/// projected in Rust, as the glow is (the scenery stride moved to world-space corners under
/// project-in-shader; text's layout is unchanged). `scale` at index 2 is the depth source AND the
/// fragment's ÷ divisor. The per-label `u_color` tint + the coverage-blend live in the text FRAGMENT
/// shader, not the stride. Named
/// distinctly (equal today) so a future change to one stride can't silently shift the others.
pub const TEXT_FLOATS_PER_VERTEX: usize = 5;

/// Glow vertex stride: [ndc_x, ndc_y, scale, corner_x, corner_y, r, g, b] (light-sources.md). Projected in
/// Rust, as the text is. The corner is ±1 on each axis: the fragment shader draws the round shape from it.
pub const GLOW_FLOATS_PER_VERTEX: usize = 8;

/// One quad = 4 UNIQUE corners, drawn via `ELEMENT_ARRAY_BUFFER` + the static index pattern
/// `[0,1,2,0,2,3]` (quad-index-buffer RFC). Used by all 4 passes (road/field/scenery/text) — the
/// former 6-vertices-per-quad `push_quad!`/`VERTS_PER_SEGMENT` non-indexed form (2 duplicated
/// corners per quad, no index buffer) is fully retired as of Phase 7 (text, the last migrated pass).
pub const VERTS_PER_QUAD_INDEXED: usize = 4;

// ── Sky ─────────────────────────────────────────────────────────────────────────

/// TUNING: how far the cloud sweeps sideways at full turn, in `u_skyOffset` / v_uv units (~[-1,1]
/// screen-space). A BIGGER value gives a more dramatic sweep on a bend; a SMALLER value keeps the
/// clouds nearly still. Kept LOW on purpose (2026-08-03 tuning pass): the cloud layout in
/// `sky.frag.glsl` clears a centre-screen reading corridor (where road titles/signage render) by
/// keeping every cloud at `|x| ≥ 0.65`, so `SKY_PARALLAX_STRENGTH` must stay small enough that the
/// worst-case sweep can't push a cloud back INTO that corridor — see the corridor comment at the top
/// of `sky.frag.glsl` before raising this past ~0.3.
///
/// `sky_parallax()` uses `-sin(heading)` — the FIRST-ORDER (small-angle) term of the true
/// infinite-distance-point projection `-tan(heading)`, bounded in [-1, 1] with no pole at ±90° (unlike
/// `tan`). Safe on the shipped route (heading swings ≤ 22° there — `lib_test.rs`'s `sky_parallax` mod
/// pins this with a tripwire): `sin`/`tan` agree to within 3% under 30°.
pub const SKY_PARALLAX_STRENGTH: f32 = 0.25;
