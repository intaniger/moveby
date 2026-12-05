//! The binary track file: a pure `encode`/`decode` pair for `EngineConfig`, behind a native `cargo test`
//! seam (Core Principle 1 / PRINCIPLES §8), no `JsValue` in the path. `Engine::from_config_bytes` wraps
//! `decode`. Zero third-party deps (Core Principle 1).
//!
//! THE FRAME. A format byte (`WIRE_VERSION`), then one section for each layer the track declares:
//!
//! ```text
//!   05 │ tag u8 · layout u8 · length uvarint · payload (length bytes) │ …next section
//!
//!   tag  1  ROUTE     required
//!                       v1: polyline string · elevation string ("" = level)
//!                       v2: form 1, points:   flags · count · [lat · lng · height] per point
//!                           form 2, segments: count · [length · turn · rise] per segment
//!                       v3: v2's payload · the track's view distance in centimetres
//!                           (written only when the road sets it — view-distance.md)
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
//! ROUTE version 2 is the road file's numeric route (road-file, decision 3): no text codec inside the
//! bytes. Its layout and grains are in `route/wire.rs`. A polyline writes version 1, as before, so a
//! committed track re-encodes byte for byte.
//!
//! PAYLOADS are schema-positional (no field names), each scalar a **fixed-point varint** (quantize →
//! zig-zag → 8-bit LEB128, sharing `varint::zigzag`), with presence bytes that elide defaults.
//!
//! LOSSY-BUT-BOUNDED (the correctness contract, Core Principle 2): a scalar quantizes to
//! `q(v) = round(v·S)/S`, so `|v − q(v)| ≤ ½·grain`, ABSOLUTE and input-independent. Grains: metre → cm
//! (×100), degree → 0.1° (×10), lane colour → 8-bit (×255). `scale` stays
//! `float32` — its 6-order sky-drop-sentinel range (`0.00001…10`) defeats a cm grid.
//!
//! FAIL-LOUD at the boundary (Core Principle 3 / PRINCIPLES §7): the decoded blob may be UNTRUSTED (a
//! fetched config, unlike the build-baked polyline strings), so every byte fault surfaces as a `WireError`
//! with a short STABLE code — never a panic, never an empty-as-success render. The reader bounds every
//! read against its section and caps every varint (`varint.rs`).
//!
//! NO ANIMATION (lib-retire-animation). Bits 0–2 of an object's header and bits 0–1 of a label's header
//! once carried animation channels. They are reserved: a set bit is `WIRE_ANIM`.
//!
//! TEXT. The glyph UV rect is PX-DERIVE, not quantized like everything else — atlas-px `x,y` ride as
//! `u8`, and `u0,v0,u1,v1` are recomputed at decode via `{x,y,x+width,y+height}/scale`. This is
//! BYTE-EXACT (not merely bounded), because a POT (power-of-two) `scaleW`/`scaleH` divides/multiplies an
//! f32 with NO mantissa rounding — `encode` proves this per font (`is_pot_scale`) and per glyph (an
//! integer, in-range `x,y`, and that the stored `u1`/`v1` is EXACTLY what the derive formula
//! reconstructs), refusing fail-loud (`W7`, `GlyphMetric`) when a font doesn't fit the scheme. Everything
//! else on a label is the same metre grain as scenery.
//!
//! FIELDS are atlas-cell only: a FILE-mode span (`sprite: None`) rejects the whole list (`W5`); there is
//! no mode bit, `sprite` is always present and `texture_id` never crosses the seam. Author order is
//! preserved (`start` is a plain quantum, not a delta); `resolve_and_validate_fields` sorts downstream.

// `wasm_bindgen` is reached ONLY by the two exports below, `encode_config_bytes` (studio) and
// `encode_track_bytes` (tooling); gate the import with them so the lean `dist-core` flavor has no
// unused-import warning (engine-build-flavors RFC).
#[cfg(any(feature = "studio", feature = "tooling"))]
use wasm_bindgen::prelude::*;


use crate::base::atlas::AtlasGrid;
use crate::base::varint::write_uvarint;
use crate::base::wire::{
    Reader, SECTION_VERSION_V1, SECTION_VERSION_V2, SECTION_VERSION_V3, WireError,
};
use crate::contract::EngineConfig;
use crate::layers::field::wire::{
    field_spans_from_records, read_fields, read_fields_atlas, write_fields, write_fields_atlas,
};
use crate::layers::scenery::schema::SceneryConfig;
use crate::layers::scenery::wire::{
    read_scenery, section_version as scenery_section_version, write_scenery,
    write_scenery_placed,
};
use crate::layers::text::schema::{FontConfig, GlyphRecord, TextConfig};
use crate::layers::text::wire::{
    read_text, section_version as text_section_version, write_text, write_text_placed,
};
use crate::route::track::horizontal_length;
use crate::route::wire::{
    lane_spans_from_records, read_lanes, read_route, route_from_numbers, write_lanes, write_route,
};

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

    // The route's form decides its section's layout version: 1 for a polyline, 2 for the numeric
    // forms, 3 when the config also carries the track's view distance.
    let mut route = Vec::new();
    let route_version = write_route(&mut route, &config.route, config.view_distance)?;
    write_section(&mut buf, SectionTag::Route, route_version, &route);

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


// ── The track of a road file ────────────────────────────────────────────────────────────────────

/// A font's header, as the build gives it: `scale_w`, `scale_h`, `line_height`, `base`.
const FONT_HEADER: usize = 4;
/// A glyph's numbers, as the build gives it: `id`, `x`, `y`, `width`, `height`, `xoffset`,
/// `yoffset`, `xadvance`.
const FONT_GLYPH: usize = 8;

/// The track of a road file (road-file, decision 8), with the atlas and the font that
/// `packages/moveby-build` gives beside it (moveby-build, decision 82): the format byte, then the
/// ROUTE, LANES and FIELD sections from the numbers that `readRoad` gives, the SCENERY section from a
/// sprite grid, and the TEXT section from a font. The reader has checked the road; this function only
/// shapes the numbers and encodes them. A lane span that runs to the route's end takes the length of
/// THIS route, measured as `from_parts` measures it. `field_grid` is the grid of the field tiles
/// (`atlas.json`); it is written only when there is a field span.
///
/// `sprite_grid` is empty, or the four numbers of the sprite atlas. `font` is empty, or its header,
/// then eight numbers per glyph, all in atlas pixels (a BMFont's numbers, as a font tool writes them).
/// Empty gives no SCENERY section and no TEXT section, so a road with neither gives the bytes it gave
/// before moveby-build. A section that is written holds its grid or its font alone: no sprite, no
/// object, no label and no placed row. The page's engine takes the placed rows from the scene module
/// at load (decision 66).
///
/// Numbers that do not have a layout are refused (`W5`, with the member: `"road"`, `"sprite_grid"` or
/// `"font"`). So is a font the wire cannot carry byte-exact (`W7`, `layers/text/wire.rs`).
/// `view_distance` is the road file's `viewDistance` (view-distance.md): `Some(metres)` writes the
/// ROUTE section as version 3 with the value in centimetres; `None` gives the bytes the road always
/// gave (version 2).
#[allow(clippy::too_many_arguments)]
pub fn encode_track(
    route: &[i32],
    lane_records: &[f32],
    field_records: &[f32],
    field_grid: AtlasGrid,
    sprite_grid: &[u32],
    font: &[f32],
    view_distance: Option<f32>,
) -> Result<Vec<u8>, WireError> {
    let refused = || WireError::Unsupported("road");
    let route = route_from_numbers(route).ok_or_else(refused)?;
    let segments = route.to_segments().map_err(|_| refused())?;
    if segments.is_empty() {
        return Err(refused());
    }
    let lane_spans = lane_spans_from_records(lane_records, horizontal_length(&segments))
        .ok_or_else(refused)?;
    let fields = field_spans_from_records(field_records).ok_or_else(refused)?;
    let fields_atlas = (!fields.is_empty()).then_some(field_grid);
    encode(&EngineConfig {
        route,
        fields,
        fields_atlas,
        lane_spans,
        scenery: scenery_from_grid(sprite_grid)?,
        text: text_from_font(font)?,
        view_distance,
    })
}

/// The SCENERY section from a sprite grid: the grid alone. An empty slice gives no section.
fn scenery_from_grid(sprite_grid: &[u32]) -> Result<Option<SceneryConfig>, WireError> {
    if sprite_grid.is_empty() {
        return Ok(None);
    }
    let &[cols, rows, px_width, px_height] = sprite_grid else {
        return Err(WireError::Unsupported("sprite_grid"));
    };
    Ok(Some(SceneryConfig {
        atlas: AtlasGrid {
            cols,
            rows,
            px_width,
            px_height,
        },
        sprites: Vec::new(),
        objects: Vec::new(),
        assets: Vec::new(),
        placed: Vec::new(),
    }))
}

/// The TEXT section from a BMFont's numbers: the font alone. An empty slice gives no section.
///
/// The header is `scale_w`, `scale_h`, `line_height` and `base`. Then eight numbers per glyph, in the
/// order of a BMFont `chars` entry. Rust derives each glyph's rect in the atlas: `u0 = x / scale_w`,
/// and the other three the same way (`v0 = y / scale_h`, `u1 = (x + width) / scale_w`,
/// `v1 = (y + height) / scale_h`). The studio divides in JavaScript (`decode.rs`). The derive is
/// byte-exact for a power-of-two scale, and the wire refuses every other font (`is_pot_scale`, `W7`).
/// It also refuses a glyph whose metric is not a whole pixel. What is left is the glyph's `id`: a
/// codepoint, a whole number that a `u32` holds (`req_u32`'s rule, for a number that arrives as an
/// `f32`). The cast would saturate past that range in silence.
fn text_from_font(font: &[f32]) -> Result<Option<TextConfig>, WireError> {
    if font.is_empty() {
        return Ok(None);
    }
    let Some((header, mut numbers)) = font.split_first_chunk::<FONT_HEADER>() else {
        return Err(WireError::Unsupported("font"));
    };
    let [scale_w, scale_h, line_height, base] = *header;
    let mut glyphs = Vec::with_capacity(font.len() / FONT_GLYPH);
    while let Some((&[id, x, y, width, height, xoffset, yoffset, xadvance], rest)) =
        numbers.split_first_chunk::<FONT_GLYPH>()
    {
        if id.fract() != 0.0 || !(0.0..u32::MAX as f32).contains(&id) {
            return Err(WireError::Unsupported("font"));
        }
        numbers = rest;
        glyphs.push(GlyphRecord {
            id: id as u32,
            u0: x / scale_w,
            v0: y / scale_h,
            u1: (x + width) / scale_w,
            v1: (y + height) / scale_h,
            xoffset,
            yoffset,
            width,
            height,
            xadvance,
        });
    }
    // What is left is fewer than eight numbers: a glyph record cut short.
    if !numbers.is_empty() {
        return Err(WireError::Unsupported("font"));
    }
    Ok(Some(TextConfig {
        font: FontConfig {
            scale_w,
            scale_h,
            line_height,
            base,
            glyphs,
        },
        labels: Vec::new(),
        placed: Vec::new(),
    }))
}

/// The TOOLING export (road-file, decisions 8 and 79; moveby-build, decision 82): `encode_track` for
/// the build, in Node. It is the one export of the `tooling` flavor, and no page's `.wasm` has it. The
/// four numbers after the records are the field grid. Then the sprite grid (empty, or four numbers),
/// then the font (empty, or its header and its glyphs).
// Positional typed arrays by decision (road-file, option D): no key name crosses the boundary, and a
// builder class was declined for this one caller (option F).
#[cfg(feature = "tooling")]
#[allow(clippy::too_many_arguments)]
#[wasm_bindgen]
pub fn encode_track_bytes(
    route: &[i32],
    lane_records: &[f32],
    field_records: &[f32],
    cols: u32,
    rows: u32,
    px_width: u32,
    px_height: u32,
    sprite_grid: &[u32],
    font: &[f32],
    view_distance: Option<f32>,
) -> Result<Vec<u8>, JsError> {
    let field_grid = AtlasGrid {
        cols,
        rows,
        px_width,
        px_height,
    };
    encode_track(
        route,
        lane_records,
        field_records,
        field_grid,
        sprite_grid,
        font,
        view_distance,
    )
    .map_err(|error| JsError::new(error.code()))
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
    let mut view_distance = None;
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
        // committed version-1 track stays byte-identical. road-file: ROUTE reads version 1 (the
        // polyline strings) and version 2 (points or segments as numbers). view-distance.md:
        // ROUTE version 3 appends the track's view distance to a version-2 payload.
        let known = match section {
            SectionTag::Scenery | SectionTag::Text => {
                version == SECTION_VERSION_V1 || version == SECTION_VERSION_V2
            }
            SectionTag::Route => {
                version == SECTION_VERSION_V1
                    || version == SECTION_VERSION_V2
                    || version == SECTION_VERSION_V3
            }
            _ => version == SECTION_VERSION_V1,
        };
        if !known {
            return Err(WireError::Version(version));
        }
        let len = reader.uvarint()? as usize;
        let mut payload = reader.sub(len)?; // nothing below can read past this section
        match section {
            SectionTag::Route => {
                let (input, view) = read_route(&mut payload, version)?;
                route = Some(input);
                view_distance = view;
            }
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

    let route = route.ok_or(WireError::Route)?;
    Ok(EngineConfig {
        route,
        fields,
        fields_atlas,
        lane_spans,
        scenery,
        text,
        view_distance,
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

