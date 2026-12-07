// ── Sky pass (sky-cloud.md) ───────────────────────────────────────────────────
// A screen-space analytic cloud above the horizon, blended over what is there: the sky colour, or the sky
// image, when the scene lists backdrop(). No atlas — the shape is procedural GLSL. Drawn AFTER the
// backdrop's sky fill and sky image and BEFORE scenery, so scenery/text still land on top of it.
//
// This pass does NOT project (sky-cloud.md §1/§2 hook): the vertex buffer carries a static [-1,1]² NDC
// quad, uploaded ONCE at construction (STATIC_DRAW) — unlike road/field/scenery's per-frame refill.

/// <reference path="../glsl.d.ts" />
import type { Engine } from "@repo/wasm-engine";

import VERTEX_SHADER_SRC from "../shaders/sky.vert.glsl";
import FRAGMENT_SHADER_SRC from "../shaders/sky.frag.glsl";

import { buildQuadIndices, createProgram, disableAttributes, type Lighting, litSkySource } from "../utils";

const FLOAT = 4;
const FLOATS_PER_VERTEX = 2; // a_ndc: (x, y) only — no per-corner style data, unlike road/scenery
const STRIDE = FLOATS_PER_VERTEX * FLOAT;

// The static full-screen quad, in the SAME winding buildQuadIndices' [0,1,2,0,2,3] pattern expects
// (BL, BR, TR, TL — the road/scenery convention).
const QUAD_NDC = new Float32Array([-1, -1, 1, -1, 1, 1, -1, 1]);

export class SkyPass {
  private gl: WebGLRenderingContext;
  private program: WebGLProgram;
  private vertexBuffer: WebGLBuffer;
  private indexBuffer: WebGLBuffer;
  private loc: { a_ndc: number };
  /// The attribute locations of `loc`, as a list built once: `disableAttributes` takes a list, and a list
  /// made in `draw` would be a new array each frame.
  private locList: readonly number[];
  private uni: {
    u_aspect: WebGLUniformLocation | null;
    u_skyOffset: WebGLUniformLocation | null;
  };
  /// The frame's sky colour, for a program compiled lit; `null` for an unlit scene, which makes no light call.
  private uSky: WebGLUniformLocation | null;

  /// `lights` is how many lights the scene's programs loop over. `null` — left out — is an unlit scene:
  /// the shader files compile as they are.
  constructor(gl: WebGLRenderingContext, lights: number | null = null) {
    this.gl = gl;

    this.program =
      lights === null
        ? createProgram(gl, VERTEX_SHADER_SRC, FRAGMENT_SHADER_SRC)
        : createProgram(gl, VERTEX_SHADER_SRC, litSkySource(FRAGMENT_SHADER_SRC, lights));
    this.uSky = lights === null ? null : gl.getUniformLocation(this.program, "u_sky");

    this.loc = { a_ndc: gl.getAttribLocation(this.program, "a_ndc") };
    this.locList = Object.values(this.loc);
    this.uni = {
      u_aspect: gl.getUniformLocation(this.program, "u_aspect"),
      u_skyOffset: gl.getUniformLocation(this.program, "u_skyOffset"),
    };

    // The quad is STATIC — one corner set for the whole page lifetime — so it uploads ONCE here
    // (STATIC_DRAW), unlike road/field/scenery's per-frame bufferSubData refill.
    this.vertexBuffer = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vertexBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, QUAD_NDC, gl.STATIC_DRAW);

    this.indexBuffer = gl.createBuffer()!;
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.indexBuffer);
    gl.bufferData(
      gl.ELEMENT_ARRAY_BUFFER,
      buildQuadIndices(1),
      gl.STATIC_DRAW,
    );
  }

  /// Draw the cloud into the sky band. `groundRows` / `canvasHeight` are the SAME values scene.ts
  /// computed from horizon_ndc_y() for this frame and gave the backdrop — passed in, not recomputed, so
  /// the two cannot drift apart. On a steep climb (groundRows >= canvasHeight, the sky band is
  /// zero-height) this is a no-op, exactly like `BackdropPass.fillSky` — without this guard the cloud
  /// would paint into the below-horizon slivers the field's outer edge folds open on a bend.
  /// `lights` is the frame's light, for a lit scene: the clouds take its sky colour.
  draw(
    engine: Engine,
    groundRows: number,
    canvasWidth: number,
    canvasHeight: number,
    lights: Lighting | null = null,
  ): void {
    const gl = this.gl;
    if (groundRows >= canvasHeight) return;

    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(0, groundRows, canvasWidth, canvasHeight - groundRows);

    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    gl.depthMask(false);

    gl.useProgram(this.program);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vertexBuffer);
    gl.enableVertexAttribArray(this.loc.a_ndc);
    gl.vertexAttribPointer(this.loc.a_ndc, 2, gl.FLOAT, false, STRIDE, 0);

    gl.uniform1f(this.uni.u_aspect, engine.aspect());
    // Camera-yaw parallax (sky-cloud.md Decision 5) — a pure fn of heading, never the wall clock.
    gl.uniform1f(this.uni.u_skyOffset, engine.sky_parallax());
    if (this.uSky && lights) gl.uniform4fv(this.uSky, lights.current().sky);

    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.indexBuffer);
    gl.drawElements(gl.TRIANGLES, 6, gl.UNSIGNED_SHORT, 0);
    disableAttributes(gl, this.locList);

    // Restore — depthMask(true) is load-bearing (gates the next frame's depth clear; see scenery.ts).
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    gl.disable(gl.SCISSOR_TEST);
  }
}
