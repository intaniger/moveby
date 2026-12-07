// Glow pass — VERTEX shader. The visible halo of a light (light-sources.md): a quad that faces the camera,
// projected in Rust (layers/light.rs `emit_glow`), with its colour and its brightness in it.
precision highp float;

attribute vec3 a_place;  // ndc x, ndc y, and the perspective scale (CAMERA_DEPTH / cz)
attribute vec2 a_corner; // ±1 on each axis: the quad's corner
attribute vec3 a_color;  // the light's colour × the brightness of the halo

uniform float u_scaleNear; // = CAMERA_DEPTH / NEAR_PLANE                   → z = -1
uniform float u_scaleFar;  // = CAMERA_DEPTH / (NEAR_PLANE + VIEW_DISTANCE) → z = +1

varying vec2 v_corner;
varying vec3 v_color;

// IDENTICAL to the other passes' depthNdc: a hill hides a halo behind it. MUST match the Rust depth_ndc.
float depthNdc(float scale) {
  return clamp(-1.0 + 2.0 * (u_scaleNear - scale) / (u_scaleNear - u_scaleFar), -1.0, 1.0);
}

void main() {
  gl_Position = vec4(a_place.xy, depthNdc(a_place.z), 1.0);
  // All four corners have one depth, so plain varyings interpolate correctly.
  v_corner = a_corner;
  v_color = a_color;
}
