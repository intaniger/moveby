// ── Inputs from our vertex buffer (12 floats per vertex, see consts.rs) ──────
//
// project-in-shader: projection now runs HERE. Rust emits absolute WORLD-SPACE corners; this shader
// does the camera dot-products — the EXACT math of Rust's Camera::project (camera.rs), only relocated
// CPU → GPU — then derives gl_Position.z from the resulting scale, so the GPU can still depth-test
// (per-pixel nearest-wins) instead of relying on draw order. w stays 1.0.
//
// The 6 PER-CORNER floats are individual `attribute float`s; the 6 PER-QUAD divider-style floats pack into
// TWO vec3 attributes (a_divider + a_color), so the total is 8 attributes — the WebGL-1 MAX_VERTEX_ATTRIBS
// baseline floor (9 individual floats would exceed it). The vec3 grouping is deliberate, forced by that floor.

precision highp float; // vertex shaders default to highp in GLSL ES 1.00 anyway — explicit for the reader
                       // (mediump would visibly wobble the projection at depth; project-in-shader.md).

attribute float a_cornerX;   // world-space X of this quad corner
attribute float a_cornerY;   // world-space Y (elevation) of this quad corner — 0 on a flat road
attribute float a_cornerZ;   // world-space Z of this quad corner
attribute float a_lateral;   // signed metres from the centreline (sign · half_width at this corner), RAW
attribute float a_half;      // road half-width here (m) — per-vertex (varies along a lane taper)
attribute float a_s;         // road-SURFACE arc-length (m) at this corner, RAW — drives the dash
attribute vec3  a_divider;   // PER-QUAD: (pattern 0=Dashed/1=Solid/2=Double, dashOn m, dashGap m)
attribute vec3  a_color;     // PER-QUAD: divider colour, RGB 0..1

// Camera — Rust builds ONE camera per frame (Engine::fill_camera) and forwards it opaquely; JS computes
// no camera math, exactly as it forwarded opaque pre-projected vertices before this RFC.
uniform vec3  u_camPos;      // camera eye, world-space (Camera::pos, camera.rs)
uniform vec3  u_camForward;  // unit look direction (Camera::forward)
uniform float u_aspect;      // canvasW / canvasH (Engine::set_aspect) — divides ndc_x ONLY, applied here
                             // exactly once (never folded into u_camPos/u_camForward)
uniform float u_cameraDepth; // focal, Rust consts::CAMERA_DEPTH (1/tan 75°) — no GLSL literal
uniform float u_dashAnchor;  // per-frame dash anchor, Engine::dash_anchor()

// Depth-map bounds — fed from Rust via Engine::depth_bounds() (single source with the Rust
// depth_ndc, so no constant drifts between GLSL and Rust). See depth-test.md.
uniform float u_scaleNear; // = CAMERA_DEPTH / NEAR_PLANE                   → nearest, z = -1
uniform float u_scaleFar;  // = CAMERA_DEPTH / (NEAR_PLANE + VIEW_DISTANCE) → farthest, z = +1

// ── Outputs to the fragment shader ───────────────────────────────────────
varying float v_sScaled;       // ÷ v_scale → perspective-correct surface arc-length (the dash)
varying float v_lateralScaled; // ÷ v_scale → perspective-correct signed lateral L (the lane dividers)
varying float v_scale;         // perspective scale for correct stripe width at any depth
varying float v_half;          // road half-width here (m) — for the edge-vs-interior divider test
varying float v_pattern;       // PER-QUAD divider pattern code (0=Dashed, 1=Solid, 2=Double)
varying float v_dashOn;        // PER-QUAD dash painted length (m) — the per-span dash ruler
varying float v_dashGap;       // PER-QUAD dash gap length (m); period = v_dashOn + v_dashGap
varying vec3  v_color;         // PER-QUAD divider colour (RGB 0..1)
#ifdef LIGHTS
varying vec3 v_viewScaled;     // this vertex's place in camera space (right, up, cameraDepth), × scale
#endif

// Map perspective scale (CAMERA_DEPTH / cz) → NDC depth z ∈ [-1, 1]. Linear in scale, so with
// w = 1 it is the EXACT perspective depth (scale ∝ 1/cz is screen-linear, and a linear map
// commutes with the GPU's screen-linear interpolation). MUST stay identical to the Rust
// depth_ndc in consts.rs. clamp() is the branchless far-plane-clip backstop (no if/else).
float depthNdc(float scale) {
  return clamp(-1.0 + 2.0 * (u_scaleNear - scale) / (u_scaleNear - u_scaleFar), -1.0, 1.0);
}

// Project a world-space corner into (ndc_x, ndc_y), outing the depth `cz` and perspective `scale` —
// a line-for-line mirror of Rust's Camera::project (camera.rs), only relocated CPU → GPU:
//   right = (forward.z, 0, −forward.x)   — Camera::right(): DERIVED from forward, never stored, so this
//                                           mirror can't drift out of orthogonality with a hand-sent copy
//   ray   = corner − camPos
//   cx    = dot(ray, right)              cy = ray.y (world-up is the constant (0,1,0), never dotted)
//   cz    = dot(ray, forward)            — true depth along the look direction
//   scale = cameraDepth / cz             — perspective scale; max()'d so it stays finite past the cull
//   ndc_x = scale · cx / aspect,  ndc_y = scale · cy
vec2 project(vec3 corner, out float cz, out float scale) {
  vec3 right = vec3(u_camForward.z, 0.0, -u_camForward.x);
  vec3 ray = corner - u_camPos;
  cz = dot(ray, u_camForward);
  scale = u_cameraDepth / max(cz, 1e-4); // matches Rust's CULL_MIN_CZ; keeps scale finite past the cull
  return vec2(scale * dot(ray, right) / u_aspect, scale * ray.y);
}

void main() {
  vec3 corner = vec3(a_cornerX, a_cornerY, a_cornerZ);
  float cz, scale;
  vec2 ndc = project(corner, cz, scale);

  // Per-vertex behind-camera cull — the shader-side equivalent of Rust's old per-quad `projects!`→
  // continue (camera.rs CULL_MIN_CZ). Branchless (no if/else — feedback_shader_branching.md): push the
  // vertex off-screen so the GPU clips the triangle instead of drawing it. In practice this never fires:
  // the window starts NEAR_PLANE (0.25 m) ahead of the player, so every corner has cz ≳ 0.25 ≫ 1e-4 — the
  // guard only matters at the far tail of a sharp curve (project-in-shader.md § Edge cases).
  float visible = step(1e-4, cz);
  ndc = mix(vec2(2.0, 2.0), ndc, visible);

  gl_Position = vec4(ndc, depthNdc(scale), 1.0); // w=1 → affine varyings → divider isoline fix intact

  v_sScaled       = (a_s - u_dashAnchor) * scale;
  v_lateralScaled = a_lateral * scale;
  v_scale         = scale;
  v_half          = a_half;
  v_pattern       = a_divider.x;
  v_dashOn        = a_divider.y;
  v_dashGap       = a_divider.z;
  v_color         = a_color;

#ifdef LIGHTS
  // The place the light is computed for (light.glsl): camera space × scale. `project()` found the
  // same right and ray; they are spelled again here, so an unlit compile of this file stays as it is.
  vec3 right = vec3(u_camForward.z, 0.0, -u_camForward.x);
  vec3 ray = corner - u_camPos;
  v_viewScaled = vec3(scale * dot(ray, right), scale * ray.y, u_cameraDepth);
#endif
}
