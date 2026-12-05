//! FIELD mesh — the ground's own geometry helpers: the tile anchor, the worst-case float
//! count, the strip-range lookup, the λ clip and the trapezoid emit (engine-scenery-field.v1).

use crate::base::consts::{
    CULL_MIN_CZ, FIELD_FLOATS_PER_VERTEX, FIELD_TILE_M, NEAR_PLANE, VERTS_PER_QUAD_INDEXED,
    ViewDistance,
};
use crate::base::vec::Vec3;
use crate::camera::Camera;
use crate::macros::push_quad4;
use crate::route::sample::max_window_quads;
use crate::route::track::TrackPoint;

/// Largest whole number of FIELD_TILE_M tiles at or below `pos` (the player's surface_length) — the
/// field's world-anchor, mirroring `dash_anchor`. Subtracting a whole number of tiles shifts the
/// tiling UV by an integer, so REPEAT's wrap phase is unchanged ⇒ the grass stays world-anchored
/// (does not slide as the player drives), while `surface_s − anchor` stays small for mediump.
pub fn field_tile_anchor(pos: f32) -> f32 {
    (pos / FIELD_TILE_M).floor() * FIELD_TILE_M
}
/// Worst-case FIELD float count for one frame on a GIVEN sample table + span count, over the engine's
/// view distance. Per side the emit
/// produces ≤ one trapezoid per visible strip + one per straddled span boundary: E4 forbids same-side
/// overlap (≤ 1 span covers a side at any arc point), and a strip straddling a `[start | end)` boundary is
/// shared by the two abutting spans (≤ 2 per span) — so per side ≤ `max_window_quads + 2·n_spans`, both
/// sides ≤ `2·(…)`. A field trapezoid is VERTS_PER_QUAD_INDEXED (4 unique corners), like a road quad
/// (quad-index-buffer RFC). Sizes the field layer's reused `vbuf` + GL field store so neither reallocates nor
/// overflows (engine-scenery-field.v1 Appendix A).
/// `n_spans = 0` ⇒ 0 (road-only baseline, byte-identical to today, §6.1).
pub(crate) fn max_field_floats(samples: &[TrackPoint], n_spans: usize, view: ViewDistance) -> usize {
    if n_spans == 0 {
        return 0;
    }
    // quad-index-buffer Phase 3: field emits via push_quad4! (4 unique corners/quad), not 6.
    2 * (max_window_quads(samples, view) + 2 * n_spans) * VERTS_PER_QUAD_INDEXED
        * FIELD_FLOATS_PER_VERTEX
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

/// The outward λ (metres) for ONE field corner row, from the row's depth `cz_e` and the forward-dot
/// `dot_f = dot(D̂, f̂cam)` (the rate cz changes per metre of λ; D̂ = sign·track-right, f̂cam.y = 0).
/// `min(λ_near, λ_cap)`, clamped ≥ 0. `λ_near` keeps cz ≥ NEAR_PLANE (binds only when extending
/// REDUCES cz — the inside of a bend, `dot_f < 0`; a result ≤ 0 ⇒ the row drops). `λ_cap` keeps cz
/// inside the depth window — the far bound, `view.cull_max_cz()`, when `dot_f > 0` — and otherwise caps
/// at `view.field_max_lateral()` (over-extend, GPU clips — RFC §3.2). `view` is the engine's own view
/// distance, threaded down from the core through `emit_field_trapezoid`. `pub` for the `cargo test`
/// seam; not a JS export. (RFC §3.)
pub fn clip_lambda(cz_e: f32, dot_f: f32, view: ViewDistance) -> f32 {
    let lambda_near = if dot_f < 0.0 {
        (cz_e - NEAR_PLANE) / (-dot_f) // ≤ 0 when cz_E < NEAR_PLANE ⇒ the .max(0.0) below drops the row
    } else {
        f32::INFINITY // extending λ never reduces cz ⇒ the near plane cannot bind
    };
    let lambda_far = if dot_f > 0.0 {
        (view.cull_max_cz() - cz_e) / dot_f
    } else {
        f32::INFINITY // cz never grows with λ ⇒ the far plane cannot bind; field_max_lateral caps it
    };
    let lambda_cap = lambda_far.min(view.field_max_lateral());
    lambda_near.min(lambda_cap).max(0.0)
}

/// Emit one field trapezoid (2 triangles, 4 unique corners) for the strip `[bottom, top]` on side `sign`. The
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
    view: ViewDistance,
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
    let lambda_b = clip_lambda(cam.depth(inner_b), dot_f_b, view);
    let lambda_t = clip_lambda(cam.depth(inner_t), dot_f_t, view);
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

