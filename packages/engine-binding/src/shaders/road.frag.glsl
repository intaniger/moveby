precision mediump float;

varying float v_sScaled; // (s − dash_anchor)·scale ∝ s/cz — affine in screen space
varying float v_lateralScaled; // L·scale, L = signed metres from the centreline ∝ L/cz — affine in screen space
varying float v_scale; // CAMERA_DEPTH / cz — perspective scale (∝ 1/cz)
varying float v_half; // road half-width here (m)
varying float v_pattern; // PER-QUAD divider pattern (0=Dashed, 1=Solid, 2=Double)
varying float v_dashOn; // PER-QUAD dash painted length (m) — the per-span dash ruler
varying float v_dashGap; // PER-QUAD dash gap length (m)
varying vec3 v_color; // PER-QUAD divider colour (RGB 0..1)
#ifdef LIGHTS
varying vec3 v_viewScaled; // this pixel's place in camera space (right, up, cameraDepth), × scale
#endif

// The colour of the road surface (RGB 0..1), one value for the whole road. passes/road.ts sets it once, when
// the pass is made. GL starts a uniform at 0, so a pass that did not set it would draw a black road.
uniform vec3 u_asphalt;

// Lane grid: a boundary every LANE_WIDTH m across the road. DOUBLE_GAP = the offset (m) of each of a Double
// line's two parallel stripes from the boundary (each is the single-line band shifted ±DOUBLE_GAP). Both MUST
// equal the Rust consts.rs values (LANE_WIDTH / DOUBLE_GAP) — duplicated across Rust + GLSL, kept in sync by
// hand (the DASH-const twin idiom). The dash ON/GAP lengths are now PER-SPAN varyings (v_dashOn / v_dashGap),
// not consts, so a Dashed span sets its own cadence (default 3/9 from the Rust decode).
const float LANE_WIDTH = 3.25;
const float DOUBLE_GAP = 0.2;
// Divider band half-width (world m). Shared by `halfBand` (the stripe AA) AND the edge-kill margin
// (DOUBLE_GAP + HALF_BAND_W) — they MUST use the same value: if they drift, a Double line's inner edge-flank
// leaks back in, or the nearest interior stripe gets over-eaten. (Mirrored by the P2 fragment-math test.)
const float HALF_BAND_W = 0.1;

// ── step() / mix() / mod() pattern (no if/else) ───────────────────────────────
//
// step(edge, x) = 0.0 when x < edge, 1.0 when x ≥ edge — branchless boolean.
// mix(a, b, t) = a*(1-t) + b*t — selects between two values with t ∈ {0,1}.
// floor()/mod()/min() are likewise branchless. Combining them avoids warp divergence.

void main() {
  gl_FragColor = vec4(u_asphalt, 1.0); // the asphalt; the divider paints over it at the end

  // Recover surface arc-length AND signed lateral, both perspective-correct: v_sScaled ∝ s/cz,
  // v_lateralScaled ∝ L/cz, and v_scale ∝ 1/cz are ALL affine in screen space, so each ratio is the
  // true value at this pixel — exact on a straight (no naive-interp kink; the dash's proven ÷scale form).
  float s = v_sScaled / v_scale;
  float lat = v_lateralScaled / v_scale; // signed metres from the centreline (− left, + right)

  // Dash phase: paint the first v_dashOn m of each per-span period (v_dashOn + v_dashGap). The Rust anchor
  // subtracted whole DASH_FULL_PERIOD periods to keep `s` small for mediump; a per-span period is the
  // AUTHOR's cadence, so a phase reset at a span boundary is intended (new span, new pattern). Default 3/9.
  float period = v_dashOn + v_dashGap;
  float dashOn = 1.0 - step(v_dashOn, mod(s, period));

  // Branchless PATTERN select (Foundations §7 — no if/else):
  //   isCont   = 1 for Solid(1)/Double(2) ⇒ force the line continuous (override the dash).
  //   isDouble = 1 for Double(2) only      ⇒ swap the single boundary band for two flanking stripes.
  float isCont = step(0.5, v_pattern);
  float isDouble = step(1.5, v_pattern);
  float lineOn = mix(dashOn, 1.0, isCont); // Dashed = the dash; Solid/Double = always on

  // Lane boundary geometry (unchanged): a boundary sits every LANE_WIDTH from the LEFT edge (lat = −half).
  // `dist` = world metres to the nearest boundary; `dist·v_scale` is the SCREEN distance, so the AA band is
  // screen-constant at any depth. `interior` kills the two ROAD EDGES (k=0 at lat=−half, k=laneCount at
  // lat=+half): step(0.1, half − |lat|) = 0 on an edge, 1 strictly inside ⇒ only interior boundaries paint.
  float m = mod(lat + v_half, LANE_WIDTH); // 0 at any boundary (edges included)
  float dist = min(m, LANE_WIDTH - m); // world metres to the nearest boundary
  float halfBand = HALF_BAND_W * v_scale; // stripe outer edge (fixed world width at any depth)
  float coreBand = 0.75 * halfBand; // plateau (full colour) ends here

  // SINGLE stripe (Dashed/Solid): the band centred ON the boundary (dist = 0) — today's stripe.
  float onSingle = 1.0 - smoothstep(coreBand, halfBand, dist * v_scale);
  // DOUBLE stripe: `dist` is FOLDED (symmetric about the boundary), so ONE band at dist = DOUBLE_GAP lights
  // BOTH flanking lines (m = DOUBLE_GAP and m = LANE_WIDTH − DOUBLE_GAP) — exactly two stripes straddling the
  // boundary, the boundary itself unpainted. Kink-free like onSingle (the same dist·v_scale recovery).
  float onDouble = 1.0 - smoothstep(coreBand, halfBand, abs(dist - DOUBLE_GAP) * v_scale);
  float band = mix(onSingle, onDouble, isDouble);

  // Kill the divider near the two ROAD EDGES. The threshold is DOUBLE_GAP + HALF_BAND_W (the band's outer
  // reach) so it clears not just the single band ON an edge boundary but also a Double line's INNER flanking
  // stripe (at edge ∓ DOUBLE_GAP) — without the wider margin a Double span would paint a spurious stripe just
  // inside each edge. For a single band this is a no-op (it never reaches that zone), so Dashed/Solid is unchanged.
  float interior = step(DOUBLE_GAP + HALF_BAND_W, v_half - abs(lat)); // 1 strictly inside, 0 near the edges

  // Paint the divider in its per-span colour; lineOn·band·interior = the coverage (dash × band × not-edge).
  gl_FragColor = mix(gl_FragColor, vec4(v_color, 1.0), lineOn * band * interior);

#ifdef LIGHTS
  // A lit scene: asphalt and divider alike take the light at this pixel (light.glsl, in front of this
  // file). ÷ v_scale turns the scaled place back into metres.
  gl_FragColor.rgb *= lightAt(v_viewScaled / v_scale);
#endif
}
