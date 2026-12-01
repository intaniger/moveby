//! The gate for the binary `EngineConfig` codec (`config_wire.rs`). Native `cargo test` — the pure codec has no `JsValue` in the path (Core
//! Principle 1 / PRINCIPLES §8). Covers:
//! (a) round-trip `decode(encode(cfg)) == cfg` over EVERY field (base scalars incl. a sky-drop `scale`,
//! both animation forms — a legacy-desugared `n = 1` chain AND a multi-keyframe chain, oscillation, a
//! compiled `shape.expr`); (b) a byte-exact checked-in fixture (the twin anchor); (c) the ADVERSARIAL
//! decode set the config blob demands as UNTRUSTED input — prefix truncation, over-long varint, an
//! oversize count (bound-before-alloc, no OOM), invalid UTF-8, trailing garbage, a stack-invalid shape
//! program; (d) the lossy-but-bounded grain contract `|v − q(v)| ≤ ½·grain`; (e) the one remaining
//! fail-loud reject of a FILE-mode field span (`W5`); (f) the TEXT section — glyph geometry is BYTE-EXACT
//! (px-derive, proven by a checked-in fixture + adversarial `W7` guards), label placement/animation is the
//! same lossy-but-bounded grain as (d); (h) the section frame — every subset of layers, every frame fault,
//! and a cut between two sections; (i) a version-4 file is refused.

use wasm_engine::{
    AtlasGrid, DividerPattern, Driver, EngineConfig, FieldSpan, FontConfig, GlyphRecord,
    KEYFRAMES_MAX, Keyframe, LaneSpan, Oscillation, PlacedLabel, PlacedObject, Preset,
    PropertyAnimation, RoadLabel, SceneryAnimation, SceneryConfig, SceneryObject,
    SceneryOscillation, SceneryShape, Side, Sprite, TextAnimation, TextShape, WIRE_VERSION,
    Waveform, WireError,
};
use wasm_engine::{Engine, EngineTestExt};
use wasm_engine::{decode_config, encode_config, expr};

// ── Builders ────────────────────────────────────────────────────────────────────────────────────────

/// A minimal, valid, DEFAULT-everything scenery object at arc-length `s` (sprite 0). All optional blocks
/// absent, all elidable scalars at their default ⇒ the header byte is 0.
fn base_object(s: f32) -> SceneryObject {
    SceneryObject {
        s,
        lateral: 0.0,
        sprite: 0,
        elevation_m: 0.0,
        scale: 1.0,
        rotation_deg: 0.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
        rotation_origin: [0.5, 0.0],
        animate: None,
        oscillate: None,
        shape: None,
    }
}

/// Wrap objects in a full `EngineConfig` (one atlas + two sprites, a lane span, a polyline). The objects
/// must already be `s`-sorted for the round-trip identity to hold (encode canonicalizes order — see
/// `encode_sorts_objects`).
fn wrap(objects: Vec<SceneryObject>) -> EngineConfig {
    EngineConfig {
        polyline: "_p~iF~ps|U".to_owned(),
        elevation: None,
        fields: Vec::new(),
        fields_atlas: None,
        lane_spans: vec![LaneSpan {
            start: 0.0,
            end: 100.0,
            lane_count: 2,
            divider_pattern: DividerPattern::Solid,
            divider_color: [1.0, 1.0, 1.0], // white ⇒ exact on the 8-bit colour grid
            dash_on: 3.0,
            dash_gap: 9.0,
        }],
        scenery: Some(SceneryConfig {
            atlas: AtlasGrid {
                cols: 8,
                rows: 8,
                px_width: 512,
                px_height: 512,
            },
            sprites: vec![
                Sprite {
                    sprite: 0,
                    world_size: [2.0, 4.0],
                    cell_span: [1, 1],
                },
                Sprite {
                    sprite: 3,
                    world_size: [1.5, 1.5],
                    cell_span: [2, 2],
                },
            ],
            objects,
            assets: vec![],
            placed: vec![],
        }),
        text: None,
    }
}

fn roundtrip(config: &EngineConfig) -> EngineConfig {
    let bytes = encode_config(config).expect("in-scope config encodes");
    decode_config(&bytes).expect("valid blob decodes")
}

// ── Text fixtures (engine-text-wire) ────────────────────────────────────────────────────────────────

/// A GlyphRecord from BMFont px fields on a 256×256 POT atlas (the JS thin-record transform: u =
/// x/scaleW, v = y/scaleH) — mirrors `text_test.rs`'s `glyph()`; re-derived here since each `tests/*.rs`
/// file is its own crate (no cross-file import).
fn glyph(id: u32, xywh: [f32; 4], off: [f32; 2], xadvance: f32) -> GlyphRecord {
    let [x, y, w, h] = xywh;
    const SCALE: f32 = 256.0;
    GlyphRecord {
        id,
        u0: x / SCALE,
        v0: y / SCALE,
        u1: (x + w) / SCALE,
        v1: (y + h) / SCALE,
        xoffset: off[0],
        yoffset: off[1],
        width: w,
        height: h,
        xadvance,
    }
}

fn mock_font() -> FontConfig {
    FontConfig {
        scale_w: 256.0,
        scale_h: 256.0,
        line_height: 17.0,
        base: 12.0,
        glyphs: vec![
            glyph(65, [29.0, 31.0, 11.0, 14.0], [-1.0, -1.0], 10.0), // A
            glyph(66, [41.0, 46.0, 10.0, 15.0], [-1.0, 2.0], 9.0),   // B
        ],
    }
}

/// A minimal, valid, default-everything road label at arc-length `s` (the `base_object` twin).
fn base_label(s: f32) -> RoadLabel {
    RoadLabel {
        s,
        lateral: 0.0,
        elevation_m: 0.0,
        height_m: 2.0,
        color: [1.0, 1.0, 1.0],
        text: "A".to_owned(),
        animate: None,
        shape: None,
    }
}

// ── (a) Round-trip over every field ───────────────────────────────────────────────────────────────────

#[test]
fn roundtrip_all_fields() {
    // A legacy `{from:0, to:45}` (no `at`) desugars in `decode.rs` to the n=1 chain with `at =
    // −response_distance` (= −15, the default). Reproducing THAT exact keyframe is what forces the P3 TS
    // twin to get the desugar default right (the advisor's fixture note).
    let legacy_desugar = PropertyAnimation {
        driver: Driver::Distance,
        from: 0.0,
        keyframes: {
            let mut k = [Keyframe {
                at: 0.0,
                value: 0.0,
            }; KEYFRAMES_MAX];
            k[0] = Keyframe {
                at: -15.0,
                value: 45.0,
            };
            k
        },
        n: 1,
        preset: Preset::Gentle,
        response_distance: 15.0,
        response_duration: 1.0,
        boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
    };
    // A 3-keyframe momentum chain, with a NON-default response_distance (25) to exercise that flag.
    let chain = PropertyAnimation {
        driver: Driver::Distance,
        from: 0.0,
        keyframes: {
            let mut k = [Keyframe {
                at: 0.0,
                value: 0.0,
            }; KEYFRAMES_MAX];
            k[0] = Keyframe {
                at: 10.0,
                value: -3.5,
            };
            k[1] = Keyframe {
                at: 20.0,
                value: 3.5,
            };
            k[2] = Keyframe {
                at: 30.0,
                value: 0.0,
            };
            k
        },
        n: 3,
        preset: Preset::Stiff,
        response_distance: 25.0,
        response_duration: 1.0,
        boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
    };

    let mut rich = base_object(42.5);
    rich.lateral = -3.5;
    rich.elevation_m = 2.25;
    rich.scale = 0.00001; // sky-drop sentinel — the one f32 (round-trips exactly via the f32 path)
    rich.rotation_deg = 45.0;
    rich.pitch_deg = 12.5;
    rich.roll_deg = -90.0;
    rich.animate = Some(SceneryAnimation {
        rotation_deg: Some(legacy_desugar),
        lateral: Some(chain),
        ..Default::default()
    });
    rich.oscillate = Some(SceneryOscillation {
        pitch_deg: Some(Oscillation {
            waveform: Waveform::Sine,
            amplitude: 5.0,
            period: 2.0,
            phase: 0.0,
        }),
        roll_deg: Some(Oscillation {
            waveform: Waveform::Triangle,
            amplitude: -10.0,
            period: 1.5,
            phase: 0.25,
        }),
        ..Default::default()
    });
    rich.shape = Some(SceneryShape {
        t: Some(wasm_engine::ShapeParam {
            range: [0.0, 6.5],
            driver: Driver::Distance,
            at: 0.0,
            over: 100.0,
            looped: true,
        }),
        s: Some(wasm_engine::ShapeBinding {
            x: wasm_engine::ShapeVar::T,
            program: expr::parse("16*sin(t)^3").expect("heart curve compiles"),
        }),
        ..Default::default()
    });

    let config = wrap(vec![base_object(10.0), rich]);
    let decoded = roundtrip(&config);
    assert_eq!(
        decoded, config,
        "every v1 field round-trips exactly (grid-aligned)"
    );
}

#[test]
fn wire_windmill_origin_round_trips_within_grain() {
    // config-wire-rotation-origin (v4): the wire NOW carries `rotationOrigin` — this test replaces the
    // retired `wire_does_not_carry_rotation_origin` (which pinned the v3 Option-B drop; that pin is now
    // FALSE, the exact gap this RFC closes). A windmill (off-foot origin + a roll) survives the wire
    // within the stated 1/254 grain — a hub pivot at [0.5, 0.5] happens to be one of the 9 exact
    // anchor-grid points (proven separately below), so it round-trips byte-exact here too.
    let mut windmill = base_object(1.0);
    windmill.roll_deg = 45.0; // a real spinning card — the motivating case
    windmill.rotation_origin = [0.5, 0.5]; // pivot about the hub (center)
    let decoded = roundtrip(&wrap(vec![windmill]));
    let obj = &decoded.scenery.as_ref().unwrap().objects[0];
    let [ox, oy] = obj.rotation_origin;
    assert!(
        (ox - 0.5).abs() <= 1.0 / 254.0,
        "originX within grain: {ox}"
    );
    assert!(
        (oy - 0.5).abs() <= 1.0 / 254.0,
        "originY within grain: {oy}"
    );
    assert_eq!(obj.roll_deg, 45.0, "the roll rides the wire unchanged");
}

#[test]
fn wire_anchor_grid_origin_round_trips_byte_exact() {
    // The derivation in config-wire-rotation-origin.md: ORIGIN_SCALE = 254 (not 255) makes all nine
    // {0, 0.5, 1}^2 combinations — the studio 3x3 OriginPicker's entire surface — round-trip with ZERO
    // quantization error, not merely within grain. Proves the derivation against the actual codec.
    for &ox in &[0.0_f32, 0.5, 1.0] {
        for &oy in &[0.0_f32, 0.5, 1.0] {
            if [ox, oy] == [0.5, 0.0] {
                continue; // the default — has_origin is false, never quantized at all
            }
            let mut obj = base_object(1.0);
            obj.rotation_origin = [ox, oy];
            let decoded = roundtrip(&wrap(vec![obj]));
            let got = decoded.scenery.unwrap().objects[0].rotation_origin;
            assert_eq!(
                got,
                [ox, oy],
                "anchor-grid point [{ox},{oy}] must be byte-exact, got {got:?}"
            );
        }
    }
}

#[test]
fn wire_origin_grain_bound_holds() {
    // |v - decode(encode(v))| <= 1/254 for every value in [0,1], not just the anchor-grid's exact points.
    let mut v = 0.0_f32;
    while v <= 1.0 {
        let mut obj = base_object(1.0);
        obj.rotation_origin = [v, v];
        let decoded = roundtrip(&wrap(vec![obj]));
        let [got_x, got_y] = decoded.scenery.unwrap().objects[0].rotation_origin;
        // At v == 0.5 exactly (default), has_origin is false and the wire never quantizes it at all —
        // the bound trivially holds (error 0), so no special-case is needed here.
        assert!(
            (got_x - v).abs() <= 1.0 / 254.0,
            "originX grain bound at v={v}: got {got_x}"
        );
        assert!(
            (got_y - v).abs() <= 1.0 / 254.0,
            "originY grain bound at v={v}: got {got_y}"
        );
        v += 0.037; // an irregular step so the sweep isn't accidentally grid-aligned
    }
}

#[test]
fn wire_hostile_origin_byte_passes_through_decode_unvalidated() {
    // config_wire::decode reconstructs the raw struct; it does NOT itself range-check a decoded origin
    // (the fields/E1-E5 precedent: from_parts's validate_scenery is the shared validator). A hostile
    // origin byte of 255 (255/254 ~= 1.0039, out of [0,1]) must decode successfully here, carrying the
    // out-of-range float through unmodified — Phase 2's wasm gate proves `from_parts` then rejects it.
    let mut obj = base_object(1.0);
    obj.rotation_origin = [1.0, 1.0]; // any non-default origin to set has_origin
    let mut bytes = encode_config(&wrap(vec![obj])).unwrap();
    // SCENERY is the last section and this object has no animate/oscillate/shape, so its two origin
    // bytes end the blob. originX is the second-to-last byte.
    let origin_byte_index = bytes.len() - 2;
    assert_eq!(
        bytes[origin_byte_index], 254,
        "sanity: this is really the originX byte (1.0 * 254 = 254)"
    );
    bytes[origin_byte_index] = 255; // hostile: out of the valid u8 range this format ever emits
    let decoded =
        decode_config(&bytes).expect("decode does not range-check origin — from_parts does");
    let got = decoded.scenery.unwrap().objects[0].rotation_origin[0];
    assert!(
        got > 1.0,
        "the hostile byte decodes to an out-of-[0,1] float, unmodified: {got}"
    );
}

#[test]
fn roundtrip_empty_scenery_and_absent() {
    // scenery = None; elevation present.
    let config = EngineConfig {
        polyline: "abc".to_owned(),
        elevation: Some("wxyz".to_owned()),
        fields: Vec::new(),
        fields_atlas: None,
        lane_spans: Vec::new(),
        scenery: None,
        text: None,
    };
    assert_eq!(roundtrip(&config), config);

    // scenery present but zero objects/sprites.
    let empty = wrap(Vec::new());
    assert_eq!(roundtrip(&empty), empty);
}

#[test]
fn encode_sorts_objects() {
    // Built out of `s`-order — encode canonicalizes to sorted (matching `validate_scenery`), so the
    // decoded objects come back sorted, and equal the config we'd get by pre-sorting.
    let unsorted = wrap(vec![base_object(30.0), base_object(5.0), base_object(17.5)]);
    let sorted = wrap(vec![base_object(5.0), base_object(17.5), base_object(30.0)]);
    assert_eq!(roundtrip(&unsorted), sorted, "encode sorts objects by s");
}

// ── (b) Byte-exact fixture (the twin anchor) ──────────────────────────────────────────────────────────

#[test]
fn byte_exact_fixture() {
    // A hand-computed minimal blob — pins the version byte, length-prefixed strings, the multi-byte
    // uvarint (200 → [0xC8, 0x01]), scenery presence, the atlas, a sprite (world_size qm + cell_span),
    // and an object (header, sprite u16, Δs qm, lateral qm). The P3 cross-language fixture extends this.
    let config = EngineConfig {
        polyline: "ab".to_owned(),
        elevation: None,
        fields: Vec::new(),
        fields_atlas: None,
        lane_spans: Vec::new(),
        scenery: Some(SceneryConfig {
            atlas: AtlasGrid {
                cols: 1,
                rows: 1,
                px_width: 1,
                px_height: 1,
            },
            sprites: vec![Sprite {
                sprite: 0,
                world_size: [1.0, 1.0],
                cell_span: [1, 1],
            }],
            objects: vec![base_object(1.0)],
            assets: vec![],
            placed: vec![],
        }),
        text: None,
    };
    #[rustfmt::skip]
    let expected: &[u8] = &[
        5,            // format
        1, 1, 4,      // ROUTE, layout 1, 4 bytes
        2, 97, 98,    // polyline "ab"
        0,            // elevation ""  (absent)
        4, 1, 21,     // SCENERY, layout 1, 21 bytes
        1, 1, 1, 1,   // atlas cols/rows/pxW/pxH
        1,            // sprite count
        0, 0,         // sprite.sprite u16 = 0
        200, 1,       // world_size[0] = 1.0  → qm(100) → uvarint(200)
        200, 1,       // world_size[1] = 1.0
        1, 1,         // cell_span [1, 1]
        1,            // object count
        0,            // object header (all defaults)
        0,            // object header2 (bit0 hasOrigin = 0, default [0.5,0.0])
        0, 0,         // object.sprite u16 = 0
        200, 1,       // Δs = 1.0 → qm(100) → uvarint(200)
        0,            // lateral = 0.0
    ];
    assert_eq!(
        encode_config(&config).unwrap(),
        expected,
        "encode matches the pinned fixture"
    );
    assert_eq!(
        decode_config(expected).unwrap(),
        config,
        "the pinned fixture decodes back"
    );
    assert_eq!(expected[0], WIRE_VERSION);
}

#[test]
fn fields_byte_exact_fixture() {
    // A hand-computed minimal blob isolating the NEW `fields` section (config-wire-fields v1.1) — pins
    // the flags byte, `start`/`end` qm (incl. the zigzag+uvarint path for a positive quantum: qm(1.0) =
    // svarint(100) = zigzag_encode(100) = 200 = uvarint [200, 1]), `side`, and the required `sprite` u16
    // with NO mode bit and `cellSpan` elided (default [1,1]) — PLUS `fields_atlas` (v1.2, field-owned
    // atlas), REQUIRED the instant `fields` is non-empty. No SCENERY section keeps the fixture minimal
    // (matches `text_byte_exact_fixture`'s own precedent) — proves `fields_atlas` needs no scenery.
    let config = EngineConfig {
        polyline: "ab".to_owned(),
        elevation: None,
        fields: vec![FieldSpan {
            start: 0.0,
            end: Some(1.0),
            side: Side::Left,
            texture_id: 0,
            sprite: Some(5),
            cell_span: [1, 1],
        }],
        fields_atlas: Some(AtlasGrid {
            cols: 8,
            rows: 1,
            px_width: 8,
            px_height: 1,
        }),
        lane_spans: Vec::new(),
        scenery: None,
        text: None,
    };
    #[rustfmt::skip]
    let expected: &[u8] = &[
        5,            // format
        1, 1, 4,      // ROUTE, layout 1, 4 bytes
        2, 97, 98,    // polyline "ab"
        0,            // elevation "" (absent)
        3, 1, 12,     // FIELD, layout 1, 12 bytes
        1,            // fields count
        1,            // span flags: bit0 hasEnd=1, bit1 cellSpan-default=0
        0,            // start = 0.0 → qm(0) → zigzag(0) → uvarint(0)
        200, 1,       // end = 1.0 → qm(100) → zigzag(200) → uvarint(200,1)
        0,            // side = Left = 0
        5, 0,         // sprite u16 = 5 (no mode bit — FILE mode cannot reach the wire, OQ2)
        8, 1, 8, 1,   // fields_atlas cols=8, rows=1, pxWidth=8, pxHeight=1 (no presence byte — it
                      // travels with the spans)
    ];
    assert_eq!(
        encode_config(&config).unwrap(),
        expected,
        "encode matches the pinned fields fixture"
    );
    assert_eq!(
        decode_config(expected).unwrap(),
        config,
        "the pinned fields fixture decodes back"
    );
}

// ── (c) Adversarial decode — the blob is UNTRUSTED input ───────────────────────────────────────────────

/// A prefix that cuts a section errors; one that ends between two sections decodes, with the later
/// layers absent (`v5_prefix_errs_except_between_sections` says what it decodes to). No prefix panics.
#[track_caller]
fn assert_only_cuts_between_sections_decode(bytes: &[u8]) {
    let ends: Vec<usize> = sections(bytes).iter().map(|&(_, end)| end).collect();
    for k in 0..bytes.len() {
        assert_eq!(
            decode_config(&bytes[..k]).is_ok(),
            ends.contains(&k),
            "prefix of length {k}"
        );
    }
    assert!(decode_config(bytes).is_ok(), "the full blob decodes");
}

#[test]
fn every_prefix_errs_never_panics() {
    let bytes = encode_config(&wrap(vec![base_object(1.0), base_object(2.0)])).unwrap();
    assert_only_cuts_between_sections_decode(&bytes);
}

#[test]
fn overlong_varint_rejected() {
    // 6 continuation bytes where the polyline length varint is expected — over-length, not wrapped.
    let bytes = [WIRE_VERSION, 1, 1, 6, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    assert_eq!(decode_config(&bytes), Err(WireError::Truncated(9)));
}

#[test]
fn oversize_count_does_not_allocate() {
    // A huge object count with no object data behind it: decode must fail at the first missing object
    // byte (bound-before-alloc) — NOT `Vec::with_capacity(268M)`-OOM.
    #[rustfmt::skip]
    let bytes = [
        WIRE_VERSION,
        1, 1, 2,                // ROUTE
        0, 0,                   // polyline "", elevation ""
        4, 1, 9,                // SCENERY
        1, 1, 1, 1,             // atlas
        0,                      // sprite count
        0xFF, 0xFF, 0xFF, 0x7F, // object count ≈ 268M
    ];
    assert!(matches!(
        decode_config(&bytes),
        Err(WireError::Truncated(_))
    ));
}

#[test]
fn invalid_utf8_string_rejected() {
    // polyline length 2, then two bytes that are not valid UTF-8 — `from_utf8` err, never a panic.
    let bytes = [WIRE_VERSION, 1, 1, 3, 2, 0xFF, 0xFE];
    assert!(matches!(
        decode_config(&bytes),
        Err(WireError::Truncated(_))
    ));
}

#[test]
fn trailing_garbage_rejected() {
    // A byte after the last section reads as the next tag, and no section has this one. (WIRE_TRAILING
    // is for bytes left inside a section: `v5_rejects_a_bad_length`.)
    let mut bytes = encode_config(&wrap(vec![base_object(1.0)])).unwrap();
    bytes.push(0x42); // one extra byte
    assert_eq!(decode_config(&bytes), Err(WireError::Section(0x42)));
}

#[test]
fn bad_version_rejected() {
    let bytes = [WIRE_VERSION + 1, 0, 0, 0, 0];
    assert_eq!(
        decode_config(&bytes),
        Err(WireError::Version(WIRE_VERSION + 1))
    );
}

#[test]
fn bad_program_opcode_rejected() {
    // Encode a shaped object, then corrupt the opcode stream so decode must reject the program (never
    // build one `eval_expr` could underflow-panic on).
    let mut shaped = base_object(1.0);
    shaped.shape = Some(SceneryShape {
        s: Some(wasm_engine::ShapeBinding {
            x: wasm_engine::ShapeVar::Position,
            program: expr::parse("2*s").unwrap(),
        }),
        ..Default::default()
    });
    let mut bytes = encode_config(&wrap(vec![shaped])).unwrap();
    // Flip the LAST byte (inside the program's instr stream) to an out-of-range opcode.
    *bytes.last_mut().unwrap() = 99;
    assert!(matches!(
        decode_config(&bytes),
        Err(WireError::BadProgram(_)) | Err(WireError::Truncated(_))
    ));
}

/// The five expr-multiarg-functions (opcodes 14–18: `Max`/`Min`/`Step`/`Mix`/`Clamp`) round-trip
/// byte-exact through a `shape` binding — additive opcodes, `WIRE_VERSION` unchanged.
#[test]
fn roundtrip_multiarg_shape_program() {
    let mut shaped = base_object(2.0);
    shaped.shape = Some(SceneryShape {
        s: Some(wasm_engine::ShapeBinding {
            x: wasm_engine::ShapeVar::Position,
            program: expr::parse("clamp(mix(0, step(5,s), 0.5), 0, 10)").expect("compiles"),
        }),
        ..Default::default()
    });
    let config = wrap(vec![shaped]);
    let decoded = roundtrip(&config);
    assert_eq!(
        decoded, config,
        "opcodes 14-18 round-trip exactly, additive, no WIRE_VERSION change FOR THIS FEATURE"
    );
    // The format is 5 for the sectioned frame, an unrelated change: the multiarg opcodes themselves
    // stayed additive. This pin makes the next bump a deliberate act.
    assert_eq!(WIRE_VERSION, 5);
}

/// A hostile blob whose `Mix` (opcode 17, ternary — needs 3 live operands) has only 2 pushed ahead
/// of it must reject via `validate_program` at decode, never underflow-panic `eval_expr` (Core
/// Principle 3). `write_program` serializes whatever `ExprProgram` it is given with no validation
/// at encode time (the module doc's "depth is NOT written, decode re-derives + re-proves it" —
/// `config_wire.rs:378`), so a hand-built stack-invalid program is the direct way to construct this
/// blob rather than guessing at byte offsets.
#[test]
fn hostile_ternary_underflow_rejected() {
    let mut shaped = base_object(1.0);
    shaped.shape = Some(SceneryShape {
        s: Some(wasm_engine::ShapeBinding {
            x: wasm_engine::ShapeVar::Position,
            program: expr::ExprProgram {
                instrs: vec![
                    expr::Instr::Push(1.0),
                    expr::Instr::Push(2.0),
                    expr::Instr::Mix,
                ],
                depth: 1, // deliberately false — decode never trusts this, it re-derives via validate_program
                spelling: None,
            },
        }),
        ..Default::default()
    });
    let bytes = encode_config(&wrap(vec![shaped])).expect("encode does not validate program shape");
    assert!(matches!(
        decode_config(&bytes),
        Err(WireError::BadProgram(_))
    ));
}

/// `select` (opcode 19, quaternary, expr-select-function) round-trips byte-exact through a `shape`
/// binding — additive, `WIRE_VERSION` unchanged, same discipline as `roundtrip_multiarg_shape_program`.
#[test]
fn roundtrip_select_shape_program() {
    let mut shaped = base_object(2.0);
    shaped.shape = Some(SceneryShape {
        s: Some(wasm_engine::ShapeBinding {
            x: wasm_engine::ShapeVar::Position,
            program: expr::parse("select(5, s, 0, 10)").expect("compiles"),
        }),
        ..Default::default()
    });
    let config = wrap(vec![shaped]);
    let decoded = roundtrip(&config);
    assert_eq!(
        decoded, config,
        "opcode 19 (select) round-trips exactly, additive, no WIRE_VERSION change"
    );
    assert_eq!(WIRE_VERSION, 5);
}

/// A hostile blob whose `Select` (opcode 19, quaternary — needs 4 live operands) has only 3 pushed
/// ahead of it must reject via `validate_program` at decode, never underflow-panic `eval_expr` — the
/// untrusted-wire twin of `hostile_ternary_underflow_rejected`, one operand wider.
#[test]
fn hostile_select_underflow_rejected() {
    let mut shaped = base_object(1.0);
    shaped.shape = Some(SceneryShape {
        s: Some(wasm_engine::ShapeBinding {
            x: wasm_engine::ShapeVar::Position,
            program: expr::ExprProgram {
                instrs: vec![
                    expr::Instr::Push(1.0),
                    expr::Instr::Push(2.0),
                    expr::Instr::Push(3.0),
                    expr::Instr::Select,
                ],
                depth: 1, // deliberately false — decode never trusts this, it re-derives via validate_program
                spelling: None,
            },
        }),
        ..Default::default()
    });
    let bytes = encode_config(&wrap(vec![shaped])).expect("encode does not validate program shape");
    assert!(matches!(
        decode_config(&bytes),
        Err(WireError::BadProgram(_))
    ));
}

#[test]
fn validate_program_rejects_stack_invalid() {
    use wasm_engine::expr::Instr;
    // A lone binary op underflows the eval stack.
    assert_eq!(expr::validate_program(&[Instr::Add]), None);
    // Two operands but no operator ⇒ ends with depth 2, not 1.
    assert_eq!(
        expr::validate_program(&[Instr::Push(1.0), Instr::Push(2.0)]),
        None
    );
    // A well-formed program returns its proven depth.
    assert_eq!(
        expr::validate_program(&[Instr::Push(1.0), Instr::LoadVar, Instr::Add]),
        Some(2)
    );
}

// ── (d) Lossy-but-bounded grain contract ──────────────────────────────────────────────────────────────

#[test]
fn grain_bounds_hold() {
    // Round-trip an arbitrary (non-grid-aligned) value through each category and assert the error is
    // within ½·grain (metre 5 mm, degree 0.05°, second 5 ms). A tiny epsilon absorbs f32 division noise.
    const EPS: f32 = 1e-4;
    for &v in &[-1234.567_f32, 0.001, 89.999, 42.4242, -0.006] {
        let mut obj = base_object(500.0);
        obj.lateral = v; // metre
        obj.rotation_deg = v; // degree
        let decoded = roundtrip(&wrap(vec![obj]));
        let out = &decoded.scenery.unwrap().objects[0];
        assert!(
            (out.lateral - v).abs() <= 0.005 + EPS,
            "metre grain: {v} → {} (Δ {})",
            out.lateral,
            (out.lateral - v).abs()
        );
        assert!(
            (out.rotation_deg - v).abs() <= 0.05 + EPS,
            "degree grain: {v} → {}",
            out.rotation_deg
        );
    }
    // second grain via an oscillator period.
    for &p in &[0.007_f32, 2.4242, 59.999] {
        let mut obj = base_object(1.0);
        obj.oscillate = Some(SceneryOscillation {
            pitch_deg: Some(Oscillation {
                waveform: Waveform::Sine,
                amplitude: 1.0,
                period: p,
                phase: 0.0,
            }),
            ..Default::default()
        });
        let decoded = roundtrip(&wrap(vec![obj]));
        let out = decoded.scenery.unwrap().objects[0]
            .oscillate
            .unwrap()
            .pitch_deg
            .unwrap()
            .period;
        assert!((out - p).abs() <= 0.005 + EPS, "second grain: {p} → {out}");
    }
    // metre grain via a field span's start/end (config-wire-fields v1.1) — the RFC's own
    // "grain-bound property test extended to start/end".
    for &v in &[0.001_f32, 89.999, 42.4242, 1234.567] {
        let mut config = wrap(vec![base_object(1.0)]);
        config.fields = vec![FieldSpan {
            start: v,
            end: Some(v + 100.0), // comfortably past start — the grain check is per-field, not E1 ordering
            side: Side::Both,
            texture_id: 0,
            sprite: Some(0),
            cell_span: [1, 1],
        }];
        config.fields_atlas = Some(AtlasGrid {
            cols: 1,
            rows: 1,
            px_width: 1,
            px_height: 1,
        }); // required the instant `fields` is non-empty (v1.2, field-owned atlas)
        let decoded = roundtrip(&config);
        let out = &decoded.fields[0];
        assert!(
            (out.start - v).abs() <= 0.005 + EPS,
            "field start metre grain: {v} → {}",
            out.start
        );
        assert!(
            (out.end.unwrap() - (v + 100.0)).abs() <= 0.005 + EPS,
            "field end metre grain: {v} → {:?}",
            out.end
        );
    }
}

// ── (f) Text (engine-text-wire, v2) ─────────────────────────────────────────────────────────────────

#[test]
fn roundtrip_text_font_and_labels() {
    // Grid-aligned label/animation values (metre grain = 1 cm; here whole metres) so equality holds
    // EXACTLY. Glyph geometry is byte-exact by construction (px-derive, proven at encode); everything
    // else on a label (s/lateral/elevationM/heightM, the animation scalars) is lossy-but-bounded, the
    // SAME qm/qd/qs grain as scenery — a non-grid-aligned value would need a within-grain assert instead.
    let anim = PropertyAnimation {
        driver: Driver::Distance,
        from: 0.0,
        keyframes: {
            let mut k = [Keyframe {
                at: 0.0,
                value: 0.0,
            }; KEYFRAMES_MAX];
            k[0] = Keyframe {
                at: -15.0,
                value: 3.0,
            };
            k
        },
        n: 1,
        preset: Preset::Gentle,
        response_distance: 15.0,
        response_duration: 1.0,
        boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
    };
    let mut animated = base_label(50.0);
    animated.height_m = 3.0;
    animated.text = "B".to_owned();
    animated.animate = Some(TextAnimation {
        height_m: Some(anim),
        ..Default::default()
    });

    let mut shaped = base_label(20.0);
    shaped.shape = Some(TextShape {
        t: Some(wasm_engine::ShapeParam {
            range: [0.0, 6.0],
            driver: Driver::Distance,
            at: 0.0,
            over: 10.0,
            looped: false,
        }),
        elevation_m: Some(wasm_engine::ShapeBinding {
            x: wasm_engine::ShapeVar::T,
            program: expr::parse("t").expect("identity expr compiles"),
        }),
        ..Default::default()
    });

    let mut config = wrap(vec![base_object(1.0)]);
    config.text = Some(wasm_engine::TextConfig {
        font: mock_font(),
        labels: vec![shaped, animated],
        placed: vec![],
    });

    let decoded = roundtrip(&config);
    assert_eq!(
        decoded, config,
        "font (2 glyphs) + labels (plain/animated/shaped) round-trip exactly"
    );
}

#[test]
fn text_font_only_empty_labels_roundtrips() {
    // A font (glyph table present) with ZERO labels — exercises `write_text`'s label-count-zero path,
    // distinct from every other text test here (all carry ≥1 label).
    let mut config = wrap(vec![base_object(1.0)]);
    config.text = Some(wasm_engine::TextConfig {
        font: mock_font(),
        labels: Vec::new(),
        placed: vec![],
    });
    let decoded = roundtrip(&config);
    assert_eq!(decoded, config, "a font with no labels round-trips exactly");
}

#[test]
fn text_label_with_both_animate_and_shape_roundtrips() {
    // Both channels on ONE label, on DIFFERENT props (heightM springs, elevationM is shaped) — legal
    // per T8 (single-channel is per-PROP, not per-label); distinct from the "animate xor shape" cases
    // `roundtrip_text_font_and_labels` already covers.
    let mut label = base_label(10.0);
    label.animate = Some(TextAnimation {
        height_m: Some(PropertyAnimation {
            driver: Driver::Distance,
            from: 2.0,
            keyframes: {
                let mut k = [Keyframe {
                    at: 0.0,
                    value: 0.0,
                }; KEYFRAMES_MAX];
                k[0] = Keyframe {
                    at: -15.0,
                    value: 4.0,
                };
                k
            },
            n: 1,
            preset: Preset::Gentle,
            response_distance: 15.0,
            response_duration: 1.0,
            boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
        }),
        ..Default::default()
    });
    label.shape = Some(TextShape {
        t: Some(wasm_engine::ShapeParam {
            range: [0.0, 6.0],
            driver: Driver::Distance,
            at: 0.0,
            over: 10.0,
            looped: false,
        }),
        elevation_m: Some(wasm_engine::ShapeBinding {
            x: wasm_engine::ShapeVar::T,
            program: expr::parse("t").expect("identity expr compiles"),
        }),
        ..Default::default()
    });
    let mut config = wrap(vec![base_object(1.0)]);
    config.text = Some(wasm_engine::TextConfig {
        font: mock_font(),
        labels: vec![label],
        placed: vec![],
    });
    let decoded = roundtrip(&config);
    assert_eq!(
        decoded, config,
        "a label with BOTH animate (heightM) and shape (elevationM) round-trips exactly"
    );
}

#[test]
fn text_labels_sorted_by_s_on_encode() {
    let mut config = wrap(vec![base_object(1.0)]);
    config.text = Some(wasm_engine::TextConfig {
        font: mock_font(),
        labels: vec![base_label(30.0), base_label(5.0), base_label(17.0)],
        placed: vec![],
    });
    let decoded = roundtrip(&config);
    let s_values: Vec<f32> = decoded.text.unwrap().labels.iter().map(|l| l.s).collect();
    assert_eq!(s_values, vec![5.0, 17.0, 30.0], "encode sorts labels by s");
}

#[test]
fn text_label_utf8_and_empty_string_roundtrip() {
    let mut empty = base_label(1.0);
    empty.text = String::new();
    let mut unicode = base_label(2.0);
    unicode.text = "café".to_owned(); // multi-byte UTF-8 (é), not in the mock font — codepoint
    // validity is `validate_text`'s concern (T6), not the wire's; the wire only needs lossless bytes.

    let mut config = wrap(vec![base_object(1.0)]);
    config.text = Some(wasm_engine::TextConfig {
        font: mock_font(),
        labels: vec![empty, unicode],
        placed: vec![],
    });
    let decoded = roundtrip(&config);
    assert_eq!(
        decoded, config,
        "empty + multi-byte UTF-8 label text round-trip exactly"
    );
}

#[test]
fn text_byte_exact_fixture() {
    // A hand-computed minimal blob — pins the TEXT section: the font (f32 scales + sv line_height/
    // base), one glyph (id uvarint, x/y u8, 5 metrics sv), one label (header, Δs/lateral/elevationM/
    // heightM qm, color ×255, text str).
    let config = EngineConfig {
        polyline: "ab".to_owned(),
        elevation: None,
        fields: Vec::new(),
        fields_atlas: None,
        lane_spans: Vec::new(),
        scenery: None,
        text: Some(wasm_engine::TextConfig {
            font: wasm_engine::FontConfig {
                scale_w: 256.0,
                scale_h: 256.0,
                line_height: 17.0,
                base: 12.0,
                glyphs: vec![glyph(65, [29.0, 31.0, 11.0, 14.0], [-1.0, -1.0], 10.0)],
            },
            labels: vec![base_label(1.0)],
            placed: vec![],
        }),
    };
    #[rustfmt::skip]
    let expected: &[u8] = &[
        5,                 // format
        1, 1, 4,           // ROUTE, layout 1, 4 bytes
        2, 97, 98,         // polyline "ab"
        0,                 // elevation "" (absent)
        5, 1, 32,          // TEXT, layout 1, 32 bytes
        0, 0, 128, 67,     // scale_w f32 = 256.0
        0, 0, 128, 67,     // scale_h f32 = 256.0
        34,                // line_height sv(17) → zigzag 34
        24,                // base sv(12) → zigzag 24
        1,                 // glyph count
        65,                // glyph id = 65 ('A')
        29,                // x atlas-px
        31,                // y atlas-px
        1,                 // xoffset sv(-1) → zigzag 1
        1,                 // yoffset sv(-1) → zigzag 1
        22,                // width sv(11) → zigzag 22
        28,                // height sv(14) → zigzag 28
        20,                // xadvance sv(10) → zigzag 20
        1,                 // label count
        0,                 // label header (no animate/shape)
        200, 1,            // Δs = 1.0 → qm(100) → uvarint(200,1)
        0,                 // lateral = 0.0
        0,                 // elevationM = 0.0
        144, 3,            // heightM = 2.0 → qm(200) → uvarint(144,3)
        255, 255, 255,     // color white
        1, 65,             // text "A" (len 1, byte 65)
    ];
    assert_eq!(
        encode_config(&config).unwrap(),
        expected,
        "encode matches the pinned text fixture"
    );
    assert_eq!(
        decode_config(expected).unwrap(),
        config,
        "the pinned text fixture decodes back"
    );
}

#[test]
fn text_encode_rejects_non_pot_atlas_scale() {
    let mut font = mock_font();
    font.scale_w = 300.0; // not a power of two — px-derive's exact-round-trip proof does not hold
    let mut config = wrap(vec![base_object(1.0)]);
    config.text = Some(wasm_engine::TextConfig {
        font,
        labels: vec![base_label(1.0)],
        placed: vec![],
    });
    assert_eq!(
        encode_config(&config),
        Err(WireError::GlyphMetric(usize::MAX)),
        "a non-POT scaleW must fail loud, not silently drift off byte-identical"
    );
}

#[test]
fn text_encode_rejects_non_integer_glyph_metric() {
    let mut font = mock_font();
    font.glyphs[0].xoffset = 0.5; // fractional — `sv` has no scale factor to absorb this losslessly
    let mut config = wrap(vec![base_object(1.0)]);
    config.text = Some(wasm_engine::TextConfig {
        font,
        labels: vec![base_label(1.0)],
        placed: vec![],
    });
    assert_eq!(
        encode_config(&config),
        Err(WireError::GlyphMetric(0)),
        "a fractional atlas-px metric must fail loud"
    );
}

#[test]
fn text_encode_rejects_uv_derive_mismatch() {
    let mut font = mock_font();
    // Nudge u1 so it no longer equals (x+width)/scaleW — px-derive would silently RECONSTRUCT a
    // different u1 at decode, so encode must refuse rather than let it drift.
    font.glyphs[0].u1 += 0.01;
    let mut config = wrap(vec![base_object(1.0)]);
    config.text = Some(wasm_engine::TextConfig {
        font,
        labels: vec![base_label(1.0)],
        placed: vec![],
    });
    assert_eq!(
        encode_config(&config),
        Err(WireError::GlyphMetric(0)),
        "a stored u1 the derive formula wouldn't reconstruct must fail loud"
    );
}

#[test]
fn text_every_prefix_errs_never_panics() {
    let mut config = wrap(vec![base_object(1.0)]);
    config.text = Some(wasm_engine::TextConfig {
        font: mock_font(),
        labels: vec![base_label(5.0), base_label(20.0)],
        placed: vec![],
    });
    assert_only_cuts_between_sections_decode(&encode_config(&config).unwrap());
}

#[test]
fn oversize_glyph_count_does_not_allocate() {
    // A huge glyph count with no glyph data behind it: decode must fail at the first missing byte
    // (bound-before-alloc), not `Vec::with_capacity(268M)`-OOM.
    #[rustfmt::skip]
    let mut bytes = vec![
        WIRE_VERSION,
        1, 1, 2,  // ROUTE
        0, 0,     // polyline "", elevation ""
        5, 1, 14, // TEXT: two f32, two metrics, the 4-byte count below
    ];
    bytes.extend_from_slice(&256.0_f32.to_le_bytes()); // scale_w
    bytes.extend_from_slice(&256.0_f32.to_le_bytes()); // scale_h
    bytes.push(0); // line_height sv(0)
    bytes.push(0); // base sv(0)
    bytes.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0x7F]); // glyph count ≈ 268M
    assert!(matches!(
        decode_config(&bytes),
        Err(WireError::Truncated(_))
    ));
}

// ── (e) Out-of-v1-scope fail-loud rejects ─────────────────────────────────────────────────────────────

// ── (P2) Engine::from_config_bytes — the bytes constructor converges with the shared core ─────────────

/// A valid config on a REAL polyline track (large span ⇒ small-`s` objects in range), with a base object
/// and an animated one — enough to drive the scenery + road emit both constructors share.
fn valid_track_config() -> EngineConfig {
    let anim = PropertyAnimation {
        driver: Driver::Distance,
        from: 0.0,
        keyframes: {
            let mut k = [Keyframe {
                at: 0.0,
                value: 0.0,
            }; KEYFRAMES_MAX];
            k[0] = Keyframe {
                at: -15.0,
                value: 30.0,
            };
            k
        },
        n: 1,
        preset: Preset::Wobbly,
        response_distance: 15.0,
        response_duration: 1.0,
        boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
    };
    let mut animated = base_object(30.0);
    animated.animate = Some(SceneryAnimation {
        rotation_deg: Some(anim),
        ..Default::default()
    });
    EngineConfig {
        polyline: "_p~iF~ps|U_ulLnnqC_mqNvxq`@".to_owned(),
        elevation: None,
        fields: Vec::new(),
        fields_atlas: None,
        lane_spans: Vec::new(),
        scenery: Some(SceneryConfig {
            atlas: AtlasGrid {
                cols: 8,
                rows: 8,
                px_width: 512,
                px_height: 512,
            },
            sprites: vec![Sprite {
                sprite: 0,
                world_size: [2.0, 4.0],
                cell_span: [1, 1],
            }],
            objects: vec![base_object(20.0), animated],
            assets: vec![],
            placed: vec![],
        }),
        text: None,
    }
}

#[test]
fn bytes_path_converges_with_shared_core() {
    let cfg = valid_track_config();
    // The shared construction CORE — exactly what `Engine::new(JsValue)` runs after decoding the JS object.
    let mut engine_core = Engine::from_parts(
        &cfg.polyline,
        cfg.elevation.as_deref(),
        cfg.fields.clone(),
        cfg.fields_atlas,
        cfg.lane_spans.clone(),
        cfg.scenery.clone(),
        cfg.text.clone(),
    )
    .expect("valid config builds via the shared core");
    // The X2 bytes path.
    let bytes = encode_config(&cfg).unwrap();
    let mut engine_bytes = Engine::from_config_bytes(&bytes).expect("the X2 blob builds");
    for &s in &[0.0_f32, 12.0, 25.0] {
        engine_core.seek(s);
        engine_bytes.seek(s);
        // Road (polyline carried verbatim) AND scenery (quantized) both emit identically.
        assert_eq!(
            engine_core.vertex_buffer(),
            engine_bytes.vertex_buffer(),
            "road geometry converges at s={s}"
        );
        assert_eq!(
            engine_core.scenery_buffer(),
            engine_bytes.scenery_buffer(),
            "scenery geometry converges at s={s}"
        );
    }
}

// NOTE: `from_config_bytes`'s ERROR path (a truncated blob) constructs a `JsError`, which panics on a
// NON-wasm target — so the seam-level fail-loud (the stable code crossing the boundary) is pinned in the
// wasm gate (`config_wire_wasm_test::truncated_blob_throws_stable_code`). The DECODE-level truncation /
// over-length / oversize-count / bad-UTF-8 rejects are covered natively above via `decode_config`.

// ── (g) Fields (config-wire-fields, v1.1) — ATLAS-CELL only ──────────────────────────────────────────

#[test]
fn file_mode_field_rejected() {
    // ATLAS-only wire (config-wire-fields OQ2): a FILE-mode span (`sprite: None`) still refuses the
    // WHOLE `fields` list fail-loud — narrowed from "any non-empty `fields`", not lifted outright.
    let mut config = wrap(vec![base_object(1.0)]);
    config.fields = vec![FieldSpan {
        start: 0.0,
        end: Some(50.0),
        side: Side::Both,
        texture_id: 0,
        sprite: None,
        cell_span: [1, 1],
    }];
    assert_eq!(
        encode_config(&config),
        Err(WireError::Unsupported("fields"))
    );
}

#[test]
fn file_mode_field_among_atlas_cell_fields_still_rejects() {
    // ONE FILE-mode span among otherwise-valid atlas-cell spans still refuses the WHOLE list — `encode`
    // never partially encodes (§7): it must not silently drop just the bad span and write the rest.
    let mut config = wrap(vec![base_object(1.0)]);
    config.fields = vec![
        FieldSpan {
            start: 0.0,
            end: Some(10.0),
            side: Side::Left,
            texture_id: 0,
            sprite: Some(0),
            cell_span: [1, 1],
        },
        FieldSpan {
            start: 10.0,
            end: Some(20.0),
            side: Side::Right,
            texture_id: 3,
            sprite: None,
            cell_span: [1, 1],
        },
    ];
    assert_eq!(
        encode_config(&config),
        Err(WireError::Unsupported("fields"))
    );
}

#[test]
fn all_atlas_cell_fields_encode() {
    // The OQ2 positive counterpart: a NON-empty `fields` list where every span is atlas-cell mode now
    // encodes successfully — this is the whole point of narrowing `W5` rather than leaving it blanket.
    let mut config = wrap(vec![base_object(1.0)]);
    config.fields = vec![FieldSpan {
        start: 0.0,
        end: Some(50.0),
        side: Side::Both,
        texture_id: 0,
        sprite: Some(2),
        cell_span: [1, 1],
    }];
    config.fields_atlas = Some(AtlasGrid {
        cols: 8,
        rows: 8,
        px_width: 8,
        px_height: 8,
    }); // required the instant `fields` is non-empty (v1.2, field-owned atlas)
    assert!(
        encode_config(&config).is_ok(),
        "an all-atlas-cell fields list must encode, not W5-reject"
    );
}

#[test]
fn roundtrip_atlas_cell_fields() {
    // Every field-span wire feature: `end: None` (to-track-end) · default `cellSpan` (elided, flags
    // bit1=0) · an explicit non-default `cellSpan` · each `Side` value. Author order is preserved (NOT
    // sorted like `scenery.objects`/`text.labels` — the `lane_spans` precedent).
    let mut config = wrap(vec![base_object(1.0)]);
    config.fields = vec![
        FieldSpan {
            start: 0.0,
            end: Some(50.0),
            side: Side::Left,
            texture_id: 0,
            sprite: Some(0),
            cell_span: [1, 1], // default — elided on the wire
        },
        FieldSpan {
            start: 50.0,
            end: None, // to-track-end — the wire carries the Option, never a resolved value
            side: Side::Right,
            texture_id: 0,
            sprite: Some(3),
            cell_span: [2, 3], // non-default — written on the wire
        },
        FieldSpan {
            start: 10.0,
            end: Some(20.0),
            side: Side::Both,
            texture_id: 0,
            sprite: Some(1),
            cell_span: [1, 1],
        },
    ];
    config.fields_atlas = Some(AtlasGrid {
        cols: 8,
        rows: 8,
        px_width: 8,
        px_height: 8,
    }); // required the instant `fields` is non-empty (v1.2, field-owned atlas)
    let decoded = roundtrip(&config);
    assert_eq!(
        decoded, config,
        "every field-span wire feature round-trips exactly (author order preserved)"
    );
}

#[test]
fn fields_every_prefix_errs_never_panics() {
    let mut config = wrap(vec![base_object(1.0)]);
    config.fields = vec![FieldSpan {
        start: 0.0,
        end: Some(50.0),
        side: Side::Both,
        texture_id: 0,
        sprite: Some(2),
        cell_span: [2, 2],
    }];
    config.fields_atlas = Some(AtlasGrid {
        cols: 8,
        rows: 8,
        px_width: 8,
        px_height: 8,
    }); // required the instant `fields` is non-empty (v1.2, field-owned atlas)
    assert_only_cuts_between_sections_decode(&encode_config(&config).unwrap());
}

// ── (h) Format 5 — one tagged section per layer (lib-tagged-track) ────────────────────────────────────

/// A config that declares every layer: lanes, scenery, a field span with its atlas, and text.
fn every_layer() -> EngineConfig {
    let mut config = wrap(vec![base_object(1.0), base_object(2.0)]); // lanes + scenery
    config.fields = vec![FieldSpan {
        start: 0.0,
        end: Some(50.0),
        side: Side::Both,
        texture_id: 0,
        sprite: Some(2),
        cell_span: [1, 1],
    }];
    config.fields_atlas = Some(AtlasGrid {
        cols: 8,
        rows: 8,
        px_width: 8,
        px_height: 8,
    });
    config.text = Some(wasm_engine::TextConfig {
        font: mock_font(),
        labels: vec![base_label(5.0)],
        placed: vec![],
    });
    config
}

/// `every_layer` without the layers whose bit is clear. Bit 0 lanes, 1 field, 2 scenery, 3 text.
fn layers_of(mask: u8) -> EngineConfig {
    let mut config = every_layer();
    if mask & 0b0001 == 0 {
        config.lane_spans.clear();
    }
    if mask & 0b0010 == 0 {
        config.fields.clear();
        config.fields_atlas = None;
    }
    if mask & 0b0100 == 0 {
        config.scenery = None;
    }
    if mask & 0b1000 == 0 {
        config.text = None;
    }
    config
}

/// The `(tag, end offset)` of every section, walked by hand so a second reader checks the frame, not the
/// decoder under test. Every section here is shorter than 16 384 bytes (a length of at most 2 bytes).
fn sections(bytes: &[u8]) -> Vec<(u8, usize)> {
    let mut found = Vec::new();
    let mut at = 1; // past the format byte
    while at < bytes.len() {
        let (tag, version) = (bytes[at], bytes[at + 1]);
        assert_eq!(version, 1, "every section is at layout version 1");
        at += 2;
        let mut len = usize::from(bytes[at] & 0x7f);
        if bytes[at] & 0x80 != 0 {
            at += 1;
            len |= usize::from(bytes[at]) << 7;
        }
        at += 1 + len;
        found.push((tag, at));
    }
    found
}

/// A format-5 blob holding only the route "ab" with no elevation: the smallest legal file.
const ROUTE_ONLY: [u8; 8] = [
    5, // format
    1, 1, 4, // ROUTE, layout version 1, 4 payload bytes
    2, 97, 98, // polyline "ab"
    0,  // elevation "" (absent)
];

/// `ROUTE_ONLY` followed by more bytes.
fn route_then(rest: &[u8]) -> Vec<u8> {
    [&ROUTE_ONLY, rest].concat()
}

#[test]
fn v5_route_only_byte_exact() {
    let config = EngineConfig {
        polyline: "ab".to_owned(),
        elevation: None,
        fields: Vec::new(),
        fields_atlas: None,
        lane_spans: Vec::new(),
        scenery: None,
        text: None,
    };
    assert_eq!(encode_config(&config).unwrap(), ROUTE_ONLY);
    assert_eq!(decode_config(&ROUTE_ONLY), Ok(config));
    assert_eq!(ROUTE_ONLY[0], WIRE_VERSION);
}

#[test]
fn v5_roundtrips_every_subset_of_layers() {
    for mask in 0..16u8 {
        let config = layers_of(mask);
        let bytes = encode_config(&config).unwrap();
        // A section for each layer the config declares, in tag order, and nothing for the others.
        let optional = (0..4u8)
            .filter(|bit| mask & (1 << bit) != 0)
            .map(|bit| bit + 2);
        let expected_tags: Vec<u8> = std::iter::once(1).chain(optional).collect();
        let tags: Vec<u8> = sections(&bytes).iter().map(|&(tag, _)| tag).collect();
        assert_eq!(tags, expected_tags, "sections of subset {mask:04b}");
        assert_eq!(
            decode_config(&bytes),
            Ok(config),
            "round trip of subset {mask:04b}"
        );
    }
}

/// Format 5 has no section count and no end mark, and an absent layer is legal. So a blob cut exactly
/// between two sections IS a valid blob, with the later layers absent. Every other cut is an error. The
/// engine cannot see this loss; a page that lists the lost layer can (lib-layer-composer, LAYER_MISSING).
#[test]
fn v5_prefix_errs_except_between_sections() {
    let bytes = encode_config(&every_layer()).unwrap();
    let ends: Vec<usize> = sections(&bytes).iter().map(|&(_, end)| end).collect();
    // Cut after ROUTE, LANES, FIELD, SCENERY: the layers that remain.
    let remaining = [0b0000, 0b0001, 0b0011, 0b0111];
    for k in 0..bytes.len() {
        match ends.iter().position(|&end| end == k) {
            Some(i) => assert_eq!(
                decode_config(&bytes[..k]),
                Ok(layers_of(remaining[i])),
                "a cut after section {i} loses the later layers"
            ),
            None => assert!(
                decode_config(&bytes[..k]).is_err(),
                "prefix of length {k} cuts a section and must error"
            ),
        }
    }
}

#[test]
fn v5_rejects_a_section_the_frame_does_not_allow() {
    let section = |tag| Err(WireError::Section(tag));
    assert_eq!(decode_config(&[5, 0, 1, 0]), section(0), "tag 0");
    assert_eq!(
        decode_config(&route_then(&[9, 1, 0])),
        section(9),
        "unknown tag"
    );
    assert_eq!(
        decode_config(&route_then(&[6, 1, 0])),
        section(6),
        "reserved tag"
    );
    assert_eq!(
        decode_config(&route_then(&ROUTE_ONLY[1..])),
        section(1),
        "a repeated tag"
    );
    assert_eq!(
        decode_config(&route_then(&[2, 1, 1, 0])),
        section(2),
        "LANES with no span"
    );
    assert_eq!(
        decode_config(&route_then(&[3, 1, 1, 0])),
        section(3),
        "FIELD with no span"
    );
}

/// Every section here is well formed and holds its entries, so the order rule alone can reject the file.
#[test]
fn v5_rejects_sections_out_of_order() {
    let bytes = encode_config(&every_layer()).unwrap();
    let mut start = 1; // past the format byte
    let whole: Vec<(u8, &[u8])> = sections(&bytes)
        .into_iter()
        .map(|(tag, end)| {
            let section = &bytes[start..end];
            start = end;
            (tag, section)
        })
        .collect();
    assert_eq!(whole.len(), 5, "ROUTE, LANES, FIELD, SCENERY, TEXT");
    for first in 0..whole.len() - 1 {
        let mut order: Vec<&[u8]> = whole.iter().map(|&(_, section)| section).collect();
        order.swap(first, first + 1);
        let swapped = [&[5u8][..], &order.concat()].concat();
        assert_eq!(
            decode_config(&swapped),
            Err(WireError::Section(whole[first].0)),
            "the smaller tag after the larger one is rejected"
        );
    }
}

#[test]
fn v5_rejects_a_file_with_no_route() {
    assert_eq!(decode_config(&[5]), Err(WireError::Route));
    // A SCENERY section alone: well formed, and still no route.
    assert_eq!(
        decode_config(&[5, 4, 1, 6, 0, 0, 0, 0, 0, 0]),
        Err(WireError::Route)
    );
}

#[test]
fn v5_rejects_a_bad_length() {
    // The length runs past the end of the file.
    assert_eq!(
        decode_config(&[5, 1, 1, 100, 2, 97, 98, 0]),
        Err(WireError::Truncated(4))
    );
    // The payload holds one byte more than its content.
    assert_eq!(
        decode_config(&[5, 1, 1, 5, 2, 97, 98, 0, 0]),
        Err(WireError::Trailing(8))
    );
    // The section ends inside the polyline string. The bytes that would finish it are in the file, but
    // outside the section: a section's reader never reads past its own length.
    assert!(matches!(
        decode_config(&[5, 1, 1, 2, 2, 97, 98, 0]),
        Err(WireError::Truncated(_))
    ));
}

#[test]
fn v5_rejects_an_unknown_version() {
    assert_eq!(
        decode_config(&[5, 1, 2, 4, 2, 97, 98, 0]),
        Err(WireError::Version(2)),
        "a section layout this reader does not know"
    );
    assert_eq!(
        decode_config(&[3]),
        Err(WireError::Version(3)),
        "another format"
    );
    assert_eq!(decode_config(&[]), Err(WireError::Truncated(0)));
}

#[test]
fn v5_codes_are_stable() {
    assert_eq!(WireError::Section(0).code(), "WIRE_SECTION");
    assert_eq!(WireError::Route.code(), "WIRE_ROUTE");
}

// ── lib-retire-animation Phase 1: the committed fixtures lose their animation ───────────────────────

const RETIRE_FIXTURES: [&str; 2] = ["home.bin", "track.bin"];

fn fixture(path: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(path)
}

/// The config with every animation channel dropped: the static values stay as they are.
fn without_animation(mut config: EngineConfig) -> EngineConfig {
    for object in config.scenery.iter_mut().flat_map(|scenery| &mut scenery.objects) {
        object.animate = None;
        object.oscillate = None;
        object.shape = None;
    }
    for label in config.text.iter_mut().flat_map(|text| &mut text.labels) {
        label.animate = None;
        label.shape = None;
    }
    config
}

/// The migration, run once: `FIXTURE_STRIP_ANIM=1 cargo test --test config_wire_test strip_animation`.
/// Without the variable it does nothing (the `BASELINE_BLESS` form).
#[test]
fn strip_animation_from_fixtures() {
    if std::env::var("FIXTURE_STRIP_ANIM").is_ok_and(|value| value == "1") {
        for name in RETIRE_FIXTURES {
            let old = std::fs::read(fixture(&format!("pre-retire/{name}"))).expect("the old fixture");
            let config = decode_config(&old).expect("the old fixture decodes");
            let bytes = encode_config(&without_animation(config)).expect("it re-encodes");
            std::fs::write(fixture(name), bytes).expect("write the fixture");
        }
    }
}

/// The committed fixtures are the old configs minus animation, and nothing else changed.
#[test]
fn stripped_fixture_equals_base_minus_animation() {
    for name in RETIRE_FIXTURES {
        let old = std::fs::read(fixture(&format!("pre-retire/{name}"))).expect("the old fixture");
        let new = std::fs::read(fixture(name)).expect("the fixture");
        let old = decode_config(&old).expect("the old fixture decodes");
        let new = decode_config(&new).expect("the fixture decodes");
        assert_ne!(new, old, "{name}: the old fixture had no animation to drop");
        assert_eq!(new, without_animation(old), "{name}");
    }
}

// ── lib-world-objects Phase 3: the placed parts ride section VERSION 2 ──────────────────────────────

/// SCENERY v2 round-trips: the assets + the placed entries (Decision 1's static rows) encode into a
/// version-2 section and decode back equal, in track order (Decision 7's order). A placed-free
/// config re-encodes as version 1, byte-identical (the committed tracks' form).
#[test]
fn scenery_section_v2_round_trips_the_assets_and_placed_entries() {
    let cfg = EngineConfig {
        polyline: "_p~iF~ps|U".to_owned(),
        elevation: None,
        fields: vec![],
        fields_atlas: None,
        lane_spans: vec![],
        scenery: Some(SceneryConfig {
            atlas: AtlasGrid { cols: 2, rows: 2, px_width: 64, px_height: 64 },
            sprites: vec![],
            objects: vec![],
            assets: vec![wasm_engine::SceneryAsset { cell: 1, cell_span: [2, 1] }],
            placed: vec![PlacedObject { asset: 0, rotation_origin: [0.5, 1.0] }],
        }),
        text: None,
    };
    let bytes = encode_config(&cfg).expect("the v2 scenery config encodes");
    let back = decode_config(&bytes).expect("the v2 bytes decode");
    assert_eq!(back.scenery.as_ref(), cfg.scenery.as_ref());

    // A placed-free scenery config stays VERSION 1: the version byte sits right after the tag, and
    // the SCENERY section is the last section in this blob (no TEXT).
    let mut placed_free = cfg;
    placed_free.scenery = Some(SceneryConfig {
        atlas: AtlasGrid { cols: 2, rows: 2, px_width: 64, px_height: 64 },
        sprites: vec![],
        objects: vec![],
        assets: vec![],
        placed: vec![],
    });
    let v1_bytes = encode_config(&placed_free).expect("the v1 config encodes");
    let v1_version = bytes_last_section_version(&v1_bytes);
    let v2_version = bytes_last_section_version(&bytes);
    assert_eq!(v1_version, Some(1), "a placed-free config stays version 1");
    assert_eq!(v2_version, Some(2), "placed data rides a version-2 section");
}

/// TEXT v2 round-trips: the placed labels (Decision 2's static rows — text + colour) encode into a
/// version-2 section and decode back equal, in track order.
#[test]
fn text_section_v2_round_trips_the_placed_labels() {
    let cfg = EngineConfig {
        polyline: "_p~iF~ps|U".to_owned(),
        elevation: None,
        fields: vec![],
        fields_atlas: None,
        lane_spans: vec![],
        scenery: None,
        text: Some(wasm_engine::TextConfig {
            font: FontConfig {
                scale_w: 256.0,
                scale_h: 256.0,
                line_height: 16.0,
                base: 12.0,
                glyphs: vec![GlyphRecord {
                    id: 65,
                    u0: 0.0,
                    v0: 0.0,
                    u1: 11.0 / 256.0,
                    v1: 14.0 / 256.0,
                    xoffset: -1.0,
                    yoffset: -1.0,
                    width: 11.0,
                    height: 14.0,
                    xadvance: 10.0,
                }],
            },
            labels: vec![],
            placed: vec![PlacedLabel {
                color: [0.2, 0.4, 0.6],
                text: "HELLO".to_string(),
            }],
        }),
    };
    let bytes = encode_config(&cfg).expect("the v2 text config encodes");
    let back = decode_config(&bytes).expect("the v2 bytes decode");
    assert_eq!(back.text.as_ref(), cfg.text.as_ref());
}

/// Walk a blob's section frames and return the LAST section's version byte — the sections ascend and
/// SCENERY (4) / TEXT (5) are the last tags this engine reads, so the last frame is the one under test.
fn bytes_last_section_version(bytes: &[u8]) -> Option<u8> {
    let mut i = 1; // past WIRE_VERSION
    let mut last = None;
    while i + 2 < bytes.len() {
        let version = bytes[i + 1];
        // len: a uvarint (the fixtures' payloads are far below 128 bytes, so 1 byte)
        let len = bytes[i + 2] as usize;
        last = Some(version);
        i += 3 + len;
    }
    last
}
