//! Cargo-tests the text font/layout seams behind the pure `validate_text` / `layout` fns (engine-text.v1,
//! 1.1.0 road-only), so the riskiest decode/placement math is verified here, not in GL (Core Principle 1).
//! The road-anchored emit + the cz-sort back-to-front order ride on these and are pinned below.

use wasm_engine::camera::Camera;
use wasm_engine::consts::{CAMERA_HEIGHT, CULL_MAX_CZ, CULL_PAST_MARGIN_M, NEAR_PLANE};
use wasm_engine::vec::Vec3;
use wasm_engine::{
    Driver, Engine, EngineTestExt, FontConfig, GlyphRecord, KEYFRAMES_MAX, Keyframe, PlacedLabel,
    Preset, PropertyAnimation, RoadLabel, ShapeBinding, ShapeParam, ShapeVar,
    TEXT_FLOATS_PER_VERTEX, TextAnimation, TextConfig, TextError, TextShape, eval_chain, layout,
    s_reach, validate_text,
};

// Text's 5-float stride: [ndc_x, ndc_y, scale, uScaled, vScaled].
const T_STRIDE: usize = TEXT_FLOATS_PER_VERTEX;

// ── Mock font: the real Minecraft metrics for the glyphs the tests place (256² atlas, lineHeight 17,
// base 12), so the layout pin derives from SHIPPED numbers. `Z` (id 90) is a SYNTHETIC zero-size blank —
// not in the real atlas — used to pin the "blank glyph advances but emits no quad" rule deterministically.
const SCALE: f32 = 256.0;

/// Build a GlyphRecord from the BMFont px fields (the JS thin-record transform: UV = px / scale).
/// `xywh` = the atlas px rect [x, y, width, height]; `off` = placement [xoffset, yoffset].
fn glyph(id: u32, xywh: [f32; 4], off: [f32; 2], xadvance: f32) -> GlyphRecord {
    let [x, y, w, h] = xywh;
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

/// space ' ', '!', 'A', 'Z'(synthetic 0-size blank), 'g' — DELIBERATELY UNSORTED by id so the sort test
/// has something to do (validate_text sorts; layout requires sorted).
fn mock_glyphs() -> Vec<GlyphRecord> {
    vec![
        glyph(65, [29.0, 31.0, 11.0, 14.0], [-1.0, -1.0], 10.0), // A
        glyph(103, [41.0, 46.0, 10.0, 15.0], [-1.0, 2.0], 9.0), // g (descender: yoffset 2, height 15)
        glyph(33, [25.0, 219.0, 4.0, 14.0], [-1.0, -1.0], 3.0), // !
        glyph(32, [71.0, 61.0, 3.0, 3.0], [-1.0, 11.0], 5.0), // space (3×3 transparent rect, xadvance 5)
        // Z — SYNTHETIC zero-px-box blank (width/height 0 ⇒ layout skips it) with a valid non-empty UV rect
        // (so it still passes T2 — only the px BOX is zero, not the UV); xadvance 7 to pin the cursor step.
        GlyphRecord {
            id: 90,
            u0: 0.0,
            v0: 0.0,
            u1: 0.5 / SCALE,
            v1: 0.5 / SCALE,
            xoffset: 0.0,
            yoffset: 0.0,
            width: 0.0,
            height: 0.0,
            xadvance: 7.0,
        },
    ]
}

fn mock_font() -> FontConfig {
    FontConfig {
        scale_w: 256.0,
        scale_h: 256.0,
        line_height: 17.0,
        base: 12.0,
        glyphs: mock_glyphs(),
    }
}

fn sorted_glyphs() -> Vec<GlyphRecord> {
    let mut g = mock_glyphs();
    g.sort_by(|a, b| a.id.cmp(&b.id));
    g
}

// ── ST2: layout (pure fn) ────────────────────────────────────────────────────────────────────────

#[test]
fn layout_pins_visible_glyph_placement_against_hand_derived_metres() {
    // "Ag!" at mpp = 1.0 (height_m == lineHeight == 17 ⇒ 1 metre per atlas px ⇒ px ARE metres, so the
    // hand math reads off the BMFont fields directly). base = 12. Pen accumulates xadvance: A→10, g→19.
    //   corner metres: dx = (pen + xoffset [+ width]) · mpp ;  dy = (base − y_px) · mpp
    //   A: pen 0,  xoff −1, yoff −1, w 11, h 14 → dx_l −1, dx_r 10; dy_t 12−(−1)=13, dy_b 12−13=−1
    //   g: pen 10, xoff −1, yoff  2, w 10, h 15 → dx_l  9, dx_r 19; dy_t 12−2=10,   dy_b 12−17=−5 (descender)
    //   !: pen 19, xoff −1, yoff −1, w  4, h 14 → dx_l 18, dx_r 22; dy_t 13,        dy_b −1
    let quads = layout("Ag!", &sorted_glyphs(), 12.0, 1.0);
    assert_eq!(quads.len(), 3, "A, g, ! are all visible ⇒ 3 quads");
    let eps = 1e-5;
    let pin = |q: &wasm_engine::GlyphQuad, dx_l, dx_r, dy_b, dy_t, name: &str| {
        assert!(
            (q.dx_l - dx_l as f32).abs() < eps
                && (q.dx_r - dx_r as f32).abs() < eps
                && (q.dy_b - dy_b as f32).abs() < eps
                && (q.dy_t - dy_t as f32).abs() < eps,
            "{name}: got dx[{},{}] dy[{},{}], want dx[{dx_l},{dx_r}] dy[{dy_b},{dy_t}]",
            q.dx_l,
            q.dx_r,
            q.dy_b,
            q.dy_t
        );
    };
    pin(&quads[0], -1.0, 10.0, -1.0, 13.0, "A");
    pin(
        &quads[1],
        9.0,
        19.0,
        -5.0,
        10.0,
        "g (descender below baseline)",
    );
    pin(&quads[2], 18.0, 22.0, -1.0, 13.0, "!");

    // UV carried straight through (the JS thin-record's px/scale): A's atlas rect.
    let a = &quads[0];
    assert!(
        (a.u0 - 29.0 / SCALE).abs() < eps
            && (a.v0 - 31.0 / SCALE).abs() < eps
            && (a.u1 - 40.0 / SCALE).abs() < eps
            && (a.v1 - 45.0 / SCALE).abs() < eps,
        "A's UV rect = its atlas px / scaleW,H; v0 is the atlas TOP (unflipped)"
    );
}

#[test]
fn layout_scales_by_mpp() {
    // Same string, mpp halved (height_m = 8.5) ⇒ every metre offset halves. Pins that mpp is the px→metre
    // factor, the ONLY knob the anchor differs by (road height_m/lineHeight vs camera 1/lineHeight).
    let full = layout("A", &sorted_glyphs(), 12.0, 1.0);
    let half = layout("A", &sorted_glyphs(), 12.0, 0.5);
    let eps = 1e-6;
    assert!(
        (half[0].dx_l - full[0].dx_l * 0.5).abs() < eps
            && (half[0].dx_r - full[0].dx_r * 0.5).abs() < eps
            && (half[0].dy_t - full[0].dy_t * 0.5).abs() < eps
            && (half[0].dy_b - full[0].dy_b * 0.5).abs() < eps,
        "halving mpp halves every metre offset"
    );
}

#[test]
fn layout_blank_glyph_advances_the_pen_without_a_quad() {
    // 'Z' is a ZERO-size blank: it emits NO quad (width 0) yet advances the pen by its xadvance (7), so the
    // glyph AFTER it shifts right by 7. "AZA": A(pen 0)·Z(pen 10, skip, +7)·A(pen 17). The 2nd A's dx_l =
    // 17 + xoffset(−1) = 16 — proof the blank advanced the cursor. (space, a 3×3 transparent rect, is the
    // OTHER blank case — verified alpha-0; the next test pins that it emits an invisible quad, not nothing.)
    let quads = layout("AZA", &sorted_glyphs(), 12.0, 1.0);
    assert_eq!(
        quads.len(),
        2,
        "Z (0-size) emits no quad ⇒ only the two A's"
    );
    assert!(
        (quads[0].dx_l - (-1.0)).abs() < 1e-5,
        "first A at pen 0 ⇒ dx_l −1"
    );
    assert!(
        (quads[1].dx_l - 16.0).abs() < 1e-5,
        "second A at pen 17 (A's 10 + Z's 7) ⇒ dx_l 16 — the blank advanced the cursor"
    );
}

#[test]
fn layout_space_advances_the_pen_without_a_quad() {
    // space (id 32) is WHITESPACE (`char::is_whitespace`), so it advances the pen by xadvance (5) but emits
    // NO quad (engine-text.v1 §1) — even though its 3×3 cell is non-degenerate. Skipping it (vs an invisible
    // quad) avoids a coarse-mip neighbour-bleed smudge at distance (the space cell is far smaller than glyph
    // cells, so it would dissolve first). "A A": A(pen 0)·space(pen 10, skip, +5)·A(pen 15). 2 quads; 2nd A dx_l 14.
    let quads = layout("A A", &sorted_glyphs(), 12.0, 1.0);
    assert_eq!(
        quads.len(),
        2,
        "space is whitespace ⇒ no quad (it only advances the pen)"
    );
    assert!(
        (quads[1].dx_l - 14.0).abs() < 1e-5,
        "second quad (2nd A) at pen 15 (A 10 + space 5) ⇒ dx_l 14"
    );
}

#[test]
fn layout_is_deterministic() {
    // Same inputs ⇒ byte-identical output (§13). The whole text path rests on this (the FACT gate, ST5).
    let a = layout("Ag! A", &sorted_glyphs(), 12.0, 0.75);
    let b = layout("Ag! A", &sorted_glyphs(), 12.0, 0.75);
    assert_eq!(
        a, b,
        "layout is a pure deterministic function of its inputs"
    );
}

// ── ST1: validate_text (T1–T8) ───────────────────────────────────────────────────────────────────

fn road(text: &str, s: f32) -> RoadLabel {
    RoadLabel {
        s,
        lateral: 4.0,
        elevation_m: 0.0,
        height_m: 2.0,
        color: [1.0, 1.0, 1.0],
        text: text.to_string(),
        animate: None,
        shape: None,
    }
}
fn valid_text() -> TextConfig {
    TextConfig {
        font: mock_font(),
        labels: vec![road("Ag!", 100.0), road("A A", 200.0)],
        placed: vec![],
    }
}

#[test]
fn validate_text_accepts_a_valid_config_and_sorts_glyphs_by_id() {
    let out = validate_text(valid_text(), 5000.0).expect("a valid config must pass");
    let ids: Vec<u32> = out.font.glyphs.iter().map(|g| g.id).collect();
    assert_eq!(
        ids,
        vec![32, 33, 65, 90, 103],
        "glyphs must be id-sorted (layout / T6 binary-search them)"
    );
}

#[test]
fn validate_text_rejects_each_domain_error() {
    let len = 5000.0;
    let reject = |mutate: &dyn Fn(&mut TextConfig), want: TextError| {
        let mut c = valid_text();
        mutate(&mut c);
        assert_eq!(validate_text(c, len), Err(want));
    };
    // T1 — font dims: a non-positive lineHeight · a negative base · a non-finite one (a NaN-only check
    // passes +∞, and an infinite lineHeight lays every quad out at a degenerate metre-per-px).
    reject(&|c| c.font.line_height = 0.0, TextError::FontDims);
    reject(&|c| c.font.base = -1.0, TextError::FontDims);
    reject(&|c| c.font.line_height = f32::INFINITY, TextError::FontDims);
    // T2 — a glyph rect: an empty UV (u0 ≥ u1) · a negative size · a non-finite metric (a NaN offset
    // or advance lays out NaN corners that reach the buffer — reproduced in the 2026-11-29 review).
    reject(
        &|c| c.font.glyphs[0].u1 = c.font.glyphs[0].u0,
        TextError::Glyph,
    );
    reject(&|c| c.font.glyphs[0].width = -1.0, TextError::Glyph);
    reject(&|c| c.font.glyphs[0].xoffset = f32::NAN, TextError::Glyph);
    reject(&|c| c.font.glyphs[0].xadvance = f32::INFINITY, TextError::Glyph);
    // T3 — a duplicate glyph id.
    reject(
        &|c| c.font.glyphs[1].id = c.font.glyphs[0].id,
        TextError::DuplicateId,
    );
    // T4 — a negative heightM · a label color outside [0,1]. heightM == 0 is legal (an explicitly hidden
    // label, 2026-08-05, the scenery O5 precedent) — see `validate_text_accepts_a_zero_height_label` below.
    // +∞ rejects too (the O5 idiom hazard).
    reject(
        &|c| set_road_height(&mut c.labels[0], -0.1),
        TextError::Label,
    );
    reject(
        &|c| set_color(&mut c.labels[1], [2.0, 0.0, 0.0]),
        TextError::Label,
    );
    reject(
        &|c| set_road_height(&mut c.labels[0], f32::INFINITY),
        TextError::Label,
    );
    // T5 — a road s past the track end · a NaN lateral · a ±∞ lateral or elevation.
    reject(&|c| set_road_s(&mut c.labels[0], 6000.0), TextError::RoadS);
    reject(
        &|c| set_road_lateral(&mut c.labels[0], f32::NAN),
        TextError::RoadS,
    );
    reject(
        &|c| set_road_lateral(&mut c.labels[0], f32::INFINITY),
        TextError::RoadS,
    );
    reject(
        &|c| c.labels[0].elevation_m = f32::NEG_INFINITY,
        TextError::RoadS,
    );
    // T6 — a label text with a codepoint ('B' = 66) NOT in the font {32,33,65,90,103}.
    reject(&|c| set_text(&mut c.labels[0], "AB"), TextError::Codepoint);
}

#[test]
fn validate_text_accepts_a_zero_height_label() {
    // T4 (2026-08-05, Tiger's call, the scenery O5 precedent): heightM == 0 authors an explicitly hidden
    // label — validation must accept it. engine.rs (`set_text`) bakes glyph quads at a fixed canonical
    // unit, not at `label.height_m`, so `height_scale` is a plain multiply, same as O5's scale — no
    // division, no NaN trap. See `road_label_pops_in_once_its_own_heightM_spring_settles_away_from_zero`
    // (below, near-cull section) for the render-level twin of this validation-level check.
    let mut c = valid_text();
    set_road_height(&mut c.labels[0], 0.0);
    assert!(
        validate_text(c, 5000.0).is_ok(),
        "heightM == 0 must be accepted — it means \"hidden\", not \"malformed\""
    );
}

// — small label mutators (keep the rejection table above readable) —
fn set_road_height(l: &mut RoadLabel, v: f32) {
    l.height_m = v;
}
fn set_road_s(l: &mut RoadLabel, v: f32) {
    l.s = v;
}
fn set_road_lateral(l: &mut RoadLabel, v: f32) {
    l.lateral = v;
}
fn set_color(l: &mut RoadLabel, c: [f32; 3]) {
    l.color = c;
}
fn set_text(l: &mut RoadLabel, t: &str) {
    l.text = t.to_string();
}

// ── ST3: road-anchored emit (the scenery-frame billboard) ──────────────────────────────────────────

fn one_road_label(s: f32, text: &str, height_m: f32) -> TextConfig {
    TextConfig {
        font: mock_font(),
        labels: vec![RoadLabel {
            s,
            lateral: 0.0,
            elevation_m: 0.0,
            height_m,
            color: [0.2, 0.4, 0.6],
            text: text.to_string(),
            animate: None,
            shape: None,
        }],
        placed: vec![],
    }
}

// A's atlas UV rect (x29 y31 w11 h14 / 256), v0 = atlas TOP (unflipped).
fn a_uv() -> [f32; 4] {
    [29.0 / SCALE, 31.0 / SCALE, 40.0 / SCALE, 45.0 / SCALE]
}

#[test]
fn road_label_emit_pins_glyph_corners_to_camera_project() {
    // "A" at s=30 on the MOCK flat early straight (seg 0: Straight slope 0, s∈[0,50]) ⇒ centreline (0,0,30),
    // N(s) = right = (1,0,0). height_m = lineHeight = 17 ⇒ mpp = 1.0 (px ARE metres): A's quad spans the
    // BMFont px directly — dx ∈ [−1, 10], dy ∈ [−1, 13] above the y=0 baseline (the road surface at lateral 0).
    let mut engine =
        Engine::demo_with_text(one_road_label(30.0, "A", 17.0)).expect("valid text builds");
    engine.core.position = 0.0;

    let buf = engine.text_buffer();
    assert_eq!(
        buf.len(),
        4 * T_STRIDE,
        "one visible glyph = 1 quad = 4 unique corners × stride 5"
    );

    // PIN [ndc_x, ndc_y, scale] to an INDEPENDENT Camera::project of the KNOWN world corners — proves the
    // road frame (base + N(s)·dx + up·dy) and the projection are correct.
    let cam = Camera::at(&engine.sample(engine.core.position), 0.0, CAMERA_HEIGHT);
    let corner = |x: f32, y: f32| Vec3 { x, y, z: 30.0 };
    let emitted = |i: usize| {
        (
            buf[i * T_STRIDE],
            buf[i * T_STRIDE + 1],
            buf[i * T_STRIDE + 2],
        )
    };
    let matches = |a: (f32, f32, f32), w: Vec3| {
        let p = cam.project(w).expect("corner in front of the camera");
        (a.0 - p.0).abs() < 1e-5 && (a.1 - p.1).abs() < 1e-5 && (a.2 - p.2).abs() < 1e-5
    };
    // quad-index-buffer Phase 7: push_quad4! emits 4 unique corners ⇒ verts 0, 1, 2, 3 = BL, BR, TR, TL.
    assert!(
        matches(emitted(0), corner(-1.0, -1.0)),
        "BL = project of (−1, −1, 30)"
    );
    assert!(
        matches(emitted(1), corner(10.0, -1.0)),
        "BR = project of (10, −1, 30)"
    );
    assert!(
        matches(emitted(2), corner(10.0, 13.0)),
        "TR = project of (10, 13, 30)"
    );
    assert!(
        matches(emitted(3), corner(-1.0, 13.0)),
        "TL = project of (−1, 13, 30)"
    );

    // PIN the UV: the ÷scale round-trip recovers (u, v) against A's REAL cell. BL/BR carry v1 (bottom),
    // TR/TL carry v0 (atlas top) — the unflipped winding, scenery-identical.
    let [u0, v0, u1, v1] = a_uv();
    let uv = |i: usize| {
        (
            buf[i * T_STRIDE + 3] / buf[i * T_STRIDE + 2],
            buf[i * T_STRIDE + 4] / buf[i * T_STRIDE + 2],
        )
    };
    let approx = |a: f32, b: f32| (a - b).abs() < 1e-4;
    let chk = |i: usize, eu: f32, ev: f32, n: &str| {
        let (u, v) = uv(i);
        assert!(
            approx(u, eu) && approx(v, ev),
            "{n} UV ({u},{v}) want ({eu},{ev})"
        );
    };
    chk(0, u0, v1, "BL");
    chk(1, u1, v1, "BR");
    chk(2, u1, v0, "TR");
    chk(3, u0, v0, "TL");
}

#[test]
fn road_label_draw_range_carries_color_and_fill_is_byte_identical() {
    let mut engine =
        Engine::demo_with_text(one_road_label(30.0, "A", 17.0)).expect("valid text builds");
    engine.core.position = 0.0;

    // The production refill path must be byte-identical to the pure cargo seam (both run emit_text_into).
    let reference = engine.text_buffer();
    let n = engine.fill_text_buffer();
    assert_eq!(
        n,
        reference.len(),
        "the reused buffer holds the same float count"
    );
    assert_eq!(
        &engine.text.as_ref().unwrap().vbuf[..n],
        &reference[..],
        "zero-copy refill must be byte-identical to the pure emit (one shared emit_text_into)"
    );

    // The per-label draw range: [start, count, r, g, b, a] (road-anchored, 6-tuple — lib-world-objects
    // Decision 2; a road label's alpha is 1.0, so its blend is unchanged).
    let ranges = engine.text_draw_ranges();
    assert_eq!(ranges.len(), 6, "one emitted label ⇒ one 6-tuple range");
    assert_eq!(ranges[0], 0.0, "start vertex 0");
    // quad-index-buffer Phase 7: push_quad4! emits 4 unique corners per glyph quad, not 6 — and this
    // count is exactly what Phase 8's JS `quadRangeToIndexRange` divides by VERTS_PER_QUAD_INDEXED.
    assert_eq!(ranges[1], 4.0, "4 unique corners (one glyph quad)");
    assert!(
        (ranges[2] - 0.2).abs() < 1e-6
            && (ranges[3] - 0.4).abs() < 1e-6
            && (ranges[4] - 0.6).abs() < 1e-6,
        "the range carries the label's u_color"
    );
    assert_eq!(ranges[5], 1.0, "a road label's alpha is 1.0");

    let store_floats = engine.max_text_draw_bytes() / 4;
    assert!(
        n <= store_floats,
        "emit ({n}) must fit the store ({store_floats})"
    );
    assert_eq!(
        store_floats,
        4 * T_STRIDE,
        "one visible glyph ⇒ 1·6·5 worst-case floats"
    );
}

#[test]
fn road_labels_emit_back_to_front_by_view_depth() {
    // Two road labels (s=20 near, s=40 far), both in view from position 0. The pass blends with depthMask
    // off, so a later draw composites over an earlier ⇒ the FARTHER label (s=40, larger cz ⇒ SMALLER scale)
    // must emit FIRST (the scenery back-to-front idiom).
    let cfg = TextConfig {
        font: mock_font(),
        labels: vec![
            RoadLabel {
                s: 20.0,
                lateral: 0.0,
                elevation_m: 0.0,
                height_m: 2.0,
                color: [1.0, 1.0, 1.0],
                text: "A".to_string(),
                animate: None,
                shape: None,
            },
            RoadLabel {
                s: 40.0,
                lateral: 0.0,
                elevation_m: 0.0,
                height_m: 2.0,
                color: [1.0, 1.0, 1.0],
                text: "A".to_string(),
                animate: None,
                shape: None,
            },
        ],
        placed: vec![],
    };
    let mut engine = Engine::demo_with_text(cfg).expect("valid text builds");
    engine.core.position = 0.0;
    let buf = engine.text_buffer();
    assert_eq!(buf.len(), 8 * T_STRIDE, "two visible labels = 8 unique corners");
    let first_scale = buf[2];
    let second_scale = buf[4 * T_STRIDE + 2];
    assert!(
        first_scale < second_scale,
        "the FARTHER label (smaller scale {first_scale}) emits before the nearer ({second_scale})",
    );
}

#[test]
fn road_label_is_culled_when_behind_the_player() {
    let mut engine =
        Engine::demo_with_text(one_road_label(30.0, "A", 17.0)).expect("valid text builds");
    engine.core.position = 100.0; // window ≈ (100.25, 260.25); the label at s=30 is behind it
    assert!(
        engine.text_buffer().is_empty(),
        "a label behind the player's window emits nothing (all-or-nothing cull)"
    );
}

/// Independent cz check for a STATIC road label at `(label_s, lateral)` from the given player position —
/// the SAME `cz = (base − eye)·forward` formula `emit_text_into`'s sort key uses, computed directly
/// against `Camera`/`TrackPoint`, not through the code under test. (The scenery `static_object_cz` twin —
/// text and scenery share the same `TrackPoint` sample table, so the same MOCK-track bend applies.)
fn static_label_cz(label_s: f32, lateral: f32, player_position: f32) -> f32 {
    let engine = Engine::demo();
    let cam = Camera::at(&engine.sample(player_position), 0.0, CAMERA_HEIGHT);
    let lp = engine.sample(label_s);
    let base = Vec3 {
        x: lp.center.x + lp.right_x() * lateral,
        y: lp.center.y,
        z: lp.center.z + lp.right_z() * lateral,
    };
    base.sub(cam.pos).dot(cam.forward)
}

#[test]
fn road_label_is_culled_when_beyond_the_far_bound() {
    // The text twin of scenery's `billboard_is_culled_when_beyond_the_far_bound` — same MOCK-track bend
    // (seg1, Arc curvature 0.05, s∈[50,80]), same mechanism: a label's `s`-anchor can sit inside the
    // window while a large lateral offset on the bend pushes its true cz past CULL_MAX_CZ.
    let (label_s, lateral, position) = (100.0, -130.0, 20.0);
    let cz = static_label_cz(label_s, lateral, position);
    assert!(
        cz > CULL_MAX_CZ,
        "test setup must actually push the label past the far bound (cz={cz}, bound={CULL_MAX_CZ})"
    );

    let mut config = one_road_label(label_s, "A", 17.0);
    set_road_lateral(&mut config.labels[0], lateral);
    let mut engine = Engine::demo_with_text(config).expect("valid text builds");
    engine.core.position = position;
    assert!(
        engine.text_buffer().is_empty(),
        "a label whose camera-relative depth ({cz}) exceeds CULL_MAX_CZ ({CULL_MAX_CZ}) must be culled, \
         even with its s-anchor inside the window"
    );
}

#[test]
fn road_label_within_the_far_bound_still_renders() {
    // Control for the test above: a smaller lateral (-100) keeps cz < CULL_MAX_CZ — must still emit.
    let (label_s, lateral, position) = (100.0, -100.0, 20.0);
    let cz = static_label_cz(label_s, lateral, position);
    assert!(
        cz < CULL_MAX_CZ,
        "test setup must stay within the far bound (cz={cz}, bound={CULL_MAX_CZ})"
    );

    let mut config = one_road_label(label_s, "A", 17.0);
    set_road_lateral(&mut config.labels[0], lateral);
    let mut engine = Engine::demo_with_text(config).expect("valid text builds");
    engine.core.position = position;
    assert!(
        !engine.text_buffer().is_empty(),
        "a label within CULL_MAX_CZ must still render"
    );
}

// ── near / "past" cull (object-far-cull.md amendment, 2026-07-10) — the scenery near-cull's text twin ───

/// An `s` spring released well in the past (`at = -200`) with `response_distance = 20`, so by any driver
/// value used in the near-cull tests below it has settled — the text twin of scenery's `two_state` (but
/// custom `at`/`rd`, unlike the file's fixed-`at` `spring()` helper).
fn far_spring(from: f32, to: f32) -> PropertyAnimation {
    let mut keyframes = [Keyframe {
        at: 0.0,
        value: 0.0,
    }; KEYFRAMES_MAX];
    keyframes[0] = Keyframe {
        at: -200.0,
        value: to,
    };
    PropertyAnimation {
        driver: Driver::Distance,
        from,
        keyframes,
        n: 1,
        preset: Preset::Gentle,
        response_distance: 20.0,
        response_duration: 1.0,
        boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
    }
}

#[test]
fn road_label_is_culled_when_rendered_s_falls_more_than_the_buffer_behind_the_player() {
    // The text twin of scenery's `billboard_is_culled_when_rendered_s_falls_more_than_the_buffer_behind_
    // the_player`: a STATIC label behind the player is already eaten by the s-window pre-filter
    // (`road_label_is_culled_when_behind_the_player`) — a static fixture verifies nothing. This fixture is
    // s-ANIMATED: the authored anchor (70) sits BEHIND the window at player=80 (w_lo≈80.25) and is
    // admitted only because the `s` spring's reach widens the pre-filter margin.
    let label_s = 70.0; // authored anchor — behind the window at margin=0
    let position = 80.0;
    let lateral = 45.0; // same bend geometry as the far-cull repro (seg1, Arc κ=0.05, s∈[50,80])
    let s_spring = far_spring(70.0, 50.0);
    let rendered_s = eval_chain(&s_spring, position - label_s);
    assert!(
        (rendered_s - 50.0).abs() < 1.0,
        "test setup must let the spring settle near its target (rendered_s={rendered_s})"
    );

    // (A) — the rendered position has fallen more than CULL_PAST_MARGIN_M behind the player.
    assert!(
        rendered_s < position - CULL_PAST_MARGIN_M,
        "test setup must push the rendered s past the buffer (rendered_s={rendered_s}, bound={})",
        position - CULL_PAST_MARGIN_M
    );
    // (B) — the AUTHORED anchor still clears the widened s-window pre-filter (margin from the SAME spring).
    let margin = s_reach(&s_spring, label_s);
    let w_lo = position + NEAR_PLANE;
    assert!(
        label_s > w_lo - margin,
        "test setup must keep the anchor admitted by the widened pre-filter (anchor={label_s}, \
         w_lo-margin={}, margin={margin})",
        w_lo - margin
    );
    // (C) — the rendered position still projects in front of the camera today (visible, on-screen).
    let cz = static_label_cz(rendered_s, lateral, position);
    assert!(
        cz > 0.0 && cz <= CULL_MAX_CZ,
        "test setup must keep the label visible today (cz={cz})"
    );

    let mut config = one_road_label(label_s, "A", 17.0);
    set_road_lateral(&mut config.labels[0], lateral);
    config.labels[0].animate = Some(TextAnimation {
        s: Some(s_spring),
        ..Default::default()
    });
    let mut engine = Engine::demo_with_text(config).expect("valid text builds");
    engine.core.position = position;
    assert!(
        engine.text_buffer().is_empty(),
        "a label whose RENDERED s ({rendered_s}) has fallen more than CULL_PAST_MARGIN_M behind the \
         player ({position}) must be culled even though it still projects in front of the camera \
         (cz={cz}) — the near-cull's whole point"
    );
}

#[test]
fn road_label_animated_ahead_of_the_player_is_unaffected_by_the_near_cull() {
    // Control 1: same s-animated shape, rendered position stays AHEAD of the player ⇒ the near-cull must
    // not touch it.
    let label_s = 70.0;
    let position = 80.0;
    let lateral = 45.0;
    let s_spring = far_spring(70.0, 95.0);
    let rendered_s = eval_chain(&s_spring, position - label_s);
    assert!(
        rendered_s > position,
        "test setup must keep the rendered s AHEAD of the player (rendered_s={rendered_s})"
    );
    let cz = static_label_cz(rendered_s, lateral, position);
    assert!(
        cz > 0.0 && cz <= CULL_MAX_CZ,
        "test setup must keep the label visible today (cz={cz})"
    );

    let mut config = one_road_label(label_s, "A", 17.0);
    set_road_lateral(&mut config.labels[0], lateral);
    config.labels[0].animate = Some(TextAnimation {
        s: Some(s_spring),
        ..Default::default()
    });
    let mut engine = Engine::demo_with_text(config).expect("valid text builds");
    engine.core.position = position;
    assert!(
        !engine.text_buffer().is_empty(),
        "an animated label still ahead of the player must render, unaffected by the near-cull"
    );
}

#[test]
fn road_label_within_the_past_buffer_still_renders() {
    // Control 2 — discriminates "buffered" from the ungraced `rendered_s < position` rule: a label whose
    // RENDERED s lands only 5 m behind the player (inside CULL_PAST_MARGIN_M's 10 m grace) must still
    // render. Anchor (95) sits ahead of the window with margin=0 already; the animation swings the
    // RENDERED position backward past the player.
    let label_s = 95.0;
    let position = 80.0;
    let lateral = 45.0;
    let s_spring = far_spring(95.0, 75.0);
    let rendered_s = eval_chain(&s_spring, position - label_s);
    assert!(
        (rendered_s - 75.0).abs() < 1.0,
        "test setup must let the spring settle near its target (rendered_s={rendered_s})"
    );
    assert!(
        rendered_s < position && rendered_s > position - CULL_PAST_MARGIN_M,
        "test setup must land the rendered s WITHIN the buffer (rendered_s={rendered_s}, position={position})"
    );
    let cz = static_label_cz(rendered_s, lateral, position);
    assert!(
        cz > 0.0 && cz <= CULL_MAX_CZ,
        "test setup must keep the label visible today (cz={cz})"
    );

    let mut config = one_road_label(label_s, "A", 17.0);
    set_road_lateral(&mut config.labels[0], lateral);
    config.labels[0].animate = Some(TextAnimation {
        s: Some(s_spring),
        ..Default::default()
    });
    let mut engine = Engine::demo_with_text(config).expect("valid text builds");
    engine.core.position = position;
    assert!(
        !engine.text_buffer().is_empty(),
        "a label within the CULL_PAST_MARGIN_M grace distance must still render"
    );
}

#[test]
fn road_label_pops_in_once_its_own_heightm_spring_settles_away_from_zero() {
    // T4 (2026-08-05, Tiger's call, the scenery O5 precedent): `label.height_m == 0` authors "starts
    // hidden", and the gate must read the RESOLVED per-frame height (after resolve_text_prop), not the
    // declared `label.height_m` field frozen at authoring time — declared-field gating would keep a
    // pop-in label hidden FOREVER, since `resolve_text_prop`'s spring arm never reads `label.height_m`
    // again once `animate.heightM` exists. This also exercises the `set_text` construction-time fix
    // (glyph quads baked at a canonical unit, not at `height_m`) — the OLD `height_scale = resolved /
    // label.height_m` design could never have passed this test even with a resolved-value gate, since
    // its quads would still be permanently zero-size from the `mpp = 0 / lineHeight` bake.
    //
    // Pre-trigger, PURE math: a very negative `du` must resolve exactly to `from` == 0.
    let height_spring = far_spring(0.0, 5.0);
    let resolved_pre_trigger = eval_chain(&height_spring, -1000.0);
    assert_eq!(resolved_pre_trigger, 0.0, "test setup: far pre-trigger must resolve exactly to `from`");

    // Post-trigger, ENGINE-level: label 10 m AHEAD of the player — inside the forward window with no
    // `s`-animation needed to admit it — so a render failure here can only be the heightM gate.
    let label_s = 90.0;
    let position = 80.0;
    let resolved_after = eval_chain(&height_spring, position - label_s);
    assert!(
        (resolved_after - 5.0).abs() < 0.1,
        "test setup must let the spring settle near its target (resolved_after={resolved_after})"
    );

    let mut config = one_road_label(label_s, "A", 0.0); // height_m == 0 — starts hidden
    config.labels[0].animate = Some(TextAnimation {
        height_m: Some(height_spring),
        ..Default::default()
    });
    let mut engine = Engine::demo_with_text(config).expect("height_m == 0 must validate (T4, hidden)");
    engine.core.position = position;
    assert!(
        !engine.text_buffer().is_empty(),
        "once its own heightM spring has carried it away from 0 (resolved_after={resolved_after}), a \
         height_m == 0 (declared) label must render — the pop-in the gate exists to allow"
    );
}

// ── near-CLIP cull (cz < NEAR_PLANE, distinct from the s-position "past" cull above) ────────────────

#[test]
fn a_label_whose_cz_falls_inside_near_plane_is_culled() {
    // The scenery `a_card_whose_cz_falls_inside_near_plane_is_culled` twin: a label can drift to within
    // centimetres of the camera plane without ever falling BEHIND it — `Camera::project`'s CULL_MIN_CZ
    // (1e-4) lets it through, and `scale = CAMERA_DEPTH / cz` then blows up (cz → 0⁺ ⇒ scale → ∞),
    // splaying the glyph quad into a screen-spanning wedge instead of vanishing (the reported bug).
    let position = 30.0;
    let label_s = 30.1; // 0.1 m ahead — well inside NEAR_PLANE (0.25 m), still strictly in front (cz > 0)
    let cz = static_label_cz(label_s, 0.0, position);
    assert!(
        cz > 0.0 && cz < NEAR_PLANE,
        "test setup must land cz strictly between 0 and NEAR_PLANE (cz={cz})"
    );

    let mut engine =
        Engine::demo_with_text(one_road_label(label_s, "A", 17.0)).expect("valid text builds");
    engine.core.position = position;
    assert!(
        engine.text_buffer().is_empty(),
        "a label whose cz ({cz}) falls inside the near-clip margin must be culled, not rendered with a \
         blown-up scale"
    );
}

#[test]
fn a_label_just_beyond_near_plane_still_renders() {
    // Control for the test above: cz just OUTSIDE the near-clip margin must render normally.
    let position = 30.0;
    let label_s = 30.4; // 0.4 m ahead — just past NEAR_PLANE (0.25 m)
    let cz = static_label_cz(label_s, 0.0, position);
    assert!(
        cz >= NEAR_PLANE,
        "test setup must land cz at/beyond NEAR_PLANE (cz={cz})"
    );

    let mut engine =
        Engine::demo_with_text(one_road_label(label_s, "A", 17.0)).expect("valid text builds");
    engine.core.position = position;
    assert!(
        !engine.text_buffer().is_empty(),
        "a label just beyond the near-clip margin must still render"
    );
}

/// Independent MIN over "A"'s glyph corners' cz at `(label_s, height_m)` viewed from `player_position` —
/// the scenery `static_object_min_corner_cz` twin. Reads the REAL `dx_l`/`dx_r` off `layout()` (not a
/// hand-derived guess) so the fixture can't silently drift from the mock font's metrics; only `dx` enters
/// (forward.y = 0 ⇒ the `dy`/U term never contributes to cz, matching `emit_label`'s own math).
fn static_label_min_corner_cz(label_s: f32, height_m: f32, player_position: f32) -> f32 {
    let engine = Engine::demo();
    let cam = Camera::at(&engine.sample(player_position), 0.0, CAMERA_HEIGHT);
    let lp = engine.sample(label_s);
    let base = Vec3 {
        x: lp.center.x,
        y: lp.center.y,
        z: lp.center.z,
    };
    let right = Vec3 {
        x: lp.right_x(),
        y: 0.0,
        z: lp.right_z(),
    };
    let mpp = height_m / mock_font().line_height;
    let quad = &layout("A", &sorted_glyphs(), mock_font().base, mpp)[0];
    let cz_at = |dx: f32| {
        let corner = Vec3 {
            x: base.x + dx * right.x,
            y: base.y,
            z: base.z + dx * right.z,
        };
        corner.sub(cam.pos).dot(cam.forward)
    };
    cz_at(quad.dx_l).min(cz_at(quad.dx_r))
}

#[test]
fn a_label_whose_base_clears_near_plane_but_a_glyph_corner_dips_inside_it_is_culled() {
    // The residual gap a BASE-only near-clip check leaves open — the scenery
    // `a_card_whose_foot_clears_near_plane_but_a_corner_dips_inside_it_is_culled` twin. `emit_text_into`'s
    // `cz` guard reads only the label's BASE point; on a bend `right(s)` is NOT ⊥ cam.forward, so a large
    // `height_m` (which scales `dx_l`/`dx_r` via `mpp`) can push one glyph corner's cz well below the
    // base's even though the base itself cleared NEAR_PLANE. Seg1's Arc bend (curvature 0.05, s∈[50,80])
    // + height_m≈108.5 at s=65 reproduces exactly this (found via direct probe: base cz≈43.6, corner cz≈0.07).
    let (label_s, height_m, position) = (65.0, 108.5, 20.0);
    let base_cz = static_label_cz(label_s, 0.0, position);
    let min_corner_cz = static_label_min_corner_cz(label_s, height_m, position);
    assert!(
        base_cz >= NEAR_PLANE,
        "test setup must keep the BASE past NEAR_PLANE (base_cz={base_cz}) — else this degenerates into \
         the base-cull case already covered above"
    );
    assert!(
        min_corner_cz > 0.0 && min_corner_cz < NEAR_PLANE,
        "test setup must land the nearest glyph CORNER strictly inside NEAR_PLANE (min_corner_cz={min_corner_cz})"
    );

    let mut engine =
        Engine::demo_with_text(one_road_label(label_s, "A", height_m)).expect("valid text builds");
    engine.core.position = position;
    assert!(
        engine.text_buffer().is_empty(),
        "a label whose nearest glyph corner ({min_corner_cz}) dips inside NEAR_PLANE must be culled, even \
         though its base ({base_cz}) clears it — a base-only check misses this on a bend"
    );
}

#[test]
fn no_text_declared_emits_a_byte_identical_baseline() {
    let engine = Engine::demo(); // no text member
    assert!(
        engine.text_buffer().is_empty(),
        "no text declared ⇒ the text pass emits nothing (contract 6.1)"
    );
}

// ── ST3 (cz-sort discriminator): the bend where reverse-s would fail — the forwarded §8 fix ──────────

#[test]
fn cz_sort_orders_a_divergent_pair_far_first_where_reverse_s_would_fail() {
    // EARNS the cz-sort over the cheaper reverse-s (the forwarded §8 finding — the text twin of the scenery
    // `cz_sort_orders_a_divergent_pair_far_first_where_reverse_s_would_fail` pin). On a straight, descending-cz
    // ≡ descending-s, so reverse-s and cz-sort agree — `road_labels_emit_back_to_front_by_view_depth` cannot
    // tell them apart. Here view-depth FOLDS: player at s=249, the label at s=380 is FARTHER than the one at
    // s=408 — the LOWER-s label is the farther one (the same MOCK bend; 17 494 such divergent pairs exist).
    //   • cz-sort  ⇒ emits s=380 (far) FIRST, then s=408 (near): correct back-to-front for the blend.
    //   • reverse-s ⇒ emits s=408 (higher s) FIRST: NEAR-over-far, the wrong composite order.
    let label = |s: f32| RoadLabel {
        s,
        lateral: 0.0,
        elevation_m: 0.0,
        height_m: 2.0,
        color: [1.0, 1.0, 1.0],
        text: "A".to_string(),
        animate: None,
        shape: None,
    };
    let cfg = TextConfig {
        font: mock_font(),
        labels: vec![label(380.0), label(408.0)],
        placed: vec![],
    };
    let mut engine = Engine::demo_with_text(cfg).expect("valid text builds");
    engine.core.position = 249.0; // the bend where s=380 is FARTHER than s=408

    // Divergence precondition, INDEPENDENTLY: cz = (base − eye)·forward (lateral 0 ⇒ base = center).
    let cam = Camera::at(&engine.sample(engine.core.position), 0.0, CAMERA_HEIGHT);
    let cz = |s: f32| engine.sample(s).center.sub(cam.pos).dot(cam.forward);
    let (cz_380, cz_408) = (cz(380.0), cz(408.0));
    assert!(
        380.0 < 408.0 && cz_380 > cz_408,
        "divergence precondition: the LOWER-s label (s=380, cz {cz_380:.1}) is FARTHER than s=408 (cz {cz_408:.1})"
    );

    let buf = engine.text_buffer();
    assert_eq!(buf.len(), 8 * T_STRIDE, "two visible labels ⇒ 8 unique corners");
    // Far-first ⇒ first_scale (s=380, larger cz) < second_scale (s=408, smaller cz). reverse-s would emit
    // s=408 first ⇒ first_scale > second_scale ⇒ this assertion FAILS. So it discriminates.
    let first_scale = buf[2];
    let second_scale = buf[4 * T_STRIDE + 2];
    assert!(
        first_scale < second_scale,
        "cz-sort must emit the FARTHER (lower-s here) label first: first scale {first_scale} vs second {second_scale}; reverse-s would invert this"
    );
}

// ── P2: animation MODEL — animate (T7) + shape (T8) validation ───────────────────────────────────────
// The animate/shape are stored INERT at this phase (no emit yet — P3/P4); here we pin the frozen set's
// validation reuses the scenery evaluators' rules (spring = anim_bad; shape = the O10 twin text_shape_bad).

/// A minimal valid distance spring: the n=1 chain `from → (from+1)` released at −15 m. `boundaries` zeroed
/// (set_text fills them at P3); validation reads only the spec, not the boundaries.
fn spring_from(from: f32) -> PropertyAnimation {
    let mut keyframes = [Keyframe {
        at: 0.0,
        value: 0.0,
    }; KEYFRAMES_MAX];
    keyframes[0] = Keyframe {
        at: -15.0,
        value: from + 1.0,
    };
    PropertyAnimation {
        driver: Driver::Distance,
        from,
        keyframes,
        n: 1,
        preset: Preset::Gentle,
        response_distance: 15.0,
        response_duration: 1.0,
        boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
    }
}

#[test]
fn validate_text_accepts_a_valid_animate_and_shape() {
    // A label springing heightM + shaping elevationM by a valid position-equation — DIFFERENT props, so
    // single-channel holds; both channels numerically clean ⇒ T7/T8 pass.
    let mut c = valid_text();
    c.labels[0].animate = Some(TextAnimation {
        height_m: Some(spring_from(2.0)),
        ..Default::default()
    });
    c.labels[0].shape = Some(TextShape {
        elevation_m: Some(ShapeBinding {
            x: ShapeVar::Position,
            program: wasm_engine::expr::parse("sin(s)").expect("valid expr"),
        }),
        ..Default::default()
    });
    assert!(
        validate_text(c, 5000.0).is_ok(),
        "a valid animate + shape must pass T7/T8"
    );
}

#[test]
fn validate_text_rejects_a_malformed_animate() {
    // T7 — a spring with a NON-FINITE `from` (the reused scenery `anim_bad`) ⇒ TEXT_ANIM.
    let mut c = valid_text();
    c.labels[0].animate = Some(TextAnimation {
        lateral: Some(spring_from(f32::NAN)),
        ..Default::default()
    });
    assert_eq!(validate_text(c, 5000.0), Err(TextError::Anim));
}

#[test]
fn validate_text_rejects_a_malformed_shape() {
    // T8a — an `x:"t"` binding with NO `t` spec (the pairing rule) ⇒ TEXT_SHAPE.
    let mut c = valid_text();
    c.labels[0].shape = Some(TextShape {
        lateral: Some(ShapeBinding {
            x: ShapeVar::T,
            program: wasm_engine::expr::parse("sin(t)").expect("valid expr"),
        }),
        t: None,
        ..Default::default()
    });
    assert_eq!(validate_text(c, 5000.0), Err(TextError::Shape));

    // T8b — single-channel: a prop that is BOTH shaped and sprung ⇒ TEXT_SHAPE.
    let mut c2 = valid_text();
    c2.labels[0].animate = Some(TextAnimation {
        lateral: Some(spring_from(0.0)),
        ..Default::default()
    });
    c2.labels[0].shape = Some(TextShape {
        lateral: Some(ShapeBinding {
            x: ShapeVar::Position,
            program: wasm_engine::expr::parse("s").expect("valid expr"),
        }),
        ..Default::default()
    });
    assert_eq!(validate_text(c2, 5000.0), Err(TextError::Shape));
}

// ── P3: spring/keyframe EMIT (distance-driven) — the FACT determinism gate ────────────────────────────

/// A distance spring: the n=1 chain `from → to` released at −15 m (settle 15 m). `boundaries` zeroed here;
/// `set_text` fills them (`chain_boundaries`) when the engine is built.
fn spring(from: f32, to: f32) -> PropertyAnimation {
    let mut keyframes = [Keyframe {
        at: 0.0,
        value: 0.0,
    }; KEYFRAMES_MAX];
    keyframes[0] = Keyframe {
        at: -15.0,
        value: to,
    };
    PropertyAnimation {
        driver: Driver::Distance,
        from,
        keyframes,
        n: 1,
        preset: Preset::Gentle,
        response_distance: 15.0,
        response_duration: 1.0,
        boundaries: [(0.0, 0.0); KEYFRAMES_MAX],
    }
}

/// One animated label at `s`; height_m = lineHeight (mpp 1.0 — px are metres), lateral/elevation konst 0.
fn animated_label(s: f32, animate: TextAnimation) -> TextConfig {
    TextConfig {
        font: mock_font(),
        labels: vec![RoadLabel {
            s,
            lateral: 0.0,
            elevation_m: 0.0,
            height_m: 17.0,
            color: [1.0, 1.0, 1.0],
            text: "A".to_string(),
            animate: Some(animate),
            shape: None,
        }],
        placed: vec![],
    }
}

#[test]
fn animated_text_is_a_deterministic_function_of_player_s() {
    // §8 determinism (6.2): the emit is a PURE fn of player_s — no wall-clock, no hysteresis. A label at s=40
    // springing lateral 0→6. Two engines at the same position emit byte-identically; a scrub A→B→A returns to
    // A's exact bytes (state-based, not path-based — the distance driver, no trigger store).
    let cfg = || {
        animated_label(
            40.0,
            TextAnimation {
                lateral: Some(spring(0.0, 6.0)),
                ..Default::default()
            },
        )
    };
    let mut e1 = Engine::demo_with_text(cfg()).expect("valid");
    let mut e2 = Engine::demo_with_text(cfg()).expect("valid");
    e1.core.position = 32.0; // driver = −8 > at −15 ⇒ mid-flight (lateral moved off `from`)
    e2.core.position = 32.0;
    assert_eq!(
        e1.text_buffer(),
        e2.text_buffer(),
        "same player_s ⇒ byte-identical (no wall-clock)"
    );

    let mut e = Engine::demo_with_text(cfg()).expect("valid");
    e.core.position = 32.0;
    let at_a = e.text_buffer();
    e.core.position = 46.0; // scrub PAST the label (now behind ⇒ culled)
    let _ = e.text_buffer();
    e.core.position = 32.0; // scrub BACK
    assert_eq!(
        at_a,
        e.text_buffer(),
        "scrub A→B→A returns to A's exact bytes (state-based)"
    );
}

#[test]
fn an_animated_lateral_shifts_the_emitted_base_off_the_constant() {
    // At a MID-FLIGHT position the sprung lateral has moved off `from` (0) toward `to` (6), so the emitted
    // base.x — hence the projected ndc_x — differs from the SAME label with a constant lateral 0. Proves the
    // spring is wired into emit (the konsts / font / height are identical; only the spring differs).
    let mut animated = Engine::demo_with_text(animated_label(
        40.0,
        TextAnimation {
            lateral: Some(spring(0.0, 6.0)),
            ..Default::default()
        },
    ))
    .expect("valid");
    animated.core.position = 32.0; // driver = −8 ⇒ mid-flight, lateral > 0
    let a = animated.text_buffer();

    let mut constant = Engine::demo_with_text(one_road_label(40.0, "A", 17.0)).expect("valid"); // lateral 0, no anim
    constant.core.position = 32.0;
    let c = constant.text_buffer();

    assert_eq!(a.len(), c.len(), "same glyph count");
    // On the flat straight N(s) = (1,0,0), so lateral > 0 shifts base.x > 0 ⇒ the BL corner's ndc_x moves.
    assert!(
        (a[0] - c[0]).abs() > 1e-4,
        "an animated lateral must shift ndc_x off the constant baseline: {} vs {}",
        a[0],
        c[0]
    );
}

#[test]
fn an_animated_s_renders_the_base_off_its_authored_anchor() {
    // A label authored at s=40 with an `s` spring 40 → 45: the authored s stays the cull/driver ANCHOR, the
    // RENDERED s is the spring value. At a mid-flight position rendered s > 40, so on the flat straight
    // (center.z = s) the glyph projects FARTHER — a SMALLER scale — than the same label with a constant s=40.
    let mut animated = Engine::demo_with_text(animated_label(
        40.0,
        TextAnimation {
            s: Some(spring(40.0, 45.0)),
            ..Default::default()
        },
    ))
    .expect("valid");
    animated.core.position = 32.0; // driver = −8 ⇒ mid-flight, rendered s ∈ (40, 45)
    let a = animated.text_buffer();
    assert_eq!(a.len(), 4 * T_STRIDE, "one visible glyph");

    let mut constant = Engine::demo_with_text(one_road_label(40.0, "A", 17.0)).expect("valid"); // s=40, no anim
    constant.core.position = 32.0;
    let c = constant.text_buffer();

    assert!(
        a[2] < c[2],
        "rendered s > authored 40 ⇒ farther ⇒ smaller scale than the constant-s label: {} vs {}",
        a[2],
        c[2]
    );
}

// ── P4: shape channel (equation-derived positional props) — the FACT gate ─────────────────────────────

/// One shaped label at `s`; positional props derived by `shape`. height_m = lineHeight (mpp 1.0).
fn shaped_label(s: f32, shape: TextShape) -> TextConfig {
    TextConfig {
        font: mock_font(),
        labels: vec![RoadLabel {
            s,
            lateral: 0.0,
            elevation_m: 0.0,
            height_m: 17.0,
            color: [1.0, 1.0, 1.0],
            text: "A".to_string(),
            animate: None,
            shape: Some(shape),
        }],
        placed: vec![],
    }
}

#[test]
fn a_position_shaped_elevation_derives_the_base_off_the_constant() {
    // elevationM = 0.1·position (the vehicle's arc-length, spelled `s` for the position source) ⇒ a shaped
    // label's base.y — hence ndc_y — differs from a constant-elevation label at the same position (derived
    // each frame by eval_expr, not a stored constant).
    let shape = TextShape {
        elevation_m: Some(ShapeBinding {
            x: ShapeVar::Position,
            program: wasm_engine::expr::parse("0.1*s").expect("valid"),
        }),
        ..Default::default()
    };
    let mut shaped = Engine::demo_with_text(shaped_label(40.0, shape)).expect("valid");
    shaped.core.position = 32.0; // elevationM = 0.1·32 = 3.2
    let a = shaped.text_buffer();
    let mut constant = Engine::demo_with_text(one_road_label(40.0, "A", 17.0)).expect("valid"); // elevation 0
    constant.core.position = 32.0;
    let c = constant.text_buffer();
    assert_eq!(a.len(), c.len(), "same glyph count");
    assert!(
        (a[1] - c[1]).abs() > 1e-4,
        "a position-shaped elevation must shift ndc_y off the constant baseline: {} vs {}",
        a[1],
        c[1]
    );
}

#[test]
fn a_parametric_pair_derives_both_props_from_the_shared_t() {
    // lateral = t and elevationM = 0.5·t on ONE distance `t` track ⇒ a parametric point (x(t), y(t)): the
    // base moves in BOTH x (lateral) and y (elevation) from the shared, memoized `t`. at = −30 arms the sweep
    // 30 m before the label so `t` advances while the label is still ahead (visible).
    let shape = TextShape {
        t: Some(ShapeParam {
            range: [0.0, 6.0],
            driver: Driver::Distance,
            at: -30.0,
            over: 30.0,
            looped: false,
        }),
        lateral: Some(ShapeBinding {
            x: ShapeVar::T,
            program: wasm_engine::expr::parse("t").expect("valid"),
        }),
        elevation_m: Some(ShapeBinding {
            x: ShapeVar::T,
            program: wasm_engine::expr::parse("0.5*t").expect("valid"),
        }),
        ..Default::default()
    };
    let mut e = Engine::demo_with_text(shaped_label(40.0, shape)).expect("valid");
    e.core.position = 20.0; // raw = (20 − 40 − (−30))/30 = 10/30; t = 0.333·6 = 2.0 ⇒ lateral 2.0, elevationM 1.0
    let a = e.text_buffer();
    assert_eq!(a.len(), 4 * T_STRIDE, "one visible glyph");
    let mut constant = Engine::demo_with_text(one_road_label(40.0, "A", 17.0)).expect("valid");
    constant.core.position = 20.0;
    let c = constant.text_buffer();
    assert!(
        (a[0] - c[0]).abs() > 1e-4,
        "parametric lateral = t shifts ndc_x: {} vs {}",
        a[0],
        c[0]
    );
    assert!(
        (a[1] - c[1]).abs() > 1e-4,
        "parametric elevationM = f(t) shifts ndc_y: {} vs {}",
        a[1],
        c[1]
    );
}

#[test]
fn validate_text_rejects_a_time_driven_shape_track() {
    // §8 is DISTANCE-ONLY — a `time`-driven `t` track is reserved; T8 rejects it fail-loud.
    let shape = TextShape {
        t: Some(ShapeParam {
            range: [0.0, 6.0],
            driver: Driver::Time,
            at: 0.0,
            over: 30.0,
            looped: false,
        }),
        lateral: Some(ShapeBinding {
            x: ShapeVar::T,
            program: wasm_engine::expr::parse("t").expect("valid"),
        }),
        ..Default::default()
    };
    let mut c = valid_text();
    c.labels[0].shape = Some(shape);
    assert_eq!(validate_text(c, 5000.0), Err(TextError::Shape));
}

// ── lib-world-objects Phase 3: the placed-label path ─────────────────────────────────────────────

/// Decision 2 + the conversion twin: a placed label written from the road label's converted record
/// (`x = C(s)+N(s)·lateral`, `y = C(s).y+elev`, `yaw = θ(s)`, `height = heightM`, `alpha = 1`) draws
/// the SAME glyph buffer as the road-frame label — text projects in Rust, so the two buffers compare
/// directly (the ONE `emit_label` tail, the label's own right vector from the record's yaw).
#[test]
fn placed_label_matches_road_label() {
    let font = mock_font();
    let (text, color, height_m) = ("Ag!".to_string(), [0.2, 0.4, 0.6], 2.0_f32);
    let mut road = Engine::demo_with_text(TextConfig {
        font: font.clone(),
        labels: vec![RoadLabel {
            s: 40.0,
            lateral: 2.0,
            elevation_m: 0.5,
            height_m,
            color,
            text: text.clone(),
            animate: None,
            shape: None,
        }],
        placed: vec![],
    })
    .expect("the road text engine builds");
    let lp = road.sample(40.0);
    let record = [
        lp.center.x + lp.right_x() * 2.0,
        lp.center.y + 0.5,
        lp.center.z + lp.right_z() * 2.0,
        lp.heading.to_degrees(),
        height_m,
        1.0,
    ];
    let mut placed = Engine::demo_with_text(TextConfig {
        font,
        labels: vec![],
        placed: vec![PlacedLabel { color, text }],
    })
    .expect("the placed text engine builds");
    placed
        .set_value_block(&[
            0.0, 0.0, record[0], record[1], record[2], record[3], record[4], record[5],
        ])
        .expect("the converted record passes the value check");

    road.seek(20.0);
    placed.seek(20.0);
    let road_quads = road.text_buffer();
    let placed_quads = placed.text_buffer();
    assert!(!road_quads.is_empty(), "the road label draws");
    assert_eq!(
        road_quads.len(),
        placed_quads.len(),
        "the converted label draws the same glyph-quad count"
    );
    for (was, now) in road_quads.iter().zip(&placed_quads) {
        assert!(
            (was - now).abs() < 1e-4,
            "the converted label moved a vertex by {:.3e}",
            (was - now).abs()
        );
    }
    // The ranges carry the label's colour AND alpha = 1 (the 6-tuple, Decision 2). They are the
    // CACHED by-product of a `fill_text_*` — the pure `text_buffer` seam discards them, so read
    // them after the native refill.
    placed.fill_text_buffer();
    let ranges = placed.text_draw_ranges();
    assert_eq!(ranges.len(), 6, "one emitted label ⇒ one 6-tuple range");
    assert_eq!(ranges[5], 1.0);
}

/// Decisions 36 + 60, on the placed-label slice: a NaN `x`, a `height` below 0, and an `alpha`
/// outside 0..=1 each fail loud with their block index — and a rejected block writes nothing; a
/// `height` of 0 is legal and hides the sign.
#[test]
fn a_bad_placed_label_value_fails_loud() {
    let font = mock_font();
    let mut engine = Engine::demo_with_text(TextConfig {
        font,
        labels: vec![],
        placed: vec![PlacedLabel {
            color: [0.2, 0.4, 0.6],
            text: "Ag!".to_string(),
        }],
    })
    .expect("the placed text engine builds");
    let len = engine.value_block_len();
    assert_eq!(len, 2 + 6, "2 camera slots + 1 placed label × 6");
    let good = [0.0, 0.0, 2.0, 0.0, 30.0, 0.0, 2.0, 1.0];
    engine.set_value_block(&good).expect("the good block passes");
    engine.seek(0.0);
    assert_eq!(engine.text_buffer().len(), 12 * T_STRIDE, "\"Ag!\" lays out 3 glyph quads");

    let mut nan_x = good;
    nan_x[2] = f32::NAN;
    assert_eq!(engine.set_value_block(&nan_x), Err(2));
    let mut negative_height = good;
    negative_height[6] = -1.0;
    assert_eq!(engine.set_value_block(&negative_height), Err(6));
    let mut alpha_out = good;
    alpha_out[7] = 2.0;
    assert_eq!(engine.set_value_block(&alpha_out), Err(7));

    // Every rejection above left the good frame untouched.
    let mut fresh = Engine::demo_with_text(TextConfig {
        font: mock_font(),
        labels: vec![],
        placed: vec![PlacedLabel {
            color: [0.2, 0.4, 0.6],
            text: "Ag!".to_string(),
        }],
    })
    .expect("the fresh engine builds");
    fresh.set_value_block(&good).expect("the good block passes");
    fresh.seek(0.0);
    assert_eq!(engine.text_buffer(), fresh.text_buffer());

    // A `height` of 0 is legal and hides the sign (decision 36).
    let mut hidden = good;
    hidden[6] = 0.0;
    engine.set_value_block(&hidden).expect("height 0 is legal");
    assert!(engine.text_buffer().is_empty(), "height 0 hides the sign");
}
