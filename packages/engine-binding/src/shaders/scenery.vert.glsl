// project-in-shader (scenery; road and field project the same way, text is still projected in Rust):
// projection now runs HERE. Rust still resolves the cz-dependent
// DECISIONS (the back-to-front sort key, the far cull — `SceneryLayer::emit`, layers/scenery.rs)
// and hands this shader a fully-resolved WORLD-SPACE billboard corner (built on the ROAD frame — camera-
// independent); only the FINAL per-vertex projection (dot(q, forward) etc — Camera::project's exact
// math) moves CPU → GPU.

precision highp float; // vertex shaders default to highp in GLSL ES 1.00 anyway — explicit for the reader
                       // (mediump would visibly wobble the projection at depth; project-in-shader.md).

attribute float a_cornerX; // world-space X of this billboard corner
attribute float a_cornerY; // world-space Y (elevation) of this billboard corner
attribute float a_cornerZ; // world-space Z of this billboard corner
attribute float a_u;       // atlas u, RAW (unscaled) — the shader multiplies by its own scale
attribute float a_v;       // atlas v, RAW

uniform vec3  u_camPos;      // camera eye, world-space (Camera::pos, camera.rs)
uniform vec3  u_camForward;  // unit look direction (Camera::forward)
uniform float u_aspect;      // canvasW / canvasH — divides ndc_x ONLY, applied here exactly once
uniform float u_cameraDepth; // focal length, Rust consts::CAMERA_DEPTH — no GLSL literal (OQ4)
uniform float u_nearPlane;   // near-clip margin, Rust consts::NEAR_PLANE — the cull threshold below

uniform float u_scaleNear;  // = CAMERA_DEPTH / NEAR_PLANE                   → z = -1
uniform float u_scaleFar;   // = CAMERA_DEPTH / (NEAR_PLANE + VIEW_DISTANCE) → z = +1

varying float v_scale;
varying float v_uScaled;
varying float v_vScaled;
#ifdef LIGHTS
varying vec3 v_viewScaled; // this vertex's place in camera space (right, up, cameraDepth), × scale
#endif

// IDENTICAL to road/field's depthNdc (pre-existing, from depth-test.md, unaffected by this cut-down) —
// same uniforms ⇒ billboards share their depth space exactly, so a sprite depth-tests per-pixel against
// the road and the ground. MUST match the Rust depth_ndc.
float depthNdc(float scale) {
  return clamp(-1.0 + 2.0 * (u_scaleNear - scale) / (u_scaleNear - u_scaleFar), -1.0, 1.0);
}

// Line-for-line mirror of Rust's Camera::project (camera.rs) — the derivation: `right` is DERIVED from
// `forward` (Camera::right(), camera.rs) rather than sent, so it can never drift out of orthogonality;
// `cz = dot(ray, forward)` is the depth-fix math (curved-road.md); `scale = CAMERA_DEPTH / cz` is the
// perspective divisor AND the depth source (depthNdc above).
vec2 project(vec3 corner, out float cz, out float scale) {
  vec3 right = vec3(u_camForward.z, 0.0, -u_camForward.x);
  vec3 ray = corner - u_camPos;
  cz = dot(ray, u_camForward);
  scale = u_cameraDepth / max(cz, 1e-4);
  return vec2(scale * dot(ray, right) / u_aspect, scale * ray.y);
}

void main() {
  vec3 corner = vec3(a_cornerX, a_cornerY, a_cornerZ);
  float cz, scale;
  vec2 ndc = project(corner, cz, scale);

  // Per-vertex near-clip cull (branchless — feedback_shader_branching.md), threshold u_nearPlane (NOT
  // the old 1e-4 CULL_MIN_CZ — that's tuned for the pure behind-camera case and is far too permissive
  // for a billboard whose corner can dip to cz ∈ (0, NEAR_PLANE) without ever going negative, where
  // `scale = CAMERA_DEPTH / cz` still blows up). This is DEFENSE-IN-DEPTH, not the authoritative gate:
  // Rust's `SceneryLayer::emit` already checks all 4 corners together before emitting the card at all
  // (a GLSL vertex invocation only sees ITS OWN vertex, not its quad's siblings, so it structurally
  // cannot express "drop the whole card" — only Rust can). This flags the one corner that's still
  // unsafe, degrading it to a per-vertex vanish rather than a wedge, in case that guarantee is ever
  // violated (feedback_near_clip_cull_needs_per_corner.md).
  float visible = step(u_nearPlane, cz);
  ndc = mix(vec2(2.0, 2.0), ndc, visible);

  gl_Position = vec4(ndc, depthNdc(scale), 1.0); // w=1 → affine UV varyings, exact depth

  v_scale   = scale;
  v_uScaled = a_u * scale;
  v_vScaled = a_v * scale;

#ifdef LIGHTS
  // The place the light is computed for (light.glsl): camera space × scale. `project()` found the
  // same right and ray; they are spelled again here, so an unlit compile of this file stays as it is.
  vec3 right = vec3(u_camForward.z, 0.0, -u_camForward.x);
  vec3 ray = corner - u_camPos;
  v_viewScaled = vec3(scale * dot(ray, right), scale * ray.y, u_cameraDepth);
#endif
}
