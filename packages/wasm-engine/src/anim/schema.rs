//! ANIM schema — the shared animation contract (engine-scenery-objects.v1.3 + engine-text.v1
//! §8): the spring chains, the idle oscillators, the shape bindings, the per-property bundles
//! and the `anim_bad` rule that both validators reuse (OQ5: the animation owner owns its
//! types). The closed-form evaluator is `anim/spring.rs`; the shared codecs are `anim/wire.rs`.

use crate::base::expr::ExprProgram;

// ── Scenery animation (engine-scenery-objects.v1.3, scenery-object-animation.md) ─────────────────────
//
// A declarative two-state damped spring per geometric property. These are the DECODED config types (plain
// data, the `tests/` idiom — `pub` fields); the closed-form evaluator that turns a spec + a driving
// variable into a value is isolated in `anim/spring.rs`. `SceneryObject::animate` carries the
// per-property `SceneryAnimation` bundle (+ decode / O8).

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

/// The settle scale's default, in metres (the `distance` driver). The ONE home of the number: `decode.rs`
/// (an absent `config.responseDistance`) and `anim/wire.rs` (the elided-when-default wire field) both read
/// it, so the two cannot drift — a drift silently corrupts the spring feel.
pub const DEFAULT_RESPONSE_DISTANCE: f32 = 15.0;
/// The settle scale's default, in seconds (the `time` driver). The `DEFAULT_RESPONSE_DISTANCE` twin.
pub const DEFAULT_RESPONSE_DURATION: f32 = 1.0;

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

/// A `PropertyAnimation` is malformed iff (O8, scenery-animation-keyframes): the keyframe count `n` is out of
/// `1..=KEYFRAMES_MAX`; `from` or either response scale is non-finite (the response scales ALSO reject ≤ 0 —
/// deliberately NOT the O5 `x.is_nan() || x <= 0.0` copy, which silently passes `+∞`); any LIVE keyframe's
/// `at`/`value` is non-finite; the live `at`s are not STRICTLY ascending (a well-defined step target needs a
/// strict order — equal `at`s would make a zero-width segment); or a MULTI-keyframe chain (`n ≥ 2`) is not
/// distance-driven (time-driver keyframes are reserved, OQ4). Unknown `preset`/`driver` was rejected at decode
/// (the `Side`/`anchor` type-validity precedent, §5 note), so O8 is the numeric-/shape-domain check only.
pub(crate) fn anim_bad(a: &PropertyAnimation) -> bool {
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

