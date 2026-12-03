// ── Sky image — fragment shader ───────────────────────────────────────────────

precision mediump float;

uniform sampler2D u_image; // premultiplied RGBA, so a transparent texel adds no colour to its neighbours

varying vec2 v_uv;

void main() {
  gl_FragColor = texture2D(u_image, v_uv); // premultiplied: the blend is ONE, ONE_MINUS_SRC_ALPHA
}
