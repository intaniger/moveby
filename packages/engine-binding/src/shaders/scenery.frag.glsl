precision mediump float;

uniform sampler2D u_atlas; // the bound RGBA sprite sheet — JS-owned pixels, straight (non-premult) alpha

varying float v_scale;     // CAMERA_DEPTH / cz — the ÷ divisor
varying float v_uScaled;   // u·scale ∝ u/cz — affine in screen space
varying float v_vScaled;   // v·scale ∝ v/cz — affine
#ifdef LIGHTS
varying vec3 v_viewScaled; // this pixel's place in camera space (right, up, cameraDepth), × scale
#endif

void main() {
  // Recover perspective-correct atlas (u, v): u·scale ∝ u/cz and scale ∝ 1/cz are BOTH affine under
  // w = 1, so their ratio is the true UV (OQ7 — the field's ÷scale idiom; degrades to flat when the 4
  // corners sit at equal cz, exact on a bend for a wide gantry).
  vec2 uv = vec2(v_uScaled, v_vScaled) / v_scale;
  gl_FragColor = texture2D(u_atlas, uv); // straight RGBA — no discard, no branch; the BLENDER composites it
#ifdef LIGHTS
  // A lit scene: the card's colour takes the light at this pixel, its coverage does not (light.glsl).
  gl_FragColor.rgb *= lightAt(v_viewScaled / v_scale);
#endif
}
