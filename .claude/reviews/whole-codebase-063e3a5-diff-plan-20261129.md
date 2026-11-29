---
subject: whole codebase on `rfc/lib-split-by-owner` at `063e3a5`
date: 2026-11-29
status: APPLIED (Tiger waived review of the plan itself: "fix by your own", 2026-11-29)
---

# Diff plan — whole-codebase review fixes

Group ① is every source fix, with the test that kills it. Group ② is the calibration harvest:
**no delta** — each finding maps to a rule already written (`feedback_verify_review_finding_before_fixing`,
`feedback_build_time_input_not_untrusted`, `feedback_test_provides_own_fixture`); one new leaf records
the one lesson no rule covers (a trust premise is per call path, not per fn). The gates after applying
are in the build record at the end of this file.

## ① Source fixes

**Fix 1 — F1. `core.rs`, `engine.rs`.** `advance` ignores a `dt` that is negative or not finite; `seek`
ignores a NaN target. The JS-facing docs of `update`/`seek` state it (the `.d.ts` differs by doc
comments only). Tests: `lib_test.rs` — `seek_with_a_nan_target_keeps_the_position` (red before: the
playhead is NaN and the frame is the whole track), `a_degenerate_tick_holds_the_playhead_and_the_clock`.

**Fix 2 — F2. `layers/scenery/schema.rs`, `layers/text/schema.rs`, `errors.ts` + the two TS pass
tables' wording.** O2/O4/O5 and T1/T2/T4/T5 change `is_nan()` to `!is_finite()`; T2 also checks
`xoffset`/`yoffset`/`xadvance`. Messages say "finite". Tests: `scenery_test.rs` (+4 reject lines),
`text_test.rs` (+6 reject lines).

**Fix 3 — F3. `route/polyline.rs`, `base/varint.rs` docs.** `read_varint` returns None on an over-long
varint (a 14th chunk) and `decode`/`decode_elevation` use `checked_add`, so a malformed varint ends the
route exactly where a truncated one always has. Tests: `polyline_test.rs`
(`decode_ends_at_an_over_long_varint_and_at_a_coordinate_overflow`),
`config_wire_wasm_test.rs` (`a_blob_whose_route_polyline_is_malformed_throws_track_empty`).

**Fix 4 — F4. `base/atlas.rs`, `layers/scenery/schema.rs`, `layers/scenery.rs`,
`layers/field/schema.rs`, `errors.ts` wording.** `AtlasGrid::dims_bad()` (dims ≥ 1, whole cells, no
more than `MAX_ATLAS_CELLS` = 65,536 cells — all a `u16` sprite id can name) and
`AtlasGrid::cell_count()` (checked) become the one home of O1/E6. Tests: `scenery_test.rs` (reject
257×257 and 3e9×2, accept 256×256), `lib_test.rs` (the E6 twin rejects both).

**Fix 5 — F5. `utils.ts`, `passes/road.ts`, `passes/field.ts`, `errors.test.mts`.** The cap constant is
floored and exported; the road gets the construction-time guard (`ROAD_CAPACITY`); the field checks
each bucket before it draws (`FIELD_CAPACITY`) because its worst case over-counts. Tests:
`webgl-buffer-upload.test.mts` (road throws over the cap; a field bucket past the cap throws, one at the
cap draws).

**Fix 6 — F6. `utils.ts`, `passes/field.ts`, `passes/text.ts`, `errors.test.mts`.** A
mipmap-needing image is checked: loaded and power-of-two, else `FIELD_IMAGE_SIZE` / `TEXT_IMAGE_SIZE`.
Tests: `webgl-buffer-upload.test.mts`; the fakes' images grow width/height (256 × 256).

**Fix 7 — F7. `anim/schema.rs`, `anim/wire.rs`, `decode.rs`.** `DEFAULT_RESPONSE_DISTANCE` /
`DEFAULT_RESPONSE_DURATION` move to `anim/schema.rs`; the five spellings use them.

**Fix 8 — F8. `route/track.rs`.** `LANE_EDGE_PROBE_M` names the 1 mm probe, used by both readers.

**Fix 9 — F9. The 31 false comments in the review file's table.** Comment text only; no behaviour.

**Fix 10 — F10. `anim/spring.rs`, `decode.rs`, `route/track.rs`, `route/polyline.rs`.** `math` alias;
`use crate::base::expr`; `STRAIGHT_CURVATURE_EPSILON` imported.

**Fix 11 — F11. `core.rs`, `macros.rs`, `tests/real_world_test.rs`.** The three clippy families; the
baseline goes 10 → 0.

## ② Calibration harvest

No new rule for `CODE_REVIEW.md` or `PRINCIPLES.md`: without a track T there is no calibration delta,
and every process lesson found was already written down. One new memory leaf:
`feedback_trust_premise_is_per_call_path.md` — a "build-time input" premise belongs to a call path, so
a new caller (the wire carrying the polyline) must re-check every callee's stated premise.

## Build record (all gates, after ① and ②)

| Gate | Base (`063e3a5`) | After |
|---|---|---|
| `cargo test` (studio) | 334 / 0 | **339 / 0** (+5 tests: F1 ×3, F3 ×1, F4 ×1) |
| `cargo test --no-default-features` | 334 / 0 | **339 / 0** |
| goldens (`baseline_test`) | 6/6, no bless | **6/6, no bless** — `.wasm` byte-identical (`32bd6b5b…` / `a6abc987…`), same sizes 272,050 B / 180,761 B |
| `cargo clippy --all-targets` (both flavors) | 10 warning lines | **0** |
| `bun test` | 33 / 0 | **37 / 0** (+4: F5 ×2, F6 ×2) |
| `test:wasm` (both flavors) | 55 / 0 | **56 / 0** (+1: F3's seam test) |
| `tsc --noEmit -p packages/engine-binding` | clean | **clean** (it caught one real error mid-fix: `VideoFrame` has `displayWidth`, not `width`) |
| `.d.ts` / `.js` | sha256 `3e45e286…` / `1ab45ed0…` / `08391826…` / `54545a22…` | `.js` byte-identical (same hashes); `.d.ts` differs by exactly **3 doc-comment lines** (`seek`/`update` contracts), proven by rebuilding the base tree at `063e3a5` in a throwaway worktree and diffing both flavors |
| `.wasm` | 272,050 B / 180,761 B | same bytes, same sizes |

Every fix's test was written against the PRE-fix behaviour, which the reproductions measured failing
(the F1 wrong-frame numbers, the F2 non-finite floats, the F3 panics, the F4 overflow panic, the F5
wrapped draw, the F6 silent accept) — so each new test is killed by exactly the mutation it guards
against. `bun run check-types` could not run as scripted (its `build` leg needs the nightly
toolchain; only stable 1.94 is installed); its `tsc` leg was run directly against the `build:stable`
output, which the same gate built.
