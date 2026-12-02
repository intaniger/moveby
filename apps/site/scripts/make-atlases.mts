// Writes the three images the samples draw with: the sprite sheet (`sprites.png`), the field tile sheet
// (`fields.png`) and a copy of the font's glyph page (`glyphs.png`, from the package's own fixtures).
// The pixels are a pure function of the cell numbers, so a rerun writes the same bytes.
//
//   bun run scripts/make-atlases.mts
import { copyFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { deflateSync } from "node:zlib";

const SITE = join(import.meta.dir, "..");

/** The standard table-less CRC-32, over the bytes of one PNG chunk (its type and its data). */
function crc32(bytes: Uint8Array): number {
  let crc = 0xffffffff;
  for (const byte of bytes) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit++) crc = (crc >>> 1) ^ (0xedb88320 & -(crc & 1));
  }
  return (crc ^ 0xffffffff) >>> 0;
}

/** One PNG chunk: length, type, data, CRC. */
function chunk(type: string, data: Uint8Array): Uint8Array {
  const out = new Uint8Array(12 + data.length);
  const view = new DataView(out.buffer);
  view.setUint32(0, data.length);
  out.set(new TextEncoder().encode(type), 4);
  out.set(data, 8);
  view.setUint32(8 + data.length, crc32(out.subarray(4, 8 + data.length)));
  return out;
}

type Rgba = readonly [number, number, number, number];

/** A square RGBA image of `size` pixels, each pixel the colour that `paint(x, y)` returns. */
function png(size: number, paint: (x: number, y: number) => Rgba): Uint8Array {
  const pixels = new Uint8Array(size * (size * 4 + 1));
  for (let y = 0; y < size; y++) {
    const row = y * (size * 4 + 1);
    pixels[row] = 0; // no filter
    for (let x = 0; x < size; x++) pixels.set(paint(x, y), row + 1 + x * 4);
  }
  const header = new Uint8Array(13);
  const view = new DataView(header.buffer);
  view.setUint32(0, size);
  view.setUint32(4, size);
  header.set([8, 6, 0, 0, 0], 8); // 8-bit RGBA, deflate, adaptive, no interlace
  return new Uint8Array([
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a,
    ...chunk("IHDR", header),
    ...chunk("IDAT", new Uint8Array(deflateSync(pixels))),
    ...chunk("IEND", new Uint8Array()),
  ]);
}

/** A small deterministic hash of a pixel: 0 to 1, the same for the same (x, y, salt). */
function noise(x: number, y: number, salt: number): number {
  let hash = (x * 374761393 + y * 668265263 + salt * 2147483647) | 0;
  hash = Math.imul(hash ^ (hash >>> 13), 1274126177);
  return ((hash ^ (hash >>> 16)) >>> 0) / 4294967296;
}

const TRANSPARENT: Rgba = [0, 0, 0, 0];

// ── The sprite sheet: 8 × 8 cells of 16 px. Cell 0 is a tree; cells 1 and 2 are a bush and a post; cells 3 to 7 are the showcase's parcel, shadow, comet, shell and spark. ──────
const SPRITE_CELL = 16;
const SPRITE_CELLS = 8;

function tree(x: number, y: number): Rgba {
  // The canopy is a triangle, wide at row 10 and a point at row 1. The trunk is two columns, rows 11 to 15.
  const half = ((y - 1) / 9) * 6.5;
  if (y >= 1 && y <= 10 && Math.abs(x - 7.5) <= half) {
    return noise(x, y, 1) < 0.25 ? [30, 120, 38, 255] : [46, 168, 42, 255];
  }
  if (y >= 11 && (x === 7 || x === 8)) return [110, 74, 40, 255];
  return TRANSPARENT;
}

function bush(x: number, y: number): Rgba {
  const dx = x - 7.5;
  const dy = y - 12;
  return dx * dx + dy * dy * 2.4 <= 36 ? [60, 150, 60, 255] : TRANSPARENT;
}

function post(x: number, y: number): Rgba {
  if (x >= 6 && x <= 9 && y >= 2) return y < 5 ? [230, 190, 40, 255] : [200, 200, 200, 255];
  return TRANSPARENT;
}

// Cells 3 to 7 are the five sprites of the showcase scene (`samples/showcase/launch-night/variant.json`).
/** A parcel: a crate with a strip of tape. */
function parcel(x: number, y: number): Rgba {
  if (x < 2 || x > 13 || y < 3 || y > 14) return TRANSPARENT;
  if (x === 2 || x === 13 || y === 3 || y === 14) return [120, 80, 40, 255];
  return x === 7 || x === 8 ? [240, 220, 160, 255] : [196, 142, 72, 255];
}

/** The parcel's shadow: a soft dark ellipse that fills the cell, so the scene's `scale` sets how wide it is. */
function shadow(x: number, y: number): Rgba {
  const dx = (x - 7.5) / 7.5;
  const dy = (y - 7.5) / 7.5;
  return dx * dx + dy * dy <= 1 ? [0, 0, 0, 140] : TRANSPARENT;
}

/** A comet: a white core inside a warm halo. */
function comet(x: number, y: number): Rgba {
  const distance = Math.hypot(x - 7.5, y - 7.5);
  if (distance <= 2.5) return [255, 255, 240, 255];
  if (distance <= 4.5) return [255, 220, 110, 255];
  return distance <= 7 ? [255, 150, 50, 130] : TRANSPARENT;
}

/** A firework shell: a red body, a white tip. */
function shell(x: number, y: number): Rgba {
  if (x < 6 || x > 9) return TRANSPARENT;
  if (y >= 1 && y <= 3) return [240, 240, 240, 255];
  return y >= 4 && y <= 14 ? [215, 55, 50, 255] : TRANSPARENT;
}

/** A spark: a bright yellow dot. */
function spark(x: number, y: number): Rgba {
  const distance = Math.hypot(x - 7.5, y - 7.5);
  if (distance <= 2) return [255, 255, 220, 255];
  return distance <= 4 ? [255, 190, 50, 255] : TRANSPARENT;
}

function sprites(x: number, y: number): Rgba {
  const cell = Math.floor(y / SPRITE_CELL) * SPRITE_CELLS + Math.floor(x / SPRITE_CELL);
  const at = (paint: (x: number, y: number) => Rgba) => paint(x % SPRITE_CELL, y % SPRITE_CELL);
  if (cell === 0) return at(tree);
  if (cell === 1) return at(bush);
  if (cell === 2) return at(post);
  if (cell === 3) return at(parcel);
  if (cell === 4) return at(shadow);
  if (cell === 5) return at(comet);
  if (cell === 6) return at(shell);
  if (cell === 7) return at(spark);
  return TRANSPARENT;
}

// ── The field sheet: 2 × 2 cells of 64 px. Cell 0 grass, 1 sand, 2 dirt, 3 rock. ─────────────────────────
const FIELD_CELL = 64;
const FIELD_TILES: readonly (readonly [number, number, number])[] = [
  [86, 140, 52],
  [214, 190, 130],
  [128, 92, 58],
  [128, 128, 132],
];

function fields(x: number, y: number): Rgba {
  const cell = Math.floor(y / FIELD_CELL) * 2 + Math.floor(x / FIELD_CELL);
  const [red, green, blue] = FIELD_TILES[cell]!;
  const shade = 0.88 + 0.24 * noise(x, y, cell + 7);
  return [Math.round(red * shade), Math.round(green * shade), Math.round(blue * shade), 255];
}

writeFileSync(join(SITE, "static/sprites.png"), png(SPRITE_CELL * SPRITE_CELLS, sprites));
writeFileSync(join(SITE, "static/fields.png"), png(FIELD_CELL * 2, fields));
copyFileSync(join(SITE, "../../packages/moveby/fixtures/glyphs.png"), join(SITE, "static/glyphs.png"));
console.log("static/sprites.png, static/fields.png, static/glyphs.png written");
