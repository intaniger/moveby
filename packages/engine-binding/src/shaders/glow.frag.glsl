// Glow pass — FRAGMENT shader. A round, soft spot: full in the middle, 0 at the halo's radius with no hard
// edge (the falloff of light.glsl). The blend is ONE, ONE: it adds to the picture, and writes no alpha.
precision mediump float;

varying vec2 v_corner; // the place in the quad, ±1 at its sides
varying vec3 v_color;

void main() {
  float fall = max(1.0 - dot(v_corner, v_corner), 0.0);
  gl_FragColor = vec4(v_color * (fall * fall), 0.0);
}
