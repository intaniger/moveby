// ── Sky image — vertex shader ─────────────────────────────────────────────────
//
// A screen-space quad: no projection and no camera. The buffer holds the four corners of a unit square,
// uploaded once. `u_rect` places that square on the screen for this frame.

precision highp float;

attribute vec2 a_corner; // (0,0) bottom-left … (1,1) top-right

uniform vec4 u_rect; // the image on screen, in NDC: (left, bottom, right, top)

varying vec2 v_uv;

// The far plane, as the cloud quad. The depth test is off for this draw, so z decides no pixel. It is at
// the far plane so that the quad claims no nearness it does not have: with the test left on, a field sliver
// above the horizon would be in front of it.
const float FAR_Z = 1.0;

void main() {
  // The upload does not flip (no UNPACK_FLIP_Y_WEBGL), so texel row 0 is the image's TOP row: the top
  // corner of the quad reads v = 0.
  v_uv = vec2(a_corner.x, 1.0 - a_corner.y);
  gl_Position = vec4(mix(u_rect.xy, u_rect.zw, a_corner), FAR_Z, 1.0);
}
