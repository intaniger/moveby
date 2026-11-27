# Task: lib-tagged-track — one tagged section per layer in the track file

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Summary

Today a `.bin` track is one fixed sequence of bytes under one version number. A layer cannot be added or
left out without a new version for every layer. This RFC gives the track file one section per layer:
`[tag][section version][length][payload]`. The payload bytes are the bytes today's writers already
write. A reader can see which layers a track declares before it reads them. A missing optional section
means "this layer is absent". The two committed `.bin` files migrate in the same RFC. The decoded
`EngineConfig` must be equal, and `lib-baseline-gate` must stay green with no bless. The cost: the old
version-4 files stop loading. No v4 reader stays.

---

## Context

**Today** ([06-the-track.md](~/works/interactive-resume/docs/engine-library/06-the-track.md), map §10.2):

```
  [4] [polyline str] [elevation str] [lanes …] [scenery? …] [fields …] [fields atlas …] [text? …]
   └ WIRE_VERSION (config_wire.rs:83)       one positional stream, read in this order (config_wire.rs:831-880)
```

- `encode` writes the fixed order at `config_wire.rs:170-197`. `decode` reads it back in the same order
  at `config_wire.rs:831-880`. Each part has its own writer and reader (`write_scenery`/`read_scenery`,
  `write_fields`/`read_fields`, and so on).
- `WIRE_VERSION` went from 2 to 4 in three bumps. Each bump was for one layer: text (v2), the field atlas
  (v3), the object header (v4) (`config_wire.rs:63-82`). Each bump broke every older file.
- Two `.bin` files are committed. Both are loaded as bytes with the `?bytes` import
  (`apps/resume/vite.config.ts:26-40`):
  - `apps/resume/src/routes/home.bin` (332 B), imported at `+page.svelte:15`;
  - `apps/resume/src/lib/ride/entries/deployment-service/track.bin` (22 140 B), imported at
    `deployment-service/index.ts:5`.
- The studio writes a `.bin` with `encode_config_bytes` (`ExportPanel.tsx:127`). It reads one back with
  `Engine.from_config_bytes` (`ExportPanel.tsx:152`). Its messages for the wire codes are in
  `apps/studio/lib/errors.ts:51-56`.

**Why per layer.** Tiger decided: every layer is optional, the road too (decision 17), and a page lists
its layers (API (i), decision 15). Rule 4 in [07-one-frame.md](~/works/interactive-resume/docs/engine-library/07-one-frame.md)
says: a track section for a layer that the page does not list is an error. The page can apply that rule
only if the track says which layers it has. A positional stream cannot say it.

**Foundations.** The track bytes are construction-time input, not the per-frame seam of §6. This RFC does
not touch the per-frame path. The decoder stays adversarial: a fetched blob is untrusted
(`feedback_build_time_input_not_untrusted.md`; `engine.rs:355-362`), so every length is checked before
any read, and no count pre-allocates (`config_wire.rs:845-846`, "bound-before-alloc").

---

## Decision

1. **Format v5.** One leading format byte, `5`. Then zero or more sections, each
   `[tag: u8][section version: u8][length: uvarint][payload: length bytes]`.
2. **Tags.** `1 ROUTE`, `2 LANES`, `3 FIELD`, `4 SCENERY`, `5 TEXT`. Tag `0` is never valid. `6 STATE` and
   `7 SCENE` are reserved for `scene-grammar` and for the open "two files or one" question. Each section
   starts at section version `1`.
3. **Payloads are today's bytes.** ROUTE holds the polyline and elevation strings. LANES holds the lane
   spans. FIELD holds the field spans and the field atlas. They stay together because the atlas is
   checked against the spans (`read_fields_atlas(&mut reader, &fields)`, `config_wire.rs:860`). SCENERY
   holds what `write_scenery` writes. TEXT holds what `write_text` writes. The presence bytes for scenery
   and text go away: the section's presence replaces them.
4. **One canonical order.** Sections appear in ascending tag order, each at most once. The encoder
   writes that order. The decoder rejects anything else. An empty list writes no section, and the
   decoder rejects a LANES or FIELD section with no entry (`WIRE_SECTION`). So one config has exactly one
   frame. The rule covers the frame, not the payloads: a payload writer can keep a presence bit for a
   value that quantizes to 0 (`track.bin` holds one such bit).
5. **Absent means empty.** No LANES gives no lane spans. No FIELD gives no fields. No SCENERY or TEXT gives
   `None`. A route is always required: no ROUTE is an error. Every page has a route, because the camera
   follows it (decision 28).
6. **Fail loud.** Two new codes: `WIRE_SECTION` (tag 0, unknown tag, duplicate, out of order, or a list
   section with no entry) and `WIRE_ROUTE` (no ROUTE section). A payload that ends early is `WIRE_TRUNCATED`. A payload with bytes
   left over is `WIRE_TRAILING`. An unknown section version is `WIRE_VERSION`.
7. **No v4 reader.** The two committed files migrate in this RFC. After it, a v4 blob gives
   `WIRE_VERSION`, and the studio message says "re-export from this studio" (`errors.ts:53`).

### The bytes, before and after

```
  v4  04 | str polyline | str elevation | uv lanes … | 01 scenery … | fields … | atlas … | 01 text …

  v5  05 | 01 01 len ROUTE   str polyline · str elevation
         | 02 01 len LANES   uv count · spans …                  (absent ⇒ no lane spans)
         | 03 01 len FIELD   fields … · atlas …                   (absent ⇒ no fields)
         | 04 01 len SCENERY scenery …                            (absent ⇒ None)
         | 05 01 len TEXT    text …                               (absent ⇒ None)
```

The cost per section is 2 bytes plus the length varint, so about 15 bytes per file.

### A cut between two sections is not an error (found in Phase 1)

The format has no section count and no end mark. A file that is cut exactly after a section is a legal
file with fewer layers. The engine cannot see the loss. Version 4 rejected every cut.

- `lib-layer-composer` rejects the file when the page lists the lost layer (`LAYER_MISSING`).
- Nothing rejects a lost LANES section, because `road()` draws a route without lanes.

The test `v5_prefix_errs_except_between_sections` records this behaviour. A fix needs a section count or
a total length in the format. That is a change of Decision 1, so Tiger decides it. No version-5 file is
published yet.

---

## Architecture / Design

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **Tagged sections, ascending order, per-section version (chosen)** | about 15 bytes per file; one migration | layers are optional and versioned on their own |
| Keep v4, add presence flags for each layer | every new layer still bumps the one version | does not meet decision 15 or rule 4 |
| Sections in any order | two byte forms for one config | breaks "one config, one byte form", which a golden test relies on |
| Keep a v4 reader for old files | dead code in the shipped engine | only two files exist, and both migrate here |
| A self-describing format (CBOR, protobuf) | a new dependency, a larger `.wasm` | Core Principle 1: no library for this |

### Reading one section

```rust
// One bounded sub-reader per section: a payload cannot read past its own length.
let tag = reader.u8()?;                       // ascending, each once  → else WIRE_SECTION
let version = reader.u8()?;                   // 1 for every section now → else WIRE_VERSION
let len = reader.uvarint()? as usize;         // checked against the bytes left → else WIRE_TRUNCATED
let mut sub = reader.sub(len)?;               // a Reader over exactly `len` bytes
let lanes = read_lanes(&mut sub)?;            // today's reader, unchanged
sub.finish()?;                                // bytes left in the payload → WIRE_TRAILING
```

The existing readers do not change. Only the frame around them changes.

---

## Implementation Plan

### Phase 1 — the v5 codec, beside v4

1. Add `Reader::sub(len)` and `Reader::finish()`.
2. Add `encode_v5` and `decode_v5`. They frame today's writers and readers.
3. Add `WireError::Section` (`WIRE_SECTION`) and `WireError::Route` (`WIRE_ROUTE`).
4. Tests in `config_wire_test.rs`: round-trip `decode_v5(encode_v5(cfg)) == cfg` for configs with each
   subset of the optional sections; one test for each error (tag 0, unknown tag, duplicate tag, out of
   order, a length past the end, bytes left in a payload, no ROUTE, an unknown section version).
5. **Test gate (objective):** `cargo test` and `cargo test --no-default-features` are green.
   `lib-baseline-gate` is green with no bless (nothing reads v5 yet).
6. **Comprehension gate (deferred by Tiger's order, D9):** "A v5 file holds all five sections. You cut it
   (a) exactly after the LANES section, (b) one byte later. What does `decode_v5` return for each cut,
   and which line of `read_sections` returns it?"

### Phase 2 — migrate the files

1. `decode` reads the version byte and calls the v4 or the v5 path. `encode` writes v5.
2. Add the test `migrated_tracks_decode_equal`: for each of the two old files, `decode(new) ==
   decode(old)`.
3. Write the two new files with an `#[ignore]` test that decodes v4 and encodes v5. Replace both
   fixture copies in `packages/wasm-engine/tests/fixtures/`. The two app files in interactive-resume stay
   v4: the resume keeps its own engine until `resume-on-moveby` (decision 54; changed 2026-11-28).
4. **Test gate (objective):** `migrated_tracks_decode_equal` is green. `lib-baseline-gate` is green with
   **no bless**: the fixture bytes changed, and every frame stayed the same. (The studio Export check is gone:
   the studio keeps interactive-resume's engine until `studio-preview`. Changed 2026-11-28, decision 54.)
5. **Comprehension gate (deferred by Tiger's order, D10):** "The payloads of the new `track.bin` are 1 byte
   shorter than the old ones, yet `decode(new) == decode(old)`. Which line of `write_object` and which line of
   `read_object` together make this possible?"

**Measured (2026-11-28).** `home.bin` 332 → 343 B (+11). `track.bin` 22 140 → 22 155 B (+15). The old
payloads and the new payloads of `home.bin` are the same bytes. In `track.bin` they differ by one presence
bit and its zero value. `WIRE_VERSION` became `5` in this phase, so that the constant never disagrees with
what `encode` writes. The version-4 files stay in `tests/fixtures/v4/`.

### Phase 3 — remove v4

1. Delete the v4 read path. Rewrite the `WIRE_VERSION` doc comment as the current format, not a changelog
   (`feedback_rfc_is_current_state_not_changelog.md` applies to code docs too).
2. Write the messages for `WIRE_SECTION` and `WIRE_ROUTE`. `lib-layer-composer` puts them in the binding's
   message table. (Changed 2026-11-28, decision 54: the studio's `errors.ts` is in interactive-resume.)
3. Add the test `v4_blob_is_rejected`: the old `home.bin` bytes give `WIRE_VERSION`.
4. **Test gate (objective):** `cargo test`, `cargo test --no-default-features`, `wasm-pack test --node`
   (both flavors, `package.json` `test:wasm`) and `bun test` are green.
   `lib-baseline-gate` is green with no bless.
5. **Comprehension gate (deferred by Tiger's order, D11):** "You append one `0x00` byte to a valid version-5
   file. Which code does `decode` give, and why is it not `WIRE_TRAILING`?"

**The two messages.** `lib-layer-composer` puts them in the binding.

| Code | Message |
|---|---|
| `WIRE_SECTION` | The track file has a section that is unknown, repeated, empty or out of order. Build the file again. |
| `WIRE_ROUTE` | The track file has no route section. Build the file again. |

`WIRE_TRAILING` now means "a section has bytes after its content". The binding's message must say that.

**Surface (2026-11-28).** No export changed. The core `.d.ts` is identical to the one before this RFC. The
full `.d.ts` differs in one doc comment. Core `.wasm` 145 524 → 146 056 B (brotli 48 259 → 48 593 B). Full
`.wasm` 229 123 → 230 054 B (brotli 78 797 → 79 226 B).

**One repair outside the Writes list.** `shape_expr_rejects_at_the_decode_boundary` (full flavor) was red
before this RFC: it fed 65 tokens to a cap of 2 048. The Phase 3 gate runs it, so it was repaired in its own
commit.

---

## Requirements

### Functional

- [ ] A v5 track has a section for each layer it declares, and nothing for the others.
- [ ] Every malformed frame gives one of the named codes, never a panic and never an empty success.
- [ ] Both committed tracks decode to the same `EngineConfig` as before.

### Non-functional

- [ ] `lib-baseline-gate` green with no bless after every phase.
- [ ] No pre-allocation from a length or count read from the bytes.
- [ ] File growth below 32 bytes per track.

---

## Non-goals

- **A `segments` route form.** `road-file` adds it as ROUTE section version 2 or as a form byte. This RFC
  keeps today's polyline and elevation strings.
- **The STATE and SCENE sections.** Only their tags are reserved.
- **Changing any payload.** The expression bytecode in SCENERY stays as it is
  (`config_wire.rs:56`). `scene-wasm-handoff` retires it.
- **The page-side rule** (a section with no listed layer is an error). `lib-layer-composer` applies it.

---

## Open Questions

*None.*

---

## Constraints

- **Fail loud, not silent** (Core Principle 3, `PRINCIPLES.md` §7): every malformed frame is a named code.
- **Untrusted input** (`engine.rs:355-362`): bounds before reads, no pre-allocation from a count.
- **Byte-identical frames** (`lib-baseline-gate`): only the file bytes change.
- **Error codes cross the seam as codes** (`feedback_wasm_seam_error_codes.md`); the studio owns the
  messages until `lib-layer-composer` moves them.

---

## Sub-tasks

**ST1 — the canonical-order check.**

```rust
let mut last_tag = 0u8;
while !reader.at_end() {
    let tag = reader.u8()?;
    if tag <= last_tag || tag > TAG_MAX { return Err(WireError::Section(tag)); }
    last_tag = tag;
    // … read one section …
}
if !saw_route { return Err(WireError::Route); }
```

`tag <= last_tag` rejects tag 0 (because `last_tag` starts at 0), a duplicate, and a wrong order with
one comparison.

---

## References

| Topic | File / URL |
|-------|-----------|
| The plan and its cost | `docs/engine-library/06-the-track.md`; map §10.2, §10.3 (Axis 1) |
| Decisions 15, 17, 18 | `docs/engine-library/10-decisions.md` |
| The codec | `packages/wasm-engine/src/config_wire.rs:63-83, 170-197, 831-880` |
| Untrusted bytes | `packages/wasm-engine/src/engine.rs:355-375` |
| The two files | `apps/resume/vite.config.ts:26-40`; `+page.svelte:15`; `deployment-service/index.ts:5` |
| The studio | `apps/studio/components/ExportPanel.tsx:127, 152`; `apps/studio/lib/errors.ts:51-56` |
| The wire's origin | `.claude/tasks/engine-config-wire.md`, `.claude/tasks/engine-build-flavors.md` |
| The gate | `.claude/tasks/lib-baseline-gate.md` |
