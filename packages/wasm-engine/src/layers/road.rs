//! `struct RoadLayer` and its whole `impl`: the road ribbon — its per-frame emit, the dash anchor and the
//! reused vertex store. Every track has a route, so this layer is always there. It reads the core and no
//! other layer (lib-core-and-layers).

use crate::base::consts::{CULL_MIN_CZ, DASH_FULL_PERIOD, FLOATS_PER_VERTEX, VERTS_PER_QUAD_INDEXED, ViewDistance};
use crate::core::Core;
use crate::route::sample::{cursor_advance, max_window_quads, sample_between};
use crate::macros::push_quad4;
use crate::route::track::TrackPoint;
use crate::base::vec::Vec3;

pub struct RoadLayer {
    /// Reused per-frame vertex scratch for the zero-copy upload (`fill_and_view`): sized once to
    /// `max_floats` (this track's densest-window worst case), only `clear()`ed + refilled, so it never
    /// reallocates ⇒ the `Float32Array::view` handed to JS keeps a stable backing pointer.
    /// `pub`: not a JS type; Rust-public so `tests/` can assert against it.
    pub vbuf: Vec<f32>,
    /// `max_window_floats(samples, view)` — this track's per-frame worst case, computed ONCE at construction
    /// (NOT derived on demand: the per-frame fill bound-assert reads it, and recomputing the O(n·log n)
    /// densest-window sweep every frame tanked dev FPS). Sizes both `vbuf` (above) and the GL store
    /// (`max_draw_bytes`), so neither reallocates nor overflows.
    pub(crate) max_floats: usize,
    /// Did the track declare lane spans? `from_parts` bakes the spans into the samples and drops them, so
    /// this is the one trace of the declaration (`Engine::layers`).
    pub(crate) declares_lanes: bool,
}

impl RoadLayer {
    /// The store, sized for this route's densest window. `vbuf` ↔ `max_floats` is single-sourced here: if
    /// the two ever diverged, `fill_and_view`'s `unsafe` view could outrun the store.
    pub(crate) fn new(core: &Core) -> RoadLayer {
        let max_floats = max_window_floats(&core.samples, core.view_distance);
        RoadLayer {
            vbuf: Vec::with_capacity(max_floats),
            max_floats,
            declares_lanes: false, // set by `from_parts`, which holds the spans
        }
    }

    /// The body of `Engine::dash_anchor`, whose doc states the contract.
    pub(crate) fn dash_anchor(&self, core: &Core) -> f32 {
        dash_anchor(core.sample(core.position).surface_length)
    }

    /// Shared per-frame emit body (DRY, §20) — the single source for both the `vertex_buffer` copy
    /// path and the `fill_and_view` zero-copy path, so the two are byte-identical by construction.
    /// Reads `&self`; `buf` is the lone sink. (`&mut Vec<f32>` is not a JS type ⇒ private, unexported.)
    pub(crate) fn emit(&self, core: &Core, buf: &mut Vec<f32>) {
        // project-in-shader: the FINAL per-vertex projection moved to GLSL (road.vert.glsl's per-vertex
        // branchless step()), and the dash anchor moved to `Engine::dash_anchor()`. But the WHOLE-QUAD
        // near-clip DECISION stays here, same as `SceneryLayer::emit` — a GLSL vertex
        // invocation sees only its own corner, never its quad's siblings, so it structurally cannot express
        // "drop the whole quad if any corner is unsafe": on a sharp bend the per-frame camera `forward` is
        // fixed and does not track the curve, so far down a tight turn one side's `cz = dot(ray, forward)`
        // can swing deeply negative while the other side stays positive at the same `s` — the shader's
        // per-vertex `step(1e-4, cz)` then culls only the bad corner, and the GPU rasterizes a wedge from
        // the surviving corner to the pushed-off-screen point instead of the whole quad vanishing. Verified
        // live: a real sharp S-bend put one edge's `cz` as low as -60 while the other edge stayed ≳0 at the
        // same `s`, producing exactly this wedge (bug report, s≈1048-1055).
        let cam = core.camera_at(&core.sample(core.position));

        // The visible window + strip breakpoints, shared with the field emit (see `visible_window`).
        let Some((w_lo, w_hi, start, end)) = core.visible_window() else {
            return; // player past the track end → nothing visible
        };
        let interior = end - start;

        // Forward sample cursor (emit-hotpath-bounds §①). The breakpoint sweep
        //   w_lo, samples[start].arc_length, …, samples[end-1].arc_length, w_hi
        // is monotone non-decreasing, so a cursor seeded at `start` (the index `visible_window` already
        // binary-searched) and advanced per breakpoint lands on the SAME bracket `sample()` would —
        // `cursor_advance` IS an incremental `partition_point`. So `sample_between` here is byte-identical to
        // the old per-quad `core.sample(s)`, minus the redundant per-quad O(log N) search ⇒ O(W) total.
        let advance = |samples: &[TrackPoint], c: &mut usize, s: f32| -> TrackPoint {
            *c = cursor_advance(samples, *c, s);
            let hi = (*c).min(samples.len() - 1); // clamp s-past-end to the last sample (sample()'s `.min`)
            sample_between(&samples[hi.saturating_sub(1)], &samples[hi], s)
        };
        let mut c = start;
        // Materialize each breakpoint ONCE: quad qi's far edge (`top`) becomes quad qi+1's near edge
        // (`bottom`) — kills the adjacent-quad shared-edge re-sample (‹R2›). The near edge starts at w_lo.
        let mut bottom = advance(&core.samples, &mut c, w_lo);

        // Quad qi (0..=interior) spans breakpoints [bottom, top]. Iterate near→far so quads enter
        // front-to-back (early-Z; the depth buffer, not draw order, resolves occlusion — depth-test.md).
        for qi in 0..=interior {
            // far edge: an interior table arc_length, or w_hi at the far end — `samples[end].arc_length ≥
            // w_hi` ⇒ `.min(w_hi)` clamps it there, exactly as the old per-quad `s_top` did. (The near edge
            // is carried in `bottom`; the old `.max(w_lo)` is subsumed by seeding the sweep at w_lo.)
            let s_top = core.samples[start + qi].arc_length.min(w_hi);
            let top = advance(&core.samples, &mut c, s_top);

            // 4 world-space corners of this strip's road surface — each corner inherits the
            // centreline's elevation via edge() (cross-section stays horizontal: no banking, a Non-goal).
            //   left  = centre − right × half_width
            //   right = centre + right × half_width
            //
            //   top_left ------- top_right     ← far edge (appears at screen top)
            //       |                 |
            //   bottom_left - bottom_right     ← near edge (appears at screen bottom)
            let bottom_left = bottom.edge(-1.0);
            let bottom_right = bottom.edge(1.0);
            let top_right = top.edge(1.0);
            let top_left = top.edge(-1.0);

            // Authoritative per-corner behind-camera cull (the `SceneryLayer::emit` precedent,
            // feedback_near_clip_cull_needs_per_corner.md, adapted per
            // feedback_dont_mirror_fix_across_asymmetric_passes.md): drop the WHOLE quad if ANY of its 4
            // corners has `cz < CULL_MIN_CZ` — deliberately CULL_MIN_CZ (1e-4), NOT NEAR_PLANE (0.25).
            // Road's near edge sits EXACTLY at `w_lo = position + NEAR_PLANE` by construction (unlike a
            // scenery object's arbitrary placement), so its own near corners legitimately compute to
            // `cz ≈ NEAR_PLANE` — a strict `< NEAR_PLANE` threshold flickers on float noise right at that
            // boundary (confirmed: it dropped the merged-straight window wholesale in testing). CULL_MIN_CZ
            // is the SAME threshold the GLSL safety net already uses (`step(1e-4, cz)`, road.vert.glsl) and
            // sits comfortably below every legitimate near-edge corner (cz ≈ 0.25 ≫ 1e-4), so it only fires
            // for the actual hazard: a sharp bend where `cam.forward` (fixed per frame) does not track the
            // curve, so a far corner's cz can swing deeply negative while its quad-mate at the same `s`
            // stays positive — verified live (cz as low as -60 on a real S-bend, bug report s≈1048-1055).
            if [bottom_left, bottom_right, top_right, top_left]
                .iter()
                .any(|c| cam.depth(*c) < CULL_MIN_CZ)
            {
                bottom = top;
                continue;
            }

            // The quad's DIVIDER STYLE (indices 6–11) — taken from the NEAR (bottom) sample and written on
            // ALL 4 corners, so the discrete code is CONSTANT across the quad and never interpolates to a
            // phantom blended style. The split plants a vertex at EVERY span boundary (lane_breakpoints), so a
            // quad never straddles a style change ⇒ its surface lies wholly in the near sample's span, whose
            // style covers it. pattern: 0=Dashed/1=Solid/2=Double (the GLSL `v_pattern` codes).
            let pattern = bottom.divider_pattern as u8 as f32;
            let [col_r, col_g, col_b] = bottom.divider_color;
            let (dash_on, dash_gap) = (bottom.dash_on, bottom.dash_gap);

            // Emit one vertex: [cornerX, cornerY, cornerZ, lateral, half, s, pattern, dashOn, dashGap,
            // r, g, b]. 0–5 PER-CORNER; 6–11 the PER-QUAD style above (same on all 4).
            // ABSOLUTE WORLD-SPACE now (project-in-shader) — no projection, no dash-anchor subtraction:
            // the vertex shader forms sScaled/lateralScaled/scale itself from these raw inputs + its own
            // camera uniforms, the identical math this fn used to do (project-in-shader.md § Decision).
            //   corner = this quad corner's world position (y = the row's elevation; 0 on a flat road).
            //   lateral = sign · half_width (signed metres from the centreline) — RAW, not ·scale: the
            //     shader multiplies by its own computed `scale` (the old lateralScaled = lateral·scale).
            //   half = this corner's road half-width (m), per-vertex — the fragment uses it to skip edges.
            //   s = this corner's SURFACE arc-length (Scope A): near corners use bottom.surface_length,
            //     far corners top.surface_length — RAW, the shader subtracts u_dashAnchor and ·scales it.
            let vert = |corner: Vec3, lateral: f32, half: f32, s: f32| {
                [
                    corner.x, corner.y, corner.z, lateral, half, s, pattern, dash_on, dash_gap,
                    col_r, col_g, col_b,
                ]
            };
            // quad-index-buffer Phase 1: 4 unique corners (BL,BR,TR,TL) via push_quad4! — the JS pass
            // draws them with ELEMENT_ARRAY_BUFFER + the static index pattern [0,1,2,0,2,3], which
            // reproduces push_quad!'s exact BL,BR,TR|BL,TR,TL triangle split without duplicating BL/TR.
            // Each corner's L = sign · its row's half_width (left = −half, right = +half).
            push_quad4!(
                buf,
                &vert(
                    bottom_left,
                    -bottom.half_width,
                    bottom.half_width,
                    bottom.surface_length
                ),
                &vert(
                    bottom_right,
                    bottom.half_width,
                    bottom.half_width,
                    bottom.surface_length
                ),
                &vert(
                    top_right,
                    top.half_width,
                    top.half_width,
                    top.surface_length
                ),
                &vert(
                    top_left,
                    -top.half_width,
                    top.half_width,
                    top.surface_length
                ),
            );

            bottom = top; // slide: this quad's far edge is the next quad's near edge (‹R2› materialize-once)
        }
    }
}

/// Largest whole number of FULL dash periods at or below `pos` (m). The fragment derives the dash phase
/// from `s − dash_anchor`, and subtracting the anchor must NOT change `mod(s, DASH_FULL_PERIOD)` — so the
/// anchor must be an exact multiple of the full period. `floor(pos / P) · P` is that multiple.
pub fn dash_anchor(pos: f32) -> f32 {
    (pos / DASH_FULL_PERIOD).floor() * DASH_FULL_PERIOD
}

/// True worst-case float count for one frame's ROAD vertex stream — `max_window_quads` × the road
/// stride, over the engine's own view distance. Sizing `vbuf` AND the GL store to this keeps the
/// zero-copy view's buffer from ever reallocating and the upload from ever overflowing the store.
/// quad-index-buffer RFC: road emits via `push_quad4!` (4 unique corners/quad), so this sizes off
/// `VERTS_PER_QUAD_INDEXED`.
pub(crate) fn max_window_floats(samples: &[TrackPoint], view: ViewDistance) -> usize {
    max_window_quads(samples, view) * VERTS_PER_QUAD_INDEXED * FLOATS_PER_VERTEX
}

