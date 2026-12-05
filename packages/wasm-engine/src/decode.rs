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
use crate::base::atlas::AtlasGrid;
use crate::contract::EngineConfig;
use crate::layers::field::schema::{FieldSpan, Side};
use crate::layers::scenery::schema::{SceneryConfig, SceneryObject, Sprite};
use crate::layers::text::schema::{FontConfig, GlyphRecord, RoadLabel, TextConfig};
use crate::route::schema::{DividerPattern, LaneSpan, RouteInput};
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

// ── object / array getters ──────────────────────────────────────────────────────────────────────────

/// True when one of `keys` holds a value (not `undefined`, not `null`).
fn any_present(obj: &JsValue, keys: &[&str]) -> Result<bool, JsError> {
    for key in keys {
        if !absent(&get(obj, key)?) {
            return Ok(true);
        }
    }
    Ok(false)
}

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

impl SceneryObject {
    /// An `animate`, `oscillate` or `shape` key is refused with `SCENERY_ANIM`: a config that holds
    /// animation fails loud, never loads without it (lib-retire-animation).
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        if any_present(v, &["animate", "oscillate", "shape"])? {
            return Err(JsError::new("SCENERY_ANIM"));
        }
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

impl RoadLabel {
    /// The road-anchored label (engine-text.v1 §4, 1.1.0 road-only). Camelcase fields decoded directly — no
    /// `anchor` tag (the union collapsed; the camera anchor + `fall` were removed). A missing required field
    /// throws; `elevationM` defaults to 0. An `animate` or `shape` key is refused with `TEXT_ANIM`: a
    /// config that holds animation fails loud, never loads without it (lib-retire-animation).
    fn decode(v: &JsValue) -> Result<Self, JsError> {
        if any_present(v, &["animate", "shape"])? {
            return Err(JsError::new("TEXT_ANIM"));
        }
        Ok(RoadLabel {
            s: req_f32(v, "s")?,
            lateral: req_f32(v, "lateral")?,
            elevation_m: opt_f32(v, "elevationM", 0.0)?,
            height_m: req_f32(v, "heightM")?,
            color: f32_array::<3>(v, "color")?,
            text: req_string(v, "text")?,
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
            // The JS object's keys stay `polyline` and `elevation` (the studio's form).
            route: RouteInput::Polyline {
                encoded: req_string(config, "polyline")?,
                elevation: opt_string(config, "elevation")?,
            },
            fields: decode_each(&opt_array(config, "fields")?, FieldSpan::decode)?,
            // v1.2 (field-owned atlas) — a SEPARATE grid from `scenery.atlas` (reuses the same
            // `AtlasGrid::decode`, just under its own top-level `fieldsAtlas` key).
            fields_atlas: opt_object(config, "fieldsAtlas")?
                .as_ref()
                .map(AtlasGrid::decode)
                .transpose()?,
            lane_spans: decode_each(&opt_array(config, "laneSpans")?, LaneSpan::decode)?,
            // The JS-object path carries no view distance: the studio track has no road file, so
            // the page's value (or the default) applies (view-distance.md's non-goal).
            view_distance: None,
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
