use crate::track::{SegmentKind, TrackSegment};

// ── Simulation ────────────────────────────────────────────────────────────────

/// Arc-length step between consecutive TrackPoints (m) — also the per-frame road tessellation density.
pub const SEGMENT_LENGTH: f32 = 0.5;

/// Curvature κ below which a segment is treated as straight (avoids `integrate_arc`'s 1/k blow-up near
/// k = 0). Shared by `integrate_arc` and the importer (`xz_to_segments`) so the two can't diverge.
pub const STRAIGHT_CURVATURE_EPSILON: f32 = 1e-6;

/// |slope_rate| below which a segment keeps the constant-slope SURFACE form (√(1+g₀²)·u) and may merge
/// if Straight — the vertical twin of STRAIGHT_CURVATURE_EPSILON. Gates the surface form + merge ONLY,
/// never the height `y` (always the quadratic, so a sub-threshold ramp still rises). See `VerticalProfile`.
pub const RAMP_EPSILON: f32 = 1e-6;

/// Held-constant lane width (m). Road width = laneCount × LANE_WIDTH; the per-sample road half-width is
/// laneCount × LANE_WIDTH / 2 (`TrackPoint::half_width`). Replaces the former global TRACK_HALF_WIDTH
/// (= 4.0): the default laneCount = 2 ⇒ half-width 4.0, reproducing today's 8 m road byte-for-byte.
/// Authored as lane spans (`EngineConfig::lane_spans`), resolved per-sample. adjustable-lanes.md / engine-lanes.v1.
pub const LANE_WIDTH: f32 = 3.25;

/// Length (m) of a lane-add/drop taper — the road half-width smoothsteps (C¹) over this distance where
/// `laneCount` changes between adjacent spans. Two width-change boundaries closer than this collide (L4).
/// 30 m is a typical real lane-drop taper. adjustable-lanes.md §B / engine-lanes.v1 §1.
pub const LANE_TAPER_M: f32 = 30.0;

/// How far ahead the road is drawn (m) — the view-distance knob. Bounds the per-frame quad budget:
/// every quad spans one VIEW_DISTANCE-wide window of the sample table. The capacity is NOT the uniform
/// ⌈VIEW_DISTANCE / SEGMENT_LENGTH⌉ estimate (that underflows `from_polyline`'s one-segment-per-GPS-edge
/// path) — it is the densest such window (`max_window_floats`, lib.rs).
pub const VIEW_DISTANCE: f32 = 160.0;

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

/// One full dash cycle = one dash + one gap. The dash anchor (lib.rs) steps in whole multiples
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

/// Maximum forward depth cz (m) an OBJECT (scenery card / text glyph) may have and still be drawn —
/// the camera-relative twin of CULL_MIN_CZ, closing the far side `Camera::project` leaves open (it
/// culls only `cz < CULL_MIN_CZ`; nothing bounds a large cz there — see camera.rs:104). The ROAD needs
/// no such check: its own vertices are never built past VIEW_DISTANCE (M4, `visible_window` in
/// engine.rs), so cz is already bounded by construction. Scenery/text are instead pre-filtered on their
/// AUTHORED `s` — an arc-length proxy for camera distance that can diverge from the true cz on a bend,
/// or when `s`/`lateral` animation renders an object outside the window that admitted its anchor
/// (object-far-cull.md). This is the SAME bound the depth map's far edge (`SCALE_FAR`) and the field's
/// outward clip cap (`FIELD_MAX_LATERAL`, `clip_lambda`'s `lambda_far` in geometry.rs) sit at — named
/// once here so a 4th re-spelling doesn't creep in; those three now reference it instead of re-deriving
/// `NEAR_PLANE + VIEW_DISTANCE` inline.
pub const CULL_MAX_CZ: f32 = NEAR_PLANE + VIEW_DISTANCE;

/// Grace distance (m, road arc-length) an object/label's RENDERED `s` may sit behind the player before
/// the near/"past" cull drops it (object-far-cull.md amendment). `cz` cannot express "past" — on a bend a
/// behind-in-`s` object can still have `cz > 0` (in front of the camera, visible), so this is a road-
/// position bound, not a camera-distance one (CULL_MAX_CZ's twin in code shape only, not in metric).
/// Compared against `self.position` directly (not `w_lo = position + NEAR_PLANE`): anchoring to `w_lo`
/// would silently shrink the authored buffer by NEAR_PLANE. A plain engine-wide tuning knob, not scene
/// content — freely retunable, no other constant derives from it.
pub const CULL_PAST_MARGIN_M: f32 = 10.0;

// tan(75°) for FOV = 75°, precomputed (f32::sqrt is not const fn). Identity: tan(45°+30°) = 2 + √3.
// To change FOV: set this to 1/tan(new_fov° · π/180).
const TAN_75_DEG: f32 = 3.732_051; // 2 + √3

/// Focal length = 1 / tan(75°).  Large = narrow FOV; small = wide FOV.
pub const CAMERA_DEPTH: f32 = 1.0 / TAN_75_DEG;

/// Absolute lateral cap for a roadside-field's outward extension (m) = the extent that fills the FAR
/// screen row, `CULL_MAX_CZ / CAMERA_DEPTH` (≈ 598 m). The λ-clip uses it when cz does NOT grow with λ
/// (a straight, or the inside of a bend): over-extend to this and let the GPU clip `|ndc_x| > 1`
/// (engine-scenery-field.v1 §3.2 — the exact screen-edge solve is dead weight for opaque ground).
pub const FIELD_MAX_LATERAL: f32 = CULL_MAX_CZ / CAMERA_DEPTH;

// ── Depth map ───────────────────────────────────────────────────────────────────
//
// gl_Position.z (what the GPU depth-tests on) is written in the vertex shader from
// a_scale = CAMERA_DEPTH / cz, keeping w = 1. a_scale ∝ 1/cz is EXACTLY linear in screen space, so a
// LINEAR map of a_scale gives the exact per-pixel perspective depth — no mid-triangle error. `depth_ndc`
// is that map; the GLSL `depthNdc` of each `.vert.glsl` mirrors it line-for-line, fed the two bounds below as
// uniforms (Engine::depth_bounds) so no constant drifts between Rust and GLSL.
//
// The bounds bracket the visible cz window so the road fills NDC depth [-1, 1]:
//   nearest cz = NEAR_PLANE     → a_scale = SCALE_NEAR (largest)  → z = -1
//   farthest cz = CULL_MAX_CZ   → a_scale = SCALE_FAR  (smallest) → z = +1
pub const SCALE_NEAR: f32 = CAMERA_DEPTH / NEAR_PLANE;
pub const SCALE_FAR: f32 = CAMERA_DEPTH / CULL_MAX_CZ;

/// Map a vertex's perspective scale (CAMERA_DEPTH / cz) to NDC depth z ∈ [-1, 1]. Linear in `scale`, so
/// under w = 1 it interpolates to the exact perspective depth. Smaller scale (farther) → larger z, so
/// with clear-to-1.0 + depthFunc LEQUAL the nearest fragment wins. `.clamp(-1, 1)` is a branchless
/// backstop: a far vertex whose cz rounds a hair past the window maps to exactly +1 instead of being
/// GPU far-clipped (a one-pixel horizon sliver). Mirrored EXACTLY by GLSL `depthNdc` (each `.vert.glsl`).
pub fn depth_ndc(scale: f32) -> f32 {
    (-1.0 + 2.0 * (SCALE_NEAR - scale) / (SCALE_NEAR - SCALE_FAR)).clamp(-1.0, 1.0)
}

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
/// the scenery layout verbatim: `scale` at index 2 is the depth source AND the fragment's ÷ divisor. The
/// per-label `u_color` tint + the coverage-blend live in the text FRAGMENT shader, not the stride. Named
/// distinctly (equal today) so a future change to one stride can't silently shift the others.
pub const TEXT_FLOATS_PER_VERTEX: usize = 5;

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
