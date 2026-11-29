//! wasm-engine — a 3D road renderer with a retro presentation. Rust emits the geometry as flat vertex
//! buffers; raw WebGL draws it (no graphics library). Road, field and scenery carry world-space corners
//! and project in the vertex shader; text is still projected in Rust (a pass-through vertex shader).
//! Thin manifest: module declarations + the flat `pub use` re-exports `tests/` and the JS surface reach
//! by crate path. Every definition lives in a module below — the façade in engine.rs over `Core` and one
//! file per layer, the pure geometry leaves beside their owners (route/sample, base/atlas,
//! layers/{road,field/mesh,text/layout}), each owner's schema + rules beside it
//! (route/schema, layers/{field,scenery,text}/schema, anim/schema, base/{atlas,color}), the
//! shared animation types in anim/, and the test-only API in test_ext.rs.

// ── Notation ──────────────────────────────────────────────────────────────────
//
// A glossary for the single-letter symbols and abbreviations the comments below use. (Each is also
// defined where it is introduced — track.rs for the track frame, camera.rs for projection.)
//
// Track frame (geometry):
//   s         arc-length along the centreline (m, HORIZONTAL) — the track ruler
//   u         offset within ONE segment (m), 0 at its start
//   θ theta   heading (rad), measured +Z→+X (clockwise from above)
//   κ kappa   curvature dθ/ds (1/m): + right turn, − left, 0 straight
//   g₀, r     slope dy/ds and slope_rate d(slope)/ds — the VERTICAL twins of heading and κ
//   ḡ_j       smoothed per-vertex slope tangent (length-weighted secant of its two neighbours)
//   C(s)      centreline world position · T = tangent (sin θ, cos θ) · N = right normal (cos θ, −sin θ)
//
// Camera / projection (text projects in Rust, a pass-through vertex stage; road, field and scenery run
// the same math in GLSL — project-in-shader):
//   cx,cy,cz  a point in camera space: right (ray·right), up (ray.y), forward DEPTH (ray·forward)
//   scale     perspective scale = CAMERA_DEPTH / cz (large = near)
//   w         homogeneous clip coord, kept = 1 here, so emitted verts are already NDC
//   NDC       Normalized Device Coords — screen space, x,y,z ∈ [−1, 1]
//   λ lambda  a field corner's outward extension PAST the road edge (m)
//   D̂,f̂cam,R̂  unit ("hat") vectors: a direction · the camera forward · the track-right
//   dot_f     dot(D̂, f̂cam) — the rate cz changes per metre of λ
//
// Buffers / textures:
//   UV        texture coords (u across, v down; v = 0 is the atlas TOP)
//   *Scaled   a value PRE-multiplied by `scale` (sScaled/uScaled/vScaled); the fragment ÷scale to
//             recover it perspective-correctly under w = 1
//
// Encodings & GL:
//   ENU       East-North-Up local tangent plane (GPS lat/lng → metres)
//   varint    variable-length integer (Google-polyline codec) · zigzag = its signed→unsigned mapping
//   mediump   GLSL medium float precision · NEAREST/REPEAT/CLAMP_TO_EDGE = GL filter / wrap modes
//
// Process shorthands:
//   DRY Don't-Repeat-Yourself · CQS Command-Query Separation · DCE Dead-Code Elimination
//   E0502     Rust borrow-check error (conflicting borrows)
//   E1–E6 / O1–O11  field / scenery validation rules (E3 is a retired row; see FieldError / SceneryError)
//   §N        section N of the cited RFC / contract (.claude/contracts/engine-scenery-*.v1)

mod anim;
mod base;
pub mod camera;
pub mod config_wire;
pub mod contract;
mod core;
// The JS-object config decoder (js-sys `Reflect` walk) — the AUTHORING-only extraction path. Gated to the
// `studio` feature: its only external callers are the two gated `#[wasm_bindgen]` roots (`Engine::new`,
// `encode_config_bytes`), and everything it defines (`EngineConfig::decode` + `AtlasGrid`/`FontConfig::decode`
// + `req_*` helpers) is module-internal, so it lifts out cleanly for the lean `dist-core` flavor
// (engine-build-flavors RFC). `expr::parse` (sole caller `decode.rs`) DCEs with it.
#[cfg(feature = "studio")]
mod decode;
mod engine;
mod layers;
mod macros;
mod route;
pub mod test_ext;

// Flat re-exports: `tests/` import these by crate path (the monolith's root items kept reachable after
// the split), and `Side` is the #[wasm_bindgen] JS enum.
pub use base::wire::WireError;
pub use config_wire::{WIRE_VERSION, decode as decode_config, encode as encode_config};
pub use base::{consts, expr, vec}; // OQ6 (a): the five moved modules keep their tests/ paths
pub use route::{polyline, track};
pub use consts::{
    FIELD_FLOATS_PER_VERTEX, FLOATS_PER_VERTEX, SCENERY_FLOATS_PER_VERTEX, TEXT_FLOATS_PER_VERTEX,
    VERTS_PER_QUAD_INDEXED,
};
pub use anim::schema::{
    Driver, Oscillation, Preset, PropertyAnimation, SceneryAnimation, SceneryOscillation,
    SceneryShape, ShapeBinding, ShapeParam, ShapeVar, TextAnimation, TextShape, Waveform,
    KEYFRAMES_MAX, Keyframe, SHAPE_DOMAIN_SAMPLES, SHAPE_POSITION_SAMPLES,
};
pub use base::atlas::AtlasGrid;
pub use contract::EngineConfig;
pub use layers::field::schema::{
    FieldError, FieldSpan, Side, resolve_and_validate_fields, validate_field_atlas_cells,
};
pub use layers::scenery::schema::{
    PlacedObject, SceneryAsset, SceneryConfig, SceneryError, SceneryObject, Sprite,
    validate_scenery,
};
pub use layers::text::schema::{
    FontConfig, GlyphRecord, PlacedLabel, RoadLabel, TextConfig, TextError, validate_text,
};
pub use route::schema::{DividerPattern, LaneError, LaneSpan};
// `encode_config_bytes` is the studio-only JS→X2 export (config_wire.rs) — re-exported only when its own
// `#[wasm_bindgen]` root compiles, so the lean flavor's `pub use` surface matches its actual JS surface.
#[cfg(feature = "studio")]
pub use config_wire::encode_config_bytes;
pub use engine::Engine;
pub use base::atlas::grid_cell_uv;
pub use layers::field::mesh::{clip_lambda, field_tile_anchor, span_strip_range};
pub use layers::road::dash_anchor;
pub use layers::text::layout::{GlyphQuad, layout};
pub use route::sample::{cursor_advance, sample_between};
pub use anim::spring::{chain_boundaries, eval_chain, eval_oscillation, s_reach};
pub use test_ext::EngineTestExt;
