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
later run against those digests, bit for bit. The cost: about 1.2 MB of committed digest text, and one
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
| stores | the four `max_*_draw_bytes`, frame 0 of each aspect only | the binding sizes each GL store from them, and builds a pass only when the size is not 0 |

The `fill_*` call comes first because the range getters read the caches that a fill writes. The
allocating twin then gives the content. The GPU gets the reused buffer, not the twin. Older tests pin
that the two are equal for road, scenery and text. None pinned the field. So this file pins all four,
on every frame of both forward rides (`reused_buffers_equal_their_allocating_twins`).

### The script

```
  for each track in [home.bin, track.bin]:
    for each aspect in [16/9, 9/16]:                        landscape desktop · portrait phone
      fresh engine from the bytes
      A  forward ride   s = 0, 5, 10, … , track_length       dt = 1/60 per frame
      B  three dwells   one rewind frame at s = 0, then one position held
      C  back scrub     s = track_length, … , 0 in 50 m steps reconcile_time_triggers on the way back
      each frame:  set_paused(false) · set_velocity(0) · seek(s) · set_aspect(a) · update(1/60)
                   then read every part above
```

- **A** covers every window along both routes, and every position-driven animation.
- **B** lets time-driven springs and the `t` track run from zero to their end (Design §7c).
- **C** covers `seek` backwards, which re-derives the arm store (`engine.rs:405-408`).

**Why B needs a rewind.** A arms every time-driven animation. `seek` keeps the clock of an animation that
stays armed (`engine.rs:965-971`). So a dwell after A could show animations that already finished. The
rewind to s = 0 disarms them all, because every arm point (`s + at`) of both tracks is past 0.

**How long a dwell holds.** The longest duration of a time-driven animation armed there, plus 60 frames,
and never less than 180 frames (3 s). One shape sweep of `track.bin` takes 8.6 s, so 180 frames alone
would stop in the middle of it.

| Track | Dwell s | Frames | What runs there |
|---|---|---|---|
| `track.bin` | 156 | 240 | objects 8, 10: springs of 3 s and 2 s, and oscillation |
| `track.bin` | 777 | 576 | objects 45, 46: a 0.3 s spring, sweeps of 1.7 s and 8.6 s. No oscillator in view |
| `track.bin` | 2244 | 180 | objects 188, 192: springs of 1.5 s and 1 s. No oscillator ahead |
| `home.bin` | 0, 5, 10 | 180 each | no time spring exists. Objects 3 and 4 oscillate at s = 14.99 and 15 |

The script has 2 278 frames for `home.bin` and 3 028 for `track.bin`: 5 306 in all.

### The digest and the golden file

- **FNV-1a 64**, about ten lines in the test. No new crate. `std`'s `DefaultHasher` is not used, because
  its output may change between Rust releases.
- The input is `f32::to_bits` of each value, in buffer order, plus the buffer length. Two buffers with
  the same values in a different order give different digests.
- One golden file per track: `tests/fixtures/baseline/home.txt` and `track.txt`. Its `#` header names the
machine and the compiler that recorded it. One line per frame:

```
  aspect frame  part=values:digest …
  1.7778 0412   road=…  field=…  fieldRanges=…  scenery=…  text=…  camera=…  backdrop=…  state=…
```

- On a failure, the test names the first frame and the first part that differ, and both platforms. With
  `BASELINE_DUMP=1` it also writes that frame's full values to `target/baseline-dump/`.
- **The digests belong to one platform.** `sin`, `cos` and `exp` come from the platform's math library.
  The goldens were recorded on macOS arm64 with rustc 1.94.0. Another platform or toolchain can differ
  with no engine change. This was not tried.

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
- The scenery digest changes inside every dwell.
- On the first frame of every dwell, each armed animation carries that frame's clock
  (`every_dwell_starts_its_time_animations_at_zero`). The golden replay alone cannot show this: with the
  rewind removed it still passes, because oscillators move in the first dwell.
- The golden file has exactly as many lines as the script has frames.

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **Digest per frame and part (chosen)** | about 1.2 MB of text (5 306 lines of about 230 characters) | a failure names the frame and the part |
| Full value dumps committed | about 20 MB of binary | too large for the repo |
| One digest for the whole run | a few bytes | a failure says "something changed" only |
| A tolerance (for example 1e-6) | none | lets a real change pass. Stage A promises the same bits. |
| Drive the wasm build with `wasm-pack test` | slower, needs Node | the native path runs the same Rust code. The wasm build adds only the `Float32Array::view` alias. |

---

## Implementation Plan

### Phase 1 — the harness and the goldens

1. Copy the two app `.bin` files to `tests/fixtures/`. Every golden test decodes and builds from the
   copies, and fails if it cannot.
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

1. Add `baseline_detects_a_moved_object`. First the control: re-encode `track.bin` with nothing changed,
   and require every part of the forward ride to match. Then move one static object's `s` by 0.01 m,
   re-encode, and require that the `scenery` part differs and no other part does.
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

- [x] The test replays one fixed call sequence per track and aspect, and gives the same digests on every
      run.
- [x] It records every value that `SceneRenderer.render` and the five passes read from the engine.
- [x] It fails on any single-bit change in any recorded value, and names the frame and the part.
- [x] It runs in both build flavors: default (studio) and `--no-default-features` (core).

### Non-functional

- [x] No new crate dependency.
- [x] No change to any file under `src/`.
- [x] Debug-mode run time below 60 s on Tiger's machine (16 s).

---

## Non-goals

- **The JS side.** The GL call sequence of the passes is not in this gate. `lib-layer-composer` pins it
  with the existing GL-spy test style (`apps/studio/tests/webgl-buffer-upload.test.mts`).
- **Pixels.** The gate stops at the engine's outputs. The shaders do not change in Stage A.
- **Stage B equality.** No RFC on the board changes the road-frame output today: `lib-world-objects` and
  `lib-route-camera` both say "no bless". An RFC that does change an output states its own gate, and
  blesses the goldens in its own commit.
- **The MOCK demo track.** The existing tests already pin it.

---

## Open Questions

*None.*

---

## Constraints

- **What a later RFC may change in the gate.** Only how the file reaches the engine: a field path, or a
  call that an RFC removes. `lib-core-and-layers` moves `vbuf`, `field_vbuf`, `scenery_vbuf`, `text_vbuf`
  and `scenery_triggers`, which two tests read. `lib-route-camera` removes `set_paused` and
  `set_velocity`, which `step` calls. The positions the script visits, the values a frame records,
  `digest`, the guards and the golden files stay. A review of those RFCs checks this.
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

**ST1 — the digest.** FNV-1a, 64-bit, over each list's length and then its raw 32-bit words. It is stable
across Rust releases, unlike `DefaultHasher`. One part can hold more than one list.

```rust
fn digest(lists: &[Vec<u32>]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for list in lists {
        let length = (list.len() as u64).to_le_bytes();
        let words = list.iter().flat_map(|word| word.to_le_bytes());
        for byte in length.into_iter().chain(words) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}
```

**ST2 — one frame.** Call order per frame, as the apps call it: `set_paused(false)`, `set_velocity(0.0)`,
`seek(s)`, `set_aspect(a)`, `update(1.0 / 60.0)`. Then the four `fill_*_buffer` calls, then the reads in
the table above.

**ST3 — the golden compare.** Compare line by line while the replay runs. On the first different line,
name the track, aspect, frame, segment and `s`, then the first different `part=…` token. Write the dump if
`BASELINE_DUMP=1`, and fail. With no golden file, fail. Only `BASELINE_BLESS=1` writes one.

---

## Build notes

**Phase 1 (2026-11-28).** Goldens blessed once, in the default flavor, with `src/` unchanged.
`cargo test --test baseline_test`: 4 passed in both flavors, unblessed, 16 s. Full suite: 318 passed,
0 failed, in both flavors. Clippy names nothing in the new file.

**Phase 2 (2026-11-28).** `cargo test --test baseline_test`: 6 passed in both flavors. Full suite:
320 passed, 0 failed, in both flavors. Manual mutation: `NEAR_PLANE` 0.25 → 0.251 turned 4 tests red.
Both golden tests named `road` at aspect 16/9, frame 0, and both can-fail tests failed at their control.
The change was reverted, and `src/` has no change.

**A finding for `lib-tagged-track`.** `encode(decode(track.bin))` is not byte-identical (22 139 bytes
against 22 140). Every frame of the forward ride is identical. `home.bin` is byte-identical. So a
byte compare is the wrong gate for a fixture migration, and this gate is the right one.

**Deferred comprehension questions (debt D).** Tiger deferred them by executive order on 2026-11-28.
`approved` needs every one passed.

- **D1 (Phase 1).** In script A, `seek` moves from s = 775 to s = 780. Object 45 has s = 791 and
  `at` = −15. Which call arms it, `seek` or `update`? Is the stamped clock from before or after
  `time += dt`?
- **D2 (Phase 2).** `baseline_detects_a_moved_object` first runs the re-encoded track with nothing
  moved. Delete that control. Name one way the test could then pass although the gate cannot see the
  move.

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
