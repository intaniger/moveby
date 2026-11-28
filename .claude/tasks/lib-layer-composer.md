# Task: lib-layer-composer — a page builds one scene from a list of layers

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Summary

Tiger chose API (i): one scene builds its layers from a list, and the library fixes the draw order
(decision 15). Every layer is optional (decision 17). Today the JS side is one `SceneRenderer` class. It
always builds the road and sky passes, builds the others when their buffer size is above zero, and
draws them in a hard-coded order with a background step in the middle. This RFC adds
`createScene(canvas, engine, layers)` and six layer factories: `backdrop({…})`, `road()`, `field({…})`,
`sky()`, `scenery({…})`, `text({…})`. The library draws the listed layers in its own fixed order, whatever the
list order. A track section with no listed layer is an error, and so is a listed layer with no section.
Each pass leaves the GL state as it found it. Each layer owns its error codes and their messages. The
pixels stay the same: a GL-spy golden recorded before the first edit must match when every layer is
listed, in any order. The cost: a page must name its layers, and the two apps move to the new call.

---

## Context

**Today** (`packages/engine-binding/src/webgl.ts`):

```
  new SceneRenderer(canvas, engine)                                       webgl.ts:47-97
     road  = new RoadPass        always
     sky   = new SkyPass         always
     field   = max_field_draw_bytes()   > 0 ? new FieldPass   : null      the size decides
     scenery = max_scenery_draw_bytes() > 0 ? new SceneryPass : null
     text    = max_text_draw_bytes()    > 0 ? new TextPass    : null

  render(ts)                                                              webgl.ts:99-194
     set_aspect · update(dt) · viewport
     clear to GROUND (0.6, 0.584, 0.165)                                  webgl.ts:148-149
     road ─► field
     scissor above the horizon, clear to SKY BLUE (0.53, 0.81, 0.98)      webgl.ts:173-177
     sky ─► scenery ─► text
```

- **The order is a correctness rule** (rule 1, [07-one-frame.md](~/works/interactive-resume/docs/engine-library/07-one-frame.md)).
  Road and field are opaque and write depth. Scenery and text blend, so they need the depth that road
  and field wrote, and they must come after the sky overpaint (Foundations §9, §13).
- **The GL state.** Scenery, text and sky restore `BLEND`, `depthMask` and `SCISSOR_TEST`
  (`scenary.ts:197-215`, `text.ts:185-211`, `sky.ts:77-99`). Every pass calls `enableVertexAttribArray`
  (`road.ts:163`, `field.ts:235,296`, `scenary.ts:168`, `text.ts:167`, `sky.ts:86`). No pass calls
  `disableVertexAttribArray`. So an attribute array stays on after its pass. Whether this is harmless in
  every order is not verified (rule 3).
- **The callers.** The studio (`apps/studio/components/Preview.tsx`) and the resume
  (`apps/resume/src/lib/engine/EngineCanvas.svelte`) each build a `SceneRenderer`, decode each atlas,
  and call `setSceneryAtlas`, `setFieldAtlas`, `setTextAtlas` and `setFieldTexture` (`webgl.ts:200-220`).
- **The error messages live in the studio** (`apps/studio/lib/errors.ts:4`, coupling h in
  [03-coupling.md](~/works/interactive-resume/docs/engine-library/03-coupling.md)). A library user gets a code with no text.
- **`scenary.ts` is misspelled** (PRINCIPLES §18).

**Foundations.** §6: a `fill_*_and_view` view is valid only until the next WASM call that can grow
memory, so each pass uploads its view at once. §7: WebGL 1 state is global, so each pass must restore
what it changes. §9: road and field write depth. §12: each layer owns its atlas texture. §13: the blended
passes depend on order.

---

## Decision

1. **The call.**

   ```ts
   const scene = createScene(canvas, engine, [
     backdrop({ ground: [0.6, 0.584, 0.165], sky: [0.53, 0.81, 0.98] }),   // the resume's colours
     road(),
     field({ atlas: fieldBitmap }),
     sky(),
     scenery({ atlas: spriteBitmap }),
     text({ atlas: fontBitmap }),
   ]);
   // each frame, in Stage A:
   scene.draw();          // set_aspect + the fills + the passes, in the library's order
   ```

   In Stage A, the page still moves the engine itself (`seek`, `update`), as today. `scene-wasm-handoff`
   replaces `scene.draw()` with `scene.draw(state)` (decision 10).
2. **The library's order.** Backdrop clear → road → field → backdrop sky fill → sky → scenery → text.
   `backdrop()` owns two slots (decision 32). A layer that is not listed is skipped. The list order has no
   effect. The depth clear belongs to the frame, not to a layer: when `backdrop()` is listed, the library
   makes today's one call, `clear(COLOR | DEPTH)` with the ground colour, so the full-list golden does not
   change; when it is not listed, the library clears depth only. Then nothing clears the colour, and the
   last frame's pixels stay where no layer draws. That is the page's choice.

   > **For Tiger (found at self-review, 2026-11-28): the sentence about the last frame is false.** With
   > the default `preserveDrawingBuffer: false`, WebGL clears the drawing buffer after each composite (WebGL
   > 1.0 §2.2). The canvas is opaque, so a pixel that no layer draws is black. Measured in Chrome 158: black
   > with the default, the earlier colour only with `preserveDrawingBuffer: true`. The code does what the
   > Decision says (it clears depth only); the consequence differs. A page that wants the old pixels creates
   > the context itself, with that option, before `createScene`. The Decision text is not changed.
3. **Listed ⇔ declared.** The engine gets one new getter, `layers(): Uint8Array`, which returns the
   section tags of the loaded track (from `lib-tagged-track`). `createScene` compares it with the list.
   A section with no listed layer gives `LAYER_UNLISTED`. A listed layer with no section gives
   `LAYER_MISSING`. ROUTE belongs to the core: every track has it, because the camera follows it
   (decision 28), so it never needs a listed layer. `road()` draws the route, with LANES when the track has
   them; `sky()` and `backdrop()` have no section. None of the three is ever `LAYER_MISSING`.
4. **A layer's inputs are its options.** Atlases, and the field's FILE-mode textures, move from the
   `set*Atlas` methods into the factory options. A layer with a missing atlas throws at `createScene`.
   Today the pass waits for the atlas and draws nothing (`webgl.ts:87-94`). That is a silent failure.
5. **Each pass leaves the GL state clean.** After its draw, a pass disables each attribute array it
   enabled. With rules 1–3 kept, the passes can run in any subset.
6. **Each layer owns its codes and messages.** A `MovebyError` has `code` and `message`. The messages
   move from `apps/studio/lib/errors.ts` into a table in each layer's file. The studio imports them. The scenery and text tables also hold
   `SCENE_VALUE` (decision 36): a value from `scene.wasm` that is not finite, or a size below 0.
7. **Rename** `scenary.ts` to `scenery.ts`.
8. **`sky()` does not need `backdrop()`.** Today the sky pass reuses the overpaint's scissor band
   (`webgl.ts:148-184`). The library computes that band from `horizon_ndc_y()` each frame and passes it to
   both layers.
9. **The backdrop's colours** are its options, `backdrop({ ground, sky })`, with neutral defaults: black
   ground, white sky (decision 33). The resume passes its two colours. Decision 33 names the options;
   Claude's reading puts them on `backdrop()`, because decision 32 made it the owner.

### The draw, with layers left out

```
  list = [scenery(), backdrop(), road()]             track sections = {ROUTE, SCENERY}
     createScene: layers() = [1, 4] ✓ ROUTE is the core's; SCENERY matches scenery()
     draw:   backdrop clear ─► road ─► (field: not listed) ─► backdrop sky fill ─► (sky: not listed)
             ─► scenery ─► (text: not listed)
```

---

## Architecture / Design

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **List order is ignored; the library sorts by a fixed slot (chosen)** | a page cannot reorder passes | rule 1 stays the library's job (map §10.5) |
| Draw in list order | a wrong list draws wrong pixels, with no error | puts a correctness rule on the developer |
| Keep `SceneRenderer`, add flags | two shapes of one API | decision 15 names one shape |
| A missing atlas draws nothing until it arrives (today) | a blank layer with no message | breaks Core Principle 3. An async page can call `createScene` after the images decode. |

### The backdrop and the clear colours

The backdrop is the ground clear, the sky-blue overpaint above `horizon_ndc_y()`, and the scissor band
that the sky pass reuses (`webgl.ts:148-184`). Decision 32 makes it a layer, `backdrop()`. Today one call,
`gl.clear(COLOR | DEPTH)`, clears both buffers (`webgl.ts:149`). So the split keeps the depth clear with
the frame: road and field depth-test against it, with or without `backdrop()` (Decision 2). The two
colours are the resume's grass mean and sky blue (coupling j). They become `backdrop()` options with
neutral defaults (decision 33; Decision 9).

---

## Implementation Plan

### Phase 1 — record today's GL calls

1. Extend the GL spy (`packages/engine-binding/tests/webgl-buffer-upload.test.mts`, from
   `moveby-bootstrap`) to record every call in one
   `render()`: its name and arguments, in order, including `enable`, `disable`, `clearColor`,
   `scissor`, `useProgram`, `bindBuffer`, `enableVertexAttribArray` and `drawElements`.
2. Record one golden sequence with every layer present, from today's `SceneRenderer`. Commit it as
   `tests/fixtures/scene-gl-calls.golden.json`.
3. Add a test that reports the enabled attribute arrays after each pass. Record today's result as a fact
   in the test's comment. It is expected to show arrays left on.
4. **Test gate (objective):** `bun test` is green with the new golden.
5. **Comprehension gate (deferred by Tiger's order, D12):** "In today's renderer, which attribute locations
   are still enabled while the sky pass draws, which pass enabled them, and which call would disable one?"

**Built (2026-11-28).** The recording spy is `tests/recording-gl.mts`. It names each GL object by what it
is (shader files, buffer content, uploaded image, uniform name), not by creation order, so Phase 2 can
build the passes in a different order. The golden holds two lists: the frame calls in order, and the setup
calls sorted. The setup list is more than the plan asked: it catches a lost or an added setup call.
The fake engine moved to `tests/fake-engine.mts`. Result of step 3: after each of the five passes, the
enabled set is {0, 1, 2, 3, 4, 5, 6, 7}.

### Phase 2 — `createScene` and the factories

1. Add `layers()` to `Engine` (both flavors). It returns the section tags.
2. Add `packages/engine-binding/src/scene.ts`: `createScene`, the six factories, the slot sort, the
   listed ⇔ declared check, and `scene.draw()`.
3. Keep `SceneRenderer` unchanged until Phase 4. It is the reference that recorded the golden.
   (Changed in Phase 2: a wrapper over `createScene` cannot work. `SceneRenderer` registers its images
   after construction, and Decision 4 removes that path. No caller in this repository needs the wrapper.)
4. **Test gate (objective):** the GL golden matches for the full list in three list orders. A subset
   list draws only its passes. `LAYER_UNLISTED` and `LAYER_MISSING` each have a test. A list without `backdrop()` clears depth and not
   colour (GL spy).
   `lib-baseline-gate` is green with no bless.
5. **Comprehension gate (deferred by Tiger's order, D13):** "The track's sections are {1, 4}. The page
   lists `[road(), field({ atlas })]`. Which code does `createScene` throw, why that one and not the other,
   and has the canvas been asked for a context?"

**Built (2026-11-28). Rules the plan did not state:**

- **Images.** `scenery()` and `text()` need `atlas`. `field()` needs `atlas` or `textures`, because the
  engine does not say which of the two a track uses. Each gives its own `*_IMAGE_MISSING` code.
- **Two more codes.** `LAYER_DUPLICATE` (a layer listed twice would replace itself silently) and
  `WEBGL_UNSUPPORTED`.
- **No numeric slot sort (ST1).** The scene has one named member for each layer. `draw()` calls them in the
  fixed order, one line each.
- **`MovebyError`** exists from this phase, in `src/errors.ts`, because the tests of this phase need it.
- **All checks run before `getContext`.** A rejected list leaves no GL state behind.

### Phase 3 — a clean GL state

1. Each pass disables the attribute arrays it enabled, after its draw.
2. Rename `scenary.ts` to `scenery.ts`. Update `passes/index.ts`.
3. Update the golden: only the new `disableVertexAttribArray` calls may differ. The test checks this
   diff by filtering those calls out and comparing the rest with the Phase 1 golden.
4. **Test gate (objective):** the enabled set is empty after every pass. The filtered golden matches.
5. **Comprehension gate (deferred by Tiger's order, D14):** "Move the road pass's `disableAttributes` line
   to the line above `drawElements`. Which attribute test fails, which one still passes, and why?"

**Built (2026-11-28).** The golden file did not change. The test filters 29 disable calls out and compares
the rest. One more test than the plan asked: at every draw, the enabled arrays are exactly the ones the
current program reads. It alone catches a disable that is placed before its draw.

### Phase 4 — errors, and `SceneRenderer` removed

(Changed 2026-11-28, decision 54. The two apps are in interactive-resume. They keep that repository's
engine until they switch, so this phase no longer moves them.)

1. Add `MovebyError` and one message table per layer. The messages come from interactive-resume's
   `apps/studio/lib/errors.ts`. The studio imports the tables when it switches (`studio-preview`).
2. Remove `SceneRenderer`. `Preview.tsx` moves to `createScene` in `studio-preview` Phase 1, and
   `EngineCanvas.svelte` in `resume-on-moveby` Phase 4. Their render checks move with them.
3. **Test gate (objective):** `bun test` and `tsc --noEmit` are green. The GL-spy golden of Phase 1
   still matches for the full list.
4. **Comprehension gate (deferred by Tiger's order, D15):** "`field()` has only `atlas`, and the track holds
   a span with a texture ground. Does `createScene` throw? If not, where and when does the error show, and
   with which code?"

**Built (2026-11-28).**

- `webgl.ts` is gone. The package exports `./scene` in place of `./webgl`.
- **The message tables follow the engine, not the studio's file.** `TEXT_CAMERA_Z` and `TEXT_FALL` are left
  out, because the engine cannot raise them. Six engine codes that the studio had no text for have one now.
  `ERROR_MESSAGES` joins the tables. `tests/errors.test.mts` reads the engine source and fails when a code
  has no message, or a message has no code.
- **For Tiger: a missing field image can show late.** `createScene` throws when `field()` has no image at
  all. When it has one of the two kinds and the track needs the other, the first frame that draws that span
  throws `FIELD_IMAGE_MISSING`. Example: every field span in a track file is an atlas cell, so
  `field({ textures })` alone passes `createScene`, and the first frame that shows a field throws. The rest of
  that frame is not drawn, and each later frame that shows the span throws again. A missing tile also leaves
  the field's attribute arrays on. As copied, the pass skipped the span without a word. The other choice is a
  new engine getter that says which images a track uses, so that `createScene` can check. This RFC does not
  add one.
- **Two more codes:** `SCENERY_CAPACITY` and `TEXT_CAPACITY`, for the Uint16 index limit.
- The spy tests of the copied renderer now drive `createScene`. The two tests of a late image were removed.
- **eslint did not run:** this repository has no eslint setup.

---

## Requirements

### Functional

- [ ] `createScene` accepts any subset of the six layers, in any order, and draws them in the fixed
      order.
- [ ] A track section with no listed layer, and a listed layer with no section, each throw a
      `MovebyError` with a code and a message.
- [ ] A missing atlas throws at `createScene`.
- [ ] No pass leaves an attribute array enabled.
- [ ] Every frame clears depth, with or without `backdrop()`.

### Non-functional

- [ ] The GL call sequence with every layer listed equals the Phase 1 golden, except for the added
      `disableVertexAttribArray` calls.
- [ ] No new runtime dependency. The React hook (`client.ts`) is untouched (F3).

---

## Non-goals

- **The state record and `scene.draw(state)`.** `scene-wasm-handoff` adds them.
- **The camera's offsets.** `lib-route-camera` adds them; the horizon reads the camera, so it follows.
- **The atlas grid and font metadata (H2).** The options take images only. The grids stay in the track.
- **The React hook and packaging.** `lib-package` decides them (F3, F4).

---

## Open Questions

*None.* The backdrop is a layer, `backdrop()` (decision 32). Its colours are options with neutral
defaults (decision 33).

---

## Constraints

- **Draw order is the library's rule**, not the developer's (map §10.5).
- **Fail loud** (Core Principle 3): no blank layer without an error.
- **Each pass restores the GL state it changes** (Foundations §7).
- **Run the real gates:** `tsc --noEmit` and eslint, not only `bun test`
  (`feedback_scoped_commit_in_shared_tree.md`).

---

## Sub-tasks

**ST1 — the slot sort.**

```ts
const SLOT = { road: 1, field: 2, sky: 4, scenery: 5, text: 6 } as const; // 3 = the sky overpaint
const passes = layers.map((l) => l.build(gl, engine)).sort((a, b) => SLOT[a.kind] - SLOT[b.kind]);
```

**ST2 — listed ⇔ declared.**

```ts
const OWNER = { 2: "road", 3: "field", 4: "scenery", 5: "text" } as const;   // LANES, FIELD, SCENERY, TEXT
const TAG = { field: 3, scenery: 4, text: 5 } as const;
for (const tag of engine.layers()) if (tag !== 1 && !listed.has(OWNER[tag])) throw unlisted(tag); // 1 = ROUTE: core
for (const kind of ["field", "scenery", "text"] as const) if (listed.has(kind) && !declared.has(TAG[kind])) throw missing(kind);
```

The LANES section belongs to `road()`, so a track with LANES needs `road()` in the list.

---

## References

| Topic | File / URL |
|-------|-----------|
| API (i), every layer optional | `docs/engine-library/10-decisions.md` 15, 17 |
| The four frame rules | `docs/engine-library/07-one-frame.md`; map §10.5 |
| Today's renderer | `packages/engine-binding/src/webgl.ts:47-220` |
| GL state in the passes | `scenary.ts:168, 197-215` · `text.ts:167, 185-211` · `sky.ts:77-99` · `road.ts:163` · `field.ts:235, 296` |
| The GL spy | `packages/engine-binding/tests/webgl-buffer-upload.test.mts` (copied from interactive-resume's `apps/studio/tests/`) |
| Error messages today | `apps/studio/lib/errors.ts:4` |
| Foundations | `.claude/ENGINE_FOUNDATIONS.md` §6, §7, §9, §12, §13 |
| The track sections | `.claude/tasks/lib-tagged-track.md` |
