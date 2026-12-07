precision mediump float;

uniform sampler2D u_atlas; // the field's OWN atlas — JS-owned, NEAREST/CLAMP/no-mips (v1.2 field-owned atlas)
uniform vec4 u_cellRect;   // [u0, v0, u1, v1] — this ground cell's ½-texel-inset sub-rect (per-draw uniform)

varying float v_scale;     // CAMERA_DEPTH / cz — the ÷ divisor
varying float v_uScaled;   // u·scale ∝ u/cz — affine in screen space
varying float v_vScaled;   // v·scale ∝ v/cz — affine
#ifdef LIGHTS
varying vec3 v_viewScaled; // this pixel's place in camera space (right, up, cameraDepth), × scale
#endif

void main() {
  // Recover the perspective-correct world-tile UV (the dash ÷scale trick — IDENTICAL to field.frag), then
  // fract-TILE it into the atlas sub-rect. An atlas sub-rect can't hardware-REPEAT (WebGL-1 wrap is whole-
  // texture), so the wrap is done in-shader; NEAREST/no-mips (the shared sampler) ⇒ no mip-seam tear at the
  // fract 1→0 jump (scenery-atlas-cells §2, ENGINE_FOUNDATIONS §12). Branchless — a SEPARATE program from
  // the REPEAT-tile field.frag, chosen per bucket, not an in-fragment `if`.
  vec2 worldUV = vec2(v_uScaled, v_vScaled) / v_scale;
  vec2 cellUV  = mix(u_cellRect.xy, u_cellRect.zw, fract(worldUV));
  gl_FragColor = vec4(texture2D(u_atlas, cellUV).rgb, 1.0); // opaque ground: alpha 1, no branch, no discard
#ifdef LIGHTS
  // A lit scene: the ground takes the light at this pixel (light.glsl, in front of this file).
  gl_FragColor.rgb *= lightAt(v_viewScaled / v_scale);
#endif
}
