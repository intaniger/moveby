# Task: lib-value-entry — the JS entry of the value block: a staging view and one commit per frame

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

## Status — latest (2026-12-01)

**Implemented, phase 1 of 1.** The code is commit `8c28121` on local `main` (off `996eed9`), with this
record in the commit after it. Not pushed. Another session was editing `.claude/tasks/` in the same
working tree, so the build did not switch to a branch. Tiger ordered the phase built without a T5
stop. One comprehension question is owed (D30, below). Review (T8) waits for Tiger.

**Base record.** `996eed9` is `main` and `origin/main`.

| What | Base `996eed9` | Now |
|------|----------------|-----|
| Rust tests (both flavors) | 456 | 466 |
| `test:wasm` | 44 | 48 |
| binding tests (`bun test`) | 37 | 39 |
| clippy, six forms | 0 warnings | 0 warnings |
| `baseline_test` | 5 green, no bless | 5 green, no bless |
| full `.wasm`, `build:stable` | 214187 bytes | 216375 bytes (+2188) |
| core `.wasm`, `build:stable` | 167876 bytes | 170081 bytes (+2205) |

**Measured results.**

- `.d.ts`, both flavors, signatures: exactly two methods join — `commit_value_block(): number` and
  `value_view(): Float32Array`.
- The generated glue of both methods is `const ret = wasm.engine_*(this.__wbg_ptr); return ret;`.
  Neither names `__wbindgen_malloc`. A `bun test` pins this in `dist/` and `dist-core/`.
- A frame that a typed array wrote through the real view lands in Rust. The live block, the emitted
  card and the seat equal a twin's (`value_entry_wasm_test.rs`, both flavors).

**Where the build differs from the plan.**

- **`from_core` now sizes the value block.** Before, three `demo*` constructors with no scenery and
  no text never called `install_layers`. Their block was 0 long. The new commit reads the block's
  first two slots, so `Engine::demo()` plus `commit_value_block()` panicked. Reproduced: "index out
  of bounds: the len is 0 but the index is 0". Now `from_core` calls `install_layers(None, None)`.
  Every engine has a block. The cost is one 16-byte allocation per construction, which `from_parts`
  replaces at once.
- **One doc comment outside the plan's list changed.** `set_camera_offset` said "The library calls
  this each frame with the scene's camera block". That is the option decision 62 rejected. The
  `.d.ts` carries the new text.
- **Two placed emits changed one comment each.** `layers/scenery.rs` and `layers/text.rs` named
  `set_value_block` as their validator. They now name `adopt_value_block`.
- **The glue test adds one precondition to `bun test`.** It reads `dist/` and `dist-core/`, which
  `build:stable` writes. Without them it fails and names the command. The `bun test` row of
  `CLAUDE.md` §10 does not say this yet.
- **Step 2 is load-bearing in one file of two.** With `0, 0` in the camera slots,
  `placed_label_matches_road_label` fails (a vertex moves 2.679e-2). Text projects in Rust with the
  seated camera. `a_bad_placed_label_value_fails_loud` passes either way. Its block carries the
  default seat for consistency.

**A wording gap for Tiger.** The requirement says "No allocation per frame, in JavaScript or in
WebAssembly memory". WebAssembly memory: true, and pinned. JavaScript: `value_view()` makes one thin
`Float32Array` object per call. It is the same wrapper that each `fill_*_and_view` makes. It copies
no bytes. No design with a view can do less. The requirement's words promise more than a view gives.

**Comprehension debt.**

- **D30 (Phase 1).** A staged frame holds NaN in slot 1 (the camera's `y`) and in slot 4 (the card's
  `x`). `commit_value_block()` returns which number, and how many of its two writes run — the copy
  into `values`, the call to `set_camera_offset`? Name the line that decides this.

**Still stale, outside this plan's write-set.** `docs/architecture/` says the value block has no JS
entry (`01-how-it-works.md`, `03-engine-structs.md`, `04-binding.md`, `13-known-gaps.md`,
`README.md`). `CLAUDE.md` §10 names the `bun test` row without the glue test.

---

## Summary

`lib-world-objects` built the engine's value block and its all-or-nothing entry, `set_value_block`. The
entry is Rust-only: JavaScript cannot give the engine a frame of values. This plan adds the JS entry. The
engine keeps a staging block of the same length. JavaScript writes one frame into a view of it, then
calls `commit_value_block`, which checks the staging block, copies it into the live block and seats the
camera from the block's two camera slots (decision 62). No call allocates. The costs: a second block
of the same length (about 8 KB at the corpus size), one copy inside the engine per frame, and two paths
that can set the camera.

---

## Context

```
 TODAY    Rust only:  engine.set_value_block(&[f32])  ─► check_value_block ─► copy into `values`
          JS:         —   (engine.rs:353–516 is the plain impl, not the #[wasm_bindgen] block :107–351)

 AFTER    JS:  const stage = engine.value_view();      a Float32Array over `staging` (Rust memory)
               stage[i] = …  for every slot              the scene module's gather (scene-wasm-handoff)
               const bad = engine.commit_value_block(); check `staging`, then copy into `values`
               bad === -1 ? draw : fail loud with slot `bad`
```

- The block: `values: Vec<f32>` (`engine.rs:58`), sized once by `install_layers` (`:427`). Its length is
  `value_block_len()` (`:470`). Its layout is `[camera 2][asset 2·A][object 9·O][label 9·L]` (the
  records grew from 7 and 6 to 9 each: `scene-wasm-handoff`, decision 75).
- The check: `check_value_block` (`:492`) calls each layer's `check_values` (`layers/scenery.rs:301`,
  `layers/text.rs:137`). It returns the first bad index.
- **The camera slots.** `check_value_block` checks slots 0 and 1, and no code reads them. The camera
  takes its seat from `set_camera_offset`, which ignores a value that is not finite and says nothing
  (`Core::set_camera_offset`, `core.rs`). So a bad camera value does not fail loud today.
- **Why not a slice argument.** A `#[wasm_bindgen]` function that takes `&[f32]` makes the generated glue
  allocate in Rust memory on each call: `from_config_bytes(&[u8])` goes through
  `passArray8ToWasm0(bytes, wasm.__wbindgen_malloc)` (`dist/wasm_engine_bg.js:167`, `:542–547`).
- **The view pattern exists.** Each pass gets `js_sys::Float32Array::view` over a Rust `Vec` that never
  grows after construction (`macros.rs:64`). JavaScript takes a new view each frame, because a view
  dies when the WebAssembly memory grows.

**Foundations.** §6: the per-frame seam rule, "full size at construction; a fill never allocates". The
§6 hook: a new `#[wasm_bindgen]` export declares its build flavors.

---

## Decision

1. Add `staging: Vec<f32>` to `Engine`, sized by `install_layers` to the length of `values`. Its two
   camera slots start at the default seat (0, `CAMERA_HEIGHT`).
2. Add two `#[wasm_bindgen]` methods, in both flavors:
   - `value_view() -> Float32Array`: a view of `staging`. A command-free query (`PRINCIPLES.md` §19).
   - `commit_value_block() -> i32`: run `check_value_block` on `staging`. On success, copy `staging`
     into `values`, seat the camera from slots 0 and 1, and return −1. On a fault, change nothing (the
     camera too) and return the bad index.
3. `set_value_block` stays for the Rust tests. It and `commit_value_block` run one private function:
   check, copy, seat the camera.
4. The camera moves only at a commit, never at a draw. `values` starts as zeros, so a draw that read the
   camera from it would put a new engine's eye on the road surface.
5. `set_camera_offset` stays, for a page with no scene. The last write wins.

---

## Architecture / Design

| Option | Cost | Verdict |
|--------|------|---------|
| **A staging view, then one commit (chosen)** | one block more; one copy inside the engine | no allocation; all or nothing holds |
| `set_value_block(&[f32])` exported as is | the glue calls `__wbindgen_malloc` each frame | rejected: breaks "no allocation per frame" |
| A view of the live block, then a check | no extra block | rejected: a bad value is already in the live block when the check fails, so a fault is not all or nothing |
| The scene module writes into the engine's memory | no copy | rejected: a moveby-lang module has its own memory, with min = max and no imports (`~/works/ride/README.md`, "A host of the WebAssembly module") |

**The camera slots (decision 62).**

| Option | Cost | Verdict |
|--------|------|---------|
| **The commit seats the camera from the slots (chosen, Tiger 2026-12-01)** | two paths set the camera; the tests that write the slots change | a bad camera value rejects the whole frame; decision 59 stays |
| Keep the slots unread | one value has two places; the library must check the camera itself | rejected: without that check a bad value is silent |
| Remove the slots | amends decision 59; changes the engine, its tests and this plan | rejected: the camera stays outside the frame's check |
| `set_value_block` does not seat the camera | the two entries behave differently | rejected: the Rust tests would not cover what the page runs |

---

## Implementation Plan

Record the base first: the test counts, both `.d.ts` files, and the generated glue
`dist/wasm_engine_bg.js`.

### Phase 1 — the staging block and the two methods

1. `engine.rs`: the field, its size and its default seat in `install_layers`, the private function, the
   two methods in the `#[wasm_bindgen]` block. Correct the `check_value_block` comment ("their consumer is
   `lib-route-camera`") and the `VALUES_CAMERA_SLOTS` comment in `base/consts.rs`.
2. `tests/placed_test.rs` and `tests/text_test.rs`: their blocks write 0, 0 into the camera slots. Write
   0, `CAMERA_HEIGHT` instead, so the projections they assert do not move.
3. New tests in `tests/placed_test.rs`: a commit of a good block equals `set_value_block` of the same
   block; a commit with a NaN at slot `k` returns `k` and leaves `values` unchanged; a NaN at slot 1
   returns 1 and leaves `camera_basis` unchanged; a commit with 1.5, 3.0 in the camera slots gives the
   same `camera_basis` as `set_camera_offset(1.5, 3.0)` on a twin; a track with no scenery and no text
   layer gives a view of length 2 (`VALUES_CAMERA_SLOTS`), and a commit of that untouched view succeeds
   and leaves `camera_basis` unchanged.
4. A wasm test (`test:wasm`): JavaScript writes the view, commits, and reads the result back through the
   Rust test hook.
5. A glue test (`bun test`): the generated functions `value_view` and `commit_value_block` in
   `dist/wasm_engine_bg.js` and `dist-core/wasm_engine_bg.js` name no `__wbindgen_malloc`.
6. **Test gate (objective):** `bun run test` green; clippy 0; `baseline_test` green with no bless; the
   `.d.ts` diff of both flavors is exactly the two new methods.
7. **Comprehension gate (subjective):** D30, in the status section. Tiger must answer it correctly to
   reach `verified:1`.

---

## Requirements

### Functional

- [x] JavaScript can give the engine one frame of values.
- [x] A bad value changes nothing and names its slot. This includes the two camera values.
- [x] A good commit seats the camera from slots 0 and 1.

### Non-functional

- [x] No allocation per frame, in JavaScript or in WebAssembly memory, on this path. See "A wording
  gap for Tiger" in the status section for the JavaScript half.
- [x] Both build flavors have the entry.

---

## Non-goals

- **The gather from a scene module.** `scene-wasm-handoff` does it.
- **Who sets the camera values.** The scene's `camera_x` and `camera_y` fields do (decision 68;
  `scene-wasm-handoff`). This entry seats the camera from whatever the two slots hold.

---

## Open Questions

*None.*

---

## Constraints

- **No allocation per frame** (`ENGINE_FOUNDATIONS.md` §6).
- **All or nothing** (decision 59; `lib-world-objects`).
- **Prove the JS surface** (`CLAUDE.md` §10): diff both `.d.ts` files.
- **Seam error codes, never console** (`feedback_wasm_seam_error_codes.md`): the commit returns an index;
  the binding names the fault.

---

## References

| Topic | File / URL |
|-------|-----------|
| The value block and its check | `.claude/tasks/lib-world-objects.md`; `packages/wasm-engine/src/engine.rs:427–516` |
| The view pattern | `packages/wasm-engine/src/macros.rs:55–70` |
| The allocation in the glue | `.claude/research/moveby-lang-integration-guide-20261201.md` §5 |
| Foundations | `.claude/ENGINE_FOUNDATIONS.md` §6 |
