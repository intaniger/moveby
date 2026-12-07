precision mediump float;

uniform sampler2D u_field; // the bound POT REPEAT ground tile — JS-owned pixels (WASM never sees them)

varying float v_scale;     // CAMERA_DEPTH / cz — the ÷ divisor
varying float v_uScaled;   // u·scale ∝ u/cz — affine in screen space
varying float v_vScaled;   // v·scale ∝ v/cz — affine
#ifdef LIGHTS
varying vec3 v_viewScaled; // this pixel's place in camera space (right, up, cameraDepth), × scale
#endif

void main() {
  // Recover perspective-correct (u, v): u·scale ∝ u/cz and scale ∝ 1/cz are BOTH affine under w = 1,
  // so their ratio is the true UV at this pixel — it FORESHORTENS toward the horizon, exactly the
  // centre-line dash trick (RFC §4). REPEAT (set JS-side) wraps it into the world-anchored tile.
  vec2 uv = vec2(v_uScaled, v_vScaled) / v_scale;
  gl_FragColor = vec4(texture2D(u_field, uv).rgb, 1.0); // opaque ground: alpha 1, no branch, no discard
#ifdef LIGHTS
  // A lit scene: the ground takes the light at this pixel (light.glsl, in front of this file).
  gl_FragColor.rgb *= lightAt(v_viewScaled / v_scale);
#endif
}
