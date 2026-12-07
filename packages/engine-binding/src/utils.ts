// ── Helpers ───────────────────────────────────────────────────────────────────

import type { Engine } from "@repo/wasm-engine";
import { MovebyError } from "./errors";
import LIGHT_GLSL from "./shaders/light.glsl";

// quad-index-buffer RFC: one quad = 4 UNIQUE corners (BL,BR,TR,TL), drawn via ELEMENT_ARRAY_BUFFER
// + this static index pattern instead of the old 6-record-per-quad duplication. MUST match Rust
// consts.rs's VERTS_PER_QUAD_INDEXED (hand-synced, the DASH-const twin idiom).
export const VERTS_PER_QUAD_INDEXED = 4;

// Uint16 index cap: 65,535 is the largest index value a Uint16Array can hold. Past it, Uint16Array
// silently WRAPS (truncates mod 65536) rather than erroring — corrupted geometry, not a crash. The
// guard's quad cap is that value divided by the 4 corners of a quad, ROUNDED DOWN: the fraction is the
// honest arithmetic (16383.75 quads fit), and a guard that reads `> 16383.75` rejects 16384 — one quad
// more than this conservative line. Shared by every pass whose quad count is NOT bounded (scenery, text
// at construction; road, field per draw — see their callers).
export const UINT16_INDEX_QUAD_CAP = Math.floor(65535 / VERTS_PER_QUAD_INDEXED); // 16383

/// Build the static `[0,1,2,0,2,3]`-per-quad index pattern for `maxQuads` quads — pure static
/// arithmetic, generated once in TS at each pass's construction (no `#[wasm_bindgen]` surface for
/// it; a Rust export would add a JS-callable root for a 4-line loop that costs nothing to redo
/// here). Reused verbatim by all four passes (road/field/scenery/text).
export function buildQuadIndices(maxQuads: number): Uint16Array {
  const idx = new Uint16Array(maxQuads * 6);
  for (let i = 0; i < maxQuads; i++) {
    const v = i * VERTS_PER_QUAD_INDEXED;
    idx.set([v, v + 1, v + 2, v, v + 2, v + 3], i * 6);
  }
  return idx;
}

/// Fail loud at construction if `maxQuads` would overflow the Uint16 index cap — a config that
/// would corrupt rendering never gets the chance to. The caller gives its layer's code and message.
export function assertQuadCapacity(pass: string, maxQuads: number, code: string, message: string): void {
  if (maxQuads > UINT16_INDEX_QUAD_CAP) {
    throw new MovebyError(
      code,
      `${message} (${pass} pass: ${maxQuads} quads exceeds the Uint16 index cap (${UINT16_INDEX_QUAD_CAP}))`,
    );
  }
}

/// The pixel size of an image, in its own pixels: an `<img>` reports its natural size (its CSS size can
/// differ, and a broken or not-yet-loaded image is 0 × 0), a video its media size, a VideoFrame its
/// display size.
export function pixelSize(bitmap: TexImageSource): { width: number; height: number } {
  if ("naturalWidth" in bitmap) return { width: bitmap.naturalWidth, height: bitmap.naturalHeight };
  if ("videoWidth" in bitmap) return { width: bitmap.videoWidth, height: bitmap.videoHeight };
  if ("displayWidth" in bitmap) return { width: bitmap.displayWidth, height: bitmap.displayHeight };
  return { width: bitmap.width, height: bitmap.height };
}

/// An image at a block's own pixel size: the image itself when its size already is the block's,
/// else a canvas of the block's size with the image drawn over the whole of it. `texSubImage2D`
/// takes the source's own width and height (WebGL 1.0, "Texture Upload Width and Height"), so a
/// larger image written as it is would run over the block and over the cells beside it, with no
/// error. The caller refuses an `ImageData` of another size before this: `drawImage` takes none
/// (HTML §4.12.5.1, `CanvasImageSource`), and one of the block's size is written as it is.
/// `imageSmoothingQuality` "high" is a hint; the browser picks the algorithm.
export function scaleToSize(image: TexImageSource, width: number, height: number): TexImageSource {
  const { width: own, height: ownHeight } = pixelSize(image);
  if (own === width && ownHeight === height) return image;
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("the document gave no 2d context for the scale");
  context.imageSmoothingQuality = "high";
  context.drawImage(image as CanvasImageSource, 0, 0, width, height);
  return canvas;
}

const isPowerOfTwo = (n: number) => n > 0 && (n & (n - 1)) === 0;

/// Fail loud when an image cannot be mipmapped in WebGL 1: any size that is not a power of two (and
/// not loaded) makes the texture INCOMPLETE — every sample returns black, and GL raises only an error
/// flag nobody reads. Both mipmapped uploads (the field's REPEAT tile, the text glyph atlas) call this;
/// the grid atlases sample NEAREST with no mips and stay NPOT-legal without it.
export function assertMipmapable(code: string, message: string, what: string, bitmap: TexImageSource): void {
  const { width, height } = pixelSize(bitmap);
  if (!isPowerOfTwo(width) || !isPowerOfTwo(height)) {
    throw new MovebyError(code, `${message} (${what}: ${width} × ${height})`);
  }
}

/// Draw one `field_draw_ranges()`/`text_draw_ranges()` `[startVertex, countVertex]` bucket: convert it (vertex
/// units, counted in VERTS_PER_QUAD_INDEXED-per-quad currency post-dedupe) to what `gl.drawElements` wants (an
/// index-entry count, a byte offset into the index buffer), and draw. Fails loud on a non-quad-aligned
/// bucket — a bug the truncating division would otherwise silently swallow — rather than ever emitting a
/// torn quad. It makes no object: the two numbers go straight into the call (frame-static-memory).
export function drawQuadRange(gl: WebGLRenderingContext, startVertex: number, countVertex: number): void {
  if (
    startVertex % VERTS_PER_QUAD_INDEXED !== 0 ||
    countVertex % VERTS_PER_QUAD_INDEXED !== 0
  ) {
    throw new Error(
      `non-quad-aligned range: start=${startVertex} count=${countVertex}`,
    );
  }
  const quadStart = startVertex / VERTS_PER_QUAD_INDEXED;
  const quadCount = countVertex / VERTS_PER_QUAD_INDEXED;
  gl.drawElements(gl.TRIANGLES, quadCount * 6, gl.UNSIGNED_SHORT, quadStart * 6 * 2);
}

// The camera scratch is `[eye x, y, z, forward x, y, z]` (`Engine.fill_camera`): two parts of three floats.
const CAMERA_PART_FLOATS = 3;
const CAMERA_PART_BYTES = CAMERA_PART_FLOATS * Float32Array.BYTES_PER_ELEMENT;

/// The camera of the frame as two views over the engine's own scratch (`Engine.fill_camera`), for the
/// `u_camPos` and `u_camForward` uniforms of the road, the field and the scenery. The views are made once, and
/// they live as long as the engine does: a frame allocates nothing for the camera (frame-static-memory).
///
/// A view is valid until WebAssembly memory grows. The growth replaces `memory.buffer`, and a view of the old
/// buffer has length 0: `uniform3fv` of it sets nothing, and the uniform keeps the last frame's camera, with
/// no error (PRINCIPLES.md §7). So every pass asks `current()` just before it uploads. It compares the buffer
/// by identity, makes the views again on a change, and allocates nothing otherwise.
///
/// The scene calls `engine.fill_camera()` once per frame, after the frame's position is set, and before the
/// first pass draws.
export class CameraViews {
  /// The eye: `[x, y, z]` of the camera, world space.
  position: Float32Array;
  /// The direction the camera looks along: `[x, y, z]`. The shader derives `right` from it.
  forward: Float32Array;
  private readonly memory: WebAssembly.Memory;
  /// The byte address of the scratch in `memory`: the engine's, and it does not move.
  private readonly address: number;
  /// The buffer that both views are over. Another buffer in `memory` means that memory grew.
  private buffer: ArrayBufferLike;

  constructor(engine: Engine) {
    this.memory = engine.wasm_memory();
    this.address = engine.camera_ptr();
    this.buffer = this.memory.buffer;
    this.position = new Float32Array(this.buffer, this.address, CAMERA_PART_FLOATS);
    this.forward = new Float32Array(this.buffer, this.address + CAMERA_PART_BYTES, CAMERA_PART_FLOATS);
  }

  /// Both views, over the memory as it is now.
  current(): CameraViews {
    if (this.memory.buffer !== this.buffer) {
      this.buffer = this.memory.buffer;
      this.position = new Float32Array(this.buffer, this.address, CAMERA_PART_FLOATS);
      this.forward = new Float32Array(this.buffer, this.address + CAMERA_PART_BYTES, CAMERA_PART_FLOATS);
    }
    return this;
  }
}

// ── Light ───────────────────────────────────────────────────────────────────────
// light-sources.md. A scene that lists `lighting()` compiles its programs LIT: `#define LIGHTS N` in
// front of both sources of each, and light.glsl in front of a world pass's fragment source. A world
// pass draws a surface the lights fall on (the road, the ground, the cards, the labels). A scene
// without `lighting()` compiles each file as it is, so it makes the GL calls it always made.

/// The uniform vectors one light takes in a fragment program (`light.glsl`): its place, its colour and
/// its aim.
export const LIGHT_VECTORS = 3;
/// The uniform vectors a lit program keeps outside the lights: `u_ambient`, and the three a pass may
/// own (the text pass owns three: a sampler, `u_color` and `u_scaleFar`).
const LIGHT_PASS_VECTORS = 4;

/// How many lights the programs of a lit scene loop over: the scene's, the page's `maxLights`, and what
/// the device holds. The device's count is its fragment uniform vectors, at least 16 everywhere
/// (OpenGL ES 2.0), so the weakest device draws 4 lights. A weak device shows fewer far lights than a
/// better one: a refusal would lose more, because a weak device is not the author's fault.
export function lightCount(gl: WebGLRenderingContext, declared: number, maxLights: number): number {
  const vectors = gl.getParameter(gl.MAX_FRAGMENT_UNIFORM_VECTORS) as number;
  return Math.max(0, Math.min(declared, maxLights, Math.floor((vectors - LIGHT_PASS_VECTORS) / LIGHT_VECTORS)));
}

/// The two sources of a lit world program: `#define LIGHTS N` in front of both, and light.glsl in front
/// of the fragment. `lights` is 0 for the ambient colour alone.
export function litSources(vertex: string, fragment: string, lights: number): [string, string] {
  const define = `#define LIGHTS ${lights}\n`;
  return [define + vertex, `${define}${LIGHT_GLSL}${fragment}`];
}

/// The fragment source of a lit sky program: `#define LIGHTS N` in front of the file, and no light.glsl.
/// No light reaches the sky, so its program declares no light array and spends none of their vectors.
export function litSkySource(fragment: string, lights: number): string {
  return `#define LIGHTS ${lights}\n${fragment}`;
}

/// Where a lit world program keeps its light uniforms. Built once, in the pass's constructor.
export interface LightUniforms {
  u_ambient: WebGLUniformLocation | null;
  u_lightPlace: WebGLUniformLocation | null;
  u_lightColor: WebGLUniformLocation | null;
  u_lightAim: WebGLUniformLocation | null;
}

export function lightLocations(gl: WebGLRenderingContext, program: WebGLProgram): LightUniforms {
  return {
    u_ambient: gl.getUniformLocation(program, "u_ambient"),
    u_lightPlace: gl.getUniformLocation(program, "u_lightPlace"),
    u_lightColor: gl.getUniformLocation(program, "u_lightColor"),
    u_lightAim: gl.getUniformLocation(program, "u_lightAim"),
  };
}

/// Send the frame's light to a lit world program. The program must be the one in use. A program compiled
/// for no light declares no light array: there is nothing to send it.
export function uploadLights(gl: WebGLRenderingContext, uniforms: LightUniforms, lights: Lighting): void {
  const views = lights.current();
  gl.uniform4fv(uniforms.u_ambient, views.ambient);
  if (views.count > 0) {
    gl.uniform4fv(uniforms.u_lightPlace, views.place);
    gl.uniform4fv(uniforms.u_lightColor, views.color);
    gl.uniform4fv(uniforms.u_lightAim, views.aim);
  }
}

/// The light of a lit scene: how many lights its programs loop over, and the frame's light as views
/// over the engine's own scratch (`Engine::fill_lights`, the `CameraViews` form). The views are made
/// once and read every frame; they are made again when the engine's memory grows.
///
///   scratch   [ambient r, g, b, 1][sky r, g, b, 1][place 4·L][colour 4·L][aim 4·L]    L = the scene's lights
///   a view    of each list, its first `count` vec4: the nearest lights, as the engine sorted them
export class Lighting {
  /// How many lights the programs of this scene loop over (`#define LIGHTS N`).
  readonly count: number;
  /// The ambient colour of the frame: what a pixel keeps where no light reaches.
  ambient: Float32Array;
  /// The sky colour of the frame: the sky colour, the sky image and the clouds take it.
  sky: Float32Array;
  /// Each light's place in camera space (right, up, ahead, in metres) and `1 / radius`: `u_lightPlace`.
  place: Float32Array;
  /// Each light's colour, and the slope `k` of its edge: `u_lightColor`.
  color: Float32Array;
  /// Each light's aim in camera space, and the offset `m` of its edge: `u_lightAim`.
  aim: Float32Array;
  private readonly memory: WebAssembly.Memory;
  /// The byte address of the scratch in `memory`: the engine's, and it does not move.
  private readonly address: number;
  /// How many lights the scene declares: each list of the scratch holds one vec4 for each.
  private readonly declared: number;
  /// The buffer that the views are over. Another buffer in `memory` means that memory grew.
  private buffer: ArrayBufferLike;

  constructor(engine: Engine, count: number) {
    this.count = count;
    this.memory = engine.wasm_memory();
    this.address = engine.lights_ptr();
    this.declared = engine.light_count();
    this.buffer = this.memory.buffer;
    this.ambient = this.vectors(0, 1);
    this.sky = this.vectors(1, 1);
    this.place = this.list(0);
    this.color = this.list(1);
    this.aim = this.list(2);
  }

  /// The views, over the memory as it is now. The scene calls `engine.fill_lights()` once a frame, before
  /// the first reader; each reader then asks for the views here, as with `CameraViews`.
  current(): Lighting {
    if (this.memory.buffer !== this.buffer) {
      this.buffer = this.memory.buffer;
      this.ambient = this.vectors(0, 1);
      this.sky = this.vectors(1, 1);
      this.place = this.list(0);
      this.color = this.list(1);
      this.aim = this.list(2);
    }
    return this;
  }

  /// A view of `length` vec4 of the scratch, from the vec4 `first`.
  private vectors(first: number, length: number): Float32Array {
    return new Float32Array(this.buffer, this.address + first * 4 * Float32Array.BYTES_PER_ELEMENT, length * 4);
  }

  /// A view of the first `count` vec4 of a light list. The lists follow the two colours.
  private list(index: number): Float32Array {
    return this.vectors(2 + index * this.declared, this.count);
  }
}

/// Turn off the attribute arrays a program was given. The enabled set is global GL state: an array left on
/// stays on for every program after it. -1 is a slot the GLSL compiler removed, which was never turned on.
/// The pass builds `locations` ONCE, in its constructor: a list made here would be a new array each frame.
export function disableAttributes(gl: WebGLRenderingContext, locations: readonly number[]): void {
  for (let i = 0; i < locations.length; i++) {
    const location = locations[i]!;
    if (location >= 0) gl.disableVertexAttribArray(location);
  }
}

export function compileShader(
  gl: WebGLRenderingContext,
  type: number, // gl.VERTEX_SHADER or gl.FRAGMENT_SHADER
  source: string,
): WebGLShader {
  // Ask the GPU driver to allocate a shader object.
  const shader = gl.createShader(type)!;

  // Hand the GLSL source string to the driver.
  gl.shaderSource(shader, source);

  // Compile: the driver translates GLSL → GPU machine code.
  gl.compileShader(shader);

  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    const log = gl.getShaderInfoLog(shader);
    gl.deleteShader(shader);
    throw new Error(`Shader compile error:\n${log}`);
  }

  return shader;
}

/// Upload a JS-owned atlas sheet: straight (non-premult) RGBA + CLAMP_TO_EDGE + NEAREST + no mipmaps —
/// the grid-cell recipe (NPOT-legal, no black-fringe/mip-coverage hazard) shared by every atlas-cell
/// consumer (SceneryPass.setSceneryAtlas, FieldPass.setFieldAtlas — two independent sheets, same recipe).
/// Distinct from a FILE-mode ground tile (FieldPass.setFieldTexture), which is POT/REPEAT/mipmapped instead.
export function uploadGridAtlas(
  gl: WebGLRenderingContext,
  bitmap: TexImageSource,
): WebGLTexture {
  const tex = gl.createTexture();
  if (!tex) throw new Error("createTexture failed");
  gl.bindTexture(gl.TEXTURE_2D, tex);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, bitmap);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
  return tex;
}

/// Fetch an image by URL and decode it with no colour-space conversion: its texels must reach the GPU as
/// authored. The caller says whether the decode premultiplies: `"none"` for an atlas (Foundations §12: its
/// blend is straight alpha), `"premultiply"` for the sky image, which is filtered LINEAR. A fetch or decode
/// fault rejects; the scene layer names it with its own code (decision 102).
export async function decodeImage(url: string, premultiplyAlpha: PremultiplyAlpha): Promise<ImageBitmap> {
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`HTTP ${response.status} ${response.statusText}`);
  }
  return await createImageBitmap(await response.blob(), {
    premultiplyAlpha,
    colorSpaceConversion: "none",
  });
}

export function createProgram(
  gl: WebGLRenderingContext,
  vsSource: string,
  fsSource: string,
): WebGLProgram {
  const vs = compileShader(gl, gl.VERTEX_SHADER, vsSource);
  const fs = compileShader(gl, gl.FRAGMENT_SHADER, fsSource);

  // A "program" links a vertex shader + fragment shader into one GPU pipeline.
  const prog = gl.createProgram()!;
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);

  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    throw new Error(`Program link error:\n${gl.getProgramInfoLog(prog)}`);
  }

  // Individual shaders are no longer needed once linked.
  gl.deleteShader(vs);
  gl.deleteShader(fs);

  return prog;
}
