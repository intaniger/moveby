# Task: moveby-build — `moveby build`: two inputs in, three outputs out, no person in the loop

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Summary

Today the only producer of a shipped `.bin` is the studio's Export button
(`apps/studio/components/ExportPanel.tsx:127`): a person in a browser stands in the loop twice, once to
load each compile and once to export it (map §11.1). Tiger decided that the studio is a preview, never
a step in authoring (decision 4). This RFC adds the command `moveby build scene.moveby road.json <atlas file>`. It
runs the scene compiler (`scene-grammar`, `scene-wasm-handoff`) and the road reader (`road-file`), and
writes `track.bin`, `scene.wasm` and `track.d.ts`. With `--watch` it rebuilds on each save. The output is
a pure function of the inputs: the same inputs give the same bytes. The cost: one more package with a
command-line entry, and one open name: the third input file's (Open Question 1).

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

- **Three inputs, side by side** (decisions 6 and 46, H3): the scene does not name its road or its atlas
  file.
- **Every page has the scene and the road.** The route is required, because the camera follows it (decision 28). The scene
  is required, because it holds the state and the camera's offsets (decisions 25–27). A page that draws
  scenery only still has a road file with a route, and lists no `road()`.
- **beat-lang's watch mode** uses `fs.watch` on each input (`packages/beat-lang/watch.mjs:29`). It has no
  outputs other than JSON on stdout.

**What each input gives** (from the earlier rows):

| Input | Gives | RFC |
|---|---|---|
| `scene.moveby` | the lowered ride; STATE; the assets and the placed SCENERY and TEXT entries; `track.d.ts`; `scene.wasm` | `scene-grammar`, `scene-wasm-handoff` |
| `road.json` | ROUTE (version 2), LANES, FIELD | `road-file` |
| the atlas file (its name: Open Question 1) | the sprite atlas grid, the field tiles' grid and the font's glyph table, which SCENERY, FIELD and TEXT need | H2, decision 46 |

**Foundations.** This RFC writes no engine sector. It produces the construction-time bytes that §6's
per-frame seam starts from.

---

## Decision

1. **The command.**

   ```
   moveby build <scene.moveby> <road.json> <atlas file> [--out <dir>] [--watch]
   ```

   Outputs go to `--out` (default: the scene file's folder): `track.bin`, `scene.wasm`, `track.d.ts`.
2. **One pure core, one thin shell.** `build(sceneText, roadText, atlasText) → { files } |
   { diagnostics }` does all the work with no file system. The command reads files, calls it, and writes
   the results. The studio preview (`studio-preview`) can call the same core.
3. **Diagnostics** carry a code, a file, a line and column (scene) or a JSON path (road), and a message.
   The command prints them as `file:line:col  CODE  message` and exits `1`. A usage error exits `2`.
4. **Atomic writes.** Each output is written to a temporary name in the same folder, then renamed. A dev
   server never reads half a file. When any input has an error, no output is written: the last good files
   stay.
5. **`--watch`** uses `fs.watch` on each input (the beat-lang precedent), with a 50 ms debounce, and
   prints one line per build: the time, the sizes, or the diagnostics.
6. **Deterministic.** The same inputs give the same bytes. A golden test pins it.

---

## Architecture / Design

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **One CLI with a pure core (chosen)** | a package entry and a `bin` field | the studio and tests reuse the core |
| A Vite / bundler plugin only | each bundler needs its own plugin | coupling d: the first wall a user meets; a plugin can wrap the core later |
| Keep the studio Export as the producer | a person in the loop | rejected by decision 4 |
| A file-watch library (`chokidar`) | a dependency | `fs.watch` is enough for three files (beat-lang precedent) |

---

## Implementation Plan

### Phase 1 — one build

1. Write the core `build(...)` and the command `moveby build` without `--watch`.
2. Golden tests: the Quick Start scene with a one-segment road; the Quick Start scene with the `road-file`
   example; both with the Quick Start's atlas file. Each gives the same three outputs twice in a row,
   byte for byte.
3. **Test gate (objective):** the golden tests green; the built files load with `loadTrack` and draw
   (the `scene-wasm-handoff` Phase 4 page).
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — diagnostics and safe writes

1. The diagnostic format and the exit codes. The atomic write, and "no output on error".
2. Tests: a scene error and a road error each print the expected line and exit `1`; a bad argument exits
   `2`; after an error the previous outputs are unchanged on disk.
3. **Test gate (objective):** the tests green.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:2`.

### Phase 3 — `--watch`

1. Add `--watch` with the debounce.
2. A test that starts the watcher, edits the scene twice within 50 ms, and sees exactly one rebuild; and
   one that edits the road and sees a rebuild.
3. **Test gate (objective):** the tests green on macOS (Tiger's machine).
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:3`.

---

## Requirements

### Functional

- [ ] `moveby build scene.moveby road.json <atlas file>` writes the three outputs. With the scene or the
      road left out, it exits `2` (decision 28). When the atlas file is required: Open Question 1.
- [ ] No output is written when an input has an error.
- [ ] `--watch` rebuilds once per save burst.

### Non-functional

- [ ] Same inputs, same bytes.
- [ ] A build of the Quick Start scene takes less than 1 s on Tiger's machine (excluding the first
      start-up of Langium).

---

## Non-goals

- **The studio preview.** `studio-preview` uses the core.
- **Publishing the command on npm.** `lib-package`.
- **A bundler plugin.** It can wrap the core later.

---

## Open Questions

1. **The third input file** (H2, decision 46): its name, and when a page needs it. It holds the sprite
   atlas grid, the field tiles' grid and the font's glyph table. The name: (a) `atlas.json`; (b) another
   name. **Recommendation:** (a). It names what the file describes. Not `assets.json`: decision 30 gives
   the word "asset" to a scene form (`feedback_one_word_per_meaning.md`). When it is needed: (a) always;
   (b) only when the scene declares an asset or a sign, or the road names field tiles.
   **Recommendation:** (b). A page with only a road needs no atlas.

---

## Constraints

- **The studio is not in the authoring path** (decision 4).
- **Fail loud** (Core Principle 3), and keep the last good output.
- **Real gates** (`feedback_scoped_commit_in_shared_tree.md`): `tsc --noEmit` and eslint, not only the
  test runner.

---

## Sub-tasks

**ST1 — the atomic write.**

```ts
const tmp = `${path}.${process.pid}.tmp`;
await fs.writeFile(tmp, bytes);
await fs.rename(tmp, path);          // same folder ⇒ same file system ⇒ rename is atomic on POSIX
```

---

## References

| Topic | File / URL |
|-------|-----------|
| Decisions 4, 6, 18, 21 | `docs/engine-library/10-decisions.md` |
| The headless loop | map §11.1, §11.2; `docs/engine-library/08-the-studio.md` |
| Today's producer | `apps/studio/components/ExportPanel.tsx:127` |
| Watch precedent | `packages/beat-lang/watch.mjs:29` |
| H2 data today | `apps/studio/lib/objects.ts:166`; `apps/studio/lib/font.ts:40,62` |
| The parts | `scene-grammar.md`, `scene-wasm-handoff.md`, `road-file.md` |
