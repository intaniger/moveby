# Task: lib-baseline-gate — record today's frames, so every library step can prove it changed nothing

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Summary

The moveby epic reshapes the engine in place before it moves anything (`_library-extraction.md`, Stage A). Each Stage A
step must keep every frame exactly the same. Today no test proves that over real content. This RFC adds
one test file. It drives the engine through a fixed script over the two committed tracks, `home.bin` and
`track.bin`. It records a digest of every value the render passes read, for every frame. It compares each
later run against those digests, bit for bit. The cost: about 0.8 MB of committed digest text, and one
rule. A step may rewrite the digests ("bless") only when its own RFC says that its output changes by
design.

---

## Context

The extraction plan splits one `Engine` struct into a core and layers
([04-core-and-layers.md](~/works/interactive-resume/docs/engine-library/04-core-and-layers.md)). It then gives the track file
tagged sections ([06-the-track.md](~/works/interactive-resume/docs/engine-library/06-the-track.md)). Both steps must not change
a single pixel. The research map asked for this gate before the first edit (map §10.6; the
[07-one-frame.md](~/works/interactive-resume/docs/engine-library/07-one-frame.md) safety-gate section).

**What exists today.**

- `tests/` has 18 test files. They pin geometry on the MOCK demo track (`Engine::demo()`,
  `test_ext.rs:46`) and on synthetic configs. They do not run the two real tracks through a frame
  sequence.
- `EngineTestExt` gives native entries to the production refill path: `fill_vertex_buffer`,
  `fill_field_buffer`, `fill_scenery_buffer`, `fill_text_buffer` (`test_ext.rs:126,160,169,190`). It also
  gives the allocating twins `vertex_buffer`, `field_buffer`, `scenery_buffer`, `text_buffer`
  (`test_ext.rs:30-35`). The `fill_*_and_view` methods return a `js_sys::Float32Array`, so they run only
  in wasm (`macros.rs:15-102`).
- `Engine::from_config_bytes` (`engine.rs:363`) decodes with `config_wire::decode` and builds with
  `from_parts`. Its success path runs natively.

**The engine has history.** A frame is not a pure function of `(position, time)` alone:

```
  seek(s)      ─► position = clamp(s) ─► reconcile_time_triggers()   (engine.rs:405-408)
  update(dt)   ─► time += dt          ─► arm_time_triggers()         (engine.rs:385-392, 914)
                                         └─ stamps a clock per object when its trigger is crossed
```

A time-driven spring starts at the frame where its trigger arms. So the gate must replay a fixed
sequence of calls, as the apps do. A set of independent `(s, t)` points would miss the arming order.

**What the apps call each frame** (the "seek ritual", coupling f in
[03-coupling.md](~/works/interactive-resume/docs/engine-library/03-coupling.md)):

```
  app      set_paused(false) · set_velocity(0) · seek(s)       EngineCanvas.svelte:624-626
  binding  set_aspect(w / h) · update(dt)                      webgl.ts:117, 126
           then the fills and the getters, in render()          webgl.ts:99-194
```

**The content.** Measured on 2026-11-27 with a throwaway probe (deleted after use):

| Track | Bytes | Length | Elevation | Lane spans | Field spans | Field atlas | Objects | Text labels |
|---|---|---|---|---|---|---|---|---|
| `apps/resume/src/routes/home.bin` | 332 | 2 699.17 m | yes | 1 | 1 | yes | 16 | 0 |
| `apps/resume/src/lib/ride/entries/deployment-service/track.bin` | 22 140 | 2 326.91 m | yes | 4 | 16 | yes | 193 | 82 |

Together they cover every Rust layer: road, lanes, field, scenery and text. The sky has no Rust data. It
reads `aspect()` and `sky_parallax()` only (`sky.ts:89,91`).

**Foundations.** The gate pins the WASM→WebGL seam's outputs (Foundations §6: the per-frame views and
their byte-identical refill contract). It pins the camera basis and the depth bounds that every
GLSL-projected pass reads (§1, §2, §9). It is the regression guard that Core Principle 13 makes possible:
the projection path is a pure, deterministic function of the track and the call sequence
(PRINCIPLES §11).

---

## Decision

Add one native test file, `packages/wasm-engine/tests/baseline_test.rs`. For each of the two tracks and
two aspect ratios, it replays one fixed script of engine calls. After each frame it reads every value
that `SceneRenderer.render` reads. It folds each value into a 64-bit FNV-1a digest over the raw `f32`
bits. It compares each frame's digests with a committed golden file. A difference is a failure. There is
no tolerance.

The goldens are written once, at HEAD, before any Stage A edit. Rewriting them needs
`BASELINE_BLESS=1`. Only an RFC that declares a changed output may do that, in its own commit.

---

## Architecture / Design

### What one frame records

The test reads exactly what the binding reads (`webgl.ts:99-194` and the five passes):

| Part | Source (native) | Why it is in the gate |
|---|---|---|
| road vertices | `fill_vertex_buffer` then `vertex_buffer` | the road pass |
| field vertices + 2 range lists | `fill_field_buffer` then `field_buffer`, `field_draw_ranges`, `field_atlas_draw_ranges` | the field pass and its texture buckets |
| scenery vertices | `fill_scenery_buffer` then `scenery_buffer` | the scenery pass |
| text vertices + ranges | `fill_text_buffer` then `text_buffer`, `text_draw_ranges` | the text pass and its colours |
| camera | `camera_basis`, `camera_depth`, `near_plane`, `depth_bounds`, `aspect` | the uniforms of every GLSL-projected pass (§1, §2, §9) |
| road extras | `dash_anchor` | the dash phase uniform |
| backdrop | `horizon_ndc_y`, `sky_parallax` | the ground/sky split and the cloud offset |
| state | `position`, `time` | proves the script itself replayed the same way |

The `fill_*` call comes first because the range getters read the caches that a fill writes. The
allocating twin then gives the content. An existing test pins that the two are equal
(`fill_vertex_buffer`'s contract, `test_ext.rs:122-125`).

### The script

```
  for each track in [home.bin, track.bin]:
    for each aspect in [16/9, 9/16]:                        landscape desktop · portrait phone
      fresh engine from the bytes
      A  forward ride   s = 0, 5, 10, … , track_length       dt = 1/60 per frame
      B  dwell          at 3 fixed s values, 180 frames each  time advances, position holds
      C  back scrub     s = track_length, … , 0 in 50 m steps reconcile_time_triggers on the way back
      each frame:  set_paused(false) · set_velocity(0) · seek(s) · set_aspect(a) · update(1/60)
                   then read every part above
```

- **A** covers every window along both routes, and every position-driven animation.
- **B** lets time-driven springs and the `t` track run to the end (Design §7c). For each track, Phase 1
  picks the three `s` values from its decoded config: positions of time-armed objects where they exist.
- **C** covers `seek` backwards, which re-derives the arm store (`engine.rs:405-408`).

At 5 m steps the script has about 1 100 frames per track and aspect (A about 500, B 540, C about 50).
That is about 4 400 frames in all.

### The digest and the golden file

- **FNV-1a 64**, about ten lines in the test. No new crate. `std`'s `DefaultHasher` is not used, because
  its output may change between Rust releases.
- The input is `f32::to_bits` of each value, in buffer order, plus the buffer length. Two buffers with
  the same values in a different order give different digests.
- One golden file per track: `tests/fixtures/baseline/home.txt` and `track.txt`. One line per frame:

```
  # aspect  frame  part=len:digest …
  1.7778  0412  road=1920:9f3a…  field=640:…  fieldRanges=6:…  sceneryV=…  text=…  camera=…  backdrop=…  state=…
```

- On a failure, the test names the first frame and the first part that differ. It does not stop at a
  hash only. With `BASELINE_DUMP=1` it also writes that frame's full values to `target/baseline-dump/`.

### The inputs

The test reads byte copies of the two app files: `tests/fixtures/home.bin` and
`tests/fixtures/track.bin`. It does not `include_bytes!` a path in another package. So the gate stays
stable when the resume content changes. `lib-tagged-track` migrates these copies together with the app
files.

### Guards against a gate that passes for the wrong reason

A digest of an empty buffer always matches another empty buffer. So the test also asserts facts about
the content, independent of the goldens:

- In script A, at least one frame of `track.bin` has text vertices, and at least one frame of each track
  has scenery and field vertices.
- The road buffer is non-empty on every frame of script A where `s < track_length`.
- The golden file has exactly the expected number of lines.

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **Digest per frame and part (chosen)** | about 0.8 MB of text (4 400 lines of about 180 characters) | a failure names the frame and the part |
| Full value dumps committed | about 20 MB of binary | too large for the repo |
| One digest for the whole run | a few bytes | a failure says "something changed" only |
| A tolerance (for example 1e-6) | none | lets a real change pass. Stage A promises the same bits. |
| Drive the wasm build with `wasm-pack test` | slower, needs Node | the native path runs the same Rust code. The wasm build adds only the `Float32Array::view` alias. |

---

## Implementation Plan

### Phase 1 — the harness and the goldens

1. Copy the two app `.bin` files to `tests/fixtures/`. Add a test that checks the copies decode.
2. Write `baseline_test.rs`: the FNV-1a digest, the three-part script, the frame reader, the golden
   compare, `BASELINE_BLESS`, and `BASELINE_DUMP`.
3. Choose the three dwell positions per track from its decoded config. Write them as named constants
   with a comment that names each object.
4. Run with `BASELINE_BLESS=1` at HEAD. Commit the goldens.
5. **Test gate (objective):** `cargo test --test baseline_test` and
   `cargo test --no-default-features --test baseline_test` are green at HEAD. The content guards pass.
   The run takes less than 60 s in debug mode.
6. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:1`.

### Phase 2 — prove that the gate can fail

1. Add `baseline_detects_a_moved_object`: build `track.bin`'s config with one object's `s` moved by
   0.01 m, re-encode it with `config_wire::encode`, run script A, and assert that at least one frame's
   scenery digest differs from the golden.
2. Add `baseline_detects_a_changed_aspect`: run one frame at aspect 16/9 + 1e-6. Assert that the camera
   digest differs.
3. Record in the test file's header which RFCs may bless and why (only Stage B and later, by name).
4. **Test gate (objective):** both new tests are green. A manual mutation run is recorded in the RFC
   notes: change `NEAR_PLANE` in `consts.rs` by 0.001, see the gate go red, and revert.
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must
   answer it correctly to reach `verified:2`.

---

## Requirements

### Functional

- [ ] The test replays one fixed call sequence per track and aspect, and gives the same digests on every
      run.
- [ ] It records every value that `SceneRenderer.render` and the five passes read from the engine.
- [ ] It fails on any single-bit change in any recorded value, and names the frame and the part.
- [ ] It runs in both build flavors: default (studio) and `--no-default-features` (core).

### Non-functional

- [ ] No new crate dependency.
- [ ] No change to any file under `src/`.
- [ ] Debug-mode run time below 60 s on Tiger's machine.

---

## Non-goals

- **The JS side.** The GL call sequence of the passes is not in this gate. `lib-layer-composer` pins it
  with the existing GL-spy test style (`apps/studio/tests/webgl-buffer-upload.test.mts`).
- **Pixels.** The gate stops at the engine's outputs. The shaders do not change in Stage A.
- **Stage B equality.** `lib-world-objects` changes outputs on purpose (`lib-route-camera` does not: its defaults are today's camera). Each one
  states its own gate and blesses the goldens in its own commit.
- **The MOCK demo track.** The existing tests already pin it.

---

## Open Questions

*None.*

---

## Constraints

- **Capture the baseline before the first edit** (`feedback_capture_output_baseline_before_first_edit.md`).
  Phase 1 must land before `lib-core-and-layers` touches `src/`.
- **Guard the external invariant, not self-consistency**
  (`feedback_guard_against_external_invariant_not_self_consistency.md`): the content guards above.
- **Sweep the range, not one seek** (`feedback_sweep_the_position_range_for_animated_bugs.md`), and test
  transients, not only end states (`feedback_test_transients_not_only_equilibria.md`): scripts A, B, C.
- **A test provides its own fixture** (`feedback_test_provides_own_fixture.md`): the `.bin` copies live in
  `tests/fixtures/`.
- Run both flavors, per `package.json` `test` (`cargo test && cargo test --no-default-features`).

---

## Sub-tasks

**ST1 — the digest.**

```rust
// FNV-1a, 64-bit. Stable across Rust releases, unlike DefaultHasher.
fn fnv1a(values: &[f32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in (values.len() as u64).to_le_bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    for v in values {
        for b in v.to_bits().to_le_bytes() {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}
```

**ST2 — one frame.** Call order per frame, as the apps call it: `set_paused(false)`, `set_velocity(0.0)`,
`seek(s)`, `set_aspect(a)`, `update(1.0 / 60.0)`. Then the four `fill_*_buffer` calls, then the reads in
the table above.

**ST3 — the golden compare.** Parse the golden file into `Vec<FrameDigests>`. Compare in order. On the
first difference, print `track aspect frame part expected actual`, write the dump if `BASELINE_DUMP=1`,
and fail.

---

## References

| Topic | File / URL |
|-------|-----------|
| Why the gate comes first | `docs/engine-library/07-one-frame.md` (safety gate); map §10.6 |
| The seam and its views | `.claude/ENGINE_FOUNDATIONS.md` §6; `src/macros.rs:15-60` |
| Camera basis, projection, depth bounds | Foundations §1, §2, §9; `engine.rs:432-497` |
| Native refill entries | `src/test_ext.rs:122-200` |
| The trigger history | `engine.rs:385-408`, `engine.rs:914` |
| The sky's reads | `packages/engine-binding/src/passes/sky.ts:89,91` |
| The apps' frame calls | `apps/resume/src/lib/engine/EngineCanvas.svelte:624-626`; `packages/engine-binding/src/webgl.ts:99-194` |
| Determinism | `PRINCIPLES.md` §11 (Core Principle 13) |
| The epic | `.claude/tasks/_library-extraction.md` |
