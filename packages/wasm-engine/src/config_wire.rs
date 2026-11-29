//! The binary track file: a pure `encode`/`decode` pair for `EngineConfig`, behind a native `cargo test`
//! seam (Core Principle 1 / PRINCIPLES §8), no `JsValue` in the path. `Engine::from_config_bytes` wraps
//! `decode`. Zero third-party deps (Core Principle 1).
//!
//! THE FRAME. A format byte (`WIRE_VERSION`), then one section for each layer the track declares:
//!
//! ```text
//!   05 │ tag u8 · layout u8 · length uvarint · payload (length bytes) │ …next section
//!
//!   tag  1  ROUTE     polyline string · elevation string ("" = level)        required
//!        2  LANES     count · lane spans
//!        3  FIELD     count · field spans · the field atlas grid
//!        4  SCENERY   atlas grid · sprites · objects
//!        5  TEXT      font · labels
//! ```
//!
//! Tags strictly ascend, so each appears at most once and a writer has one order. A layer the track does
//! not have has no section; an empty list is not written. Tags 6 and 7 are reserved. A payload is read
//! through a reader cut at its length, so one section cannot read into the next. The frame has no section
//! count and no end mark: a file cut exactly between two sections is a legal file with fewer layers.
//!
//! PAYLOADS are schema-positional (no field names), each scalar a **fixed-point varint** (quantize →
//! zig-zag → 8-bit LEB128, sharing `varint::zigzag`), with presence bytes that elide defaults.
//!
//! LOSSY-BUT-BOUNDED (the correctness contract, Core Principle 2): a scalar quantizes to
//! `q(v) = round(v·S)/S`, so `|v − q(v)| ≤ ½·grain`, ABSOLUTE and input-independent. Grains: metre → cm
//! (×100), degree → 0.1° (×10), second → 0.01 s (×100), lane colour → 8-bit (×255). `scale` stays
//! `float32` — its 6-order sky-drop-sentinel range (`0.00001…10`) defeats a cm grid.
//!
//! FAIL-LOUD at the boundary (Core Principle 3 / PRINCIPLES §7): the decoded blob may be UNTRUSTED (a
//! fetched config, unlike the build-baked polyline strings), so every byte fault surfaces as a `WireError`
//! with a short STABLE code — never a panic, never an empty-as-success render. The reader bounds every
//! read against its section, caps every varint (`varint.rs`), and re-proves a decoded shape program is
//! stack-safe (`expr::validate_program`) so `eval_expr` can't underflow-panic per frame on a hostile blob.
//!
//! WIRE-vs-STRUCT. The Rust `PropertyAnimation` is always a desugared keyframe chain (`decode.rs`: legacy
//! `{from,to,at}` → the `n = 1` chain), so the wire carries the chain form only. `ShapeBinding` holds a
//! COMPILED `ExprProgram`, not the source string ("the string never lives in the engine", `expr.rs`), so
//! the wire carries the compiled program (opcodes + `Push` f32 + `spelling`; `depth` is re-derived, so a
//! hostile blob can't assert a false one).
//!
//! TEXT. The glyph UV rect is PX-DERIVE, not quantized like everything else — atlas-px `x,y` ride as
//! `u8`, and `u0,v0,u1,v1` are recomputed at decode via `{x,y,x+width,y+height}/scale`. This is
//! BYTE-EXACT (not merely bounded), because a POT (power-of-two) `scaleW`/`scaleH` divides/multiplies an
//! f32 with NO mantissa rounding — `encode` proves this per font (`is_pot_scale`) and per glyph (an
//! integer, in-range `x,y`, and that the stored `u1`/`v1` is EXACTLY what the derive formula
//! reconstructs), refusing fail-loud (`W7`, `GlyphMetric`) when a font doesn't fit the scheme. Everything
//! else on a label is the same metre grain as scenery, reusing its leaf codecs
//! (`write_prop_anim`/`write_program`) behind a `TextPropKind`-iterating wrapper.
//!
//! FIELDS are atlas-cell only: a FILE-mode span (`sprite: None`) rejects the whole list (`W5`); there is
//! no mode bit, `sprite` is always present and `texture_id` never crosses the seam. Author order is
//! preserved (`start` is a plain quantum, not a delta); `resolve_and_validate_fields` sorts downstream.

// `wasm_bindgen` is reached ONLY by the studio-only `encode_config_bytes` export below; gate the import
// with it so the lean `dist-core` flavor has no unused-import warning (engine-build-flavors RFC).
#[cfg(feature = "studio")]
use wasm_bindgen::prelude::*;


use crate::base::varint::write_uvarint;
use crate::base::wire::{write_str, Reader, WireError, SECTION_VERSION_V1};
use crate::contract::EngineConfig;
use crate::layers::field::wire::{read_fields, read_fields_atlas, write_fields, write_fields_atlas};
use crate::layers::scenery::wire::{
    read_scenery, section_version as scenery_section_version, write_scenery,
    write_scenery_placed,
};
use crate::layers::text::wire::{
    read_text, section_version as text_section_version, write_text, write_text_placed,
};
use crate::route::wire::{read_lanes, read_route, write_lanes};

/// The format byte that leads every file. `decode` rejects any other value (`WireError::Version`), so a
/// reader never misreads a file of another format. The frame after it is in the module doc.
pub const WIRE_VERSION: u8 = 5;

/// What a section holds. The discriminant is the tag byte on the wire. Tag 0 is never valid; 6 (STATE)
/// and 7 (SCENE) are reserved. `Engine::layers` reports a loaded track with the same tags.
#[derive(Clone, Copy)]
pub(crate) enum SectionTag {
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


// ── Encode ────────────────────────────────────────────────────────────────────────────────────────

/// Encode an `EngineConfig` to the wire: the format byte, then one section for each layer the config
/// declares, in tag order. A layer the config does not have writes no section. `encode`'s input is the
/// TRUSTED construction config (studio-authored / decoded), so saturating casts are fine here — the
/// adversarial hardening is all on `decode`. A member the wire cannot carry fails loud.
pub fn encode(config: &EngineConfig) -> Result<Vec<u8>, WireError> {
    let mut buf = vec![WIRE_VERSION];

    let mut route = Vec::new();
    write_route(&mut route, config);
    write_section(&mut buf, SectionTag::Route, SECTION_VERSION_V1, &route);

    if !config.lane_spans.is_empty() {
        let mut lanes = Vec::new();
        write_lanes(&mut lanes, &config.lane_spans);
        write_section(&mut buf, SectionTag::Lanes, SECTION_VERSION_V1, &lanes);
    }
    // The field spans and their atlas share one section: the atlas is only readable beside the spans.
    if !config.fields.is_empty() {
        let mut field = Vec::new();
        write_fields(&mut field, &config.fields)?;
        write_fields_atlas(&mut field, &config.fields, config.fields_atlas)?;
        write_section(&mut buf, SectionTag::Field, SECTION_VERSION_V1, &field);
    }
    if let Some(scenery) = &config.scenery {
        let mut payload = Vec::new();
        write_scenery(&mut payload, scenery);
        // lib-world-objects: a config with placed data appends the placed part and rides a
        // version-2 section; a committed placed-free config re-encodes byte-identical (version 1).
        let version = scenery_section_version(scenery);
        if version > SECTION_VERSION_V1 {
            write_scenery_placed(&mut payload, scenery);
        }
        write_section(&mut buf, SectionTag::Scenery, version, &payload);
    }
    if let Some(text) = &config.text {
        let mut payload = Vec::new();
        write_text(&mut payload, text)?;
        let version = text_section_version(text);
        if version > SECTION_VERSION_V1 {
            write_text_placed(&mut payload, text);
        }
        write_section(&mut buf, SectionTag::Text, version, &payload);
    }
    Ok(buf)
}

/// The route payload: the polyline string, then the elevation string (`""` = no elevation channel, the
/// engine's own absent → level canonicalization).
pub(crate) fn write_route(buf: &mut Vec<u8>, config: &EngineConfig) {
    write_str(buf, &config.polyline);
    write_str(buf, config.elevation.as_deref().unwrap_or(""));
}

fn write_section(buf: &mut Vec<u8>, tag: SectionTag, version: u8, payload: &[u8]) {
    buf.push(tag as u8);
    buf.push(version);
    write_uvarint(buf, payload.len() as u32);
    buf.extend_from_slice(payload);
}

/// The studio EXPORT seam: decode the LIVE JS-object config through the SAME
/// `decode.rs` path `new` uses, then `encode` it to X2 bytes. ONE Rust codec, BOTH directions — there is
/// no TS encoder twin, so there is no codec-twin drift to guard (the class of bug the twin discipline
/// exists to prevent is dissolved, not mitigated). Byte-exact with `from_config_bytes` by construction:
/// the `decode(encode(cfg)) == cfg` round-trip proves the pair inverse. A malformed config throws the
/// `decode.rs` field code; a member the wire cannot carry (a FILE-mode field span) throws
/// `WIRE_UNSUPPORTED`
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


// ── Decode ────────────────────────────────────────────────────────────────────────────────────────

/// Decode a blob back to an `EngineConfig` — the untrusted-input entry (`from_config_bytes` wraps this).
/// The round-trip identity holds for in-scope configs (the encode side rejects the rest — a FILE-mode
/// `fields` span, or a non-atlas-cell glyph metric).
pub fn decode(bytes: &[u8]) -> Result<EngineConfig, WireError> {
    let mut reader = Reader { bytes, i: 0 };
    let version = reader.u8()?;
    if version != WIRE_VERSION {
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
        // lib-world-objects: SCENERY and TEXT carry a layout version of their own — version 2
        // appends the placed part (assets + placed entries / placed labels) after the version-1
        // bytes. Every other tag (and those two at version 1) reads exactly as before, so a
        // committed version-1 track stays byte-identical.
        let known = match section {
            SectionTag::Scenery | SectionTag::Text => version == SECTION_VERSION_V1 || version == 2,
            _ => version == SECTION_VERSION_V1,
        };
        if !known {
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
            SectionTag::Scenery => scenery = Some(read_scenery(&mut payload, version)?),
            SectionTag::Text => text = Some(read_text(&mut payload, version)?),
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

