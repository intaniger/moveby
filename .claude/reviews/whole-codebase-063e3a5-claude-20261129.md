---
reviewer: claude
subject: whole codebase on `rfc/lib-split-by-owner` at `063e3a5` (rows 0–5: moveby-bootstrap, lib-baseline-gate, lib-core-and-layers, lib-tagged-track, lib-layer-composer, lib-split-by-owner)
date: 2026-11-29
verdict: SHIP WITH FIXES
paired_with: none — Tiger waived track T by his order of 2026-11-29 ("I (owner) waived my right to add my opinion. Please do a whole review and fix by your own.")
status: complete (track C)
---

# Whole-codebase review — `rfc/lib-split-by-owner` @ `063e3a5`

**Scope.** Every tracked source file on the branch: 40 `.rs` files of `packages/wasm-engine/src/` (8,676
lines), 9 `.ts` files of `packages/engine-binding/src/` (1,328 lines), 11 `.glsl` shaders, read in full;
the 23 `tests/*.rs` and 3 `tests/*.mts` files were read for the seams this review extends, not audited
line by line (the §8 cross-cutting check below says what that means). Excluded per `CODE_REVIEW.md`
Part II §4: `Cargo.toml`, `Cargo.lock`, `package.json`, `tsconfig.json`, `dist*/`, `target/`, fixtures.
Books present: `~/works/interactive-resume/.claude/resources/{1,2,3}.pdf`.

**Method.** `CODE_REVIEW.md` Parts II–V, RFC mode with `t_skip`. Each in-scope line was triaged against
the Part III checklist and the Rust, GLSL and seam rules of `DO_AND_DONTS.md`. Every correctness claim
below was **reproduced against the base tree before it was written down** (a throwaway test, deleted
afterwards), and every fix was reproduced again after it landed (the test that kills it is named).
Severity is the principle's tag; reachability is stated apart from it, so the two are not confused.
One prediction was refuted by reproduction and is reported as refuted (F1: no panic).

**Calibration.** Part IV was applied first. Not flagged: the `tests/`-crate `pub` idiom, the two
`#[cfg(test)]` modules in `src/` (both reach what `tests/` cannot: a `pub(crate)` macro and a private
fn), the velocity dev-toggle at `engine.rs`, `depth_ndc` in `consts.rs` (depth-test T-1, already Tiger's),
the field↔scenery twins, the two `#[allow]`s, the stated O(n²) construction-time checks.

## Verdict

**SHIP WITH FIXES.** All fixes are applied on the branch; the gates are in the build record at the end.
The single most important fix is **F1**: one NaN from a page's own arithmetic permanently poisons the
playhead and the clock, and nothing recovers the clock. F2 to F4 close the three ways an untrusted track
file still reaches a panic or a silent garble.

## Findings

Ordered by file, BLOCKING before ADVISORY. `Fix N` blocks are in the diff plan
(`whole-codebase-063e3a5-diff-plan-20261129.md`).

| # | Principle | Reasoning | Proposed diff |
|---|---|---|---|
| F1 | `[Fail Loud]` · `[BLOCKING]` · `core.rs:86-95` | `advance(dt)` and `seek(meters)` take any f32 from JS. A NaN tick or seek stores NaN in `position` (a NaN tick also in `time`). `clamp` does not remove it. **Reproduced:** after `seek(NaN)` the road emit draws the whole 1,410 m track every frame (621 quads, 29,808 floats) from the camera at 0, and stays there until a valid seek; after `update(NaN)` the clock is NaN for the life of the instance. My first claim, a per-frame panic in the field emit, was **refuted** by the reproduction. `set_aspect` and `set_velocity` already refuse NaN ("rather than poison the projection"); these two are the same kind of setter and were left out. Reach: a page bug (an unmeasured element, `parseFloat("")`), not an attack. | Fix 1 |
| F2 | `[Fail Loud]` · `[BLOCKING]` · `layers/scenery/schema.rs:155,179,193` · `layers/text/schema.rs:188-212,231,235` | O2, O4, O5 and T1, T2, T4, T5 check `is_nan()` where their own comments say **finite**. `±∞` passes. T2 does not check `xoffset`/`yoffset`/`xadvance` at all. **Reproduced:** `scale = +∞` builds an engine and emits 12 non-finite floats; a NaN `xoffset` emits 20 of 20. The culls do not drop them: `NaN < NEAR_PLANE` is false. The code already knows this idiom is a hole — `anim_bad`'s comment and the `scenery_test.rs` O8 cases name "the O5 idiom" as the thing that "silently PASSes +∞" — and fixed it for O6, O8, O9, O10, O11 only. Reach: the track file carries `scale` as a raw f32 (untrusted); every other member needs a page bug. | Fix 2 |
| F3 | `[Fail Loud]` · `[BLOCKING]` · `route/polyline.rs:12-30,52-59` | `read_varint` is the one unbounded reader. Its doc says the string is "BUILD-TIME-BAKED + developer-verified". Since `lib-tagged-track` that is false: the ROUTE section of an untrusted file carries the same string. **Reproduced:** a varint of 14 continued chunks, or a coordinate that overflows i64, panics in a debug build (`polyline.rs:24`, `:55`; also through `decode_config` → `from_parts`) and mis-decodes in release (latitudes of −9.2e13°). `config_wire.rs` promises "never a panic" for every byte fault of that blob. `polyline_test.rs:218` already calls this input untrusted. | Fix 3 |
| F4 | `[Fail Loud]` · `[BLOCKING]` · `layers/scenery/schema.rs:150` · `layers/scenery.rs:179-180` | O1 bounds nothing above. `cols * rows` is a u32 multiply: **reproduced** panic `attempt to multiply with overflow` for a 3,000,000,000 × 2 grid in a debug build; in release it wraps, and a wrapped-small count makes O2's `sprite < cell_count` unsound. Without an overflow, 60,000 × 60,000 passes O1 (reproduced) and `SceneryLayer::new` then asks for 3.6e9 × 4 bytes; wasm32 cannot hold that, so the instance traps instead of raising a code. The hostile `cell_span` right below is summed in u64 "so it fails loud, never overflows"; the grid was missed. A grid cannot use more cells than a `u16` sprite id names (65,536). | Fix 4 |
| F5 | `[Fail Loud]` · `[BLOCKING]` · `passes/field.ts:179-193,284-341` · `passes/road.ts:130-141` · `utils.ts:10-14` | `buildQuadIndices` wraps past 16,383 quads; `assertQuadCapacity` guards scenery and text only, on the premise "road/field stay window-bounded". False for the field: its own sizing has a `2·n_spans` term. **Reproduced:** a field bucket of 20,000 quads draws 120,000 wrapped indices with no error. The road's count is window-bounded but a file can plant a vertex at every lane boundary. The cap constant is `65535 / 4 = 16383.75`: the comment says "(floor)" and the error text prints the fraction. Reach: a hostile or absurd file. | Fix 5 |
| F6 | `[Fail Loud]` · `[BLOCKING]` · `passes/field.ts:197-219` · `passes/text.ts:130-161` | The two mipmapped uploads need power-of-two images. Their comments say so and why ("samples solid BLACK with no error"), then leave the obligation to the page. `gl.ALPHA` + `generateMipmap` on a 300 × 200 tile, or on an image that has not loaded, gives an incomplete texture: black, and a GL error flag nobody reads. **Reproduced** on the spy GL: no throw. Clean Code Ch. 7 pp. 108–109: wrap the third-party boundary and raise your own typed error. Reach: a page mistake (any non-POT tile), the most likely of the six. | Fix 6 |
| F7 | `[DRY]` · `[ADVISORY]` · `anim/wire.rs:17-20` · `decode.rs:353-356` | The spring defaults 15 m and 1.0 s are spelled five times: two named consts in `anim/wire.rs` and three bare literals in `decode.rs`, under a comment that says "a drift here silently corrupts the spring feel". The comment names the hazard and leaves it open. One home: beside `PropertyAnimation` in `anim/schema.rs`. | Fix 7 |
| F8 | `[Names]` · `[ADVISORY]` · `route/track.rs:356,370` | The lane-boundary probe distance `1e-3` is spelled twice and must agree: `lane_discontinuities` probes with it, `lane_half_width` reads the step width with it. A named const, as `RAMP_EPSILON` and `STRAIGHT_CURVATURE_EPSILON` already are. | Fix 8 |
| F9 | `[Comments]` · `[ADVISORY]` · 31 places, listed below | Comments that are now false: file and fn names that no longer exist (`lib.rs`, `engine.rs`, `emit_scenery_into`, `next.config.js`), layouts that changed (`6 verts`, `[ndc_x, ndc_y, scale, …]` for passes that emit world corners), rule ranges that grew (E1–E4, O1–O5, L1–L4), a "6-tuple with a group" for a 5-tuple, "projected in Rust" for three passes that project in GLSL, and the crate doc calling the renderer "pseudo-3D". §21 is the author's `[GAP]` principle; the split's own Phase 5 sweep caught the files it moved and not these. | Fix 9 |
| F10 | `[Names]` · `[ADVISORY]` · `anim/spring.rs:212` · `decode.rs:25` · `route/track.rs:135,488` · `route/polyline.rs:209` | Craft rules of `DO_AND_DONTS.md`: `std::f32::consts::TAU` inline (the rule says alias as `math`); `use crate::expr` reaches a root re-export that the RFC says exists for `tests/` only ("inside the crate, use the folder path"); three inline `crate::base::consts::…` paths beside files that import the same module. | Fix 10 |
| F11 | `[Lint gate]` · `[ADVISORY]` · `core.rs:204` · `macros.rs:86-90` · `tests/real_world_test.rs:86` | The 10 clippy warning lines of the baseline: a `collapsible_if`, five `doc_lazy_continuation`, a `map_or(true, …)` whose twin in `polyline.rs:118` is already `is_none_or`. With them gone, "no new warning" can mean zero. | Fix 11 |

### F9 — the false comments, by file

| File | What it says | What is true |
|---|---|---|
| `lib.rs:1,23,45` | "Architecture B pseudo-3D … project in Rust, pass-through vertex shader"; "E1–E4 / O1–O5" | Road, field and scenery project in GLSL (`road.vert.glsl`); E1–E6, O1–O11 |
| `engine.rs:203,389` | "before `vertex_buffer`"; "validate (L1–L4)" | `fill_*_and_view`; L1–L6 |
| `camera.rs:76-77,90-91` | `right()` is used by "the camera-anchored text … the ONLY consumer outside `project`"; `depth()` is called by "the emit fns above" | No other caller exists (grep); the layer emits call it |
| `test_ext.rs:108,161,242-243,265-266` | E1–E4; O1–O5; "6 verts per VISIBLE glyph/object", scenery `[ndc_x, ndc_y, scale, …]` | E1–E6; O1–O11; 4 corners; scenery emits world corners |
| `layers/road.rs:136-137` | "(top-of-file layout)" | No layout at the top of this file |
| `layers/field/mesh.rs:72` | "(2 triangles, 6 verts)" | 4 unique corners |
| `layers/field/schema.rs:73,118` · `layers/field/wire.rs:87` | E1–E4; E1–E5 | E1–E6 (E3 retired) |
| `layers/scenery.rs:280-282,316` | emit "projects its 4 corners with … `Camera::project` … Arch B"; the order Vec is "the same shape as the field emit's per-frame `ids` sort" | Emits world corners; the field has not allocated per frame since `emit-hotpath-bounds` |
| `layers/scenery/schema.rs:84,93,130,189` | O1–O5; O1–O6; "engine.rs skips its draw" / "engine.rs's emit loop" | O1–O11; `SceneryLayer::emit` |
| `layers/text.rs:59-61,328-329` | ranges are a "6-tuple" with a `group` (camera-anchored); `emit_label` "lives here, not in layers/field/mesh.rs" | 5-tuple, road-only; the sentence is a mechanical rename of `geometry.rs` |
| `layers/text/schema.rs:16-17,267` | "cross the serde boundary"; "`scenery.objects.sort_by` above" | serde is gone; it is in `validate_scenery` |
| `route/track.rs:455` · `route/schema.rs:55` | L1–L4 | L1–L6 |
| `route/polyline.rs:225` | the code crosses the seam "(lib.rs)" | `engine.rs` |
| `route/sample.rs:13` · `base/consts.rs:29-30,45,79,80,188-191` | `from_polyline`; `max_window_floats` and the dash anchor "in lib.rs"; "camera.rs:104"; "`visible_window` in engine.rs"; the text stride is "the scenery layout verbatim" | `Engine::from_parts`; `layers/road.rs`; `camera.rs:115`; `core.rs`; scenery moved to world corners, text did not |
| `base/wire.rs:14-16` | W1 is truncation, over-length, a count past its section, or bad UTF-8 | Also an invalid enum byte and an out-of-range keyframe count (no finer variant exists) |
| `anim/schema.rs:3-4,12-14` · `anim.rs:4` · `contract.rs:3` | "Phase 4", "Phase 1 … Phase 2", "(this RFC)" | Build-plan narration with no referent in the source |
| `passes/road.ts:10-13` · `field.ts:12-15,31,245` · `scenery.ts:1-5,12-15,28,125,187` · `text.ts:6,13-16,29,180` | "The three programs"; "see next.config.js"; "matches lib.rs"; strides `[ndc_x, ndc_y, scale, …]`; scenery "Drawn LAST"; "text.vert.glsl is a near-twin of scenery.vert.glsl"; "the stride is the scenery layout verbatim" | Six programs; no such file here; `base/consts.rs`; world corners; before text; text is a pass-through, scenery projects |
| `road.vert.glsl:30` | focal "= 1/tan(FOV/2)" | `CAMERA_DEPTH = 1/tan(75°)` (Foundations §2 records the divergence) |
| `field.vert.glsl:49-52` | the GLSL cull "is the one place this cull is more than a formality" | Rust drops the whole quad (`emit_field_trapezoid`); GLSL is the backstop |
| `field-atlas.frag.glsl:3` | "the SHARED scenery atlas" | The field's own atlas since v1.2 |
| `scenery.vert.glsl:1-3,58` | "the road/field/text rewrite … was rolled back"; `engine.rs emit_scenery_into` | Road and field project in GLSL; `layers/scenery.rs` |

## Notes — real, not fixed here

- **N1 · per-frame `order` Vec (`layers/scenery.rs:323`, `layers/text.ts:198`).** Both passes allocate and
  grow a Vec every frame; the scenery comment justifies it by parity with the field, which no longer
  does it. Not a correctness defect. A reusable scratch is a perf change and needs a profile first
  (`feedback_quantify_before_microoptimizing`). The comment now tells the truth; the allocation stays.
- **N2 · W1 is a coarse bucket.** An invalid `Side` or `DividerPattern` byte, and a keyframe count above
  8, raise `WIRE_TRUNCATED(offset)` with the offset one byte late (reproduced: `Truncated(25)` for the
  byte at 24). `errors.ts` says "cut short or malformed", so the person is not misled far. Documented on
  the variant; no new code.
- **N3 · out-of-alphabet polyline bytes** (a space, a newline from a wrapped line) still decode to
  garbage deltas without an error. Build-time premise for the JS path; on the file path it ends the
  route where the fix of F3 stops. A `Result` through the polyline decoder would close it and needs a
  new code — a decision for a row, not for a review fix.
- **N4 · `ENGINE_FOUNDATIONS.md`** cites `file:line` that the two splits moved (17 or more: `engine.rs`,
  `webgl.ts`, `lib.rs`, `camera.rs:108`, …). It is a knowledge document, not code; it needs its own
  sweep under §7.3 ("verify against the current tree").
- **N5 · `s_reach`** indexes `keyframes[n - 1]` without the `n ≥ 1` guard `chain_boundaries` has. Every
  engine path validates first; the reach is `tests/` with a hand-built struct.
- **N6 · rows 0 to 4.** Their code is in this review's scope and in its findings. Their status is
  Tiger's: this file does not move them.
- **N7 · the field cap check throws inside `draw()`**, as `FIELD_IMAGE_MISSING` already does there. A
  construction-time guard on the field's worst case would reject any track with about 3,900 spans,
  including ones that draw one bucket a frame; the per-bucket check rejects only a frame that would
  wrap.

## §8 — the cross-cutting check

The suite is 334 native tests in each flavor and 55 at the JS boundary; every risky seam this review
touched already had a named test beside it (near-clip per corner for all four passes, the wire's
adversarial set, the golden set). The gaps this review found were all **input-domain** gaps — values no
test fed because no validator claimed them. Each fix below adds the test that feeds it, and each was
checked to go red when its fix is reverted.

## Fidelity ledger

| Finding | Ground |
|---|---|
| F1–F6 | FROM TEXT — Clean Code Ch. 7 "Error Handling", pp. 103–104 ("Input can be abnormal… we as programmers are responsible for making sure that our code does what it needs to do"), p. 107 ("Provide Context with Exceptions"), pp. 108–109 (wrapping a third-party API and raising one's own typed error); PDF pages 134–135, 138–140 |
| F7, F8, F9, F10 | FROM CACHE — `PRINCIPLES.md` §20, §18, §21; `DO_AND_DONTS.md` Rust rules |
| F11 | project gate — `CLAUDE.md` §10, `cargo clippy`: no new warning |
