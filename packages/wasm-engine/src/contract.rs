//! Construction CONTRACT — the schema `new Engine(config)` builds from (`EngineConfig` + its
//! `FieldSpan`/`Side` and `SceneryConfig`/`Sprite`/`SceneryObject`/`AtlasGrid` members) plus the pure
//! validators (`FieldError`/`resolve_and_validate_fields`, `SceneryError`/`validate_scenery`). These are
//! plain data + pure Rust: the JS config is decoded into them by `decode.rs` (the hand-rolled js-sys
//! codec leaf — no serde), and the core (`from_parts`, engine.rs) takes them as plain Rust args, so
//! `cargo test` builds engines with no JS boundary in the path. `Side` is the one `#[wasm_bindgen]` JS
//! export; the rest are plain Rust, reached by `tests/` (`pub`) or the constructor/decoder.
//! engine-scenery-field.v1 §3.2/§5 + engine-scenery-objects.v1 §4/§5.

use crate::base::expr::{self, ExprProgram, VarSpelling};
use wasm_bindgen::prelude::*;

/// Which side(s) of the road a field span covers, in driving direction. `#[wasm_bindgen]` exports
/// it to TS as a NUMERIC enum (`Side.Left = 0`, `Right = 1`, `Both = 2`), so the JS config writes
/// `side: wasm.Side.Both`. The decoder reads that number and maps it through `TryFrom<u8>` below, which
/// rejects an out-of-range value at the boundary (contract §5: `side` has no domain-error row; its
/// validity IS the type).
#[wasm_bindgen]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Left,
    Right,
    Both,
}

impl TryFrom<u8> for Side {
    type Error = &'static str; // &'static (no format!): the decoder maps any Err to a field-key JsError
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Side::Left),
            1 => Ok(Side::Right),
            2 => Ok(Side::Both),
            _ => Err("invalid Side (expected 0=Left, 1=Right, 2=Both)"),
        }
    }
}

impl Side {
    /// The road-right sign(s) this side emits a field on: Left → [−1], Right → [+1], Both → both.
    /// `sign = ±1` selects the lateral direction exactly as `TrackPoint::edge` / `lateral_point`.
    pub(crate) fn signs(self) -> &'static [f32] {
        match self {
            Side::Left => &[-1.0],
            Side::Right => &[1.0],
            Side::Both => &[-1.0, 1.0],
        }
    }
}

/// The SHAPE of a lane divider (engine-lanes.v1.1 §4, lane-divider-type.md). `#[wasm_bindgen]` exports it to
/// TS as a NUMERIC enum (`DividerPattern.Dashed = 0`, `Solid = 1`, `Double = 2`), so the JS config writes
/// `dividerPattern: wasm.DividerPattern.Double`. The decoder reads that number through `TryFrom<u8>` (rejects
/// out-of-range at the boundary — its validity IS the type, the `Side` precedent, no domain-error row). COLOUR
/// and dash lengths are SEPARATE `LaneSpan` axes, not folded into this enum (option B of OQ#3).
#[wasm_bindgen]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DividerPattern {
    Dashed, // 0 — the default: a dashed stripe (today's centre line); dash_on/dash_gap set the cadence
    Solid,  // 1 — a continuous stripe
    Double, // 2 — two parallel stripes straddling the boundary (the no-passing centreline)
}

impl TryFrom<u8> for DividerPattern {
    type Error = &'static str; // &'static (no format!): the decoder maps any Err to a field-key JsError
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(DividerPattern::Dashed),
            1 => Ok(DividerPattern::Solid),
            2 => Ok(DividerPattern::Double),
            _ => Err("invalid DividerPattern (expected 0=Dashed, 1=Solid, 2=Double)"),
        }
    }
}

/// One textured-ground span (engine-scenery-field.v1 §3.2). JS sends a plain object (the hand-authored
/// `FieldSpan` TS interface, NOT wasm-bindgen-exported); `decode.rs` reads it (camelCase keys). `pub`
/// fields: the `tests/` idiom (cross-crate reach) AND read by the field emit. An unknown key is ignored
/// (OQ1-B: machine-generated config); a missing REQUIRED key still throws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldSpan {
    /// arc-length where the span begins (m).
    pub start: f32,
    /// arc-length where it ends (m), half-open `[start, end)`. `None` (absent) = to track end,
    /// resolved at construction once the polyline is decoded.
    pub end: Option<f32>,
    /// which side(s) it covers.
    pub side: Side,
    /// which bound ground texture surfaces it (renderer registry index); absent ⇒ 0. FILE mode only
    /// (used when `sprite` is absent).
    pub texture_id: u32,
    /// v1.1 (scenery-atlas-cells) → v1.2 (field-owned atlas) — `Some` ⇒ ATLAS-CELL mode: the ground
    /// samples the FIELDS' OWN atlas (`EngineConfig.fields_atlas` — a dedicated sheet, distinct from
    /// `scenery.atlas`) at this cell (fract-tiled into the ½-texel-inset sub-rect, NEAREST/no-mips)
    /// instead of a `texture_id` REPEAT tile. `None` ⇒ FILE mode (unchanged, byte-identical). Mutually
    /// exclusive with `texture_id`.
    pub sprite: Option<u16>,
    /// v1.1 — the `[cols, rows]` block for `sprite` (the objects' `cell_span` twin); default `[1, 1]`.
    /// Ignored when `sprite` is absent. E5: the block must fit the fields atlas grid (`fields_atlas`).
    pub cell_span: [u32; 2],
}

/// One lane span (engine-lanes.v1 §4): a distance range `[start, end)` at a constant `lane_count`. The road
/// half-width there is `lane_count × LANE_WIDTH / 2`; uncovered arc-length defaults to 2 lanes. JS sends a
/// plain object (camelCase `laneCount`); `decode.rs` reads it. `pub` fields: the `tests/` idiom + read by
/// `track::validate_lanes`/`assign_lane_widths`. The lane GEOMETRY (split + per-sample width) lives in
/// `track.rs`; only the data + error type live here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaneSpan {
    /// arc-length where the span begins (m).
    pub start: f32,
    /// arc-length where it ends (m), half-open `[start, end)`.
    pub end: f32,
    /// lanes in this span; `1..=8` (L1). Road width = `lane_count × LANE_WIDTH`.
    pub lane_count: u32,
    /// v1.1 — the divider SHAPE for every interior divider in this span (absent ⇒ `Dashed`).
    pub divider_pattern: DividerPattern,
    /// v1.1 — the divider COLOUR, RGB 0..1 (absent ⇒ `[1, 1, 1]` white). Applies to EVERY pattern (L6).
    pub divider_color: [f32; 3],
    /// v1.1 — dash painted / gap lengths (m) for a `Dashed` pattern (absent ⇒ `DASH_ON_LENGTH` / `DASH_GAP_LENGTH`,
    /// 3 / 9). Ignored by Solid/Double; validated `> 0` finite only when `Dashed` (L5).
    pub dash_on: f32,
    pub dash_gap: f32,
}

/// The whole construction config — what `decode.rs` produces from the JS object and `new` (engine.rs)
/// threads into `from_parts`. `pub` (+ `Debug`/`PartialEq`): the `tests/` idiom — the decoder round-trip
/// test asserts a decoded value `==` a hand-built one. Not `#[wasm_bindgen]`, so off the JS `.d.ts`.
#[derive(Debug, PartialEq)]
pub struct EngineConfig {
    pub polyline: String,
    pub elevation: Option<String>,
    pub fields: Vec<FieldSpan>,
    /// v1.2 (field-owned atlas) — the grid an ATLAS-CELL `fields` entry's `sprite`/`cell_span` index into.
    /// A SEPARATE sheet from `scenery.atlas` (two independent images; fields render with zero scenery
    /// objects declared). `None` while every span is FILE mode or `fields` is empty; `Some` is REQUIRED
    /// the moment any span sets `sprite` (E5, `validate_field_atlas_cells`).
    pub fields_atlas: Option<AtlasGrid>,
    pub lane_spans: Vec<LaneSpan>,
    pub scenery: Option<SceneryConfig>,
    pub text: Option<TextConfig>,
}

/// One sprite USED by the scene: a grid INDEX into the atlas + the world size the grid cannot give
/// (engine-scenery-objects.v1 §4). `pub` fields: the `tests/` idiom + read by the emit. A missing
/// required key throws at decode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// grid index, `0 ≤ sprite < cols*rows` — identity AND (via the grid) the UV rect.
    pub sprite: u16,
    /// `[width_m, height_m]` — author-set semantic size (a tree ≠ a cone ≠ a gantry).
    pub world_size: [f32; 2],
    /// v1.2 (scenery-atlas-cells) — the `[span_cols, span_rows]` BLOCK of cells this sprite spans from its
    /// `sprite` (top-left) cell; default `[1, 1]` = a single cell (byte-identical to v1.1). UV = the block's
    /// OUTER rect, ½-texel inset on the outer edges only (`grid_cell_uv`). O7: the block must fit the grid.
    pub cell_span: [u32; 2],
}

/// One billboard, placed individually by JS (engine-scenery-objects.v1 §4). The SAME record for every
/// object — overhead is just `lateral 0` + `elevationM = clearance` + a wide sprite (§1b; no enum).
/// No longer `Copy` since v1.6: `shape` owns compiled `ExprProgram`s (heap `Vec<Instr>`, the
/// RFC-ratified sketch) — construction-built, immutable, read by-ref on the emit path (never copied
/// per frame), so `Clone` is the honest bound.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneryObject {
    /// arc-length along the road (m), `0 ≤ s ≤ track_length`.
    pub s: f32,
    /// SIGNED metres from the centreline (− left, + right; 0 = over the road).
    pub lateral: f32,
    /// grid index into the atlas — joins to a `Sprite` (the declared-index check, O3).
    pub sprite: u16,
    /// lift above the shoulder ground (m); default 0 = on the graded surface; signed.
    pub elevation_m: f32,
    /// multiplier on the sprite's `worldSize`; default 1.0.
    pub scale: f32,
    /// yaw about world-up (degrees); default 0 = down-road facing (today). Positive = clockwise from
    /// above (`right → tangent`). Validated finite (O6); any finite degree is legal (heading wraps).
    pub rotation_deg: f32,
    /// v1.4 — pitch about the card's right axis (degrees); default 0 = upright. Validated finite (O6).
    pub pitch_deg: f32,
    /// v1.4 — roll about the card's facing normal (degrees); default 0 = upright. Validated finite (O6).
    pub roll_deg: f32,
    /// v1.x (scenery-rotation-origin) — the PIVOT the 3-axis rotation turns about, in the card's own plane,
    /// CSS `transform-origin` convention: `originX ∈ [0,1]` (0 left edge, 0.5 center, 1 right), `originY ∈
    /// [0,1]` (0 foot, 1 top). Default `[0.5, 0]` = bottom-center = the v1.4 foot pivot ⇒ byte-identical (the
    /// origin cancels at zero rotation — it perturbs only a ROTATED card). Bounded to the card (O11) so the
    /// off-foot translation stays ≤ card-size (the accepted cull residual). STATIC (not animatable): the
    /// angles animate, the point they turn about does not.
    pub rotation_origin: [f32; 2],
    /// v1.3 — optional per-property springs (scenery-object-animation.md). `None` ⇒ every property stays
    /// its constant: byte-identical to v1.2 (guarantee 6.1 / 12). `Option<SceneryAnimation>` is `Copy`
    /// (the whole chain is `Copy`).
    pub animate: Option<SceneryAnimation>,
    /// v1.x (scenery-idle-oscillation) — optional per-property LFO (perpetual ambient loop), COMPOSED onto
    /// `animate`/base: `final = base + amplitude·wave` (C1, always-on; OQ2⊗OQ4). `None` ⇒ byte-identical.
    /// `Copy` (6 × `Option<Oscillation>`, all `Copy`).
    pub oscillate: Option<SceneryOscillation>,
    /// v1.6 (scenery-shape-equation) — optional equation-shaped POSITIONAL props: each of `s`/`lateral`/
    /// `elevationM` may instead be DERIVED each frame as `y = f(variable)` from the shared `t` track or
    /// the vehicle's `position` (guarantee 13). `None` ⇒ byte-identical (6.1). Owning the compiled
    /// programs (heap) is what ends `SceneryObject`'s `Copy` — see the struct doc.
    pub shape: Option<SceneryShape>,
}

/// The atlas grid sheet (`atlasId 0`): a uniform `cols × rows` grid; a sprite is its cell index, its UV
/// rect computed with a ½-texel inset. `px_*` give the texel size that inset needs (§4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtlasGrid {
    pub cols: u32,
    pub rows: u32,
    pub px_width: u32,
    pub px_height: u32,
}

/// The `scenery` construction-config member (engine-scenery-objects.v1 §4): the one grid atlas, the
/// per-used-index world sizes, and the flat JS-authored object list. Validated + s-sorted at construction
/// (`validate_scenery`).
#[derive(Clone, Debug, PartialEq)]
pub struct SceneryConfig {
    pub atlas: AtlasGrid,
    pub sprites: Vec<Sprite>,
    pub objects: Vec<SceneryObject>,
}

// ── Scenery animation (engine-scenery-objects.v1.3, scenery-object-animation.md) ─────────────────────
//
// A declarative two-state damped spring per geometric property. These are the DECODED config types (plain
// data, the `tests/` idiom — `pub` fields); the closed-form evaluator that turns a spec + a driving
// variable into a value is isolated in `spring.rs` (OQ5). Phase 1 introduces the spec + evaluator; the
// `animate` field on `SceneryObject` + the per-property `SceneryAnimation` bundle (+ decode / O8) land in
// Phase 2 — so Phase 1 touches no existing `SceneryObject` literal.

/// Which variable drives a property's spring (engine-scenery-objects.v1.3 §4). Decoded from a STRING
/// ("distance" | "time") — the `TextLabel` anchor-string precedent, NOT a `#[wasm_bindgen]` numeric enum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Driver {
    /// pure function of `self.position` — the driving variable is approach distance `d = position − s`.
    Distance,
    /// paced on the `self.time` wall-clock after an approach-distance arm — continues while stopped.
    Time,
}

/// A named spring feel (engine-scenery-objects.v1.3 §4) — sets the overshoot character `ζ` only. Decoded
/// from a STRING. The `(k, c)` numbers it maps to live in `spring.rs` (OQ5: the curve table's single home).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Preset {
    Gentle,
    Wobbly,
    Stiff,
    NoWobble,
}

/// The maximum keyframes in one `PropertyAnimation` chain (scenery-animation-keyframes OQ5, K_max = 8). It is
/// the array width below, so the cap is **structural** — a hostile config physically cannot store more than 8
/// (the `scenery-repeat-primitive` proven-bound discipline, discharged by the type, not a runtime counter).
pub const KEYFRAMES_MAX: usize = 8;

/// One keyframe: a spring TARGET released at driver-value `at` (scenery-animation-keyframes). NOT a pass-through
/// waypoint — the animated value lags/overshoots `value` rather than touching it exactly at `at` (that momentum
/// is the whole feature). `Copy` so `PropertyAnimation` stays `Copy`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keyframe {
    /// driver-value where this target is released (metres for the distance driver). Strictly ascending across
    /// the chain (O8); the FIRST keyframe's `at` is the release of the initial transition out of `from`.
    pub at: f32,
    /// the target the spring chases on `[at, next.at)` (the property's units — deg / m / scale-factor).
    pub value: f32,
}

/// One property's animation spec (scenery-animation-keyframes, generalizing engine-scenery-objects.v1.4): the
/// closed-form damped spring chasing a STEP-FUNCTION target — held at `from` before `keyframes[0].at`, then
/// chasing each `keyframes[k].value` on `[at_k, at_{k+1})` while **carrying `(value, velocity)` across each
/// boundary** for C¹ momentum. The v1 `from/to/at` two-state is the **`n = 1` chain** (`from`, one keyframe
/// `{at, to}`) — desugared at decode, byte-identical. `pub` fields: the `tests/` idiom. Evaluated by
/// `spring::eval_chain`; the per-boundary `boundaries` table is precomputed once by `SceneryLayer::new`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropertyAnimation {
    /// `Distance` (default) | `Time`. A multi-keyframe chain (`n ≥ 2`) is **distance-only** (O8; the time
    /// arm/reconcile is reserved — the sibling `scenery-idle-oscillation` serves perpetual ambient motion).
    pub driver: Driver,
    /// rest value (value₀), held while the driver is before `keyframes[0].at`. Separate from `keyframes` — the
    /// leading `at` is a release point, not a rest anchor (OQ2).
    pub from: f32,
    /// the sorted target chain; only `keyframes[..n]` are live. Unused slots `[n..]` are canonically zeroed
    /// (`{0,0}`) so the decode round-trip `PartialEq` holds. `n ∈ 1..=KEYFRAMES_MAX` (O8).
    pub keyframes: [Keyframe; KEYFRAMES_MAX],
    /// live keyframe count, `1..=KEYFRAMES_MAX`.
    pub n: u8,
    /// the spring feel (→ `ζ` via `spring.rs`). ONE config per chain (OQ3) — a shared `L` makes the carried
    /// `dy/du` transfer rescale-free across boundaries.
    pub preset: Preset,
    /// settle scale in METRES (the `distance` driver). default 15.
    pub response_distance: f32,
    /// settle scale in SECONDS (the `time` driver). default 1.0.
    pub response_duration: f32,
    /// PRECOMPUTED per-boundary spring state `(bₖ, ḃₖ)` = (value, velocity in `du`-units) at each `at_k`, the
    /// forward carry from `(from, 0)` — filled ONCE by `SceneryLayer::new` (a pure fn of the immutable spec, the
    /// `max_s_displacement` construction-time-derived-state grain; DO_AND_DONTS "per-frame read ⇒ load-bearing
    /// memoization"). Zeroed at decode; only `boundaries[..n]` are live. Read `&self` per frame by `eval_chain`.
    pub boundaries: [(f32, f32); KEYFRAMES_MAX],
}

/// The per-property animation bundle on a `SceneryObject` (engine-scenery-objects.v1.3 §4). Each geometric
/// property may carry its own spring; a `None` slot ⇒ that property stays its constant. `pub` fields: the
/// `tests/` idiom. `Copy` (7 × `Option<PropertyAnimation>`, all `Copy`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneryAnimation {
    pub rotation_deg: Option<PropertyAnimation>,
    pub pitch_deg: Option<PropertyAnimation>,
    pub roll_deg: Option<PropertyAnimation>,
    pub scale: Option<PropertyAnimation>,
    pub lateral: Option<PropertyAnimation>,
    pub elevation_m: Option<PropertyAnimation>,
    pub s: Option<PropertyAnimation>,
}

/// The animatable-property SET, enumerated ONCE (engine-scenery-objects.v1.3; OQ4 open-for-extension,
/// PRINCIPLES.md §14/§28). decode, O8 validation, the per-object trigger store, the arm/reconcile loops, and
/// the emit all iterate `ALL` and read through `SceneryAnimation::get` / `PropTriggers::get`, so a 5th
/// property is one variant here + one field on `SceneryAnimation`/`PropTriggers` + one emit apply-arm —
/// never scattered edits. A plain `match` over a closed set (zero runtime cost), NOT dynamic dispatch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PropKind {
    RotationDeg,
    PitchDeg,
    RollDeg,
    Scale,
    Lateral,
    ElevationM,
    S,
}

impl PropKind {
    pub(crate) const ALL: [PropKind; 7] = [
        PropKind::RotationDeg,
        PropKind::PitchDeg,
        PropKind::RollDeg,
        PropKind::Scale,
        PropKind::Lateral,
        PropKind::ElevationM,
        PropKind::S,
    ];
}

impl SceneryAnimation {
    /// This property's spring spec (`None` ⇒ that property is not animated). The by-kind read-hook (OQ4);
    /// the O8 check, the arm/reconcile loops, and the emit all index the bundle through it.
    pub(crate) fn get(&self, kind: PropKind) -> &Option<PropertyAnimation> {
        match kind {
            PropKind::RotationDeg => &self.rotation_deg,
            PropKind::PitchDeg => &self.pitch_deg,
            PropKind::RollDeg => &self.roll_deg,
            PropKind::Scale => &self.scale,
            PropKind::Lateral => &self.lateral,
            PropKind::ElevationM => &self.elevation_m,
            PropKind::S => &self.s,
        }
    }

    /// Mutable by-kind hook (the `get` twin) — `SceneryLayer::new` fills each chain's precomputed `boundaries`
    /// through it (`chain_boundaries`), iterating `PropKind::ALL` rather than naming all 7 fields.
    pub(crate) fn get_mut(&mut self, kind: PropKind) -> &mut Option<PropertyAnimation> {
        match kind {
            PropKind::RotationDeg => &mut self.rotation_deg,
            PropKind::PitchDeg => &mut self.pitch_deg,
            PropKind::RollDeg => &mut self.roll_deg,
            PropKind::Scale => &mut self.scale,
            PropKind::Lateral => &mut self.lateral,
            PropKind::ElevationM => &mut self.elevation_m,
            PropKind::S => &mut self.s,
        }
    }
}

/// A periodic waveform for an idle oscillator (scenery-idle-oscillation, OQ3). Both are SEAMLESS at the
/// `mod period` wrap (`wave(0) == wave(1)`) so the loop never snaps. `sawtooth`/`square` are reserved (a
/// value jump at the wrap). Decoded from a STRING (the `Preset` precedent); evaluated by `spring::eval_oscillation`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Waveform {
    /// `sin(2π·u)` — C∞ seamless. 0 at u=0 (ascending), +1 at .25, −1 at .75.
    Sine,
    /// `1 − 4·|frac(u + .25) − .5|` — SAME phase convention as `Sine` (0 at u=0 ascending, peak .25, trough
    /// .75), C⁰ seamless (a velocity kink at both extrema). NOT the naïve `1 − 4|u − .5|` (starts at trough).
    Triangle,
}

/// One property's idle-oscillator spec (scenery-idle-oscillation §Decision). Renders `base + amplitude·wave`
/// — a PURE fn of `self.time` (no arm/reconcile/trigger store), wall-clock. `pub` fields: the `tests/` idiom.
/// Evaluated by `spring::eval_oscillation`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oscillation {
    /// the periodic shape (default `Sine` at decode).
    pub waveform: Waveform,
    /// peak offset from the base value, in the property's units (deg / m / scale-factor). Finite (O9).
    pub amplitude: f32,
    /// SECONDS per cycle. `> 0` & finite (O9) — guards the `mod period` divide.
    pub period: f32,
    /// SECONDS offset (OQ6), default 0 — desyncs identical objects so they don't bob in unison.
    pub phase: f32,
}

/// The per-property idle-oscillator bundle on a `SceneryObject` (the `SceneryAnimation` twin, MINUS `s` —
/// `s` is not oscillatable, OQ5). A `None` slot ⇒ that property carries no LFO. `Copy` (6 ×
/// `Option<Oscillation>`). Composed onto the spring/base in `resolve_prop` (C1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneryOscillation {
    pub rotation_deg: Option<Oscillation>,
    pub pitch_deg: Option<Oscillation>,
    pub roll_deg: Option<Oscillation>,
    pub scale: Option<Oscillation>,
    pub lateral: Option<Oscillation>,
    pub elevation_m: Option<Oscillation>,
    // no `s`: arc-length jitter is reserved (OQ5 — it would need a [0,track_length] clamp + cull-widening).
}

impl SceneryOscillation {
    /// This property's oscillator (`None` ⇒ no LFO; `S` always `None` — not oscillatable, OQ5). Returns by
    /// value-of-ref (unlike `SceneryAnimation::get`'s `&Option`) so the absent `s` slot maps cleanly to `None`.
    pub(crate) fn get(&self, kind: PropKind) -> Option<&Oscillation> {
        match kind {
            PropKind::RotationDeg => self.rotation_deg.as_ref(),
            PropKind::PitchDeg => self.pitch_deg.as_ref(),
            PropKind::RollDeg => self.roll_deg.as_ref(),
            PropKind::Scale => self.scale.as_ref(),
            PropKind::Lateral => self.lateral.as_ref(),
            PropKind::ElevationM => self.elevation_m.as_ref(),
            PropKind::S => None,
        }
    }
}

// ── Scenery shape (engine-scenery-objects v1.6-draft, scenery-shape-equation.md) ──────────────────────
//
// A POSITIONAL prop may be DERIVED instead of animated: `shape: { x, expr }` computes it each frame as
// `y = f(variable)`. The equation is compiled at the decode boundary (expr.rs — the string never lives
// in the engine); these are the decoded config types. Two+ bindings on the shared `t` track trace a
// PARAMETRIC curve `(x(t), y(t))` — the heart/butterfly/rose gallery as motion paths.

/// Which variable a `ShapeBinding` reads — the v1 sources (RFC OQ7 dropped the drafted third,
/// COUPLING to another prop's resolved value; a `Prop(PropKind)` variant is the reserved additive
/// re-add). Decoded from a STRING ("t" | "position") — the `Driver` precedent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeVar {
    /// the object's shared parameter track (`ShapeParam`) — spelled `t` in the expression (O10).
    T,
    /// the vehicle's raw arc-length ("user's s") — global, trigger-free; spelled `s` (O10).
    Position,
}

/// Domain-safety sample count for a `t`-sourced binding: N = 2⁸ + 1 points over exactly `[t0, t1]`,
/// endpoints inclusive (OQ1/OQ3 — `u ∈ [0, 1]` in both sweep modes, so the span needs no pad).
pub const SHAPE_DOMAIN_SAMPLES: usize = 257;
/// Domain-safety sample count for a `position`-sourced binding: N = 2¹⁰ + 1 over `[0, track_length]`
/// (OQ3 — 6.15 m steps on the 6.3 km deployed route, vs 24.6 m at 257; construction-time-only cost).
pub const SHAPE_POSITION_SAMPLES: usize = 1025;

/// The object's ONE shared parameter track, required iff some binding declares `x:"t"` (O10 pairing).
/// `t = t0 + u·(t1 − t0)` with the progress `u` swept LINEARLY by the v1.3 driver vocabulary:
/// `raw = (drv − at)/over`, parked at `u = 0` before the trigger, then **one-shot** `min(raw, 1)`
/// (holds `t1`) or **`looped`** `raw.rem_euclid(1)` (wraps forever — OQ6). The default driver is
/// `Distance`: `t` advances with the PLAYER'S POSITION, not the wall clock (stop ⇒ freeze, scrub ⇒ exact).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeParam {
    /// `[t0, t1]` — the authored parameter domain; finite, `t0 < t1` (O10). Also the exact
    /// domain-safety sample span (`u ∈ [0, 1]` ⇒ no overshoot, no pad — §4).
    pub range: [f32; 2],
    /// `Distance` (default) | `Time` — the v1.3 vocabulary; time arms ONE trigger slot per object.
    pub driver: Driver,
    /// arming approach distance `d = position − s` (both drivers); default 0; finite (O10).
    pub at: f32,
    /// metres (distance) / seconds (time) one linear sweep spans; `> 0` finite (O10) — guards the divide.
    pub over: f32,
    /// TS `loop` (renamed — `loop` is a Rust keyword): `true` wraps `u` via `rem_euclid` — seamless iff
    /// `curve(t0) = curve(t1)`; an open curve jumps deliberately (the conveyor idiom — documented, not validated).
    pub looped: bool,
}

/// One shaped prop: `y = f(variable)` — the declared variable source + the compiled program. The
/// authored STRING is compiled at the decode boundary (parse/caps failures throw there with the `expr`
/// key — the bounded-config guard, the O8 `> 8`-keyframes precedent) and never enters the engine; the
/// cross-field rules (spelling-vs-source, single-channel, `t` pairing, domain sampling) are O10's below.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeBinding {
    pub x: ShapeVar,
    pub program: ExprProgram,
}

/// The per-object shape channel (v1.6): the shared `t` track + THREE shaped slots — exactly the
/// positional props (non-positional props have no slot BY SCHEMA; reserved). Each shaped prop is
/// SINGLE-CHANNEL: it refuses `animate` and `oscillate` on itself (O10 — the `scale` precedent, OQ5).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneryShape {
    /// the shared parameter track every `x:"t"` binding reads — ONE per object (guarantee 13).
    pub t: Option<ShapeParam>,
    pub s: Option<ShapeBinding>,
    pub lateral: Option<ShapeBinding>,
    pub elevation_m: Option<ShapeBinding>,
}

impl SceneryShape {
    /// This prop's shape binding (`None` ⇒ not shaped). Positional props only — every other kind maps
    /// to `None` by construction (the schema has no slot). The `SceneryAnimation::get` by-kind twin.
    pub(crate) fn get(&self, kind: PropKind) -> Option<&ShapeBinding> {
        match kind {
            PropKind::S => self.s.as_ref(),
            PropKind::Lateral => self.lateral.as_ref(),
            PropKind::ElevationM => self.elevation_m.as_ref(),
            _ => None,
        }
    }
}

/// Why a field-span config was rejected (E1–E4, contract §5). A pure Rust error (not `JsError`) so the
/// validator below is a `cargo test` seam to the EXACT rule; `from_parts`/`new` map it to a short STABLE
/// JS code (no `.wasm` prose — apps/studio translates it).
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum FieldError {
    Range,        // E1: start < 0, start ≥ end, or NaN
    EndPastTrack, // E2: end > track_length
    Overlap,      // E4: same-side overlap
    AtlasCell, // E5 (v1.2): a `sprite`-set span with NO `fields_atlas` declared, or a cellSpan block off its grid
    AtlasDims, // E6 (v1.2, the `SceneryError::AtlasDims` twin): a declared `fields_atlas` with cols/rows < 1
    // or px dims not a whole multiple of the cell count.
}

impl FieldError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            FieldError::Range => "FIELD_RANGE",
            FieldError::EndPastTrack => "FIELD_END",
            FieldError::Overlap => "FIELD_OVERLAP",
            FieldError::AtlasCell => "FIELD_ATLAS_CELL",
            FieldError::AtlasDims => "FIELD_ATLAS_DIMS",
        }
    }
}

/// Why a `laneSpans` config was rejected (L1–L4, engine-lanes.v1 §5). A pure Rust error (not `JsError`) so
/// `track::validate_lanes` is a `cargo test` seam to the EXACT rule; `from_parts` maps it to a short STABLE
/// JS code (no `.wasm` prose — apps/studio translates it, like FieldError).
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum LaneError {
    Count,   // L1: lane_count ∉ 1..=8
    Bounds,  // L2: start/end non-finite, start < 0, start ≥ end, or end > track_length
    Overlap, // L3: two spans overlap (half-open; abutting is fine)
    Taper,   // L4: two width-change boundaries closer than LANE_TAPER_M (centered tapers collide)
    Dash, // L5 (v1.1): a Dashed span's dash_on/dash_gap ≤ 0 or non-finite (Solid/Double ignore them)
    Color, // L6 (v1.1): a divider_color component non-finite or outside [0, 1]
}

impl LaneError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            LaneError::Count => "LANE_COUNT",
            LaneError::Bounds => "LANE_BOUNDS",
            LaneError::Overlap => "LANE_OVERLAP",
            LaneError::Taper => "LANE_TAPER",
            LaneError::Dash => "LANE_DASH",
            LaneError::Color => "LANE_COLOR",
        }
    }
}

/// Why a `scenery` config was rejected (O1–O5, engine-scenery-objects.v1 §5). A pure Rust error (not
/// `JsError`) so `validate_scenery` is a `cargo test` seam to the EXACT rule; `from_parts` maps it to a
/// short STABLE JS code (no `.wasm` prose — apps/studio translates it, like FieldError).
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum SceneryError {
    AtlasDims, // O1: cols/rows/px < 1, or px not a whole number of cells (px % cols|rows ≠ 0)
    Sprite,    // O2: a sprites[] entry — index out of grid / duplicate / non-positive or NaN size
    ObjectSprite, // O3: an object's sprite not declared in sprites[] (the join key)
    ObjectS,   // O4: object.s out of [0, track_length] / NaN; or lateral|elevationM NaN
    Scale,     // O5: object.scale < 0 or NaN (0 is legal: "hidden" — engine.rs skips its draw)
    RotationNotFinite, // O6: object.rotationDeg non-finite (NaN / ±∞)
    Anim, // O8 (v1.3): a PropertyAnimation with non-finite from/to/at, or response_* ≤ 0 / non-finite.
    // (O7 = the v1.2 cellSpan block-fits-grid check; it REUSES this SCENERY_SPRITE code by extending
    // the O2 sprite-entry loop, so it is no enum variant of its own. Unknown preset/driver is a decode
    // boundary error, the Side/anchor type-validity precedent, NOT an O8 row.)
    Osc, // O9 (idle oscillation): an Oscillation with non-finite amplitude/phase, period ≤ 0 / non-finite;
    // or scale BOTH sprung AND oscillating (single-channel); or an oscillating scale with base −
    // |amplitude| ≤ 0 (would invert/collapse the card).
    Shape, // O10 (v1.6 shape): a binding's variable spelling ≠ its declared source (or `x` — sourceless
           // in v1); a shaped prop also carrying animate/oscillate (single-channel); the `t` spec ⊕
           // `x:"t"` bindings unpaired; bad ShapeParam numerics (range/at/over); or a non-finite f(vᵢ)
           // on the per-source sampled span. Parse/caps failures throw EARLIER, at the decode boundary
           // (the O8 `> 8`-keyframes bounded-config precedent).
    Origin, // O11 (scenery-rotation-origin): rotationOrigin non-finite, OR originX / originY outside [0, 1]
            // (the pivot must lie ON the card). Unlike O5/O6 this is NOT a convenience range — the bound is
            // load-bearing: an off-foot pivot translates the card off its foot-keyed cz sort/cull anchor, and
            // [0,1]×[0,1] keeps that translation ≤ card-size (the residual a yawed card already lives with).
}

impl SceneryError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            SceneryError::AtlasDims => "SCENERY_ATLAS",
            SceneryError::Sprite => "SCENERY_SPRITE",
            SceneryError::ObjectSprite => "SCENERY_OBJECT_SPRITE",
            SceneryError::ObjectS => "SCENERY_OBJECT_S",
            SceneryError::Scale => "SCENERY_SCALE",
            SceneryError::RotationNotFinite => "SCENERY_ROTATION",
            SceneryError::Anim => "SCENERY_ANIM",
            SceneryError::Osc => "SCENERY_OSC",
            SceneryError::Shape => "SCENERY_SHAPE",
            SceneryError::Origin => "SCENERY_ORIGIN",
        }
    }
}

/// Resolve ONE span's `end: None` → the track end and check E1–E2 (range, end-past-track). Returns the
/// resolved span (`end` now `Some`) or the first failing rule. E4 (cross-span overlap) is NOT here — it is
/// pairwise, so it can only run once every span is resolved.
fn resolve_and_check_field(
    mut span: FieldSpan,
    track_length: f32,
) -> Result<FieldSpan, FieldError> {
    let end = span.end.unwrap_or(track_length);
    span.end = Some(end);
    // E1 — range: 0 ≤ start < end, no NaN.
    if span.start.is_nan() || end.is_nan() || span.start < 0.0 || span.start >= end {
        return Err(FieldError::Range);
    }
    // E2 — end within the track (only an EXPLICIT end can exceed; None resolved to track_length).
    if end > track_length {
        return Err(FieldError::EndPastTrack);
    }
    Ok(span)
}

/// Resolve each span's `end: None` → the track end, validate E1–E4 in table order (the FIRST failure
/// returns — atomic construction, contract §5), then sort by `start`. A PURE fn of `(fields,
/// track_length)` — the `cargo test` seam for the error model (§1: validation behind a pure fn).
/// `pub`: the `tests/` idiom, not a JS export (free fn, `FieldError`/`FieldSpan` are not wasm-bindgen).
pub fn resolve_and_validate_fields(
    fields: Vec<FieldSpan>,
    track_length: f32,
) -> Result<Vec<FieldSpan>, FieldError> {
    // E1–E2 + resolve, per span, table order — `collect::<Result<…>>` short-circuits on the FIRST `Err`
    // (atomic, §5) and otherwise yields the resolved Vec.
    let mut fields: Vec<FieldSpan> = fields
        .into_iter()
        .map(|span| resolve_and_check_field(span, track_length))
        .collect::<Result<_, _>>()?;
    // E4 — same-side overlap. `Both` occupies BOTH sides, so it shares with anything; Left/Right
    // share only with their own kind. Half-open [start, end): abutting spans (end_a == start_b) do
    // NOT overlap. O(n²) over the handful of declared spans, in declaration order. (`end` is
    // `Some(..)` after the resolve loop above.)
    for (i, a) in fields.iter().enumerate() {
        for b in &fields[i + 1..] {
            let shares_side = a.side == b.side || a.side == Side::Both || b.side == Side::Both;
            let ranges_overlap = a.start < b.end.unwrap() && b.start < a.end.unwrap();
            if shares_side && ranges_overlap {
                return Err(FieldError::Overlap);
            }
        }
    }
    fields.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(fields)
}

/// E5/E6 (v1.1 scenery-atlas-cells → v1.2 field-owned atlas). A field span in ATLAS-CELL mode (`sprite`
/// set) sources its ground from `EngineConfig.fields_atlas` — its OWN grid, independent of `scenery.atlas`
/// (fields render with zero scenery objects declared) — so it needs one declared (E5), the declared grid
/// itself must have sane dims (E6, the `SceneryError::AtlasDims`/O1 twin — checked HERE rather than by a
/// separate `validate_scenery`-style pass, since `fields_atlas` has no other validator), AND its
/// `cell_span` block must FIT that grid (E5, the objects' O7 twin). A file-mode span (`sprite` None) is
/// untouched. All arithmetic is `u64` so a hostile huge `cell_span` fails loud, never overflows. A PURE fn
/// of `(fields, atlas)` — the `cargo test` seam to the exact rule.
pub fn validate_field_atlas_cells(
    fields: &[FieldSpan],
    atlas: Option<AtlasGrid>,
) -> Result<(), FieldError> {
    // E6 — dims sane BEFORE any per-span cell math (no div-by-zero in `sprite % cols` below). Runs
    // whenever a grid is declared at all, even if (today) no span ends up referencing it — the
    // `validate_scenery` O1 precedent: a declared grid is validated on its own, not only when used.
    if let Some(a) = atlas
        && (a.cols < 1
            || a.rows < 1
            || a.px_width < 1
            || a.px_height < 1
            || !a.px_width.is_multiple_of(a.cols)
            || !a.px_height.is_multiple_of(a.rows))
    {
        return Err(FieldError::AtlasDims);
    }
    for span in fields.iter() {
        let Some(sprite) = span.sprite else { continue }; // FILE mode ⇒ E5 does not apply
        // No fields atlas to sample ⇒ reject (the D-P2-b contract delta: §5 drafted E5 as block-fit only).
        let Some(atlas) = atlas else {
            return Err(FieldError::AtlasCell);
        };
        let (cols, rows) = (u64::from(atlas.cols), u64::from(atlas.rows));
        let (s, [sc, sr]) = (u64::from(sprite), span.cell_span);
        let (col0, row0) = (s % cols, s / cols); // cols ≥ 1 — E6 above guarantees it
        let fits = s < cols * rows
            && sc >= 1
            && sr >= 1
            && col0 + u64::from(sc) <= cols
            && row0 + u64::from(sr) <= rows;
        if !fits {
            return Err(FieldError::AtlasCell);
        }
    }
    Ok(())
}

/// Validate the `scenery` config (O1–O6, table order — the FIRST failure returns, atomic, contract §5)
/// and SORT its objects by `s` (so the per-frame window is a binary-search slice, like the road/field).
/// A PURE fn of `(scenery, track_length)` — the `cargo test` seam for the error model (§1: validation
/// behind a pure fn). `pub`: the `tests/` idiom, not a JS export.
pub fn validate_scenery(
    mut scenery: SceneryConfig,
    track_length: f32,
) -> Result<SceneryConfig, SceneryError> {
    let atlas = scenery.atlas;
    // O1 — atlas dims ≥ 1 and px a whole number of cells (cells must be whole texels — the ½-texel
    // inset, ST2, needs cellPx = px / count to be integral).
    if atlas.cols < 1
        || atlas.rows < 1
        || atlas.px_width < 1
        || atlas.px_height < 1
        || !atlas.px_width.is_multiple_of(atlas.cols)
        || !atlas.px_height.is_multiple_of(atlas.rows)
    {
        return Err(SceneryError::AtlasDims);
    }
    let cell_count = atlas.cols * atlas.rows;
    // O2 — each sprite: index in the grid, no duplicate (an earlier entry with the same index), and a
    // positive finite world size.
    for (i, sp) in scenery.sprites.iter().enumerate() {
        let duplicate = scenery.sprites[..i].iter().any(|o| o.sprite == sp.sprite);
        let bad_size = sp.world_size.iter().any(|&d| d.is_nan() || d <= 0.0);
        // O7 (v1.2, scenery-atlas-cells) — the cellSpan block must FIT the grid from the sprite's cell:
        // each span ≥ 1, and col0 + span_cols ≤ cols ∧ row0 + span_rows ≤ rows. O7 REUSES SCENERY_SPRITE
        // (it extends this O2 sprite-entry check — no enum variant of its own). The sums are in u64 so a
        // hostile huge span FAILS LOUD here rather than overflowing u32 (col0 < cols by O1's cols ≥ 1, but
        // span_* is caller-supplied up to u32::MAX). `[1, 1]` (the default) always fits ⇒ no new rejection.
        let [span_cols, span_rows] = sp.cell_span;
        let col0 = u32::from(sp.sprite) % atlas.cols;
        let row0 = u32::from(sp.sprite) / atlas.cols;
        let bad_span = span_cols < 1
            || span_rows < 1
            || u64::from(col0) + u64::from(span_cols) > u64::from(atlas.cols)
            || u64::from(row0) + u64::from(span_rows) > u64::from(atlas.rows);
        if u32::from(sp.sprite) >= cell_count || duplicate || bad_size || bad_span {
            return Err(SceneryError::Sprite);
        }
    }
    // O3–O6 — each object, table order.
    for obj in &scenery.objects {
        // O3 — its sprite is declared in sprites[] (the join key, so the emit can read its worldSize).
        if !scenery.sprites.iter().any(|sp| sp.sprite == obj.sprite) {
            return Err(SceneryError::ObjectSprite);
        }
        // O4 — s within [0, track_length], and no NaN in s / lateral / elevation.
        if obj.s.is_nan()
            || obj.s < 0.0
            || obj.s > track_length
            || obj.lateral.is_nan()
            || obj.elevation_m.is_nan()
        {
            return Err(SceneryError::ObjectS);
        }
        // O5 — a non-negative finite scale. 0 is legal (Tiger's call, 2026-08-05): an author who wants an
        // object hidden by default authors scale = 0 directly, instead of a workaround value like 0.01 that
        // still draws a (tiny) card. engine.rs's emit loop reads this same invariant to skip the draw
        // entirely on scale == 0 — no division by scale exists in the scenery path (world_size · scale is a
        // product, not a ratio), so a zero-area quad was already the harmless fallback; the explicit skip
        // just makes that intent visible instead of relying on a degenerate quad.
        if obj.scale.is_nan() || obj.scale < 0.0 {
            return Err(SceneryError::Scale);
        }
        // O6 — finite rotation angles (yaw / pitch / roll). Any finite degree is legal (wraps mod 360, no
        // range clamp); a non-finite value would make sincos NaN ⇒ garbage corners, so fail loud (§5).
        if !obj.rotation_deg.is_finite() || !obj.pitch_deg.is_finite() || !obj.roll_deg.is_finite()
        {
            return Err(SceneryError::RotationNotFinite);
        }
        // O8 (v1.3) — each animated property's spring is well-formed (finite from/to/at, a positive finite
        // response scale — BOTH knobs checked, the active one chosen by `driver` downstream). The animatable
        // SET is the fixed `props()` order (OQ4 open-for-extension). Unknown preset/driver was rejected at
        // decode (§5 note). A build-time author error ⇒ fail loud.
        if obj.animate.as_ref().is_some_and(|anim| {
            PropKind::ALL
                .iter()
                .filter_map(|&kind| anim.get(kind).as_ref())
                .any(anim_bad)
        }) {
            return Err(SceneryError::Anim);
        }
        // O9 (idle oscillation) — each oscillator numerically well-formed (finite amplitude/phase, period > 0),
        // PLUS the `scale` rules: single-channel (scale can't be BOTH sprung and oscillating — keeps the domain
        // guard a per-channel check) and the domain guard (an oscillating scale must keep base − |amplitude| > 0,
        // else a non-positive scale inverts / collapses the card). The 5 unbounded props compose freely.
        if let Some(osc) = &obj.oscillate {
            if PropKind::ALL
                .iter()
                .filter_map(|&kind| osc.get(kind))
                .any(osc_bad)
            {
                return Err(SceneryError::Osc);
            }
            if let Some(scale_osc) = osc.get(PropKind::Scale) {
                let scale_also_sprung = obj
                    .animate
                    .as_ref()
                    .is_some_and(|a| a.get(PropKind::Scale).is_some());
                if scale_also_sprung || obj.scale - scale_osc.amplitude.abs() <= 0.0 {
                    return Err(SceneryError::Osc);
                }
            }
        }
        // O10 (v1.6 shape) — the cross-field shape rules; parse/caps failures already threw at the
        // decode boundary, so here every program is compiled and capped.
        if obj
            .shape
            .as_ref()
            .is_some_and(|shape| shape_bad(shape, obj, track_length))
        {
            return Err(SceneryError::Shape);
        }
        // O11 (scenery-rotation-origin) — the pivot must lie ON the card: finite AND originX, originY ∈ [0,1].
        // The bound is load-bearing (not a convenience clamp like O5/O6): an off-foot pivot TRANSLATES the
        // rendered card off its foot-keyed cz sort/cull anchor, and [0,1]×[0,1] keeps that translation ≤
        // card-size — the residual a yawed card already lives with. Out of range ⇒ fail loud (§5), not clamp.
        let [origin_x, origin_y] = obj.rotation_origin;
        if !origin_x.is_finite()
            || !origin_y.is_finite()
            || !(0.0..=1.0).contains(&origin_x)
            || !(0.0..=1.0).contains(&origin_y)
        {
            return Err(SceneryError::Origin);
        }
    }
    // Sort by s — the per-frame window is then a binary-search slice (the road/field idiom). total_cmp
    // is a total order on f32 (NaN already rejected by O4), so the sort is deterministic.
    scenery.objects.sort_by(|x, y| x.s.total_cmp(&y.s));
    Ok(scenery)
}

// ── Text (engine-text.v1) ───────────────────────────────────────────────────────────────────────
//
// Bitmap glyph billboards: a label is a row of textured glyph quads from a pre-baked BMFont atlas, in
// one of two anchor frames (road / camera) + an optional fall modifier. The font table + labels cross
// the serde boundary here; layout (string → local quads) runs once at construction in
// TextLayer::new (text_layer.rs).

/// One glyph's atlas record — the BMFont `chars[]` entry transformed JS-side into the thin engine shape
/// (UV rect already divided by scaleW/scaleH; v0 = atlas TOP, unflipped). `pub` fields: the `tests/`
/// idiom + read by `layout`. A missing required key throws at decode; T2 is the domain check.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphRecord {
    /// codepoint (the BMFont `id`).
    pub id: u32,
    /// atlas UV rect, 0..1 — `u0,v0` = top-left, `u1,v1` = bottom-right (v0 = atlas top, unflipped).
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    /// placement offset from the pen, in atlas px (may be negative).
    pub xoffset: f32,
    pub yoffset: f32,
    /// glyph quad size, atlas px.
    pub width: f32,
    pub height: f32,
    /// pen step after this glyph, atlas px.
    pub xadvance: f32,
}

/// The font: atlas dims + line box + the glyph table (engine-text.v1 §4). `glyphs` is sorted by `id` at
/// validation so layout / T6 can binary-search it (deterministic — no HashMap iteration, §11).
#[derive(Clone, Debug, PartialEq)]
pub struct FontConfig {
    pub scale_w: f32,
    pub scale_h: f32,
    pub line_height: f32,
    pub base: f32,
    pub glyphs: Vec<GlyphRecord>,
}

/// One label — the road-anchored glyph billboard (engine-text.v1 §4, 1.1.0 road-only). `decode.rs` reads
/// its camelCase fields directly — the `anchor` union collapsed (the camera anchor + `fall` were removed
/// 2026-07-05). A missing REQUIRED field throws; a stray extra key is ignored. The roadside-object billboard
/// (track `N(s)`, world-up, no facing flip). Its geometry may **animate** (§8): `animate` springs / keyframes
/// `heightM`/`lateral`/`elevationM`/`s`; `shape` derives a positional prop from an equation. Both `None` ⇒
/// every property is its constant (byte-identical baseline, 6.1). Distance-driven only (§8).
#[derive(Clone, Debug, PartialEq)]
pub struct RoadLabel {
    pub s: f32,
    pub lateral: f32,
    pub elevation_m: f32,
    pub height_m: f32,
    pub color: [f32; 3],
    pub text: String,
    /// §8 — per-property spring/keyframe on heightM/lateral/elevationM/s; None ⇒ all constant.
    pub animate: Option<TextAnimation>,
    /// §8 — equation-shaped positional props (s/lateral/elevationM) + the shared `t` track; None ⇒ none.
    pub shape: Option<TextShape>,
}

/// The animatable text-label property SET (the `PropKind` twin for text's 4 props). Iterated by the T7
/// validation, `TextLayer::new`'s boundary precompute, and the emit's resolve — a 5th prop is one variant + one
/// field, never scattered. `HeightM` ≈ scenery `Scale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TextPropKind {
    HeightM,
    Lateral,
    ElevationM,
    S,
}

impl TextPropKind {
    pub(crate) const ALL: [TextPropKind; 4] = [
        TextPropKind::HeightM,
        TextPropKind::Lateral,
        TextPropKind::ElevationM,
        TextPropKind::S,
    ];
}

/// The per-property animation bundle on a `RoadLabel` (engine-text.v1 §8) — the `SceneryAnimation` twin
/// restricted to text's 4 props (`heightM` ≈ scenery `scale`). A `None` slot ⇒ that property stays its
/// constant. REUSES the shipped `PropertyAnimation` (spring + keyframe). Distance-only in v1 (§8); `Copy`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextAnimation {
    pub height_m: Option<PropertyAnimation>,
    pub lateral: Option<PropertyAnimation>,
    pub elevation_m: Option<PropertyAnimation>,
    pub s: Option<PropertyAnimation>,
}

impl TextAnimation {
    /// This property's spring spec (`None` ⇒ not animated) — the by-kind read hook (the `SceneryAnimation::get`
    /// twin), indexed by T7, `TextLayer::new`'s boundary fill, and the emit.
    pub(crate) fn get(&self, kind: TextPropKind) -> &Option<PropertyAnimation> {
        match kind {
            TextPropKind::HeightM => &self.height_m,
            TextPropKind::Lateral => &self.lateral,
            TextPropKind::ElevationM => &self.elevation_m,
            TextPropKind::S => &self.s,
        }
    }

    /// Mutable by-kind hook (the `get` twin) — `TextLayer::new` fills each chain's precomputed `boundaries`
    /// through it (P3), iterating `TextPropKind::ALL` rather than naming all 4 fields.
    pub(crate) fn get_mut(&mut self, kind: TextPropKind) -> &mut Option<PropertyAnimation> {
        match kind {
            TextPropKind::HeightM => &mut self.height_m,
            TextPropKind::Lateral => &mut self.lateral,
            TextPropKind::ElevationM => &mut self.elevation_m,
            TextPropKind::S => &mut self.s,
        }
    }
}

/// The per-label shape channel (engine-text.v1 §8) — the `SceneryShape` twin: the shared `t` track + the
/// THREE positional shaped slots (`heightM` is NOT shapeable, like scenery `scale`). Each shaped prop is
/// SINGLE-CHANNEL (refuses its own `animate`, T8). REUSES the shipped `ShapeParam`/`ShapeBinding`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextShape {
    pub t: Option<ShapeParam>,
    pub s: Option<ShapeBinding>,
    pub lateral: Option<ShapeBinding>,
    pub elevation_m: Option<ShapeBinding>,
}

impl TextShape {
    /// This prop's shape binding (`None` ⇒ not shaped). Positional props only (`HeightM` ⇒ `None` by
    /// schema). The `SceneryShape::get` twin.
    pub(crate) fn get(&self, kind: TextPropKind) -> Option<&ShapeBinding> {
        match kind {
            TextPropKind::S => self.s.as_ref(),
            TextPropKind::Lateral => self.lateral.as_ref(),
            TextPropKind::ElevationM => self.elevation_m.as_ref(),
            TextPropKind::HeightM => None,
        }
    }
}

/// The `text` construction-config member (engine-text.v1 §4): the font table + the label list. Validated
/// (T1–T8) + glyphs sorted at construction (`validate_text`), laid out + stored inert (`TextLayer::new`).
#[derive(Clone, Debug, PartialEq)]
pub struct TextConfig {
    pub font: FontConfig,
    pub labels: Vec<RoadLabel>,
}

/// Why a `text` config was rejected (T1–T8, engine-text.v1 §5). A pure Rust error (not `JsError`) so
/// `validate_text` is a `cargo test` seam to the EXACT rule; `from_parts` maps it to a short STABLE JS
/// code (no `.wasm` prose — apps/studio translates it, like FieldError / SceneryError).
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum TextError {
    FontDims,    // T1: scaleW/scaleH/lineHeight ≤ 0, base < 0, or NaN
    Glyph, // T2: a glyph rect — u/v outside [0,1], u0 ≥ u1 / v0 ≥ v1, width/height < 0, or NaN
    DuplicateId, // T3: a duplicate glyph id
    Label, // T4: heightM < 0 / NaN, or color outside [0,1] / NaN (heightM == 0 is legal: "hidden")
    RoadS, // T5: a label s out of [0, track_length] / NaN, or lateral / elevationM NaN
    Codepoint, // T6: a label's text has a codepoint with no glyph in the font
    Anim,  // T7: an `animate` spring/keyframe malformed (the scenery O8 `anim_bad`, reused)
    Shape, // T8: a `shape` channel malformed (spelling / single-channel / t-pairing / domain)
}

impl TextError {
    pub(crate) fn code(self) -> &'static str {
        match self {
            TextError::FontDims => "TEXT_FONT",
            TextError::Glyph => "TEXT_GLYPH",
            TextError::DuplicateId => "TEXT_GLYPH_DUP",
            TextError::Label => "TEXT_LABEL",
            TextError::RoadS => "TEXT_ROAD_S",
            TextError::Codepoint => "TEXT_CODEPOINT",
            TextError::Anim => "TEXT_ANIM",
            TextError::Shape => "TEXT_SHAPE",
        }
    }
}

/// A color component is invalid iff NaN or outside [0, 1] (T4 text labels + L6 lane dividers — `pub(crate)`
/// so `track::validate_lanes` reuses the exact same `[0, 1]` check).
pub(crate) fn color_bad(color: &[f32; 3]) -> bool {
    color
        .iter()
        .any(|&c| c.is_nan() || !(0.0..=1.0).contains(&c))
}

/// A `PropertyAnimation` is malformed iff (O8, scenery-animation-keyframes): the keyframe count `n` is out of
/// `1..=KEYFRAMES_MAX`; `from` or either response scale is non-finite (the response scales ALSO reject ≤ 0 —
/// deliberately NOT the O5 `x.is_nan() || x <= 0.0` copy, which silently passes `+∞`); any LIVE keyframe's
/// `at`/`value` is non-finite; the live `at`s are not STRICTLY ascending (a well-defined step target needs a
/// strict order — equal `at`s would make a zero-width segment); or a MULTI-keyframe chain (`n ≥ 2`) is not
/// distance-driven (time-driver keyframes are reserved, OQ4). Unknown `preset`/`driver` was rejected at decode
/// (the `Side`/`anchor` type-validity precedent, §5 note), so O8 is the numeric-/shape-domain check only.
fn anim_bad(a: &PropertyAnimation) -> bool {
    let n = a.n as usize;
    if !(1..=KEYFRAMES_MAX).contains(&n) {
        return true;
    }
    if !a.from.is_finite()
        || !a.response_distance.is_finite()
        || a.response_distance <= 0.0
        || !a.response_duration.is_finite()
        || a.response_duration <= 0.0
    {
        return true;
    }
    // Multi-keyframe momentum chains are distance-only in v1 (OQ4).
    if n >= 2 && !matches!(a.driver, Driver::Distance) {
        return true;
    }
    // Each live keyframe finite, the release points strictly ascending, AND each consecutive `at` SPAN finite.
    // The span check is fail-loud (§7): two finite but huge opposite-sign `at`s (≈ ±3e38) individually pass
    // `is_finite`, yet `at_k − at_{k-1}` OVERFLOWS to ±∞ ⇒ `du = span/L = ±∞` ⇒ `eval_segment` returns NaN into
    // the boundary table ⇒ NaN vertices the camera cull does not drop (a silent garble). Reject at the boundary.
    let live = &a.keyframes[..n];
    live.iter().enumerate().any(|(i, k)| {
        !k.at.is_finite()
            || !k.value.is_finite()
            || (i > 0 && (live[i - 1].at >= k.at || !(k.at - live[i - 1].at).is_finite()))
    })
}

/// True when an idle oscillator's numeric domain is bad (O9): non-finite amplitude/phase, or a period that is
/// non-finite or `≤ 0` (the `mod period` divide + a degenerate cycle). The `scale` single-channel + domain
/// rules are object-level (they need `obj.scale` / `obj.animate`), so they live inline in `validate_scenery`.
fn osc_bad(o: &Oscillation) -> bool {
    !o.amplitude.is_finite() || !o.phase.is_finite() || !o.period.is_finite() || o.period <= 0.0
}

/// A shape channel is malformed iff (O10, v1.6 — parse/caps already rejected at the decode boundary):
/// the `t` spec and the `x:"t"` bindings don't PAIR (either without the other — dead or dangling
/// config); the `ShapeParam` numerics are bad — `range` non-finite or `t0 ≥ t1`, `at` non-finite,
/// `over ≤ 0`/non-finite (each would poison `resolve_shape_t` into NaN, a silent garble — §7 fail-loud);
/// a shaped prop ALSO carries `animate`/`oscillate` (single-channel, OQ5 — one writer per value, incl.
/// the v1.7 keyframed animate); a binding's recorded variable SPELLING mismatches its declared source
/// (OQ4 strict: `t`-track ⇒ `t`, `position` ⇒ `s`; `x` is sourceless in v1 — the reserved coupling; a
/// constant expression records no spelling and binds to any source); or `f` is non-finite at any point
/// of the variable's per-source sampled span (OQ1: `t` exactly `[t0, t1]` at N = 257; `position` over
/// `[0, track_length]` at N = 1025 — the between-samples residual is documented + dev-asserted at emit).
fn shape_bad(shape: &SceneryShape, obj: &SceneryObject, track_length: f32) -> bool {
    const SHAPED: [PropKind; 3] = [PropKind::S, PropKind::Lateral, PropKind::ElevationM];
    // t ⊕ x:"t" pairing — a `t` spec with no consumer, or an `x:"t"` binding with no `t` spec.
    let uses_t = SHAPED
        .iter()
        .any(|&k| shape.get(k).is_some_and(|b| b.x == ShapeVar::T));
    if uses_t != shape.t.is_some() {
        return true;
    }
    // The t spec's numeric domain — guards resolve_shape_t's divide and the sample span below.
    if let Some(p) = &shape.t
        && (!p.range[0].is_finite()
            || !p.range[1].is_finite()
            || p.range[0] >= p.range[1]
            || !p.at.is_finite()
            || !p.over.is_finite()
            || p.over <= 0.0
            // A DISTANCE sweep's raw progress is construction-bounded: |position − s − at| ≤
            // track_length + |at| (both position and the anchor live on the track). Reject an `over`
            // so small the worst-case raw OVERFLOWS f32 — an infinite raw through the looped
            // `rem_euclid` wrap is NaN, a silent garbled card in release (§7; found by the
            // fail-loud review dimension). The time driver's clock is unbounded, so its residual is
            // handled at the wrap instead (resolve_shape_t saturates a non-finite wrap to t1).
            || (matches!(p.driver, Driver::Distance)
                && !((track_length + p.at.abs()) / p.over).is_finite()))
    {
        return true;
    }
    for kind in SHAPED {
        let Some(binding) = shape.get(kind) else {
            continue;
        };
        // single-channel: a shaped prop refuses its own spring AND its own LFO (OQ5).
        if obj.animate.as_ref().is_some_and(|a| a.get(kind).is_some())
            || obj
                .oscillate
                .as_ref()
                .is_some_and(|o| o.get(kind).is_some())
        {
            return true;
        }
        // strict source-matched spelling + the per-source sampled domain span.
        let (required, lo, hi, n) = match binding.x {
            // pairing was checked above, so `t` is Some for every T binding (the else is unreachable).
            ShapeVar::T => {
                let Some(p) = &shape.t else { return true };
                (VarSpelling::T, p.range[0], p.range[1], SHAPE_DOMAIN_SAMPLES)
            }
            ShapeVar::Position => (VarSpelling::S, 0.0, track_length, SHAPE_POSITION_SAMPLES),
        };
        if binding.program.spelling.is_some_and(|sp| sp != required) {
            return true;
        }
        if !expr::finite_over(&binding.program, lo, hi, n) {
            return true;
        }
    }
    false
}

/// Every codepoint in `text` has a glyph in the (id-sorted) font (T6). Binary-search — deterministic,
/// no HashMap iteration (§11). `glyphs` MUST already be sorted by id (validate_text sorts before this).
fn all_codepoints_present(text: &str, glyphs: &[GlyphRecord]) -> bool {
    text.chars()
        .all(|ch| glyphs.binary_search_by(|g| g.id.cmp(&(ch as u32))).is_ok())
}

/// A text shape channel is malformed iff (T8 — mirrors scenery O10; parse/caps already threw at the decode
/// boundary): the `t` spec and the `x:"t"` bindings don't PAIR; the `ShapeParam` numerics are bad; a shaped
/// prop ALSO carries `animate` (single-channel — text has no oscillate); a binding's recorded spelling
/// mismatches its source (t ⇒ `t`, position ⇒ `s`); or `f` is non-finite over the per-source sampled span.
fn text_shape_bad(shape: &TextShape, label: &RoadLabel, track_length: f32) -> bool {
    const SHAPED: [TextPropKind; 3] = [
        TextPropKind::S,
        TextPropKind::Lateral,
        TextPropKind::ElevationM,
    ];
    // t ⊕ x:"t" pairing — a `t` spec with no consumer, or an `x:"t"` binding with no `t` spec.
    let uses_t = SHAPED
        .iter()
        .any(|&k| shape.get(k).is_some_and(|b| b.x == ShapeVar::T));
    if uses_t != shape.t.is_some() {
        return true;
    }
    // The t spec's numeric domain — guards resolve_shape_t's divide + the sample span (the scenery check).
    if let Some(p) = &shape.t
        && (!p.range[0].is_finite()
            || !p.range[1].is_finite()
            || p.range[0] >= p.range[1]
            || !p.at.is_finite()
            || !p.over.is_finite()
            || p.over <= 0.0
            // text is DISTANCE-ONLY (§8) — the t-track's `time` driver is reserved; reject it fail-loud. The
            // distance raw is construction-bounded (|position − s − at| ≤ track_length + |at|); reject an
            // `over` so small the worst-case raw overflows f32 (an ∞ raw through the looped wrap ⇒ NaN, §7).
            || !matches!(p.driver, Driver::Distance)
            || !((track_length + p.at.abs()) / p.over).is_finite())
    {
        return true;
    }
    for kind in SHAPED {
        let Some(binding) = shape.get(kind) else {
            continue;
        };
        // single-channel: a shaped prop refuses its own spring (text has no oscillate channel).
        if label
            .animate
            .as_ref()
            .is_some_and(|a| a.get(kind).is_some())
        {
            return true;
        }
        // strict source-matched spelling + the per-source sampled domain span.
        let (required, lo, hi, n) = match binding.x {
            ShapeVar::T => {
                let Some(p) = &shape.t else { return true };
                (VarSpelling::T, p.range[0], p.range[1], SHAPE_DOMAIN_SAMPLES)
            }
            ShapeVar::Position => (VarSpelling::S, 0.0, track_length, SHAPE_POSITION_SAMPLES),
        };
        if binding.program.spelling.is_some_and(|sp| sp != required) {
            return true;
        }
        if !expr::finite_over(&binding.program, lo, hi, n) {
            return true;
        }
    }
    false
}

/// Validate the `text` config (T1–T8, table order — the FIRST failure returns, atomic, contract §5) and
/// SORT its glyphs by `id` (so layout / T6 binary-search, deterministic). A PURE fn of `(text,
/// track_length)` — the `cargo test` seam for the error model (§1: validation behind a pure fn). `pub`:
/// the `tests/` idiom, not a JS export.
pub fn validate_text(mut text: TextConfig, track_length: f32) -> Result<TextConfig, TextError> {
    let f = &text.font;
    // T1 — font dims: scaleW/scaleH/lineHeight > 0, base ≥ 0, finite.
    if f.scale_w.is_nan()
        || f.scale_h.is_nan()
        || f.line_height.is_nan()
        || f.base.is_nan()
        || f.scale_w <= 0.0
        || f.scale_h <= 0.0
        || f.line_height <= 0.0
        || f.base < 0.0
    {
        return Err(TextError::FontDims);
    }
    // T2 — each glyph rect: UVs in [0,1], a non-empty rect (u0 < u1, v0 < v1), non-negative size, finite.
    for g in &f.glyphs {
        let bad_uv = [g.u0, g.v0, g.u1, g.v1]
            .iter()
            .any(|&c| c.is_nan() || !(0.0..=1.0).contains(&c));
        if bad_uv
            || g.u0 >= g.u1
            || g.v0 >= g.v1
            || g.width.is_nan()
            || g.height.is_nan()
            || g.width < 0.0
            || g.height < 0.0
        {
            return Err(TextError::Glyph);
        }
    }
    // T3 — duplicate id (an earlier glyph with the same codepoint). O(n²) over the handful of glyphs.
    for (i, g) in f.glyphs.iter().enumerate() {
        if f.glyphs[..i].iter().any(|o| o.id == g.id) {
            return Err(TextError::DuplicateId);
        }
    }
    // Sort glyphs by id — layout + T6 binary-search this (deterministic; id is u32, a total order).
    text.font.glyphs.sort_by(|a, b| a.id.cmp(&b.id));

    // T4–T8 per label, table order (road-only, 1.1.0). The first failure returns (atomic, §5).
    for label in &text.labels {
        // T4 — heightM ≥ 0 (0 is legal: "starts hidden", the O5 scale precedent), color in [0,1].
        // text_layer.rs (`TextLayer::new`) no longer bakes glyph quads at `height_m` — a fixed canonical unit,
        // scaled by the RESOLVED heightM every frame — so 0 here is just an ordinary multiplier, same
        // as O5's scale: no division, no NaN trap, and (unlike the old ratio design) a 0-authored label
        // can still pop in once `animate.heightM` carries it away from 0.
        if label.height_m.is_nan() || label.height_m < 0.0 || color_bad(&label.color) {
            return Err(TextError::Label);
        }
        // T5 — s in [0, track_length], lateral / elevation finite.
        if label.s.is_nan()
            || label.s < 0.0
            || label.s > track_length
            || label.lateral.is_nan()
            || label.elevation_m.is_nan()
        {
            return Err(TextError::RoadS);
        }
        // T6 — every codepoint has a glyph.
        if !all_codepoints_present(&label.text, &text.font.glyphs) {
            return Err(TextError::Codepoint);
        }
        // T7 — each animated property's spring is well-formed (the scenery O8 helper `anim_bad`, reused) AND
        // **distance-driven** (§8 — text is distance-only in v1; a `time` driver is reserved, so reject it
        // fail-loud rather than silently treat it as distance at emit).
        if label.animate.as_ref().is_some_and(|anim| {
            TextPropKind::ALL
                .iter()
                .filter_map(|&k| anim.get(k).as_ref())
                .any(|spring| anim_bad(spring) || !matches!(spring.driver, Driver::Distance))
        }) {
            return Err(TextError::Anim);
        }
        // T8 — the shape channel's cross-field rules (spelling / single-channel / t-pairing / domain).
        if label
            .shape
            .as_ref()
            .is_some_and(|shape| text_shape_bad(shape, label, track_length))
        {
            return Err(TextError::Shape);
        }
    }
    // Sort by s — the scenery precedent (`scenery.objects.sort_by` above): the per-frame cull is then a
    // binary-search slice instead of a linear scan over every declared label. total_cmp is a total order
    // on f32 (NaN already rejected by T5), so the sort is deterministic.
    text.labels.sort_by(|a, b| a.s.total_cmp(&b.s));
    Ok(text)
}
