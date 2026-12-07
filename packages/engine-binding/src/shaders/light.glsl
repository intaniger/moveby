// ── Light — what a lit fragment shader starts with ────────────────────────────────
//
// light-sources.md. A lit scene puts this file in front of a world pass's fragment shader, after
// `#define LIGHTS N` (N = the lights the program loops over). A world pass is one that draws a surface
// the lights fall on: the road, the ground, the cards, the labels. Its pixel is the surface colour
// times the light at that pixel, and GL clamps the result at 1:
//
//   light  = ambient + Σ colour · reach² · edge²
//   reach  = max(0, 1 − (distance / radius)²)      0 at the radius, with no hard edge (RTR 4e Eq. 5.16, p. 114)
//   edge   = clamp(cos θ · k + m, 0, 1)            θ: the angle from a beam's aim (RTR 4e Eq. 5.18, p. 115)
//
// A lamp sends k = 0 and m = 1, so its edge is 1 everywhere: one path serves both, with no branch.
//
// The maths runs per FRAGMENT, never per vertex: a straight road is one quad, and a lamp in the middle
// of it has no vertex near it.
//
// The position. Each vertex sends its place in CAMERA space — metres right, up and ahead of the eye —
// times the perspective scale, and the fragment divides by the scale. Every pass keeps w = 1, so a
// plain varying would not interpolate a position correctly across a deep quad. Camera space keeps the
// numbers small: a world position kilometres along a road loses metres in mediump.
//
// The precision. GLSL ES 1.00 makes no `highp` compulsory in the fragment stage. So this file sets the
// DEFAULT precision to `highp` where the stage has it, and to `mediump` else: everything declared here
// takes it. The pass's own file opens with `precision mediump float;`, which takes the default back for
// the pass's declarations. An unlit compile of that file never sees this one.
//
// The clamp on the distance is load-bearing on a `mediump` device. `mediump` guarantees a range that
// ends at 2^14 (GLSL ES 1.00 §4.5.2). A pixel 200 m from a light of radius 1 m has a squared distance
// of 40 000, past that range. In units of the radius, clamped to 2 on each axis, the largest squared
// distance is 12 — and the reach is 0 there anyway.
//
// The uniforms here live in the FRAGMENT stage only. A uniform that both stages declare must have one
// precision in both, and no headless test compiles GLSL to catch a mismatch. So the vertex stage sends
// what the fragment needs of its own uniforms through a varying: the focal length rides v_viewScaled.

#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif

// The ambient colour of the frame: `ambient_r, ambient_g, ambient_b` of the scene, 1 where the scene
// writes none. It is what a pixel keeps where no light reaches. The fourth part is padding: one
// `uniform4fv` sends the colour.
uniform vec4 u_ambient;

#if LIGHTS > 0
// The lights of the frame, nearest first. One vec4 per light in each array; a slot with no light holds
// zeros, and adds nothing.
uniform vec4 u_lightPlace[LIGHTS]; // xyz: the light in camera space (m), w: 1 / radius
uniform vec4 u_lightColor[LIGHTS]; // rgb: the colour, and the brightness with it, w: k
uniform vec4 u_lightAim[LIGHTS];   // xyz: the unit aim in camera space, w: m
#endif

// The light at a pixel whose place in camera space is `view`.
vec3 lightAt(vec3 view) {
  vec3 sum = u_ambient.rgb;
#if LIGHTS > 0
  // A loop of a constant count: every fragment runs it whole, so no branch diverges.
  for (int i = 0; i < LIGHTS; i++) {
    // The way from the light to this pixel, in units of the radius. The clamp keeps a far pixel's
    // square inside mediump; its reach is 0 there.
    vec3 toPixel = clamp((view - u_lightPlace[i].xyz) * u_lightPlace[i].w, -2.0, 2.0);
    float distanceSquared = dot(toPixel, toPixel);
    float reach = max(1.0 - distanceSquared, 0.0);
    // The floor keeps the division finite at the light's own place.
    float cosine = dot(toPixel, u_lightAim[i].xyz) * inversesqrt(max(distanceSquared, 1e-4));
    float edge = clamp(cosine * u_lightColor[i].w + u_lightAim[i].w, 0.0, 1.0);
    sum += u_lightColor[i].rgb * (reach * reach * edge * edge);
  }
#endif
  return sum;
}
