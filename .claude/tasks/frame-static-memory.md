# Task: frame-static-memory — `scene.draw()` allocates no JS memory per frame

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board), row frame-static-memory. -->

> **Foundations:** builds on **§6** (the WASM↔WebGL seam: the zero-copy view contract and the rule "profile
> the seam by GC frequency") and **§14** (Real-Time Rendering p. 793: "never allocate or free inside the
> rendering loop"). **Data:** `.claude/research/frame-bench-20261202/gc-and-alloc-20261203.md`.
> **Precedent:** `zero-copy-vertex-upload.md` removed the per-frame vertex copy. This plan removes what is left.

## Status — latest (2026-12-03)

**State: both phases built, test gate green. The board holds the state (`implemented`, D67 and D68 owed).**
Tiger gave an executive order (T3 and T4 in one, with a standing deferral of both comprehension questions).
The agent stopped at `implemented`. Tiger has not asked for review (T8). Nothing is committed.

**Result (measured, `bench.mts --alloc` and `--gc`, package `packages/moveby`, six scenes):**

| Measure | Base | Now |
|---------|-----:|----:|
| `cpu` pass, sampled bytes per frame (mean of six scenes) | about 3,520 | 902 |
| Of that, the harness and Chrome (`clear` pass) | about 233 | 235 |
| Library alone, bytes per frame | about 3,288 | about 667 (−80 %) |
| `__wbindgen_free` calls in 1,000 frames | one per `Vec` return | 0 |
| `cpu` pass, GCs per pass (two complete launches, 12 passes) | 12.7 | 3.83 |
| GC pauses that overlapped frame work | 0 of 766 | 0 of 46 |

The `--alloc` gate (the file-qualified forbid list, floor 16 B) exits 0 on all six scenes. What remains
is the five per-call vertex and value views (the Non-goal, about 420 B in `quick-start`) and boxed numbers.
The plan expected about 2,900 B removed (88 %). The build removed about 2,600 B (80 %). The cause is that
the views measure about 420 B and not 261 B. The plan claims no frame-time gain, and the data shows none.

**Where the build differs from the plan:**

- `engine_memory()` (a free export) became `Engine::wasm_memory(&self)` (a method). The scene then needs no
  import of the module.
- The camera views and the identity check live in `CameraViews` (`utils.ts`), not in a `scene.ts` helper.
- The three Rust range methods are `*_draw_ranges_view`, with `js_name` set to the old name. A native
  `cargo test` cannot build a `js_sys` view, so `EngineTestExt` (`test_ext.rs`) keeps the old names and
  returns a `Vec`.
- The forbid rules are file-qualified (`passes/road.ts#draw:(self)`), and a `(self)` rule needs a construct
  in the source line. The first rule, `draw:(self)`, could never go green: it matched boxed numbers that no
  code change removes.
- The 60-frame GL golden is `scene-gl.test.mts` › "equals the log of the base commit". It runs the real
  engine with every layer. It was blessed once, from the base code, with `GL_GOLDEN_BLESS=1`. Never bless
  it again.
- The GL recorder (`recording-gl.mts`) copies each typed-array argument when the call happens. A live view
  of WebAssembly memory would otherwise change after the call and hide a difference.
- `bun run check-types` fails at `packages/moveby-build/src/scene.ts(173,37)`. The base fails the same way
  (checked with a stash). The binding type-check is clean.
- The third launch of the `--gc` run did not finish. The 30-minute limit of the background task stopped it
  at 65 of 72 passes. `gc.json` holds launches 1 and 2. Over all 16 finished `cpu` passes the mean is 4.12,
  and the range is 3 to 7. The harness alone makes 2.5 per pass (`base`). Treat 3.83 as the plan's number
  and 4.12 as the caution beside it.

**Gate record:** root `bun test` 206 pass, 0 fail. `cargo test` in three flavors: all green, 262 tests in the
default flavor. `cargo clippy`: no warning. `test:wasm`: green in three flavors. The d.ts diff matches the
plan. `camera_basis` goes. `fill_camera`, `camera_ptr` and `wasm_memory` come. Three range queries and
`aspect` change their doc comments only.

---

## Summary

Each frame, `scene.draw()` makes about 3.3 KB of JS garbage. A minor GC comes every 262 frames. This plan
removes about 2,900 B of it (88 %) at its source, in two phases. Phase 1 changes the binding only. Phase 2
changes four engine queries that return a `Vec`. The camera then comes from engine-owned scratch, through a
cached view of WebAssembly memory. The frames stay byte-identical. **The accepted cost:** the gain is small,
and it is not frame time. No GC pause overlapped a frame in 216,000 frames. The removed GC work is about
0.24 ms per second of main thread (0.03 %). Phase 2 also breaks the public `Engine` type: `camera_basis()`
goes, and the next publish takes a new version. The per-call vertex views (261 B per frame) stay.

---

## Context

### What a frame allocates today

```
scene.draw(dynamic)                                       JS heap objects made per frame
 ├─ track.draw  → engine.value_view()                     1 Float32Array view
 ├─ backdrop.clearToGround → clearColor(...this.ground)   spread array + boxed numbers
 ├─ road.draw   → fill_and_view()                         1 view
 │              → const bindAttr = (…) => …               1 closure
 │              → camera_basis()  ── glue: .slice()       1 view + 1 ArrayBuffer (a copy)
 │              → cam.subarray(0,3), cam.subarray(3,6)    2 views
 │              → disableAttributes → Object.values(loc)  1 array
 ├─ field.draw  → the same as road, two times over        views, closures, copies, arrays
 │              → field_draw_ranges(), field_atlas_…()    2 copies (.slice())
 ├─ backdrop.fillSky → clearColor(...this.sky)            spread array + boxed numbers
 ├─ sky.draw    → disableAttributes                       1 array
 ├─ scenery.draw, text.draw                               views, closures, a copy, arrays
 └─ text: quadRangeToIndexRange → { count, offset }       1 object per label
```

The sampling heap profiler measured each line (`gc-and-alloc-20261203.md`, mean of six scenes):

| Cause | B/frame | Phase |
|-------|--------:|------:|
| `Vec` returns: the glue copies with `.slice()`, and the pass takes two camera `subarray` views | 1,497 | 2 |
| spread arguments in `gl.clearColor(...)` (`passes/backdrop.ts:27`, `:39`) | 634 | 1 |
| closures made each frame (`passes/road.ts:175`, `field.ts:265`, `:300`, `:331`, `scenery.ts:188`, `text.ts:191`) | 529 | 1 |
| typed-array views from the cast intrinsic (`value_view`, four `fill_*_and_view`) | 261 | — (Non-goals) |
| `Object.values(locations)` (`utils.ts:90`) | 240 | 1 |
| other: no line found (a boxed number, or an inlined builtin) | ~124 | — |

The library total is about 3,288 B per frame. The page and Chrome add about 233 B (the `clear` pass).

### Why it is not enough

- `ENGINE_FOUNDATIONS.md` §14 cites Real-Time Rendering p. 793: allocate pools and scratch space once, and
  never allocate inside the rendering loop. `zero-copy-vertex-upload` applied this rule to the vertex data.
  It left the small objects above.
- The `Vec` returns also allocate in WebAssembly memory. `core.rs:136–145` builds a `vec![…]` on each
  `camera_basis` call. `layers/field.rs:73–75`, `:78–80` and `layers/text.rs:121–123` `.clone()` a cached
  list on each call. The glue then frees each copy with `__wbindgen_free`.
- The GC result limits the claim. Of 766 main-thread GC pauses in the timed frames, none overlapped the
  work of a frame, and none came before a late frame. Chrome runs the GC in the idle time between frames.
  So this plan claims less GC work and a smaller footprint. It does not claim a shorter frame.

---

## Decision

Remove each allocation at its source. Do not add a pool. Build Phases 1 and 2 (Tiger, OQ1 (b), 2026-12-03).
Phase 1 rewrites five binding expressions as forms that allocate nothing. Phase 2 makes the camera and the
draw-range queries read engine-owned storage. They stop returning a `Vec`. A fill call writes the camera into
engine-owned scratch each frame, and JS reads it through two views that live as long as the engine (OQ2 (a)).
`camera_basis()` is removed, not kept beside the new form (OQ4 (a)). The geometry, the shaders, the vertex
layout, the `DYNAMIC_DRAW` store sized once, the per-frame `bufferSubData` and the `drawElements` verb do not
change.

**Mechanism and measure (§14).** The mechanism is per-frame allocation on the JS heap. It fills the young
generation, and V8 then runs a scavenge. Measure it as §6 says: count the GCs per pass (`bench.mts --gc`),
and sample the bytes per source line (`bench.mts --alloc`). The `base` pass and the `sync` pass run the same
harness code, and only `sync` calls `scene.draw()`. So the pair isolates the library. Do not use a frame
time as the measure.

**Build flavors (§6).** Each new `#[wasm_bindgen]` export is a render export. It lands in the full flavor
(`dist/`) and the lean flavor (`dist-core/`), like `fill_*_and_view`. The `tooling` flavor keeps no
`wasm_bindgen` attribute on these methods, as today.

**The view contract (§6).** Today a view lives for one frame: "take it after the fill, consume it on the
next line". Phase 2 adds a second contract for the two camera views only: "a cached view is valid until
memory grows, and a check rebuilds it". The vertex views and `value_view` keep the one-frame contract.
Phase 2 updates the §6 card to say so.

---

## Architecture / Design

### Phase 1: five binding expressions

| Today | After | Why the new form allocates nothing |
|-------|-------|------------------------------------|
| `gl.clearColor(...this.ground, 1.0)` | `gl.clearColor(g[0], g[1], g[2], 1)` | no spread array |
| a closure per frame: `const bind = (loc, i) => …` | a module function of the pass file: `bindFloat(gl, loc, size, stride, i)` | no closure object |
| `disableAttributes(gl, this.loc)` → `Object.values` | the pass builds `this.locList: readonly number[]` once, in its constructor | no array per call |
| `quadRangeToIndexRange(…)` returns `{ count, offset }` | two numbers: the caller computes `count * 6` and `start * 6 * 2` after one check | no object |

Each pass keeps its own `bindFloat`. A shared helper in `utils.ts` was rejected. The passes are kept apart on
purpose (the twin rule), and the helper saves only three lines per pass.

### Phase 2: the four `Vec` queries

The three draw-range lists already live in the layer (`ranges`, `atlas_ranges`). Phase 2 returns a view of
that list (`Uint32Array::view` / `Float32Array::view`). It no longer returns a clone. The query stays `&self`
and changes nothing (command-query separation, `PRINCIPLES.md` §19).

The `*_draw_ranges` types in `wasm_engine.d.ts` stay the same (`Uint32Array`, `Float32Array`). Their
lifetime changes: a view is valid until the next WASM call, like `fill_*_and_view`. Each doc comment says so.

### Phase 2: the camera (OQ2 (a))

The camera has no stored copy today. `Core::camera_basis` (`core.rs:136–145`) computes it from the position
and builds a `vec![…]` on each call. The road, field and scenery passes call it three or four times per frame,
and get the same value each time (`field.ts:341` says so). After Phase 2, `scene.draw()` fills the camera
**once per frame**, and the passes read the same two views.

```
 engine construction                               each frame (scene.draw)
 ───────────────────                               ───────────────────────
 memory = engine.wasm_memory()  (new, &self)       engine.fill_camera()     ← writes 6 floats, returns nothing
 ptr    = engine.camera_ptr()   (new, &self)       road.draw(cam)  field.draw(cam)  scenery.draw(cam)
 cam = new CameraViews(engine)  (utils.ts)              each pass, just before its uniform upload:
   cam.position = Float32Array(memory.buffer, ptr, 3)   cam.current(): if (memory.buffer !== buffer) rebuild both views
   cam.forward  = Float32Array(memory.buffer, ptr+12, 3)  gl.uniform3fv(u_camPos, cam.position)   ← no subarray
```

- **The scratch.** `Engine` owns a `[f32; 6]`. `fill_camera(&mut self)` writes it through a `Core` method that
  takes `&mut [f32; 6]` and builds no `vec!`. The name says that it writes (`PRINCIPLES.md` §19, the
  `fill_*` idiom). `camera_ptr(&self)` is a query. It returns the byte address of the scratch.
- **The memory handle.** OQ2 (a) needs the memory in Phase 2. The binding gets it through a new method,
  `Engine::wasm_memory(&self)`, built on `wasm_bindgen::memory()`. It is a method and not a free function, so
  the scene needs no import of the module (a deviation from the first draft, which named a free
  `engine_memory()`). The earlier `zero-copy-vertex-upload` plan found that the bundler target did not export
  `wasm.memory` to JS. So the first test of Phase 2 proves that the new method works in every target that the
  tests and the package use. It passed in the full flavor and the lean flavor. If it had failed, OQ2 (a)
  could not be built: stop, and re-plan (T10).
- **A detached view fails silently.** When memory grows, every view of the old buffer has length 0. A
  `uniform3fv` of it sets no value, so the uniform keeps the last frame's camera. That is the silent
  failure of `PRINCIPLES.md` §7. So each pass checks the buffer identity just before its camera upload, after
  its own fill call. `CameraViews.current()` (`utils.ts`) holds the check. The check is one comparison and
  allocates nothing. A test grows the memory on purpose.
- **The GL calls stay the same.** The passes still call `uniform3fv`, with the same six values. So the
  GL-log golden of Phase 1 stays equal through Phase 2.
- **The public API (OQ4 (a)).** `camera_basis()` is removed. `fill_camera()`, `camera_ptr()` and
  `wasm_memory()` are added. `track.engine` is public (`scene-module.ts:582`), so a page that calls
  `camera_basis()` breaks. The site and its tests do not call it. Only the binding's test stubs do. The
  next publish takes a new version (0.0.x allows a break). The publish comes after `approved` (R6), so this
  plan does not write `packages/moveby/package.json`.

### Options considered for the whole plan

| Option | Verdict |
|--------|---------|
| **A. Remove each allocation at its source (chosen)** | Each fix is small and local. The profile names every line. |
| B. A pool of reusable typed arrays in the binding | Rejected. A pool still needs a view of the right length per frame. It adds a structure, and it hides the cause. |
| C. Move to WebGL 2 and use `bufferSubData(target, 0, memF32, offset, length)` | Rejected here. It changes the context and the shader dialect for 261 B per frame. It is a separate decision (Non-goals). |
| D. Do nothing | Rejected by Tiger (OQ1, 2026-12-03). |
| E. A third phase: one cached view per vertex store, and a cached `value_view` | Rejected by Tiger (OQ1 (b), 2026-12-03). It removes 261 B more per frame. It needs an identity check before each upload, and a choice of how to size the upload. |
| F. Phase 1 only | Rejected by Tiger (OQ1 (b), 2026-12-03). It removes about 1,403 B. The `Vec` returns, the largest cause, stay. |

---

## Implementation Plan

**Before the first edit:** record the base. That is the root `bun test` count, the Rust test counts in the
three flavors, the `dist/` and `dist-core/` `wasm_engine.d.ts` files, and the `baseline_test` goldens. Also
record one `--alloc` run of the workspace package. Record the GL call log of 60 frames as a golden (Phase 1,
step 1) from the base code.

### Phase 1 — the binding allocates no closure, spread, array or range object

1. Harness (research, not a surface). Give `bench.mts` a `--pkg <dir>` flag, so `--alloc` serves the workspace
   build (`packages/moveby/dist`) and not the npm copy. Give it `--forbid <rule,…>` and `--floor <bytes>`.
   A rule is a callee (`values`), a function and its own code (`fillSky:(self)`), or a function in one file
   (`passes/road.ts#draw:(self)`). A `(self)` rule matches only a site that constructs something (an arrow,
   a literal or a spread, from the source line). A `(self)` row with no construct is a boxed number, which no
   code change removes. The probe exits 1 if a binding site that matches a rule is above the floor in
   B/frame. The `(self)` rows of `sky.draw` and `SceneModule.draw` (about 23 B each, no line found) are out
   of scope, so no rule names them. Record a GL call log of 60 frames of the composed guide scene from the base code. Store it as
   a fixture of `packages/engine-binding/tests/`.
2. `passes/backdrop.ts:27`, `:39`: index the colour. No spread.
3. `passes/road.ts`, `field.ts`, `scenery.ts`, `text.ts`: move each per-frame closure to a module function of
   its file.
4. `utils.ts:89`: `disableAttributes(gl, locations: readonly number[])`. Each pass builds its list once, in
   its constructor (`road.ts`, `field.ts` × 2, `sky.ts`, `scenery.ts`, `text.ts`).
5. `utils.ts:70`: replace `quadRangeToIndexRange` with `drawQuadRange(gl, startVertex, countVertex)`: a check,
   two numbers and the draw call. Update `field.ts` and `text.ts`.
6. Correct every comment that the change makes false (`PRINCIPLES.md` §21).
7. **Test gate.** Build first, then test. The package tests read `packages/moveby/dist/`.
   - `bun run --cwd packages/moveby build` (it needs the pinned nightly).
   - root `bun test`: the base count plus the new test, and no new failure. The new test is
     `scene-gl.test.mts` › "the GL call log of 60 frames equals the log of the base commit". The tests
     "allocates the store ONCE and uploads the fill_and_view buffer byte-identically each frame" and "sizes
     the field store once, binds the tile, and draws one extra bucket per frame"
     (`webgl-buffer-upload.test.mts`) stay green.
   - `bun run check-types`: 0 errors.
   - `bun .claude/research/frame-bench-20261202/bench.mts --alloc --pkg packages/moveby --port 9338 --scenes quick-start --frames 600 --warm 100 --forbid 'values,clearToGround:(self),fillSky:(self),passes/road.ts#draw:(self),passes/field.ts#draw:(self),passes/scenery.ts#draw:(self),passes/text.ts#draw:(self),drawBucket:(self),drawQuadRange:(self)' --floor 16`.
     Quote the list: zsh reads `(self)` as a glob. A file-qualified rule matches the `draw` of one pass, and
     not `sky.draw`, `SceneModule.draw` or `Track.draw`. It exits 0 in about 30 s. Expected: the library falls from about 3.3 KB to between
     1.9 and 2.5 KB per frame. The range is wide because 621 B of the 1,403 B are inferred, not observed (the
     research note). If the gate stays red on a `draw:(self)` row, that row was not a closure or a spread.
     Then find its line before you continue.
8. **Comprehension gate:** the agent asks one question of three lines or fewer. Tiger answers it correctly.

### Phase 2 — the camera and the draw ranges come from engine-owned storage

1. Rust (`engine.rs`, `layers/field.rs`, `layers/text.rs`): the three `*_draw_ranges` queries return a view of
   the cached list. Delete the `.clone()` bodies. Each doc comment states the view's lifetime. The Rust
   methods are `*_draw_ranges_view`, with `js_name` set to the old name, so the JS name does not change. The
   plain names belong to `EngineTestExt` (`test_ext.rs`): a native `cargo test` cannot build a `js_sys`
   view, so the trait copies each list out as a `Vec`.
2. Rust (`engine.rs`, `core.rs`): the camera scratch `[f32; 6]` in `Engine`. `fill_camera(&mut self)` writes it
   through a `Core` method that takes `&mut [f32; 6]`. `camera_ptr(&self)` returns its byte address.
   `wasm_memory(&self)` returns `wasm_bindgen::memory()`. Delete `Engine::camera_basis` and the `vec!` of
   `Core::camera_basis`. `EngineTestExt::camera_basis` keeps the old name for the Rust tests. The new exports land in the full and the lean flavors (Decision, "Build
   flavors").
3. First test, before the binding change: `value-entry-glue.test.mts` › "`wasm_memory()` is the memory of
   the engine, and camera_ptr() is an address in it". It runs in the bun preload (`packages/engine-binding/tests/wasm-exports.ts`), and the same
   check runs in `test:wasm` (both flavors). If it fails, stop and re-plan (T10).
4. Binding: the scene makes one `CameraViews` (`utils.ts`) in its constructor. It gets the memory and
   `camera_ptr()` once, and builds the two views. Each frame the scene calls `fill_camera()` once and gives
   the `CameraViews` to the road, field and scenery passes. Each pass calls `current()` just before its
   `uniform3fv`. `current()` checks the buffer identity and rebuilds both views on a change. Delete the `camera_basis()` calls and the `subarray` calls.
5. Rust tests that call `camera_basis()` or a `*_draw_ranges()` read the new form (`tests/*.rs`,
   `test_ext.rs`). The binding test stubs do the same: `tests/fake-engine.mts:74`, `:84`, `:85` and
   `tests/webgl-buffer-upload.test.mts:129`, `:130`, `:522`. Correct every comment that names
   `camera_basis` (`passes/road.ts:29`, `:197–204`, `field.ts:283–284`, `scenery.ts:67`, `:206`,
   `engine.rs:276`, and `shaders/road.vert.glsl:24`). The shader line is a comment, not shader code, but it
   is the `shader` surface.
6. Update `ENGINE_FOUNDATIONS.md` §6: the camera views are cached, valid until memory grows, and rebuilt by
   the identity check. The vertex views and `value_view` keep the one-frame contract.
7. **Test gate.** Build first, then test. The bun tests load `packages/wasm-engine/dist/`, and the `.d.ts`
   diff reads it.
   - `bun run --cwd packages/wasm-engine build:stable`, then `bun run --cwd packages/moveby build`.
   - `cargo test`, `cargo test --no-default-features` and `cargo test --no-default-features --features tooling`
     (in `packages/wasm-engine/`): green. The `baseline_test` goldens do not change. Never bless one.
   - `cargo clippy`: no new warning.
   - `bun run --cwd packages/wasm-engine test:wasm`: green.
   - root `bun test`, with three new tests and no new failure:
     - `scene-draw.test.mts` › allocation › "a thousand frames call `__wbindgen_free` zero times". This
       test is red on the base code, because each `Vec` return frees its copy. Run it there first to prove it.
     - `scene-draw.test.mts` › "after the engine memory grows, the next frame uploads the same camera as
       before". The test grows the memory between two frames at one position.
     - `value-entry-glue.test.mts` › "`wasm_memory()` is the memory of the engine, and camera_ptr() is an
       address in it" (step 3). A second test in that file reads the shipped glue of both flavors, and
       asserts that `fill_camera`, `camera_ptr`, `wasm_memory` and the three range calls make no
       `__wbindgen_malloc` and no `__wbindgen_free`.
   - The GL-log golden of Phase 1 stays equal.
   - Diff `dist/wasm_engine.d.ts` and `dist-core/wasm_engine.d.ts` against the base. Only these change:
     `camera_basis` goes, and `fill_camera`, `camera_ptr` and `wasm_memory` come. The doc comments of the
     three range queries and of `aspect` change.
   - The `--alloc` smoke of Phase 1, with `slice,subarray,camera_basis,getArrayF32FromWasm0` added to its
     `--forbid` list. It exits 0 in about 30 s.
   - Once, at the end of the plan: the full `--alloc` run (six scenes, about 6 minutes) with the same
     `--forbid` list. Then one launch of `--gc` (about 12 minutes). Expected: the `cpu` pass has 4 GCs per
     pass or fewer (the `base` floor is 2.2).
8. **Comprehension gate:** one question of three lines or fewer.

---

## Requirements

### Functional

- [x] Every golden of `baseline_test` stays the same. No golden is blessed.
- [x] The GL call log of 60 frames equals the base log, after Phase 1 and after Phase 2.
- [x] `scene.draw()` keeps its signature and its errors (`SCENE_DYNAMIC`, `SCENE_VALUE`, `SCENE_NO_TRACK`).
- [x] After WebAssembly memory grows, the next frame uploads the same camera (Phase 2).
- [x] After Phase 2, `--alloc` finds no forbidden callee above 16 B per frame.

### Non-functional

- [x] The `cpu` pass has 4 GCs per 3,300 frames or fewer, after Phase 2 (today: 12.7). Measured 3.83 in two complete launches. The unfinished third launch lifts the mean of 16 passes to 4.12 (Status).
- [x] Fewer per-frame WASM calls. One `fill_camera()` replaces the three or four `camera_basis()` calls.
- [x] The lean flavor grows by no more than the new exports (`packages/moveby/tests/pack.test.mts` band).

---

## Non-goals

- **A shorter frame.** The data shows no GC pause inside a frame. The plan does not claim a frame-time gain.
- **Cached vertex views and a cached `value_view`** (Tiger, OQ1 (b)). The five per-call views stay, about
  261 B per frame. They keep the one-frame view contract of §6.
- **The version bump.** The next publish takes a new version, because `camera_basis()` goes. Shipping comes
  after `approved` (R6). This plan does not write `packages/moveby/package.json`.
- **WebGL 2.** It would remove the last views with the `srcOffset` form of `bufferSubData`. It changes the
  context and the shaders. That is a separate decision.
- **Chrome's own allocations.** The rAF dispatch and the harness make about 233 B per frame. The library
  cannot remove them.
- **The last ~124 B per frame.** The profile finds no line for them (a boxed number, or an inlined builtin).
  Chase them only if a later profile names a line.
- **The emit and the geometry.** No change to the vertex `fill_*` bodies, the vertex layout or the shader
  code. One shader comment (`road.vert.glsl:24`) changes, because the name `camera_basis` goes.

---

## Open Questions

None. Tiger answered OQ1–OQ5 on 2026-12-03: OQ1 (b), OQ2 (a), OQ4 (a), OQ5 (c). OQ3 asked about the
third phase only, and OQ1 (b) removed that phase. The answers are in Decision, Architecture, Non-goals and
Constraints.

---

## Constraints

- **Determinism.** The geometry and the projection stay a pure function of the track and the player state
  (`CLAUDE.md` §10, commitment 3). This plan does not touch the emit.
- **Byte-identical frames.** Never bless a golden of `baseline_test` (`CLAUDE.md` §10, the test command).
- **Raw WASM and raw WebGL.** No library is added (`CLAUDE.md` §10, commitment 1).
- **Command-query separation.** A query stays `&self` and changes nothing. A method that writes is named as a
  fill (`PRINCIPLES.md` §19, the `fill_*_and_view` idiom).
- **Fail loud.** A detached view must never upload as an empty success (`PRINCIPLES.md` §7).
- **The JS surface.** Diff both `.d.ts` files against the base after each Rust change
  (`.claude/DO_AND_DONTS.md`, "After refactoring `#[wasm_bindgen]`-exported code").
- **Comments.** Correct a comment that the change makes false (`PRINCIPLES.md` §21).
- **Clearance (Tiger, OQ5 (c), 2026-12-03).** Tiger overrides the clearance rule of `CLAUDE.md` §10 for the
  whole row. The row may start while `implemented` rows hold its surfaces. The cost is a known conflict with
  `emit-simd` (worktree `.claude/worktrees/emit-simd`, uncommitted): both write `layers/text.rs`. Both may
  also write `packages/moveby/tests/pack.test.mts`, if Phase 2's new exports move the lean-flavor size band.
  The row that lands second rebases on the first.
- **The harness.** The `--gc`, `--alloc`, `--port`, `--pkg`, `--forbid` and `--floor` flags of `bench.mts` are
  uncommitted research code. A commit of the plan commits them with it.

---

## References

| Topic | Source | Tier |
|-------|--------|------|
| The bytes per line, the GC result, the store capacity | `.claude/research/frame-bench-20261202/gc-and-alloc-20261203.md`; `results/run-20261203-gc/{gc,alloc}.json` | 3 |
| No allocation inside the rendering loop | `ENGINE_FOUNDATIONS.md` §14 (Real-Time Rendering 4e, p. 793) | 1 via the card |
| The seam, the view contract, profile by GC frequency | `ENGINE_FOUNDATIONS.md` §6 | 3 |
| The earlier vertex-copy removal, and the missing `wasm.memory` | `.claude/tasks/zero-copy-vertex-upload.md` (Status, divergence 1) | 3 |
| The glue copies a `Vec` return with `.slice()` and frees it | `packages/moveby/dist/engine/wasm_engine.js` (`camera_basis`, `field_draw_ranges`) | 3 |
| `wasm_bindgen::memory()` returns the module's memory | wasm-bindgen API documentation, `wasm_bindgen::memory` | 2 |
| V8 sampling heap profiler, objects collected by a minor or a major GC | Chrome DevTools Protocol, `HeapProfiler.startSampling` | 2 |
| A cheap, safe change ships without a profile gate | `feedback_ship_cheap_safe_optimizations` (memory) | 3 |
