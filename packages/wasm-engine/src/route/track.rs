use crate::base::consts::{
    DASH_GAP_LENGTH, DASH_ON_LENGTH, LANE_TAPER_M, LANE_WIDTH, RAMP_EPSILON, SEGMENT_LENGTH,
    STRAIGHT_CURVATURE_EPSILON,
};
use crate::route::schema::{DividerPattern, LaneError, LaneSpan};
use crate::base::color::color_bad;
use crate::base::vec::Vec3;

// ── Track data model ──────────────────────────────────────────────────────────
//
// A track is an ordered list of TrackSegments — each an "instruction" (length + curvature shape:
// straight or constant-κ arc). Positions are NOT stored; they emerge from `integrate_track`.
//
// Coordinate convention:
//   θ = heading, measured from +Z toward +X (clockwise from above).
//   T(θ) = (sin θ, cos θ)   — tangent (forward direction)
//   N(θ) = (cos θ, −sin θ)  — right normal
//   κ > 0 = right turn,  κ < 0 = left turn,  κ = 0 = straight

#[derive(Clone, Copy)]
pub enum SegmentKind {
    Straight,
    Arc { curvature: f32 }, // κ = 1/R; positive = right turn
}

impl SegmentKind {
    /// Curvature κ (dθ/ds) of this segment: 0 for a straight, the stored κ for an arc.
    pub fn curvature(&self) -> f32 {
        match self {
            SegmentKind::Straight => 0.0,
            SegmentKind::Arc { curvature } => *curvature,
        }
    }
}

pub struct TrackSegment {
    pub length: f32, // HORIZONTAL arc length of this segment (meters), in the XZ plane
    pub kind: SegmentKind,
    pub slope: f32, // dy/ds at the segment START — rise per horizontal metre (0 = level). Curvature's vertical twin.
    pub slope_rate: f32, // d(slope)/ds — slope RAMPS as g(u)=slope+slope_rate·u within the segment (0 = constant slope). Vertical curvature.
}

/// One row in the precomputed sample table — everything downstream consumers (vertex_buffer, camera,
/// physics) need at a given position along the track.
///
/// Bird's-eye view of one sample (Y points out of the page, road is flat at y=0):
///
///   Z↑
///    │
///    │            tangent (sin θ, cos θ)
///    │                  ↑
///    │    ╭────────┼────────╮
///    │    │             │             │
///    │    │      center ●──►         │   right = (cos θ, −sin θ)
///    │    │                            │   road edge = center ± right × half_width
///    │    ╰─────────────────╯
///    │
///    │  arc_length: meters along centerline from track start to this point.
///    │  heading θ:  angle from +Z toward +X (clockwise from above).
///    │              θ=0 → road faces +Z (north);  θ=π/2 → road faces +X (east).
///    │  curvature κ: dθ/ds (0 = straight, >0 = right turn, <0 = left turn).
///    │
///    └──────────────────────────────────────────────────► X
///
/// Tangent and right are computed from heading on demand via methods — not stored.
#[derive(Clone)]
pub struct TrackPoint {
    pub arc_length: f32, // HORIZONTAL distance along centerline from track start (meters) — the geometry ruler
    pub center: Vec3, // world-space centerline position (y is the integrated elevation; 0 for a flat road)
    pub heading: f32, // θ (radians): direction the road faces at this point
    pub curvature: f32, // κ at this sample (0 for straight)
    pub surface_length: f32, // SLANT distance along the road surface = ∫√(1+slope²)·ds — the dash ruler (Scope A)
    pub half_width: f32, // road half-width here (m) = laneCount × LANE_WIDTH / 2; laneCount=2 ⇒ 3.25. Assigned per sample from the lane spans (assign_lane_widths); LANE_WIDTH default when no spans.
    // v1.1 DIVIDER STYLE — resolved per-sample from the covering LaneSpan (`assign_lane_types`); the
    // `integrate_track` defaults below reproduce today's dashed-white at 3/9 where no span covers. DISCRETE /
    // per-span (NOT interpolated like half_width): the emit reads each quad's NEAR sample and writes its style
    // on all 4 corners, so the code is constant across a quad (lane-divider-type.md §A). All Copy ⇒ Clone holds.
    pub divider_pattern: DividerPattern, // 0=Dashed (default) · 1=Solid · 2=Double
    pub divider_color: [f32; 3],         // RGB 0..1 (default white); applies to every pattern
    pub dash_on: f32, // dash painted length (m), Dashed only (default DASH_ON_LENGTH)
    pub dash_gap: f32, // dash gap length (m), Dashed only (default DASH_GAP_LENGTH)
}

impl TrackPoint {
    /// Unit tangent (forward) vector derived from heading.
    /// tangent = (sin θ, cos θ)
    pub fn tangent_x(&self) -> f32 {
        self.heading.sin()
    }
    pub fn tangent_z(&self) -> f32 {
        self.heading.cos()
    }

    /// Unit right vector derived from heading.
    /// right = (cos θ, −sin θ)
    pub fn right_x(&self) -> f32 {
        self.heading.cos()
    }
    pub fn right_z(&self) -> f32 {
        -self.heading.sin()
    }

    /// A point at signed lateral `sign × magnitude` from the centreline, at the centreline elevation
    /// `center.y` (cross-section stays horizontal — no banking, a Non-goal). sign −1 → left, +1 → right.
    /// The one lateral formula the road edge and field both build on: `edge` is the half-width case; the
    /// field's outer corner extends it by λ.
    pub fn lateral_point(&self, sign: f32, magnitude: f32) -> Vec3 {
        Vec3 {
            x: self.center.x + sign * self.right_x() * magnitude,
            y: self.center.y, // inherit the centreline elevation (was hardcoded flat 0.0)
            z: self.center.z + sign * self.right_z() * magnitude,
        }
    }

    /// A road-edge corner — `lateral_point` at THIS sample's `half_width` (laneCount-derived; no param —
    /// the per-sample field carries the width to every corner site). sign −1 → left edge, +1 → right.
    /// Single-sources the four corner formula the renderer would otherwise spell out per quad.
    pub fn edge(&self, sign: f32) -> Vec3 {
        self.lateral_point(sign, self.half_width)
    }
}

// ── Arc integration ───────────────────────────────────────────────────────────

/// Returns (x, z, θ) at distance u along a segment starting at (x0, z0, θ0)
/// with constant curvature k.
///
/// Derivation:
///   dθ/ds = k  →  θ(u) = θ0 + k·u
///   dx/ds = sin θ,  dz/ds = cos θ
///   ∫ sin(θ0+k·u) du = (cos θ0 − cos θ) / k
///   ∫ cos(θ0+k·u) du = (sin θ − sin θ0) / k
///
/// When k ≈ 0 the divisor vanishes; use the straight-line limit instead
/// (L'Hôpital: (cos θ0 − cos(θ0+ku))/k → u·sin θ0 as k→0).
pub fn integrate_arc(x0: f32, z0: f32, theta0: f32, k: f32, u: f32) -> (f32, f32, f32) {
    if k.abs() < STRAIGHT_CURVATURE_EPSILON {
        // Straight line: T = (sin θ0, cos θ0), constant heading.
        (x0 + theta0.sin() * u, z0 + theta0.cos() * u, theta0)
    } else {
        let theta = theta0 + k * u;
        (
            x0 + (theta0.cos() - theta.cos()) / k,
            z0 + (theta.sin() - theta0.sin()) / k,
            theta,
        )
    }
}

/// A segment's VERTICAL strategy, chosen ONCE per segment — the vertical twin of `SegmentKind`. `y(u)`
/// is ALWAYS the closed-form quadratic `y0 + g0·u + ½·r·u²`; the arms differ only in the SURFACE (slant)
/// integral. `Constant` (|r| ≤ RAMP_EPSILON) keeps hills' closed form `√(1+g₀²)·u` (byte-identical at
/// r=0; sub-mm surface error at a sub-threshold r). `Ramped` accumulates the slant as a per-segment
/// `base` + within-segment `offset`, so no route-deep f32 accumulation happens.
enum VerticalProfile {
    Constant {
        y0: f32,
        surf0: f32,
        g0: f32,
        r: f32,
        slant: f32,
    },
    Ramped {
        y0: f32,
        base: f32,
        g0: f32,
        r: f32,
        offset: f32,
        u_prev: f32,
    },
}

impl VerticalProfile {
    /// The ONE home of the ramp threshold.
    fn new(seg: &TrackSegment, y0: f32, surf0: f32) -> Self {
        let (g0, r) = (seg.slope, seg.slope_rate);
        if r.abs() > RAMP_EPSILON {
            Self::Ramped {
                y0,
                base: surf0,
                g0,
                r,
                offset: 0.0,
                u_prev: 0.0,
            }
        } else {
            Self::Constant {
                y0,
                surf0,
                g0,
                r,
                slant: (1.0 + g0 * g0).sqrt(),
            }
        }
    }

    fn is_ramped(&self) -> bool {
        matches!(self, Self::Ramped { .. })
    }

    /// Advance to horizontal offset `u` (non-decreasing across calls) → `(y(u), surface(u))`.
    /// `y` is the SAME quadratic in both arms; only the surface differs. The `Ramped` arm accrues its
    /// within-segment left-endpoint surface offset (the one mutating seam); `Constant` is pure.
    fn advance_to(&mut self, u: f32) -> (f32, f32) {
        match self {
            Self::Constant {
                y0,
                surf0,
                g0,
                r,
                slant,
            } => (*y0 + *g0 * u + 0.5 * *r * u * u, *surf0 + *slant * u),
            Self::Ramped {
                y0,
                base,
                g0,
                r,
                offset,
                u_prev,
            } => {
                let g_prev = *g0 + *r * *u_prev;
                *offset += (1.0 + g_prev * g_prev).sqrt() * (u - *u_prev);
                *u_prev = u;
                (*y0 + *g0 * u + 0.5 * *r * u * u, *base + *offset)
            }
        }
    }
}

/// Integrate a list of TrackSegments into a sample table.
///
/// Sampling is ADAPTIVE:
///   • a CONSTANT-slope `Straight` is linear in x,z AND y, so it emits a SINGLE TrackPoint at its
///     start — its far end comes from the next segment's start. The pair-walk then draws the whole
///     straight as ONE quad (the merge).
///   • an `Arc`, OR any `slope_rate ≠ 0` ramp (quadratic y), emits one TrackPoint every `ds` so the
///     curve / crest stays smooth.
/// One explicit endpoint is pushed after the loop to CLOSE the last segment — the loop pushes only
/// segment starts / interior steps, so the final far edge has no next segment to supply it (without it
/// a trailing straight like the demo's Straight(1000 m) would vanish).
///
/// Each sample uses the exact closed-form arc formula — no per-step Euler drift.
pub fn integrate_track(segments: &[TrackSegment], ds: f32) -> Vec<TrackPoint> {
    let mut samples = Vec::new();

    // Accumulated state at the START of the current segment.
    let mut s0 = 0.0_f32; // arc-length (horizontal)
    let mut x0 = 0.0_f32; // world X
    let mut z0 = 0.0_f32; // world Z
    let mut th0 = 0.0_f32; // heading θ
    let mut y0 = 0.0_f32; // elevation (world Y) — the vertical twin of th0
    let mut s_surf0 = 0.0_f32; // surface (slant) distance — the slant twin of s0

    for seg in segments {
        let k = seg.kind.curvature();
        let mut vert = VerticalProfile::new(seg, y0, s_surf0);

        // Merge policy: a Straight stays one sample ⇔ its slope is constant (lerp-exact); a ramp (or any
        // Arc) emits one sample per ds so the quadratic y / curve is captured.
        let steps = if matches!(seg.kind, SegmentKind::Straight) && !vert.is_ramped() {
            1
        } else {
            (seg.length / ds).ceil() as usize
        };

        for step in 0..steps {
            let u = (step as f32 * ds).min(seg.length); // clamp the last step to the exact end
            let (x, z, theta) = integrate_arc(x0, z0, th0, k, u);
            let (y, surface_length) = vert.advance_to(u);
            samples.push(TrackPoint {
                arc_length: s0 + u,
                center: Vec3 { x, y, z },
                heading: theta,
                curvature: k,
                surface_length,
                half_width: LANE_WIDTH, // default 2-lane; overwritten per-sample by assign_lane_widths when spans exist
                divider_pattern: DividerPattern::Dashed, // v1.1 style defaults (dashed-white 3/9) — overwritten
                divider_color: [1.0, 1.0, 1.0], //          by assign_lane_types where a span covers; this
                dash_on: DASH_ON_LENGTH, //                 reproduces today's divider when no spans / uncovered.
                dash_gap: DASH_GAP_LENGTH,
            });
        }

        // Endpoint carry = the SAME seam at u = length.
        let (xe, ze, the) = integrate_arc(x0, z0, th0, k, seg.length);
        let (ye, se) = vert.advance_to(seg.length);
        s0 += seg.length;
        x0 = xe;
        z0 = ze;
        th0 = the;
        y0 = ye;
        s_surf0 = se;
    }

    // Close the final segment with one explicit endpoint. curvature = the last segment's k
    // (the renderer does not read it; kept consistent for sample()'s piecewise lookup).
    if let Some(last) = segments.last() {
        let curvature = last.kind.curvature();
        samples.push(TrackPoint {
            arc_length: s0,
            center: Vec3 {
                x: x0,
                y: y0,
                z: z0,
            }, // y0 now holds the final endpoint's elevation
            heading: th0,
            curvature,
            surface_length: s_surf0,
            half_width: LANE_WIDTH, // default 2-lane; overwritten per-sample by assign_lane_widths when spans exist
            divider_pattern: DividerPattern::Dashed, // v1.1 style defaults (dashed-white 3/9) — overwritten
            divider_color: [1.0, 1.0, 1.0], //          by assign_lane_types where a span covers.
            dash_on: DASH_ON_LENGTH,
            dash_gap: DASH_GAP_LENGTH,
        });
    }

    samples
}

// ── Lane spans → per-sample road width (the (b) segment-split, adjustable-lanes.md §A/§B) ───────────────
//
// Width is authored as `LaneSpan`s (distance ranges, engine-lanes.v1) and realized PER SAMPLE. All of this
// runs at CONSTRUCTION, BEFORE the renderer — deterministic, a pure fn of (segments, spans):
//   1. `validate_lanes`  — L1–L6 fail-loud (short codes), sort the spans.
//   2. `split_segments_at(lane_breakpoints)` — plant a TrackPoint at every span boundary AND across each
//      WIDTH taper zone (a merged straight has only its START sample, so a width OR style change mid-straight
//      has no dot to change at). `integrate_track` is UNCHANGED — it walks more, smaller segments; never a `LaneSpan`.
//   3. `assign_lane_widths` — overwrite each sample's `half_width` from the span profile: `LANE_WIDTH`
//      where uncovered, `laneCount × LANE_WIDTH / 2` inside a span, smoothstepped (C¹) across each
//      `LANE_TAPER_M` taper CENTERED on a width-change boundary.
//   4. `assign_lane_types` (v1.1) — overwrite each sample's divider style (pattern/colour/dash) from the
//      covering span; DISCRETE (no smoothstep), default `{Dashed, white, 3/9}` where uncovered.

/// How far either side of a span boundary the step width is read (m), to decide whether the boundary is a
/// real WIDTH change before a taper is planted on it. `lane_discontinuities` and `lane_half_width` MUST use
/// the same distance — they probe the same boundary from two places. Spans are metres-scale, so 1 mm is
/// inside the two neighbouring spans without reaching a third.
const LANE_EDGE_PROBE_M: f32 = 1e-3;

/// How close to the route's end a span's `end` must be to mean "to the route's end": one centimetre, the
/// grain of a metre on the wire. A writer cannot give the exact `f32` length through that grain.
const LANE_END_GRAIN_M: f32 = 1e-2;

/// The LaneSpan covering arc-length `s` (half-open `[start, end)`), or `None` where uncovered. The shared
/// covering lookup for BOTH the step width and the per-sample divider style (`assign_lane_types`) — same
/// coverage rule, so width and style always agree on which span owns a sample, by construction.
fn covering_span(s: f32, spans: &[LaneSpan]) -> Option<&LaneSpan> {
    spans.iter().find(|span| s >= span.start && s < span.end)
}

/// The STEP road half-width at `s`: a covering span's `laneCount × LANE_WIDTH / 2`, else `LANE_WIDTH`
/// (2 lanes). The un-tapered profile the taper smooths between.
fn step_width(s: f32, spans: &[LaneSpan]) -> f32 {
    covering_span(s, spans).map_or(LANE_WIDTH, |span| span.lane_count as f32 * LANE_WIDTH / 2.0)
}

/// Arc-lengths where `step_width` JUMPS — each gets a centered `LANE_TAPER_M` taper. Sampled
/// `LANE_EDGE_PROBE_M` either side (spans are metres-scale). Boundaries at 0 / track end are excluded
/// (the road simply starts/ends at that width — no transition). Sorted, deduped.
fn lane_discontinuities(spans: &[LaneSpan], track_length: f32) -> Vec<f32> {
    let mut pts: Vec<f32> = spans
        .iter()
        .flat_map(|s| [s.start, s.end])
        .filter(|&p| p > 0.0 && p < track_length)
        .collect();
    pts.sort_by(f32::total_cmp);
    pts.dedup();
    let eps = LANE_EDGE_PROBE_M;
    pts.into_iter()
        .filter(|&p| (step_width(p - eps, spans) - step_width(p + eps, spans)).abs() > 1e-6)
        .collect()
}

/// Road half-width at `s`: the step profile, smoothstepped across each taper. Within `±LANE_TAPER_M/2` of a
/// discontinuity `d`, `h = w₀ + (w₁−w₀)·smoothstep(t)` (`t` from 0 at `d−T/2` to 1 at `d+T/2`); smoothstep's
/// zero end-slopes make the road EDGE C¹ (no corner). `discontinuities` are L4-guaranteed `≥ LANE_TAPER_M`
/// apart, so at most one taper covers any `s`.
fn lane_half_width(s: f32, spans: &[LaneSpan], discontinuities: &[f32]) -> f32 {
    let half_t = LANE_TAPER_M / 2.0;
    for &d in discontinuities {
        if (s - d).abs() < half_t {
            let eps = LANE_EDGE_PROBE_M;
            let w0 = step_width(d - eps, spans);
            let w1 = step_width(d + eps, spans);
            let t = ((s - (d - half_t)) / LANE_TAPER_M).clamp(0.0, 1.0);
            let smooth = t * t * (3.0 - 2.0 * t); // smoothstep: 0 slope at t=0 and t=1 ⇒ C¹ edge
            return w0 + (w1 - w0) * smooth;
        }
    }
    step_width(s, spans)
}

/// Arc-lengths a TrackPoint MUST land on for the spans to render: (1) a fine grid (every `SEGMENT_LENGTH`)
/// across each WIDTH taper zone `[d−T/2, d+T/2]` (+ its edges) so the cubic taper edge is captured, AND (2)
/// EVERY span boundary (start/end). (2) is the v1.1 STYLE requirement: a per-span pattern/colour/dash change
/// with NO width change has no `lane_discontinuities` entry (hence no taper grid), so without a dot AT the
/// boundary a merged straight spanning it would carry one span's discrete style across the change. (1) covers
/// constant zones with no extra dots (a straight there stays one merged quad). Sorted, deduped. (lane-divider-type.md §A)
pub fn lane_breakpoints(spans: &[LaneSpan], track_length: f32) -> Vec<f32> {
    let half_t = LANE_TAPER_M / 2.0;
    let mut bp = Vec::new();
    // (1) the fine grid across each WIDTH taper zone (the cubic edge).
    for d in lane_discontinuities(spans, track_length) {
        let lo = (d - half_t).max(0.0);
        let hi = (d + half_t).min(track_length);
        let mut s = lo;
        while s < hi {
            bp.push(s);
            s += SEGMENT_LENGTH;
        }
        bp.push(hi);
    }
    // (2) every span boundary — so a STYLE-only change (no width discontinuity ⇒ no taper grid above) still
    // lands on a quad edge, and the divider style switches AT the boundary, never mid-quad. Endpoints at
    // 0 / track end are excluded (the road simply starts/ends at that span — no transition to plant).
    for span in spans {
        for &b in &[span.start, span.end] {
            if b > 0.0 && b < track_length {
                bp.push(b);
            }
        }
    }
    bp.sort_by(f32::total_cmp);
    bp.dedup();
    bp
}

/// Split each segment at the sorted, deduped arc-length `breakpoints` so a TrackPoint lands at each one.
/// GEOMETRY-PRESERVING: a piece keeps the segment's `kind` (curvature) and `slope_rate`, with the later
/// piece's START slope advanced to the cut (`slope + slope_rate·len`) so the elevation profile is identical
/// to the unsplit segment. The (b) hook — runs BEFORE `integrate_track`, which then plants a dot per piece.
pub fn split_segments_at(segments: &[TrackSegment], breakpoints: &[f32]) -> Vec<TrackSegment> {
    let mut out = Vec::with_capacity(segments.len() + breakpoints.len());
    let mut seg_start = 0.0_f32;
    let mut bp = 0usize; // breakpoints are sorted ⇒ a single forward cursor
    for seg in segments {
        let seg_end = seg_start + seg.length;
        while bp < breakpoints.len() && breakpoints[bp] <= seg_start {
            bp += 1; // at/behind this segment's start — a dot already lands there
        }
        let mut piece_start = seg_start;
        let mut slope = seg.slope; // slope at piece_start
        while bp < breakpoints.len() && breakpoints[bp] < seg_end {
            let cut = breakpoints[bp];
            let len = cut - piece_start;
            out.push(TrackSegment {
                length: len,
                kind: seg.kind,
                slope,
                slope_rate: seg.slope_rate,
            });
            slope += seg.slope_rate * len; // advance the slope to the cut (C¹ elevation across the split)
            piece_start = cut;
            bp += 1;
        }
        out.push(TrackSegment {
            length: seg_end - piece_start,
            kind: seg.kind,
            slope,
            slope_rate: seg.slope_rate,
        });
        seg_start = seg_end;
    }
    out
}

/// The horizontal length of a route: `Σ seg.length`, in `f32`, in order. The lane rules and the road
/// file's encoder both measure a route with it, so a span the encoder ends at the length is one the
/// validator sees end there.
pub(crate) fn horizontal_length(segments: &[TrackSegment]) -> f32 {
    segments.iter().map(|segment| segment.length).sum()
}

/// Validate the lane spans (L1–L6 — the FIRST failure returns, atomic) and sort by `start`. A PURE
/// fn of `(spans, track_length)` — the `cargo test` seam for the lane error model. `track_length` is the
/// HORIZONTAL `Σ seg.length` (known before integration; the split is length-preserving). A span that
/// reaches the route's end comes back OPEN (`end` = ∞), so it covers the last sample too. L4 reads the
/// width-profile geometry (`lane_discontinuities`), so this validator lives here, not in `route/schema.rs`.
pub fn validate_lanes(spans: Vec<LaneSpan>, track_length: f32) -> Result<Vec<LaneSpan>, LaneError> {
    for s in &spans {
        // L1 — laneCount ∈ 1..=8 (0 = no road; > 8 = absurd).
        if !(1..=8).contains(&s.lane_count) {
            return Err(LaneError::Count);
        }
        // L2 — bounds: finite, 0 ≤ start < end ≤ track_length (to one grain).
        if !s.start.is_finite()
            || !s.end.is_finite()
            || s.start < 0.0
            || s.start >= s.end
            || s.end > track_length + LANE_END_GRAIN_M
        {
            return Err(LaneError::Bounds);
        }
        // L5 (v1.1) — a Dashed divider's dash lengths must be finite & > 0. Solid/Double IGNORE them, so a
        // stray bad dash on a non-Dashed span is harmless and NOT rejected (build-time author model — keeps
        // L5 minimal; the default 3/9 always passes).
        if s.divider_pattern == DividerPattern::Dashed
            && (!s.dash_on.is_finite()
                || s.dash_on <= 0.0
                || !s.dash_gap.is_finite()
                || s.dash_gap <= 0.0)
        {
            return Err(LaneError::Dash);
        }
        // L6 (v1.1) — every divider_color component finite & in [0,1]. Colour applies to EVERY pattern
        // (SolidYellow / DoubleYellow ARE {Solid/Double, yellow}), so it is never ignored. Reuses the exact
        // text-label `[0,1]` check (`base::color::color_bad`).
        if color_bad(&s.divider_color) {
            return Err(LaneError::Color);
        }
    }
    let mut spans = spans;
    spans.sort_by(|a, b| a.start.total_cmp(&b.start));
    // L3 — overlap (sorted; half-open ⇒ abutting end_a == start_b is NOT an overlap).
    for w in spans.windows(2) {
        if w[1].start < w[0].end {
            return Err(LaneError::Overlap);
        }
    }
    // The span that reaches the route's end is OPEN from here on. `covering_span` is half-open, so a span
    // that ends AT the length leaves the closing sample at the default width: the road would taper to
    // that width over the whole last segment (on a straight, the whole straight). Only the last span in
    // `start` order can reach the end, since L3 has refused overlaps.
    if let Some(last) = spans.last_mut()
        && last.end >= track_length - LANE_END_GRAIN_M
    {
        last.end = f32::INFINITY;
    }
    // L4 — two width-change boundaries closer than LANE_TAPER_M ⇒ their centered tapers overlap.
    let disc = lane_discontinuities(&spans, track_length);
    for w in disc.windows(2) {
        if w[1] - w[0] < LANE_TAPER_M {
            return Err(LaneError::Taper);
        }
    }
    Ok(spans)
}

/// Overwrite each sample's `half_width` from the span profile (after `integrate_track`, before the engine
/// exists). A pure fn of `(samples' arc_lengths, spans)`. Called ONLY when spans exist; with none,
/// `half_width` keeps the `integrate_track` `LANE_WIDTH` default ⇒ the byte-identical baseline.
pub fn assign_lane_widths(samples: &mut [TrackPoint], spans: &[LaneSpan], track_length: f32) {
    let disc = lane_discontinuities(spans, track_length);
    for sample in samples.iter_mut() {
        sample.half_width = lane_half_width(sample.arc_length, spans, &disc);
    }
}

/// Overwrite each sample's DIVIDER STYLE (pattern / colour / dash) from the covering span — the discrete,
/// per-span analog of `assign_lane_widths` (the SAME `covering_span` lookup, but NO smoothstep: a pattern /
/// colour / dash code can't interpolate). Uncovered samples (gaps) keep the `integrate_track`
/// `{Dashed, white, 3/9}` default. A pure fn of `(samples' arc_lengths, spans)`. Called ONLY when spans exist
/// — the no-spans baseline keeps the defaults ⇒ numerically-identical to today. Across a contiguous-span
/// boundary the style switches DISCRETELY at the boundary (a vertex is planted there by `lane_breakpoints`),
/// and the emit reads each quad's NEAR sample, so the discrete code is constant across every quad
/// (lane-divider-type.md §A — no phantom blended style at a boundary quad).
pub fn assign_lane_types(samples: &mut [TrackPoint], spans: &[LaneSpan]) {
    for sample in samples.iter_mut() {
        if let Some(span) = covering_span(sample.arc_length, spans) {
            sample.divider_pattern = span.divider_pattern;
            sample.divider_color = span.divider_color;
            sample.dash_on = span.dash_on;
            sample.dash_gap = span.dash_gap;
        }
    }
}
