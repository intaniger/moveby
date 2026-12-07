// The first program of 09-the-first-program.md, from the packed tarball (lib-package Phase 4). Two
// projects in a temp folder: a fresh Vite app, and a plain HTML page with an import map and no
// bundler. Each installs the tarball, runs `npx moveby build` on the guide fixtures, and draws. The
// Chrome check is the measure.ts pattern (scene-wasm-handoff Phase 5): a separate Chrome instance
// over the DevTools protocol, no console error, and the canvas holding non-background pixels at
// three positions. `npm publish --dry-run` closes the gate.
//
// The plain project draws a THIRD page too, `lit.html` (light-sources.md): a scene with a light value,
// drawn through `lighting()`. No headless test compiles GLSL, so this page is the gate for the lit
// shaders: it reads pixels, and `lit: ok` says they hold the numbers the plan gives.
//
//   bun run packages/moveby/scripts/smoke.mts
//
// The Vite install needs the npm registry. Chrome is the one this machine has.
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { deflateSync } from "node:zlib";

const PACKAGE = join(import.meta.dir, "..");
const REPO = join(PACKAGE, "../..");
/// The guide scene, its road, its atlas sheet description, its font, and the font's glyph page.
const FIXTURES = join(PACKAGE, "fixtures");
const VITE_VERSION = "8.4.0";

/// The sprite sheet follows its description: `atlas.json` says a grid of 8 × 8 cells on a 16 px sheet, so
/// the sheet is the 16 × 16 px its grid names — 2 px a cell (asset-image.md: the write refuses a sheet of
/// another pixel size than its grid).
const SHEET_COLS = 8;
const SHEET_PX = 16;

// ── The sprite sheet, generated ────────────────────────────────────────────────

/// The CRC of one PNG chunk (the standard table-based CRC-32, over the chunk type and data).
function crc32(bytes: Uint8Array): number {
  let crc = 0xffffffff;
  for (const byte of bytes) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit++) {
      crc = (crc >>> 1) ^ (0xedb88320 & -(crc & 1));
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

/// One PNG chunk: length, type, data, CRC.
function chunk(type: string, data: Uint8Array): Uint8Array {
  const out = new Uint8Array(12 + data.length);
  const view = new DataView(out.buffer);
  view.setUint32(0, data.length);
  out.set(new TextEncoder().encode(type), 4);
  out.set(data, 8);
  view.setUint32(8 + data.length, crc32(out.subarray(4, 8 + data.length)));
  return out;
}

/// An 8-bit RGBA PNG whose pixel (x, y), from the top left, is `colourAt(x, y)`.
function png(width: number, height: number, colourAt: (x: number, y: number) => number[]): Uint8Array {
  const pixels = new Uint8Array(height * (width * 4 + 1));
  for (let y = 0; y < height; y++) {
    const row = y * (width * 4 + 1);
    pixels[row] = 0; // no filter
    for (let x = 0; x < width; x++) {
      pixels.set(colourAt(x, y), row + 1 + x * 4);
    }
  }
  const header = new Uint8Array(13);
  const view = new DataView(header.buffer);
  view.setUint32(0, width);
  view.setUint32(4, height);
  header.set([8, 6, 0, 0, 0], 8); // 8-bit RGBA, deflate, adaptive, no interlace
  return new Uint8Array([
    ...new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    ...chunk("IHDR", header),
    ...chunk("IDAT", new Uint8Array(deflateSync(pixels))),
    ...chunk("IEND", new Uint8Array()),
  ]);
}

/// The sprite sheet: `cells` × `cells` cells of `cell` pixels, every cell one deterministic colour.
/// Cell 0 — the guide scene's tree — is the strongest green. The sheet is POT-sized, which the text
/// pass needs of its own sheet and the grid atlases accept.
function spritesSheet(cells: number, cell: number): Uint8Array {
  const size = cells * cell;
  return png(size, size, (x, y) => {
    const index = Math.floor(y / cell) * cells + Math.floor(x / cell);
    if (index === 0) return [46, 168, 42, 255]; // the tree: a strong green
    const hue = (index * 37) % 256;
    return [hue, (hue * 3) % 256, (255 - hue) % 256, 255];
  });
}

/// The sky image: one opaque colour that no layer's colour is near, so a pixel that has it came from the
/// image. 4 : 1, wide enough for no edge on the page's 800 × 600 canvas at the default share.
const SKY_TEXEL = [200, 40, 160, 255];

// ── The page both projects draw ────────────────────────────────────────────────

/// The first program, as a module's text. It records what the harness checks (the console's errors
/// and three pixel rows of the canvas) and posts it. The atlas layers take URLs, so the frame drawn
/// after `scene.ready` is the one with the sheets and the sky image in.
function pageModule(run: string): string {
  return `
import { asset, backdrop, createScene, loadTrack, road, scenery, text } from "@i7r.tech/moveby";

const canvas = document.getElementById("canvas");
const problems = [];
console.error = (...args) => problems.push(args.map(String).join(" "));
window.addEventListener("error", (event) => problems.push(event.message));
window.addEventListener("unhandledrejection", (event) => problems.push(String(event.reason)));

const [trackBytes, sceneBytes] = await Promise.all([
  fetch("./track.bin").then((response) => response.arrayBuffer()),
  fetch("./scene.wasm").then((response) => response.arrayBuffer()),
]);
const track = await loadTrack(new Uint8Array(trackBytes), new Uint8Array(sceneBytes), {
  assets: [asset("tree", { cell: 0, width: 6, height: 3 })],
});
const scene = createScene(canvas, track, [
  backdrop({ ground: [0.25, 0.22, 0.16], sky: { image: "./sky.png", color: [0.5, 0.8, 0.95] } }),
  road(),
  scenery({ atlas: "./sprites.png" }),
  text({ atlas: "./glyphs.png" }),
]);
await scene.ready; // a URL sheet: the write needs the sheet

// The pad: a 2 × 2 canvas. Its top row is magenta, its bottom row is cyan.
const pad = document.createElement("canvas");
pad.width = 2;
pad.height = 2;
const pad2d = pad.getContext("2d");
const padPixels = pad2d.createImageData(2, 2);
padPixels.data.set([255, 0, 255, 255, 255, 0, 255, 255]); // the top row: magenta
padPixels.data.set([0, 255, 255, 255, 0, 255, 255, 255], 8); // the bottom row: cyan
pad2d.putImageData(padPixels, 0, 0);

// The whole canvas, in GL rows (0 is the bottom row): the pad's colours, counted, and the lowest
// magenta row and the highest cyan row among them.
const gl = canvas.getContext("webgl");
const counts = () => {
  const all = new Uint8Array(canvas.width * canvas.height * 4);
  gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, all);
  let magenta = 0, cyan = 0, magentaLowestRow = canvas.height, cyanHighestRow = -1;
  for (let i = 0; i < all.length; i += 4) {
    const row = Math.floor(i / 4 / canvas.width);
    const r = all[i], g = all[i + 1], b = all[i + 2];
    if (r === 255 && g === 0 && b === 255) { magenta++; if (row < magentaLowestRow) magentaLowestRow = row; }
    if (r === 0 && g === 255 && b === 255) { cyan++; if (row > cyanHighestRow) cyanHighestRow = row; }
  }
  return { magenta, cyan, magentaLowestRow, cyanHighestRow };
};

scene.draw({ position: 0, time: 0 }); // the tree stands 20 m ahead; the cell is still the sheet's green
const before = counts();
scene.setAssetImage("tree", pad);
scene.draw({ position: 0, time: 0 }); // the same frame: the card now shows the pad
const after = counts();

await fetch("/result", { method: "POST", body: JSON.stringify({ run: "${run}", problems, before, after }) });
`;
}

/// The page's HTML: a canvas and the module.
const pageHtml = (module: string) => `<!doctype html>
<canvas id="canvas" width="800" height="600"></canvas>
<script type="module" src="${module}"></script>
`;

interface PageResult {
  run: string;
  problems: string[];
  /// What the first program posted: the pad's colours counted before and after the write.
  before?: ColourCounts;
  after?: ColourCounts;
  /// What the lit page posted: its named pixels.
  samples?: unknown;
}

/// What the harness accepts from a page: a fault as text, or undefined.
type Accept = (result: PageResult) => string | undefined;

/// One count of the pad's colours on the canvas, with the rows that order them.
interface ColourCounts {
  magenta: number;
  cyan: number;
  magentaLowestRow: number;
  cyanHighestRow: number;
}

/// What the harness accepts from the first program: no console error, none of the pad's colours before
/// the write, at least 100 pixels of each after it, and the pad's top row (magenta) above its bottom row
/// (cyan) on the canvas — in GL rows, where a higher number is higher on the screen.
function accept(result: PageResult): string | undefined {
  if (result.problems.length > 0) return `the console holds: ${result.problems.join("; ")}`;
  const { before, after } = result;
  if (!before || !after) return "the page posted no pad counts";
  if (before.magenta !== 0 || before.cyan !== 0) {
    return `the pad's colours show before the write: ${JSON.stringify(before)}`;
  }
  if (after.magenta < 100 || after.cyan < 100) {
    return `the pad's colours are not on the card after the write: ${JSON.stringify(after)}`;
  }
  if (after.magentaLowestRow <= after.cyanHighestRow) {
    return `the pad's top row is not the top of the card: ${JSON.stringify(after)}`;
  }
  console.log(
    `${result.run}: pad before ${before.magenta}/${before.cyan}, after ${after.magenta}/${after.cyan}, ` +
      `pad top row ${after.magentaLowestRow} above pad bottom row ${after.cyanHighestRow}`,
  );
  return undefined;
}

// ── The lit page ────────────────────────────────────────────────────────────────

/// The scene of the lit page (light-sources.md): an ambient colour of 0.2, a lamp beside the road 6 m
/// ahead of a camera at position 200 — the middle of a 400 m straight, which is ONE quad — a card and a
/// label. A beam 1 m ahead aims down the road and to the right. The page's inputs turn each light on and
/// set the sky colour.
const LIT_SCENE = `dynamic { position, lamp_on, beam_on, glow_on, sky }
using { moveby { asset { tree } } }

out field ambient_r = 0.2
out field ambient_g = 0.2
out field ambient_b = 0.2

out field sky_r = sky
out field sky_g = sky
out field sky_b = sky

object lamp = light() {
    x = 3, y = 4, z = 206, radius = 10 lamp_on,
    color_r = 1, color_g = 0.8, color_b = 0.5, glow = 0
}

object beam = light() {
    x = 0, y = 3, z = 201, radius = 12 beam_on,
    color_r = 0.6, color_g = 0.7, color_b = 0.75, glow = 0,
    yaw = 0.3, pitch = 0.5, cone = 0.35
}

object halo = light() {
    x = -1, y = 4, z = 205, radius = 0, color_r = 0.4, color_g = 0.3, color_b = 0.2, glow = glow_on
}

// Under the ground, on the line from the eye through the pixel "pool": the road hides it.
object buried = light() {
    x = 4, y = -2, z = 210, radius = 0, color_r = 1, color_g = 1, color_b = 1, glow = glow_on
}

object card = image(moveby.asset.tree) {
    x = -3, y = 0, z = 208, yaw = 0, pitch = 0, roll = 0, scale = 1, origin_x = 0.5, origin_y = 0
}

object sign = text("HELLO") {
    x = -2, y = 3.5, z = 207, yaw = 0, height = 2, alpha = 1, color_r = 1, color_g = 1, color_b = 1
}
`;

/// The road of the lit page: the guide's straight, with ground from the sprite sheet on both sides.
const LIT_ROAD = {
  version: 1,
  route: { segments: [{ length: 400 }] },
  fields: { tiles: { tree: 0 }, along: [{ from: 0, left: "tree", right: "tree" }] },
};
/// The sheets' description: the guide's, with the field grid the road's tile is in.
const LIT_ATLAS = {
  sprites: { cols: 8, rows: 8, pxWidth: SHEET_PX, pxHeight: SHEET_PX },
  fields: { cols: 8, rows: 8, pxWidth: SHEET_PX, pxHeight: SHEET_PX },
  font: "../minecraft_fnt.json",
};

const CANVAS = { width: 800, height: 600 };
/// The camera of every lit frame: 2 m above the road, looking along it.
const EYE_HEIGHT = 2;
/// The engine's focal length, 1 / tan 75° (`CAMERA_DEPTH`).
const FOCAL = 1 / (2 + Math.sqrt(3));

/// A place in camera space: metres right of the eye, up, and ahead.
type Place = readonly [right: number, up: number, ahead: number];

/// The pixel that shows a place of camera space, as GL counts: from the left and from the bottom.
function pixelAt([right, up, ahead]: Place): [number, number] {
  const ndcX = (FOCAL * right) / ahead / (CANVAS.width / CANVAS.height);
  const ndcY = (FOCAL * up) / ahead;
  return [Math.floor(((ndcX + 1) / 2) * CANVAS.width), Math.floor(((ndcY + 1) / 2) * CANVAS.height)];
}

/// What a pixel's centre shows on a plane that faces the camera, `ahead` metres away (a card, a label).
function onWall([x, y]: readonly [number, number], ahead: number): Place {
  const ndcX = ((x + 0.5) / CANVAS.width) * 2 - 1;
  const ndcY = ((y + 0.5) / CANVAS.height) * 2 - 1;
  return [(ndcX * (CANVAS.width / CANVAS.height) * ahead) / FOCAL, (ndcY * ahead) / FOCAL, ahead];
}

/// What a pixel's centre shows on the flat ground: `EYE_HEIGHT` below the eye.
function onGround(pixel: readonly [number, number]): Place {
  const ndcY = ((pixel[1] + 0.5) / CANVAS.height) * 2 - 1;
  return onWall(pixel, (-EYE_HEIGHT * FOCAL) / ndcY);
}

/// The TypeScript mirror of `lightAt` (light.glsl): the light at a place of camera space, with the
/// ambient colour of 0.2.
interface Light {
  readonly place: Place;
  readonly radius: number;
  readonly color: readonly number[];
  /// A beam: its unit aim in camera space, and its cone. Absent for a lamp.
  readonly aim?: Place;
  readonly cone?: number;
}
function lightAt(at: Place, lights: readonly Light[]): number[] {
  const sum = [0.2, 0.2, 0.2];
  for (const light of lights) {
    const way = at.map((part, axis) => part - light.place[axis]!);
    const distance = Math.hypot(...way);
    const reach = Math.max(0, 1 - (distance / light.radius) ** 2);
    let edge = 1;
    if (light.aim && light.cone) {
      const cosine = way.reduce((dot, part, axis) => dot + part * light.aim![axis]!, 0) / distance;
      const outer = Math.cos(light.cone);
      edge = Math.min(1, Math.max(0, (cosine - outer) / (Math.cos(0.8 * light.cone) - outer)));
    }
    light.color.forEach((part, channel) => (sum[channel]! += part * reach ** 2 * edge ** 2));
  }
  return sum;
}

/// What a surface of `colour` (0 to 255) shows at a place under `lights`. GL clamps each part at 1.
const litBytes = (colour: readonly number[], at: Place, lights: readonly Light[]): number[] =>
  lightAt(at, lights).map((light, channel) => Math.min(255, colour[channel]! * light));

const WHITE = [255, 255, 255];
/// The colour of cell 0 of the sprite sheet: the card and the ground of the lit page.
const TREE = [46, 168, 42];
/// The lamp of the scene, from the camera at position 200.
const LAMP: Light = { place: [3, 4 - EYE_HEIGHT, 6], radius: 10, color: [1, 0.8, 0.5] };
/// The beam of the scene, from the same camera: 1 m up, 1 m ahead. It meets the road about 5.2 m further.
const BEAM: Light = {
  place: [0, 3 - EYE_HEIGHT, 1],
  radius: 12,
  color: [0.6, 0.7, 0.75],
  aim: [Math.sin(0.3) * Math.cos(0.5), -Math.sin(0.5), Math.cos(0.3) * Math.cos(0.5)],
  cone: 0.35,
};
const CARD_AHEAD = 8;
const SIGN_AHEAD = 7;

/// The halo of the scene, from the same camera: a light of radius 0 with a glow of 1 m.
const HALO: Place = [-1, 4 - EYE_HEIGHT, 5];
const HALO_COLOR = [0.4, 0.3, 0.2];

/// The pixels the lit page reads, by name.
const LIT_PIXELS = {
  near: pixelAt([-1, -EYE_HEIGHT, 3]),
  pool: pixelAt([2, -EYE_HEIGHT, 5]),
  ground: pixelAt([9, -EYE_HEIGHT, 6]),
  /// The middle of the halo, over the sky or the label, and a pixel past its radius.
  halo: pixelAt(HALO),
  haloOutside: pixelAt([HALO[0], HALO[1] + 1.3, HALO[2]]),
  /// On the road: in the middle of the beam, in its fading edge, and outside it.
  beamMiddle: pixelAt([1.6, -EYE_HEIGHT, 6]),
  beamEdge: pixelAt([1.2, -EYE_HEIGHT, 3.75]),
  beamOutside: pixelAt([-2, -EYE_HEIGHT, 5]),
  card: pixelAt([-3, -1, CARD_AHEAD]),
  /// Above the horizon, off every cloud: the sky image.
  sky: [400, 550],
  /// On a cloud's middle (`sky.frag.glsl`, the lobe at −0.72, 0.85).
  cloud: [112, 555],
} as const;

/// The part of the canvas that shows the label and the sky round it: `[x, y, width, height]`.
const SIGN_BOX = (() => {
  const [left, bottom] = pixelAt([-9, 0.5, SIGN_AHEAD]);
  const [right, top] = pixelAt([5, 6, SIGN_AHEAD]);
  return [left, bottom, right - left, top - bottom] as const;
})();

/// What the lit page posts: for each frame, its named pixels; and the label's box of the frame with the
/// lamp on, over a black sky.
interface LitSamples {
  readonly frames: Record<"dark" | "lamp" | "beam" | "noGlow" | "glow", Record<keyof typeof LIT_PIXELS, number[]>>;
  readonly sign: number[];
}

/// The lit page, as a module's text. Its scene is built into `./lit/`. It lists every layer, so every lit
/// program compiles and links here: no headless test compiles GLSL.
function litPageModule(): string {
  return `
import { asset, backdrop, createScene, field, lighting, loadTrack, road, scenery, sky, text } from "@i7r.tech/moveby";

const canvas = document.getElementById("canvas");
const problems = [];
console.error = (...args) => problems.push(args.map(String).join(" "));
window.addEventListener("error", (event) => problems.push(event.message));
window.addEventListener("unhandledrejection", (event) => problems.push(String(event.reason)));

const [trackBytes, sceneBytes] = await Promise.all([
  fetch("./lit/track.bin").then((response) => response.arrayBuffer()),
  fetch("./lit/scene.wasm").then((response) => response.arrayBuffer()),
]);
const track = await loadTrack(new Uint8Array(trackBytes), new Uint8Array(sceneBytes), {
  assets: [asset("tree", { cell: 0, width: 2, height: 2 })],
});
const scene = createScene(canvas, track, [
  backdrop({ sky: { image: "./sky.png", color: [0, 0, 0] } }),
  road({ asphalt: [1, 1, 1] }),
  field({ atlas: "./sprites.png" }),
  sky(),
  scenery({ atlas: "./sprites.png" }),
  lighting(),
  text({ atlas: "./glyphs.png" }),
]);
await scene.ready;

const gl = canvas.getContext("webgl");
const read = (x, y, width, height) => {
  const rgba = new Uint8Array(4 * width * height);
  gl.readPixels(x, y, width, height, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
  return Array.from(rgba);
};
const pixels = ${JSON.stringify(LIT_PIXELS)};
const frame = (inputs) => {
  scene.draw({ position: 200, ...inputs });
  return Object.fromEntries(Object.entries(pixels).map(([name, [x, y]]) => [name, read(x, y, 1, 1)]));
};
const frames = {
  dark: frame({ lamp_on: 0, beam_on: 0, glow_on: 0, sky: 1 }),
  lamp: frame({ lamp_on: 1, beam_on: 0, glow_on: 0, sky: 0.5 }),
  beam: frame({ lamp_on: 0, beam_on: 1, glow_on: 0, sky: 1 }),
  noGlow: frame({ lamp_on: 0, beam_on: 0, glow_on: 0, sky: 0.5 }),
  glow: frame({ lamp_on: 0, beam_on: 0, glow_on: 1, sky: 0.5 }),
};
frame({ lamp_on: 1, beam_on: 0, glow_on: 0, sky: 0 });
const sign = read(${SIGN_BOX.join(", ")});
if (gl.getError() !== 0) problems.push("a GL error");
await fetch("/result", { method: "POST", body: JSON.stringify({ run: "lit", problems, samples: { frames, sign } }) });
`;
}

/// A page of the plain project: the canvas, the import map, and one module.
const importMapPage = (module: string) => `<!doctype html>
<canvas id="canvas" width="800" height="600"></canvas>
<script type="importmap">
  { "imports": { "@i7r.tech/moveby": "./node_modules/@i7r.tech/moveby/dist/index.js" } }
</script>
<script type="module" src="${module}"></script>
`;

/// `undefined` when `got` is within `tolerance` of `expected` in every part, else the fault.
function offBy(name: string, expected: number[], got: unknown, tolerance: number): string | undefined {
  if (!Array.isArray(got)) return `${name}: the page posted no pixel`;
  const off = expected.some((part, at) => Math.abs(part - (got[at] as number)) > tolerance);
  return off ? `${name} reads [${got.join(", ")}], expected [${expected.join(", ")}] ± ${tolerance}` : undefined;
}

/// The label's box under the lamp, over a black sky. A pixel inside a stroke is white × the light at that
/// pixel; an edge pixel or the sky is darker. So no pixel is brighter than the mirror, and many equal it.
function signFault(box: readonly number[], lights: readonly Light[]): string | undefined {
  const [left, bottom, width] = SIGN_BOX;
  let full = 0;
  for (let at = 0; at * 4 < box.length; at++) {
    const pixel = [left + (at % width), bottom + Math.floor(at / width)] as const;
    const expected = litBytes(WHITE, onWall(pixel, SIGN_AHEAD), lights);
    const got = box.slice(at * 4, at * 4 + 3);
    if (got.some((part, channel) => part > expected[channel]! + 2)) {
      return `the label's pixel ${pixel} reads [${got}], brighter than the light there: [${expected}]`;
    }
    if (got.every((part, channel) => Math.abs(part - expected[channel]!) <= 2)) full++;
  }
  return full >= 50 ? undefined : `only ${full} pixels of the label read white × the light`;
}

/// What the harness accepts from the lit page: no console error, and each pixel what the plan's
/// arithmetic gives.
function acceptLit(result: PageResult): string | undefined {
  if (result.problems.length > 0) return `the console holds: ${result.problems.join("; ")}`;
  const { frames, sign } = result.samples as LitSamples;
  const { near, pool, ground, card } = LIT_PIXELS;
  /// The four surfaces of one frame, under `lights`.
  const surfaces = (name: keyof typeof frames, lights: readonly Light[], tolerance: number) =>
    offBy(`${name}: the road 3 m ahead`, litBytes(WHITE, onGround(near), lights), frames[name].near, tolerance) ??
    offBy(`${name}: the road 5 m ahead`, litBytes(WHITE, onGround(pool), lights), frames[name].pool, tolerance) ??
    offBy(`${name}: the ground`, litBytes(TREE, onGround(ground), lights), frames[name].ground, tolerance) ??
    offBy(`${name}: the card`, litBytes(TREE, onWall(card, CARD_AHEAD), lights), frames[name].card, tolerance);
  /// One road pixel of the beam's frame. Its light must be inside `[from, to]` of the full edge, so the pixel
  /// stands where its name says.
  const beamPixel = (name: "beamMiddle" | "beamEdge" | "beamOutside", from: number, to: number) => {
    const at = onGround(LIT_PIXELS[name]);
    const lit = lightAt(at, [BEAM])[0]! - 0.2;
    const full = lightAt(at, [{ ...BEAM, aim: undefined }])[0]! - 0.2;
    if (lit < from * full || lit > to * full) return `${name} stands at ${lit / full} of the full beam`;
    return offBy(`beam: ${name}`, litBytes(WHITE, at, [BEAM]), frames.beam[name], 2);
  };
  return (
    // An ambient colour of 0.2 alone: a white road reads 51, and the sky keeps its own colour.
    surfaces("dark", [], 1) ??
    offBy("dark: the sky image at its own colour", SKY_TEXEL, frames.dark.sky, 1) ??
    // The lamp: a pool on the road, on the ground and on the card. The sky colour halves the sky alone.
    surfaces("lamp", [LAMP], 2) ??
    offBy("lamp: the sky image at half", SKY_TEXEL.slice(0, 3).map((part) => part / 2), frames.lamp.sky, 1) ??
    offBy("lamp: a cloud at half", frames.dark.cloud.slice(0, 3).map((part) => part / 2), frames.lamp.cloud, 1) ??
    beamPixel("beamMiddle", 1, 1) ??
    beamPixel("beamEdge", 0.1, 0.9) ??
    beamPixel("beamOutside", 0, 0) ??
    // The halo adds its colour over what is there, and lights nothing: its radius is 0.
    offBy("glow: the middle of the halo", frames.noGlow.halo.map((part, at) => part + 255 * (HALO_COLOR[at] ?? 0)).slice(0, 3), frames.glow.halo, 3) ??
    offBy("glow: past the halo", frames.noGlow.haloOutside, frames.glow.haloOutside, 0) ??
    offBy("glow: the road in front of a buried halo", frames.noGlow.pool, frames.glow.pool, 0) ??
    signFault(sign, [LAMP])
  );
}

// ── Serving and Chrome ─────────────────────────────────────────────────────────

/// Serve a folder on this machine, open one page of it in a separate Chrome instance, and wait for the
/// page's posted result. The check is the page's own.
async function drawInChrome(folder: string, page: string, run: string, accept: Accept): Promise<void> {
  let posted: PageResult | undefined;
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(request) {
      const url = new URL(request.url);
      if (url.pathname === "/result" && request.method === "POST") {
        posted = (await request.json()) as PageResult;
        return new Response("ok");
      }
      const path = join(folder, url.pathname === "/" ? "index.html" : url.pathname.slice(1));
      // This folder only: a path that climbs out of it is not served.
      if (!path.startsWith(folder) || !existsSync(path)) return new Response("not found", { status: 404 });
      return new Response(Bun.file(path));
    },
  });
  const origin = `http://127.0.0.1:${server.port}`;
  try {
    await chromeOpen(`${origin}${page}`, () => posted !== undefined);
    const fault = posted ? accept(posted) : `${run}: the page posted no result within 90 s`;
    if (fault) throw new Error(fault);
  } finally {
    server.stop(true);
  }
}

/// One page in a separate Chrome instance over the DevTools protocol (the measure.ts pattern: a
/// temporary profile, its own instance, closed afterwards; nothing opens in the browser already in
/// use). The page stays open until `done` holds (the posted result) or the timeout passes.
async function chromeOpen(url: string, done: () => boolean, seconds = 90): Promise<void> {
  const port = 9333;
  const profile = mkdtempSync(join(tmpdir(), "moveby-smoke-profile-"));
  const instance = Bun.spawn(
    [
      "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
      `--remote-debugging-port=${port}`,
      `--user-data-dir=${profile}`,
      "--no-first-run",
      "--no-default-browser-check",
      "--window-size=1040,760",
      "about:blank",
    ],
    { stdout: "ignore", stderr: "ignore" },
  );
  try {
    type Version = { webSocketDebuggerUrl?: string };
    let version: Version = {};
    for (let attempt = 0; attempt < 100 && !version.webSocketDebuggerUrl; attempt++) {
      await Bun.sleep(200);
      version = await fetch(`http://127.0.0.1:${port}/json/version`)
        .then((response) => response.json() as Promise<Version>)
        .catch(() => ({}) as Version);
    }
    if (!version.webSocketDebuggerUrl) throw new Error("the Chrome instance opened no DevTools port");

    const socket = new WebSocket(version.webSocketDebuggerUrl);
    await new Promise<void>((resolve, reject) => {
      socket.addEventListener("open", () => resolve(), { once: true });
      socket.addEventListener("error", () => reject(new Error("no DevTools connection")), { once: true });
    });
    let next = 0;
    const waiting = new Map<number, (reply: { result?: unknown }) => void>();
    socket.addEventListener("message", (event) => {
      const message = JSON.parse(String(event.data)) as { id?: number; result?: unknown };
      if (message.id === undefined || !waiting.has(message.id)) return;
      waiting.get(message.id)!(message);
      waiting.delete(message.id);
    });
    const send = (method: string, params: object): Promise<Record<string, unknown>> =>
      new Promise((resolve) => {
        const id = ++next;
        waiting.set(id, (message) => resolve((message.result ?? {}) as Record<string, unknown>));
        socket.send(JSON.stringify({ id, method, params }));
      });
    const { targetId } = (await send("Target.createTarget", { url })) as { targetId: string };
    const deadline = Date.now() + seconds * 1000;
    while (!done() && Date.now() < deadline) await Bun.sleep(200);
    await send("Target.closeTarget", { targetId });
    await send("Browser.close");
    socket.close();
  } finally {
    instance.kill();
    await instance.exited;
    rmSync(profile, { recursive: true, force: true });
  }
}

// ── The two projects ───────────────────────────────────────────────────────────

/// One `npm install` line: quiet, no audit, nothing saved to a lockfile (the folder is thrown
/// away). Prints nothing on success.
function npmInstall(cwd: string, what: string[]): void {
  const run = Bun.spawnSync(["npm", "install", "--no-save", "--no-audit", "--no-fund", ...what], { cwd });
  if (run.exitCode !== 0) {
    throw new Error(`npm install failed:\n${run.stdout.toString()}${run.stderr.toString()}`);
  }
}

/// Run `npx moveby build` in a project: the guide scene, the road, and the atlas description in,
/// `track.bin`, `scene.wasm` and `track.d.ts` out, beside the scene.
function movebyBuild(cwd: string, where: string): void {
  const run = Bun.spawnSync(["npx", "moveby", "build", ...where], { cwd });
  if (run.exitCode !== 0) {
    throw new Error(`npx moveby build failed:\n${run.stdout.toString()}${run.stderr.toString()}`);
  }
}

/// The agent files (llms-txt.md): both must sit in the installed tree, and each must name the
/// installed version. The check reads the tarball's own bytes — `npm pack` staged `docs/`, so what the
/// smoke installed is what a consumer gets.
function llmsCheck(project: string): void {
  const installed = join(project, "node_modules", "@i7r.tech", "moveby");
  const manifest = JSON.parse(readFileSync(join(installed, "package.json"), "utf8")) as {
    version: string;
  };
  for (const name of ["docs/llms.txt", "docs/llms-full.txt"]) {
    const text = readFileSync(join(installed, ...name.split("/")), "utf8");
    const versionLine = `These pages document \`@i7r.tech/moveby\` ${manifest.version}.`;
    if (!text.includes(versionLine)) {
      throw new Error(`${name} does not name the installed version ${manifest.version}`);
    }
  }
  console.log("llms: ok");
}

/// The guide fixtures, the two sheets and the sky image, copied into a project: the files `moveby build`
/// reads (the scene, the road, `atlas.json`, the font it names) and the three images the page's layers fetch.
function copyFixtures(folder: string): void {
  for (const name of ["main.moveby", "road.json", "atlas.json", "minecraft_fnt.json", "glyphs.png"]) {
    cpSync(join(FIXTURES, name), join(folder, name));
  }
  writeFileSync(join(folder, "sprites.png"), spritesSheet(SHEET_COLS, SHEET_PX / SHEET_COLS));
  writeFileSync(join(folder, "sky.png"), png(1024, 256, () => SKY_TEXEL));
}

async function viteProject(root: string, tarball: string): Promise<void> {
  const project = join(root, "vite");
  mkdirSync(join(project, "public"), { recursive: true });
  mkdirSync(join(project, "src"), { recursive: true });
  writeFileSync(
    join(project, "package.json"),
    JSON.stringify({ name: "smoke-vite", private: true, type: "module" }),
  );
  npmInstall(project, [`vite@${VITE_VERSION}`, tarball]);
  llmsCheck(project);
  copyFixtures(join(project, "public"));
  writeFileSync(join(project, "index.html"), pageHtml("/src/main.ts"));
  writeFileSync(join(project, "src/main.ts"), pageModule("vite"));
  movebyBuild(project, ["public/main.moveby", "public/road.json", "public/atlas.json"]);
  const build = Bun.spawnSync(["npx", "vite", "build"], { cwd: project });
  if (build.exitCode !== 0) {
    throw new Error(`vite build failed:\n${build.stdout.toString()}${build.stderr.toString()}`);
  }
  await drawInChrome(join(project, "dist"), "/", "vite", accept);
  console.log("vite: ok");
}

async function plainProject(root: string, tarball: string): Promise<void> {
  const project = join(root, "plain");
  mkdirSync(project, { recursive: true });
  writeFileSync(
    join(project, "package.json"),
    JSON.stringify({ name: "smoke-plain", private: true, type: "module" }),
  );
  npmInstall(project, [tarball]);
  copyFixtures(project);
  writeFileSync(join(project, "index.html"), importMapPage("./main.mjs"));
  writeFileSync(join(project, "main.mjs"), pageModule("plain"));
  movebyBuild(project, ["main.moveby", "road.json", "atlas.json"]);
  await drawInChrome(project, "/", "plain", accept);
  console.log("plain: ok");

  // The lit page. Its scene stands in a folder of its own: the build names its outputs as it names the
  // guide's, and the two must not meet.
  mkdirSync(join(project, "lit"));
  writeFileSync(join(project, "lit", "lit.moveby"), LIT_SCENE);
  writeFileSync(join(project, "lit", "road.json"), JSON.stringify(LIT_ROAD));
  writeFileSync(join(project, "lit", "atlas.json"), JSON.stringify(LIT_ATLAS));
  movebyBuild(project, ["lit/lit.moveby", "lit/road.json", "lit/atlas.json"]);
  writeFileSync(join(project, "lit.html"), importMapPage("./lit/main.mjs"));
  writeFileSync(join(project, "lit", "main.mjs"), litPageModule());
  await drawInChrome(project, "/lit.html", "lit", acceptLit);
  console.log("lit: ok");
}

// ── Run ───────────────────────────────────────────────────────────────────────

if (!existsSync(join(PACKAGE, "dist/index.js"))) {
  throw new Error('dist/ is missing: run "bun run --cwd packages/moveby build" first');
}
const root = mkdtempSync(join(tmpdir(), "moveby-smoke-"));
try {
  const pack = Bun.spawnSync(["npm", "pack", "--json", "--pack-destination", root], { cwd: PACKAGE });
  if (pack.exitCode !== 0) {
    throw new Error(`npm pack failed:\n${pack.stdout.toString()}${pack.stderr.toString()}`);
  }
  const [entry] = JSON.parse(pack.stdout.toString()) as { filename: string }[];
  if (!entry) throw new Error("npm pack printed no entry");
  const tarball = join(root, entry.filename);

  await viteProject(root, tarball);
  await plainProject(root, tarball);

  // The dry run of the publish Tiger owns (decision 91): the tarball as npm would take it. The
  // version is a prerelease (decision 100), so npm demands a dist-tag; `next` is the dry run's
  // stand-in — the real publish's tag is Tiger's call.
  const publish = Bun.spawnSync(["npm", "publish", "--dry-run", "--access", "public", "--tag", "next"], {
    cwd: PACKAGE,
  });
  if (publish.exitCode !== 0) {
    throw new Error(`npm publish --dry-run failed:\n${publish.stdout.toString()}${publish.stderr.toString()}`);
  }
  console.log("publish: dry-run ok");
} finally {
  rmSync(root, { recursive: true, force: true });
}
