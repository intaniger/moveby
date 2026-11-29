//! Construction boundary — decode the live JS config object into the construction structs
//! (`EngineConfig` in contract.rs; each member's types beside its owner). The codec
//! leaf parallel to `polyline.rs`: js-sys only, the hand-rolled inverse of the (removed) serde derives,
//! so the shipped `.wasm` carries no serde deserializer (−30% release brotli; engineconfig-decoder.md). Not
//! native-testable (it reads a `JsValue`) — gated by `tests/decode_wasm_test.rs` under `wasm-pack test`.
//!
//! Conventions (OQ1-B, contract §5): a REQUIRED field absent or wrong-typed → `Err`; an OPTIONAL field
//! absent → its default; an unknown key → ignored. The error message is the offending JS KEY (a static
//! `&str` already held for the `Reflect::get` lookup) — no `format!`, no English prose in the `.wasm`
//! (the WASM-seam rule); the JS binding may prefix it. The config is build-time-baked + machine-generated,
//! so a structural error is an adapter bug, not untrusted runtime input ([[feedback-build-time-input-not-untrusted]]).

use crate::base::consts::{DASH_GAP_LENGTH, DASH_ON_LENGTH};
use crate::anim::schema::{
    Driver, KEYFRAMES_MAX, Keyframe, Oscillation, Preset, PropertyAnimation, SceneryAnimation,
    SceneryOscillation, SceneryShape, ShapeBinding, ShapeParam, ShapeVar, TextAnimation,
    TextShape, Waveform, DEFAULT_RESPONSE_DISTANCE, DEFAULT_RESPONSE_DURATION,
};
use crate::base::atlas::AtlasGrid;
use crate::base::expr;
use crate::contract::EngineConfig;
use crate::layers::field::schema::{FieldSpan, Side};
use crate::layers::scenery::schema::{SceneryConfig, SceneryObject, Sprite};
use crate::layers::text::schema::{FontConfig, GlyphRecord, RoadLabel, TextConfig};
use crate::route::schema::{DividerPattern, LaneSpan};
use js_sys::{Array, Reflect};
use wasm_bindgen::{JsCast, JsError, JsValue};

/// The boundary error: the failing JS key as a stable, prose-free `JsError` message (see the module doc).
fn err(key: &str) -> JsError {
    JsError::new(key)
}

/// A property of `obj`. `Reflect::get` errs only when `obj` is not object-coercible; a MISSING key on a
/// real object returns `undefined` — the typed getters below treat that as absent.
fn get(obj: &JsValue, key: &str) -> Result<JsValue, JsError> {
    Reflect::get(obj, &JsValue::from_str(key)).map_err(|_| err(key))
}

/// Absent = JS `undefined` or `null` — the "use the default" signal for an optional field.
fn absent(v: &JsValue) -> bool {
    v.is_undefined() || v.is_null()
}

// ── scalar getters (req = throw if absent/wrong-typed; opt = the default if absent) ──────────────────

fn req_f32(obj: &JsValue, key: &str) -> Result<f32, JsError> {
    Ok(get(obj, key)?.as_f64().ok_or_else(|| err(key))? as f32)
}

fn opt_f32(obj: &JsValue, key: &str, default: f32) -> Result<f32, JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(default)
    } else {
        Ok(v.as_f64().ok_or_else(|| err(key))? as f32)
    }
}

/// An optional `f32` whose absence is a meaningful `None` (FieldSpan::end), not a numeric default.
fn opt_f32_or_none(obj: &JsValue, key: &str) -> Result<Option<f32>, JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(None)
    } else {
        Ok(Some(v.as_f64().ok_or_else(|| err(key))? as f32))
    }
}

/// An optional `u16` whose absence is a meaningful `None` (FieldSpan::sprite — absent ⇒ FILE mode), not a
/// numeric default. The `opt_f32_or_none` integer twin.
fn opt_u16_or_none(obj: &JsValue, key: &str) -> Result<Option<u16>, JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(None)
    } else {
        Ok(Some(int_in_range(&v, key, u16::MAX as f64)? as u16))
    }
}

/// A JS number that must be a non-negative integer ≤ `max` (the u8/u16/u32 coercion serde gave for free).
fn int_in_range(v: &JsValue, key: &str, max: f64) -> Result<f64, JsError> {
    let n = v.as_f64().ok_or_else(|| err(key))?;
    if n.is_finite() && n >= 0.0 && n <= max && n.fract() == 0.0 {
        Ok(n)
    } else {
        Err(err(key))
    }
}

fn req_u32(obj: &JsValue, key: &str) -> Result<u32, JsError> {
    Ok(int_in_range(&get(obj, key)?, key, u32::MAX as f64)? as u32)
}

fn opt_u32(obj: &JsValue, key: &str, default: u32) -> Result<u32, JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(default)
    } else {
        Ok(int_in_range(&v, key, u32::MAX as f64)? as u32)
    }
}

fn req_u16(obj: &JsValue, key: &str) -> Result<u16, JsError> {
    Ok(int_in_range(&get(obj, key)?, key, u16::MAX as f64)? as u16)
}

fn req_string(obj: &JsValue, key: &str) -> Result<String, JsError> {
    get(obj, key)?.as_string().ok_or_else(|| err(key))
}

/// An optional bool (`shape.t.loop`): absent ⇒ the default; present-non-boolean throws.
fn opt_bool(obj: &JsValue, key: &str, default: bool) -> Result<bool, JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(default)
    } else {
        v.as_bool().ok_or_else(|| err(key))
    }
}

/// An optional string (EngineConfig::elevation): absent ⇒ `None`.
fn opt_string(obj: &JsValue, key: &str) -> Result<Option<String>, JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(None)
    } else {
        Ok(Some(v.as_string().ok_or_else(|| err(key))?))
    }
}

/// `side` (the numeric `Side` enum) → `Side` via `TryFrom<u8>` (rejects out-of-range, contract §5).
fn req_side(obj: &JsValue, key: &str) -> Result<Side, JsError> {
    let n = int_in_range(&get(obj, key)?, key, u8::MAX as f64)? as u8;
    Side::try_from(n).map_err(|_| err(key))
}

/// `dividerPattern` (the numeric `DividerPattern` enum) → `DividerPattern` via `TryFrom<u8>` (rejects
/// out-of-range, contract §5). OPTIONAL — absent ⇒ the default `Dashed` (the v1 divider; lane-divider-type.md).
fn opt_divider_pattern(obj: &JsValue, key: &str) -> Result<DividerPattern, JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(DividerPattern::Dashed)
    } else {
        let n = int_in_range(&v, key, u8::MAX as f64)? as u8;
        DividerPattern::try_from(n).map_err(|_| err(key))
    }
}

/// `driver` (the `AnimationDriver` string) → `Driver`. OPTIONAL — absent ⇒ `Distance`. An unknown string
/// throws at the boundary with the key (the `TextLabel` anchor / `Side` precedent — an enum's validity IS
/// its type, no §5 domain-error row; scenery-object-animation.md §5 note).
fn opt_driver(obj: &JsValue, key: &str) -> Result<Driver, JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(Driver::Distance)
    } else {
        match v.as_string().ok_or_else(|| err(key))?.as_str() {
            "distance" => Ok(Driver::Distance),
            "time" => Ok(Driver::Time),
            _ => Err(err(key)),
        }
    }
}

/// `preset` (the `SpringPreset` string) → `Preset`. OPTIONAL — absent ⇒ `Gentle`. Unknown ⇒ throw with the
/// key (the `opt_driver` twin).
fn opt_preset(obj: &JsValue, key: &str) -> Result<Preset, JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(Preset::Gentle)
    } else {
        match v.as_string().ok_or_else(|| err(key))?.as_str() {
            "gentle" => Ok(Preset::Gentle),
            "wobbly" => Ok(Preset::Wobbly),
            "stiff" => Ok(Preset::Stiff),
            "noWobble" => Ok(Preset::NoWobble),
            _ => Err(err(key)),
        }
    }
}

/// `waveform` (the `Waveform` string) → `Waveform`. OPTIONAL — absent ⇒ `Sine`. Unknown ⇒ throw with the key
/// (the `opt_preset` twin; scenery-idle-oscillation OQ3 — only the two seamless shapes).
fn opt_waveform(obj: &JsValue, key: &str) -> Result<Waveform, JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(Waveform::Sine)
    } else {
        match v.as_string().ok_or_else(|| err(key))?.as_str() {
            "sine" => Ok(Waveform::Sine),
            "triangle" => Ok(Waveform::Triangle),
            _ => Err(err(key)),
        }
    }
}

// ── object / array getters ──────────────────────────────────────────────────────────────────────────

/// A required nested object (a sub-struct's JS object). Absent / non-object throws.
fn req_object(obj: &JsValue, key: &str) -> Result<JsValue, JsError> {
    let v = get(obj, key)?;
    if v.is_object() { Ok(v) } else { Err(err(key)) }
}

/// An optional nested object (scenery / text / fall): absent ⇒ `None`; present-non-object throws.
fn opt_object(obj: &JsValue, key: &str) -> Result<Option<JsValue>, JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(None)
    } else if v.is_object() {
        Ok(Some(v))
    } else {
        Err(err(key))
    }
}

/// A required JS array (FontConfig::glyphs, TextConfig::labels, the fixed `f32` arrays).
fn req_array(obj: &JsValue, key: &str) -> Result<Array, JsError> {
    get(obj, key)?.dyn_into::<Array>().map_err(|_| err(key))
}

/// An optional JS array (the `default Vec<_>` fields): absent ⇒ an empty array ⇒ an empty Vec.
fn opt_array(obj: &JsValue, key: &str) -> Result<Array, JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(Array::new())
    } else {
        v.dyn_into::<Array>().map_err(|_| err(key))
    }
}

/// A fixed-length `f32` array (`worldSize` [2], `color` [3]). Wrong length / non-number element throws.
fn f32_array<const N: usize>(obj: &JsValue, key: &str) -> Result<[f32; N], JsError> {
    let arr = req_array(obj, key)?;
    if arr.length() != N as u32 {
        return Err(err(key));
    }
    let mut out = [0.0f32; N];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = arr.get(i as u32).as_f64().ok_or_else(|| err(key))? as f32;
    }
    Ok(out)
}

/// An OPTIONAL fixed-length `f32` array (`dividerColor` [3]): absent ⇒ `default`; present-but-wrong-length /
/// non-number throws. The `f32_array` opt-with-default twin (the `rotationDeg` precedent, for a vector field).
fn opt_f32_array<const N: usize>(
    obj: &JsValue,
    key: &str,
    default: [f32; N],
) -> Result<[f32; N], JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(default)
    } else {
        f32_array::<N>(obj, key)
    }
}

/// A fixed-length `u32` array — each element a non-negative integer ≤ `u32::MAX` (`int_in_range`). The
/// `f32_array` integer twin. Wrong length / non-integer element throws.
fn u32_array<const N: usize>(obj: &JsValue, key: &str) -> Result<[u32; N], JsError> {
    let arr = req_array(obj, key)?;
    if arr.length() != N as u32 {
        return Err(err(key));
    }
    let mut out = [0u32; N];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = int_in_range(&arr.get(i as u32), key, u32::MAX as f64)? as u32;
    }
    Ok(out)
}

/// An OPTIONAL fixed-length `u32` array (`cellSpan` [2]): absent ⇒ `default`; present-but-wrong-length /
/// non-integer throws. The `opt_f32_array` integer twin (the `cellSpan` default `[1, 1]` precedent).
fn opt_u32_array<const N: usize>(
    obj: &JsValue,
    key: &str,
    default: [u32; N],
) -> Result<[u32; N], JsError> {
    let v = get(obj, key)?;
    if absent(&v) {
        Ok(default)
    } else {
        u32_array::<N>(obj, key)
    }
}

/// Decode each element of `arr` through a struct's `decode`, short-circuiting on the first `Err`.
fn decode_each<T>(
    arr: &Array,
    decode: impl Fn(&JsValue) -> Result<T, JsError>,
) -> Result<Vec<T>, JsError> {
    (0..arr.length()).map(|i| decode(&arr.get(i))).collect()
}

// ── per-struct decoders (the inverse of the construction shape; camelCase JS keys) ──────────────────

impl AtlasGrid {
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        Ok(AtlasGrid {
            cols: req_u32(v, "cols")?,
            rows: req_u32(v, "rows")?,
            px_width: req_u32(v, "pxWidth")?,
            px_height: req_u32(v, "pxHeight")?,
        })
    }
}

impl Sprite {
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        Ok(Sprite {
            sprite: req_u16(v, "sprite")?,
            world_size: f32_array::<2>(v, "worldSize")?,
            cell_span: opt_u32_array::<2>(v, "cellSpan", [1, 1])?,
        })
    }
}

impl Keyframe {
    /// Decode one `{at, value}` keyframe (scenery-animation-keyframes) — both required. Numeric domain
    /// (finite, strictly-ascending `at`, `n ≤ K_max`) is the O8 validator's job (the §5 split).
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        Ok(Keyframe {
            at: req_f32(v, "at")?,
            value: req_f32(v, "value")?,
        })
    }
}

impl PropertyAnimation {
    /// Decode one property's animation spec. The TS `SpringConfig` (`preset` / `responseDistance` /
    /// `responseDuration`) is FLATTENED onto the Rust struct (contract §4) — read the nested JS `config`
    /// object inline; absent ⇒ all defaults (Gentle / 15 m / 1.0 s).
    ///
    /// Two authoring shapes (scenery-animation-keyframes OQ2), both lowered to the SAME keyframe chain:
    /// - **new** `{from, keyframes:[{at,value}]}` — decoded directly into the chain (`1..=K_max` frames);
    /// - **legacy** `{from, to, at?}` (no `keyframes`) — **desugared** to the `n = 1` chain `[{at, to}]`,
    ///   byte-identical to the v1 two-state. `at` keeps its DRIVER-DEPENDENT default (distance ⇒
    ///   −responseDistance, settling ≈ at the object; time ⇒ 0, arm on reaching it).
    ///
    /// The JS array length is checked BEFORE decoding its elements, so a hostile config cannot allocate an
    /// unbounded `Vec` (the `scenery-repeat-primitive` proven-bound discipline; the fixed array caps it too).
    /// Unused slots `[n..]` stay canonically zeroed (`PartialEq`); `boundaries` are filled later
    /// in `SceneryLayer::new`.
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        let cfg = opt_object(v, "config")?;
        let cfg = cfg.as_ref();
        let (preset, response_distance, response_duration) = match cfg {
            Some(c) => (
                opt_preset(c, "preset")?,
                opt_f32(c, "responseDistance", DEFAULT_RESPONSE_DISTANCE)?,
                opt_f32(c, "responseDuration", DEFAULT_RESPONSE_DURATION)?,
            ),
            None => (
                Preset::Gentle,
                DEFAULT_RESPONSE_DISTANCE,
                DEFAULT_RESPONSE_DURATION,
            ),
        };
        let driver = opt_driver(v, "driver")?;
        let from = req_f32(v, "from")?;

        let mut keyframes = [Keyframe {
            at: 0.0,
            value: 0.0,
        }; KEYFRAMES_MAX];
        let arr = opt_array(v, "keyframes")?;
        let n = if arr.length() == 0 {
            // legacy desugar: {from, to, at?} → the single keyframe {at_resolved, to}.
            let at_default = match driver {
                Driver::Distance => -response_distance,
                Driver::Time => 0.0,
            };
            keyframes[0] = Keyframe {
                at: opt_f32_or_none(v, "at")?.unwrap_or(at_default),
                value: req_f32(v, "to")?,
            };
            1u8
        } else {
            // BOUND the chain BEFORE allocating (a hostile array can't unbounded-alloc): reject `> K_max` up
            // front, then decode the ≤ K_max frames into the fixed slots. Emptiness / ordering ⇒ O8.
            if arr.length() as usize > KEYFRAMES_MAX {
                return Err(err("keyframes"));
            }
            for (slot, kf) in keyframes
                .iter_mut()
                .zip(decode_each(&arr, Keyframe::decode)?)
            {
                *slot = kf;
            }
            arr.length() as u8
        };

        Ok(PropertyAnimation {
            driver,
            from,
            keyframes,
            n,
            preset,
            response_distance,
            response_duration,
            boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
        })
    }
}

impl SceneryAnimation {
    /// Decode the per-property bundle: each of the 7 slots is an optional nested `PropertyAnimation`
    /// (the `fall` `Option<Nested>` template). An absent slot ⇒ `None` ⇒ that property stays constant.
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        let prop = |key: &str| -> Result<Option<PropertyAnimation>, JsError> {
            opt_object(v, key)?
                .as_ref()
                .map(PropertyAnimation::decode)
                .transpose()
        };
        Ok(SceneryAnimation {
            rotation_deg: prop("rotationDeg")?,
            pitch_deg: prop("pitchDeg")?,
            roll_deg: prop("rollDeg")?,
            scale: prop("scale")?,
            lateral: prop("lateral")?,
            elevation_m: prop("elevationM")?,
            s: prop("s")?,
        })
    }
}

impl Oscillation {
    /// Decode one property's idle-oscillator. `waveform` defaults to `Sine`, `phase` to 0 s; `amplitude` and
    /// `period` are required. Numeric domain (finite, `period > 0`) is the O9 validator's job (the §5 split).
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        Ok(Oscillation {
            waveform: opt_waveform(v, "waveform")?,
            amplitude: req_f32(v, "amplitude")?,
            period: req_f32(v, "period")?,
            phase: opt_f32(v, "phase", 0.0)?,
        })
    }
}

impl SceneryOscillation {
    /// Decode the per-property LFO bundle: SIX optional slots (no `s` — not oscillatable, OQ5; an `s` key in
    /// the JS is simply ignored, like any unknown key). The `SceneryAnimation::decode` twin.
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        let osc = |key: &str| -> Result<Option<Oscillation>, JsError> {
            opt_object(v, key)?
                .as_ref()
                .map(Oscillation::decode)
                .transpose()
        };
        Ok(SceneryOscillation {
            rotation_deg: osc("rotationDeg")?,
            pitch_deg: osc("pitchDeg")?,
            roll_deg: osc("rollDeg")?,
            scale: osc("scale")?,
            lateral: osc("lateral")?,
            elevation_m: osc("elevationM")?,
        })
    }
}

/// v1.6 shape — decode one `{x, expr}` binding. `x` is a required source string ("t" | "position";
/// unknown throws — the `Driver`/anchor type-validity precedent). `expr` is COMPILED HERE at the
/// boundary by the hand-rolled `expr.rs`, so the string never enters the engine: a parse/caps/mixed-
/// spelling failure throws with the `expr` key — the bounded-config guard before any engine state
/// exists (the O8 `> 8`-keyframes precedent). The cross-field rules (spelling-vs-source, single-channel,
/// `t` pairing, domain sampling) are O10's, downstream in `validate_scenery`.
impl ShapeBinding {
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        let x = match req_string(v, "x")?.as_str() {
            "t" => ShapeVar::T,
            "position" => ShapeVar::Position,
            _ => return Err(err("x")),
        };
        let program = expr::parse(&req_string(v, "expr")?).map_err(|_| err("expr"))?;
        Ok(ShapeBinding { x, program })
    }
}

impl ShapeParam {
    /// Decode the shared `t` track: required `range` [2] + `over`; optional `driver` (Distance),
    /// `at` (0), `loop` (false — the Rust field is `looped`, `loop` being a keyword). Numeric domain
    /// (finite range / t0 < t1 / finite at / over > 0) is the O10 validator's job (the §5 split).
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        Ok(ShapeParam {
            range: f32_array::<2>(v, "range")?,
            driver: opt_driver(v, "driver")?,
            at: opt_f32(v, "at", 0.0)?,
            over: req_f32(v, "over")?,
            looped: opt_bool(v, "loop", false)?,
        })
    }
}

impl SceneryShape {
    /// Decode the shape channel: the optional shared `t` spec + the three optional positional bindings
    /// (the `SceneryOscillation` bundle twin).
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        let binding = |key: &str| -> Result<Option<ShapeBinding>, JsError> {
            opt_object(v, key)?
                .as_ref()
                .map(ShapeBinding::decode)
                .transpose()
        };
        Ok(SceneryShape {
            t: opt_object(v, "t")?
                .as_ref()
                .map(ShapeParam::decode)
                .transpose()?,
            s: binding("s")?,
            lateral: binding("lateral")?,
            elevation_m: binding("elevationM")?,
        })
    }
}

impl SceneryObject {
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        Ok(SceneryObject {
            s: req_f32(v, "s")?,
            lateral: req_f32(v, "lateral")?,
            sprite: req_u16(v, "sprite")?,
            elevation_m: opt_f32(v, "elevationM", 0.0)?,
            scale: opt_f32(v, "scale", 1.0)?,
            rotation_deg: opt_f32(v, "rotationDeg", 0.0)?,
            pitch_deg: opt_f32(v, "pitchDeg", 0.0)?,
            roll_deg: opt_f32(v, "rollDeg", 0.0)?,
            // The pivot the rotation turns about (CSS transform-origin); absent ⇒ [0.5, 0] = foot-center =
            // byte-identical (the cellSpan/dividerColor opt-array-with-non-zero-default twin). Range O11.
            rotation_origin: opt_f32_array::<2>(v, "rotationOrigin", [0.5, 0.0])?,
            animate: opt_object(v, "animate")?
                .as_ref()
                .map(SceneryAnimation::decode)
                .transpose()?,
            oscillate: opt_object(v, "oscillate")?
                .as_ref()
                .map(SceneryOscillation::decode)
                .transpose()?,
            shape: opt_object(v, "shape")?
                .as_ref()
                .map(SceneryShape::decode)
                .transpose()?,
        })
    }
}

impl SceneryConfig {
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        Ok(SceneryConfig {
            atlas: AtlasGrid::decode(&req_object(v, "atlas")?)?,
            sprites: decode_each(&opt_array(v, "sprites")?, Sprite::decode)?,
            objects: decode_each(&opt_array(v, "objects")?, SceneryObject::decode)?,
            // lib-world-objects: the placed path's static data arrives via the track's SCENERY
            // section v2 (`config_wire`), not the studio JS-object path — empty here.
            assets: Vec::new(),
            placed: Vec::new(),
        })
    }
}

impl FieldSpan {
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        Ok(FieldSpan {
            start: req_f32(v, "start")?,
            end: opt_f32_or_none(v, "end")?,
            side: req_side(v, "side")?,
            texture_id: opt_u32(v, "textureId", 0)?,
            sprite: opt_u16_or_none(v, "sprite")?,
            cell_span: opt_u32_array::<2>(v, "cellSpan", [1, 1])?,
        })
    }
}

impl LaneSpan {
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        Ok(LaneSpan {
            start: req_f32(v, "start")?,
            end: req_f32(v, "end")?,
            lane_count: req_u32(v, "laneCount")?,
            // v1.1 style — each OPTIONAL (the rotationDeg opt-with-default precedent, NOT req_*):
            divider_pattern: opt_divider_pattern(v, "dividerPattern")?, // absent ⇒ Dashed
            divider_color: opt_f32_array::<3>(v, "dividerColor", [1.0, 1.0, 1.0])?, // absent ⇒ white
            dash_on: opt_f32(v, "dashOn", DASH_ON_LENGTH)?,                         // absent ⇒ 3.0
            dash_gap: opt_f32(v, "dashGap", DASH_GAP_LENGTH)?,                      // absent ⇒ 9.0
        })
    }
}

impl GlyphRecord {
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        Ok(GlyphRecord {
            id: req_u32(v, "id")?,
            u0: req_f32(v, "u0")?,
            v0: req_f32(v, "v0")?,
            u1: req_f32(v, "u1")?,
            v1: req_f32(v, "v1")?,
            xoffset: req_f32(v, "xoffset")?,
            yoffset: req_f32(v, "yoffset")?,
            width: req_f32(v, "width")?,
            height: req_f32(v, "height")?,
            xadvance: req_f32(v, "xadvance")?,
        })
    }
}

impl FontConfig {
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        Ok(FontConfig {
            scale_w: req_f32(v, "scaleW")?,
            scale_h: req_f32(v, "scaleH")?,
            line_height: req_f32(v, "lineHeight")?,
            base: req_f32(v, "base")?,
            glyphs: decode_each(&req_array(v, "glyphs")?, GlyphRecord::decode)?,
        })
    }
}

impl TextAnimation {
    /// Decode the per-property bundle: 4 optional nested `PropertyAnimation` slots (the `SceneryAnimation::decode`
    /// twin, restricted to heightM/lateral/elevationM/s). An absent slot ⇒ `None` ⇒ that property stays constant.
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        let prop = |key: &str| -> Result<Option<PropertyAnimation>, JsError> {
            opt_object(v, key)?
                .as_ref()
                .map(PropertyAnimation::decode)
                .transpose()
        };
        Ok(TextAnimation {
            height_m: prop("heightM")?,
            lateral: prop("lateral")?,
            elevation_m: prop("elevationM")?,
            s: prop("s")?,
        })
    }
}

impl TextShape {
    /// Decode the shape channel: the optional shared `t` spec + the three optional positional bindings (the
    /// `SceneryShape::decode` twin). Each `expr` is COMPILED here at the boundary (`ShapeBinding::decode`).
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        let binding = |key: &str| -> Result<Option<ShapeBinding>, JsError> {
            opt_object(v, key)?
                .as_ref()
                .map(ShapeBinding::decode)
                .transpose()
        };
        Ok(TextShape {
            t: opt_object(v, "t")?
                .as_ref()
                .map(ShapeParam::decode)
                .transpose()?,
            s: binding("s")?,
            lateral: binding("lateral")?,
            elevation_m: binding("elevationM")?,
        })
    }
}

impl RoadLabel {
    /// The road-anchored label (engine-text.v1 §4, 1.1.0 road-only). Camelcase fields decoded directly — no
    /// `anchor` tag (the union collapsed; the camera anchor + `fall` were removed). A missing required field
    /// throws; `elevationM` defaults to 0. Optional `animate`/`shape` (§8) decode like scenery's.
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        Ok(RoadLabel {
            s: req_f32(v, "s")?,
            lateral: req_f32(v, "lateral")?,
            elevation_m: opt_f32(v, "elevationM", 0.0)?,
            height_m: req_f32(v, "heightM")?,
            color: f32_array::<3>(v, "color")?,
            text: req_string(v, "text")?,
            animate: opt_object(v, "animate")?
                .as_ref()
                .map(TextAnimation::decode)
                .transpose()?,
            shape: opt_object(v, "shape")?
                .as_ref()
                .map(TextShape::decode)
                .transpose()?,
        })
    }
}

impl TextConfig {
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        Ok(TextConfig {
            font: FontConfig::decode(&req_object(v, "font")?)?,
            labels: decode_each(&req_array(v, "labels")?, RoadLabel::decode)?,
            // lib-world-objects: placed labels arrive via the track's TEXT section v2
            // (`config_wire`), not the studio JS-object path — empty here.
            placed: Vec::new(),
        })
    }
}

impl EngineConfig {
    /// Decode the JS config object into the construction config (the boundary `new` threads into
    /// `from_parts`). `pub`: the `tests/` round-trip asserts a decoded value `==` a hand-built one (it is
    /// not `#[wasm_bindgen]`, so it stays off the JS `.d.ts`).
    pub fn decode(config: &JsValue) -> Result<Self, JsError> {
        if !config.is_object() {
            return Err(err("config"));
        }
        Ok(EngineConfig {
            polyline: req_string(config, "polyline")?,
            elevation: opt_string(config, "elevation")?,
            fields: decode_each(&opt_array(config, "fields")?, FieldSpan::decode)?,
            // v1.2 (field-owned atlas) — a SEPARATE grid from `scenery.atlas` (reuses the same
            // `AtlasGrid::decode`, just under its own top-level `fieldsAtlas` key).
            fields_atlas: opt_object(config, "fieldsAtlas")?
                .as_ref()
                .map(AtlasGrid::decode)
                .transpose()?,
            lane_spans: decode_each(&opt_array(config, "laneSpans")?, LaneSpan::decode)?,
            scenery: opt_object(config, "scenery")?
                .as_ref()
                .map(SceneryConfig::decode)
                .transpose()?,
            text: opt_object(config, "text")?
                .as_ref()
                .map(TextConfig::decode)
                .transpose()?,
        })
    }
}
