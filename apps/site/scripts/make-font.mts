// Writes the site's font pair from the face `kenpixel_square` of the Kenney Fonts pack (CC0, www.kenney.nl): the glyph
// sheet `static/glyphs.png`, the BMFont JSON file `static/kenpixel_square_fnt.json`, and a copy of that file beside each
// sample's `atlas.json` that names it. Run it once and commit its outputs. It needs `hb-shape` (HarfBuzz) and `magick`
// (ImageMagick 7), and the TTF file of the pack, so no test runs it. Chrome refuses the TTF files of this pack
// (`cmap: Range glyph reference too high`), so a browser canvas cannot draw them.
//
//   bun run scripts/make-font.mts <path to kenpixel_square.ttf>
import { copyFileSync, existsSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const SITE = join(import.meta.dir, "..");
const FONT_FILE = "kenpixel_square_fnt.json";
/// The printable ASCII characters, space (32) to tilde (126): 95 of them.
const FIRST = 32;
const LAST = 126;
/// The size of the drawing, in pixels, and the face's units per em. 1024 / 16 = 64 units are one pixel.
const SIZE = 16;
const UNITS_PER_EM = 1024;
const UNITS_PER_PIXEL = UNITS_PER_EM / SIZE;
/// A sign's `height` is the size of one line. A capital of this face is 14 px high, so a line of 20 px draws a capital
/// near the share of the line that the site's signs were written for. The face's own line is 24 px.
const LINE_HEIGHT = 20;
const BASE = 14;
/// The sides of the sheet: powers of two, as the track file needs.
const SHEET = 256;
/// Empty pixels between two glyphs, so that a smaller mip level of one glyph takes little from its neighbour.
const GAP = 3;
/// Room around a glyph while it is drawn: ink outside the expected box lands here and fails the check.
const MARGIN = 8;
/// The side of the empty rectangle of a glyph with no ink (the space). `loadTrack` refuses an empty rectangle
/// (`TEXT_GLYPH`), also for a glyph that is never drawn. `moveby build` does not check it.
const BLANK = 1;

const ttf = process.argv[2] && resolve(process.argv[2]);
if (!ttf || !existsSync(ttf)) throw new Error("usage: bun run scripts/make-font.mts <path to kenpixel_square.ttf>");

function run(command: string[], input?: Uint8Array): Buffer {
  const result = Bun.spawnSync(command, input ? { stdin: input } : {});
  if (result.exitCode !== 0) throw new Error(`${command[0]} failed: ${result.stderr.toString()}`);
  return result.stdout;
}

/// A font value in whole pixels. A value between two pixels would be drawn blurred or cut.
function pixels(units: number, what: string): number {
  const value = units / UNITS_PER_PIXEL;
  if (!Number.isInteger(value)) throw new Error(`${what}: ${units} units are not a whole pixel at ${SIZE} px`);
  return value;
}

interface Glyph {
  id: number;
  width: number;
  height: number;
  /// From the pen to the left edge of the ink.
  left: number;
  /// From the base line up to the top edge of the ink.
  top: number;
  advance: number;
  /// One byte per pixel of the ink box, 0 or 255.
  ink: Uint8Array;
}

function measure(id: number): Omit<Glyph, "ink"> {
  const text = String.fromCharCode(id);
  const shaped = JSON.parse(
    run(["hb-shape", `--font-file=${ttf}`, "--show-extents", "--no-glyph-names", "--output-format=json", `--text=${text}`]).toString(),
  ) as { g: number; ax: number; xb: number; yb: number; w: number; h: number }[];
  const [glyph, ...more] = shaped;
  if (!glyph || more.length > 0 || glyph.g === 0) throw new Error(`the face has no single glyph for ${JSON.stringify(text)}`);
  return {
    id,
    width: pixels(glyph.w, text),
    // HarfBuzz gives the height downward, so it is negative.
    height: pixels(-glyph.h || 0, text),
    left: pixels(glyph.xb, text),
    top: pixels(glyph.yb, text),
    advance: pixels(glyph.ax, text),
  };
}

/// Draw one glyph with no smoothing, and cut its ink box out. The drawn ink must fill exactly the measured box.
function draw(glyph: Omit<Glyph, "ink">): Uint8Array {
  const { width, height, left, top } = glyph;
  const wide = width + 2 * MARGIN;
  const high = height + 2 * MARGIN;
  const text = String.fromCharCode(glyph.id);
  // `-annotate` reads `%` as a property, a leading `@` as a file and `\` as an escape: each is escaped.
  const literal = text === "%" ? "%%" : text === "@" ? "\\@" : text === "\\" ? "\\\\" : text;
  const drawn = run([
    "magick", "-size", `${wide}x${high}`, "xc:black", "-font", ttf!, "-pointsize", String(SIZE), "+antialias",
    "-fill", "white", "-annotate", `+${MARGIN - left}+${MARGIN + top}`, literal, "-depth", "8", "gray:-",
  ]);
  if (drawn.length !== wide * high) throw new Error(`${text}: ${drawn.length} bytes drawn`);
  const lit: [number, number][] = [];
  for (let y = 0; y < high; y++) {
    for (let x = 0; x < wide; x++) {
      const value = drawn[y * wide + x]!;
      if (value !== 0 && value !== 255) throw new Error(`${text}: a smoothed pixel (${value})`);
      if (value === 255) lit.push([x, y]);
    }
  }
  const xs = lit.map(([x]) => x);
  const ys = lit.map(([, y]) => y);
  const box = [Math.min(...xs), Math.min(...ys), Math.max(...xs) - Math.min(...xs) + 1, Math.max(...ys) - Math.min(...ys) + 1];
  const expected = [MARGIN, MARGIN, width, height];
  if (box.join() !== expected.join()) throw new Error(`${text}: ink box ${box.join()} is not ${expected.join()}`);
  const ink = new Uint8Array(width * height);
  for (const [x, y] of lit) ink[(y - MARGIN) * width + (x - MARGIN)] = 255;
  return ink;
}

// ── The sheet: rows from the top, each glyph after the one before it, in code order ──
const sheet = new Uint8Array(SHEET * SHEET * 4);
for (let at = 0; at < sheet.length; at += 4) sheet.set([255, 255, 255, 0], at); // white, transparent
const chars: object[] = [];
let x = GAP;
let y = GAP;
let rowHeight = 0;
for (let id = FIRST; id <= LAST; id++) {
  const metrics = measure(id);
  const blank = metrics.width === 0 || metrics.height === 0;
  // A glyph with no ink takes a place of its own on the sheet, with every pixel transparent.
  const glyph: Glyph = blank
    ? { ...metrics, width: BLANK, height: BLANK, ink: new Uint8Array(BLANK * BLANK) }
    : { ...metrics, ink: draw(metrics) };
  if (x + glyph.width + GAP > SHEET) {
    x = GAP;
    y += rowHeight + GAP;
    rowHeight = 0;
  }
  if (y + glyph.height + GAP > SHEET) throw new Error(`the glyphs do not fit ${SHEET} × ${SHEET}`);
  for (let row = 0; row < glyph.height; row++) {
    for (let column = 0; column < glyph.width; column++) {
      sheet[((y + row) * SHEET + x + column) * 4 + 3] = glyph.ink[row * glyph.width + column]!;
    }
  }
  chars.push({
    id,
    x,
    y,
    width: glyph.width,
    height: glyph.height,
    xoffset: glyph.left,
    // From the top of the line down to the top of the ink.
    yoffset: BASE - glyph.top,
    xadvance: glyph.advance,
    page: 0,
    chnl: 15,
  });
  x += glyph.width + GAP;
  rowHeight = Math.max(rowHeight, glyph.height);
}

const font = {
  pages: ["glyphs.png"],
  info: { face: "kenpixel_square", size: SIZE, bold: 0, italic: 0, smooth: 0, aa: 0 },
  common: { lineHeight: LINE_HEIGHT, base: BASE, scaleW: SHEET, scaleH: SHEET, pages: 1, packed: 0 },
  chars,
  kernings: [],
};
run(["magick", "-size", `${SHEET}x${SHEET}`, "-depth", "8", "rgba:-", "-strip", `png32:${join(SITE, "static/glyphs.png")}`], sheet);
writeFileSync(join(SITE, "static", FONT_FILE), `${JSON.stringify(font, null, 2)}\n`);

/// Every folder under `root` whose `atlas.json` names the font file.
function users(root: string): string[] {
  return readdirSync(root).flatMap((name) => {
    const path = join(root, name);
    if (statSync(path).isDirectory()) return users(path);
    if (name !== "atlas.json") return [];
    return (JSON.parse(readFileSync(path, "utf8")) as { font?: string }).font === FONT_FILE ? [root] : [];
  });
}
const folders = users(join(SITE, "samples"));
for (const folder of folders) copyFileSync(join(SITE, "static", FONT_FILE), join(folder, FONT_FILE));
console.log(`${chars.length} glyphs, the last row ends at y = ${y + rowHeight} of ${SHEET}; ${folders.length} sample copies`);
