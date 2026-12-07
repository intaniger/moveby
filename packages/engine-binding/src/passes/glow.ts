// passes/glow.ts — the visible halos of the scene's lights (light-sources.md), from shaders/glow.*.glsl. Each
// light with a `glow` above 0 is one quad that faces the camera and ADDS its colour to the picture.
//
// It draws after the cards and before the text. It tests depth, so a hill hides a halo, and writes none. The
// cards write no depth either, so a lamp behind a near tree still shows its halo.

/// <reference path="../glsl.d.ts" />
import type { Engine } from "@repo/wasm-engine";

import VERTEX_SHADER_SRC from "../shaders/glow.vert.glsl";
import FRAGMENT_SHADER_SRC from "../shaders/glow.frag.glsl";

import { buildQuadIndices, createProgram, disableAttributes, VERTS_PER_QUAD_INDEXED } from "../utils";

// Glow stride [ndc_x, ndc_y, scale, corner_x, corner_y, r, g, b] — matches base/consts.rs GLOW_FLOATS_PER_VERTEX.
const FLOAT = Float32Array.BYTES_PER_ELEMENT;
const GLOW_FLOATS_PER_VERTEX = 8;
const STRIDE = GLOW_FLOATS_PER_VERTEX * FLOAT;

export class GlowPass {
  private gl: WebGLRenderingContext;
  private engine: Engine;
  private program: WebGLProgram;
  private buffer: WebGLBuffer;
  private indexBuffer: WebGLBuffer;
  private loc: { a_place: number; a_corner: number; a_color: number };
  /// `loc` as a list, built once for `disableAttributes`: a list made in `draw()` is an allocation per frame.
  private locList: readonly number[];

  /// For a scene with at least one `light()`, and no more of them than one draw can index (the scene checks).
  constructor(gl: WebGLRenderingContext, engine: Engine) {
    this.gl = gl;
    this.engine = engine;
    this.program = createProgram(gl, VERTEX_SHADER_SRC, FRAGMENT_SHADER_SRC);
    this.loc = {
      a_place: gl.getAttribLocation(this.program, "a_place"),
      a_corner: gl.getAttribLocation(this.program, "a_corner"),
      a_color: gl.getAttribLocation(this.program, "a_color"),
    };
    this.locList = Object.values(this.loc);
    gl.useProgram(this.program);
    const bounds = engine.depth_bounds(); // the road's depth space, so a hill hides a halo
    gl.uniform1f(gl.getUniformLocation(this.program, "u_scaleNear"), bounds[0]!);
    gl.uniform1f(gl.getUniformLocation(this.program, "u_scaleFar"), bounds[1]!);

    // Both stores are sized once, for a quad per light.
    this.buffer = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, engine.max_glow_draw_bytes(), gl.DYNAMIC_DRAW);
    this.indexBuffer = gl.createBuffer();
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.indexBuffer);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, buildQuadIndices(engine.light_count()), gl.STATIC_DRAW);
  }

  draw(): void {
    const gl = this.gl;
    // A VIEW over WASM memory: upload it before any further WASM call.
    const view = this.engine.fill_glow_and_view();
    if (view.length === 0) return; // no halo in view
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, view);
    const quads = view.length / GLOW_FLOATS_PER_VERTEX / VERTS_PER_QUAD_INDEXED;

    gl.useProgram(this.program);
    gl.enableVertexAttribArray(this.loc.a_place);
    gl.vertexAttribPointer(this.loc.a_place, 3, gl.FLOAT, false, STRIDE, 0);
    gl.enableVertexAttribArray(this.loc.a_corner);
    gl.vertexAttribPointer(this.loc.a_corner, 2, gl.FLOAT, false, STRIDE, 3 * FLOAT);
    gl.enableVertexAttribArray(this.loc.a_color);
    gl.vertexAttribPointer(this.loc.a_color, 3, gl.FLOAT, false, STRIDE, 5 * FLOAT);

    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE); // add
    gl.depthMask(false);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.indexBuffer);
    gl.drawElements(gl.TRIANGLES, quads * 6, gl.UNSIGNED_SHORT, 0);
    disableAttributes(gl, this.locList);

    // RESTORE. depthMask(true) is load-bearing: the write mask also gates the next frame's depth clear.
    gl.depthMask(true);
    gl.disable(gl.BLEND);
  }
}
