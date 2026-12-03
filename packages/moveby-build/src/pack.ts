// The packer (atlas-pack): the pixels of one atlas, from a grid of `atlas.json` and the images that its
// cells name. A pure function: the caller reads the files and writes the sheet.
//
//   for each entry:  decodePng ─► fitRect ─► shrink or enlarge ─► copy into its cell of the sheet
//
// The sheet starts transparent, so a cell with no entry stays transparent. The reader has checked the
// cells before (`readAtlas`): each cell is in the grid, and a cell is a whole number of pixels.
import { AtlasError, type SheetGrid, type SheetName } from "./atlas";
import { PngError, decodePng, type Picture } from "./png";

/// A rectangle of pixels inside a cell: `x` from the cell's left edge, `y` from its top edge.
export interface Rect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

/// Where an image lands in its cell: it scales to fit, keeps its aspect, and sits at the bottom
/// centre. The engine stands a sprite on the bottom centre of its card (ENGINE_FOUNDATIONS §13), so an
/// image at the bottom of its cell stands on the ground.
///
/// Cell 256 × 256, image 300 × 200: scale = min(256/300, 256/200) = 0.853 ─► 256 × 171 at (0, 85).
export function fitRect(
  cellWidth: number,
  cellHeight: number,
  imageWidth: number,
  imageHeight: number,
): Rect {
  const scale = Math.min(cellWidth / imageWidth, cellHeight / imageHeight);
  // A very thin image keeps one row or one column.
  const width = Math.max(1, Math.round(imageWidth * scale));
  const height = Math.max(1, Math.round(imageHeight * scale));
  return { x: Math.floor((cellWidth - width) / 2), y: cellHeight - height, width, height };
}

/// The RGBA pixels of one atlas, `pxWidth` × `pxHeight`. `images` holds the bytes of each file by the
/// path that `atlas.json` writes. It throws an `AtlasError` (`ATLAS_IMAGE`) for the first image that
/// it cannot use. `name` says which grid this is: it is the place of a fault, and the field tiles have
/// one rule of their own.
export function packGrid(
  name: SheetName,
  grid: SheetGrid,
  images: ReadonlyMap<string, Uint8Array>,
): Uint8Array {
  const sheet = new Uint8Array(grid.pxWidth * grid.pxHeight * 4);
  const cellWidth = grid.pxWidth / grid.cols;
  const cellHeight = grid.pxHeight / grid.rows;
  for (const [index, { cell, image }] of (grid.cells ?? []).entries()) {
    const fail = (message: string): never => {
      throw new AtlasError("ATLAS_IMAGE", `/${name}/cells/${index}/image`, message);
    };
    const picture = readImage(image, images.get(image), fail);
    // The field shaders keep `rgb` and write alpha 1 (`field-atlas.frag.glsl`). A transparent band in
    // a field cell would draw as a solid colour, so a tile fills its cell.
    if (name === "fields" && picture.width * cellHeight !== picture.height * cellWidth) {
      fail(
        `the file ${image} is ${picture.width} × ${picture.height}: a field tile has the aspect of its cell, ${cellWidth} × ${cellHeight}`,
      );
    }
    const rect = fitRect(cellWidth, cellHeight, picture.width, picture.height);
    const smaller = rect.width < picture.width || rect.height < picture.height;
    const scaled = smaller
      ? shrink(picture, rect.width, rect.height)
      : enlarge(picture, rect.width, rect.height);
    const left = (cell % grid.cols) * cellWidth + rect.x;
    const top = Math.floor(cell / grid.cols) * cellHeight + rect.y;
    for (let row = 0; row < rect.height; row++) {
      sheet.set(
        scaled.subarray(row * rect.width * 4, (row + 1) * rect.width * 4),
        ((top + row) * grid.pxWidth + left) * 4,
      );
    }
  }
  return sheet;
}

function readImage(
  image: string,
  bytes: Uint8Array | undefined,
  fail: (message: string) => never,
): Picture {
  if (bytes === undefined) return fail(`the file ${image} was not read`);
  try {
    return decodePng(bytes);
  } catch (error) {
    if (!(error instanceof PngError)) throw error;
    return fail(`the file ${image} ${error.message}`);
  }
}

/// The picture at `width` × `height` pixels, no side larger than before. Each pixel of the result is
/// the average of the area of the source under it, in premultiplied alpha: each source pixel counts
/// by its area and by its alpha. A plain average would also count the colour of a transparent pixel,
/// and give a dark edge around a sprite (ENGINE_FOUNDATIONS §12).
///
/// Opaque red and transparent black, 2 pixels into 1:
///   alpha = (255 + 0) / 2 = 127.5 ─► 128;  red = (255·255 + 0·0) / (255 + 0) = 255, not 128.
function shrink(source: Picture, width: number, height: number): Uint8Array {
  const result = new Uint8Array(width * height * 4);
  for (let y = 0; y < height; y++) {
    // The strip of source rows under this row. Whole-number products first, so the last edge is
    // exactly the source's height.
    const top = (y * source.height) / height;
    const bottom = ((y + 1) * source.height) / height;
    for (let x = 0; x < width; x++) {
      const left = (x * source.width) / width;
      const right = ((x + 1) * source.width) / width;
      let red = 0;
      let green = 0;
      let blue = 0;
      let alpha = 0;
      for (let row = Math.floor(top); row < bottom; row++) {
        const rowShare = Math.min(bottom, row + 1) - Math.max(top, row);
        for (let column = Math.floor(left); column < right; column++) {
          const area = rowShare * (Math.min(right, column + 1) - Math.max(left, column));
          const at = (row * source.width + column) * 4;
          const weight = area * source.rgba[at + 3]!;
          red += weight * source.rgba[at]!;
          green += weight * source.rgba[at + 1]!;
          blue += weight * source.rgba[at + 2]!;
          alpha += weight;
        }
      }
      if (alpha === 0) continue; // the pixel stays transparent black
      const to = (y * width + x) * 4;
      result[to] = Math.round(red / alpha);
      result[to + 1] = Math.round(green / alpha);
      result[to + 2] = Math.round(blue / alpha);
      result[to + 3] = Math.round(alpha / ((right - left) * (bottom - top)));
    }
  }
  return result;
}

/// The picture at `width` × `height` pixels, no side smaller than before. Each pixel of the result is
/// the source pixel under its centre, so hard edges stay hard, as `NEAREST` draws them (§12). At the
/// same size it is a copy.
function enlarge(source: Picture, width: number, height: number): Uint8Array {
  const result = new Uint8Array(width * height * 4);
  for (let y = 0; y < height; y++) {
    const row = Math.floor(((y + 0.5) * source.height) / height);
    for (let x = 0; x < width; x++) {
      const column = Math.floor(((x + 0.5) * source.width) / width);
      const at = (row * source.width + column) * 4;
      result.set(source.rgba.subarray(at, at + 4), (y * width + x) * 4);
    }
  }
  return result;
}
