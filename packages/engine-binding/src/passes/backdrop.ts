// ── Backdrop (decision 32) ────────────────────────────────────────────────────────────────────
// What is behind the scene: a ground colour, a sky colour, and over the sky colour an optional image.
//
//   clearToGround  first of all: the whole canvas takes the ground colour (and depth is cleared)
//   fillSky        after the road and field: everything above the horizon row takes the sky colour
//   drawSkyImage   right after fillSky, only with an image: one screen-space textured quad in the same band
//
// The two colours are clears: no geometry and no shader. The image is the one draw.
//
// So a pixel that the road and field miss reads as ground below the horizon and as sky above it. This is a
// backstop the field cannot give itself: its depth is capped, and its outer edge folds on the inside of a
// sharp bend, which leaves thin slivers between strips and grass above the road's far line.
//
// A lit scene (light-sources.md) scales the two colours on the CPU before each clear: the ground by the
// frame's ambient colour, the sky by the frame's sky colour. The image's program is compiled lit too, and
// scales its texels by the sky colour in the shader.

/// <reference path="../glsl.d.ts" />
import VERTEX_SHADER_SRC from "../shaders/backdrop.vert.glsl";
import FRAGMENT_SHADER_SRC from "../shaders/backdrop.frag.glsl";

import { MovebyError } from "../errors";
import {
  buildQuadIndices, createProgram, disableAttributes, pixelSize, type Lighting, litSkySource,
} from "../utils";

export type Rgb = readonly [number, number, number];

// The unit square of the sky image, in the winding of buildQuadIndices (BL, BR, TR, TL).
const QUAD_CORNERS = new Float32Array([0, 0, 1, 0, 1, 1, 0, 1]);

/// The result of `skyImageRect`: one array for every call, so a frame allocates nothing
/// (frame-static-memory). The caller reads it before the next call.
const RECT = new Float32Array(4);

/// Where the sky image stands, in NDC: `[left, bottom, right, top]`. Its height is `share` of the canvas
/// height, its width follows the image's aspect, and its bottom edge is on `horizonRow` (rows count from
/// the bottom). `parallax` is `Engine::sky_parallax()`: the offset of its centre from the canvas centre, in
/// NDC, the same sign and size as the clouds' offset. No column of the canvas is uncovered while the drawn
/// width is at least `1 + |parallax|` canvas widths.
export function skyImageRect(
  horizonRow: number,
  canvasWidth: number,
  canvasHeight: number,
  imageWidth: number,
  imageHeight: number,
  share: number,
  parallax: number,
): Float32Array {
  const drawnWidth = (share * canvasHeight * imageWidth) / imageHeight; // pixels
  // NDC spans 2 units over the canvas, so half of the width in NDC is `drawnWidth / canvasWidth`.
  const halfWidth = drawnWidth / canvasWidth;
  const bottom = (horizonRow / canvasHeight) * 2 - 1;
  RECT[0] = parallax - halfWidth;
  RECT[1] = bottom;
  RECT[2] = parallax + halfWidth;
  RECT[3] = bottom + share * 2;
  return RECT;
}

/// What the GPU holds for a sky image: made once, when the image is there.
interface SkyImageGl {
  program: WebGLProgram;
  cornerBuffer: WebGLBuffer;
  indexBuffer: WebGLBuffer;
  texture: WebGLTexture;
  a_corner: number;
  /// `a_corner` as a list built once, for `disableAttributes`: a list made in a frame is an allocation.
  locList: readonly number[];
  u_rect: WebGLUniformLocation | null;
  /// The frame's sky colour, for a program compiled lit; `null` for an unlit scene.
  u_sky: WebGLUniformLocation | null;
  width: number;
  height: number;
}

export class BackdropPass {
  private gl: WebGLRenderingContext;
  private ground: Rgb;
  private sky: Rgb;
  private share: number;
  /// Nothing for a sky that is a colour: such a scene makes no program, no buffer and no texture.
  private image: SkyImageGl | null = null;
  /// How many lights the scene's programs loop over; `null` for an unlit scene. The image's program is
  /// compiled when the image arrives, so the pass keeps it from here.
  private lights: number | null;

  constructor(gl: WebGLRenderingContext, ground: Rgb, sky: Rgb, share: number, lights: number | null = null) {
    this.gl = gl;
    this.ground = ground;
    this.sky = sky;
    this.share = share;
    this.lights = lights;
  }

  /// Upload the sky image, premultiplied, with LINEAR filtering, CLAMP_TO_EDGE and no mipmaps (so any size
  /// is legal in WebGL 1), and build the quad that draws it. The scene calls it once. An image above the
  /// device's texture size throws `code` before the upload: GL itself would only raise an error flag.
  setSkyImage(source: TexImageSource, code: string, message: string): void {
    const gl = this.gl;
    const { width, height } = pixelSize(source);
    const limit = gl.getParameter(gl.MAX_TEXTURE_SIZE) as number;
    if (width > limit || height > limit) {
      throw new MovebyError(code, `${message} (sky image: ${width} × ${height}, this device takes up to ${limit})`);
    }

    const texture = gl.createTexture();
    if (!texture) throw new Error("createTexture failed");
    gl.bindTexture(gl.TEXTURE_2D, texture);
    // The flag belongs to the whole context: left on, it would darken every sheet a later layer uploads. The
    // reset runs also when the upload throws (a cross-origin image), because the page keeps the context.
    // The flag does not apply to an ImageBitmap: that one must arrive premultiplied.
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
    try {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
    } finally {
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    }
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);

    const program =
      this.lights === null
        ? createProgram(gl, VERTEX_SHADER_SRC, FRAGMENT_SHADER_SRC)
        : createProgram(gl, VERTEX_SHADER_SRC, litSkySource(FRAGMENT_SHADER_SRC, this.lights));
    gl.useProgram(program);
    gl.uniform1i(gl.getUniformLocation(program, "u_image"), 0); // u_image samples texture unit 0

    const cornerBuffer = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, cornerBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, QUAD_CORNERS, gl.STATIC_DRAW);

    const indexBuffer = gl.createBuffer()!;
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indexBuffer);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, buildQuadIndices(1), gl.STATIC_DRAW);

    const a_corner = gl.getAttribLocation(program, "a_corner");
    this.image = {
      program,
      cornerBuffer,
      indexBuffer,
      texture,
      a_corner,
      locList: [a_corner],
      u_rect: gl.getUniformLocation(program, "u_rect"),
      u_sky: this.lights === null ? null : gl.getUniformLocation(program, "u_sky"),
      width,
      height,
    };
  }

  /// Clear colour and depth in one call, the colour to the ground. A lit scene gives the frame's ambient
  /// colour: each part of the ground scales by it.
  clearToGround(ambient: Float32Array | null = null): void {
    const gl = this.gl;
    const ground = this.ground;
    // Each part by index, not spread: `...ground` makes an array and boxes its numbers on every frame.
    if (ambient) {
      gl.clearColor(ground[0] * ambient[0]!, ground[1] * ambient[1]!, ground[2] * ambient[2]!, 1.0);
    } else {
      gl.clearColor(ground[0], ground[1], ground[2], 1.0);
    }
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  }

  /// A scissored clear of the band above `horizonRow` (rows count from the bottom). Colour only: depth
  /// survives, so a sprite behind a crest is still hidden. A horizon at the top of the canvas leaves a
  /// band of no height, and nothing is done. A lit scene gives the frame's sky colour: the sky scales by it.
  fillSky(horizonRow: number, width: number, height: number, sky: Float32Array | null = null): void {
    const gl = this.gl;
    if (horizonRow >= height) return;
    const colour = this.sky;
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(0, horizonRow, width, height - horizonRow);
    if (sky) {
      gl.clearColor(colour[0] * sky[0]!, colour[1] * sky[1]!, colour[2] * sky[2]!, 1.0);
    } else {
      gl.clearColor(colour[0], colour[1], colour[2], 1.0);
    }
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.disable(gl.SCISSOR_TEST);
  }

  /// Draw the sky image over the sky colour, in the band `fillSky` just cleared. The depth test is OFF, as
  /// a clear ignores it: the field slivers that a sharp bend folds above the horizon wrote depth, and the
  /// image must cover them. Depth writes are off too, so what the road and field wrote survives for scenery
  /// and text. Nothing is done with no image (also a URL image not yet here) or a band of no height.
  /// A lit scene gives the frame's light: the image's colour scales by its sky colour.
  drawSkyImage(horizonRow: number, width: number, height: number, parallax: number, lights: Lighting | null = null): void {
    const gl = this.gl;
    const image = this.image;
    if (!image || horizonRow >= height) return;
    const rect = skyImageRect(horizonRow, width, height, image.width, image.height, this.share, parallax);

    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(0, horizonRow, width, height - horizonRow);
    gl.disable(gl.DEPTH_TEST);
    gl.depthMask(false);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA); // premultiplied-alpha OVER

    gl.useProgram(image.program);
    gl.bindBuffer(gl.ARRAY_BUFFER, image.cornerBuffer);
    gl.enableVertexAttribArray(image.a_corner);
    gl.vertexAttribPointer(image.a_corner, 2, gl.FLOAT, false, 0, 0);
    gl.uniform4fv(image.u_rect, rect);
    if (image.u_sky && lights) gl.uniform4fv(image.u_sky, lights.current().sky);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, image.texture);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, image.indexBuffer);
    gl.drawElements(gl.TRIANGLES, 6, gl.UNSIGNED_SHORT, 0);
    disableAttributes(gl, image.locList);

    // Restore. The depth test was on for the whole frame (scene.ts), and depthMask(true) gates the next
    // frame's depth clear.
    gl.depthMask(true);
    gl.enable(gl.DEPTH_TEST);
    gl.disable(gl.BLEND);
    gl.disable(gl.SCISSOR_TEST);
  }
}
