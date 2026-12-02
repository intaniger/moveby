// ── Backdrop (decision 32) ────────────────────────────────────────────────────────────────────
// The two colours behind the scene. Not geometry and no shader: two clears, at two places in the frame.
//
//   clearToGround  first of all: the whole canvas takes the ground colour (and depth is cleared)
//   fillSky        after the road and field: everything above the horizon row takes the sky colour
//
// So a pixel that the road and field miss reads as ground below the horizon and as sky above it. This is a
// backstop the field cannot give itself: its depth is capped, and its outer edge folds on the inside of a
// sharp bend, which leaves thin slivers between strips and grass above the road's far line.

export type Rgb = readonly [number, number, number];

export class BackdropPass {
  private gl: WebGLRenderingContext;
  private ground: Rgb;
  private sky: Rgb;

  constructor(gl: WebGLRenderingContext, ground: Rgb, sky: Rgb) {
    this.gl = gl;
    this.ground = ground;
    this.sky = sky;
  }

  /// Clear colour and depth in one call, the colour to the ground.
  clearToGround(): void {
    const gl = this.gl;
    const ground = this.ground;
    // Each part by index, not spread: `...ground` makes an array and boxes its numbers on every frame.
    gl.clearColor(ground[0], ground[1], ground[2], 1.0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  }

  /// A scissored clear of the band above `horizonRow` (rows count from the bottom). Colour only: depth
  /// survives, so a sprite behind a crest is still hidden. A horizon at the top of the canvas leaves a
  /// band of no height, and nothing is done.
  fillSky(horizonRow: number, width: number, height: number): void {
    const gl = this.gl;
    if (horizonRow >= height) return;
    const sky = this.sky;
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(0, horizonRow, width, height - horizonRow);
    gl.clearColor(sky[0], sky[1], sky[2], 1.0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.disable(gl.SCISSOR_TEST);
  }
}
