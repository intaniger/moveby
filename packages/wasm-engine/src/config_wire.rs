//! The bespoke binary `EngineConfig` wire codec `X2` (engine-config-wire.md) — a pure `encode`/`decode`
//! pair behind a native `cargo test` seam (Core Principle 1 / PRINCIPLES §8), no `JsValue` in the path.
//! `Engine::from_config_bytes` (P2) wraps `decode`; the studio `encodeConfigX2` (P3) is its byte-exact
//! TS twin (the `elevation.ts` ↔ `decode_elevation` tradition). Zero third-party deps (Core Principle 1).
//!
//! The lever (research `engineconfig-raw-wire-encoding-20260705.md`): **schema-positional** layout drops
//! the field-name keys (51 % of the JSON object bytes), and each scalar is a **fixed-point varint**
//! (the `polyline`/`elevation` idiom — quantize → zig-zag → 8-bit LEB128, sharing `varint::zigzag`),
//! with a 1-byte presence header eliding defaults + absent blocks. Measured 1,181 B (−88 %) on the
//! showcase route, round-trip-proven.
//!
//! LOSSY-BUT-BOUNDED (the correctness contract, Core Principle 2): a scalar quantizes to
//! `q(v) = round(v·S)/S`, so `|v − q(v)| ≤ ½·grain`, ABSOLUTE and input-independent. Grains: metre → cm
//! (×100), degree → 0.1° (×10), second → 0.01 s (×100), lane colour → 8-bit (×255). `scale` stays
//! `float32` — its 6-order sky-drop-sentinel range (`0.00001…10`) defeats a cm grid. Empirically lossless
//! on ≤ 2-decimal authored data, and ~100× finer than the track's own wire (`polyline` 1.1 m).
//!
//! FAIL-LOUD at the boundary (Core Principle 3 / PRINCIPLES §7): the decoded blob may be UNTRUSTED (a
//! fetched config, unlike the build-baked polyline strings), so every byte fault surfaces as a `WireError`
//! with a short STABLE code — never a panic, never an empty-as-success render. The reader bounds every
//! read against the buffer, caps every varint (`varint.rs`), and re-proves a decoded shape program is
//! stack-safe (`expr::validate_program`) so `eval_expr` can't underflow-panic per frame on a hostile blob.
//!
//! WIRE-vs-STRUCT NOTE (P1 design fold, engine-config-wire board row). The Rust `PropertyAnimation` is
//! ALWAYS a desugared keyframe chain (`decode.rs`: legacy `{from,to,at}` → the `n = 1` chain), so the wire
//! carries the chain form uniformly — there is no legacy/keyframe wire distinction to reconstruct. And
//! `ShapeBinding` holds a COMPILED `ExprProgram`, not the source string ("the string never lives in the
//! engine", `expr.rs`), so the wire carries the compiled program (opcodes + `Push` f32 + `spelling`;
//! `depth` is re-derived, so a hostile blob can't assert a false one). The P3 twin must reproduce these
//! opcodes (port the ~200-line compiler, or a WASM `compile_expr` export) — deferred to P3.
//!
//! TEXT (v2, engine-text-wire): `TextConfig` = `FontConfig` (glyph table) + `Vec<RoadLabel>`, lifting
//! `W4`. The glyph UV rect is PX-DERIVE, not quantized like everything else here — atlas-px `x,y` ride
//! as `u8`, and `u0,v0,u1,v1` are recomputed at decode via `{x,y,x+width,y+height}/scale`. This is
//! BYTE-EXACT (not merely bounded), because a POT (power-of-two) `scaleW`/`scaleH` divides/multiplies an
//! f32 with NO mantissa rounding — `encode` proves this per font (`is_pot_scale`) and per glyph (an
//! integer, in-range `x,y`, and — the byte-identity closer — that the stored `u1`/`v1` is EXACTLY what
//! the derive formula reconstructs), refusing fail-loud (`W7`, `GlyphMetric`) rather than silently
//! drifting when a font doesn't fit the scheme. Everything else on a label (`s`/`lateral`/`elevationM`/
//! `heightM`, the animation channel) is the SAME lossy-but-bounded metre grain as scenery, reusing its
//! leaf codecs (`write_prop_anim`/`write_program`) behind a `TextPropKind`-iterating wrapper.
//!
//! FIELDS (v1.1, config-wire-fields): the `fields` section is ATLAS-CELL-only (OQ2) — a FILE-mode span
//! (`sprite: None`) fail-loud-rejects the WHOLE list (`W5`, narrowed from "any non-empty `fields`");
//! there is no mode bit on the wire, `sprite` is unconditionally present, `texture_id` never crosses
//! the seam. Author order is preserved (the `lane_spans` precedent — `start` is plain `qm`, not a Δ
//! from a sorted previous entry); `resolve_and_validate_fields` re-sorts downstream regardless.

use crate::contract::{
    AtlasGrid, DividerPattern, Driver, EngineConfig, FieldSpan, FontConfig, GlyphRecord,
    KEYFRAMES_MAX, Keyframe, LaneSpan, Oscillation, Preset, PropKind, PropertyAnimation, RoadLabel,
    SceneryAnimation, SceneryConfig, SceneryObject, SceneryOscillation, SceneryShape, ShapeBinding,
    ShapeParam, ShapeVar, Side, Sprite, TextAnimation, TextConfig, TextPropKind, TextShape,
    Waveform,
};
use crate::expr::{self, ExprProgram, Instr, VarSpelling};
use crate::varint::{read_svarint, read_uvarint, write_svarint, write_uvarint};
// `wasm_bindgen` is reached ONLY by the studio-only `encode_config_bytes` export below; gate the import
// with it so the lean `dist-core` flavor has no unused-import warning (engine-build-flavors RFC).
#[cfg(feature = "studio")]
use wasm_bindgen::prelude::*;

/// The wire format version (OQ5) — a leading byte, bumped on any incompatible layout change; `decode`
/// rejects a mismatch fail-loud (`WireError::Version`) so an old engine never mis-reads a new blob.
///
/// v2 (2026-07-06, engine-text-wire): added the `text` section (font + road labels), lifting `W4`.
/// First-lands-owns-bump (engine-text-wire OQ4 / config-wire-fields OQ1 — one shared version, not
/// two): `config-wire-fields` builds its `fields` section on THIS version when it lands, no 2nd bump.
///
/// v3 (field-owned atlas): added the `fields_atlas` section, written right after `fields` — REQUIRED
/// (`Some`) the moment `fields` is non-empty (every wire field span is ATLAS-CELL-only, OQ2), absent
/// bytes entirely when `fields` is empty (an empty-fields blob is byte-identical to v2). An old v2
/// decoder reading a v3 blob with non-empty `fields` would misread the new atlas bytes as the `text`
/// presence byte + garbage — hence the bump, not an in-place extension.
///
/// v4 (config-wire-rotation-origin): widened the per-object header from 1 byte (8/8 presence bits,
/// saturated) to 2 — the new byte's bit 0 is `hasOrigin` (bits 1-7 reserved, headroom for the next
/// single-flag addition), gating two new `qo`-quantized bytes carrying `SceneryObject.rotation_origin`.
/// Every object now costs +1 byte minimum (the new header byte) even at the default `[0.5,0.0]` origin —
/// a v3 decoder reading a v4 blob would misparse the shifted stream from the very first object, hence
/// the bump. See `write_object`/`read_object` for the frame; `scenery-rotation-origin.md` is where the
/// field itself was added (JS-object path only, this RFC's predecessor by 9 days).
pub const WIRE_VERSION: u8 = 4;

/// The version byte of the sectioned format (`encode_v5` / `decode_v5`): one tagged section per layer.
pub const WIRE_VERSION_5: u8 = 5;

/// The layout version of a section's payload. Each section carries its own, so one layer's layout can
/// change without a new format byte.
const SECTION_VERSION: u8 = 1;

/// What a section holds. The discriminant is the tag byte on the wire. A section is
/// `[tag u8][section version u8][length uvarint][payload]`; tags strictly ascend, so each appears at most
/// once. Tag 0 is never valid. 6 (STATE) and 7 (SCENE) are reserved for later formats.
#[derive(Clone, Copy)]
enum SectionTag {
    Route = 1,
    Lanes = 2,
    Field = 3,
    Scenery = 4,
    Text = 5,
}

impl TryFrom<u8> for SectionTag {
    type Error = u8;

    fn try_from(tag: u8) -> Result<SectionTag, u8> {
        match tag {
            1 => Ok(SectionTag::Route),
            2 => Ok(SectionTag::Lanes),
            3 => Ok(SectionTag::Field),
            4 => Ok(SectionTag::Scenery),
            5 => Ok(SectionTag::Text),
            other => Err(other),
        }
    }
}

// Fixed-point grains (OQ4). `scale` is deliberately NOT quantized (carried as `f32`); see the module doc.
const METRE_SCALE: f32 = 100.0; // metre → cm
const DEGREE_SCALE: f32 = 10.0; // degree → 0.1°
const SECOND_SCALE: f32 = 100.0; // second → 0.01 s

// v4 (config-wire-rotation-origin): a [0,1]-bounded fraction, the divider_color u8-fraction idiom
// re-tuned to 254 (not 255) — 254 = 2×127 is exactly divisible by 2, so 0.5·254 = 127.0 exactly, and
// 127.0/254.0 is the correctly-rounded IEEE-754 division of an exactly-representable quotient (0.5),
// hence exact. 0 and 1 round-trip trivially exact too. So the studio's 3x3 anchor-grid's nine
// {0,0.5,1}^2 points survive quantization byte-for-byte; every other value is bounded to ≤1/254.
const ORIGIN_SCALE: f32 = 254.0;

// `PropertyAnimation` defaults — the SAME literals `decode.rs` applies (a drift here silently corrupts the
// spring feel). Elided from the wire when unchanged, restored on decode.
const DEFAULT_RESPONSE_DISTANCE: f32 = 15.0;
const DEFAULT_RESPONSE_DURATION: f32 = 1.0;

/// Why a config-wire blob was rejected — the byte-fault classes the JS-object `Reflect::get` path cannot
/// have. A pure Rust error carrying the offending byte for tests/diagnostics; `from_config_bytes` (P2)
/// maps it to a short STABLE `.code()` across the WASM seam (never the byte, never English prose — the
/// `ElevationMismatch` precedent). `encode`'s out-of-v1-scope rejects share the `Unsupported` arm.
#[derive(Debug, PartialEq)]
pub enum WireError {
    /// W1 — a truncated / over-length varint, a length or count running past the buffer, or invalid UTF-8.
    Truncated(usize),
    /// W2 — bytes remain after the whole config decoded (trailing garbage).
    Trailing(usize),
    /// W3 — an unknown leading version byte (the forward-compat guard, OQ5).
    Version(u8),
    /// W5 — a `fields` entry in FILE mode (`sprite: None`); the wire is ATLAS-CELL-only
    /// (config-wire-fields v1.1, OQ2 — narrowed from "any non-empty `fields`"). `encode` refuses it
    /// fail-loud rather than silently dropping it (§7). Carries which member (`"fields"`).
    /// Also (v1.2, field-owned atlas): a non-empty `fields` with `fields_atlas: None` — every wire field
    /// span is atlas-cell mode, so it is unrepresentable without a grid to interpret it against. Carries
    /// `"fields_atlas"`.
    Unsupported(&'static str),
    /// W6 — a shape program with a malformed / oversized / stack-invalid instruction stream (a hostile
    /// blob), caught before it can underflow-panic `eval_expr` per frame. Carries the failing byte.
    BadProgram(usize),
    /// W7 (engine-text-wire, encode-side only) — a font whose glyph metrics cannot losslessly encode
    /// under px-derive: a non-POT `scaleW`/`scaleH` (font-level; carries `usize::MAX`), or a glyph whose
    /// atlas-px x/y/width/height/xadvance isn't an exact value that fits u8 / round-trips its stored
    /// `u1`/`v1`. `encode` refuses fail-loud rather than silently drifting off byte-identical (Core
    /// Principle 3). Carries the offending glyph's index.
    GlyphMetric(usize),
    /// W8 (format 5) — a section the frame does not allow: tag 0, a tag nothing reads, a repeated or
    /// out-of-order tag, or a list section with no entry (an empty list is written as no section).
    /// Carries the tag byte.
    Section(u8),
    /// W9 (format 5) — no ROUTE section. Every track has a route, because the camera follows it.
    Route,
}

impl WireError {
    /// The short STABLE code that crosses the WASM seam (no byte, no prose — the `DO_AND_DONTS` seam rule).
    pub fn code(&self) -> &'static str {
        match self {
            WireError::Truncated(_) => "WIRE_TRUNCATED",
            WireError::Trailing(_) => "WIRE_TRAILING",
            WireError::Version(_) => "WIRE_VERSION",
            WireError::Unsupported(_) => "WIRE_UNSUPPORTED",
            WireError::BadProgram(_) => "WIRE_PROGRAM",
            WireError::GlyphMetric(_) => "WIRE_GLYPH_METRIC",
            WireError::Section(_) => "WIRE_SECTION",
            WireError::Route => "WIRE_ROUTE",
        }
    }
}

/// The fixed-point category a property's endpoints / amplitude quantize under. `Scale` is the ONE `F32`
/// (its sky-drop-sentinel range defeats a cm grid — the module-doc contract).
#[derive(Clone, Copy)]
enum Grain {
    Metre,
    Degree,
    F32,
}

/// A geometric property's grain, by kind (the RFC grain-by-slot rule). Angles → degree, `scale` → f32,
/// the three positional props → metre.
fn slot_grain(kind: PropKind) -> Grain {
    match kind {
        PropKind::RotationDeg | PropKind::PitchDeg | PropKind::RollDeg => Grain::Degree,
        PropKind::Scale => Grain::F32,
        PropKind::Lateral | PropKind::ElevationM | PropKind::S => Grain::Metre,
    }
}

// ── Encode ────────────────────────────────────────────────────────────────────────────────────────

/// Encode an `EngineConfig` to the X2 wire, or fail loud on an out-of-v1-scope member. `encode`'s input
/// is the TRUSTED construction config (studio-authored / decoded), so saturating casts are fine here —
/// the adversarial hardening is all on `decode`.
pub fn encode(config: &EngineConfig) -> Result<Vec<u8>, WireError> {
    let mut buf = Vec::new();
    buf.push(WIRE_VERSION);
    write_route(&mut buf, config);
    write_lanes(&mut buf, &config.lane_spans);

    match &config.scenery {
        None => buf.push(0),
        Some(scenery) => {
            buf.push(1);
            write_scenery(&mut buf, scenery);
        }
    }
    write_fields(&mut buf, &config.fields)?;
    write_fields_atlas(&mut buf, &config.fields, config.fields_atlas)?;
    match &config.text {
        None => buf.push(0),
        Some(text) => {
            buf.push(1);
            write_text(&mut buf, text)?;
        }
    }
    Ok(buf)
}

/// Encode an `EngineConfig` as format 5: the version byte, then one section for each layer the config
/// declares, in tag order. A layer the config does not have writes no section. The payloads are the bytes
/// the format-4 writers produce.
pub fn encode_v5(config: &EngineConfig) -> Result<Vec<u8>, WireError> {
    let mut buf = vec![WIRE_VERSION_5];

    let mut route = Vec::new();
    write_route(&mut route, config);
    write_section(&mut buf, SectionTag::Route, &route);

    if !config.lane_spans.is_empty() {
        let mut lanes = Vec::new();
        write_lanes(&mut lanes, &config.lane_spans);
        write_section(&mut buf, SectionTag::Lanes, &lanes);
    }
    // The field spans and their atlas share one section: the atlas is only readable beside the spans.
    if !config.fields.is_empty() {
        let mut field = Vec::new();
        write_fields(&mut field, &config.fields)?;
        write_fields_atlas(&mut field, &config.fields, config.fields_atlas)?;
        write_section(&mut buf, SectionTag::Field, &field);
    }
    if let Some(scenery) = &config.scenery {
        let mut payload = Vec::new();
        write_scenery(&mut payload, scenery);
        write_section(&mut buf, SectionTag::Scenery, &payload);
    }
    if let Some(text) = &config.text {
        let mut payload = Vec::new();
        write_text(&mut payload, text)?;
        write_section(&mut buf, SectionTag::Text, &payload);
    }
    Ok(buf)
}

fn write_section(buf: &mut Vec<u8>, tag: SectionTag, payload: &[u8]) {
    buf.push(tag as u8);
    buf.push(SECTION_VERSION);
    write_uvarint(buf, payload.len() as u32);
    buf.extend_from_slice(payload);
}

/// The route payload: the polyline string, then the elevation string (`""` = no elevation channel, the
/// engine's own absent → level canonicalization).
fn write_route(buf: &mut Vec<u8>, config: &EngineConfig) {
    write_str(buf, &config.polyline);
    write_str(buf, config.elevation.as_deref().unwrap_or(""));
}

fn write_lanes(buf: &mut Vec<u8>, lane_spans: &[LaneSpan]) {
    write_uvarint(buf, lane_spans.len() as u32);
    for span in lane_spans {
        write_lane_span(buf, span);
    }
}

/// The studio EXPORT seam (P3, OQ2-B — Tiger's fork): decode the LIVE JS-object config through the SAME
/// `decode.rs` path `new` uses, then `encode` it to X2 bytes. ONE Rust codec, BOTH directions — there is
/// no TS encoder twin, so there is no codec-twin drift to guard (the class of bug the twin discipline
/// exists to prevent is dissolved, not mitigated). Byte-exact with `from_config_bytes` by construction:
/// P1's `decode(encode(cfg)) == cfg` round-trip proves the pair inverse. A malformed config throws the
/// `decode.rs` field code; an out-of-v1-scope member (`text`/`fields`) throws `WIRE_UNSUPPORTED`
/// (fail-loud, never a silent drop). Returns a `Uint8Array`. Carried in the shared bundle (the accepted
/// footprint cost of B); DCE'd from any build that never references it.
///
/// **Studio-flavor only** (engine-build-flavors RFC): the JS→X2 encode export + its `mod decode` input path
/// are gated to the `studio` feature — the lean `dist-core` production artifact never encodes (it only
/// *loads* prebuilt `.bin`s via `from_config_bytes`), so this + the `config_wire::encode` half it calls DCE
/// out of that flavor. The pure `encode`/`decode` codec stays unconditional (native `cargo test` seam).
#[cfg(feature = "studio")]
#[wasm_bindgen]
pub fn encode_config_bytes(config: JsValue) -> Result<Vec<u8>, JsError> {
    let cfg = EngineConfig::decode(&config)?;
    encode(&cfg).map_err(|error| JsError::new(error.code()))
}

fn write_lane_span(buf: &mut Vec<u8>, span: &LaneSpan) {
    qm(buf, span.start);
    qm(buf, span.end);
    write_uvarint(buf, span.lane_count);
    buf.push(span.divider_pattern as u8);
    for &component in &span.divider_color {
        // colour → 8-bit (×255); the default white [1,1,1] round-trips exact (½-grain ≈ 1/510).
        buf.push((component.clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    qm(buf, span.dash_on);
    qm(buf, span.dash_gap);
}

fn write_scenery(buf: &mut Vec<u8>, scenery: &SceneryConfig) {
    let atlas = &scenery.atlas;
    write_uvarint(buf, atlas.cols);
    write_uvarint(buf, atlas.rows);
    write_uvarint(buf, atlas.px_width);
    write_uvarint(buf, atlas.px_height);

    write_uvarint(buf, scenery.sprites.len() as u32);
    for sprite in &scenery.sprites {
        write_u16(buf, sprite.sprite);
        qm(buf, sprite.world_size[0]);
        qm(buf, sprite.world_size[1]);
        write_uvarint(buf, sprite.cell_span[0]);
        write_uvarint(buf, sprite.cell_span[1]);
    }

    write_uvarint(buf, scenery.objects.len() as u32);
    // Deterministic order: sort by `s` (`total_cmp`, matching `validate_scenery`) so the Δ-`s` stays
    // small/non-negative and the engine's construction re-sort is a no-op (determinism, §11).
    let mut order: Vec<&SceneryObject> = scenery.objects.iter().collect();
    order.sort_by(|a, b| a.s.total_cmp(&b.s));
    let mut prev_s = 0.0;
    for object in order {
        write_object(buf, object, prev_s);
        prev_s = object.s;
    }
}

fn write_object(buf: &mut Vec<u8>, object: &SceneryObject, prev_s: f32) {
    let has_elevation = object.elevation_m != 0.0;
    let has_scale = object.scale != 1.0;
    let has_rotation = object.rotation_deg != 0.0;
    let has_pitch = object.pitch_deg != 0.0;
    let has_roll = object.roll_deg != 0.0;
    let has_origin = object.rotation_origin != [0.5, 0.0];
    let header = u8::from(object.animate.is_some())
        | (u8::from(object.oscillate.is_some()) << 1)
        | (u8::from(object.shape.is_some()) << 2)
        | (u8::from(has_elevation) << 3)
        | (u8::from(has_scale) << 4)
        | (u8::from(has_rotation) << 5)
        | (u8::from(has_pitch) << 6)
        | (u8::from(has_roll) << 7);
    // v4 (config-wire-rotation-origin): header's 8 bits were already saturated, so the pivot's presence
    // flag rides a NEW second header byte — bit0 = hasOrigin, bits1-7 reserved (headroom for whichever
    // single-flag scenery-object addition comes next, without another header-widening version bump).
    let header2 = u8::from(has_origin);
    buf.push(header);
    buf.push(header2);
    write_u16(buf, object.sprite);
    qm(buf, object.s - prev_s); // delta from the previous (sorted) object
    qm(buf, object.lateral);
    if has_elevation {
        qm(buf, object.elevation_m);
    }
    if has_scale {
        write_f32(buf, object.scale); // the ONE non-quantized scalar
    }
    if has_rotation {
        qd(buf, object.rotation_deg);
    }
    if has_pitch {
        qd(buf, object.pitch_deg);
    }
    if has_roll {
        qd(buf, object.roll_deg);
    }
    // v4: the pivot, in struct field order (right after roll_deg, before animate). `qo` is the
    // divider_color u8-fraction idiom, re-tuned to scale 254 so the studio's 3x3 anchor-grid points
    // ({0,0.5,1}^2) round-trip byte-exact (config-wire-rotation-origin.md's derivation).
    if has_origin {
        qo(buf, object.rotation_origin[0]);
        qo(buf, object.rotation_origin[1]);
    }
    if let Some(animate) = &object.animate {
        write_animate(buf, animate);
    }
    if let Some(oscillate) = &object.oscillate {
        write_oscillate(buf, oscillate);
    }
    if let Some(shape) = &object.shape {
        write_shape(buf, shape);
    }
}

fn write_animate(buf: &mut Vec<u8>, animate: &SceneryAnimation) {
    let mut mask = 0u8;
    for (bit, &kind) in PropKind::ALL.iter().enumerate() {
        if animate.get(kind).is_some() {
            mask |= 1 << bit;
        }
    }
    buf.push(mask);
    for &kind in PropKind::ALL.iter() {
        if let Some(anim) = animate.get(kind) {
            write_prop_anim(buf, anim, slot_grain(kind));
        }
    }
}

fn write_prop_anim(buf: &mut Vec<u8>, anim: &PropertyAnimation, grain: Grain) {
    let n = anim.n as usize;
    let is_multi = n > 1;
    let has_resp_dist = anim.response_distance != DEFAULT_RESPONSE_DISTANCE;
    let has_resp_dur = anim.response_duration != DEFAULT_RESPONSE_DURATION;
    let flags = driver_bit(anim.driver)
        | (preset_bits(anim.preset) << 1)
        | (u8::from(is_multi) << 3)
        | (u8::from(has_resp_dist) << 4)
        | (u8::from(has_resp_dur) << 5);
    buf.push(flags);
    put_grain(buf, grain, anim.from);
    // `n = 1` (the common / legacy-desugared case) skips the count byte; a multi-keyframe chain writes it.
    if is_multi {
        write_uvarint(buf, anim.n as u32);
    }
    let at_is_seconds = matches!(anim.driver, Driver::Time);
    for keyframe in &anim.keyframes[..n] {
        if at_is_seconds {
            qs(buf, keyframe.at);
        } else {
            qm(buf, keyframe.at);
        }
        put_grain(buf, grain, keyframe.value);
    }
    if has_resp_dist {
        qm(buf, anim.response_distance);
    }
    if has_resp_dur {
        qs(buf, anim.response_duration);
    }
}

fn write_oscillate(buf: &mut Vec<u8>, oscillate: &SceneryOscillation) {
    // 6 slots — `PropKind::ALL[..6]` is exactly [rot, pitch, roll, scale, lateral, elev]; `s` is not
    // oscillatable (OQ5) and never appears here.
    let mut mask = 0u8;
    for (bit, &kind) in PropKind::ALL[..6].iter().enumerate() {
        if oscillate.get(kind).is_some() {
            mask |= 1 << bit;
        }
    }
    buf.push(mask);
    for &kind in PropKind::ALL[..6].iter() {
        if let Some(osc) = oscillate.get(kind) {
            let flags = waveform_bit(osc.waveform) | (u8::from(osc.phase != 0.0) << 1);
            buf.push(flags);
            put_grain(buf, slot_grain(kind), osc.amplitude);
            qs(buf, osc.period);
            if osc.phase != 0.0 {
                qs(buf, osc.phase);
            }
        }
    }
}

fn write_shape(buf: &mut Vec<u8>, shape: &SceneryShape) {
    let flags = u8::from(shape.t.is_some())
        | (u8::from(shape.s.is_some()) << 1)
        | (u8::from(shape.lateral.is_some()) << 2)
        | (u8::from(shape.elevation_m.is_some()) << 3);
    buf.push(flags);
    if let Some(param) = &shape.t {
        buf.push(driver_bit(param.driver) | (u8::from(param.looped) << 1));
        write_f32(buf, param.range[0]);
        write_f32(buf, param.range[1]);
        qm(buf, param.over);
        qm(buf, param.at);
    }
    for binding in [&shape.s, &shape.lateral, &shape.elevation_m]
        .into_iter()
        .flatten()
    {
        buf.push(shape_var_byte(binding.x));
        write_program(buf, &binding.program);
    }
}

/// Serialize a compiled expression: `spelling` byte + instr count + each instr's opcode (a `Push` carries
/// its `f32`). `depth` is NOT written — `decode` re-derives + re-proves it (a hostile blob can't assert a
/// false depth). See the module doc's wire-vs-struct note.
fn write_program(buf: &mut Vec<u8>, program: &ExprProgram) {
    buf.push(spelling_byte(program.spelling));
    write_uvarint(buf, program.instrs.len() as u32);
    for &instr in &program.instrs {
        buf.push(instr_opcode(instr));
        if let Instr::Push(value) = instr {
            write_f32(buf, value);
        }
    }
}

// ── Fields (config-wire-fields, v1.1 → v1.2 field-owned atlas) ─────────────────────────────────────────
//
// ATLAS-CELL-only on the wire (OQ2): no mode bit like `scenery`'s sprite/atlas split has none either —
// every span here samples `fields_atlas` (its OWN grid, NOT `scenery.atlas` — v1.2), so `sprite` is
// unconditionally written/read and `texture_id` (FILE mode) never crosses the seam. A FILE-mode span
// (`sprite: None`) refuses the WHOLE `fields` list fail-loud (`W5`) rather than silently dropping just
// that span (§7) — `encode` never partially encodes. Author order is preserved (the `lane_spans`
// precedent: a short, undelta-encoded list — unlike `scenery.objects`/`text.labels`, `start` here is
// plain `qm`, not a Δ from a previous SORTED entry, so there is no compactness reason to sort; the
// downstream `resolve_and_validate_fields` re-sorts by `start` regardless of wire order).
//
// `fields_atlas` (v1.2) rides RIGHT AFTER this section (frame order = struct order) — REQUIRED the
// moment `fields` is non-empty (every span needs a grid to interpret its `sprite`/`cell_span` against),
// entirely ABSENT (zero bytes) when `fields` is empty, so a fields-less config stays byte-identical to
// v1.1/v2. This is the wire twin of `EngineConfig.fields_atlas` (contract.rs) / E5-E6
// (`validate_field_atlas_cells`).

/// Encode the `fields` section. Refuses fail-loud (`W5`) the moment ANY span is FILE mode — checked
/// BEFORE any span is written, so a rejected config never emits a partial section.
fn write_fields(buf: &mut Vec<u8>, fields: &[FieldSpan]) -> Result<(), WireError> {
    if fields.iter().any(|f| f.sprite.is_none()) {
        return Err(WireError::Unsupported("fields"));
    }
    write_uvarint(buf, fields.len() as u32);
    for span in fields {
        write_field_span(buf, span);
    }
    Ok(())
}

fn write_field_span(buf: &mut Vec<u8>, span: &FieldSpan) {
    let has_end = span.end.is_some();
    let has_cell_span = span.cell_span != [1, 1];
    let flags = u8::from(has_end) | (u8::from(has_cell_span) << 1);
    buf.push(flags);
    qm(buf, span.start);
    if let Some(end) = span.end {
        qm(buf, end);
    }
    buf.push(span.side as u8);
    // ATLAS-only (OQ2): `write_fields` already refused if `sprite` were `None` — always `Some` here.
    write_u16(
        buf,
        span.sprite
            .expect("write_fields already refused a FILE-mode span"),
    );
    if has_cell_span {
        write_uvarint(buf, span.cell_span[0]);
        write_uvarint(buf, span.cell_span[1]);
    }
}

/// Encode the `fields_atlas` section (v1.2, field-owned atlas) — NO presence byte: its presence is
/// IMPLIED by `fields` being non-empty (an atlas-cell span is meaningless without a grid, so the two
/// travel together). `fields` empty ⇒ write NOTHING (byte-identical to a v1.1/v2 fields-less config).
/// `fields` non-empty ⇒ `atlas` MUST be `Some` (refuses fail-loud, `"fields_atlas"`, else the 4 uvarints
/// (cols, rows, pxWidth, pxHeight) — the SAME 4 fields `write_scenery` writes for `scenery.atlas`, just
/// for a different, independent grid.
fn write_fields_atlas(
    buf: &mut Vec<u8>,
    fields: &[FieldSpan],
    atlas: Option<AtlasGrid>,
) -> Result<(), WireError> {
    if fields.is_empty() {
        return Ok(()); // nothing to interpret ⇒ nothing to write (byte-identical to v1.1/v2)
    }
    let Some(atlas) = atlas else {
        return Err(WireError::Unsupported("fields_atlas"));
    };
    write_uvarint(buf, atlas.cols);
    write_uvarint(buf, atlas.rows);
    write_uvarint(buf, atlas.px_width);
    write_uvarint(buf, atlas.px_height);
    Ok(())
}

// ── Text (engine-text-wire, v2) ─────────────────────────────────────────────────────────────────────
//
// `TextConfig` = `FontConfig` (the glyph table) + `Vec<RoadLabel>`. The label body reuses the `scenery`
// leaf codecs verbatim (`write_prop_anim`/`write_program`/`driver_bit`/`shape_var_byte` take the spec
// struct directly, not a `PropKind`) — only a `TextPropKind`-iterating wrapper is new, mirroring
// `write_animate`/`write_shape` (Context). `TextAnimation`/`TextShape` are ALWAYS metre-grain (no F32
// sky-drop analog like scenery's `scale`), so every reused leaf call passes `Grain::Metre` directly.

/// A font's `scaleW`/`scaleH` is POT (power of two) iff px-derive's round-trip is provably byte-exact —
/// dividing/multiplying by a power-of-two f32 is EXACT (no mantissa rounding), so `x/scale` then
/// `(x/scale)*scale` reconstructs `x` bit-for-bit. A non-POT scale has no such guarantee.
fn is_pot_scale(n: f32) -> bool {
    n > 0.0 && n.fract() == 0.0 && (n as u32).is_power_of_two()
}

/// Encode one glyph under px-derive (OQ2): store atlas-px `x,y` as `u8` (derived from `u0,v0` — the
/// caller already proved `scaleW`/`scaleH` POT), the 5 remaining metrics as bare `sv` (no scale — they
/// are already whole atlas-px integers, so a scale factor would only cost a byte for no gain). Fails
/// loud (`W7`) rather than silently truncating/wrapping when a glyph does not fit this scheme:
/// non-integer / out-of-u8-range `x,y`, a non-integer metric, or — the byte-identity proof — a stored
/// `u1`/`v1` that the derive formula `(x+width)/scaleW` would NOT reconstruct exactly (a glyph whose
/// UV rect wasn't itself built by that formula would otherwise silently drift under px-derive).
fn write_glyph(
    buf: &mut Vec<u8>,
    g: &GlyphRecord,
    scale_w: f32,
    scale_h: f32,
    index: usize,
) -> Result<(), WireError> {
    let metrics = [g.xoffset, g.yoffset, g.width, g.height, g.xadvance];
    if metrics.iter().any(|m| !m.is_finite() || m.fract() != 0.0) {
        return Err(WireError::GlyphMetric(index));
    }
    let x_f = g.u0 * scale_w;
    let y_f = g.v0 * scale_h;
    let bad_atlas_px = |v: f32| !v.is_finite() || v.fract() != 0.0 || !(0.0..=255.0).contains(&v);
    if bad_atlas_px(x_f) || bad_atlas_px(y_f) {
        return Err(WireError::GlyphMetric(index));
    }
    if g.u1 != (x_f + g.width) / scale_w || g.v1 != (y_f + g.height) / scale_h {
        return Err(WireError::GlyphMetric(index));
    }
    write_uvarint(buf, g.id);
    buf.push(x_f as u8);
    buf.push(y_f as u8);
    for &m in &metrics {
        write_svarint(buf, m.round() as i32);
    }
    Ok(())
}

/// Encode the font: `scaleW`/`scaleH` ride as raw `f32` (px-derive needs the EXACT divisor, so these
/// are never quantized), `lineHeight`/`base` as bare `sv` (the SAME atlas-px-integer category as a
/// glyph's `width`/`height` — not the `qd` degree-grain a first sketch of this RFC used, which would
/// have been both semantically wrong and 1 byte more expensive for no gain), then the glyph table.
fn write_font(buf: &mut Vec<u8>, font: &FontConfig) -> Result<(), WireError> {
    if !is_pot_scale(font.scale_w) || !is_pot_scale(font.scale_h) {
        return Err(WireError::GlyphMetric(usize::MAX));
    }
    write_f32(buf, font.scale_w);
    write_f32(buf, font.scale_h);
    if !font.line_height.is_finite()
        || font.line_height.fract() != 0.0
        || !font.base.is_finite()
        || font.base.fract() != 0.0
    {
        return Err(WireError::GlyphMetric(usize::MAX));
    }
    write_svarint(buf, font.line_height.round() as i32);
    write_svarint(buf, font.base.round() as i32);
    write_uvarint(buf, font.glyphs.len() as u32);
    for (i, g) in font.glyphs.iter().enumerate() {
        write_glyph(buf, g, font.scale_w, font.scale_h, i)?;
    }
    Ok(())
}

/// The per-label animation bundle wrapper — the `write_animate` twin, iterating `TextPropKind::ALL`
/// (4 bits, not 7) but calling the SAME `write_prop_anim` leaf.
fn write_text_animate(buf: &mut Vec<u8>, animate: &TextAnimation) {
    let mut mask = 0u8;
    for (bit, &kind) in TextPropKind::ALL.iter().enumerate() {
        if animate.get(kind).is_some() {
            mask |= 1 << bit;
        }
    }
    buf.push(mask);
    for &kind in TextPropKind::ALL.iter() {
        if let Some(anim) = animate.get(kind) {
            write_prop_anim(buf, anim, Grain::Metre);
        }
    }
}

/// The shape-channel wrapper — the `write_shape` twin (identical flag layout, `TextShape` and
/// `SceneryShape` share the same 4 slots: `t`/`s`/`lateral`/`elevationM`), calling the SAME
/// `write_program`/`driver_bit`/`shape_var_byte` leaves. A parallel fn, not a shared one — see
/// `feedback_twin_boundary_dry_vs_relocate`; unifying the two shape structs behind a trait is a
/// deliberate non-goal here (the RFC scopes this as "wrappers", not a scenery-codec refactor).
fn write_text_shape(buf: &mut Vec<u8>, shape: &TextShape) {
    let flags = u8::from(shape.t.is_some())
        | (u8::from(shape.s.is_some()) << 1)
        | (u8::from(shape.lateral.is_some()) << 2)
        | (u8::from(shape.elevation_m.is_some()) << 3);
    buf.push(flags);
    if let Some(param) = &shape.t {
        buf.push(driver_bit(param.driver) | (u8::from(param.looped) << 1));
        write_f32(buf, param.range[0]);
        write_f32(buf, param.range[1]);
        qm(buf, param.over);
        qm(buf, param.at);
    }
    for binding in [&shape.s, &shape.lateral, &shape.elevation_m]
        .into_iter()
        .flatten()
    {
        buf.push(shape_var_byte(binding.x));
        write_program(buf, &binding.program);
    }
}

/// Encode one road label: the `write_object` idiom (a presence-byte header + Δ-`s` from the previous
/// SORTED label — OQ3), minus the conditionally-elided scenery-only fields (a label's 4 positional/size
/// props have no "default" to elide, so they are always written).
fn write_road_label(buf: &mut Vec<u8>, label: &RoadLabel, prev_s: f32) {
    let header = u8::from(label.animate.is_some()) | (u8::from(label.shape.is_some()) << 1);
    buf.push(header);
    qm(buf, label.s - prev_s);
    qm(buf, label.lateral);
    qm(buf, label.elevation_m);
    qm(buf, label.height_m);
    for &c in &label.color {
        buf.push((c.clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    write_str(buf, &label.text);
    if let Some(animate) = &label.animate {
        write_text_animate(buf, animate);
    }
    if let Some(shape) = &label.shape {
        write_text_shape(buf, shape);
    }
}

/// Encode the `text` section: the font, then the labels SORTED by `s` (the encoder canonicalizes order,
/// `write_scenery`'s `encode_sorts_objects` precedent — author order is free).
fn write_text(buf: &mut Vec<u8>, text: &TextConfig) -> Result<(), WireError> {
    write_font(buf, &text.font)?;
    write_uvarint(buf, text.labels.len() as u32);
    let mut order: Vec<&RoadLabel> = text.labels.iter().collect();
    order.sort_by(|a, b| a.s.total_cmp(&b.s));
    let mut prev_s = 0.0;
    for label in order {
        write_road_label(buf, label, prev_s);
        prev_s = label.s;
    }
    Ok(())
}

// ── Encode primitives ───────────────────────────────────────────────────────────────────────────────

fn qm(buf: &mut Vec<u8>, v: f32) {
    write_svarint(buf, (v * METRE_SCALE).round() as i32);
}
fn qd(buf: &mut Vec<u8>, v: f32) {
    write_svarint(buf, (v * DEGREE_SCALE).round() as i32);
}
fn qs(buf: &mut Vec<u8>, v: f32) {
    write_svarint(buf, (v * SECOND_SCALE).round() as i32);
}
// A bounded, non-negative [0,1] fraction — unlike qm/qd/qs (unbounded deltas, hence signed zigzag
// varint), this fits a bare u8 with no varint machinery at all (the divider_color idiom).
fn qo(buf: &mut Vec<u8>, v: f32) {
    buf.push((v.clamp(0.0, 1.0) * ORIGIN_SCALE).round() as u8);
}
fn write_f32(buf: &mut Vec<u8>, v: f32) {
    buf.extend_from_slice(&v.to_le_bytes());
}
fn write_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}
fn write_str(buf: &mut Vec<u8>, s: &str) {
    write_uvarint(buf, s.len() as u32);
    buf.extend_from_slice(s.as_bytes());
}
fn put_grain(buf: &mut Vec<u8>, grain: Grain, v: f32) {
    match grain {
        Grain::Metre => qm(buf, v),
        Grain::Degree => qd(buf, v),
        Grain::F32 => write_f32(buf, v),
    }
}

fn driver_bit(driver: Driver) -> u8 {
    match driver {
        Driver::Distance => 0,
        Driver::Time => 1,
    }
}
fn preset_bits(preset: Preset) -> u8 {
    match preset {
        Preset::Gentle => 0,
        Preset::Wobbly => 1,
        Preset::Stiff => 2,
        Preset::NoWobble => 3,
    }
}
fn waveform_bit(waveform: Waveform) -> u8 {
    match waveform {
        Waveform::Sine => 0,
        Waveform::Triangle => 1,
    }
}
fn shape_var_byte(var: ShapeVar) -> u8 {
    match var {
        ShapeVar::T => 0,
        ShapeVar::Position => 1,
    }
}
fn spelling_byte(spelling: Option<VarSpelling>) -> u8 {
    match spelling {
        None => 0,
        Some(VarSpelling::X) => 1,
        Some(VarSpelling::T) => 2,
        Some(VarSpelling::S) => 3,
    }
}
fn instr_opcode(instr: Instr) -> u8 {
    match instr {
        Instr::Push(_) => 0,
        Instr::LoadVar => 1,
        Instr::Add => 2,
        Instr::Sub => 3,
        Instr::Mul => 4,
        Instr::Div => 5,
        Instr::Pow => 6,
        Instr::Neg => 7,
        Instr::Sin => 8,
        Instr::Cos => 9,
        Instr::Sqrt => 10,
        Instr::Abs => 11,
        Instr::Exp => 12,
        Instr::Sign => 13,
        Instr::Max => 14,
        Instr::Min => 15,
        Instr::Step => 16,
        Instr::Mix => 17,
        Instr::Clamp => 18,
        Instr::Select => 19,
    }
}

// ── Decode ────────────────────────────────────────────────────────────────────────────────────────

/// A bounds-checked byte cursor over the (possibly UNTRUSTED) blob. Every accessor returns a `WireError`
/// on the buffer running short — never an index-past-the-end panic (Core Principle 3 / PRINCIPLES §7).
struct Reader<'a> {
    bytes: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn at_end(&self) -> bool {
        self.i == self.bytes.len()
    }

    /// A reader over the next `len` bytes; this reader moves past them. The new reader sees the same blob
    /// cut at the section's end, with the same cursor, so an offset in an error names the same byte either
    /// way. W1 when fewer than `len` bytes remain.
    fn sub(&mut self, len: usize) -> Result<Reader<'a>, WireError> {
        let end = self
            .i
            .checked_add(len)
            .ok_or(WireError::Truncated(self.i))?;
        let bytes = self.bytes.get(..end).ok_or(WireError::Truncated(self.i))?;
        let section = Reader { bytes, i: self.i };
        self.i = end;
        Ok(section)
    }

    /// W2 — every byte of this reader must have been read.
    fn finish(&self) -> Result<(), WireError> {
        if !self.at_end() {
            return Err(WireError::Trailing(self.i));
        }
        Ok(())
    }

    fn u8(&mut self) -> Result<u8, WireError> {
        let byte = *self.bytes.get(self.i).ok_or(WireError::Truncated(self.i))?;
        self.i += 1;
        Ok(byte)
    }
    fn u16(&mut self) -> Result<u16, WireError> {
        let lo = u16::from(self.u8()?);
        let hi = u16::from(self.u8()?);
        Ok(lo | (hi << 8))
    }
    fn f32(&mut self) -> Result<f32, WireError> {
        let start = self.i;
        let end = start.checked_add(4).ok_or(WireError::Truncated(start))?;
        let slice = self
            .bytes
            .get(start..end)
            .ok_or(WireError::Truncated(start))?;
        self.i = end;
        Ok(f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }
    fn uvarint(&mut self) -> Result<u32, WireError> {
        read_uvarint(self.bytes, &mut self.i).ok_or(WireError::Truncated(self.i))
    }
    fn svarint(&mut self) -> Result<i32, WireError> {
        read_svarint(self.bytes, &mut self.i).ok_or(WireError::Truncated(self.i))
    }
    fn qm(&mut self) -> Result<f32, WireError> {
        Ok(self.svarint()? as f32 / METRE_SCALE)
    }
    fn qd(&mut self) -> Result<f32, WireError> {
        Ok(self.svarint()? as f32 / DEGREE_SCALE)
    }
    fn qs(&mut self) -> Result<f32, WireError> {
        Ok(self.svarint()? as f32 / SECOND_SCALE)
    }
    /// A bounded [0,1] fraction — a bare u8, no varint (the `qo` write-side twin, `ORIGIN_SCALE = 254`).
    /// NOT range-checked here: a hostile byte (255) decodes to a value slightly > 1.0, caught downstream
    /// by `validate_scenery`'s existing `SceneryError::Origin` (see `read_object`'s comment).
    fn qo(&mut self) -> Result<f32, WireError> {
        Ok(f32::from(self.u8()?) / ORIGIN_SCALE)
    }
    fn get_grain(&mut self, grain: Grain) -> Result<f32, WireError> {
        match grain {
            Grain::Metre => self.qm(),
            Grain::Degree => self.qd(),
            Grain::F32 => self.f32(),
        }
    }
    /// A length-prefixed UTF-8 string. Bound-before-read (a hostile length past the buffer ⇒ W1, never an
    /// OOM `with_capacity`), and invalid UTF-8 ⇒ W1 (never a `from_utf8` panic).
    fn string(&mut self) -> Result<String, WireError> {
        let len = self.uvarint()? as usize;
        let start = self.i;
        let end = start.checked_add(len).ok_or(WireError::Truncated(start))?;
        let slice = self
            .bytes
            .get(start..end)
            .ok_or(WireError::Truncated(start))?;
        self.i = end;
        core::str::from_utf8(slice)
            .map(str::to_owned)
            .map_err(|_| WireError::Truncated(start))
    }
}

/// Decode an X2 blob back to an `EngineConfig` — the untrusted-input entry (P2's `from_config_bytes`
/// wraps this). The round-trip identity holds for in-scope configs (the encode side rejects the rest —
/// a FILE-mode `fields` span, or a non-atlas-cell glyph metric).
pub fn decode(bytes: &[u8]) -> Result<EngineConfig, WireError> {
    let mut reader = Reader { bytes, i: 0 };
    let version = reader.u8()?;
    if version != WIRE_VERSION {
        return Err(WireError::Version(version));
    }
    let (polyline, elevation) = read_route(&mut reader)?;
    let lane_spans = read_lanes(&mut reader)?;

    let scenery = if reader.u8()? != 0 {
        Some(read_scenery(&mut reader)?)
    } else {
        None
    };

    let fields = read_fields(&mut reader)?;
    let fields_atlas = read_fields_atlas(&mut reader, &fields)?;

    let text = if reader.u8()? != 0 {
        Some(read_text(&mut reader)?)
    } else {
        None
    };

    reader.finish()?; // no bytes may remain after the whole config decodes
    Ok(EngineConfig {
        polyline,
        elevation,
        fields,
        fields_atlas,
        lane_spans,
        scenery,
        text,
    })
}

/// Decode a format-5 blob, with the same untrusted-input discipline as `decode`.
pub fn decode_v5(bytes: &[u8]) -> Result<EngineConfig, WireError> {
    let mut reader = Reader { bytes, i: 0 };
    let version = reader.u8()?;
    if version != WIRE_VERSION_5 {
        return Err(WireError::Version(version));
    }
    read_sections(&mut reader)
}

/// Read tagged sections to the end of the blob. A section that is not there leaves its member empty; the
/// route is the one section that must be there.
fn read_sections(reader: &mut Reader) -> Result<EngineConfig, WireError> {
    let mut route = None;
    let mut lane_spans = Vec::new();
    let mut fields = Vec::new();
    let mut fields_atlas = None;
    let mut scenery = None;
    let mut text = None;

    let mut last_tag = 0u8;
    while !reader.at_end() {
        let tag = reader.u8()?;
        // One comparison rejects tag 0, a repeated tag and a wrong order: the tags strictly ascend.
        if tag <= last_tag {
            return Err(WireError::Section(tag));
        }
        let section = SectionTag::try_from(tag).map_err(WireError::Section)?;
        last_tag = tag;
        let version = reader.u8()?;
        if version != SECTION_VERSION {
            return Err(WireError::Version(version));
        }
        let len = reader.uvarint()? as usize;
        let mut payload = reader.sub(len)?; // nothing below can read past this section
        match section {
            SectionTag::Route => route = Some(read_route(&mut payload)?),
            SectionTag::Lanes => lane_spans = non_empty(read_lanes(&mut payload)?, tag)?,
            SectionTag::Field => {
                fields = non_empty(read_fields(&mut payload)?, tag)?;
                fields_atlas = read_fields_atlas(&mut payload, &fields)?;
            }
            SectionTag::Scenery => scenery = Some(read_scenery(&mut payload)?),
            SectionTag::Text => text = Some(read_text(&mut payload)?),
        }
        payload.finish()?;
    }

    let (polyline, elevation) = route.ok_or(WireError::Route)?;
    Ok(EngineConfig {
        polyline,
        elevation,
        fields,
        fields_atlas,
        lane_spans,
        scenery,
        text,
    })
}

/// A list section holds at least one entry: an empty list is written as no section, so a section with
/// none would be a second byte form of the same config.
fn non_empty<T>(entries: Vec<T>, tag: u8) -> Result<Vec<T>, WireError> {
    if entries.is_empty() {
        return Err(WireError::Section(tag));
    }
    Ok(entries)
}

fn read_route(reader: &mut Reader) -> Result<(String, Option<String>), WireError> {
    let polyline = reader.string()?;
    let elevation = Some(reader.string()?).filter(|encoded| !encoded.is_empty());
    Ok((polyline, elevation))
}

/// Counts drive a `for` loop over a `Vec::new()` (NOT `with_capacity(count)`): a hostile count can't
/// pre-allocate — it just reads until the buffer runs short and fails loud (bound-before-alloc).
fn read_lanes(reader: &mut Reader) -> Result<Vec<LaneSpan>, WireError> {
    let count = reader.uvarint()? as usize;
    let mut lane_spans = Vec::new();
    for _ in 0..count {
        lane_spans.push(read_lane_span(reader)?);
    }
    Ok(lane_spans)
}

fn read_lane_span(reader: &mut Reader) -> Result<LaneSpan, WireError> {
    let start = reader.qm()?;
    let end = reader.qm()?;
    let lane_count = reader.uvarint()?;
    let pattern_byte = reader.u8()?;
    let divider_pattern =
        DividerPattern::try_from(pattern_byte).map_err(|_| WireError::Truncated(reader.i))?;
    let divider_color = [
        f32::from(reader.u8()?) / 255.0,
        f32::from(reader.u8()?) / 255.0,
        f32::from(reader.u8()?) / 255.0,
    ];
    let dash_on = reader.qm()?;
    let dash_gap = reader.qm()?;
    Ok(LaneSpan {
        start,
        end,
        lane_count,
        divider_pattern,
        divider_color,
        dash_on,
        dash_gap,
    })
}

fn read_scenery(reader: &mut Reader) -> Result<SceneryConfig, WireError> {
    let atlas = AtlasGrid {
        cols: reader.uvarint()?,
        rows: reader.uvarint()?,
        px_width: reader.uvarint()?,
        px_height: reader.uvarint()?,
    };

    let sprite_count = reader.uvarint()? as usize;
    let mut sprites = Vec::new();
    for _ in 0..sprite_count {
        let sprite = reader.u16()?;
        let world_size = [reader.qm()?, reader.qm()?];
        let cell_span = [reader.uvarint()?, reader.uvarint()?];
        sprites.push(Sprite {
            sprite,
            world_size,
            cell_span,
        });
    }

    let object_count = reader.uvarint()? as usize;
    let mut objects = Vec::new();
    let mut prev_s = 0.0;
    for _ in 0..object_count {
        let object = read_object(reader, prev_s)?;
        prev_s = object.s;
        objects.push(object);
    }

    Ok(SceneryConfig {
        atlas,
        sprites,
        objects,
    })
}

fn read_object(reader: &mut Reader, prev_s: f32) -> Result<SceneryObject, WireError> {
    let header = reader.u8()?;
    let header2 = reader.u8()?; // v4: bit0 = hasOrigin, bits1-7 reserved
    let sprite = reader.u16()?;
    let s = prev_s + reader.qm()?;
    let lateral = reader.qm()?;
    let elevation_m = if header & 0b1000 != 0 {
        reader.qm()?
    } else {
        0.0
    };
    let scale = if header & 0b1_0000 != 0 {
        reader.f32()?
    } else {
        1.0
    };
    let rotation_deg = if header & 0b10_0000 != 0 {
        reader.qd()?
    } else {
        0.0
    };
    let pitch_deg = if header & 0b100_0000 != 0 {
        reader.qd()?
    } else {
        0.0
    };
    let roll_deg = if header & 0b1000_0000 != 0 {
        reader.qd()?
    } else {
        0.0
    };
    // v4: reconstructs the raw decoded value only — NOT range-checked here. A hostile/out-of-[0,1] byte
    // (e.g. 255 → ~1.0039) passes through unmodified; the EXISTING SceneryError::Origin (SCENERY_ORIGIN)
    // in from_parts's validate_scenery catches it downstream, identically for both constructors — the
    // fields/E1-E5 convergence-not-duplication precedent (config-wire-rotation-origin.md § Decision).
    let rotation_origin = if header2 & 0b1 != 0 {
        [reader.qo()?, reader.qo()?]
    } else {
        [0.5, 0.0]
    };
    let animate = if header & 0b1 != 0 {
        Some(read_animate(reader)?)
    } else {
        None
    };
    let oscillate = if header & 0b10 != 0 {
        Some(read_oscillate(reader)?)
    } else {
        None
    };
    let shape = if header & 0b100 != 0 {
        Some(read_shape(reader)?)
    } else {
        None
    };
    Ok(SceneryObject {
        s,
        lateral,
        sprite,
        elevation_m,
        scale,
        rotation_deg,
        pitch_deg,
        roll_deg,
        rotation_origin,
        animate,
        oscillate,
        shape,
    })
}

fn read_animate(reader: &mut Reader) -> Result<SceneryAnimation, WireError> {
    let mask = reader.u8()?;
    let mut animate = SceneryAnimation::default();
    for (bit, &kind) in PropKind::ALL.iter().enumerate() {
        if mask & (1 << bit) != 0 {
            *animate.get_mut(kind) = Some(read_prop_anim(reader, slot_grain(kind))?);
        }
    }
    Ok(animate)
}

fn read_prop_anim(reader: &mut Reader, grain: Grain) -> Result<PropertyAnimation, WireError> {
    let flags = reader.u8()?;
    let driver = driver_from(flags);
    let preset = preset_from(flags >> 1);
    let is_multi = flags & 0b1000 != 0;
    let has_resp_dist = flags & 0b1_0000 != 0;
    let has_resp_dur = flags & 0b10_0000 != 0;
    let from = reader.get_grain(grain)?;

    let n = if is_multi {
        let count = reader.uvarint()? as usize;
        // Bound before writing into the fixed `[Keyframe; KEYFRAMES_MAX]` — a hostile `n` cannot overrun.
        if count == 0 || count > KEYFRAMES_MAX {
            return Err(WireError::Truncated(reader.i));
        }
        count
    } else {
        1
    };
    let at_is_seconds = matches!(driver, Driver::Time);
    let mut keyframes = [Keyframe {
        at: 0.0,
        value: 0.0,
    }; KEYFRAMES_MAX];
    for slot in keyframes.iter_mut().take(n) {
        let at = if at_is_seconds {
            reader.qs()?
        } else {
            reader.qm()?
        };
        let value = reader.get_grain(grain)?;
        *slot = Keyframe { at, value };
    }
    let response_distance = if has_resp_dist {
        reader.qm()?
    } else {
        DEFAULT_RESPONSE_DISTANCE
    };
    let response_duration = if has_resp_dur {
        reader.qs()?
    } else {
        DEFAULT_RESPONSE_DURATION
    };
    Ok(PropertyAnimation {
        driver,
        from,
        keyframes, // unused slots `[n..]` stay canonically {0,0} — matches `decode.rs`
        n: n as u8,
        preset,
        response_distance,
        response_duration,
        boundaries: [(0.0, 0.0); KEYFRAMES_MAX], // derived state, filled by `SceneryLayer::new` (never on the wire)
    })
}

fn read_oscillate(reader: &mut Reader) -> Result<SceneryOscillation, WireError> {
    let mask = reader.u8()?;
    let mut oscillate = SceneryOscillation::default();
    for (bit, &kind) in PropKind::ALL[..6].iter().enumerate() {
        if mask & (1 << bit) == 0 {
            continue;
        }
        let flags = reader.u8()?;
        let waveform = waveform_from(flags);
        let amplitude = reader.get_grain(slot_grain(kind))?;
        let period = reader.qs()?;
        let phase = if flags & 0b10 != 0 { reader.qs()? } else { 0.0 };
        let osc = Oscillation {
            waveform,
            amplitude,
            period,
            phase,
        };
        match kind {
            PropKind::RotationDeg => oscillate.rotation_deg = Some(osc),
            PropKind::PitchDeg => oscillate.pitch_deg = Some(osc),
            PropKind::RollDeg => oscillate.roll_deg = Some(osc),
            PropKind::Scale => oscillate.scale = Some(osc),
            PropKind::Lateral => oscillate.lateral = Some(osc),
            PropKind::ElevationM => oscillate.elevation_m = Some(osc),
            PropKind::S => {} // unreachable — `ALL[..6]` excludes S
        }
    }
    Ok(oscillate)
}

fn read_shape(reader: &mut Reader) -> Result<SceneryShape, WireError> {
    let flags = reader.u8()?;
    let mut shape = SceneryShape::default();
    if flags & 0b1 != 0 {
        let param_flags = reader.u8()?;
        let range = [reader.f32()?, reader.f32()?];
        let over = reader.qm()?;
        let at = reader.qm()?;
        shape.t = Some(ShapeParam {
            range,
            driver: driver_from(param_flags),
            at,
            over,
            looped: param_flags & 0b10 != 0,
        });
    }
    if flags & 0b10 != 0 {
        shape.s = Some(read_binding(reader)?);
    }
    if flags & 0b100 != 0 {
        shape.lateral = Some(read_binding(reader)?);
    }
    if flags & 0b1000 != 0 {
        shape.elevation_m = Some(read_binding(reader)?);
    }
    Ok(shape)
}

fn read_binding(reader: &mut Reader) -> Result<ShapeBinding, WireError> {
    let x = match reader.u8()? {
        0 => ShapeVar::T,
        1 => ShapeVar::Position,
        _ => return Err(WireError::BadProgram(reader.i)),
    };
    Ok(ShapeBinding {
        x,
        program: read_program(reader)?,
    })
}

/// Deserialize a compiled expression and RE-PROVE it stack-safe — the untrusted-instrs hardening. The
/// instr count is capped at `MAX_INSTRS` before allocating; each opcode is validated in range; then
/// `expr::validate_program` re-derives the depth and rejects any stream that would underflow / overflow
/// `eval_expr` per frame (a false `depth` a hostile blob might have claimed is never trusted — it is
/// recomputed).
fn read_program(reader: &mut Reader) -> Result<ExprProgram, WireError> {
    let spelling = match reader.u8()? {
        0 => None,
        1 => Some(VarSpelling::X),
        2 => Some(VarSpelling::T),
        3 => Some(VarSpelling::S),
        _ => return Err(WireError::BadProgram(reader.i)),
    };
    let count = reader.uvarint()? as usize;
    if count > expr::MAX_INSTRS {
        return Err(WireError::BadProgram(reader.i));
    }
    let mut instrs = Vec::with_capacity(count);
    for _ in 0..count {
        instrs.push(read_instr(reader)?);
    }
    let depth = expr::validate_program(&instrs).ok_or(WireError::BadProgram(reader.i))?;
    Ok(ExprProgram {
        instrs,
        depth,
        spelling,
    })
}

fn read_instr(reader: &mut Reader) -> Result<Instr, WireError> {
    let opcode = reader.u8()?;
    Ok(match opcode {
        0 => Instr::Push(reader.f32()?),
        1 => Instr::LoadVar,
        2 => Instr::Add,
        3 => Instr::Sub,
        4 => Instr::Mul,
        5 => Instr::Div,
        6 => Instr::Pow,
        7 => Instr::Neg,
        8 => Instr::Sin,
        9 => Instr::Cos,
        10 => Instr::Sqrt,
        11 => Instr::Abs,
        12 => Instr::Exp,
        13 => Instr::Sign,
        14 => Instr::Max,
        15 => Instr::Min,
        16 => Instr::Step,
        17 => Instr::Mix,
        18 => Instr::Clamp,
        19 => Instr::Select,
        _ => return Err(WireError::BadProgram(reader.i)),
    })
}

// ── Fields (config-wire-fields, v1.1) — decode ──────────────────────────────────────────────────────

/// Decode the `fields` section — always ATLAS-CELL spans (the wire has no FILE-mode representation,
/// OQ2): `sprite` is unconditionally `Some`, `texture_id` defaults to 0 (unused — FILE mode never
/// reaches here). E1–E5 validation re-runs downstream in `from_parts`, not here — `decode` only
/// reconstructs the raw struct (mirrors `read_scenery`/`read_text`).
fn read_fields(reader: &mut Reader) -> Result<Vec<FieldSpan>, WireError> {
    let count = reader.uvarint()? as usize;
    let mut fields = Vec::new();
    for _ in 0..count {
        fields.push(read_field_span(reader)?);
    }
    Ok(fields)
}

fn read_field_span(reader: &mut Reader) -> Result<FieldSpan, WireError> {
    let flags = reader.u8()?;
    let start = reader.qm()?;
    let end = if flags & 0b1 != 0 {
        Some(reader.qm()?)
    } else {
        None
    };
    let side_byte = reader.u8()?;
    let side = Side::try_from(side_byte).map_err(|_| WireError::Truncated(reader.i))?;
    let sprite = reader.u16()?;
    let cell_span = if flags & 0b10 != 0 {
        [reader.uvarint()?, reader.uvarint()?]
    } else {
        [1, 1]
    };
    Ok(FieldSpan {
        start,
        end,
        side,
        texture_id: 0, // FILE mode cannot reach the wire (OQ2) — unused default
        sprite: Some(sprite),
        cell_span,
    })
}

/// Decode the `fields_atlas` section (v1.2, field-owned atlas) — the `write_fields_atlas` twin: NO
/// presence byte, inferred from whether `fields` (just decoded) is empty. `fields` empty ⇒ nothing was
/// written ⇒ read nothing, `None`. `fields` non-empty ⇒ a validly-encoded blob always has the 4 uvarints
/// here (`encode` refused otherwise) — an adversarial/truncated blob short of them fails loud via the
/// underlying `uvarint()`'s own bound-before-read guard (W1), same as every other section. E5/E6
/// (`validate_field_atlas_cells`) re-validates the grid dims + cell fit downstream in `from_parts`, not
/// here — `decode` only reconstructs the raw value (mirrors `read_fields`).
fn read_fields_atlas(
    reader: &mut Reader,
    fields: &[FieldSpan],
) -> Result<Option<AtlasGrid>, WireError> {
    if fields.is_empty() {
        return Ok(None);
    }
    Ok(Some(AtlasGrid {
        cols: reader.uvarint()?,
        rows: reader.uvarint()?,
        px_width: reader.uvarint()?,
        px_height: reader.uvarint()?,
    }))
}

// ── Text (engine-text-wire, v2) — decode ────────────────────────────────────────────────────────────

/// Decode one glyph: `id` + atlas-px `x,y` (`u8`) derive the UV rect via the SAME formula `write_glyph`
/// proved exact (`{x,y,x+width,y+height}/scale`); the 5 remaining metrics are bare `sv`.
fn read_glyph(reader: &mut Reader, scale_w: f32, scale_h: f32) -> Result<GlyphRecord, WireError> {
    let id = reader.uvarint()?;
    let x = f32::from(reader.u8()?);
    let y = f32::from(reader.u8()?);
    let xoffset = reader.svarint()? as f32;
    let yoffset = reader.svarint()? as f32;
    let width = reader.svarint()? as f32;
    let height = reader.svarint()? as f32;
    let xadvance = reader.svarint()? as f32;
    Ok(GlyphRecord {
        id,
        u0: x / scale_w,
        v0: y / scale_h,
        u1: (x + width) / scale_w,
        v1: (y + height) / scale_h,
        xoffset,
        yoffset,
        width,
        height,
        xadvance,
    })
}

fn read_font(reader: &mut Reader) -> Result<FontConfig, WireError> {
    let scale_w = reader.f32()?;
    let scale_h = reader.f32()?;
    let line_height = reader.svarint()? as f32;
    let base = reader.svarint()? as f32;
    let count = reader.uvarint()? as usize;
    let mut glyphs = Vec::new();
    for _ in 0..count {
        glyphs.push(read_glyph(reader, scale_w, scale_h)?);
    }
    Ok(FontConfig {
        scale_w,
        scale_h,
        line_height,
        base,
        glyphs,
    })
}

/// The `read_animate` twin — iterates `TextPropKind::ALL` (4 bits), calling the SAME `read_prop_anim` leaf.
fn read_text_animate(reader: &mut Reader) -> Result<TextAnimation, WireError> {
    let mask = reader.u8()?;
    let mut animate = TextAnimation::default();
    for (bit, &kind) in TextPropKind::ALL.iter().enumerate() {
        if mask & (1 << bit) != 0 {
            *animate.get_mut(kind) = Some(read_prop_anim(reader, Grain::Metre)?);
        }
    }
    Ok(animate)
}

/// The `read_shape` twin (identical flag layout to `SceneryShape` — see `write_text_shape`); reuses
/// `read_binding`/`driver_from` verbatim.
fn read_text_shape(reader: &mut Reader) -> Result<TextShape, WireError> {
    let flags = reader.u8()?;
    let mut shape = TextShape::default();
    if flags & 0b1 != 0 {
        let param_flags = reader.u8()?;
        let range = [reader.f32()?, reader.f32()?];
        let over = reader.qm()?;
        let at = reader.qm()?;
        shape.t = Some(ShapeParam {
            range,
            driver: driver_from(param_flags),
            at,
            over,
            looped: param_flags & 0b10 != 0,
        });
    }
    if flags & 0b10 != 0 {
        shape.s = Some(read_binding(reader)?);
    }
    if flags & 0b100 != 0 {
        shape.lateral = Some(read_binding(reader)?);
    }
    if flags & 0b1000 != 0 {
        shape.elevation_m = Some(read_binding(reader)?);
    }
    Ok(shape)
}

fn read_road_label(reader: &mut Reader, prev_s: f32) -> Result<RoadLabel, WireError> {
    let header = reader.u8()?;
    let s = prev_s + reader.qm()?;
    let lateral = reader.qm()?;
    let elevation_m = reader.qm()?;
    let height_m = reader.qm()?;
    let color = [
        f32::from(reader.u8()?) / 255.0,
        f32::from(reader.u8()?) / 255.0,
        f32::from(reader.u8()?) / 255.0,
    ];
    let text = reader.string()?;
    let animate = if header & 0b1 != 0 {
        Some(read_text_animate(reader)?)
    } else {
        None
    };
    let shape = if header & 0b10 != 0 {
        Some(read_text_shape(reader)?)
    } else {
        None
    };
    Ok(RoadLabel {
        s,
        lateral,
        elevation_m,
        height_m,
        color,
        text,
        animate,
        shape,
    })
}

fn read_text(reader: &mut Reader) -> Result<TextConfig, WireError> {
    let font = read_font(reader)?;
    let label_count = reader.uvarint()? as usize;
    let mut labels = Vec::new();
    let mut prev_s = 0.0;
    for _ in 0..label_count {
        let label = read_road_label(reader, prev_s)?;
        prev_s = label.s;
        labels.push(label);
    }
    Ok(TextConfig { font, labels })
}

fn driver_from(flags: u8) -> Driver {
    if flags & 1 == 1 {
        Driver::Time
    } else {
        Driver::Distance
    }
}
fn preset_from(bits: u8) -> Preset {
    match bits & 3 {
        0 => Preset::Gentle,
        1 => Preset::Wobbly,
        2 => Preset::Stiff,
        _ => Preset::NoWobble,
    }
}
fn waveform_from(flags: u8) -> Waveform {
    if flags & 1 == 1 {
        Waveform::Triangle
    } else {
        Waveform::Sine
    }
}
