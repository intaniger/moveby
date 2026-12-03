// The watch of the command (moveby-build Phase 4): one build again after each burst of saves, also for
// an imported file and the font file, and none for the build's own writes. The watch runs as the
// command runs it: a child process of the entry, its lines read one by one. Each test has a folder of
// its own, a copy of the guide scene's, so that an edit touches no fixture. The outputs stay beside
// the scene there, as they do by default: so every test also meets the events of the build's own
// writes. The engine is the gate build: run `bun run --cwd packages/wasm-engine build:stable` once.
import { cpSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { fileURLToPath } from 'node:url'
import { afterEach, afterAll, expect, it } from 'bun:test'
import { run } from '../src/command'
import { encodePng } from '../src/png'

const ENTRY = fileURLToPath(new URL('../src/cli.ts', import.meta.url))
const GUIDE = fileURLToPath(new URL('./fixtures/build/', import.meta.url))
/// The most that a test waits for a line it expects. Under bun's own limit of 5 s, so that a missing
/// line says which lines came.
const LIMIT_MS = 4_000
/// A window without a line, after the expected ones. A rebuild that should not happen shows in it.
const QUIET_MS = 600
/// After the first line, before the first edit. The watch attaches to the folders right after the
/// first build says its line.
const SETTLE_MS = 250

const SCRATCH = mkdtempSync(join(tmpdir(), 'moveby-watch-'))
afterAll(() => rmSync(SCRATCH, { recursive: true, force: true }))

const sleep = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms))

/// Read a stream to its end, a line at a time.
async function pump(stream: ReadableStream<Uint8Array>, onLine: (line: string) => void): Promise<void> {
  const reader = stream.getReader()
  const decoder = new TextDecoder()
  let rest = ''
  for (;;) {
    const { value, done } = await reader.read()
    if (done) break
    rest += decoder.decode(value, { stream: true })
    let end = rest.indexOf('\n')
    while (end >= 0) {
      onLine(rest.slice(0, end))
      rest = rest.slice(end + 1)
      end = rest.indexOf('\n')
    }
  }
}

/// A watch that runs, in a folder of its own.
class Running {
  readonly lines: string[] = []
  readonly errors: string[] = []
  private readonly child: ReturnType<typeof Bun.spawn>

  constructor(readonly folder: string, args: readonly string[]) {
    // The binary that runs this test, not `bun` from PATH: there it can be a shim that starts the
    // real process and exits alone when it is killed, and the watch would outlive the test.
    this.child = Bun.spawn([process.execPath, ENTRY, 'build', ...args, '--watch'], {
      cwd: folder,
      stdout: 'pipe',
      stderr: 'pipe',
    })
    void pump(this.child.stdout as ReadableStream<Uint8Array>, (line) => this.lines.push(line))
    void pump(this.child.stderr as ReadableStream<Uint8Array>, (line) => this.errors.push(line))
  }

  /// Wait until the watch said its `count`-th line. It fails when the watch ends, or stays quiet.
  async built(count: number): Promise<void> {
    const until = performance.now() + LIMIT_MS
    while (this.lines.length < count) {
      if (performance.now() > until || this.child.exitCode !== null) {
        throw new Error(
          `the watch said ${this.lines.length} lines, not ${count}: ${this.lines.join(' | ')} / ${this.errors.join(' | ')}`,
        )
      }
      await sleep(10)
    }
  }

  /// The lines after the quiet window.
  async settled(): Promise<number> {
    await sleep(QUIET_MS)
    return this.lines.length
  }

  /// Write a file of the folder with its text changed by `change`.
  edit(name: string, change: (text: string) => string): void {
    const before = readFileSync(join(this.folder, name), 'utf8')
    const after = change(before)
    expect(after, `${name}: the edit changes the text`).not.toBe(before)
    writeFileSync(join(this.folder, name), after)
  }

  /// Save as an editor does: a new file under a temporary name, then a rename over the old one.
  saveByRename(name: string, change: (text: string) => string): void {
    const before = readFileSync(join(this.folder, name), 'utf8')
    const after = change(before)
    expect(after, `${name}: the save changes the text`).not.toBe(before)
    writeFileSync(join(this.folder, `${name}.swp`), after)
    renameSync(join(this.folder, `${name}.swp`), join(this.folder, name))
  }

  async stop(): Promise<void> {
    this.child.kill()
    await this.child.exited
  }
}

const running: Running[] = []
afterEach(async () => {
  for (const watch of running.splice(0)) await watch.stop()
})

/// Start a watch in a new folder that holds a copy of the guide scene, its road and its atlas. The
/// outputs go beside the scene. With `imports`, the scene takes one function from `./lib.moveby`.
async function start(imports = false): Promise<Running> {
  const folder = mkdtempSync(join(SCRATCH, 'scene-'))
  cpSync(GUIDE, folder, { recursive: true })
  const main = join(folder, 'main.moveby')
  if (imports) {
    writeFileSync(
      main,
      `import { twice } from "./lib.moveby"\n${readFileSync(main, 'utf8').replace('x = 12,', 'x = twice(6),')}`,
    )
    writeFileSync(join(folder, 'lib.moveby'), 'let twice x = x * 2\n')
  }
  const watch = new Running(folder, ['main.moveby', 'road.json', 'atlas.json'])
  running.push(watch)
  await watch.built(1)
  await sleep(SETTLE_MS)
  return watch
}

const SCENE = 'main.moveby'
const shiftX = (from: string, to: string) => (text: string) => text.replace(`x = ${from},`, `x = ${to},`)

it('two scene edits within 50 ms give one rebuild', async () => {
  const watch = await start()
  watch.edit(SCENE, shiftX('12', '13'))
  watch.edit(SCENE, shiftX('13', '14'))
  await watch.built(2)
  expect(await watch.settled()).toBe(2)
})

it('a road edit gives one rebuild', async () => {
  const watch = await start()
  watch.edit('road.json', (text) => text.replace('"length": 400', '"length": 500'))
  await watch.built(2)
  expect(await watch.settled()).toBe(2)
})

it('an edit of an imported file gives one rebuild', async () => {
  const watch = await start(true)
  watch.edit('lib.moveby', (text) => text.replace('* 2', '* 3'))
  await watch.built(2)
  expect(await watch.settled()).toBe(2)
})

it('an edit of the font file gives one rebuild', async () => {
  const watch = await start()
  watch.edit('minecraft_fnt.json', (text) => text.replace('"base": 12,', '"base": 13,'))
  await watch.built(2)
  expect(await watch.settled()).toBe(2)
})

it('two saves by temporary file and rename give two rebuilds', async () => {
  const watch = await start()
  watch.saveByRename(SCENE, shiftX('12', '13'))
  await watch.built(2)
  await sleep(SETTLE_MS)
  watch.saveByRename(SCENE, shiftX('13', '14'))
  await watch.built(3)
  expect(await watch.settled()).toBe(3)
})

it("the build's own writes give no rebuild", async () => {
  // The outputs are in the watched folder: the build wrote three files there, by a temporary file and
  // a rename each. None of them is a file of interest.
  const watch = await start()
  expect(await watch.settled()).toBe(1)
  // The rebuild writes them again.
  watch.edit(SCENE, shiftX('12', '13'))
  await watch.built(2)
  expect(await watch.settled()).toBe(2)
  expect(watch.errors).toEqual([])
  expect(readdirSync(watch.folder).filter((name) => name.endsWith('.tmp'))).toEqual([])
  expect(readdirSync(watch.folder).sort()).toEqual([
    'atlas.json',
    'main.moveby',
    'minecraft_fnt.json',
    'road.json',
    'scene.wasm',
    'track.bin',
    'track.d.ts',
  ])
})

it('a build that fails prints its diagnostics, and the next save builds again', async () => {
  const watch = await start()
  // A name the language does not know.
  watch.edit(SCENE, (text) => text.replace('x = 12,', 'x = nope,'))
  await watch.built(2)
  expect(await watch.settled()).toBe(2)
  expect(watch.errors.join('\n')).toContain('SCENE_COMPILE')
  watch.edit(SCENE, (text) => text.replace('x = nope,', 'x = 12,'))
  await watch.built(3)
  expect(await watch.settled()).toBe(3)
})

// ── The watch never goes dead ─────────────────────────────────────────────────────────────────────

it('an imported file that was not there builds when it appears', async () => {
  const folder = mkdtempSync(join(SCRATCH, 'scene-'))
  cpSync(GUIDE, folder, { recursive: true })
  const main = join(folder, SCENE)
  writeFileSync(
    main,
    `import { twice } from "./lib.moveby"\n${readFileSync(main, 'utf8').replace('x = 12,', 'x = twice(6),')}`,
  )
  // The first build fails: the language says that the file resolves to no file.
  const watch = new Running(folder, ['main.moveby', 'road.json', 'atlas.json'])
  running.push(watch)
  await watch.built(1)
  await sleep(SETTLE_MS)
  expect(watch.lines[0]).toMatch(/^\d\d:\d\d:\d\d  1 diagnostic  /)
  expect(watch.errors.join('\n')).toContain('SCENE_COMPILE')
  // The author writes the file. It is a file of interest, so the watch sees it appear.
  writeFileSync(join(folder, 'lib.moveby'), 'let twice x = x * 2\n')
  await watch.built(2)
  expect(watch.lines[1]).toMatch(/^\d\d:\d\d:\d\d  track\.bin \d+ B, scene\.wasm \d+ B, track\.d\.ts \d+ B  /)
  expect(await watch.settled()).toBe(2)
})

it('a font file that was not there builds when it appears', async () => {
  const folder = mkdtempSync(join(SCRATCH, 'scene-'))
  cpSync(GUIDE, folder, { recursive: true })
  const font = readFileSync(join(folder, 'minecraft_fnt.json'), 'utf8')
  // The atlas names a font that is not there yet.
  writeFileSync(join(folder, 'atlas.json'), readFileSync(join(folder, 'atlas.json'), 'utf8').replace('minecraft_fnt.json', 'font.json'))
  rmSync(join(folder, 'minecraft_fnt.json'))
  const watch = new Running(folder, ['main.moveby', 'road.json', 'atlas.json'])
  running.push(watch)
  await watch.built(1)
  await sleep(SETTLE_MS)
  expect(watch.errors[0]).toMatch(/^font\.json  FONT_SCHEMA  cannot read the file: ENOENT$/)
  writeFileSync(join(folder, 'font.json'), font)
  await watch.built(2)
  expect(watch.lines[1]).toMatch(/^\d\d:\d\d:\d\d  track\.bin \d+ B, scene\.wasm \d+ B, track\.d\.ts \d+ B  /)
  expect(await watch.settled()).toBe(2)
})

it('a named file that goes away during the watch, and comes back, builds again', async () => {
  const watch = await start()
  const road = readFileSync(join(watch.folder, 'road.json'), 'utf8')
  rmSync(join(watch.folder, 'road.json'))
  await watch.built(2)
  await sleep(SETTLE_MS)
  // One line per build, also for a build that could not read a file (decision 7).
  expect(watch.lines[1]).toMatch(/^\d\d:\d\d:\d\d  not built: a file cannot be read  \d+ ms$/)
  expect(watch.errors.at(-1)).toBe('moveby build: cannot read road.json: ENOENT')
  writeFileSync(join(watch.folder, 'road.json'), road)
  await watch.built(3)
  expect(watch.lines[2]).toMatch(/^\d\d:\d\d:\d\d  track\.bin \d+ B, scene\.wasm \d+ B, track\.d\.ts \d+ B  /)
  expect(await watch.settled()).toBe(3)
})

/// A scene that takes one function from `./lib/more.moveby`: a file in a folder of its own.
function importFromFolder(folder: string): void {
  const main = join(folder, SCENE)
  writeFileSync(
    main,
    `import { twice } from "./lib/more.moveby"\n${readFileSync(main, 'utf8').replace('x = 12,', 'x = twice(6),')}`,
  )
}

const SIZES = /^\d\d:\d\d:\d\d  track\.bin \d+ B, scene\.wasm \d+ B, track\.d\.ts \d+ B  \d+ ms$/

it('an imported file in a folder that is not there yet builds when the folder and the file appear', async () => {
  // `fs.watch` cannot watch a folder that is not there. So the scene's folder watches for the folder's
  // own name.
  const folder = mkdtempSync(join(SCRATCH, 'scene-'))
  cpSync(GUIDE, folder, { recursive: true })
  importFromFolder(folder)
  const watch = new Running(folder, ['main.moveby', 'road.json', 'atlas.json'])
  running.push(watch)
  await watch.built(1)
  await sleep(SETTLE_MS)
  expect(watch.lines[0]).toMatch(/^\d\d:\d\d:\d\d  1 diagnostic  /)
  expect(watch.errors.join('\n')).toContain('SCENE_COMPILE')
  mkdirSync(join(folder, 'lib'))
  writeFileSync(join(folder, 'lib', 'more.moveby'), 'let twice x = x * 2\n')
  await watch.built(2)
  expect(watch.lines[1]).toMatch(SIZES)
  expect(await watch.settled()).toBe(2)
})

it('a folder of an imported file that goes away, and comes back, builds again', async () => {
  const folder = mkdtempSync(join(SCRATCH, 'scene-'))
  cpSync(GUIDE, folder, { recursive: true })
  importFromFolder(folder)
  mkdirSync(join(folder, 'lib'))
  writeFileSync(join(folder, 'lib', 'more.moveby'), 'let twice x = x * 2\n')
  const watch = new Running(folder, ['main.moveby', 'road.json', 'atlas.json'])
  running.push(watch)
  await watch.built(1)
  await sleep(SETTLE_MS)
  // The scene's folder sees `lib` go. The build that follows cannot find the import.
  rmSync(join(folder, 'lib'), { recursive: true })
  await watch.built(2)
  expect(watch.lines[1]).toMatch(/^\d\d:\d\d:\d\d  1 diagnostic  /)
  await sleep(SETTLE_MS)
  mkdirSync(join(folder, 'lib'))
  writeFileSync(join(folder, 'lib', 'more.moveby'), 'let twice x = x * 2\n')
  await watch.built(3)
  expect(watch.lines[2]).toMatch(SIZES)
  expect(await watch.settled()).toBe(3)
})

it('a named file that is not there at the start is a usage error, also with --watch', async () => {
  const folder = mkdtempSync(join(SCRATCH, 'scene-'))
  cpSync(GUIDE, folder, { recursive: true })
  const err: string[] = []
  const code = await run(['main.moveby', 'no-road.json', '--watch'], {
    cwd: folder,
    out: () => {},
    err: (line) => err.push(line),
  })
  expect(code).toBe(2)
  expect(err[0]).toBe('moveby build: cannot read no-road.json: ENOENT')
})

// ── The images of the atlas (atlas-pack) ──────────────────────────────────────────────────────────

/// A PNG of 2 × 2 pixels of one grey.
const grey = (level: number): Uint8Array =>
  encodePng(2, 2, Uint8Array.from({ length: 16 }, (_, at) => (at % 4 === 3 ? 255 : level)))

const WITH_SHEET = /^\d\d:\d\d:\d\d  track\.bin \d+ B, scene\.wasm \d+ B, track\.d\.ts \d+ B, sprites\.png \d+ B  /

/// Start a watch on a copy of the guide scene whose sprite grid has one cell, from `image`. `write`
/// says whether the image is there at the start.
async function startWithCell(image: string, write: boolean): Promise<Running> {
  const folder = mkdtempSync(join(SCRATCH, 'scene-'))
  cpSync(GUIDE, folder, { recursive: true })
  const atlas = JSON.parse(readFileSync(join(folder, 'atlas.json'), 'utf8'))
  atlas.sprites.cells = [{ cell: 0, image }]
  writeFileSync(join(folder, 'atlas.json'), JSON.stringify(atlas))
  mkdirSync(join(folder, 'art'))
  if (write) writeFileSync(join(folder, image), grey(10))
  const watch = new Running(folder, ['main.moveby', 'road.json', 'atlas.json'])
  running.push(watch)
  await watch.built(1)
  await sleep(SETTLE_MS)
  return watch
}

it('a save of one image gives one rebuild, and the sheet it writes gives none', async () => {
  const watch = await startWithCell('art/tree.png', true)
  expect(watch.lines[0]).toMatch(WITH_SHEET)
  const before = readFileSync(join(watch.folder, 'sprites.png'))
  writeFileSync(join(watch.folder, 'art', 'tree.png'), grey(200))
  await watch.built(2)
  expect(watch.lines[1]).toMatch(WITH_SHEET)
  expect(await watch.settled()).toBe(2)
  expect(readFileSync(join(watch.folder, 'sprites.png')).equals(before)).toBe(false)
  expect(readdirSync(watch.folder).filter((name) => name.endsWith('.tmp'))).toEqual([])
  expect(watch.errors).toEqual([])
})

it('an image that was not there builds when it appears', async () => {
  const watch = await startWithCell('art/tree.png', false)
  expect(watch.errors[0]).toBe('art/tree.png  ATLAS_IMAGE  cannot read the file: ENOENT')
  writeFileSync(join(watch.folder, 'art', 'tree.png'), grey(10))
  await watch.built(2)
  expect(watch.lines[1]).toMatch(WITH_SHEET)
  expect(await watch.settled()).toBe(2)
})

it('a source image with the name of an output, in another folder, is watched', async () => {
  // `art/sprites.png` is the author's file. The build writes `sprites.png` beside the scene.
  const watch = await startWithCell('art/sprites.png', true)
  writeFileSync(join(watch.folder, 'art', 'sprites.png'), grey(200))
  await watch.built(2)
  expect(await watch.settled()).toBe(2)
})

it('an image that the build would write is refused once, with no loop', async () => {
  const folder = mkdtempSync(join(SCRATCH, 'scene-'))
  cpSync(GUIDE, folder, { recursive: true })
  const atlas = JSON.parse(readFileSync(join(folder, 'atlas.json'), 'utf8'))
  atlas.sprites.cells = [{ cell: 0, image: 'sprites.png' }]
  writeFileSync(join(folder, 'atlas.json'), JSON.stringify(atlas))
  writeFileSync(join(folder, 'sprites.png'), grey(10))
  const watch = new Running(folder, ['main.moveby', 'road.json', 'atlas.json'])
  running.push(watch)
  await watch.built(1)
  expect(await watch.settled()).toBe(1)
  expect(watch.errors[0]).toContain('the build writes this file')
})
