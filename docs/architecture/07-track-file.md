# 7. The track file, byte by byte

[↑ All documents](README.md) · [Word list](README.md#the-words-in-these-documents) · [← 6. Coupling](06-coupling.md) · [8. From WebAssembly to the GPU →](08-wasm-to-gpu.md)

## In short

A track file is one format byte, then one section for each layer that the track has. Each section is a
tag, a layout version, a length and a payload. The tags must go up: 1, then 2, and so on. SCENERY and
TEXT have a second layout version, 2, which adds the placed objects and labels after the version-1 bytes. Inside a
payload, numbers are small varints in fixed units (1 cm, 0.1°, 0.01 s). This page takes
`tests/fixtures/home.bin` (343 B) apart, and lists what the reader checks at each step.

## The frame

```text
 ┌────┬─────┬────────┬─────────────┬──────────────┬─────┬────────┬─────────────┬──────────────┬───
 │ 05 │ tag │ layout │ length      │ payload      │ tag │ layout │ length      │ payload      │ …
 │    │ u8  │ u8     │ uvarint     │ length bytes │ u8  │ u8     │ uvarint     │ length bytes │
 └────┴─────┴────────┴─────────────┴──────────────┴─────┴────────┴─────────────┴──────────────┴───
  format  └──────────── one section ───────────────┘

 tag 1 ROUTE (required) · 2 LANES · 3 FIELD · 4 SCENERY · 5 TEXT · 6, 7 reserved
 layout 1 for every tag · 2 also for SCENERY and TEXT
```

**A comparison.** Protobuf. A section is like a protobuf field: a key, a length and the bytes. Two
differences. The tags must strictly go up, so each layer has one place and a file has one byte form.
And inside a payload the values have fixed positions, with no field numbers.

## `home.bin`, cut into its sections

```text
offset  bytes                                    meaning
──────  ───────────────────────────────────────  ─────────────────────────────────────────────
     0  05                                       format 5
     1  01 01 14                                 ROUTE · layout 1 · 20 bytes follow
     4  10 "ewsrAoi`fR~qCre@"                    polyline: 16 characters, 2 GPS points
    21  02 "??"                                  elevation: 2 characters, one 0 for each point
    24  02 01 0e                                 LANES · layout 1 · 14 bytes follow
    27  01                                       1 lane span
    28  00 · d0 ac 20 · 03 · 00 · ff ff ff       start 0 m · end 2650 m · 3 lanes · dashed · white
    37  c8 01 · d8 04                            dash 1 m on · 3 m off
    41  03 01 0c                                 FIELD · layout 1 · 12 bytes follow
    44  01                                       1 field span
    45  00 · 00 · 02 · 00 00                     flags 0 · start 0 m · both sides · atlas cell 0
    51  02 02 80 04 80 04                        field atlas: 2 × 2 cells, 512 × 512 px
    56  04 01 9b 02                              SCENERY · layout 1 · 283 bytes follow
    60  08 08 80 08 80 08                        sprite atlas: 8 × 8 cells, 1024 × 1024 px
    66  05                                       5 sprites
    67  0a 00 · ac 02 ac 02 · 01 01              sprite 10 · 1.5 m × 1.5 m · 1 × 1 cell
   …    (4 more sprites)
   107  10                                       16 objects
   108  30 00 · 00 00 · 00 · e8 07 · …           object 0 (13 bytes, below)
   …    (15 more objects)
   342  (last byte)                              the file ends exactly at the end of SCENERY
```

There is no TEXT section, so `engine.layers()` is `[1, 2, 3, 4]`. Every section of `home.bin` is layout
1: the track has no placed data.

### One object, byte by byte

```text
30            header: bit 4 (scale is not 1) + bit 5 (rotation is not 0)
00            header 2: bit 0 would mean "rotation origin is not the default"
00 00         sprite 0 (u16, low byte first)
00            s − previous s = 0          → s = 0 m (the objects are sorted by s)
e8 07         lateral                     → 5.00 m
00 00 40 40   scale, a plain f32          → 3.0
90 1c         rotation                    → 180.0°
```

A field with its default value is not written. The header says which ones are there:

| Header bit | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|---|---|
| Means | animate | oscillate | shape | elevation | scale | rotation | pitch | roll |

Object 3 has header `9a` (bits 1, 3, 4, 7). It carries a roll of −30°, a lift of 9.4 m, and two
oscillators: roll ±7° every 0.5 s, and lateral ±1 m every 1.5 s.

### Layout 2: the placed part

A SCENERY or TEXT section uses layout 2 only when the track has placed data. Then the payload is the
layout-1 bytes, followed by one more part ([`layers/scenery/wire.rs:59-83`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/scenery/wire.rs#L59-L83),
[`layers/text/wire.rs:161-181`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/layers/text/wire.rs#L161-L181)):

```text
SCENERY, layout 2:  …layout-1 bytes… · asset count · (cell u16 · span cols · span rows) × n
                                      · placed count · (asset u16 · origin x · origin y) × n
TEXT, layout 2:     …layout-1 bytes… · placed count · (r g b bytes · text string) × n
```

A placed row holds no position: the position comes each frame in the value block
([3](03-engine-structs.md#the-value-block)). A track with no placed data writes layout 1, so the two
committed fixtures did not change by one byte.

### How one number is stored

Take the two bytes `e8 07` (the lateral of object 0):

```text
e8 = 1110 1000   top bit 1: another byte follows · low 7 bits = 104
07 = 0000 0111   top bit 0: last byte             · 7 × 128     = 896
                                                    sum         = 1000
zig-zag: 1000 is even → +1000 / 2 = 500      (an odd n means −(n + 1) / 2)
grain:   500 ÷ 100 = 5.00 m
```

| Kind of value | Grain | Stored as |
|---|---|---|
| metres | 1 cm (×100) | zig-zag varint |
| degrees | 0.1° (×10) | zig-zag varint |
| seconds | 0.01 s (×100) | zig-zag varint |
| lane colour | 1/255 | one byte per channel |
| rotation origin | 1/254 | one byte per axis. 0, 0.5 and 1 are exact |
| `scale` | none | `f32`, 4 bytes |
| counts, lengths, atlas sizes | 1 | plain varint |

The grains live in `base/wire.rs` ([`base/wire.rs:73-82`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/wire.rs#L73-L82)). Each value is within half a grain of the authored value ([`config_wire.rs:25-28`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L25-L28)). Glyph rectangles are
the exception: they are exact ([`config_wire.rs:42-49`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L42-L49)).

## What the reader checks

`decode` reads through a `Reader` that never reads past its end. Each section's payload gets its own
`Reader`, cut at the section's length (`Reader::sub`, [`base/wire.rs:143-151`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/wire.rs#L143-L151)).

The loop over the sections. One comparison rejects tag 0, a repeated tag and a wrong order. A match on the tag decides which layout versions it reads. The loop reads each payload through its own cut `Reader`, and `finish()` rejects a byte left over. From [`config_wire.rs:214-246`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L214-L246):

```rust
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
```

| Step | Check | Code on failure |
|---|---|---|
| byte 0 | it is 5 | `WIRE_VERSION` |
| each tag | it is greater than the last tag, and it is 1–5 | `WIRE_SECTION` |
| each layout byte | it is 1, or 1 or 2 for SCENERY and TEXT | `WIRE_VERSION` |
| each length | that many bytes remain in the file | `WIRE_TRUNCATED` |
| inside a payload | each value ends before the section ends. Each varint has at most 5 bytes. Strings are UTF-8 | `WIRE_TRUNCATED` |
| end of a payload | no byte is left over | `WIRE_TRAILING` |
| a LANES or FIELD list | it has at least one entry | `WIRE_SECTION` |
| a shape program | its stack depth is safe | `WIRE_PROGRAM` |
| end of the file | a ROUTE section was there | `WIRE_ROUTE` |

The rules of each layer (for example "3 lanes is from 1 to 8") are not checked here. `Engine::from_parts`
checks them next, with the same code for both constructors. See [10. Errors](10-errors.md).

## The second fixture

| Section | `track.bin` payload |
|---|---:|
| ROUTE | 91 B |
| LANES | 59 B |
| FIELD | 165 B |
| SCENERY | 13,786 B |
| TEXT | 8,035 B |
| **File** | **22,155 B** |

## Limits

- **A cut between two sections is legal.** The frame has no section count and no end mark. So the
  first 24, 41 or 56 bytes of `home.bin` load with no error, as tracks with layers `[1]`, `[1, 2]` and
  `[1, 2, 3]`. Every other cut fails. Decision 1 on [13. Known gaps](13-known-gaps.md).
- **A layout version per tag.** The reader now decides per tag ([`config_wire.rs:227-230`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/config_wire.rs#L227-L230)).
  SCENERY and TEXT read 1 or 2. ROUTE, LANES and FIELD read only 1 (`SECTION_VERSION_V1`,
  [`base/wire.rs:107`](https://github.com/intaniger/moveby/blob/1dc9e105ae0c5bf178fbcca7fb6612bdd40912b1/packages/wasm-engine/src/base/wire.rs#L107)). So a later change to one section's layout adds one arm to that
  match. The old limit, one version for all sections, is gone.
- **A field span must use an atlas cell.** A span with a `texture_id` tile cannot be written
  (`WIRE_UNSUPPORTED`). So a track file never needs `field({ textures })`.

Sources: `config_wire.rs`, `base/wire.rs`, `base/varint.rs`, the `wire.rs` of each owner; `xxd
tests/fixtures/home.bin`; a parse script over both fixtures and a scratch test that loads every prefix of
`home.bin`, at `1dc9e10`. `git diff 878ceca 1dc9e10 -- packages/wasm-engine/tests/fixtures/*.bin` is
empty.
