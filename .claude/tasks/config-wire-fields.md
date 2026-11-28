# Task: config-wire fields (X2 v1.1) — carry ATLAS-CELL `fields` on the binary wire, narrow `W5`

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> X2 v1 **fail-loud-refuses** a config with a non-empty `fields` (`W5` `WIRE_UNSUPPORTED`,
> `config_wire.rs:118-120`) — correct when the wire was cut (fields were Preview-only; the adapter
> never exported them), but the premise has **expired**: `fieldSpans` are now authored studio
> content (scenery-atlas-cells P3 `FieldsPanel` + the in-flight Export/Preview integration), and
> **`engine-build-flavors` OQ1 → (a)** (Tiger 2026-07-05) makes this RFC a **prerequisite for
> production going bytes-only** — a `.bin` that cannot carry the ground field cannot feed the lean
> `core` flavor's only constructor. This RFC appends a **`fields` section** to the X2 frame (one
> flags-byte + quantized span per `FieldSpan`, the object-encoding idiom) and decodes through the
> **same** `resolve_and_validate_fields` / `validate_field_atlas_cells` (E1–E5) via `from_parts` —
> the two construction paths keep converging by construction. **`W5` narrows, not lifts** (OQ2
> resolved 2026-07-15, Tiger): the wire is **ATLAS-CELL-only** — a config with a FILE-mode field
> span (`sprite: None`) still refuses fail-loud; only an all-atlas-cell `fields` list encodes. Bonus:
> the held studio thread ("`.bin` export refused while `fieldSpans` exist") unblocks **for
> atlas-cell projects** — the wire's own intended production shape (`fields.ts`'s "one shared sheet"
> premise, **superseded 2026-07-24 by the v1.2 addendum below** — fields now carry their OWN atlas).
> **Tradeoff:** a frame change forces the **version-byte question** (bump `WIRE_VERSION`
> and reject v1 blobs loud, vs dual-accept) — OQ1, resolved by precedent (see below).

---

## Context

- **The struct to carry** (`contract.rs`, verified 2026-07-05): `FieldSpan { start: f32, end:
  Option<f32> /* None = to track end, resolved at construction */, side: Side, texture_id: u32
  /* FILE mode */, sprite: Option<u16> /* ATLAS-CELL mode, v1.1 */, cell_span: [u32; 2] /* default
  [1,1] */ }`. FILE vs ATLAS-CELL are **mutually exclusive** (the struct comment; E5 checks the
  cell block against the atlas grid — the FIELDS' OWN grid as of the v1.2 addendum below, not the
  shared scenery grid this section originally described).
- **What refuses today:** `config_wire::encode` returns `Err(Unsupported("fields"))` on any
  non-empty `fields` (`config_wire.rs:118-120`); `decode` always yields `fields: Vec::new()`
  (`config_wire.rs:538`). The JS-object path (`decode.rs`) reads fields fine — which is exactly the
  asymmetry that blocks a bytes-only production.
- **Why now:** `engine-build-flavors` (lean `core` flavor = `from_config_bytes` only) + Tiger's
  OQ1 (a) — this RFC and `engine-text-wire` must land before `scroll-ride` P3 cuts production over
  to `.bin`. Fields is the **small, mechanical** half (one flat span list; no strings, no
  sub-codec) — sequence it first.

---

## Decision (RESOLVED 2026-07-15 — both forks below are Tiger's answers, folded in)

Append a `fields` section to the X2 frame, after `scenery` (frame order = struct order,
`contract.rs:118`), encoded per the established idiom (presence-bits + per-category grains,
engine-config-wire.md § Sub-tasks):

```
fields : uv count, then per span:
  flags u8 = bit0 hasEnd | bit1 cellSpan ≠ [1,1]     # NO mode bit (OQ2 → ATLAS-only): every field
                                                       # ON THE WIRE is ATLAS-CELL mode
  start    : qm                       # cm grain — the lane-span start/end precedent
  end      : qm        if hasEnd     # absent ⇒ None (to-track-end, resolved at construction —
                                     #   the wire carries the Option, NEVER the resolved value)
  side     : u8                      # 0/1/2 via TryFrom (the Side decode precedent — invalid ⇒ error)
  sprite   : u16                     # required — FILE mode cannot reach the wire (OQ2)
  cellSpan : cols uv, rows uv   if bit1   (else [1,1])
```

**OQ2 (ATLAS-only) makes the FILE/ATLAS mutual exclusion unrepresentable by omission, not by a mode
bit:** `encode` walks `config.fields` first and refuses fail-loud (`W5`, narrowed condition below)
the moment **any** span has `sprite: None` (FILE mode) — never silently drops it and encodes the
rest (the §7 empty-as-success trap). Only once every span is atlas-cell does the loop above run.
Decode still re-runs E1–E5 through `from_parts` — same struct, same validation, same fail-loud codes
as the JS-object path — **and E5 now fires on every decoded span** (`sprite` is always `Some` off
the wire), so a fields-carrying `.bin` **implies** a `scenery.atlas` must be present; an atlas-cell
field with no atlas block still fails E5 `AtlasCell`, exactly as it does today via the JS-object path.

`W5`'s O-table condition **narrows, it does not disappear**: was "a non-empty `fields`" (any), now
**"a `fields` entry in FILE mode (`sprite: None`)"** — an all-atlas-cell `fields` config encodes
fine. Same `WireError::Unsupported("fields")` variant/code (`WIRE_UNSUPPORTED`) — no new error type;
`decode.rs`'s JS-object path is untouched (FILE mode stays fully valid there — studio live-preview
is unaffected, only `.bin` export narrows).

---

## v1.2 addendum — field-owned atlas (2026-07-24, Tiger executive order, current state)

**The "one shared sheet" premise above (`fields.ts`'s design note, `OQ1=a` in
`engine-build-flavors.md`) is SUPERSEDED.** It assumed atlas-cell ground would always sample the
SAME image as scenery billboards (`objects-sprite.webp`) — true only by coincidence of there being
one atlas asset. Studio has since gained a real second sheet, **`fields-sprite.webp`** (a 2×2/512²
ground-texture atlas: grass, pavers, carpet, pool water — 256×256 px cells), at a completely
different grid than `objects-sprite.webp` (now 8×8/2048², per the sibling scenery work). Sampling
`fields-sprite.webp`'s cells through `scenery.atlas`'s 8×8 grid math would silently address the
wrong sub-rects — a real correctness bug the old architecture could not represent correctly, not
just an aesthetic mismatch.

**Decision:** fields get their own atlas, top-to-bottom — JS render texture, wasm validation grid,
and wire section, all independent of `scenery`:

- **Rendering (`packages/engine-binding`):** `FieldPass.setFieldAtlas(bitmap)` uploads its OWN
  `WebGLTexture` (same recipe as `SceneryPass.setSceneryAtlas` — straight RGBA, CLAMP_TO_EDGE,
  NEAREST, no mips — hoisted to a shared `utils.uploadGridAtlas` helper, DRY across the two
  now-identical call sites). `SceneRenderer.setSceneryAtlas` no longer hands its texture to the field
  pass; `SceneRenderer.setFieldAtlas` is the new, independent entry. Atlas-cell ground now renders
  with **zero scenery objects declared** — the FieldsPanel's old "add ≥ 1 sprite object, or the
  ground won't render" warning is gone; it described a dependency that no longer exists.
- **Contract (`contract.rs`):** a new top-level `EngineConfig.fields_atlas: Option<AtlasGrid>`
  (sibling of `fields`, NOT nested in `SceneryConfig` — fields must validate/render with `scenery:
  None`). `validate_field_atlas_cells` (E5) now takes its atlas from `fields_atlas`, never
  `scenery.atlas`; it also gained **E6** (`FieldError::AtlasDims` / `FIELD_ATLAS_DIMS`), the
  `SceneryError::AtlasDims`/O1 twin — checked BEFORE the per-span `sprite % cols` division, since
  nothing else validates `fields_atlas`'s own dims now that it is independent.
- **Decode (`decode.rs`):** reads a new `fieldsAtlas` JS key via the already-generic
  `AtlasGrid::decode` (no new decoder needed).
- **Wire (`config_wire.rs`):** a new `fields_atlas` section rides immediately after `fields` (frame
  order = struct order) — **no presence byte**: its presence is IMPLIED by `fields` being non-empty
  (an atlas-cell span is meaningless without a grid, and every wire field is atlas-cell-only, OQ2).
  `fields` empty ⇒ zero bytes written (byte-identical to v1.1/v2); `fields` non-empty ⇒ `encode`
  refuses fail-loud (`Unsupported("fields_atlas")`, same `WIRE_UNSUPPORTED` family as `W5`) unless
  `fields_atlas` is `Some`. **This is an incompatible frame change ⇒ `WIRE_VERSION` bumps 2 → 3**
  (an old decoder reading a new fields-carrying blob would misread the new atlas bytes as `text`'s
  presence byte + garbage). First-lands-owns-bump held once more — no sibling RFC contests it.
- **Studio (`lib/fields.ts`, `lib/adapter.ts`):** a new `FIELDS_ATLAS` constant (`{cols:2, rows:2,
  pxWidth:512, pxHeight:512}`, `objects.ts`'s `ATLAS` const's sibling) is emitted as
  `EngineConfig.fieldsAtlas` whenever any field span is atlas-cell mode (`usesAtlas`, restored — it
  now has a real caller). `Preview.tsx` loads `fields-sprite.webp` into `setFieldAtlas` gated on the
  same predicate, independent of `cfg.scenery`.

**Consequence for `apps/resume`:** the embedded `.bin` fixture (whatever real route Tiger has since
substituted into `track-bin-fixture.ts`, replacing the RFC's own placeholder) was encoded under
`WIRE_VERSION = 2` and will now throw `WIRE_VERSION` (the fail-loud version guard, not a crash) until
re-exported through the rebuilt `dist-core`. **Not fixed by this change** — regenerating that specific
blob needs the real authored route through studio's actual Export flow; flagged for Tiger, not
silently patched with a synthetic stand-in.

**Test gate (both native + wasm, both flavors):** `cargo test` (all suites, incl. two new
`lib_test.rs::field_atlas_cells` regressions proving atlas-cell ground draws/validates with `scenery`
absent, and a new E6 test) · `wasm-pack test --node` both flavors (the two old "no atlas ⇒ throws"
tests now exercise the JS-object seam directly, since `encode_config` refuses to even produce bytes
missing a required `fieldsAtlas` — a new wire-side test pins that refusal) · clippy clean · studio
`tsc` 0 · `bun test` 110/110 · `next build --webpack` ✓ (both `apps/studio` and `apps/resume`).

---

## Implementation Plan (K = 2)

### Phase 1 — the pure codec section (native, behind the §1 seam)

1. `config_wire.rs`: `write_field_span` / `read_field_span` + the section in `encode`/`decode`;
   **narrow** the `W5` refusal (fires only when a FILE-mode span is present, not on any non-empty
   `fields`); extend the byte-exact fixture + edge fixtures — the `feedback_codec_twin_pin_edge_cases`
   discipline: empty fields · atlas-cell with/without `cellSpan` · `end: None` · **the byte-exact
   round-trip fixture now pairs `fields` with a `scenery` block** (a sprite atlas — matches the
   `wrap()` helper already in `config_wire_test.rs`) · a **FILE-mode span present ⇒ `encode` returns
   `Err(W5)`** (updates the existing `fields_rejected` test, which currently asserts ANY non-empty
   `fields` rejects — now only a FILE-mode span does) · truncation at every new prefix. **NOT here:**
   an atlas-cell field with no `scenery.atlas` (E5 `AtlasCell`) — traced `config_wire::decode`
   (`config_wire.rs:697-743`): it never calls `resolve_and_validate_fields`/
   `validate_field_atlas_cells` at all, it only builds the raw `EngineConfig`; validation happens
   downstream in `Engine::from_parts` (`engine.rs:661-722`), which wraps every validator error in
   `JsError::new(...)` — and `config_wire_test.rs:903-906` already documents that `JsError::new`
   **panics on a native (non-wasm) target**. So an E5-firing fixture cannot be a native Phase 1 test
   without panicking instead of asserting; it moves to Phase 2's wasm gate (below), where
   `Engine::from_config_bytes` is exercised for real.
2. **Test gate (objective):** `cargo test` green — round-trip within grain over atlas-cell configs;
   byte-exact fixture updated; every-prefix truncation returns `Err(W1)`, never panics; grain-bound
   property test extended to `start`/`end`. `clippy` clean.
3. **Comprehension gate (subjective):** one ≤3-line question (or booked to `D` under a Tiger waiver).

### Phase 2 — the wasm gate + studio unblock

1. `wasm-pack test --node`: a fields-carrying config built via bytes is **byte-identical**
   (`vertex_buffer` + field buffers + `field_atlas_draw_ranges`) to the same config via
   `Engine::new` (cross-path convergence, now including fields); an out-of-range `side`/`sprite`
   blob throws the E-table code across the seam; **the E5 fixture moved from Phase 1** — an
   atlas-cell `fields` blob with `scenery: None` (no atlas at all) ⇒ `Engine::from_config_bytes`
   throws `FIELD_ATLAS_CELL` (the same code the JS-object path already throws via `from_parts`;
   this pins that the wire's ATLAS-only design actually crosses the seam into that check, not just
   that the check exists).
2. Studio: `ExportPanel.tsx`'s "`.bin` refused while `fieldSpans` exist" comment/mirror narrows to
   match — export now succeeds for an all-atlas-cell project, and still surfaces the (narrowed) `W5`
   for a FILE-mode span via the existing `binResult` error path (`ENGINE_ERRORS[code]`), no new UI
   state needed. **Gated on Tiger's in-flight fieldSpans/Export commit landing first** (OQ3) —
   confirm via `git log`/`git status` before touching this file. `.bin` verify-import covers an
   atlas-cell fields config.
3. **Footprint recorded** on the ship build (raw + brotli delta of the new section's code — small,
   but recorded, never assumed: `feedback_measure_full_impl_not_probe`).
4. **Test gate (objective):** wasm-pack legs green; `cargo test` + clippy clean; studio `tsc` 0 ·
   `bun test` green · `next build` ✓; footprint delta recorded.
5. **Comprehension gate (subjective):** one ≤3-line question.

---

## Non-goals

- **`text`/`font` on the wire** — `engine-text-wire` (X2 v2), the sibling RFC; `W4` stays here.
- **Changing field semantics/validation** — E1–E5 and the resolve-at-construction `end: None` are
  untouched; this is a *carrier* change only.
- **The `repeats` section** — still `scenery-repeat-primitive`'s one-line frame extension.
- **Deprecating FILE-mode ground in the studio UI** (OQ2 fallout) — `FieldsPanel.tsx`'s `texture_id`
  input stays; FILE mode stays a fully valid *authoring* / JS-object-decode / live-preview path. Only
  `.bin` export narrows (a FILE-mode span refuses to encode). Whether FILE mode is ever removed from
  the authoring UI, now that production ground is atlas-cell-only, is a **future, separate**
  question — forward-pointed here, not decided.

---

## Open Questions

- **OQ1 — version handling — RESOLVED by precedent (2026-07-06).** `engine-text-wire` landed first
  (first-lands-owns-bump, its own OQ4) and bumped `WIRE_VERSION` 1→2. This RFC's `fields` section
  builds on v2 directly — no second bump, no dual-accept — the coordination this OQ anticipated
  already happened symmetrically on the sibling RFC's side.
- **OQ2 — `texture_id` on the wire — RESOLVED 2026-07-15 (Tiger): ATLAS-only.** Reject FILE mode on
  the wire rather than carry `texture_id` verbatim — accepting the re-block cost (a FILE-mode field
  span still can't reach `.bin`) against the RFC's own "carry verbatim" recommendation, on the
  "one shared sheet" production premise (`fields.ts`). Folded into the Decision's wire layout (no
  mode bit; `sprite` required) + Non-goals (FILE-mode UI deprecation is forward-pointed, not decided).
- **OQ3 — sequencing vs the in-flight studio `fieldSpans` threads — RESOLVED 2026-07-15 (Tiger):
  coordinate in-tree.** The Export/Preview `fieldSpans` integration (tangled with the unrelated
  `studio-speed-limit-panel` session's `speedZones`/`rideStops` changes across the same files) is
  **being committed now** — Phase 2's `ExportPanel.tsx` edit gates on that commit landing (confirm via
  `git log`/`git status` before touching the file); Phase 1 (pure Rust codec) is independent of it and
  can start immediately once this RFC is `accepted`.

---

## References

| Topic | File / URL |
|-------|-----------|
| The X2 frame + encode idiom this section extends | `.claude/tasks/engine-config-wire.md` § Sub-tasks |
| The `W5` refusal to lift; the always-empty decode | `packages/wasm-engine/src/config_wire.rs:113-120,538` |
| `FieldSpan` (the struct carried; FILE/ATLAS exclusivity, `end: None` semantics) | `packages/wasm-engine/src/contract.rs` (`FieldSpan`) |
| Field validation the decode re-enters (E1–E5) | `contract.rs` `resolve_and_validate_fields` / `validate_field_atlas_cells` |
| The atlas-cell ground (why fields are now authored content) | `.claude/tasks/scenery-atlas-cells.md`; studio `FieldsPanel` / `lib/fields.ts` |
| The decision that queued this RFC (OQ1 → a) | `.claude/tasks/engine-build-flavors.md` § Open Questions |
| The consumer it unblocks | `.claude/tasks/scroll-ride.md` Phase 3 (production `.bin` cutover) |
| Foundations — the seam / fail-loud construction; the varint codec idiom | `ENGINE_FOUNDATIONS.md` §6, §3 hook |
| Codec edge-fixture discipline | `memory/feedback_codec_twin_pin_edge_cases.md` |
| v1.2 field-owned atlas: `fields_atlas` + E6 (`AtlasDims`) | `packages/wasm-engine/src/contract.rs` (`EngineConfig.fields_atlas`, `validate_field_atlas_cells`, `FieldError::AtlasDims`) |
| v1.2 wire section (no presence byte, implied by non-empty `fields`) | `packages/wasm-engine/src/config_wire.rs` `write_fields_atlas`/`read_fields_atlas`, `WIRE_VERSION = 3` |
| v1.2 rendering decoupling (own `WebGLTexture`, DRY'd upload) | `packages/engine-binding/src/passes/field.ts` (`setFieldAtlas`), `src/webgl.ts`, `src/utils.ts` (`uploadGridAtlas`) |
| v1.2 studio atlas asset + emission | `apps/studio/public/fields-sprite.webp` (2×2/512²); `apps/studio/lib/fields.ts` (`FIELDS_ATLAS`, `usesAtlas`), `lib/adapter.ts` |
