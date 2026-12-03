// The PNG reader and writer of the atlas packer (atlas-pack). They run at build time and never ship in
// a page. The reader takes 8-bit PNG that is not interlaced, of colour types 0, 2, 3, 4 and 6, and it
// gives RGBA. The writer writes 8-bit RGBA. Both stand on `node:zlib`, so the build has no new
// dependency. The input is the author's own file: the reader does not check the CRC of a chunk. The
// checksum of the zlib stream covers the image data. Section numbers below are W3C PNG
// Specification, Second Edition.
//
//   signature (8 bytes) · chunk · chunk · … · IEND            (§5)
//   chunk = length (4) · type (4) · data (length) · CRC (4)
//   IDAT data, joined = one zlib stream = per row: 1 filter byte, then the row's filtered bytes (§9)
import { deflateSync, inflateSync } from "node:zlib";

/// An image as its pixels: `rgba` holds four bytes per pixel, row by row from the top, not
/// premultiplied.
export interface Picture {
  readonly width: number;
  readonly height: number;
  readonly rgba: Uint8Array;
}

/// A file that the reader cannot read. The message completes the sentence "the file …".
export class PngError extends Error {
  readonly code = "ATLAS_IMAGE";

  constructor(message: string) {
    super(message);
    this.name = "PngError";
  }
}

const SIGNATURE = Uint8Array.of(137, 80, 78, 71, 13, 10, 26, 10);

/// The colour types of `IHDR` (§11.2.2).
const GREY = 0;
const TRUECOLOUR = 2;
const INDEXED = 3;
const GREY_ALPHA = 4;
const TRUECOLOUR_ALPHA = 6;

/// How many bytes one pixel takes in a row, at 8 bits per sample.
const BYTES_PER_PIXEL = new Map([
  [GREY, 1],
  [TRUECOLOUR, 3],
  [INDEXED, 1],
  [GREY_ALPHA, 2],
  [TRUECOLOUR_ALPHA, 4],
]);

// ── The reader ───────────────────────────────────────────────────────────────────────────────────

/// What the reader keeps of a file's chunks. Every other chunk (a time, a colour profile, a text) is
/// skipped.
interface Chunks {
  readonly header: Uint8Array;
  readonly palette: Uint8Array | undefined;
  readonly transparency: Uint8Array | undefined;
  readonly data: readonly Uint8Array[];
}

/// Read a PNG file into its pixels. It throws a `PngError` for a file that is not a PNG, for a form
/// that the reader does not take, and for a file whose data is short or broken.
export function decodePng(bytes: Uint8Array): Picture {
  const { header, palette, transparency, data } = readChunks(bytes);
  const { width, height, colourType, bytesPerPixel } = readHeader(header);
  const rowBytes = width * bytesPerPixel;
  const filtered = inflate(Buffer.concat(data));
  if (filtered.length !== height * (rowBytes + 1)) {
    throw new PngError(
      `holds ${filtered.length} bytes of image data, not the ${height * (rowBytes + 1)} that its size needs`,
    );
  }
  const samples = unfilter(filtered, height, rowBytes, bytesPerPixel);
  return { width, height, rgba: toRgba(samples, colourType, palette, transparency) };
}

function readChunks(bytes: Uint8Array): Chunks {
  if (SIGNATURE.some((byte, at) => bytes[at] !== byte)) {
    throw new PngError("is not a PNG file");
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let header: Uint8Array | undefined;
  let palette: Uint8Array | undefined;
  let transparency: Uint8Array | undefined;
  const data: Uint8Array[] = [];
  let at = SIGNATURE.length;
  for (;;) {
    if (at + 12 > bytes.length) throw new PngError("ends before its IEND chunk");
    const length = view.getUint32(at);
    const type = String.fromCharCode(...bytes.subarray(at + 4, at + 8));
    const end = at + 8 + length;
    if (end + 4 > bytes.length) throw new PngError(`ends inside its ${type} chunk`);
    const body = bytes.subarray(at + 8, end);
    if (header === undefined) {
      // IHDR is the first chunk. A file that starts with another one is not the PNG of the spec.
      if (type !== "IHDR") throw new PngError(`starts with a ${type} chunk, not IHDR`);
      header = body;
    } else if (type === "IEND") {
      return { header, palette, transparency, data };
    } else if (type === "PLTE") {
      palette = body;
    } else if (type === "tRNS") {
      transparency = body;
    } else if (type === "IDAT") {
      data.push(body);
    }
    at = end + 4;
  }
}

function readHeader(header: Uint8Array): {
  width: number;
  height: number;
  colourType: number;
  bytesPerPixel: number;
} {
  if (header.length !== 13) throw new PngError("has an IHDR chunk of the wrong length");
  const view = new DataView(header.buffer, header.byteOffset, header.byteLength);
  const width = view.getUint32(0);
  const height = view.getUint32(4);
  const bitDepth = header[8]!;
  const colourType = header[9]!;
  const compression = header[10]!;
  const filtering = header[11]!;
  const interlace = header[12]!;
  if (width === 0 || height === 0) throw new PngError("has no pixels");
  if (bitDepth !== 8) throw new PngError(`has ${bitDepth} bits per sample: only 8 is read`);
  const bytesPerPixel = BYTES_PER_PIXEL.get(colourType);
  if (bytesPerPixel === undefined) throw new PngError(`has the unknown colour type ${colourType}`);
  if (compression !== 0 || filtering !== 0) {
    throw new PngError("names a compression or filter method that PNG does not define");
  }
  if (interlace !== 0) throw new PngError("is interlaced: save it without interlace");
  return { width, height, colourType, bytesPerPixel };
}

function inflate(data: Uint8Array): Uint8Array {
  try {
    return inflateSync(data);
  } catch (error) {
    throw new PngError(`has broken image data: ${error instanceof Error ? error.message : String(error)}`);
  }
}

/// Undo the row filters (§9). Each filtered byte is the true byte minus a prediction from three bytes
/// that are already known: `left` (one pixel back in this row), `up` (the same place in the row
/// above) and `upLeft` (one pixel back in the row above). A byte outside the image counts as 0.
///
///      upLeft │ up
///     ────────┼────
///       left  │ ■ ← this byte = filtered byte + prediction, mod 256
function unfilter(
  filtered: Uint8Array,
  height: number,
  rowBytes: number,
  bytesPerPixel: number,
): Uint8Array {
  const samples = new Uint8Array(height * rowBytes);
  for (let row = 0; row < height; row++) {
    const filter = filtered[row * (rowBytes + 1)]!;
    for (let column = 0; column < rowBytes; column++) {
      const at = row * rowBytes + column;
      const hasLeft = column >= bytesPerPixel;
      const left = hasLeft ? samples[at - bytesPerPixel]! : 0;
      const up = row > 0 ? samples[at - rowBytes]! : 0;
      const upLeft = hasLeft && row > 0 ? samples[at - rowBytes - bytesPerPixel]! : 0;
      // `row + 1` filter bytes sit before this byte. The `Uint8Array` store takes the sum mod 256.
      samples[at] = filtered[at + row + 1]! + predict(filter, left, up, upLeft);
    }
  }
  return samples;
}

/// The prediction of each filter type (§9.2).
function predict(filter: number, left: number, up: number, upLeft: number): number {
  switch (filter) {
    case 0:
      return 0;
    case 1:
      return left;
    case 2:
      return up;
    case 3:
      return (left + up) >> 1;
    case 4:
      return paeth(left, up, upLeft);
    default:
      throw new PngError(`has a row with the unknown filter ${filter}`);
  }
}

/// The Paeth predictor (§9.4): of the three neighbours, the one nearest to `left + up - upLeft`. A tie
/// goes to `left`, then to `up`.
function paeth(left: number, up: number, upLeft: number): number {
  const estimate = left + up - upLeft;
  const toLeft = Math.abs(estimate - left);
  const toUp = Math.abs(estimate - up);
  const toUpLeft = Math.abs(estimate - upLeft);
  if (toLeft <= toUp && toLeft <= toUpLeft) return left;
  return toUp <= toUpLeft ? up : upLeft;
}

/// Give every colour type as RGBA. A `tRNS` chunk gives the alpha of a palette entry (colour type 3),
/// or names the one colour that is transparent (types 0 and 2, two bytes per sample: §11.3.2.1). At 8
/// bits per sample the value is the second byte of each pair.
function toRgba(
  samples: Uint8Array,
  colourType: number,
  palette: Uint8Array | undefined,
  transparency: Uint8Array | undefined,
): Uint8Array {
  if (colourType === TRUECOLOUR_ALPHA) return samples;
  if (colourType === INDEXED && palette === undefined) {
    throw new PngError("uses a palette and has no PLTE chunk");
  }
  const bytesPerPixel = BYTES_PER_PIXEL.get(colourType)!;
  const rgba = new Uint8Array((samples.length / bytesPerPixel) * 4);
  for (let from = 0, to = 0; from < samples.length; from += bytesPerPixel, to += 4) {
    const first = samples[from]!;
    switch (colourType) {
      case GREY:
        rgba.fill(first, to, to + 3);
        rgba[to + 3] = transparency !== undefined && first === transparency[1] ? 0 : 255;
        break;
      case GREY_ALPHA:
        rgba.fill(first, to, to + 3);
        rgba[to + 3] = samples[from + 1]!;
        break;
      case TRUECOLOUR: {
        const green = samples[from + 1]!;
        const blue = samples[from + 2]!;
        const keyed =
          transparency !== undefined &&
          first === transparency[1] &&
          green === transparency[3] &&
          blue === transparency[5];
        rgba[to] = first;
        rgba[to + 1] = green;
        rgba[to + 2] = blue;
        rgba[to + 3] = keyed ? 0 : 255;
        break;
      }
      default: {
        // INDEXED: the sample is the number of a palette entry.
        if (first * 3 + 3 > palette!.length) {
          throw new PngError(`names palette entry ${first}, which the palette does not have`);
        }
        rgba.set(palette!.subarray(first * 3, first * 3 + 3), to);
        rgba[to + 3] = transparency?.[first] ?? 255;
      }
    }
  }
  return rgba;
}

// ── The writer ───────────────────────────────────────────────────────────────────────────────────

/// Write RGBA pixels as a PNG: `IHDR`, one `IDAT` and `IEND`, with no time and no text, so the same
/// pixels give the same bytes on one runtime. Every row has filter 0. `rgba` holds
/// `width * height * 4` bytes.
export function encodePng(width: number, height: number, rgba: Uint8Array): Uint8Array {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8; // bits per sample
  header[9] = TRUECOLOUR_ALPHA; // then compression, filter method and interlace, each 0

  const rowBytes = width * 4;
  const filtered = Buffer.alloc(height * (rowBytes + 1)); // a row's first byte stays 0: no filter
  for (let row = 0; row < height; row++) {
    filtered.set(rgba.subarray(row * rowBytes, (row + 1) * rowBytes), row * (rowBytes + 1) + 1);
  }
  return Buffer.concat([
    SIGNATURE,
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(filtered, { level: 9 })),
    chunk("IEND", new Uint8Array()),
  ]);
}

/// One chunk: its length, its type, its data, and the CRC of the type and the data (§5.3).
function chunk(type: string, data: Uint8Array): Buffer {
  const bytes = Buffer.alloc(12 + data.length);
  bytes.writeUInt32BE(data.length, 0);
  bytes.write(type, 4, "latin1");
  bytes.set(data, 8);
  bytes.writeUInt32BE(crc32(bytes.subarray(4, 8 + data.length)), 8 + data.length);
  return bytes;
}

/// The CRC of the spec (Annex D), the table form. `node:zlib` has `crc32` only from Node 22.2, and the
/// package runs on any Node 22.
const CRC_TABLE = Uint32Array.from({ length: 256 }, (_, byte) => {
  let value = byte;
  for (let bit = 0; bit < 8; bit++) {
    value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;
  }
  return value >>> 0;
});

function crc32(bytes: Uint8Array): number {
  let crc = 0xffffffff;
  for (const byte of bytes) {
    crc = CRC_TABLE[(crc ^ byte) & 0xff]! ^ (crc >>> 8);
  }
  return (crc ^ 0xffffffff) >>> 0;
}
