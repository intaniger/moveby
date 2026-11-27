# Task: scene-wasm-handoff — `scene.wasm` computes the camera and every value; `scene.draw(state)` draws them

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Summary

This RFC joins the language to the engine. It compiles the lowered scene from `scene-grammar` to
`scene.wasm`, with one export per lowered function. It adds `loadTrack(trackBytes, sceneBytes)`, which
checks that the module and the track agree. It adds the per-frame call that Tiger named:
`scene.draw(state)` with a new typed record each frame (decisions 9 and 10). The library calls
`scene.wasm` with the record's numbers in schema order, hands the results to the engine's placed objects
and labels (`lib-world-objects`), sets the camera's place and offsets (`lib-route-camera`), then draws. The values cross
from `scene.wasm` to the engine by F1 = (2): one batch call, `fill`, then one copy (decision 42). The
cost: one new object per frame (the record, accepted in decision 9), and a module that ride's proofs do
not cover, so a page must load only a `scene.wasm` that the build made.

---

## Context

**The chain after this RFC:**

```
  page:      scene.draw({ position, time })                     a SceneState from track.d.ts
               │
  library:     ├─ read each STATE field by name, in schema order   missing or not a number → STATE_FIELD
               ├─ engine.seek(state.position)                     the camera's place on the route (decision 26)
               ├─ scene.wasm  ── F1 hand-off ──►  camera offsets (2) + asset sizes (2 per asset) + placed values (7 per object, 6 per label)
               ├─ engine.set_camera_offset(x, y)                  lib-route-camera
               ├─ engine value stores                              lib-world-objects
               └─ the fills and the passes, in the library's order  lib-layer-composer
```

**What each part already gives.**

| Part | Gives | RFC |
|---|---|---|
| the lowered ride text, the STATE section, the placed entries with their function names, `track.d.ts` | the scene's shape | `scene-grammar` |
| placed objects and labels with a value store sized at construction | where the values go | `lib-world-objects` |
| a camera on the route with two offsets; no integrator | where the camera goes | `lib-route-camera` |
| `createScene` and the fixed draw order | the draw | `lib-layer-composer` |
| the cost of each hand-off option | a check of the F1 choice | `scene-handoff-spike` |

**What ride must give first.** ride's `wasm-backend` RFC (`proposed` on ride's board, uncommitted in
`~/works/ride`) compiles a program to one export, `main(s, t, …)`. A scene needs one export per lowered
function, with the state fields as parameters in order. That change is `ride-many-exports`, an external
row on `_library-extraction.md`. This RFC does not start before ride ships it.

**The weaker check.** The browser checks that `scene.wasm` is valid WebAssembly. ride's two proofs (no
recursion, total functions) run in ride's compiler, not on the module
([05-the-language.md](~/works/interactive-resume/docs/engine-library/05-the-language.md), "Cost"). So the library must load
only a module that `moveby build` made, and check its exports against the track.

**Foundations.** §6: the value store follows the seam rule "full size at construction; a fill never
allocates". §1/§2: the camera offsets and the world values feed the projection unchanged. §14: the hand-off
cost claim comes from the spike's protocol, not from this RFC.

---

## Decision

1. **Compile.** The scene compiler calls ride's many-export backend on the lowered text, with the export
   list = every lowered name, and the parameters = the STATE fields in order.
2. **`loadTrack(trackBytes, sceneBytes)`** builds the engine from the track, then compiles and
   instantiates `scene.wasm`. It checks that every function named by the assets, the placed entries and the
   camera exists, with one `f32` parameter per STATE field and one `f32` result. A mismatch gives `SCENE_EXPORT`.
3. **`createScene<SceneState>(canvas, track, layers)`** and **`scene.draw(state: SceneState)`**. The type
   comes from `track.d.ts`. Each frame the library reads each STATE field by name. A field that is missing
   or is not a finite number gives `STATE_FIELD`. A value from `scene.wasm` that is not finite, or a size below
   0, gives `SCENE_VALUE` (decision 36; the check is in `lib-world-objects`). Keys that the schema does not name are ignored: the
   TypeScript type already rejects them in page code, and a runtime check would allocate each frame.
4. **The hand-off is F1 = (2)** (decision 42). `scene.wasm` exports `fill(<state fields>)`. It calls each
   lowered function and writes the results, in the track's order, into its own memory. The library then
   copies that block into the engine's value store with one `TypedArray.set`. Who writes `fill` is Open
   Question 1.
5. **The library keeps no reference to the record.** It copies the numbers it needs, then returns.
6. **A track with no STATE section** keeps the Stage A form, `scene.draw()`, with the host moving the
   road-frame objects by `seek` and `update`. This form exists only until `resume-on-moveby`.

---

## Architecture / Design

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **The library reads the record by the schema's field names (chosen)** | a lookup by name per field per frame | matches decision 9; the type and the check share one schema |
| A positional array `scene.draw([120, 3.2])` | no names, an order the page must remember | rejected in the state-schema round (decision 9) |
| A sealed handle `scene.state.position = 120` (zero allocation) | the record lives across frames; values can go stale | Claude's earlier option; Tiger chose the typed record each frame |
| Load any `scene.wasm` without checks | a wrong module draws garbage | breaks Core Principle 3 |

---

## Implementation Plan

### Phase 1 — compile the scene

1. Call ride's many-export backend from the scene compiler. Write `scene.wasm`.
2. Differential test: for the Quick Start scene and for `track.bin`'s size (generated scene, 193 objects
   and 82 labels), every export at 50 states equals ride's interpreter (`~/works/ride/runtime/`), within
   the tolerance that ride's `wasm-backend` RFC states for its imported `sin` and `cos`.
3. **Test gate (objective):** the differential test green.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — `loadTrack` and its checks

1. Add `loadTrack`. Check the exports and their arity against the assets, the placed entries and the STATE section.
2. Tests: a module with a missing export, a module with a wrong arity, and a module built for another
   track each give `SCENE_EXPORT`.
3. **Test gate (objective):** the tests green in `bun test`.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:2`.

### Phase 3 — the hand-off and `scene.draw(state)`

1. Build F1 = (2): the engine's value view, `fill`, and the one copy.
2. Add `scene.draw(state)` and `STATE_FIELD`.
3. Tests: one frame's values in the engine's stores equal the exports' results; a missing key and a
   `NaN` each give `STATE_FIELD`; a `NaN` from `scene.wasm` gives `SCENE_VALUE`; a GL-spy run shows no allocation-related call per frame.
4. **Test gate (objective):** the tests green; `lib-baseline-gate` green with no bless (a track with no
   STATE section takes the old form).
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:3`.

### Phase 4 — the Quick Start, end to end

1. A test page: the Quick Start scene with a one-segment road file and only `scenery()` and `text()`
   listed (decision 28: the route serves the camera). The tree pulses; the HELLO sign grows between
   `position` 20 and 35.
2. A type test: `scene.draw({ position: 1 })` fails `tsc` (`// @ts-expect-error`), because `time` is
   missing.
3. **Test gate (objective):** the type test and the GL-spy test green; screenshots at `position` 0, 27.5
   and 40 recorded and checked by Tiger.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:4`.

---

## Requirements

### Functional

- [ ] `loadTrack` rejects a `scene.wasm` that does not match the track.
- [ ] `scene.draw(state)` draws the frame that the record describes, and nothing from an earlier record.
- [ ] A missing or non-number field fails loud.

### Non-functional

- [ ] The hand-off cost at `track.bin`'s size stays within the spike's measured number for the chosen
      option (re-measured once in Phase 3).
- [ ] No allocation per frame inside the library, except what decision 9 accepts (the page's record).

---

## Non-goals

- **The CLI** (`moveby build`). `moveby-build` wraps the compile step.
- **Deleting the road-frame path, `spring.rs` and the per-frame `expr.rs`.** `resume-on-moveby` deletes
  them after the content moves.
- **The React hook and the package shape.** `lib-package`.

---

## Open Questions

1. **Who writes `fill`?** F1 = (2) needs a `fill` export that calls every lowered function and writes the
   results into `scene.wasm`'s memory. ride's language has no memory writes, so a code generator must add
   it. (a) ride's wasm backend emits `fill` beside the per-function exports. (b) moveby's build adds
   `fill` to the module that ride makes, with a WebAssembly rewrite tool. (c) moveby's build writes a
   second small module that imports `scene.wasm`'s functions and exports `fill`. **Recommendation:** (a).
   The export list and the parameters are already `ride-many-exports`' job, and `fill` is one more
   generated export in the same place. The cost: the external row `ride-many-exports` grows, and that
   work is in `~/works/ride`, outside this repository. (b) adds a build tool. (c) adds a third file to
   load, against decision 43.

---

## Constraints

- **Fail loud** (Core Principle 3): `SCENE_EXPORT`, `STATE_FIELD`, `SCENE_VALUE`.
- **Load only the build's own module** (05-the-language.md, "Cost").
- **Write the caller's loop before naming** (`feedback_api_name_must_not_echo_caller_idiom.md`):
  `scene.draw` inside the page's `frame` callback reads clearly.
- **External dependency:** `ride-many-exports` must ship on ride's board first. Write nothing in
  `~/works/ride` from this RFC.

---

## Sub-tasks

**ST1 — reading the record in schema order.**

```ts
for (let i = 0; i < fields.length; i++) {
  const v = (state as Record<string, unknown>)[fields[i]];
  if (typeof v !== "number" || !Number.isFinite(v)) throw stateField(fields[i], v);
  args[i] = v;                                    // args: a Float64Array kept by the scene, no allocation
}
```

---

## References

| Topic | File / URL |
|-------|-----------|
| Decisions 8, 9, 10, 13, 25–28 | `docs/engine-library/10-decisions.md` |
| One frame | `docs/engine-library/07-one-frame.md` |
| The module and its check | `docs/engine-library/05-the-language.md` |
| ride's backend plan | `~/works/ride/.claude/tasks/wasm-backend.md` (uncommitted in ride) |
| The parts it joins | `scene-grammar.md`, `lib-world-objects.md`, `lib-route-camera.md`, `lib-layer-composer.md`, `scene-handoff-spike.md` |
| Foundations | `.claude/ENGINE_FOUNDATIONS.md` §1, §2, §6, §14 |
