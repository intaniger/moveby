# Task: moveby-build — `moveby build`: two inputs in, three outputs out, no person in the loop

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`. The language is
> moveby-lang, at `~/works/ride`. Its user guide is `~/works/ride/guide/`, read at `89a7840`.

## Status — latest (2026-12-02)

`implemented`. All four phases are built and pass their test gates. Tiger's executive order of
2026-12-02 is the T3 + T4 of this row. Each phase advanced on its test gate alone. Its comprehension
question went into the debt `D` (below, "Comprehension questions"): D41–D44. Open Questions: *None*.
Q50–Q56 are decisions 82–89, and Tiger confirmed the seven readings the same day. The row is not
reviewed (T8 is Tiger's to ask for), and nothing is pushed.

**Phase 4 is verified (2026-12-02).** `--watch` builds again after each burst of saves: one build for
two saves inside 50 ms, one for a road, an imported file or the font file, two for two saves by
temporary file and rename, and none for the build's own writes. Gate: 786 Rust (262 × 3), 71 wasm, 189
bun, `tsc` green in both packages, clippy 0 in three flavors. The `bun` suite takes 20 s. It took 6 s
before this row. The 13 tests of the watch take 17 s of it: each one runs the real command as a child
process.

Phase 4 differs from the letter of this plan in these places. Tiger can reverse each one at review.

- Three modules, not one. `shell.ts` is the shell of one build (`buildOnce`): read, build, print, write.
  `command.ts` reads the arguments, then runs one build or the watch. `watch.ts` is the watch. The
  single command and the watch call the same `buildOnce`. With one module, `command.ts` and the watch
  would import each other.
- The watch follows the files that the last build **asked for**, found or not (decision 14 says "the
  files that the last build read"). So it sees a missing import appear, a missing font file appear,
  and a named file come back. Without this, the watch went dead in each of the three cases.
- A folder of interest that is not there cannot be watched: `fs.watch` throws. Its parent watches for
  the folder's own name. A watched folder is also a name of interest in its parent. So a folder that
  goes away, and one that comes back, each start a build. A folder with two folders missing above it
  is watched after the next build.
- A build that cannot read a file says its line on stdout too: `not built: a file cannot be read`. One
  line per build (decision 7) holds for the single command too.
- An event that names no file is dropped. On this machine every event names one (measured). A rebuild
  that the build itself caused would never end.
- `run(args, io, control)` takes the compiler and an `AbortSignal` in `control`. The signal stops the
  watch. The command itself has no handler for Ctrl-C: the process ends, as before.
- The watch test runs the real entry as a child process. It starts it with `process.execPath`, not with
  `bun` from `PATH`: on Tiger's machine that is a shim, and a killed shim leaves the watch running.
  The first version of the test left 28 watchers on the machine. They were killed, and the test was
  fixed.
- The tests go past the plan's six: a build that fails and the next save; an imported file in a folder
  that is not there yet; a folder that goes away and comes back; a missing import that appears; a
  missing font file that appears; a named file that goes away and comes back; a missing named file at
  the start exits `2`.

**Phase 3 is verified (2026-12-02).** Each code prints its line and exits `1`. A bad argument exits `2`.
After an error the three outputs of the last good build are unchanged, and no temporary file is left.
Gate: 786 Rust (262 × 3), 71 wasm, 176 bun (149 + 27), `tsc` green in both packages, clippy 0 in three
flavors.

Phase 3 differs from the letter of this plan in these places. Tiger can reverse each one at review.

- One diagnostic is one physical line. `diagnosticLine` folds the whitespace of a message: the
  language's message of a syntax error holds line breaks.
- `run(args, io, control)` takes the compiler in `control`. Three codes cannot come from the real
  compiler, so their tests stand in for it: `SCENE_VERIFY` (the compiler never writes such bytecode),
  `SCENE_INTERNAL` (a throw), and `SCENE_HOST` for a module with no host table. `SCENE_COMPILE`,
  `SCENE_DEPTH` and `SCENE_LIMIT` are measured on the real compiler.
- The `SCENE_DEPTH` scene is made by the test, not kept as a file. It is a chain of 1200 `let`
  functions of 24 parameters each. The language's stack bound is 248 588 bytes. A plain chain crosses
  it at 5177 calls and takes 2.3 s to compile. This shape crosses it at 1089 and takes about 1 s.
- A field tile with no `atlas.json` prints `ATLAS_MISSING` at the JSON path of the first side in the
  road that names a tile.
- The tests go past the plan's list in five places: a syntax error, four more ways a font file can be
  wrong, the tile, the entry as a child process (the subcommand, the exit code), and a build that fails
  after a good one.

**Phase 2 is verified (2026-12-02).** `moveby build` builds the `guide` scene from the scene, the road
and `atlas.json`. The same inputs give the same three files on both roads. The built `scene.wasm` is
the committed `guide` module byte for byte. `loadTrack` loads the built track with it, and 50 frames
give the language's own values. The TEXT section equals the one of `SCENE_TRACK`, and so does the
SCENERY section. Gate: 786 Rust (262 × 3), 71 wasm, 149 bun (144 + 5), `tsc` green in both packages,
clippy 0 in three flavors. Measured under bun 1.3.10: the first compile 39 ms, the next 12 ms. The
dependency is ride `d694e20` (= `origin/main`). The guide was read at `89a7840`, and no compiler
source changed between the two.

Phase 2 differs from the letter of this plan in these places. Tiger can reverse each one at review.

- The compiler is an input of the core: `build(inputs, compiler)`. `src/language.ts` holds the real
  one, and only the command and the tests import it. So the core loads no compiler.
- The command needs the types of Node's API. `@types/node` is a devDependency of this package, and its
  `tsconfig.json` names it. No package had them before.
- `packages/engine-binding/package.json` exports `./errors`. The build reads the message of an engine
  code from its one home (`CORE_ERRORS`), and it does not import the GL passes.
- The two sentences that turn a validator fault into a path and a message moved from `road.ts` to
  `src/schema.ts`. The reader of the atlas shares them. The 21 tests of the road reader still pass.
- An engine refusal at the encode step is a diagnostic with the engine's own code, `WIRE_GLYPH_METRIC`,
  on the font file. The list of codes in Requirement 5 did not have it. It is the one refusal that a
  build can reach: an atlas side of the font that is not a power of two, or a glyph past 256 pixels.
- A named file that cannot be read exits `2`. The font file that `atlas.json` names is different: when
  it cannot be read, the line is `FONT_SCHEMA` and the exit is `1`. The author did not name that file.
- The command prints one line per build on stdout: the time, then the sizes, or the count of the
  diagnostics. The diagnostics go to stderr, one line each. The plan gives this line for `--watch`
  only (Decision 7). One build prints it too.
- The test file has five tests, not four. The fifth pins that the built `scene.wasm` is the committed
  module.
- `bun` links a package's `bin` for the packages that depend on it. Nothing depends on this one, so
  `bun run moveby` finds nothing at the root. In this repository the command runs by its path:
  `bun packages/moveby-build/src/cli.ts build …`. The `bin` field is for the published package
  (`lib-package`).

**Phase 1 is verified (2026-12-02).** `encode_track_bytes` writes the whole track. Beside the numbers
of the road, it takes the sprite grid and the font. A road with neither gives the bytes it gave: the
three committed road fixtures do not change. Gate on `11f22c2` and Phase 1: 786 Rust (262 × 3), 71
wasm, 144 bun, `tsc` green in both packages, clippy 0 in three flavors, goldens unblessed. The `.d.ts`
of `dist/` and of `dist-core/` is byte-identical to the base. `dist-tooling/wasm_engine.d.ts` differs
in one function. `dist-tooling/` is 63 122 → 64 903 B.

The build differs from the letter of this plan in these places. Tiger can reverse each one at review.

- The rename touches 11 files, not 10. A comment in `packages/wasm-engine/Cargo.toml` named the export.
- `FieldGrid` is `AtlasGrid` (`src/encode.ts`). The sprites' grid has the same four keys.
  `encodeTrack(road, parts)` takes the two optional parts in one object, `TrackParts`.
- The export has two more arguments. Both are typed arrays. `sprite_grid` is a `Uint32Array`: empty, or
  four numbers. `font` is a `Float32Array`: empty, or the header, then eight numbers per glyph. An empty
  array says that the track has no such section.
- The glyph derive is `text_from_font`, in `config_wire.rs`, beside `encode_track`. The other home was
  `layers/text/wire.rs`. Module placement is Tiger's decision.
- The page `.wasm` files have the sizes of the base and other bytes. In `dist-core/` the data is
  identical. Three sibling functions are emitted in another order, and the calls that reach them
  follow. In `dist/` one string of four bytes, `"font"`, moved to the head of the string table: LLVM
  merged the key that `decode.rs` reads with the same literal in `text_of_font`, which is dead code in
  that flavor. Each pointer to it follows. No instruction changed its opcode. Each function kept its
  size. The bun tests passed against the new `dist/`, with no bless.

Known limits of Phase 1, not fixed here (road-file keeps the same two for its lanes and fields):

- The encoder does not run the rules of the engine. A sprite atlas whose pixels are not a whole number
  of cells builds. The page refuses it at load (`SCENERY_ATLAS`, rule O1).
- A font with a glyph rect of size zero builds. Many BMFonts have one, for the space. The page refuses
  it at load (`TEXT_GLYPH`, rule T2). Two glyphs of one id are refused there too (`TEXT_GLYPH_DUP`,
  rule T3).

---

## Summary

Today the only producer of a shipped `.bin` is the studio's Export button
(`apps/studio/components/ExportPanel.tsx:127`): a person in a browser stands in the loop twice, once to
load each compile and once to export it (map §11.1). Tiger decided that the studio is a preview, never
a step in authoring (decision 4). This RFC adds the command `moveby build scene.moveby road.json [atlas.json]`.
The command compiles the scene with moveby-lang. The binding's `checkScene` checks the module. The
engine's `tooling` export writes the whole track. The command writes `track.bin`, `scene.wasm` and
`track.d.ts`. With `--watch`, it builds again on each save. The same inputs give the same bytes.
**The cost:** this row writes an engine sector (`decode`), so it waits for the rows that hold it. The
command runs on bun only. Each machine needs SSH access to the private language repository.

---

## Context

**The loop today and after** (map §11.1, §11.2;
[08-the-studio.md](~/works/interactive-resume/docs/engine-library/08-the-studio.md)):

```
 today   edit .beat ─► watch.mjs ─► RoadProject JSON ─► (person) studio import ─► preview
                                                         (person) Export button ─► .bin

 after   edit scene.moveby / road.json ─► moveby build --watch ─► track.bin · scene.wasm · track.d.ts
                                                                        │
                                                    page and studio preview reload the files
```

- **Three inputs, side by side** (decisions 6 and 46, H3). The scene does not name its road or its
  `atlas.json`.
- **Every page has the scene and the road.** The route is required, because the camera follows it
  (decision 28). The scene is required, because it holds the state and the camera's values. A page that
  draws scenery only still has a road file with a route, and lists no `road()`.
- **beat-lang's watch mode** uses `fs.watch` on each input (`packages/beat-lang/watch.mjs:29`). It has no
  outputs other than JSON on stdout.

**The build path after this RFC.**

```
 scene.moveby ─► compileSource(text, uri, { resolve }) ─► bytecode ─► toWasm ─► scene.wasm
 (+ the files it imports)  moveby-lang, git dependency, bun          │
                                                                     ▼ moveby.host section
                                                   readHostTable ─► checkScene ─► the scene's needs
                                                   (engine-binding)  trackTypes ─► track.d.ts
                                                                               │ assets? signs?
 road.json  ─► readRoad ───────────┐                                           │
 atlas.json ─► the sprite grid ────┤                                           │
            ─► the field grid ─────┼──► encode_track_bytes (tooling flavor) ◄──┘
            ─► font.fnt.json ──────┘    ROUTE v2 · LANES · FIELD · SCENERY (grid) · TEXT (font)
               (BMFont, by path)                         │ one v5 frame, tags ascending
                                                         ▼
                                                     track.bin
```

**What each input gives:**

| Input | Gives | Source |
|---|---|---|
| `scene.moveby`, with the files it imports | `scene.wasm`; `track.d.ts`; the list of assets and signs, which tells the build whether `atlas.json` is needed | moveby-lang (`compileSource`, `toWasm`); `scene-wasm-handoff` (`checkScene`, `trackTypes`) |
| `road.json` | the route, the lanes, the fields; the names of the field tiles | `packages/moveby-build/src/road.ts` (`readRoad`) |
| `atlas.json`, only when used (decision 55) | the sprite grid (SCENERY), the field tiles' grid (FIELD, decision 81), and the path of a BMFont file (TEXT) | decisions 46, 55, 83, 84 |

**What the track holds, and what it does not hold.**

- **No placed rows** (decision 66). The page's engine derives them from the module at load. The SCENERY
  section holds the atlas grid only. The TEXT section holds the font only. A track with placed rows is
  `SCENE_TRACK` at load.
- **No asset cell and no asset size.** The page gives them at load, with `asset()` (decision 77). So the
  build cannot check a cell against the grid. `loadTrack` does: `Engine.first_asset_outside_grid`
  (`packages/engine-binding/src/scene-module.ts`, `loadTrack`).
- **No value check** (decision 73). The build does not run the module. It does not check that the pivot
  or the colour reads no dynamic input (decision 75, Q43 = (d)). A value is checked at the frame only.

**What the engine wrote before this RFC.** `encode_road` gave ROUTE, LANES and FIELD. It passed
`scenery: None` and `text: None`. The SCENERY and TEXT writers existed (`write_scenery`, `write_text`),
and `encode` called them (`packages/wasm-engine/src/config_wire.rs:122`). Only the studio flavor's
`encode_config_bytes` reached them, and its route was always the polyline form. Phase 1 widened the
export: it is `encode_track` now (`config_wire.rs:219-356`).

**What the language gives the build** (guide `compiling.md`, `running.md`, `many-files.md`):

- `compileSource` returns `ok: false` with `errors` for a mistake. Each error is `{ message, at? }`. It
  has no code. `at` can be a name, a `file:line`, an empty string, or absent. The guide says: "It is not
  reliably a location. … do not parse `at`" (`compiling.md`, "Errors and warnings").
- The manifest gives each output's `at` as `file:line`, with no column (`compiling.md`, "The manifest").
- `toWasm` returns `ok: false` with a `diagnostic` when a program is too deep (`'depth'`), is over a limit
  of the WebAssembly engine, or breaks a rule of the verifier (`running.md`, "`toWasm`").
- The compiler opens no file. The caller gives `resolve(path, importer)` (`many-files.md`). So a scene can
  read more files than the one on the command line.
- The package name does not resolve from a build of ride (known issue B1, `troubleshooting.md`).

**How the compiler loads, measured on 2026-12-02** (bun 1.3.10, Node 22.23.5, ride `89a7840`; the
`guide` scene gives a 1037-byte module):

| Load | bun | Node 22 |
|---|---|---|
| `git+ssh://…moveby-lang.git#89a7840`, then `import 'moveby-lang'` | fails: `exports` points at `out/`, which git does not hold | fails, the same |
| the same, with ride's `"bun": "./src/index.ts"` export (tried in a copy of ride) | works, the same bytes | fails: Node strips no types under `node_modules` |
| ride's source, nesting depth 60 / 200 / 400 | works / works / `ok: false` | — |
| ride's source, nesting depth 800 | **throws** a `TypeError` | — |

The `github:` short form fails with 404, because the repository is private. A `git+ssh://` URL
installs, and `bun.lock` holds the full commit hash.

**Foundations.** This RFC writes the `decode` sector: it widens a `#[wasm_bindgen]` export.
`ENGINE_FOUNDATIONS.md` §6 asks an RFC that adds a `#[wasm_bindgen]` export to declare its build flavor
(Decision 9).

---

## Decision

1. **The command.**

   ```
   moveby build <scene.moveby> <road.json> [atlas.json] [--out <dir>] [--watch]
   ```

   Outputs go to `--out` (default: the scene file's folder): `track.bin`, `scene.wasm`, `track.d.ts`.
   The scene and the road are required (decision 28). Without one of them, the build exits `2`.
2. **`atlas.json` only when used** (decision 55). The build needs it when one of these is true. Each
   case has one source:
   - the scene binds an asset: a using leaf of the group `moveby.asset` (`checkScene`, `plan.assets`);
   - the scene has a sign: a `text(...)` object. The binding calls it a label (`checkScene`,
     `plan.labels`);
   - the road names a field tile (`readRoad`).

   Without `atlas.json`, the build exits `1` and names the first asset, sign or tile that needs it.
3. **One pure core, one thin shell.** `build(inputs) → { files } | { diagnostics }` does all the work. It
   reads no file and writes no file. Its inputs are the three texts, the font text, and a resolver for
   the scene's other files. The command reads the files, calls the core, and writes the results. The
   studio preview (`studio-preview`) can call the same core.
4. **The scene path.** `compileSource` with a resolver that reads from disk, then `toWasm`, then
   `readHostTable` and `checkScene` on the module's `moveby.host` section, then `trackTypes`. The build
   does no lowering. It does not import the language's runtime (`init`, `loadWasm`).
5. **Diagnostics.** Each one has a code, a file, the location that its source gives, and a message. The
   command prints them and exits `1`. A usage error exits `2`.
6. **Atomic writes.** Each output is written to a temporary name in the same folder, then renamed. A dev
   server never reads half a file. When any input has an error, the build writes no output, and the last
   good files stay. POSIX `rename()` replaces the target in one step for a reader (Tier 2). **The cost:**
   the three renames are three steps, not one. A page that loads between two renames can get a new file
   beside an old one. One more reload fixes it.
7. **`--watch`** uses `fs.watch` (the beat-lang precedent), with a 50 ms debounce. It prints one line per
   build: the time and the sizes, or the diagnostics.
8. **Deterministic.** The same inputs give the same bytes, from the same compiler commit. A test builds
   twice and compares. The language guide does not state that `toWasm` is byte-stable. The test measures
   it.
9. **The export writes the whole track, and its name says so** (decision 82; Tiger: Q50 = (a), owner
   A, rename). `encode_road_bytes` becomes `encode_track_bytes`. It also takes the sprite grid and the
   font. It gives ROUTE, LANES, FIELD, SCENERY and TEXT in one v5 frame. An empty sprite grid gives no
   SCENERY section. An empty font gives no TEXT section. So a road with neither gives the same bytes as
   today. The native `encode_road` becomes `encode_track`, and `encodeRoad` becomes `encodeTrack`. The
   export stays in the `tooling` flavor only (`ENGINE_FOUNDATIONS.md` §6 hook). It stays the one export of
   that flavor. Decision 79 holds, with the new name. `dist/` and `dist-core/` do not have it.
   **This row builds the change** (Phase 1). **The cost:** this row writes `decode`, and all of it parks
   behind each row that holds `decode` and is not `approved`. One review holds Rust codec work and
   TypeScript command work. The rename touches 10 files and the text of `road-file.md`.
10. **`atlas.json` has a schema, and the font is a BMFont file** (decisions 83 and 84, Q51a = (a),
    Q51b = (b)). `packages/moveby-build/atlas.schema.json` describes `atlas.json`. `ajv` reads it at build,
    as it reads `road.schema.json` (decision 80). The keys are `sprites` (a grid), `fields` (a grid) and
    `font` (a path). Each one is optional. A grid has the keys of `FieldGrid` (`src/encode.ts`). The font
    file is the BMFont JSON that a font tool writes (`apps/studio/public/minecraft_fnt.json`). The build
    converts it. **The cost:** a fourth file, and a converter beside the studio's
    (`apps/studio/lib/font.ts`, `bmfontToGlyphTable`).
    *Claude's reading, confirmed by Tiger 2026-12-02:*
    - *TypeScript passes the BMFont numbers to Rust as typed arrays: `scaleW`, `scaleH`, `lineHeight`,
      `base`, then per glyph `id`, `x`, `y`, `width`, `height`, `xoffset`, `yoffset`, `xadvance`. Rust
      computes `u0 = x / scaleW` and the other three. This follows `road-file` Decision 8 ("JavaScript
      validates. Rust encodes."). The derive then has one home in the build, beside the wire's own check
      (`layers/text/wire.rs`, `is_pot_scale`, `GlyphMetric`).*
    - *The font path is relative to the folder of `atlas.json`. The command keeps three arguments.*
    - *A schema checks the BMFont fields that the build reads. It requires `pages` = 1. The build ignores
      `kernings`, because the engine has no kerning.*
11. **One code per class of language fault** (decision 85, Q52 = (b)): `SCENE_COMPILE` (a compile error),
    `SCENE_DEPTH` (`toWasm` kind `'depth'`), `SCENE_LIMIT` (the three limit kinds, its kind in the
    message), `SCENE_VERIFY` (kind `'verify'`, its `diagnostic.code` in the message). **The cost:** a new
    class in the language needs a new code here.
    *Claude's reading, confirmed by Tiger 2026-12-02: a throw from `compileSource` or `toWasm` is a fifth class,
    `SCENE_INTERNAL`. The build catches it, prints it, and exits `1`. The throw at depth 800 goes to
    ride's board (Tiger).*
12. **The line shape is the most that the source gives** (decisions 86 and 88, Q53 = (a), Q55 = (a)):

    | Source | Line |
    |---|---|
    | a road fault | `<road file>#/json/path  CODE  message` (`RoadError.path`) |
    | a fault in `atlas.json` or in the font file | `<file>#/json/path  ATLAS_SCHEMA` or `FONT_SCHEMA`  `message` (the path that `ajv` gives) |
    | no `atlas.json`, or no key, for a need | `<file of the need>[:line]  ATLAS_MISSING  message`, which names the asset, the sign or the tile |
    | a `checkScene` fault on an object | `file:line  CODE  message` (the manifest's `at` of that object) |
    | a `checkScene` fault on no object (`SCENE_POSITION`), a compile error, a `toWasm` refusal | `file  CODE  message`. The language's `at` stays inside the message |

    The build reads the object from the `checkScene` message. The message puts it before the first `:`
    (`SCENE_KIND`, `SCENE_ASSET`, `SCENE_PROPERTY`), or gives a leaf path (`SCENE_NAME`). The build maps a
    leaf to its object with `firstLeaf` and `leafCount`, never by a split at a dot. **The cost:** a
    second home for the message format, and an editor's problem matcher must take an optional line. A
    Phase 3 test pins the read for each code, so a change of wording turns a test red.
    *Claude's reading, confirmed by Tiger 2026-12-02: when the read finds no object, the line prints the file only.*
    *Claude's reading, confirmed by Tiger 2026-12-02: the codes `ATLAS_SCHEMA`, `ATLAS_MISSING` and `FONT_SCHEMA`.*
13. **The compiler is a git dependency** (decision 87, Q54 = (d)). `packages/moveby-build/package.json`
    names `"moveby-lang": "git+ssh://git@github.com/intaniger/moveby-lang.git#<commit>"`. ride's
    `exports` gets `"bun": "./src/index.ts"`, so `import 'moveby-lang'` loads the source with no build.
    `bun.lock` pins the commit. **The cost:**
    - The command runs on bun only. Node 22 needs a loader (`tsx` and `--conditions=bun`).
    - Each machine that installs moveby needs SSH access to the private repository, CI too.
    - Each change of the language needs a push in ride and a new commit hash here.
    - An edit of ride and moveby together needs a link step (`bun link`).
    - The `bun` line is a change in ride, on ride's board. On 2026-12-02 it is in Tiger's working tree,
      not committed. This row depends on that commit.

    *Claude's reading, confirmed by Tiger 2026-12-02: `tsc` reads a local `declare module 'moveby-lang'` file in
    `packages/moveby-build/`. A `tsc` that reads ride's source gave 468 errors under this package's
    flags. The cost: a second home for the compiler's types, which can drift with no warning. The other
    way: ride points `types` at a file that git holds.*
14. **The watch watches folders, with a filter** (decision 89, Q56 = (c)). It watches the folder of each
    file of interest, and keeps the events of those files only. The filter drops the three outputs and
    the temporary files of Decision 6. **The cost:** the outputs in a watched folder give events, and
    the filter must drop them. A watch on a folder has no inode problem: an editor that saves by a
    temporary file and a rename keeps the folder (Node.js `fs` documentation, `fs.watch`, "Caveats",
    "Inodes"; Tier 2).
    *Claude's reading, confirmed by Tiger 2026-12-02: the files of interest are the files that the last build read: the
    named inputs, the font file, and each file that the resolver read. The set changes after each build.*

---

## Architecture / Design

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **One CLI with a pure core (chosen)** | a command entry and a `bin` field in `packages/moveby-build/` | the studio and the tests reuse the core |
| A Vite / bundler plugin only | each bundler needs its own plugin | coupling d: the first wall a user meets. A plugin can wrap the core later |
| Keep the studio Export as the producer | a person in the loop | rejected by decision 4 |
| A file-watch library (`chokidar`) | a dependency | `fs.watch` is enough for a few folders (beat-lang precedent) |

### The decided forks (2026-12-02)

| Q | Chosen | The other options, and why they lost |
|---|---|---|
| Q50 the whole track | (a) widen `encode_road_bytes`; this row builds it; renamed `encode_track_bytes` | (b) a second `tooling` export amends decision 79 ("one export"). (c) the studio flavor plus a TypeScript splice is a second home for the track frame. (d) a TypeScript encoder is a second codec. Tiger chose (a). A new row for the engine change lost: the command waits for the codec in both, and longer with a second row. Keeping the old name lost: it says less than the export does |
| Q51a the check of `atlas.json` | (a) a schema | (b) hand checks: no editor help, and the rules of shape live in code |
| Q51b the font | (b) a BMFont file, converted by the build | (a) the engine's glyph table: the author converts before each font change |
| Q52 the language's codes | (b) one code per class | (a) two codes: a script must read the message for the kind |
| Q53 the line shape | (a) the most the source gives | (b) always `file:line:col`: a false location on most faults |
| Q54 the compiler | (d) a git dependency, with ride's `bun` export | (a) ride's source by a path on Tiger's machine. (b) ride's `out/` by path: a stale build gives an old compiler with no warning. (c) wait for ride's D21 |
| Q55 the location of a `checkScene` fault | (a) read the message | (b) a field on `MovebyError` writes `caller`, held by rows 9 and 10. (c) no line: the author finds the object by hand |
| Q56 the watch | (c) folders, with a filter | (a) one watch per file loses the file after a save by rename. (b) the three named files miss the imported files |

### Where the parts live

| Part | Home | Made by |
|---|---|---|
| the package, `road.schema.json`, `readRoad` | `packages/moveby-build/` | `road-file`, on `main` (decision 78) |
| `encode_track_bytes` (was `encode_road_bytes`), widened | `packages/wasm-engine/src/config_wire.rs`, flavor `tooling` → `dist-tooling/` | this RFC, Phase 1 (decision 82) |
| `encodeTrack` (was `encodeRoad`), widened | `packages/moveby-build/src/encode.ts` | this RFC, Phase 1. `road-file` wrote it |
| `readHostTable`, `checkScene`, `trackTypes` | `packages/engine-binding/src/scene-module.ts` | `scene-wasm-handoff` |
| `atlas.schema.json`, the BMFont reader | `packages/moveby-build/` | this RFC, Phase 2 |
| `build()`, the command, the watch | `packages/moveby-build/src/` | this RFC, Phases 2–4 |
| the `declare module 'moveby-lang'` file | `packages/moveby-build/src/` | this RFC, Phase 2 |

---

## Implementation Plan

**Before Phase 1.** Record the base (`CLAUDE.md` §10) on `main`: the test counts, the `.d.ts` and `.wasm`
digests of all three flavors, and the bytes of the committed road fixtures. Record ride's commit.

The bun tests below need `bun run --cwd packages/wasm-engine build:stable` once. Phase 1 writes
`decode`, so it takes the full self-review of `CLAUDE.md` §10.

### Phase 1 — the engine writes the whole track

1. Rename `encode_road_bytes` to `encode_track_bytes`, `encode_road` to `encode_track` and `encodeRoad`
   to `encodeTrack`, in each of the 10 files that hold them: `config_wire.rs`, `lib.rs`, the comments of
   `rows.rs`, `layers/field/schema.rs` and `route/schema.rs`, `tests/config_wire_test.rs`,
   `tests/road_tooling_wasm_test.rs`, `packages/moveby-build/src/encode.ts` and its two tests. Correct
   the name in `road-file.md` (decision 79 already notes it). Then widen the three with the sprite grid and the font
   (Decision 9, Decision 10's arrays).
2. **Test gate (objective):**
   - In `packages/wasm-engine/`: `cargo test`, `cargo test --no-default-features` and
     `cargo test --no-default-features --features tooling` pass. They include the new tests of
     `tests/config_wire_test.rs`: `road_with_a_grid_and_a_font_gives_scenery_and_text_version_1` and
     `a_font_that_does_not_fit_the_wire_is_refused`, and the existing `road_sections_round_trip`.
   - `bun run --cwd packages/wasm-engine test:wasm` passes. Its test
     `encode_road_bytes_gives_the_committed_bytes` is renamed `encode_track_bytes_gives_the_committed_bytes`.
     Its expected bytes do not change.
   - `grep -rn "encode_road\|encodeRoad" packages/wasm-engine/src packages/wasm-engine/tests
     packages/moveby-build/src packages/moveby-build/tests` finds nothing.
   - At the repository root, `bun test packages/moveby-build/tests/road-encode.test.mts
     packages/moveby-build/tests/extracted-roads.test.mts` passes, with no fixture changed and no bless.
   - `cargo clippy` gives no new warning. The Rust goldens stay unblessed.
   - `dist-tooling/wasm_engine.d.ts` differs from the base in one function only: `encode_road_bytes`
     is gone, and `encode_track_bytes` has its arguments and the new ones.
     `dist/` and `dist-core/` `.d.ts` are equal to the base.
3. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — one build

1. Add the git dependency and its `declare module` file (Decision 13). Write `atlas.schema.json`, the
   BMFont reader, the core `build(...)`, and the command `moveby build` without `--watch`.
2. Fixtures in `packages/moveby-build/tests/fixtures/build/`: the `guide` scene of
   `packages/engine-binding/scripts/rebuild-scene-fixtures.ts` (one asset, one sign); a road of one
   segment; `packages/moveby-build/tests/fixtures/road/valid.example.road.json`; one `atlas.json` with a
   sprite grid and the path of a copy of `apps/studio/public/minecraft_fnt.json`.
3. **Test gate (objective):** at the repository root,
   `bun test packages/moveby-build/tests/build.test.mts` passes these tests:
   - `the same inputs give the same three files twice` (both roads);
   - `the built files load with loadTrack and draw 50 frames` (the real engine, through `Track.draw`, in
     the `scene-fixtures.mts` pattern);
   - `the track holds no placed rows` (decision 66);
   - `the built TEXT section equals the TEXT section of SCENE_TRACK`. `SCENE_TRACK`
     (`packages/engine-binding/tests/scene-fixtures.mts`) is the studio encoder's track of
     `minecraft_glyph_table.json`. The studio's conversion of `minecraft_fnt.json` equals that file: 95
     glyphs, the same header (checked 2026-12-02).

   `tsc --noEmit -p packages/moveby-build` is green.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:2`.

### Phase 3 — diagnostics and safe writes

1. The codes of Decision 11, the lines of Decision 12, the exit codes. The atomic write, and "no output
   on error".
2. **Test gate (objective):** at the repository root,
   `bun test packages/moveby-build/tests/diagnostics.test.mts` passes these tests:
   - `a compile error prints its file and SCENE_COMPILE and exits 1`;
   - `each toWasm kind prints its code and exits 1` (`SCENE_DEPTH`, `SCENE_LIMIT`, `SCENE_VERIFY`);
   - `a throw from the compiler prints SCENE_INTERNAL and exits 1`;
   - `each checkScene code names its object's file and line` (one case per code; `SCENE_POSITION`
     prints the file only);
   - `a road error prints its JSON path and exits 1`;
   - `a bad atlas.json prints ATLAS_SCHEMA with its JSON path and exits 1`;
   - `a bad font file prints FONT_SCHEMA with its JSON path and exits 1`;
   - `a sign with an atlas.json that has no font prints ATLAS_MISSING and exits 1`;
   - `a bad argument exits 2`;
   - `after an error the previous outputs are unchanged`;
   - `a scene with no asset and no sign builds from two inputs`;
   - `an asset with no atlas.json prints ATLAS_MISSING, names the asset and exits 1`.

   `tsc --noEmit -p packages/moveby-build` is green.
3. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:3`.

### Phase 4 — `--watch`

1. Add `--watch`: the folder watch, the filter, the debounce.
2. **Test gate (objective):** on macOS (Tiger's machine), at the repository root,
   `bun test packages/moveby-build/tests/watch.test.mts` passes these tests:
   - `two scene edits within 50 ms give one rebuild`;
   - `a road edit gives one rebuild`;
   - `an edit of an imported file gives one rebuild`;
   - `an edit of the font file gives one rebuild`;
   - `two saves by temporary file and rename give two rebuilds`;
   - `the build's own writes give no rebuild`.

   `tsc --noEmit -p packages/moveby-build` is green.
3. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:4`.

---

## Comprehension questions (deferred)

- **D41, Phase 1.** `encode_track` gets `sprite_grid = [8, 8, 1024]` and a whole font: which function
  refuses it, with which member — and is `encode` reached?
- **D42, Phase 2.** The `guide` scene is built with no `atlas.json`, and the command prints
  `main.moveby:9 ATLAS_MISSING`: which function found the image `tree_1`, and from which two numbers of
  the plan did it compute the using word that the image binds?
- **D43, Phase 3.** `atlas.json` names a font file that is not there: which function throws, with which
  exit code — and why is that not `2`, when a missing `road.json` is?
- **D44, Phase 4.** The scene imports `./lib/more.moveby`, and `lib/` is deleted under the watch: which
  watcher's event starts the rebuild, with which name — and why does the next `follow` not put a
  watcher on `lib/`?

---

## Requirements

### Functional

- [x] `moveby build scene.moveby road.json [atlas.json]` writes the three outputs. With the scene or the
      road left out, it exits `2` (decision 28). With an asset, a sign or a field tile and no `atlas.json`,
      it exits `1` and names the first one (decision 55).
- [x] `track.bin` holds no placed rows (decision 66). `loadTrack` accepts it with the built `scene.wasm`.
- [x] A road with no sprite grid and no font encodes to the same bytes as before Phase 1.
- [x] No output is written when an input has an error.
- [x] Each diagnostic line has a code: one of Decision 11, one of `checkScene` (`SCENE_MODULE_ERRORS`),
      one of `readRoad` (`RoadErrorCode`), or `ATLAS_SCHEMA`, `ATLAS_MISSING`, `FONT_SCHEMA`.
- [x] `--watch` rebuilds once per save burst, also for an imported file and the font file.

### Non-functional

- [x] Same inputs, same compiler commit, same bytes.
- [x] A build of the `guide` scene takes less than 1 s on Tiger's machine, after the first start-up of
      the compiler. Measured on 2026-12-02: the first compile 39 ms, the next 12 ms.
- [x] `encode_track_bytes` is absent from `dist/wasm_engine.d.ts` and `dist-core/wasm_engine.d.ts`.

---

## Non-goals

- **The studio preview.** `studio-preview` uses the core.
- **Publishing the command on npm, and bundling the compiler.** `lib-package` (decision 56).
- **Running the command on Node.** It needs a loader (Decision 13).
- **A bundler plugin.** It can wrap the core later.
- **A value check at build time** (decision 73). This includes the check that the pivot and the colour
  read no dynamic input (decision 75).
- **A check of an asset's cell against the grid.** The page gives the cell at load (decision 77).
  `loadTrack` checks it.
- **Kerning.** The engine has none. The build ignores the BMFont `kernings`.
- **Any change in `~/works/ride`.** The `bun` export line and the throw at depth 800 go to ride's board.

---

## Open Questions

*None.* Q50–Q56 are decisions 82–89 (2026-12-02). Tiger confirmed the seven readings the same day.

---

## Constraints

- **The studio is not in the authoring path** (decision 4).
- **Fail loud** (Core Principle 3), and keep the last good output.
- **Do not parse the language's `at`** (`~/works/ride/guide/compiling.md`, "Errors and warnings").
- **A road with no grid and no font keeps its bytes.** No fixture changes and no golden is blessed in
  Phase 1 (`CLAUDE.md` §10).
- **The export stays in the `tooling` flavor** (decision 79, `ENGINE_FOUNDATIONS.md` §6 hook).
- **Name only gates that run.** The gates are `cargo test`, `cargo clippy`, `test:wasm`, `bun test` and
  `tsc --noEmit`. This repository has no eslint (root `package.json`).
- **Write nothing in `~/works/ride`** (`feedback_extraction_has_own_board.md`).

---

## Sub-tasks

**ST1 — the atomic write.**

```ts
const tmp = `${path}.${process.pid}.tmp`;
await fs.writeFile(tmp, bytes);
await fs.rename(tmp, path);          // same folder ⇒ same file system ⇒ POSIX rename() replaces in one step
```

---

## References

| Topic | File / URL |
|-------|-----------|
| Decisions 4, 6, 28, 46, 55, 56, 66, 73, 75, 77–89 | `docs/engine-library/10-decisions.md` |
| The headless loop | map §11.1, §11.2; `docs/engine-library/08-the-studio.md` |
| Today's producer | `apps/studio/components/ExportPanel.tsx:127` |
| Watch precedent | `packages/beat-lang/watch.mjs:29` |
| H2 data today | `apps/studio/lib/objects.ts:166`; `apps/studio/lib/font.ts:40,62` |
| The language: compile, run, many files, known issues | `~/works/ride/guide/compiling.md`, `running.md`, `many-files.md`, `troubleshooting.md`, at `89a7840` |
| The scene check and the types | `packages/engine-binding/src/scene-module.ts` (`checkScene`, `sceneError`, `loadTrack`, `trackTypes`); `scene-wasm-handoff.md` |
| The font conversion today | `apps/studio/lib/font.ts` (`bmfontToGlyphTable`); `apps/studio/public/minecraft_fnt.json` |
| The road reader and the encoder | `road-file.md`; `packages/moveby-build/src/road.ts` (`readRoad`, `RoadError`), `src/encode.ts` (`encodeRoad`, `FieldGrid`; renamed `encodeTrack` in Phase 1) |
| The track frame and the track encoder | `packages/wasm-engine/src/config_wire.rs:5-20`, `:122` (`encode`), `:219-356` (`encode_track`, `scenery_of_grid`, `text_of_font`, `encode_track_bytes`) |
| The font's wire check | `packages/wasm-engine/src/layers/text/wire.rs` (`is_pot_scale`, `GlyphMetric`) |
| A new export declares its flavor | `.claude/ENGINE_FOUNDATIONS.md` §6, RFC hook |
| The error type | `packages/engine-binding/src/errors.ts` (`MovebyError`: `code`, `message`) |
| The compiler load, measured | the session log of 2026-12-02 (`session_log_20261202_moveby_build_answers_folded.md`) |
| A rename replaces the target in one step | POSIX.1-2017, `rename()` (Tier 2) |
| `fs.watch` follows the inode | Node.js documentation, `fs.watch`, "Caveats", "Inodes" (Tier 2) |
| The grid as the engine holds it | `packages/wasm-engine/src/base/atlas.rs:14-19` |
