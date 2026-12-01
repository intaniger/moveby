//! BASE wire — the byte-level primitives of the track-file codec (engine-config-wire): the
//! fail-loud `WireError`, the bounds-checked `Reader` (its WHOLE impl stays in this one
//! file), the fixed-point grains, and the quantize/write primitives. The frame that calls
//! the owners lives in `config_wire.rs`; the owners call THESE primitives — no cycle.

use crate::base::varint::{read_svarint, read_uvarint, write_svarint, write_uvarint};

/// Why a config-wire blob was rejected — the byte-fault classes the JS-object `Reflect::get` path cannot
/// have. A pure Rust error carrying the offending byte for tests/diagnostics; `from_config_bytes`
/// maps it to a short STABLE `.code()` across the WASM seam (never the byte, never English prose — the
/// `ElevationMismatch` precedent). What `encode` cannot carry shares the `Unsupported` arm.
#[derive(Debug, PartialEq)]
pub enum WireError {
    /// W1 — a truncated / over-length varint, a length or count running past the file or its section,
    /// an out-of-range enum byte or keyframe count (no finer variant exists — W1 is the malformed-value
    /// bucket), or invalid UTF-8. Carries the byte index; for an invalid value it is the byte AFTER the
    /// one that failed.
    Truncated(usize),
    /// W2 — bytes remain inside a section after its content.
    Trailing(usize),
    /// W3 — an unknown format byte, or a section layout version this reader does not know.
    Version(u8),
    /// W5 — a `fields` entry in FILE mode (`sprite: None`); the wire is ATLAS-CELL-only. `encode` refuses
    /// it fail-loud rather than silently dropping it (§7). Carries which member (`"fields"`). Also a
    /// non-empty `fields` with `fields_atlas: None`: a span cannot be read without a grid. Carries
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
    /// W8 — a section the frame does not allow: tag 0, a tag nothing reads, a repeated or
    /// out-of-order tag, or a list section with no entry (an empty list is written as no section).
    /// Carries the tag byte.
    Section(u8),
    /// W9 — no ROUTE section. Every track has a route, because the camera follows it.
    Route,
    /// W10 — an object or a label header with an animation bit set (lib-retire-animation: the engine
    /// has no animation). Carries the header's byte index.
    Anim(usize),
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
            WireError::Anim(_) => "WIRE_ANIM",
        }
    }
}

/// The fixed-point category a property's endpoints / amplitude quantize under. `Scale` is the ONE `F32`
/// (its sky-drop-sentinel range defeats a cm grid — the module-doc contract).
#[derive(Clone, Copy)]
pub(crate) enum Grain {
    Metre,
    Degree,
    F32,
}

/// A geometric property's grain, by kind (the RFC grain-by-slot rule). Angles → degree, `scale` → f32,
/// the three positional props → metre.
// Fixed-point grains (OQ4). `scale` is deliberately NOT quantized (carried as `f32`); see the module doc.
const METRE_SCALE: f32 = 100.0; // metre → cm
const DEGREE_SCALE: f32 = 10.0; // degree → 0.1°
const SECOND_SCALE: f32 = 100.0; // second → 0.01 s

// The rotation origin's grain: a [0,1]-bounded fraction, the divider_color u8-fraction idiom
// re-tuned to 254 (not 255) — 254 = 2×127 is exactly divisible by 2, so 0.5·254 = 127.0 exactly, and
// 127.0/254.0 is the correctly-rounded IEEE-754 division of an exactly-representable quotient (0.5),
// hence exact. 0 and 1 round-trip trivially exact too. So the studio's 3x3 anchor-grid's nine
// {0,0.5,1}^2 points survive quantization byte-for-byte; every other value is bounded to ≤1/254.
const ORIGIN_SCALE: f32 = 254.0;

// ── Encode primitives ───────────────────────────────────────────────────────────────────────────────

pub(crate) fn qm(buf: &mut Vec<u8>, v: f32) {
    write_svarint(buf, (v * METRE_SCALE).round() as i32);
}
pub(crate) fn qd(buf: &mut Vec<u8>, v: f32) {
    write_svarint(buf, (v * DEGREE_SCALE).round() as i32);
}
pub(crate) fn qs(buf: &mut Vec<u8>, v: f32) {
    write_svarint(buf, (v * SECOND_SCALE).round() as i32);
}
// A bounded, non-negative [0,1] fraction — unlike qm/qd/qs (unbounded deltas, hence signed zigzag
// varint), this fits a bare u8 with no varint machinery at all (the divider_color idiom).
pub(crate) fn qo(buf: &mut Vec<u8>, v: f32) {
    buf.push((v.clamp(0.0, 1.0) * ORIGIN_SCALE).round() as u8);
}
pub(crate) fn write_f32(buf: &mut Vec<u8>, v: f32) {
    buf.extend_from_slice(&v.to_le_bytes());
}
/// The section layout version of a SCENERY/TEXT payload WITHOUT placed data
/// (lib-world-objects Phase 3): the committed tracks' version. ONE home for both numbers — the
/// frame's `write_section`/`read_sections` and the two owners' `section_version` helpers read them
/// here, so a writer and a reader cannot drift.
pub const SECTION_VERSION_V1: u8 = 1;
/// The section layout version WITH the placed part appended (SCENERY: the asset table + the placed
/// entries; TEXT: the placed labels) after the version-1 bytes. SCENERY and TEXT accept both
/// versions; every other tag accepts `SECTION_VERSION_V1` only.
pub const SECTION_VERSION_V2: u8 = 2;

pub(crate) fn write_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}
pub(crate) fn write_str(buf: &mut Vec<u8>, s: &str) {
    write_uvarint(buf, s.len() as u32);
    buf.extend_from_slice(s.as_bytes());
}
pub(crate) fn put_grain(buf: &mut Vec<u8>, grain: Grain, v: f32) {
    match grain {
        Grain::Metre => qm(buf, v),
        Grain::Degree => qd(buf, v),
        Grain::F32 => write_f32(buf, v),
    }
}

/// A bounds-checked byte cursor over the (possibly UNTRUSTED) blob. Every accessor returns a `WireError`
/// on the buffer running short — never an index-past-the-end panic (Core Principle 3 / PRINCIPLES §7).
pub(crate) struct Reader<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) i: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn at_end(&self) -> bool {
        self.i == self.bytes.len()
    }

    /// A reader over the next `len` bytes; this reader moves past them. The new reader sees the same blob
    /// cut at the section's end, with the same cursor, so an offset in an error names the same byte either
    /// way. W1 when fewer than `len` bytes remain.
    pub(crate) fn sub(&mut self, len: usize) -> Result<Reader<'a>, WireError> {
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
    pub(crate) fn finish(&self) -> Result<(), WireError> {
        if !self.at_end() {
            return Err(WireError::Trailing(self.i));
        }
        Ok(())
    }

    pub(crate) fn u8(&mut self) -> Result<u8, WireError> {
        let byte = *self.bytes.get(self.i).ok_or(WireError::Truncated(self.i))?;
        self.i += 1;
        Ok(byte)
    }
    pub(crate) fn u16(&mut self) -> Result<u16, WireError> {
        let lo = u16::from(self.u8()?);
        let hi = u16::from(self.u8()?);
        Ok(lo | (hi << 8))
    }
    pub(crate) fn f32(&mut self) -> Result<f32, WireError> {
        let start = self.i;
        let end = start.checked_add(4).ok_or(WireError::Truncated(start))?;
        let slice = self
            .bytes
            .get(start..end)
            .ok_or(WireError::Truncated(start))?;
        self.i = end;
        Ok(f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }
    pub(crate) fn uvarint(&mut self) -> Result<u32, WireError> {
        read_uvarint(self.bytes, &mut self.i).ok_or(WireError::Truncated(self.i))
    }
    pub(crate) fn svarint(&mut self) -> Result<i32, WireError> {
        read_svarint(self.bytes, &mut self.i).ok_or(WireError::Truncated(self.i))
    }
    pub(crate) fn qm(&mut self) -> Result<f32, WireError> {
        Ok(self.svarint()? as f32 / METRE_SCALE)
    }
    pub(crate) fn qd(&mut self) -> Result<f32, WireError> {
        Ok(self.svarint()? as f32 / DEGREE_SCALE)
    }
    pub(crate) fn qs(&mut self) -> Result<f32, WireError> {
        Ok(self.svarint()? as f32 / SECOND_SCALE)
    }
    /// A bounded [0,1] fraction — a bare u8, no varint (the `qo` write-side twin, `ORIGIN_SCALE = 254`).
    /// NOT range-checked here: a hostile byte (255) decodes to a value slightly > 1.0, caught downstream
    /// by `validate_scenery`'s existing `SceneryError::Origin` (see `read_object`'s comment).
    pub(crate) fn qo(&mut self) -> Result<f32, WireError> {
        Ok(f32::from(self.u8()?) / ORIGIN_SCALE)
    }
    pub(crate) fn get_grain(&mut self, grain: Grain) -> Result<f32, WireError> {
        match grain {
            Grain::Metre => self.qm(),
            Grain::Degree => self.qd(),
            Grain::F32 => self.f32(),
        }
    }
    /// A length-prefixed UTF-8 string. Bound-before-read (a hostile length past the buffer ⇒ W1, never an
    /// OOM `with_capacity`), and invalid UTF-8 ⇒ W1 (never a `from_utf8` panic).
    pub(crate) fn string(&mut self) -> Result<String, WireError> {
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

