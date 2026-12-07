//! Cargo-tests the text font/layout seams behind the pure `validate_text` / `layout` fns (engine-text.v1,
//! 1.1.0 road-only), so the riskiest decode/placement math is verified here, not in GL (Core Principle 1).
//! The road-anchored emit + the cz-sort back-to-front order ride on these and are pinned below.

use wasm_engine::camera::Camera;
use wasm_engine::consts::{CAMERA_HEIGHT, NEAR_PLANE, ViewDistance};
use wasm_engine::vec::Vec3;
use wasm_engine::{
    Engine, EngineTestExt, FontConfig, GlyphRecord, PlacedLabel, RoadLabel, TEXT_FLOATS_PER_VERTEX,
    TextConfig, TextError, layout, validate_text,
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

// ── ST1: validate_text (T1–T6) ───────────────────────────────────────────────────────────────────

fn road(text: &str, s: f32) -> RoadLabel {
    RoadLabel {
        s,
        lateral: 4.0,
        elevation_m: 0.0,
        height_m: 2.0,
        color: [1.0, 1.0, 1.0],
        text: text.to_string(),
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
    // label — validation must accept it. `TextLayer::new` bakes glyph quads at a fixed canonical
    // unit, not at `label.height_m`, so the height is a plain multiply, same as O5's scale — no
    // division, no NaN trap.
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
    // count is exactly what Phase 8's JS `drawQuadRange` divides by VERTS_PER_QUAD_INDEXED.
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
            },
            RoadLabel {
                s: 40.0,
                lateral: 0.0,
                elevation_m: 0.0,
                height_m: 2.0,
                color: [1.0, 1.0, 1.0],
                text: "A".to_string(),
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
    // window while a large lateral offset on the bend pushes its true cz past the far bound.
    let far_bound = ViewDistance::DEFAULT.cull_max_cz();
    let (label_s, lateral, position) = (100.0, -170.0, 20.0);
    let cz = static_label_cz(label_s, lateral, position);
    assert!(
        cz > far_bound,
        "test setup must actually push the label past the far bound (cz={cz}, bound={far_bound})"
    );

    let mut config = one_road_label(label_s, "A", 17.0);
    set_road_lateral(&mut config.labels[0], lateral);
    let mut engine = Engine::demo_with_text(config).expect("valid text builds");
    engine.core.position = position;
    assert!(
        engine.text_buffer().is_empty(),
        "a label whose camera-relative depth ({cz}) exceeds the far bound ({far_bound}) must be culled, \
         even with its s-anchor inside the window"
    );
}

#[test]
fn road_label_within_the_far_bound_still_renders() {
    // Control for the test above: a smaller lateral (-100) keeps cz < the far bound — must still emit.
    let far_bound = ViewDistance::DEFAULT.cull_max_cz();
    let (label_s, lateral, position) = (100.0, -100.0, 20.0);
    let cz = static_label_cz(label_s, lateral, position);
    assert!(
        cz < far_bound,
        "test setup must stay within the far bound (cz={cz}, bound={far_bound})"
    );

    let mut config = one_road_label(label_s, "A", 17.0);
    set_road_lateral(&mut config.labels[0], lateral);
    let mut engine = Engine::demo_with_text(config).expect("valid text builds");
    engine.core.position = position;
    assert!(
        !engine.text_buffer().is_empty(),
        "a label within the far bound must still render"
    );
}

// ── near-CLIP cull (cz < NEAR_PLANE) ───────────────────────────────────────────────────────────────

#[test]
fn a_height_zero_label_draws_nothing() {
    // T4: heightM 0 is legal and means "hidden". The emit skips the label, so no zero-size quad reaches
    // the buffer. The same label at heightM 17 draws one quad (the control).
    let draw = |height_m: f32| {
        let mut engine = Engine::demo_with_text(one_road_label(90.0, "A", height_m))
            .expect("heightM 0 and 17 both validate");
        engine.core.position = 80.0;
        engine.text_buffer().len()
    };
    assert_eq!(draw(17.0), 4 * T_STRIDE, "control: a visible label is one quad");
    assert_eq!(draw(0.0), 0, "a hidden label draws nothing");
}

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
fn a_label_drops_the_glyph_inside_the_near_plane_and_keeps_the_others() {
    // The per-glyph granularity (`emit_label`, layers/text.rs): the label-level `cz` check reads only the
    // BASE; a glyph whose own corner dips inside NEAR_PLANE drops ALONE, and the row's other glyphs keep
    // drawing. Geometry (probed on the MOCK demo track — the one-glyph cull test above is its twin):
    // label at s=60 viewed from position 52 — on the κ=−0.05 arc the label's right vector points back
    // toward the camera, so cz FALLS along the row at ≈0.389 m of depth per metre of dx. At mpp = 1.5
    // (height 25.5 = 1.5 × lineHeight 17): base cz 7.79; "A" spans dx −1.5..15 ⇒ cz 8.37..1.96 (every
    // corner clear); "g" spans dx 13.5..28.5 ⇒ cz 2.54..−3.29 — its far corner dips inside NEAR_PLANE
    // (0.25), so g drops and A stays.
    let (label_s, height_m, position) = (60.0, 25.5, 52.0);
    let probe = Engine::demo();
    let cam = Camera::at(&probe.sample(position), 0.0, CAMERA_HEIGHT);
    let lp = probe.sample(label_s);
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
    let cz_at = |dx: f32| {
        let corner = Vec3 {
            x: base.x + dx * right.x,
            y: base.y,
            z: base.z + dx * right.z,
        };
        corner.sub(cam.pos).dot(cam.forward)
    };
    // The REAL dx values off layout() — no hand guess at the mock font's metrics.
    let mpp = height_m / mock_font().line_height;
    let quads = layout("Ag", &sorted_glyphs(), mock_font().base, mpp);
    assert_eq!(quads.len(), 2, "the setup places exactly the two glyphs A and g");
    let base_cz = cz_at(0.0);
    let a_min = cz_at(quads[0].dx_l).min(cz_at(quads[0].dx_r));
    let g_min = cz_at(quads[1].dx_l).min(cz_at(quads[1].dx_r));
    assert!(
        base_cz >= NEAR_PLANE,
        "the setup keeps the BASE past NEAR_PLANE (base_cz={base_cz}) — else the label-level cull drops everything"
    );
    assert!(
        a_min >= NEAR_PLANE,
        "the setup keeps every corner of A clear (a_min={a_min}) — A is the glyph that must stay"
    );
    assert!(
        g_min < NEAR_PLANE,
        "the setup lands a corner of g inside NEAR_PLANE (g_min={g_min}) — g is the glyph that must drop"
    );

    let mut engine =
        Engine::demo_with_text(one_road_label(label_s, "Ag", height_m)).expect("valid text builds");
    engine.core.position = position;
    let row = engine.text_buffer();
    assert_eq!(
        row.len(),
        4 * T_STRIDE,
        "exactly one glyph quad survives: g dropped alone, A kept"
    );

    // And the survivor IS A: the same spot with the label "A" alone emits the identical vertices.
    let mut alone =
        Engine::demo_with_text(one_road_label(label_s, "A", height_m)).expect("valid text builds");
    alone.core.position = position;
    assert_eq!(
        row,
        alone.text_buffer(),
        "the surviving quad is A's, drawn as if g were not there"
    );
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

// ── lib-world-objects Phase 3: the placed-label path ─────────────────────────────────────────────

/// Decision 2 + the conversion twin: a placed label written from the road label's converted record
/// (`x = C(s)+N(s)·lateral`, `y = C(s).y+elev`, `yaw = θ(s)`, `height = heightM`, `alpha = 1`, and
/// the label's colour) draws the SAME glyph buffer as the road-frame label — text projects in Rust,
/// so the two buffers compare directly (the ONE `emit_label` tail, the label's own right vector from
/// the record's yaw). The record is 9 values: the colour rides it (scene-wasm-handoff, decision 75).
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
        }],
        placed: vec![],
    })
    .expect("the road text engine builds");
    let lp = road.sample(40.0);
    // `x, y, z, yaw, height, alpha, color_r, color_g, color_b`.
    let record = [
        lp.center.x + lp.right_x() * 2.0,
        lp.center.y + 0.5,
        lp.center.z + lp.right_z() * 2.0,
        lp.heading,
        height_m,
        1.0,
        color[0],
        color[1],
        color[2],
    ];
    let mut placed = Engine::demo_with_text(TextConfig {
        font,
        labels: vec![],
        placed: vec![PlacedLabel { text }],
    })
    .expect("the placed text engine builds");
    placed
        .set_value_block(&[
            0.0, CAMERA_HEIGHT, record[0], record[1], record[2], record[3], record[4], record[5],
            record[6], record[7], record[8],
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
            text: "Ag!".to_string(),
        }],
    })
    .expect("the placed text engine builds");
    let len = engine.value_block_len();
    assert_eq!(len, 2 + 9, "2 camera slots + 1 placed label × 9");
    // The camera slots carry the default seat: the block seats the camera from them (decision 62).
    // Then the record: `x, y, z, yaw, height, alpha, color_r, color_g, color_b`.
    let good = [0.0, CAMERA_HEIGHT, 2.0, 0.0, 30.0, 0.0, 2.0, 1.0, 0.2, 0.4, 0.6];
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

/// Decision 75: the colour's bound moved from construction to the frame. A colour part outside
/// 0..=1 is `SCENE_VALUE` at its own slot — never clamped — and the rejected block writes nothing.
#[test]
fn a_colour_part_out_of_range_fails_loud_at_its_slot() {
    let mut engine = Engine::demo_with_text(TextConfig {
        font: mock_font(),
        labels: vec![],
        placed: vec![PlacedLabel {
            text: "Ag!".to_string(),
        }],
    })
    .expect("the placed text engine builds");
    let good = [0.0, CAMERA_HEIGHT, 2.0, 0.0, 30.0, 0.0, 2.0, 1.0, 0.2, 0.4, 0.6];
    engine.set_value_block(&good).expect("the good block passes");
    engine.seek(0.0);
    let frame = engine.text_buffer();

    // The block index of `color_r`, `color_g` and `color_b`: 2 camera + the record's 7th, 8th, 9th.
    for (k, value) in [(8, -0.5), (9, 1.5), (10, f32::NAN)] {
        let mut bad = good;
        bad[k] = value;
        assert_eq!(engine.set_value_block(&bad), Err(k), "slot {k} holds {value}");
    }
    // The edges 0 and 1 are legal colour parts.
    let black = [0.0, CAMERA_HEIGHT, 2.0, 0.0, 30.0, 0.0, 2.0, 1.0, 0.0, 0.0, 0.0];
    let white = [0.0, CAMERA_HEIGHT, 2.0, 0.0, 30.0, 0.0, 2.0, 1.0, 1.0, 1.0, 1.0];
    assert_eq!(engine.set_value_block(&black), Ok(()));
    assert_eq!(engine.set_value_block(&white), Ok(()));
    assert_eq!(engine.set_value_block(&good), Ok(()));
    engine.seek(0.0);
    assert_eq!(engine.text_buffer(), frame, "no bad block reached the draw");
}

/// Decision 75: the colour is a value of EACH FRAME, and it reaches the label's ranges tuple. A
/// colour of `1, 0, 0` puts `1, 0, 0` in the `r, g, b` of that tuple (the `u_color` the pass sets).
#[test]
fn a_colour_in_the_block_reaches_the_ranges_tuple() {
    let mut engine = Engine::demo_with_text(TextConfig {
        font: mock_font(),
        labels: vec![],
        placed: vec![PlacedLabel {
            text: "Ag!".to_string(),
        }],
    })
    .expect("the placed text engine builds");
    for (color, expected) in [
        ([1.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        ([0.0, 1.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.2, 0.4, 0.6], [0.2, 0.4, 0.6]),
    ] {
        engine
            .set_value_block(&[
                0.0, CAMERA_HEIGHT, 2.0, 0.0, 30.0, 0.0, 2.0, 1.0, color[0], color[1], color[2],
            ])
            .expect("the block passes the value check");
        engine.seek(0.0);
        // The ranges are the CACHED by-product of a `fill_text_*` — the pure `text_buffer` seam
        // discards them, so read them after the native refill.
        engine.fill_text_buffer();
        let ranges = engine.text_draw_ranges();
        assert_eq!(ranges.len(), 6, "one emitted label ⇒ one 6-tuple range");
        assert_eq!(
            &ranges[2..5],
            &expected,
            "the tuple's r, g, b are this frame's color_r, color_g, color_b"
        );
        assert_eq!(ranges[5], 1.0, "the tuple's alpha is the record's");
    }
}
