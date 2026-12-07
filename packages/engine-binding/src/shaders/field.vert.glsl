// project-in-shader: projection now runs HERE (road's twin — kept a DISTINCT file per pass, not
// collapsed: WebGL1 has no #include, and each pass is free to diverge). Rust still resolves every
// cz-DEPENDENT DECISION (the λ outward-extension distance, via Camera::depth — layers/field/mesh.rs
// emit_field_trapezoid) and hands this shader a fully-resolved WORLD-SPACE corner; only the FINAL
// per-vertex projection (dot(q, forward) etc — Camera::project's exact math, camera.rs) moves CPU → GPU.

precision highp float; // vertex shaders default to highp in GLSL ES 1.00 anyway — explicit for the reader
                       // (mediump would visibly wobble the projection at depth; project-in-shader.md).

attribute float a_cornerX; // world-space X of this corner (inner OR outer — λ already resolved in Rust)
attribute float a_cornerY; // world-space Y (elevation) of this corner
attribute float a_cornerZ; // world-space Z of this corner
attribute float a_u;       // lateral / FIELD_TILE_M, RAW (unscaled) — the shader multiplies by its own scale
attribute float a_v;       // (surface_s − tile_anchor) / FIELD_TILE_M, RAW

uniform vec3  u_camPos;      // camera eye, world-space (Camera::pos, camera.rs)
uniform vec3  u_camForward;  // unit look direction (Camera::forward)
uniform float u_aspect;      // canvasW / canvasH — divides ndc_x ONLY, applied here exactly once
uniform float u_cameraDepth; // focal length, Rust consts::CAMERA_DEPTH — no GLSL literal (OQ4)

uniform float u_scaleNear;  // = CAMERA_DEPTH / NEAR_PLANE                   → z = -1
uniform float u_scaleFar;   // = CAMERA_DEPTH / (NEAR_PLANE + VIEW_DISTANCE) → z = +1

varying float v_scale;
varying float v_uScaled;
varying float v_vScaled;
#ifdef LIGHTS
varying vec3 v_viewScaled; // this vertex's place in camera space (right, up, cameraDepth), × scale
#endif

// IDENTICAL to the road's depthNdc — same uniforms ⇒ the field shares the road's depth space exactly,
// so per-pixel depth-testing between road and field is correct. MUST match the Rust depth_ndc.
float depthNdc(float scale) {
  return clamp(-1.0 + 2.0 * (u_scaleNear - scale) / (u_scaleNear - u_scaleFar), -1.0, 1.0);
}

// Line-for-line mirror of Rust's Camera::project (camera.rs) — see road.vert.glsl's project() for the
// full derivation comment; identical here, just re-declared per the twin rule (kept distinct, not shared).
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

  // Per-vertex behind-camera cull (branchless — feedback_shader_branching.md), the shader-side twin of
  // road's — DEFENSE-IN-DEPTH only: Rust's `emit_field_trapezoid` already drops the whole quad when any
  // of its 4 corners is unsafe (a GLSL vertex invocation sees ONE vertex, never its quad's siblings).
  // Field corners are NOT window-guaranteed clear of the camera plane the way road's are (a span
  // can start at s=0, right at the player), which is why the Rust gate exists there; this step() flags
  // the one corner that could still be unsafe, degrading it to a per-vertex vanish rather than a wedge.
  float visible = step(1e-4, cz);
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
