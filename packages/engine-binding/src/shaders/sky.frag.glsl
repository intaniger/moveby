// ── Sky pass — fragment shader ────────────────────────────────────────────────
//
// The whole cloud shape lives here (sky-cloud.md §4/§7): a small union of overlapping circular lobes,
// combined with `max` — no `if`/`else` (feedback_shader_branching.md). Blended over what the band
// holds (the sky colour or the sky image of backdrop()) with the standard `over` operator; this shader never writes depth (depthMask(false),
// set by passes/sky.ts).

precision mediump float;

varying vec2 v_uv; // ~[-1,1]², the static NDC quad's interpolated corner.

uniform float u_aspect;    // canvasW / canvasH — corrects a lobe from an oval to a circle on screen.
uniform float u_skyOffset; // camera-yaw parallax offset (Engine::sky_parallax(), sky-cloud.md Decision 5).

#ifdef LIGHTS
// The sky colour of the frame (`sky_r, sky_g, sky_b` of the scene). This sky pass takes that one uniform
// and not light.glsl: no light reaches the sky, so it spends none of the light's uniform vectors.
uniform vec4 u_sky;
#endif

// ── Tunable constants (2026-08-03 tuning pass) ────────────────────────────────────────────────────
// A BIGGER CLOUD_OPACITY makes clouds more solid; a SMALLER one makes them wispier.
const float CLOUD_OPACITY = 0.85;
const vec3 CLOUD_WHITE = vec3(1.0, 1.0, 1.0);
// A BIGGER CLOUD_EDGE_FRAC (closer to 1.0) gives a harder, less feathered edge; a SMALLER one gives a
// softer, more spread-out fade. It is the fraction of a lobe's radius that stays fully solid.
const float CLOUD_EDGE_FRAC = 0.7;

// THE READING CORRIDOR — the constraint that actually governs cloud placement below, not just size.
// Road-anchored titles/signage render near screen CENTRE (measured: |x| well under 0.65, y roughly
// 0.3–0.75 in a typical frame) and drift with the camera/horizon, unlike this pass's static NDC quad.
// Rather than track that drift, every lobe center below is kept at |x| ≥ SAFE_X_MIN and y ≥ SAFE_Y_MIN
// — clear of the corridor with margin, and clear even at the worst-case parallax sweep
// (SKY_PARALLAX_STRENGTH, consts.rs, is kept small enough that SAFE_X_MIN minus the max sweep still
// clears the corridor — the two constants are coupled; re-check both if you change either one).
// SAFE_X_MIN/SAFE_Y_MIN are documentation, not shader inputs — the lobe centers below are hand-placed
// to respect them, since GLSL ES 1.00 has no assert to enforce it automatically.
const float SAFE_X_MIN = 0.65;
const float SAFE_Y_MIN = 0.78;

// One soft-edged round lobe: 1.0 at the centre, fading to 0.0 at radius r. `smoothstep`'s edges are
// given ASCENDING (edge0 < edge1) — GLSL ES 1.00 leaves edge0 > edge1 undefined — then inverted
// (1.0 - …) so CLOUD_EDGE_FRAC still reads as "the solid fraction," matching the RFC §4 table's numbers.
float lobe(vec2 p, vec2 c, float r) {
  float d = length((p - c) * vec2(u_aspect, 1.0));
  return 1.0 - smoothstep(r * CLOUD_EDGE_FRAC, r, d);
}

void main() {
  vec2 p = v_uv - vec2(u_skyOffset, 0.0);

  // A few small clouds, tucked into the upper corners — clear of the reading corridor (see above) at
  // every point in the parallax sweep. Hand-picked constants — the exact seed / count / distribution
  // is a tuning spike (sky-cloud.md § Sub-tasks), not asserted here.

  // Cloud 1 (upper-left): x = -0.72 / -0.85, both ≥ SAFE_X_MIN in magnitude.
  float a = lobe(p, vec2(-0.72, 0.85), 0.12);
  a = max(a, lobe(p, vec2(-0.85, 0.80), 0.09));

  // Cloud 2 (upper-right).
  a = max(a, lobe(p, vec2(0.78, 0.87), 0.12));
  a = max(a, lobe(p, vec2(0.90, 0.83), 0.09));

  // Cloud 3 (a smaller third puff, left side, still ≥ SAFE_X_MIN).
  a = max(a, lobe(p, vec2(-0.68, 0.92), 0.08));

  gl_FragColor = vec4(CLOUD_WHITE, a * CLOUD_OPACITY);
#ifdef LIGHTS
  // A lit scene: the clouds take the sky colour. They stay white on a starry night, and dim at a dusk
  // whose sky follows its ambient colour.
  gl_FragColor.rgb *= u_sky.rgb;
#endif
}
