precision mediump float;

attribute float a_ndcX; // screen X in [-1,1]
attribute float a_ndcY; // screen Y in [-1,1]
attribute float a_scale; // CAMERA_DEPTH / cz — perspective scale AND the ÷ divisor in the fragment
attribute float a_uScaled; // atlas u · scale ∝ u/cz — affine in screen space
attribute float a_vScaled; // atlas v · scale ∝ v/cz — affine

uniform float u_scaleNear; // = CAMERA_DEPTH / NEAR_PLANE                   → z = -1
uniform float u_scaleFar; // = CAMERA_DEPTH / (NEAR_PLANE + VIEW_DISTANCE) → z = +1

varying float v_scale;
varying float v_uScaled;
varying float v_vScaled;

// `precision mediump float;` (line 1) is REQUIRED — the one divergence from the scenery.vert twin: text's
// FRAGMENT reads `u_scaleFar` for the distance-fade, and a uniform shared across stages must MATCH precision.
// The fragment declares mediump (it has no default float precision); the vertex defaults to highp, so without
// the line `u_scaleFar` is highp-in-vertex / mediump-in-fragment → the link error "Precisions of uniform
// 'u_scaleFar' differ between VERTEX and FRAGMENT shaders". scenery's fragment never reads u_scaleFar (it only
// samples the atlas), so scenery.vert stays highp-default — hence this twin diverges by exactly that line.
// (mediump depthNdc is safe: text is a lifted billboard, never coplanar with the highp road it depth-tests
// against, so the ~mediump epsilon can't z-fight.) IDENTICAL otherwise to scenery/road depthNdc — same
// uniforms ⇒ road-anchored glyphs depth-test per-pixel against the road; MUST match the Rust depth_ndc.
float depthNdc(float scale) {
  return clamp(-1.0 + 2.0 * (u_scaleNear - scale) / (u_scaleNear - u_scaleFar), -1.0, 1.0);
}

void main() {
  // w = 1 (already projected in Rust): keeps the UV varyings affine and the depth exact.
  gl_Position = vec4(a_ndcX, a_ndcY, depthNdc(a_scale), 1.0);
  v_scale = a_scale;
  v_uScaled = a_uScaled;
  v_vScaled = a_vScaled;
}
