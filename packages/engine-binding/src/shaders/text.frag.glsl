precision mediump float;

uniform sampler2D u_atlas;   // the gl.ALPHA glyph atlas (1-channel coverage mask), mipmapped — JS-owned
uniform vec4      u_color;   // per-label tint, .a = the label's alpha (lib-world-objects); the atlas's .a IS the coverage
uniform float     u_scaleFar; // far edge of the depth window — the distance-fade reference

varying float v_scale;       // CAMERA_DEPTH / cz — the ÷ divisor
varying float v_uScaled;     // u·scale ∝ u/cz — affine in screen space
varying float v_vScaled;     // v·scale ∝ v/cz — affine
#ifdef LIGHTS
varying vec3 v_viewScaled; // this pixel's place in camera space (right, up, cameraDepth), × scale
#endif

void main() {
  // Perspective-correct atlas (u, v): u·scale and scale ∝ 1/cz are BOTH affine under w = 1, so their ratio
  // is the true UV (the scenery/field ÷scale idiom — the oblique sign's mapping stays artifact-free).
  vec2  uv   = vec2(v_uScaled, v_vScaled) / v_scale;
  // gl.ALPHA coverage; mipmaps (LINEAR_MIPMAP_LINEAR min) AA the receding tail, where a `discard` threshold
  // would instead COLLAPSE thin strokes down the mip chain (the reason this blends, not cuts out — §6).
  float cov  = texture2D(u_atlas, uv).a;
  // Distance-fade: 0 far → 1 near. Retires the tiny unreadable far tail (where the 1px gutters would bleed).
  float fade = smoothstep(u_scaleFar, u_scaleFar * 3.0, v_scale);
  // Straight-alpha OVER, tinted by the per-label uniform (its .a = the placed label's alpha; road
  // labels pass 1.0) — branchless, no discard, no median3.
  gl_FragColor = vec4(u_color.rgb, u_color.a * cov * fade);
#ifdef LIGHTS
  // A lit scene: the label's colour takes the light at this pixel, its coverage does not (light.glsl).
  gl_FragColor.rgb *= lightAt(v_viewScaled / v_scale);
#endif
}
