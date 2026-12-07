// ── Road pass ───────────────────────────────────────────────────────────────────────────────
// The base road ribbon: the first program + its own VBO. Always built (the road is never optional).
// Drawn FIRST each frame, into the freshly-cleared colour + depth buffers.

/// <reference path="../glsl.d.ts" />
import type { Engine } from "@repo/wasm-engine";

// ── GLSL shader sources ───────────────────────────────────────────────────────
//
// The GLSL lives in ./shaders/*.glsl, raw-imported as strings (bun's `text` loader — bunfig.toml; the
// app runtime loads them the same way). attribute = per-vertex input · uniform = per-draw-call
// constant · varying = vertex→fragment interpolated value. All of them share the SAME depthNdc (one
// Rust depth_bounds source) ⇒ per-pixel depth-test with no drift.
import VERTEX_SHADER_SRC from "../shaders/road.vert.glsl";
import FRAGMENT_SHADER_SRC from "../shaders/road.frag.glsl";

import {
  buildQuadIndices, createProgram, disableAttributes, assertQuadCapacity, VERTS_PER_QUAD_INDEXED,
  type CameraViews, type LightUniforms, type Lighting, lightLocations, litSources, uploadLights,
} from "../utils";
import type { Rgb } from "./backdrop";

// Buffer layout (12 floats/vertex): per-corner WORLD-SPACE [cornerX, cornerY, cornerZ, lateral, half, s]
//                                                   0        1        2        3       4     5
// then per-quad style [pattern, dashOn, dashGap, r, g, b] (indices 6–11, identical on all 4 quad corners).
//                          6        7       8     9 10 11
// stride = 12 floats × 4 bytes = 48 bytes/vertex. The two per-quad vec3s bind 3 components each
// (a_divider at index 6, a_color at index 9) ⇒ 8 attributes, the WebGL-1 MAX_VERTEX_ATTRIBS floor.
// Module-level (not just draw()-local): the constructor also needs it to size the index buffer.
//
// project-in-shader: the shader now does the projection (dot(q, forward) etc — Camera::project's exact
// math, camera.rs), fed by the per-frame camera uniforms below. JS computes no camera math — it only
// forwards Rust's fill_camera()/aspect()/dash_anchor()/camera_depth() opaquely, exactly as it already
// forwarded opaque pre-projected vertices before this RFC.
const FLOAT = 4; // bytes per f32
const FLOATS_PER_VERTEX = 12; // MUST match Rust consts.rs (hand-synced stride, the DASH-const twin idiom)
const STRIDE = FLOATS_PER_VERTEX * FLOAT; // 48 bytes per vertex

/// The road's codes: the lane spans, the road quads of one frame, and the asphalt colour.
export const ROAD_ERRORS = {
  LANE_COUNT: "A lane span's lane count must be from 1 to 8.",
  LANE_BOUNDS: "A lane span has a bad range: 0 ≤ start < end ≤ track length.",
  LANE_OVERLAP: "Two lane spans overlap.",
  LANE_TAPER: "Two changes of road width are closer than the 30 m taper.",
  LANE_DASH: "A dashed divider needs dashOn and dashGap above 0.",
  LANE_COLOR: "A divider colour needs each part from 0 to 1.",
  ROAD_CAPACITY: "The track has more road quads in one frame than one draw can index.",
  ROAD_ASPHALT: "The asphalt colour needs three parts, each from 0 to 1.",
} as const;

/// Point one attribute at its field of the interleaved vertex, and turn it on. A module function, not a closure
/// of `draw`: a closure is a new object on every frame (frame-static-memory).
function bindFloat(gl: WebGLRenderingContext, loc: number, size: number, fieldIndex: number): void {
  if (loc < 0) return; // attribute was optimised away by the GLSL compiler — skip
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(
    loc, // which attribute slot
    size, // components per attribute: 1 for the per-corner floats, 3 for the two vec3 style attrs
    gl.FLOAT, // data type
    false, // don't normalise
    STRIDE, // bytes from one vertex to the next
    fieldIndex * FLOAT, // byte offset of this field within one vertex
  );
}

export class RoadPass {
  private gl: WebGLRenderingContext;
  private engine: Engine;
  private program: WebGLProgram;
  private vertexBuffer: WebGLBuffer;
  // quad-index-buffer RFC: the static [0,1,2,0,2,3]-per-quad index pattern, uploaded ONCE
  // (STATIC_DRAW) at construction — never re-uploaded, unlike vertexBuffer's per-frame refill.
  private indexBuffer: WebGLBuffer;

  // Attribute locations: integer "slots" that map attribute names to positions in our packed vertex array
  // (12 floats per vertex, see consts.rs). The 6 PER-CORNER floats are individual `attribute float`s; the 6
  // PER-QUAD divider-style floats pack into two vec3 attributes (a_divider + a_color) ⇒ 8 attributes, the
  // WebGL-1 MAX_VERTEX_ATTRIBS baseline floor.
  private loc: {
    a_cornerX: number;
    a_cornerY: number;
    a_cornerZ: number;
    a_lateral: number;
    a_half: number;
    a_s: number;
    a_divider: number;
    a_color: number;
  };

  /// The attribute locations of `loc`, as a list built once: `disableAttributes` takes a list, and a list
  /// made in `draw` would be a new array each frame.
  private locList: readonly number[];

  // Uniform locations. u_scaleNear/u_scaleFar (depth-map bounds) and u_cameraDepth are STATIC for this
  // engine, and u_asphalt is STATIC for this scene — set once in the constructor.
  // u_camPos/u_camForward/u_aspect/u_dashAnchor are PER-FRAME (the camera moves every frame) — set in draw().
  private uni: {
    u_scaleNear: WebGLUniformLocation | null;
    u_scaleFar: WebGLUniformLocation | null;
    u_camPos: WebGLUniformLocation | null;
    u_camForward: WebGLUniformLocation | null;
    u_aspect: WebGLUniformLocation | null;
    u_cameraDepth: WebGLUniformLocation | null;
    u_dashAnchor: WebGLUniformLocation | null;
    u_asphalt: WebGLUniformLocation | null;
  };
  /// The light uniforms, for a program compiled lit; `null` for an unlit scene, which makes no light call.
  private light: LightUniforms | null;

  /// `lights` is how many lights the program loops over. `null` — left out — is an unlit scene: the
  /// shader files compile as they are.
  constructor(gl: WebGLRenderingContext, engine: Engine, asphalt: Rgb, lights: number | null = null) {
    this.gl = gl;

    // Compile + link our shader pair.
    this.program =
      lights === null
        ? createProgram(gl, VERTEX_SHADER_SRC, FRAGMENT_SHADER_SRC)
        : createProgram(gl, ...litSources(VERTEX_SHADER_SRC, FRAGMENT_SHADER_SRC, lights));
    this.light = lights === null ? null : lightLocations(gl, this.program);

    // Create a buffer object on the GPU. This is just a reservation;
    // actual data is uploaded each frame via gl.bufferData.
    this.vertexBuffer = gl.createBuffer()!;

    // Look up attribute locations once at init time (cheap lookup, save result).
    // getAttribLocation returns -1 if the name doesn't exist / was optimised away.
    this.loc = {
      a_cornerX: gl.getAttribLocation(this.program, "a_cornerX"),
      a_cornerY: gl.getAttribLocation(this.program, "a_cornerY"),
      a_cornerZ: gl.getAttribLocation(this.program, "a_cornerZ"),
      a_lateral: gl.getAttribLocation(this.program, "a_lateral"),
      a_half: gl.getAttribLocation(this.program, "a_half"),
      a_s: gl.getAttribLocation(this.program, "a_s"),
      a_divider: gl.getAttribLocation(this.program, "a_divider"),
      a_color: gl.getAttribLocation(this.program, "a_color"),
    };
    this.locList = Object.values(this.loc);
    this.uni = {
      u_scaleNear: gl.getUniformLocation(this.program, "u_scaleNear"),
      u_scaleFar: gl.getUniformLocation(this.program, "u_scaleFar"),
      u_camPos: gl.getUniformLocation(this.program, "u_camPos"),
      u_camForward: gl.getUniformLocation(this.program, "u_camForward"),
      u_aspect: gl.getUniformLocation(this.program, "u_aspect"),
      u_cameraDepth: gl.getUniformLocation(this.program, "u_cameraDepth"),
      u_dashAnchor: gl.getUniformLocation(this.program, "u_dashAnchor"),
      u_asphalt: gl.getUniformLocation(this.program, "u_asphalt"),
    };

    // One-time GPU setup — we now have BOTH the program and the engine (bound for this renderer's life):
    this.engine = engine;
    gl.useProgram(this.program); // the uniforms below bind to the active program
    const bounds = engine.depth_bounds(); // exactly [SCALE_NEAR, SCALE_FAR] from Rust; static, persists on the program
    gl.uniform1f(this.uni.u_scaleNear, bounds[0]!);
    gl.uniform1f(this.uni.u_scaleFar, bounds[1]!);
    // u_cameraDepth is a Rust CONST (consts::CAMERA_DEPTH) — static like the depth bounds, so it is read
    // ONCE here rather than every frame (OQ4, project-in-shader.md: sent as a uniform, not a GLSL literal,
    // so a FOV change in Rust can't silently desync from a hardcoded shader constant).
    gl.uniform1f(this.uni.u_cameraDepth, engine.camera_depth());
    // The page's road colour, road({ asphalt }), which createScene has checked. Fixed for the life of the
    // scene, so no frame sets it again.
    gl.uniform3f(this.uni.u_asphalt, asphalt[0], asphalt[1], asphalt[2]);
    // Size the GL vertex store to THIS engine's worst-case window, ONCE, with null data; each frame then
    // bufferSubData a sized sub-range into it — no per-frame bufferData realloc. max_draw_bytes() already
    // reflects the deduped 4-verts/quad size (Rust Phase 1 sized max_floats off VERTS_PER_QUAD_INDEXED).
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vertexBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, engine.max_draw_bytes(), gl.DYNAMIC_DRAW);

    // quad-index-buffer Phase 2: the index buffer, sized to this engine's worst-case quad count and
    // uploaded once (STATIC_DRAW). The road's worst case IS its densest VIEW_DISTANCE window
    // (`max_window_quads`), so this guard is exact: it fires only when one window of this track holds
    // more quads than one draw can index — a lane-span density no authored track has, but a file can
    // carry (every span boundary plants a vertex), and a wrapped index draws garbage, not an error.
    const maxQuads =
      engine.max_draw_bytes() / 4 / FLOATS_PER_VERTEX / VERTS_PER_QUAD_INDEXED;
    assertQuadCapacity("road", maxQuads, "ROAD_CAPACITY", ROAD_ERRORS.ROAD_CAPACITY);
    this.indexBuffer = gl.createBuffer()!;
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.indexBuffer);
    gl.bufferData(
      gl.ELEMENT_ARRAY_BUFFER,
      buildQuadIndices(maxQuads),
      gl.STATIC_DRAW,
    );
  }

  /// `lights` is the frame's light, for a lit scene: the scene filled it for this frame.
  draw(camera: CameraViews, lights: Lighting | null = null): void {
    const gl = this.gl;
    const engine = this.engine;

    // Activate our shader program for all subsequent draw calls.
    gl.useProgram(this.program);
    if (this.light && lights) uploadLights(gl, this.light, lights);

    // Depth-map bounds (uniforms) and the GL store were set up ONCE in the constructor — both are static
    // for this engine, so there is no per-frame marshalling or realloc here.

    // ── Upload vertex data from WASM (Layer-2 zero-copy) ────────────────────
    //
    // The store was sized ONCE in the constructor (bufferData, null data); each frame writes in place via
    // bufferSubData — no per-frame bufferData realloc (inskru gl.js). DYNAMIC_DRAW hinted frequent respec.
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vertexBuffer);
    // engine.fill_and_view() refills the engine's REUSED vertex buffer and returns a Float32Array
    // that is a zero-copy VIEW directly over WASM memory — no fresh typed array copied out per frame
    // (that copy was the ExternalPointerTable garbage Layer 2 removes). The view aliases WASM memory,
    // so it MUST be consumed before any further WASM call (a memory grow would detach it): we upload
    // it on the very next line, with no WASM call in between, then never touch it again.
    const view = engine.fill_and_view();
    const floatCount = view.length; // total f32s uploaded this frame (vertices × FLOATS_PER_VERTEX)
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, view);

    // ── Describe the vertex layout to WebGL ─────────────────────────────────
    // (layout comment moved to the module-level FLOATS_PER_VERTEX/STRIDE consts above)

    bindFloat(gl, this.loc.a_cornerX, 1, 0);
    bindFloat(gl, this.loc.a_cornerY, 1, 1);
    bindFloat(gl, this.loc.a_cornerZ, 1, 2);
    bindFloat(gl, this.loc.a_lateral, 1, 3);
    bindFloat(gl, this.loc.a_half, 1, 4);
    bindFloat(gl, this.loc.a_s, 1, 5);
    bindFloat(gl, this.loc.a_divider, 3, 6); // vec3 (pattern, dashOn, dashGap)
    bindFloat(gl, this.loc.a_color, 3, 9); // vec3 (r, g, b)

    // ── Per-frame camera uniforms — Rust builds ONE camera (Engine::fill_camera), JS forwards it
    // opaquely; no camera math runs in JS. The camera is [pos.x,y,z, forward.x,y,z] (6 floats) — NOT 12:
    // `right`/world-`up` are DERIVED in the shader from `forward` (Camera::right(), camera.rs), never sent, so
    // the GLSL mirror can't drift out of orthogonality with a hand-sent copy. The scene filled it once for
    // this frame; `current()` checks that the views still see WebAssembly memory (CameraViews).
    const cam = camera.current();
    gl.uniform3fv(this.uni.u_camPos, cam.position);
    gl.uniform3fv(this.uni.u_camForward, cam.forward);
    // aspect is applied EXACTLY ONCE, here — never baked into the camera (project-in-shader.md).
    gl.uniform1f(this.uni.u_aspect, engine.aspect());
    gl.uniform1f(this.uni.u_dashAnchor, engine.dash_anchor());

    // ── Draw ────────────────────────────────────────────────────────────────
    //
    // quad-index-buffer Phase 2: floatCount / FLOATS_PER_VERTEX is a post-dedupe VERTEX count (4
    // unique corners/quad, not 6) — one more division by VERTS_PER_QUAD_INDEXED gets the quad count.
    // Deriving it (not a fixed constant) handles strips that were culled in Rust because a corner
    // was behind the camera — the buffer is shorter in that case.
    const quadCount = floatCount / FLOATS_PER_VERTEX / VERTS_PER_QUAD_INDEXED;
    // Re-bind every frame: WebGL1 has no VAO, so ELEMENT_ARRAY_BUFFER is global GL state — field,
    // scenery, and text each bind their OWN index buffer here too, so whoever draws last would
    // otherwise win.
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.indexBuffer);
    // quadCount * 6: drawElements' count is an INDEX-entry count (2 triangles = 6 indices/quad),
    // not a vertex count — the index buffer resolves each of those 6 index reads back to one of the
    // quad's 4 unique vertices (buildQuadIndices' [0,1,2,0,2,3] pattern).
    gl.drawElements(gl.TRIANGLES, quadCount * 6, gl.UNSIGNED_SHORT, 0);
    disableAttributes(gl, this.locList);
  }
}
