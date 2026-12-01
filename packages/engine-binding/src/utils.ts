// ── Helpers ───────────────────────────────────────────────────────────────────

import { MovebyError } from "./errors";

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
function pixelSize(bitmap: TexImageSource): { width: number; height: number } {
  if ("naturalWidth" in bitmap) return { width: bitmap.naturalWidth, height: bitmap.naturalHeight };
  if ("videoWidth" in bitmap) return { width: bitmap.videoWidth, height: bitmap.videoHeight };
  if ("displayWidth" in bitmap) return { width: bitmap.displayWidth, height: bitmap.displayHeight };
  return { width: bitmap.width, height: bitmap.height };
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

/// Convert one `field_draw_ranges()`/`text_draw_ranges()` `[startVertex, countVertex]` bucket
/// (vertex units, counted in VERTS_PER_QUAD_INDEXED-per-quad currency post-dedupe) to the
/// `[count, offset]` `gl.drawElements` wants (index-entry count, byte offset into the index
/// buffer). Fails loud on a non-quad-aligned bucket — a bug the truncating division would
/// otherwise silently swallow — rather than ever emitting a torn quad.
export function quadRangeToIndexRange(
  startVertex: number,
  countVertex: number,
): { count: number; offset: number } {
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
  return { count: quadCount * 6, offset: quadStart * 6 * 2 };
}

/// Turn off the attribute arrays a program was given. The enabled set is global GL state: an array left on
/// stays on for every program after it. -1 is a slot the GLSL compiler removed, which was never turned on.
export function disableAttributes(gl: WebGLRenderingContext, locations: Record<string, number>): void {
  for (const location of Object.values(locations)) {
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

/// Fetch an atlas by URL and decode it the texture contract's way (Foundations §12: the atlas is
/// not premultiplied, and its texels must reach the GPU as authored): no premultiplication and no
/// colour-space conversion. A fetch or decode fault rejects; the scene layer names it with its own
/// code (decision 102).
export async function decodeAtlas(url: string): Promise<ImageBitmap> {
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`HTTP ${response.status} ${response.statusText}`);
  }
  return await createImageBitmap(await response.blob(), {
    premultiplyAlpha: "none",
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
