use crate::base::consts::STRAIGHT_CURVATURE_EPSILON;
use crate::route::track::{SegmentKind, TrackSegment};
use crate::base::varint::zigzag;
use crate::route::schema::{RouteInput, RouteSegment};

const EARTH_RADIUS: f64 = 6_371_000.0;

// Wrap an angle (radians) to (−π, π].
// atan2(sin a, cos a) = a for any a, output range is exactly (−π, π]. ✓
fn wrap_to_pi(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

// Decode one Google-polyline varint at `bytes[*i]`, advancing `*i` past it. Returns `None` when the
// varint cannot be read as written: TRUNCATED (the continuation bit is set but no further byte), or
// OVER-LONG (a 14th continued chunk — an i64 LEB128 of 5-bit chunks is at most 13), so callers drop an
// incomplete trailing point instead of indexing past the buffer or mis-decoding. The strings are BAKED
// AT BUILD TIME for the JS-object constructor, but a track FILE also carries them (`config_wire`'s
// ROUTE section), and that blob may be untrusted — so this reader is bounded exactly like
// `varint::read_uvarint`: it never panics (debug) and never wraps (release). A coordinate that
// overflows i64 is caught by the caller's `checked_add`. Out-of-alphabet bytes still mis-decode
// (documented residual, N3 in the 2026-11-29 review).
const MAX_VARINT_CHUNKS: u32 = 13; // ⌈64 / 5⌉ — the 14th chunk would shift by 65

fn read_varint(bytes: &[u8], i: &mut usize) -> Option<i64> {
    let mut acc = 0i64;
    let mut shift = 0u32;
    loop {
        let b = (*bytes.get(*i)? as i64) - 63; // None ⇒ truncated mid-varint
        *i += 1;
        if shift >= MAX_VARINT_CHUNKS * 5 {
            return None; // over-length: a hostile string, not a cut — never shift past 64 bits
        }
        acc |= (b & 0x1f) << shift;
        shift += 5;
        if b < 32 {
            return Some(acc); // continuation bit clear ⇒ last chunk
        }
    }
}

// Zig-zag decode (`zigzag`) is shared with the config codec — hoisted to `varint.rs`, imported above.

// Stage 0 — decode a Google encoded polyline into (lat°, lng°) pairs.
//
// Algorithm: each coord (lat then lng) is encoded as a delta from the previous:
//   1. multiply by 1e5, round to integer
//   2. zig-zag sign: if negative, v = ~(v<<1), else v = v<<1
//   3. split into 5-bit chunks (LSB first), set bit 5 (0x20) on all but the last
//   4. add 63 → ASCII
// Decode inverts these steps.
pub fn decode(encoded: &str) -> Vec<(f64, f64)> {
    let bytes = encoded.as_bytes();
    let mut result = Vec::new();
    let mut i = 0;
    let mut lat = 0i64;
    let mut lng = 0i64;

    while i < bytes.len() {
        // A point is a (lat, lng) pair of deltas. A truncated trailing varint — lat OR lng —
        // drops the incomplete point and ends decoding, never reading past the buffer. An OVER-LONG
        // varint, or a delta that overflows the accumulated i64 coordinate (`checked_add`), ends the
        // decode the same way: fail-soft like a cut (never a panic, never a wrapped garbage coordinate).
        let Some(dlat) = read_varint(bytes, &mut i) else {
            break;
        };
        let Some(next_lat) = lat.checked_add(zigzag(dlat)) else {
            break;
        };
        lat = next_lat;
        let Some(dlng) = read_varint(bytes, &mut i) else {
            break;
        };
        let Some(next_lng) = lng.checked_add(zigzag(dlng)) else {
            break;
        };
        lng = next_lng;
        result.push((lat as f64 * 1e-5, lng as f64 * 1e-5));
    }

    result
}

// Stage 0b — decode the OPTIONAL elevation channel: ONE varint per point (decode() reads two),
// decimetre fixed-point (×1e-1). Reuses read_varint + zigzag verbatim (DRY — the same per-point codec).
// Returns ABSOLUTE metres, accumulated from 0 like decode()'s lat/lng; the importer takes only
// differences (grade), so the absolute offset cancels downstream. Truncation-safe (read_varint → None
// drops a final incomplete varint). `decode_elevation("") == []`.
pub fn decode_elevation(encoded: &str) -> Vec<f32> {
    let bytes = encoded.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut e = 0i64; // decimetres, accumulated from 0
    while i < bytes.len() {
        let Some(de) = read_varint(bytes, &mut i) else {
            break;
        }; // None ⇒ truncated or over-long → drop & stop (the decode twin)
        let Some(next_e) = e.checked_add(zigzag(de)) else {
            break;
        }; // an i64 overflow ends the decode, never wraps
        e = next_e;
        out.push(e as f32 * 1e-1); // decimetres → metres
    }
    out
}

// Stage 1 — equirectangular projection to local ENU, (x=east, z=north) in metres.
//
// ENU = East-North-Up tangent plane rooted at the first GPS point (lat0, lng0). Treat the local patch
// as flat, scaling lng by cos(lat0) for meridian convergence — sub-metre accurate over a few km.
//
//   x_east  = R · cos(lat0_rad) · (lng − lng0)_rad
//   z_north = R · (lat − lat0)_rad
fn project_enu(latlng: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let (lat0, lng0) = latlng[0];
    let cos_lat0 = lat0.to_radians().cos();
    latlng
        .iter()
        .map(|&(lat, lng)| {
            let x = EARTH_RADIUS * cos_lat0 * (lng - lng0).to_radians();
            let z = EARTH_RADIUS * (lat - lat0).to_radians();
            (x, z)
        })
        .collect()
}

// Drop consecutive duplicate points — a zero-length edge gives κ = Δθ/(2·0) = ±∞, and the slope secants
// in xz_to_segments divide by edge length too (division-safety is THIS function's contract; it owns the
// debug_assert! there). The elevation channel rides in LOCKSTEP: `zip` drops a coincident point's
// elevation WITH it, so the two stay 1:1 by construction — the importer's chief hazard, since elevation
// is indexed by pre-dedupe vertex and any drift attaches slopes to the wrong edges. The channel is
// always present and 1:1 here (the boundary canonicalizes absent → level, rejects a mismatch), so no
// Option/length check survives at this layer. `pub` SOLELY for the test crate's lockstep-drop path.
pub fn dedupe(pts: Vec<(f64, f64)>, elevs: Vec<f32>) -> (Vec<(f64, f64)>, Vec<f32>) {
    let mut out_p: Vec<(f64, f64)> = Vec::with_capacity(pts.len());
    let mut out_e: Vec<f32> = Vec::with_capacity(elevs.len());
    for (p, e) in pts.into_iter().zip(elevs) {
        if out_p
            .last()
            .is_none_or(|l| (l.0 - p.0).hypot(l.1 - p.1) >= 1e-9)
        {
            out_p.push(p);
            out_e.push(e); // lockstep: kept only when its point is kept
        }
    }
    (out_p, out_e)
}

// Stages 2–4a: (x=east, z=north) pairs → one TrackSegment per edge.
//
// Stage 2 — bearing θ_i and length L_i per edge:
//   θ = atan2(Δx_east, Δz_north)   ← "compass bearing from north" ✓
//   L = hypot(Δx, Δz)
//
// Stage 3 — turn angle Δθ_j per vertex:
//   endpoints → 0 (one adjacent edge only, no turn)
//   interior j → wrap_to_pi(θ_j − θ_{j−1})
//
// Stage 4a — κ per edge by the half-and-half split:
//   κ_i = (Δθ_i + Δθ_{i+1}) / (2 · L_i)
//
// This telescopes: Σ κ_i·L_i = Σ Δθ_j = total heading change — exact for any
// spacing, so heading is conserved without any tunable threshold.
pub fn xz_to_segments(pts: &[(f64, f64)], elevs: &[f32]) -> Vec<TrackSegment> {
    debug_assert_eq!(
        elevs.len(),
        pts.len(),
        "one elevation per vertex (dedupe keeps them 1:1; the boundary rejects a mismatch)"
    );
    if pts.len() < 2 {
        return Vec::new();
    }
    let n = pts.len();

    // Stage 2
    let mut bearings = Vec::with_capacity(n - 1);
    let mut lengths = Vec::with_capacity(n - 1);
    for i in 0..n - 1 {
        let dx = pts[i + 1].0 - pts[i].0;
        let dz = pts[i + 1].1 - pts[i].1;
        bearings.push(dx.atan2(dz)); // atan2(east, north) = compass bearing
        lengths.push(dx.hypot(dz));
    }

    // Division-safety contract: κ (Stage 4a), the per-vertex secants (Stage 3b), AND slope_rate all
    // divide by an edge length. The OWNER of "lengths are non-zero" is dedupe (its doc comment). Checked
    // once here — the only possible violator is a test driving this pub seam with un-deduped points
    // (debug builds only, compiled out of the shipped WASM; κ already trusts it).
    debug_assert!(
        lengths.iter().all(|&l| l > 0.0),
        "zero-length edge: pts must be deduped (κ, the secants, and slope_rate all divide by L)"
    );

    // Stage 3: n vertices → n turn angles; endpoints clamped to 0.
    let mut turns = vec![0.0_f64; n];
    for j in 1..n - 1 {
        turns[j] = wrap_to_pi(bearings[j] - bearings[j - 1]);
    }

    // Stage 3b + the ramp of Stage 4a: each edge's `(slope, slope_rate)`, smoothed at the vertices.
    let slopes = smooth_slopes(&lengths, elevs);

    // Stage 4a: one segment per edge. Straight threshold = consts::STRAIGHT_CURVATURE_EPSILON
    // (the SAME constant integrate_arc uses — never re-spell the bare literal).
    (0..n - 1)
        .map(|i| {
            let kappa = (turns[i] + turns[i + 1]) / (2.0 * lengths[i]);
            let (slope, slope_rate) = slopes[i];
            TrackSegment {
                length: lengths[i] as f32,
                kind: if kappa.abs() < STRAIGHT_CURVATURE_EPSILON as f64 {
                    SegmentKind::Straight
                } else {
                    SegmentKind::Arc {
                        curvature: kappa as f32,
                    }
                },
                slope,
                slope_rate,
            }
        })
        .collect()
}

/// The vertical profile of each edge: `(slope, slope_rate)` per edge. Per-VERTEX smoothed slope tangents
/// ḡ_j — the plain length-weighted secant (construction A, not Fritsch-Carlson). ḡ_j is the slope
/// through vertex j's two NEIGHBOURS: (e[j+1] − e[j−1]) / (L[j−1] + L[j]); endpoints take their one
/// adjacent edge's slope. (Elevations are ABSOLUTE metres, but every ḡ is a DIFFERENCE, so the offset
/// cancels.) Each edge then RAMPS slope ḡ_i → ḡ_{i+1}, so the slope is continuous across every boundary
/// (C¹ — no crease) AND the rise still telescopes to net: the secant denominator cancels the trapezoid
/// weights, so each interior tangent's contribution ḡ_j·½(L_{j−1}+L_j) reduces to ½(e_{j+1}−e_{j−1});
/// the interior telescopes to ½[(e_n+e_{n−1})−(e₀+e₁)], and the two endpoint half-terms complete the
/// sum to e_last−e_first.
///
/// ONE home for the smoothing: the GPS path (`xz_to_segments`) and the road file's `segments` path
/// (`route_segments_to_segments`) both call it, so both forms of one road look the same on a hill.
/// `lengths` holds each edge's horizontal length and `elevations` the height at each vertex, one more
/// than there are edges, and at least two: every path returns an empty route before it comes here.
/// Every division by a length is UNGUARDED: `dedupe` guarantees the GPS edges are above 0, and a road
/// file's segment has a length above 0 (the schema's bound, and the ROUTE reader's refusal).
fn smooth_slopes(lengths: &[f64], elevations: &[f32]) -> Vec<(f32, f32)> {
    let n = elevations.len();
    debug_assert_eq!(
        lengths.len() + 1,
        n,
        "one length per edge, one elevation per vertex"
    );
    let mut tangents = vec![0.0_f64; n];
    tangents[0] = (elevations[1] - elevations[0]) as f64 / lengths[0]; // first vertex: its one forward edge's slope
    tangents[n - 1] = (elevations[n - 1] - elevations[n - 2]) as f64 / lengths[n - 2]; // last vertex: its one edge
    for j in 1..n - 1 {
        let span = lengths[j - 1] + lengths[j];
        tangents[j] = (elevations[j + 1] - elevations[j - 1]) as f64 / span; // secant through both neighbours
    }
    (0..lengths.len())
        .map(|i| {
            // Construction A: edge i ramps slope from ḡ_i (start) to ḡ_{i+1} (end) over its length.
            let slope = tangents[i] as f32;
            let slope_rate = ((tangents[i + 1] - tangents[i]) / lengths[i]) as f32;
            (slope, slope_rate)
        })
        .collect()
}

/// The road file's `segments` form (road-file, decision 4): one `TrackSegment` per segment. A segment
/// with `turn` 0 is a straight. So is one whose curvature is below `STRAIGHT_CURVATURE_EPSILON`, the
/// rule the GPS path uses. Another is an arc with `κ = turn·π/180 / length`. The height at each vertex
/// is the rises accumulated from 0, and `smooth_slopes` gives the edges their slopes: a hill is
/// smoothed like a GPS hill, and the whole road keeps its net rise.
fn route_segments_to_segments(segments: &[RouteSegment]) -> Vec<TrackSegment> {
    if segments.is_empty() {
        return Vec::new(); // no segment: an empty route, refused as `TRACK_EMPTY` downstream
    }
    let lengths: Vec<f64> = segments
        .iter()
        .map(|segment| f64::from(segment.length))
        .collect();
    let mut elevations = Vec::with_capacity(segments.len() + 1);
    let mut height = 0.0_f64;
    elevations.push(0.0);
    for segment in segments {
        height += f64::from(segment.rise);
        elevations.push(height as f32);
    }
    let slopes = smooth_slopes(&lengths, &elevations);
    segments
        .iter()
        .zip(slopes)
        .map(|(segment, (slope, slope_rate))| {
            let turn = f64::from(segment.turn).to_radians();
            let curvature = (turn / f64::from(segment.length)) as f32;
            let kind = if curvature.abs() < STRAIGHT_CURVATURE_EPSILON {
                SegmentKind::Straight
            } else {
                SegmentKind::Arc { curvature }
            };
            TrackSegment {
                length: segment.length,
                kind,
                slope,
                slope_rate,
            }
        })
        .collect()
}

/// A present-but-misaligned elevation channel (`vertices ≠ elevations`). Surfaced explicitly — never
/// silently misaligned, never silently flattened. Carries the counts for tests/diagnostics; only a
/// short STABLE code crosses the WASM→JS boundary (engine.rs, `Engine::from_parts`), never these
/// numbers or any English prose.
#[derive(Debug)]
pub struct ElevationMismatch {
    pub vertices: usize,
    pub elevations: usize,
}

// Public entry point of the polyline form. `encoded_elevation` is the OPTIONAL channel (one varint per
// polyline vertex, Mode-1 positional). The optionality AND the validity decision are made by
// `elevations_of`, once. Downstream there is no "no elevation" case and no length check — the flat road
// falls out of the arithmetic (Δe = 0 ⇒ slope = 0), not a branch.
pub fn encoded_to_segments(
    encoded: &str,
    encoded_elevation: Option<&str>,
) -> Result<Vec<TrackSegment>, ElevationMismatch> {
    let latlng = decode(encoded);
    if latlng.len() < 2 {
        return Ok(Vec::new());
    }
    let elevs = elevations_of(
        latlng.len(),
        encoded_elevation.map(decode_elevation).as_deref(),
    )?;
    Ok(points_to_segments(&latlng, elevs))
}

/// The heights of a route's points, one per point. Absent ⇒ a LEVEL profile (one 0.0 per point). Present
/// and 1:1 ⇒ as given. Present but mismatched ⇒ `Err` (a malformed input, surfaced, never flattened). The
/// ONE home of the rule: the polyline's elevation string and the road file's heights both come here.
fn elevations_of(points: usize, heights: Option<&[f32]>) -> Result<Vec<f32>, ElevationMismatch> {
    match heights {
        None => Ok(vec![0.0; points]),
        Some(heights) if heights.len() == points => Ok(heights.to_vec()),
        Some(heights) => Err(ElevationMismatch {
            vertices: points,
            elevations: heights.len(),
        }),
    }
}

/// Stages 1–4a for decoded points: the local map, the coincident points dropped, one segment per edge.
fn points_to_segments(latlng: &[(f64, f64)], elevs: Vec<f32>) -> Vec<TrackSegment> {
    let (xz, elevs) = dedupe(project_enu(latlng), elevs);
    xz_to_segments(&xz, &elevs)
}

impl RouteInput {
    /// The `TrackSegment`s of the route, by its form. `ElevationMismatch`: a polyline whose elevation
    /// string holds another count of values than its points, or points whose heights are not one per
    /// point. The road file's reader refuses both before (`ROUTE_HEIGHT`); the engine checks again.
    pub fn to_segments(&self) -> Result<Vec<TrackSegment>, ElevationMismatch> {
        match self {
            RouteInput::Polyline { encoded, elevation } => {
                encoded_to_segments(encoded, elevation.as_deref())
            }
            RouteInput::Points { points, heights } => {
                if points.len() < 2 {
                    return Ok(Vec::new());
                }
                let elevs = elevations_of(points.len(), heights.as_deref())?;
                Ok(points_to_segments(points, elevs))
            }
            RouteInput::Segments(segments) => Ok(route_segments_to_segments(segments)),
        }
    }
}
