// The PNG reader and writer of the atlas packer (atlas-pack Phase 1). Every fixture comes from another
// encoder, so the writer under test never makes the reader's input. The pinned pixels are what two
// other decoders give for the same files (ImageMagick 7.1.2 and ffmpeg 9.1 agreed on each).
//
// The fixtures, made in `tests/fixtures/png/` with ImageMagick 7.1.2 and zopflipng 1.0.3:
//
//   SRC=(-size 4x3 xc:none -fill '#102030ff' -draw 'point 0,0' … )   # the pixels of `PICTURE` below
//   magick "${SRC[@]}" -define png:color-type=6 -define png:bit-depth=8 rgba.png         # keeps metadata
//   zopflipng --filters=N rgba.png filterN.png                  # N = 0…4: every row has filter N
//   magick "${SRC[@]}" -strip -alpha off -define png:color-type=2 -define png:bit-depth=8 rgb.png
//   magick "${SRC[@]}" -strip -define png:color-type=4 -define png:bit-depth=8 -colorspace gray gray-alpha.png
//   magick "${SRC[@]}" -strip -alpha off -colorspace gray -define png:color-type=0 -define png:bit-depth=8 gray.png
//   magick "${SRC[@]}" -strip -define png:color-type=3 -define png:bit-depth=8 PNG8:palette.png
//   magick -size 2x1 xc:'#404040' -fill '#808080' -draw 'point 1,0' -strip -transparent '#404040' \
//     -define png:color-type=0 -define png:bit-depth=8 gray-key.png
//   magick -size 2x1 xc:'#ff00ff' -fill '#102030' -draw 'point 1,0' -strip -transparent '#ff00ff' \
//     -define png:color-type=2 -define png:bit-depth=8 rgb-key.png
//   magick "${SRC[@]}" -strip -define png:bit-depth=16 -define png:color-type=6 depth16.png
//   magick "${SRC[@]}" -strip -define png:color-type=6 -define png:bit-depth=8 -interlace PNG interlaced.png
//
// ImageMagick's `-quality 9N` did not select filter N for these files: it wrote filter 0. So zopflipng
// makes the filter fixtures, and the test reads each row's filter byte before it trusts the file.
import { readFileSync } from 'node:fs'
import { deflateSync, inflateSync } from 'node:zlib'
import { describe, expect, it } from 'bun:test'
import { decodePng, encodePng } from '../src/png'

const fixture = (name: string): Buffer =>
  readFileSync(new URL(`./fixtures/png/${name}.png`, import.meta.url))

/// Pixels as hex, one `rrggbbaa` word each.
const hex = (rgba: Uint8Array): string => Buffer.from(rgba).toString('hex').replace(/.{8}(?!$)/g, '$& ')

/// The 4 × 3 picture of the colour fixtures.
const PICTURE =
  '102030ff a0b0c0ff ff000080 00ff0040 0000ffff 7f7f7fff 123456fe fedcba01 010203ff c86432ff ffffffff 000000ff'

const COLOUR_TYPES = [
  { name: 'rgba', type: 6, pixels: PICTURE },
  {
    name: 'rgb',
    type: 2,
    pixels:
      '102030ff a0b0c0ff ff0000ff 00ff00ff 0000ffff 7f7f7fff 123456ff fedcbaff 010203ff c86432ff ffffffff 000000ff',
  },
  {
    name: 'gray',
    type: 0,
    pixels:
      '1e1e1eff aeaeaeff 363636ff b6b6b6ff 121212ff 7f7f7fff 2f2f2fff e1e1e1ff 020202ff 767676ff ffffffff 000000ff',
  },
  {
    name: 'gray-alpha',
    type: 4,
    pixels:
      '1e1e1eff aeaeaeff 36363680 b6b6b640 121212ff 7f7f7fff 2f2f2ffe e1e1e101 020202ff 767676ff ffffffff 000000ff',
  },
  {
    name: 'palette',
    type: 3,
    pixels:
      '102030ff a0b0c0ff ff0000ff ffffff00 0000ffff 7f7f7fff 123456ff ffffff00 010203ff c86432ff ffffffff 010203ff',
  },
]

/// The chunks of a file, read by hand: their types and their data.
function chunks(bytes: Buffer): { type: string; data: Buffer }[] {
  const found: { type: string; data: Buffer }[] = []
  for (let at = 8; at < bytes.length; ) {
    const length = bytes.readUInt32BE(at)
    found.push({ type: bytes.toString('latin1', at + 4, at + 8), data: bytes.subarray(at + 8, at + 8 + length) })
    at += 12 + length
  }
  return found
}

const header = (bytes: Buffer): Buffer => chunks(bytes)[0]!.data

/// The filter byte of each row of an 8-bit, 4 × 3, RGBA file.
function rowFilters(bytes: Buffer): number[] {
  const data = chunks(bytes).filter((chunk) => chunk.type === 'IDAT').map((chunk) => chunk.data)
  const filtered = inflateSync(Buffer.concat(data))
  return [0, 1, 2].map((row) => filtered[row * (4 * 4 + 1)]!)
}

/// What a call throws.
function thrown(call: () => unknown): { code?: unknown; message?: string } {
  try {
    call()
  } catch (error) {
    return error as { code?: unknown; message?: string }
  }
  throw new Error('the call did not throw')
}

describe('decodePng', () => {
  it.each(COLOUR_TYPES)('colour type $type ($name) decodes to its pixels', ({ name, type, pixels }) => {
    expect(header(fixture(name))[9], 'the fixture has the colour type it stands for').toBe(type)
    const picture = decodePng(fixture(name))
    expect([picture.width, picture.height]).toEqual([4, 3])
    expect(hex(picture.rgba)).toBe(pixels)
  })

  it.each([0, 1, 2, 3, 4])('filter %i decodes to the same pixels', (filter) => {
    expect(rowFilters(fixture(`filter${filter}`)), 'every row has this filter').toEqual([
      filter, filter, filter,
    ])
    expect(hex(decodePng(fixture(`filter${filter}`)).rgba)).toBe(PICTURE)
  })

  it('filter 4: a tie takes the left byte first, then the byte above', () => {
    // 2 × 2. For the last pixel, upLeft = (20, 20), up = (25, 10) and left = (10, 25). So red ties
    // `left` with `upLeft`, and green ties `up` with `upLeft`. The 4 × 3 picture reaches neither tie.
    // Made from the raw pixels by `ffmpeg -f rawvideo -pix_fmt rgba -s 2x2`, then
    // `zopflipng --filters=4`.
    expect(hex(decodePng(fixture('paeth-tie')).rgba)).toBe('141400c8 190a00c9 0a1900ca 646400cb')
  })

  it('a tRNS colour of a grey or an RGB file is transparent', () => {
    expect(chunks(fixture('gray-key')).map((chunk) => chunk.type)).toContain('tRNS')
    expect(hex(decodePng(fixture('gray-key')).rgba)).toBe('40404000 808080ff')
    expect(chunks(fixture('rgb-key')).map((chunk) => chunk.type)).toContain('tRNS')
    expect(hex(decodePng(fixture('rgb-key')).rgba)).toBe('ff00ff00 102030ff')
  })

  it('skips the chunks it does not read', () => {
    const types = chunks(fixture('rgba')).map((chunk) => chunk.type)
    expect(types).toContain('tIME')
    expect(types).toContain('tEXt')
  })

  it.each([
    ['a 16-bit file', fixture('depth16'), /16 bits per sample/],
    ['an interlaced file', fixture('interlaced'), /interlaced/],
    ['a file that is not a PNG', Buffer.from('GIF89a, not a PNG'), /not a PNG/],
    ['an empty file', Buffer.alloc(0), /not a PNG/],
    ['a file cut in its data', fixture('rgba').subarray(0, 200), /ends/],
    ['a file with no IEND', fixture('filter0').subarray(0, -12), /ends before its IEND/],
  ])('%s throws ATLAS_IMAGE', (_about, bytes, message) => {
    const error = thrown(() => decodePng(bytes))
    expect(error.code).toBe('ATLAS_IMAGE')
    expect(error.message).toMatch(message)
  })

  it('image data that zlib cannot read throws ATLAS_IMAGE', () => {
    const bytes = Buffer.from(fixture('filter0'))
    // The two bytes that start the zlib stream, in the first IDAT.
    bytes.fill(0, bytes.indexOf('IDAT') + 4, bytes.indexOf('IDAT') + 6)
    const error = thrown(() => decodePng(bytes))
    expect(error.code).toBe('ATLAS_IMAGE')
    expect(error.message).toMatch(/broken image data/)
  })

  /// A file put together from chunks. The reader does not read a CRC, so each is 0.
  function fileOf(...parts: [string, Uint8Array][]): Buffer {
    const bytes = parts.map(([type, data]) => {
      const chunk = Buffer.alloc(12 + data.length)
      chunk.writeUInt32BE(data.length, 0)
      chunk.write(type, 4, 'latin1')
      chunk.set(data, 8)
      return chunk
    })
    return Buffer.concat([fixture('rgba').subarray(0, 8), ...bytes])
  }

  /// A 1 × 1 file of a colour type, with these filtered bytes and, if given, a palette.
  function onePixel(colourType: number, filtered: number[], palette?: number[]): Buffer {
    const ihdr = Buffer.from([0, 0, 0, 1, 0, 0, 0, 1, 8, colourType, 0, 0, 0])
    return fileOf(
      ['IHDR', ihdr],
      ...(palette === undefined ? [] : [['PLTE', Buffer.from(palette)] as [string, Uint8Array]]),
      ['IDAT', deflateSync(Buffer.from(filtered))],
      ['IEND', new Uint8Array()],
    )
  }

  it('the hand-made files are files the reader takes', () => {
    expect(hex(decodePng(onePixel(3, [0, 0], [1, 2, 3])).rgba)).toBe('010203ff')
  })

  it.each([
    ['a row with filter 5', onePixel(0, [5, 9]), /unknown filter 5/],
    ['image data that is short', onePixel(6, [0, 1, 2]), /holds 3 bytes of image data, not the 5/],
    ['a palette entry past the palette', onePixel(3, [0, 1], [1, 2, 3]), /names palette entry 1/],
    ['a palette image with no palette', onePixel(3, [0, 0]), /no PLTE chunk/],
    ['a file that does not start with IHDR', fileOf(['CgBI', new Uint8Array(4)]), /starts with a CgBI/],
  ])('%s throws ATLAS_IMAGE', (_about, bytes, message) => {
    const error = thrown(() => decodePng(bytes))
    expect(error.code).toBe('ATLAS_IMAGE')
    expect(error.message).toMatch(message)
  })

  it('reads a file whose bytes sit inside a larger buffer', () => {
    const inside = Buffer.concat([Buffer.from([1, 2, 3]), fixture('rgba')]).subarray(3)
    expect(inside.byteOffset).toBeGreaterThan(0)
    expect(hex(decodePng(inside).rgba)).toBe(PICTURE)
  })
})

describe('encodePng', () => {
  const pixels = Uint8Array.from(Buffer.from(PICTURE.replaceAll(' ', ''), 'hex'))

  it('what it writes decodes to what it was given', () => {
    const picture = decodePng(encodePng(4, 3, pixels))
    expect([picture.width, picture.height]).toEqual([4, 3])
    expect(hex(picture.rgba)).toBe(PICTURE)
  })

  it('the same pixels give the same bytes', () => {
    expect(Buffer.from(encodePng(4, 3, pixels)).equals(Buffer.from(encodePng(4, 3, pixels)))).toBe(true)
  })

  it('writes IHDR, one IDAT and IEND, with filter 0 in every row', () => {
    const written = Buffer.from(encodePng(4, 3, pixels))
    expect(chunks(written).map((chunk) => chunk.type)).toEqual(['IHDR', 'IDAT', 'IEND'])
    // 8 bits, colour type 6, then compression, filter method and interlace.
    expect([...header(written).subarray(8)]).toEqual([8, 6, 0, 0, 0])
    expect(rowFilters(written)).toEqual([0, 0, 0])
    // The CRC of the empty IEND chunk is a constant of the format. So the CRC is the spec's.
    expect(written.subarray(-4).toString('hex')).toBe('ae426082')
  })
})
