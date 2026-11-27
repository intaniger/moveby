// ── Sky pass — vertex shader ──────────────────────────────────────────────────
//
// sky-cloud.md §1/§2 hook: this pass does NOT project. The buffer carries a static [-1,1]² NDC
// rectangle directly (a_ndc), so this shader is a pass-through — no Camera::project, no camera
// basis, w stays 1.0. v_uv just forwards the NDC corner to the fragment stage, which computes the
// whole cloud shape from it.

precision highp float; // vertex shaders default to highp in GLSL ES 1.00 anyway — explicit for the reader.

attribute vec2 a_ndc; // static per-corner NDC position, uploaded once at construction — never per-frame.

varying vec2 v_uv; // forwarded NDC coordinate; the fragment shader samples the cloud shape from this.

// sky-cloud.md OQ7: z = +1, the far plane. Passes the LEQUAL depth test against the far-cleared sky
// band (WebGL's default clearDepth is 1.0); scenery and text draw AFTER this pass and blend on top,
// so nothing else shares this depth before a blend — no z-fight to guard against.
const float FAR_Z = 1.0;

void main() {
  v_uv = a_ndc;
  gl_Position = vec4(a_ndc, FAR_Z, 1.0);
}
