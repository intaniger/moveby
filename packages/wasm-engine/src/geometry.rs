//! Pure geometry free fns — the per-frame emit helpers (`dash_anchor`, `field_tile_anchor`,
//! `clip_lambda`, `emit_field_trapezoid`, `grid_cell_uv`), the worst-case sizing fns
//! (`max_window_floats`, `max_field_floats`), and `lerp` (the lone domain-agnostic generic, folded in
//! when the single-fn `utils.rs` was eliminated). No `Engine` methods live here; the whole inherent
//! `impl Engine` is in engine.rs.

use crate::camera::Camera;
use crate::base::consts::{
    CULL_MAX_CZ, CULL_MIN_CZ, DASH_FULL_PERIOD, FIELD_FLOATS_PER_VERTEX, FIELD_MAX_LATERAL,
    FIELD_TILE_M, FLOATS_PER_VERTEX, NEAR_PLANE, VERTS_PER_QUAD_INDEXED, VIEW_DISTANCE,
};
use crate::base::atlas::AtlasGrid;
use crate::layers::text::schema::GlyphRecord;
use crate::macros::push_quad4;
use crate::route::track::TrackPoint;
use crate::base::vec::Vec3;

/// Largest whole number of FULL dash periods at or below `pos` (m). The fragment derives the dash phase
/// from `s − dash_anchor`, and subtracting the anchor must NOT change `mod(s, DASH_FULL_PERIOD)` — so the
/// anchor must be an exact multiple of the full period. `floor(pos / P) · P` is that multiple.
pub fn dash_anchor(pos: f32) -> f32 {
    (pos / DASH_FULL_PERIOD).floor() * DASH_FULL_PERIOD
}

/// Largest whole number of FIELD_TILE_M tiles at or below `pos` (the player's surface_length) — the
/// field's world-anchor, mirroring `dash_anchor`. Subtracting a whole number of tiles shifts the
/// tiling UV by an integer, so REPEAT's wrap phase is unchanged ⇒ the grass stays world-anchored
/// (does not slide as the player drives), while `surface_s − anchor` stays small for mediump.
pub fn field_tile_anchor(pos: f32) -> f32 {
    (pos / FIELD_TILE_M).floor() * FIELD_TILE_M
}
/// The densest VIEW_DISTANCE-wide window's quad count (+ 2 margin) — the per-frame worst-case quad budget
/// for THIS sample table. `RoadLayer::emit` emits (interior + 1) quads (interior = samples strictly inside the
/// open window); the two-pointer sweep finds the max. A uniform ⌈VIEW_DISTANCE/SEGMENT_LENGTH⌉ estimate is
/// WRONG for `from_polyline` (one segment per GPS edge packs a dense window tighter than SEGMENT_LENGTH —
/// the deployed route peaks at 327 quads vs the uniform 321). `+ 2` covers the near/far boundary slivers
/// and off-by-one. Shared sizing base for the road (`max_window_floats`) and field (`max_field_floats`),
/// each scaling it by their stride.
fn max_window_quads(samples: &[TrackPoint]) -> usize {
    let mut max_count = 0usize;
    let mut j = 0usize;
    for (i, p) in samples.iter().enumerate() {
        if j < i {
            j = i;
        }
        while j < samples.len() && samples[j].arc_length < p.arc_length + VIEW_DISTANCE {
            j += 1;
        }
        max_count = max_count.max(j - i);
    }
    max_count + 2
}

/// True worst-case float count for one frame's ROAD vertex stream — `max_window_quads` × the road
/// stride. Sizing `vbuf` AND the GL store to this keeps the zero-copy view's buffer from ever
/// reallocating and the upload from ever overflowing the store. quad-index-buffer RFC: road emits via
/// `push_quad4!` (4 unique corners/quad), so this sizes off `VERTS_PER_QUAD_INDEXED`.
pub(crate) fn max_window_floats(samples: &[TrackPoint]) -> usize {
    max_window_quads(samples) * VERTS_PER_QUAD_INDEXED * FLOATS_PER_VERTEX
}

/// Worst-case FIELD float count for one frame on a GIVEN sample table + span count. Per side the emit
/// produces ≤ one trapezoid per visible strip + one per straddled span boundary: E4 forbids same-side
/// overlap (≤ 1 span covers a side at any arc point), and a strip straddling a `[start | end)` boundary is
/// shared by the two abutting spans (≤ 2 per span) — so per side ≤ `max_window_quads + 2·n_spans`, both
/// sides ≤ `2·(…)`. A field trapezoid is VERTS_PER_QUAD_INDEXED (4 unique corners), like a road quad
/// (quad-index-buffer RFC). Sizes the field layer's reused `vbuf` + GL field store so neither reallocates nor
/// overflows (engine-scenery-field.v1 Appendix A).
/// `n_spans = 0` ⇒ 0 (road-only baseline, byte-identical to today, §6.1).
pub(crate) fn max_field_floats(samples: &[TrackPoint], n_spans: usize) -> usize {
    if n_spans == 0 {
        return 0;
    }
    // quad-index-buffer Phase 3: field emits via push_quad4! (4 unique corners/quad), not 6.
    2 * (max_window_quads(samples) + 2 * n_spans) * VERTS_PER_QUAD_INDEXED * FIELD_FLOATS_PER_VERTEX
}

/// The contiguous strip-index range `[qi_lo, qi_hi]` (within `0..=win.len()`) that a span `[a, b)` overlaps,
/// given the window's interior breakpoints `win = samples[start..end]`. Strip `qi` spans `[B[qi], B[qi+1])`
/// with `B = [w_lo, win[0].arc, …, win[len-1].arc, w_hi]`, so:
///   qi_lo = first strip whose TOP `B[qi+1]` is past `a`    = count of `win` with arc ≤ a
///   qi_hi = last  strip whose BOTTOM `B[qi]` is before `b` = min(count of `win` with arc < b, len)
/// The window's outer edges (w_lo / w_hi) clamp the boundary strips, so a span reaching past the window
/// still lands on strip 0 / `len`. `qi_lo > qi_hi` ⇒ the span misses the window (the caller's `..=` is empty).
/// `pub` for the `cargo test` seam (the brute-force pin); not a JS export.
pub fn span_strip_range(win: &[TrackPoint], a: f32, b: f32) -> (usize, usize) {
    let qi_lo = win.partition_point(|p| p.arc_length <= a);
    let qi_hi = win.partition_point(|p| p.arc_length < b).min(win.len());
    (qi_lo, qi_hi)
}

/// Interpolate a `TrackPoint` at arc-length `s` between bracket samples `a` (lower) and `b` (upper) — the
/// lerp core extracted from `Engine::sample` so the per-frame emit forward cursor reaches the SAME
/// interpolation without re-binary-searching (emit-hotpath-bounds §①). `t` is clamped to [0,1] so an `s`
/// past a bracket returns that endpoint (no extrapolation); a zero-span bracket (`span ≤ 1e-6` — a
/// duplicate / clamped end) gives `t = 0` ⇒ the LOWER sample. DISCRETE fields (`curvature`, divider style)
/// take `a` UN-lerped — per-segment / per-span, never blended (lane-divider-type.md §A); the rest lerp.
pub fn sample_between(a: &TrackPoint, b: &TrackPoint, s: f32) -> TrackPoint {
    let span = b.arc_length - a.arc_length;
    let t = if span > 1e-6 {
        ((s - a.arc_length) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    TrackPoint {
        arc_length: lerp(a.arc_length, b.arc_length, t),
        center: Vec3 {
            x: lerp(a.center.x, b.center.x, t),
            y: lerp(a.center.y, b.center.y, t),
            z: lerp(a.center.z, b.center.z, t),
        },
        heading: lerp(a.heading, b.heading, t),
        // Curvature is piecewise-constant per segment, not linear — lower bracket (correct across a sparse
        // straight pair, identical within an arc). Matches `sample()`.
        curvature: a.curvature,
        surface_length: lerp(a.surface_length, b.surface_length, t),
        half_width: lerp(a.half_width, b.half_width, t),
        // Divider style is DISCRETE / per-span — lower bracket, never lerped (a vertex is planted at every
        // span boundary, so no boundary lies strictly between a and b).
        divider_pattern: a.divider_pattern,
        divider_color: a.divider_color,
        dash_on: a.dash_on,
        dash_gap: a.dash_gap,
    }
}

/// Advance a monotone forward cursor to `partition_point(arc_length ≤ s)` — the first index whose
/// arc_length is STRICTLY greater than `s` — from a start `c` that is ≤ that index (the caller's `s` is
/// non-decreasing across calls). Returns exactly what `samples.partition_point(|p| p.arc_length <= s)`
/// returns (may be `samples.len()`), so a per-frame emit walking a sorted breakpoint sweep gets the bracket
/// WITHOUT a per-quad binary search (emit-hotpath-bounds §①): seed `c` at the window's first index, carry
/// the return forward ⇒ amortized O(1)/call. The `while` skips an ENTIRE run of equal arc_lengths (a
/// duplicate / zero-span), landing on the first strictly-greater index just as `partition_point` does.
pub fn cursor_advance(samples: &[TrackPoint], mut c: usize, s: f32) -> usize {
    while c < samples.len() && samples[c].arc_length <= s {
        c += 1;
    }
    c
}

/// The ½-texel-inset UV rect of a sprite's cell — or of its `cell_span` BLOCK of cells (v1.2,
/// scenery-atlas-cells) — as `[u0, v0, u1, v1]` (top-left, bottom-right; `v = 0` is the atlas TOP row,
/// unflipped upload — engine-scenery-objects.v1 §4). The rect is the block's OUTER rectangle; each of the
/// four OUTER edges insets HALF a texel so `NEAREST` never samples a neighbour block's edge texel (the
/// grid-atlas bleed `NEAREST` does NOT dodge on its own). The INTERIOR cell joins a multi-cell block spans
/// are NOT inset — the formula computes only the outer `[u0, u1] × [v0, v1]`, so interior boundaries never
/// appear and the block reads as one continuous image (insetting each join would seam-stripe it). With
/// `cell_span = [1, 1]` the `(col + span)` collapses to `(col + 1)` — the single-cell rect BYTE-for-byte
/// (guarantee 11). A PURE fn of `(sprite, cell_span, atlas)`. Preconditions (all from `validate_scenery`):
/// O1 ⇒ `px % count == 0` (cell a whole number of texels), O2 ⇒ `sprite < cols*rows`, O7 ⇒ the block fits
/// the grid (`col0 + span_cols ≤ cols`, `row0 + span_rows ≤ rows`, each span ≥ 1) — so `(col + span)·cellPx
/// ≤ cols·cellPx = px_width`, no `u32` overflow.
pub fn grid_cell_uv(sprite: u16, cell_span: [u32; 2], atlas: &AtlasGrid) -> [f32; 4] {
    let col = u32::from(sprite) % atlas.cols;
    let row = u32::from(sprite) / atlas.cols;
    let cell_px_x = atlas.px_width / atlas.cols; // whole texels per cell (O1 ⇒ integral)
    let cell_px_y = atlas.px_height / atlas.rows;
    let pw = atlas.px_width as f32;
    let ph = atlas.px_height as f32;
    let [span_cols, span_rows] = cell_span; // v1.2 — the block extent; [1, 1] ⇒ a single cell
    [
        ((col * cell_px_x) as f32 + 0.5) / pw, // u0 — block LEFT edge, inset right ½ texel
        ((row * cell_px_y) as f32 + 0.5) / ph, // v0 — block TOP edge, inset down ½ texel
        (((col + span_cols) * cell_px_x) as f32 - 0.5) / pw, // u1 — block RIGHT edge, inset left ½ texel
        (((row + span_rows) * cell_px_y) as f32 - 0.5) / ph, // v1 — block BOTTOM edge, inset up ½ texel
    ]
}
/// The outward λ (metres) for ONE field corner row, from the row's depth `cz_e` and the forward-dot
/// `dot_f = dot(D̂, f̂cam)` (the rate cz changes per metre of λ; D̂ = sign·track-right, f̂cam.y = 0).
/// `min(λ_near, λ_cap)`, clamped ≥ 0. `λ_near` keeps cz ≥ NEAR_PLANE (binds only when extending
/// REDUCES cz — the inside of a bend, `dot_f < 0`; a result ≤ 0 ⇒ the row drops). `λ_cap` keeps cz
/// inside the depth window (the far bound when `dot_f > 0`) and otherwise caps at FIELD_MAX_LATERAL
/// (over-extend, GPU clips — RFC §3.2). `pub` for the `cargo test` seam; not a JS export. (RFC §3.)
pub fn clip_lambda(cz_e: f32, dot_f: f32) -> f32 {
    let lambda_near = if dot_f < 0.0 {
        (cz_e - NEAR_PLANE) / (-dot_f) // ≤ 0 when cz_E < NEAR_PLANE ⇒ the .max(0.0) below drops the row
    } else {
        f32::INFINITY // extending λ never reduces cz ⇒ the near plane cannot bind
    };
    let lambda_far = if dot_f > 0.0 {
        (CULL_MAX_CZ - cz_e) / dot_f
    } else {
        f32::INFINITY // cz never grows with λ ⇒ the far plane cannot bind; FIELD_MAX_LATERAL caps it
    };
    let lambda_cap = lambda_far.min(FIELD_MAX_LATERAL);
    lambda_near.min(lambda_cap).max(0.0)
}

/// Emit one field trapezoid (2 triangles, 6 verts) for the strip `[bottom, top]` on side `sign`. The
/// inner edge re-emits `TrackPoint::edge(sign)` (the road's OWN corner ⇒ watertight); each outer
/// corner extends outward by its row's λ-clipped width (`clip_lambda`: near-clip + depth-window cap +
/// ∞ auto-width, per row). The whole trapezoid is skipped if a road edge is behind the camera (the
/// road dropped this strip too) or if both rows drop to λ = 0 (the inside-bend wrap). UV = the dash
/// `÷ scale` recovery on (signed lateral, surface_length).
pub(crate) fn emit_field_trapezoid(
    buf: &mut Vec<f32>,
    cam: &Camera,
    bottom: &TrackPoint,
    top: &TrackPoint,
    sign: f32,
    tile_anchor: f32,
) {
    // project-in-shader: the FINAL per-vertex projection moved to GLSL, but the λ outward-extension is a
    // cz-DEPENDENT DECISION (how far in WORLD METRES the ground extends) that still has to run here — the
    // extended corner's own world POSITION depends on it, so it can't be deferred to the shader the way a
    // pure re-projection can. `Camera::depth` (camera.rs) gives just `cz`, not a full projection, for it.
    let inner_b = bottom.edge(sign);
    let inner_t = top.edge(sign);

    // Per-row outward extension. dot(D̂, f̂cam) = sign·(R̂·f̂cam); R̂ = track-right, f̂cam.y = 0 (cz⊥y).
    let dot_f_b = sign * (bottom.right_x() * cam.forward.x + bottom.right_z() * cam.forward.z);
    let dot_f_t = sign * (top.right_x() * cam.forward.x + top.right_z() * cam.forward.z);
    let lambda_b = clip_lambda(cam.depth(inner_b), dot_f_b);
    let lambda_t = clip_lambda(cam.depth(inner_t), dot_f_t);
    if lambda_b <= 0.0 && lambda_t <= 0.0 {
        return; // both rows wrap behind the camera (inside a sharp bend) ⇒ no field on this strip
    }

    // The extended corners — still pure world-space geometry (λ is a resolved metres distance now).
    let outer_b = bottom.lateral_point(sign, bottom.half_width + lambda_b);
    let outer_t = top.lateral_point(sign, top.half_width + lambda_t);

    // Authoritative per-corner behind-camera cull — the road/scenery precedent
    // (feedback_near_clip_cull_needs_per_corner.md), applied here because `clip_lambda` only guarantees
    // the OUTER corner's own cz stays ≥ NEAR_PLANE; the INNER corner (the shared road edge) carries no
    // such guarantee and is exactly as exposed to the sharp-curve "forward is fixed, cz swings negative
    // on one side" hazard as road's own edge (this fn's `inner_b`/`inner_t` ARE road's edge corners).
    // Deliberately CULL_MIN_CZ (1e-4), NOT NEAR_PLANE (0.25) — the inner edge sits at the SAME
    // by-construction near boundary as road's own edge (feedback_dont_mirror_fix_across_asymmetric_passes.md),
    // so a strict NEAR_PLANE threshold flickers on float noise there; CULL_MIN_CZ matches the GLSL
    // safety net's own threshold and only fires for the genuine sharp-curve hazard. Drop the whole quad
    // if any of the 4 final corners is unsafe; the GLSL per-vertex step() stays defense-in-depth only,
    // same division of labour as road/scenery.
    if [inner_b, outer_b, outer_t, inner_t]
        .iter()
        .any(|c| cam.depth(*c) < CULL_MIN_CZ)
    {
        return;
    }

    // Signed lateral from the centreline (left < 0, right > 0) ⇒ the two sides tile continuously. The
    // inner edge is THIS row's road half-width (per-sample — follows a lane taper), so the grass butts the
    // real road edge with no gap; bottom and top may differ across a taper.
    let inner_lat_b = sign * bottom.half_width;
    let inner_lat_t = sign * top.half_width;
    let outer_lat_b = sign * (bottom.half_width + lambda_b);
    let outer_lat_t = sign * (top.half_width + lambda_t);

    // record = [cornerX, cornerY, cornerZ, u, v] — WORLD-SPACE + RAW (unscaled) u/v; the vertex shader
    // now projects the corner AND multiplies u/v by its own computed `scale` (the dash ÷scale idiom, same
    // math, only relocated CPU → GPU). quad-index-buffer Phase 3: 4 unique corners (inner_b, outer_b,
    // outer_t, inner_t) via push_quad4! — the JS pass draws them indexed, reproducing the triangle split.
    let vert = |corner: Vec3, lateral: f32, surface_s: f32| {
        [
            corner.x,
            corner.y,
            corner.z,
            lateral / FIELD_TILE_M,
            (surface_s - tile_anchor) / FIELD_TILE_M,
        ]
    };
    push_quad4!(
        buf,
        &vert(inner_b, inner_lat_b, bottom.surface_length),
        &vert(outer_b, outer_lat_b, bottom.surface_length),
        &vert(outer_t, outer_lat_t, top.surface_length),
        &vert(inner_t, inner_lat_t, top.surface_length),
    );
}

/// Linear interpolation `a + (b−a)·t`. The lone domain-agnostic generic, folded in when the single-fn
/// `utils.rs` was eliminated (T-8 reversed at settle). Plain Rust — its `#[wasm_bindgen]` export was
/// dropped (engine-build-flavors RFC: zero JS consumers ever, verified); `track`/`contract`/`engine` call
/// it internally, so the fn stays.
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// One laid-out glyph quad (engine-text.v1 §1), in the label's LOCAL billboard frame: `dx_*` are offsets
/// along the horizontal axis `R`, `dy_*` along the vertical axis `U` (world-up) — both METRES, already
/// scaled by `mpp`. The emit places a corner at `base + R·dx + U·dy` and projects it. `dy_t > dy_b`
/// (the top edge sits higher above the baseline). UV is the glyph's atlas rect (v0 = atlas top, unflipped).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphQuad {
    pub dx_l: f32,
    pub dx_r: f32,
    pub dy_b: f32,
    pub dy_t: f32,
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

/// Lay out one label's string into local glyph quads (engine-text.v1 §1) — run ONCE at construction
/// (`TextLayer::new`), deterministically (§13). Walk the string with a pen cursor in atlas px (pure `xadvance`
/// accumulation — no kerning table in this face), place each glyph's quad from its `GlyphRecord`, scale
/// px → metre by `mpp` (the caller's per-label `height_m/lineHeight`, or `1/lineHeight` for a camera label).
///
/// Vertical: a glyph spans `[yoffset, yoffset+height]` px measured DOWN from the line top; `(base − y_px)`
/// is px ABOVE the baseline, so `(base − y_px)·mpp` is the up-axis metre offset (top edge higher).
/// `xoffset`/`yoffset` are placement deltas (may be negative). A blank glyph advances the pen but emits NO
/// quad (engine-text.v1 §1) — skipped when it is **whitespace** (`char::is_whitespace`; e.g. space — a
/// principled rule, no hardcoded codepoint) OR has a degenerate cell (`width`/`height` 0). Skipping
/// whitespace matters under mipmapping: a space's tiny packed atlas cell would otherwise bleed neighbour
/// glyph coverage at coarse mip levels — a faint `u_color` smudge at mid distance (RTR §6.2.5). `glyphs`
/// MUST be id-sorted (validate_text sorts); a codepoint with no glyph is unreachable post-T6 — defensively
/// skipped (no quad, no advance). `pub`: the `tests/` seam.
pub fn layout(text: &str, glyphs: &[GlyphRecord], base: f32, mpp: f32) -> Vec<GlyphQuad> {
    let mut quads = Vec::new();
    let mut pen = 0.0_f32; // pen.x in atlas px, accumulated by xadvance
    for ch in text.chars() {
        let Ok(idx) = glyphs.binary_search_by(|g| g.id.cmp(&(ch as u32))) else {
            continue; // post-T6 unreachable; defensive — no quad, no advance
        };
        let g = &glyphs[idx];
        if g.width > 0.0 && g.height > 0.0 && !ch.is_whitespace() {
            let dx_l = (pen + g.xoffset) * mpp;
            let dx_r = (pen + g.xoffset + g.width) * mpp;
            let dy_t = (base - g.yoffset) * mpp; // fewer px down ⇒ higher above the baseline
            let dy_b = (base - (g.yoffset + g.height)) * mpp;
            quads.push(GlyphQuad {
                dx_l,
                dx_r,
                dy_b,
                dy_t,
                u0: g.u0,
                v0: g.v0,
                u1: g.u1,
                v1: g.v1,
            });
        }
        pen += g.xadvance;
    }
    quads
}
