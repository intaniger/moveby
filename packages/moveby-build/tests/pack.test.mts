// The packer and the reader's checks of `cells` (atlas-pack Phase 2). The sheets here are 2 × 2 grids
// of 64-pixel cells. The images are written by this package's own PNG writer: `png.test.mts` pins the
// reader and the writer against other tools.
import { describe, expect, it } from 'bun:test'
import { AtlasError, readAtlas, type SheetGrid } from '../src/atlas'
import { fitRect, packGrid } from '../src/pack'
import { encodePng } from '../src/png'

type Rgba = [number, number, number, number]
const RED: Rgba = [255, 0, 0, 255]
const GREEN: Rgba = [0, 255, 0, 255]
const CLEAR: Rgba = [0, 0, 0, 0]

/// A PNG of `width` × `height` whose pixels `colour` gives.
function png(width: number, height: number, colour: (x: number, y: number) => Rgba): Uint8Array {
  const rgba = new Uint8Array(width * height * 4)
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) rgba.set(colour(x, y), (y * width + x) * 4)
  }
  return encodePng(width, height, rgba)
}

/// The 2 × 2 grid of 64-pixel cells, with one entry per image: the image `i` in the cell `cells[i]`.
function grid(...cells: number[]): SheetGrid {
  return {
    cols: 2,
    rows: 2,
    pxWidth: 128,
    pxHeight: 128,
    cells: cells.map((cell, index) => ({ cell, image: `${index}.png` })),
  }
}

const files = (...images: Uint8Array[]): Map<string, Uint8Array> =>
  new Map(images.map((bytes, index) => [`${index}.png`, bytes]))

/// The pixel of a 128-pixel-wide sheet.
const at = (sheet: Uint8Array, x: number, y: number): number[] => [
  ...sheet.subarray((y * 128 + x) * 4, (y * 128 + x) * 4 + 4),
]

/// The smallest rectangle of the sheet that holds every pixel that is not transparent black.
function painted(sheet: Uint8Array): { x: [number, number]; y: [number, number] } {
  const x: number[] = []
  const y: number[] = []
  for (let row = 0; row < 128; row++) {
    for (let column = 0; column < 128; column++) {
      if (at(sheet, column, row).some((byte) => byte !== 0)) {
        x.push(column)
        y.push(row)
      }
    }
  }
  return { x: [Math.min(...x), Math.max(...x)], y: [Math.min(...y), Math.max(...y)] }
}

/// The `AtlasError` that a call throws.
function thrown(call: () => unknown): AtlasError {
  try {
    call()
  } catch (error) {
    if (error instanceof AtlasError) return error
    throw error
  }
  throw new Error('the call did not throw')
}

describe('fitRect', () => {
  it.each([
    // The plan's picture: a wide image takes the width and sits at the bottom.
    [[256, 256, 300, 200], { x: 0, y: 85, width: 256, height: 171 }],
    // A tall image takes the height and sits in the middle.
    [[256, 256, 64, 128], { x: 64, y: 0, width: 128, height: 256 }],
    // The same size: no change.
    [[64, 64, 64, 64], { x: 0, y: 0, width: 64, height: 64 }],
    // An odd rest goes to the right.
    [[64, 64, 31, 64], { x: 16, y: 0, width: 31, height: 64 }],
    // A very thin image keeps one row: 64 / 1000 would round to 0.
    [[64, 64, 1000, 1], { x: 0, y: 63, width: 64, height: 1 }],
    [[64, 64, 1, 1000], { x: 31, y: 0, width: 1, height: 64 }],
    // A cell that is not square.
    [[128, 64, 64, 64], { x: 32, y: 0, width: 64, height: 64 }],
  ])('%j gives %j', ([cellWidth, cellHeight, width, height], rect) => {
    expect(fitRect(cellWidth!, cellHeight!, width!, height!)).toEqual(rect)
  })
})

describe('packGrid', () => {
  it('a 32 × 64 image fills columns 16 to 47 of its cell', () => {
    const sheet = packGrid('sprites', grid(0), files(png(32, 64, () => RED)))
    expect(sheet.length).toBe(128 * 128 * 4)
    expect(painted(sheet)).toEqual({ x: [16, 47], y: [0, 63] })
  })

  it('a 128 × 64 image becomes 64 × 32 at the bottom of its cell', () => {
    const sheet = packGrid('sprites', grid(0), files(png(128, 64, () => RED)))
    expect(painted(sheet)).toEqual({ x: [0, 63], y: [32, 63] })
    expect(at(sheet, 10, 40)).toEqual(RED)
  })

  it('a cell is counted row by row from the top left', () => {
    const sheet = packGrid('sprites', grid(1, 2), files(png(64, 64, () => RED), png(64, 64, () => GREEN)))
    expect(at(sheet, 64, 0)).toEqual(RED)
    expect(at(sheet, 127, 63)).toEqual(RED)
    expect(at(sheet, 0, 64)).toEqual(GREEN)
    expect(at(sheet, 63, 127)).toEqual(GREEN)
  })

  it('a downscale averages in premultiplied alpha', () => {
    // Columns of opaque red and of transparent black, one pixel wide. Each result pixel covers one of
    // each. A plain average would give red 128: the black of the clear pixel would darken the edge.
    const stripes = png(128, 128, (x) => (x % 2 === 0 ? RED : CLEAR))
    const sheet = packGrid('sprites', grid(0), files(stripes))
    expect(at(sheet, 0, 0)).toEqual([255, 0, 0, 128])
    expect(at(sheet, 63, 63)).toEqual([255, 0, 0, 128])
  })

  it('a downscale by a factor that is not whole counts each source pixel by its area', () => {
    // 96 into 64: each result pixel covers 1.5 source pixels. Pixel 0 covers all of column 0 (grey
    // 30) and half of column 1 (grey 90): (30 · 1 + 90 · 0.5) / 1.5 = 50. Pixel 1 covers the other
    // half of column 1 and all of column 2 (grey 150): (90 · 0.5 + 150 · 1) / 1.5 = 130.
    const bars = png(96, 96, (x) => {
      const grey = [30, 90, 150][x % 3]!
      return [grey, grey, grey, 255]
    })
    const sheet = packGrid('sprites', grid(0), files(bars))
    expect(at(sheet, 0, 0)).toEqual([50, 50, 50, 255])
    expect(at(sheet, 1, 0)).toEqual([130, 130, 130, 255])
    // The pattern repeats, up to the last pixel.
    expect(at(sheet, 63, 63)).toEqual([130, 130, 130, 255])
  })

  it('an upscale takes the nearest pixel, with hard edges', () => {
    // 16 × 16 by 4: a checker of single pixels becomes a checker of 4 × 4 blocks, with no mix.
    const checker = png(16, 16, (x, y) => ((x + y) % 2 === 0 ? RED : GREEN))
    const sheet = packGrid('sprites', grid(0), files(checker))
    for (let y = 0; y < 64; y++) {
      for (let x = 0; x < 64; x++) {
        const expected = (Math.floor(x / 4) + Math.floor(y / 4)) % 2 === 0 ? RED : GREEN
        expect(at(sheet, x, y), `(${x}, ${y})`).toEqual(expected)
      }
    }
  })

  it('an upscale by a factor that is not whole takes the pixel under each centre', () => {
    // 48 into 64. The centre of result pixel x is at (x + 0.5) · 48/64 in the source: pixel 1 is at
    // 1.125, so it takes source pixel 1. Its left edge, at 0.75, would take pixel 0. Red holds the
    // source column and green holds the source row.
    const places = png(48, 48, (x, y) => [x, y, 0, 255])
    const sheet = packGrid('sprites', grid(0), files(places))
    expect([0, 1, 2, 3, 63].map((x) => at(sheet, x, 0)[0])).toEqual([0, 1, 1, 2, 47])
    expect([0, 1, 2, 3, 63].map((y) => at(sheet, 0, y)[1])).toEqual([0, 1, 1, 2, 47])
  })

  it('at the same size it copies, also the colour of a transparent pixel', () => {
    const hidden: Rgba = [10, 20, 30, 0]
    const sheet = packGrid('sprites', grid(0), files(png(64, 64, () => hidden)))
    expect(at(sheet, 5, 5)).toEqual(hidden)
  })

  it('a cell with no entry is transparent', () => {
    const sheet = packGrid('sprites', grid(3), files(png(64, 64, () => RED)))
    expect(painted(sheet)).toEqual({ x: [64, 127], y: [64, 127] })
    expect(at(sheet, 0, 0)).toEqual(CLEAR)
    const empty = packGrid('sprites', grid(), files())
    expect(empty.length).toBe(128 * 128 * 4)
    expect(empty.every((byte) => byte === 0)).toBe(true)
  })

  it('a field tile has the aspect of its cell', () => {
    const wide = files(png(64, 32, () => RED))
    const error = thrown(() => packGrid('fields', grid(0), wide))
    expect([error.code, error.path]).toEqual(['ATLAS_IMAGE', '/fields/cells/0/image'])
    expect(error.message).toBe(
      'the file 0.png is 64 × 32: a field tile has the aspect of its cell, 64 × 64',
    )
    // A sprite of the same size is fine: it stands at the bottom of its cell.
    expect(painted(packGrid('sprites', grid(0), wide))).toEqual({ x: [0, 63], y: [32, 63] })
    // A tile of another size and the same aspect fills its cell.
    const small = packGrid('fields', grid(0), files(png(16, 16, () => GREEN)))
    expect(painted(small)).toEqual({ x: [0, 63], y: [0, 63] })
  })

  it('an image that is not a PNG, and one that was not read, throw ATLAS_IMAGE at the entry', () => {
    const bad = thrown(() =>
      packGrid('sprites', grid(0, 1), files(png(8, 8, () => RED), Buffer.from('not a png'))),
    )
    expect([bad.code, bad.path]).toEqual(['ATLAS_IMAGE', '/sprites/cells/1/image'])
    expect(bad.message).toBe('the file 1.png is not a PNG file')
    const missing = thrown(() => packGrid('sprites', grid(0), new Map()))
    expect([missing.code, missing.path]).toEqual(['ATLAS_IMAGE', '/sprites/cells/0/image'])
    expect(missing.message).toBe('the file 0.png was not read')
  })

  it('the same inputs give the same pixels', () => {
    const images = files(png(100, 90, (x, y) => [x, y, x ^ y, (x * y) % 256]))
    const first = packGrid('sprites', grid(2), images)
    expect(Buffer.from(first).equals(Buffer.from(packGrid('sprites', grid(2), images)))).toBe(true)
  })
})

describe('readAtlas on cells', () => {
  /// `atlas.json` with one grid of four 64-pixel cells, changed by `grid`.
  const atlas = (key: 'sprites' | 'fields', change: Record<string, unknown>): unknown => ({
    [key]: { cols: 2, rows: 2, pxWidth: 128, pxHeight: 128, ...change },
  })
  const entry = (cell: number): { cell: number; image: string } => ({ cell, image: 'a.png' })

  it('gives the cells of each grid', () => {
    const cells = [entry(0), entry(3)]
    expect(readAtlas(atlas('sprites', { cells })).sprites?.cells).toEqual(cells)
    expect(readAtlas(atlas('fields', { cells })).fields?.cells).toEqual(cells)
  })

  it.each([
    [
      'a cell past the grid',
      atlas('sprites', { cells: [entry(0), entry(4)] }),
      '/sprites/cells/1',
      'names cell 4: a grid of 2 × 2 has the cells 0 to 3',
    ],
    [
      'a repeated cell',
      atlas('fields', { cells: [entry(1), entry(2), entry(1)] }),
      '/fields/cells/2',
      'names cell 1, which entry 0 already holds',
    ],
    [
      'a width that is not a multiple of cols',
      atlas('sprites', { cols: 3, pxWidth: 100, cells: [entry(0)] }),
      '/sprites/cells/0',
      'pxWidth 100 is not a multiple of cols 3',
    ],
    [
      'a height that is not a multiple of rows',
      atlas('sprites', { rows: 3, pxHeight: 100, cells: [entry(0)] }),
      '/sprites/cells/0',
      'pxHeight 100 is not a multiple of rows 3',
    ],
  ])('%s throws ATLAS_CELLS at the entry', (_about, json, path, message) => {
    const error = thrown(() => readAtlas(json))
    expect([error.code, error.path, error.message]).toEqual(['ATLAS_CELLS', path, message])
  })

  it.each(['pxWidth', 'pxHeight'])('%s of 16384 passes, and the next multiple throws', (key) => {
    expect(() => readAtlas(atlas('sprites', { [key]: 16384, cells: [] }))).not.toThrow()
    const error = thrown(() => readAtlas(atlas('sprites', { [key]: 16386, cells: [] })))
    expect([error.code, error.path]).toEqual(['ATLAS_CELLS', `/sprites/${key}`])
    // A grid with no `cells` keeps the bounds of the track file.
    expect(() => readAtlas(atlas('sprites', { [key]: 16386 }))).not.toThrow()
  })

  it('a grid with no cells is not checked here: the engine checks its numbers', () => {
    expect(() => readAtlas(atlas('sprites', { cols: 3, pxWidth: 100 }))).not.toThrow()
  })

  it.each([
    ['an unknown key of an entry', [{ cell: 0, image: 'a.png', span: 2 }], '/sprites/cells/0'],
    ['an entry with no image', [{ cell: 0 }], '/sprites/cells/0/image'],
    ['an empty image path', [{ cell: 0, image: '' }], '/sprites/cells/0/image'],
    ['a negative cell', [{ cell: -1, image: 'a.png' }], '/sprites/cells/0/cell'],
    ['cells that are not a list', {}, '/sprites/cells'],
  ])('%s throws ATLAS_SCHEMA', (_about, cells, path) => {
    const error = thrown(() => readAtlas(atlas('sprites', { cells })))
    expect([error.code, error.path]).toEqual(['ATLAS_SCHEMA', path])
  })
})
