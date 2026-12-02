# Library extraction board — moveby

> **This repository's board (decision 54, Tiger 2026-11-28):** "target for extractions are at
> ~/works/moveby entirely". The engine and the binding were copied here from interactive-resume at
> `663e262` (this repository's `59fcd30`), with fresh history and the same paths. All extraction work
> happens here. This file is the **single source of truth for the scheduling state of the RFCs below**:
> status · priority · phase · dependencies · write-sets. Their RFC docs hold prose only.
>
> **The rules are in this repository** (`CLAUDE.md` names each file): the lifecycle FSM
> (`.claude/RFC_LIFECYCLE.md`), the surface legend and the clearance rule (`CLAUDE.md` §10). The decision
> list stays in `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## 1. The epic

Extract the engine and the binding, with the scene language, into one library: **moveby**, published as
`@i7r.tech/moveby` from this repository (decisions 54 and 97).

**The shape: reshape the copy first, package last.**
- **Stage 0** makes the copy build and test on its own (`moveby-bootstrap`).
- **Stage A** keeps every frame byte-identical to interactive-resume at `663e262`. Row 1 builds the gate
  that proves it.
- **Stage B** moves objects and signs to world `x`, `y`, `z` (decisions 18–20, 30, 34–36), and gives the
  camera its side and height offsets on the route (decisions 25–27).
- **Stage C** joins the scene language to the engine. The language is moveby-lang (`~/works/ride`). It
  compiles a scene to one module (`$fill`, `out[]`, a host table). Stage C deletes the engine's own
  animation, gives the value block a JS entry, and loads the module.
- **Stage D** adds the road file, the build command and the package. Then the two consumers in
  interactive-resume, `studio-preview` and `resume-on-moveby`, switch to the package.

Two rows are outside this repository: the language's package-layout defect (`~/works/ride`), and the two
consumers.

## 2. The board

`Prio` orders this epic only (0 = first). `OQ` lists the Open Questions that block T3. Each one is a row in
`10-decisions.md`, and a card on the Decision Queue (https://claude.ai/artifact/LXBAhm3hJMU1hm1SQxJWHd).

| RFC | Status | Prio | Phase | Writes | Depends-on | OQ (blocks T3) |
|-----|--------|------|-------|--------|-----------|----------------|
| moveby-bootstrap | **implemented** | 0 | 2 of 2 | **tooling, no engine sector:** root `package.json` (bun workspace, `bun@1.3.10`) + `bun.lock`; `packages/engine-binding/tsconfig.json`; root `bunfig.toml` (`.glsl` as text); the GL spy copied to `packages/engine-binding/tests/` and made green again (red at `663e262`: 4 pass, 10 fail) | — | **None** — built 2026-11-28, both phases test-gated; questions D3, D4 owed (§5). Review (T8) waits for Tiger |
| lib-baseline-gate | **implemented** | 1 | 2 of 2 | **test files only, no engine sector:** `packages/wasm-engine/tests/baseline_test.rs` (new) + `tests/fixtures/{home,track}.bin` (copies) + `tests/fixtures/baseline/*.txt` (golden digests) | — | **None** — built 2026-11-28, both phases test-gated; questions D1, D2 owed (§5). Review (T8) waits for Tiger |
| lib-core-and-layers | **implemented** | 2 | 4 of 4 | projection, scenery, text, vram-buffer, caller — `engine.rs` → new `core.rs` + `road_layer.rs` + `field_layer.rs` + `scenery_layer.rs` + `text_layer.rs`; `macros.rs` (`$layer` arg); `tests/` field paths. Byte-identical, no bless. | lib-baseline-gate · moveby-bootstrap | **None** (decision 31) — built 2026-11-28, four phases test-gated, before rows 0 and 1 are `approved` (§4); questions D5–D8 owed (§5). Review (T8) waits for Tiger |
| lib-tagged-track | **implemented** | 3 | 3 of 3 | decode, caller — `config_wire.rs` (v5 `[tag][ver][len][payload]` sections, ascending), `WIRE_SECTION`/`WIRE_ROUTE`; migrates the test fixture copies (the resume's two files stay v4 in interactive-resume, decision 54); 2 messages for the binding's table. Same frames, no bless. | lib-core-and-layers | **None** — built 2026-11-28, three phases test-gated, before row 2 is `approved` (§4); questions D9–D11 owed (§5). Review (T8) waits for Tiger. **One format question for Tiger:** a file cut between two sections loads with fewer layers |
| lib-layer-composer | **implemented** | 4 | 4 of 4 | caller, vram-buffer, texture — new `engine-binding/src/scene.ts` (`createScene` + 6 factories incl. `backdrop()` (decision 32), fixed slots, listed ⇔ declared; the frame keeps the depth clear), `Engine.layers()` getter, passes disable their attribs, `scenary.ts`→`scenery.ts`, `MovebyError` + per-layer messages (incl. `SCENE_VALUE`); GL-spy golden (the two app callers switch in interactive-resume's consumer RFCs, decision 54) | lib-core-and-layers · lib-tagged-track | **None** (decisions 32, 33) — T3, T4 ✓ by Tiger's order; built 2026-11-28, four phases test-gated, before rows 2 and 3 are `approved` (§4); questions D12–D15 owed (§5). Review (T8) waits for Tiger |
| lib-split-by-owner | **in-review** | next (OQ4 = b) | 5 of 5 | **every engine sector, move only, no bless** — `packages/wasm-engine/src/`: `geometry.rs`, `contract.rs`, `config_wire.rs` split by owner (chosen: `layers/`, `anim/`, `route/`, `base/`); `engine-binding/tests/errors.test.mts` (recursive read) | lib-core-and-layers · lib-tagged-track · lib-layer-composer (none is `approved`; OQ4 = b overrides, §4) | **None** — Tiger answered all six on 2026-11-28 (OQ1 c · OQ2 a · OQ3 Route · OQ4 b · OQ5 a · OQ6 a), folded into the RFC. T3 + T4 by Tiger's executive order 2026-11-28 (§4); standing T5 deferral — each phase's Q goes into D. **T8 by Tiger's order 2026-11-29** ("review the whole codebase within the current branch… fix by your own") with **t_skip** — his own review waived (an explicit override of the Tier-3 no-waiver rule, recorded here by his word). Track C filed + settle applied: `.claude/reviews/whole-codebase-063e3a5-…-20261129.md`. T9 still needs D = ∅ (D16–D20) + Tiger's word. While in flight it parks rows 5, 6, 9 and 10 (§4) |
| lib-split-by-owner | **implemented** | — | 5 of 5 | **every engine sector, move only, no bless** — `packages/wasm-engine/src/`: `geometry.rs`, `contract.rs`, `config_wire.rs` split by owner (chosen: `layers/`, `anim/`, `route/`, `base/`); `engine-binding/tests/errors.test.mts` (recursive read) | lib-core-and-layers · lib-tagged-track · lib-layer-composer (none is `approved`; OQ4 = b overrides, §4) | **None** — Tiger answered all six on 2026-11-28 (OQ1 c · OQ2 a · OQ3 Route · OQ4 b · OQ5 a · OQ6 a), folded into the RFC. T3 + T4 by Tiger's executive order 2026-11-28 (§4); standing T5 deferral — each phase's Q goes into D. Built through Phase 5; merged to `main` (fast-forward, §3); pushed; D16–D20 owed (§5). Review (T8) waits for Tiger |
| lib-world-objects | **implemented** | — | 3 of 3 — T8 awaits Tiger | scenery, text, projection, caller, vram-buffer — a value-driven **placed object/label** path beside the road-frame path (world basis, `cz`-only cull, one shared `cz` sort, shared `emit_card` tail), SCENERY/TEXT section v2; the frame's one value block + `check_values` (decisions 58–59; the JS entry is row 9's); yaw clockwise (decision 34); the `SCENE_VALUE` rules (decisions 36, 60). Road-frame path byte-identical, no bless. (caller: `decode.rs` builds the new config literals) | lib-core-and-layers · lib-tagged-track · lib-layer-composer · lib-split-by-owner (implemented; the lock, §4) | **None** (decisions 34–36, 58–61) — Q27–Q30 answered 2026-11-29; the review's pivot defect fixed in the RFC. **T3 + T4 by Tiger's executive order 2026-11-29 (§4)**; standing T5 deferral — each phase's Q goes into D (D21–D23, §5). **For its review (note, no state change):** its placed objects never drew through a page. `SceneryLayer::new` sized the store from road-frame objects only, so a placed-only track had a 0-byte store and the binding built no scenery pass (seen 2026-11-30, page 13 gap 1). Fixed in row 9 Ph5 (`layers/scenery.rs`, test `the_store_counts_placed_objects`); goldens unchanged |
| lib-route-camera | **implemented** | 6 | 2 of 2 — T8 awaits Tiger | projection, caller — two camera offsets in `Core` (`camera_x` = 0, `camera_y` = `CAMERA_HEIGHT` by default) + `set_camera_offset(x, y)`; eye = `C(s) + N(s)·x + (0, y, 0)` at `s = position`, forward = `T(s)` (decisions 25–27); integrator removed (velocity/paused). The apps change when they switch (decision 54). Defaults = today's camera: **no bless**. Both phases: 351×2 green, goldens unblessed, clippy 0, bun 37, tsc green, `.d.ts` proven both flavors. | lib-core-and-layers | **None** — T3 ✓ 2026-11-28; **T4 by Tiger's executive order 2026-11-29** (§4), standing T5 deferral — D24, D25 booked (§5). **Scope changed by decision 54** (the app steps left): Tiger confirms the T3 holds |
| lib-retire-animation | **implemented** | 7 | 4 of 4 — T8 awaits Tiger | scenery, text, projection (`core.rs`, `layers/scenery.rs`, `layers/text.rs`), caller, decode, consts, shader (one comment); also `CLAUDE.md` §10 surface row, `tests/baseline_test.rs` (row 1's file), `engine-binding/tests/{errors.test.mts,fake-engine.mts}`, `passes/{scenery,text}.ts`, `ENGINE_FOUNDATIONS.md` §6 — delete `anim/`, `base/expr.rs`, the `animate`/`oscillate`/`shape` channels + O8–O10/T7–T8 + codecs + JSON decoders, `PropTriggers`/`arm`/`reconcile`/cull margin, `update`/`time`/`Core::advance`; wire anim bits → `WIRE_ANIM`; binding messages; fixtures re-encoded; `baseline_test.rs` harness (no dwells/`update`) — **two blesses by design** (Ph1 re-base A: scenery/text/state only; Ph4 re-base B: state only) | — (needs nothing from the language) | **None** — ready for T3. **T3 + T4 by Tiger's executive order 2026-12-01 (§4)** — the clearance park is overridden; standing T5 deferral. Branch `rfc/lib-retire-animation` off `138a995` (= the oracle's `ENGINE=` base). Built 2026-12-01, four phases test-gated (456 Rust, 44 wasm, 37 binding, clippy 0, `check-types` via a one-run `nightly` alias); **merged to `main`** by fast-forward (§3), pushed to `origin/main` 2026-12-01; D26–D29 booked (§5). Core `.wasm` 190645 → 167876. Also removed: the "past" cull + `CULL_PAST_MARGIN_M` (dead without animation). Debt kept: D1, D7, D10, D25 ask about code it deletes. Record the base commit at Ph1: ride's oracle `copy.sh` copies `anim/`+`expr.rs` from this tree by default. Splits §4's "work with no row" bullet: animation only; the road-frame paths wait for F5 |
| lib-value-entry | **implemented** | 8 | 1 of 1 — T8 awaits Tiger | caller — `engine.rs`: `staging` block + `#[wasm_bindgen]` `value_view()` / `commit_value_block()` (both flavors, no `__wbindgen_malloc`); `set_value_block` stays Rust-only; **commit seats the camera from slots 0–1** (Q36c = c, 2026-12-01; shared private fn `adopt_value_block`); also consts (comment), `layers/{scenery,text}.rs` (one comment each), `tests/{placed_test,text_test}.rs`, new `tests/value_entry_wasm_test.rs`, new `engine-binding/tests/value-entry-glue.test.mts` | lib-world-objects | **None** — **T3 + T4 by Tiger's executive order 2026-12-01 (§4)** — the clearance park is overridden; standing T5 deferral — D30 booked (§5). Built 2026-12-01 on local `main` off `996eed9` (two commits, not pushed; no branch switch — a concurrent session held the working tree). Gate: 466 Rust, 48 wasm, 39 binding, clippy 0 in six forms, `tsc` green, goldens unblessed; `.d.ts` both flavors = exactly `value_view(): Float32Array` + `commit_value_block(): number` (+ `set_camera_offset`'s doc). Core `.wasm` 167876 → 170081. Outside the plan's list: `from_core` now calls `install_layers(None, None)` — the `demo*` paths had a 0-long block, and the commit would panic. `bun test` now needs `build:stable` once (the glue test reads `dist/`). T8 awaits Tiger |
| scene-wasm-handoff | **implemented** (re-planned 2026-12-01; Q31–Q40 and Q42–Q45 answered and folded the same day; **OQ = ∅**) | 9 | 5 of 5 — T8 awaits Tiger | caller, **scenery, text**; **read first: `~/works/ride/guide/` @ `0e08146` + `running.md`/`troubleshooting.md` @ `89a7840`** — **Ph1** (binding): new `engine-binding/src/scene-module.ts` (legend row at Ph1): own host-table v2 reader, `checkScene`, gather plan (9 `f32` per object record and per label record), fixtures + regen script; **Ph2** (engine): pivot + colour join the value block (decision 75) — `layers/{scenery,text}.rs` (`value_len`, `check_values`, placed emits), `layers/{scenery,text}/schema.rs` (`PlacedObject` = `asset`, `PlacedLabel` = `text`), `layers/{scenery,text}/wire.rs` (v2 reader steps over the 2 pivot + 3 colour bytes; format + fixtures unchanged), `tests/`; also corrects `lib-world-objects.md` / `lib-value-entry.md` record lengths; **Ph3** (engine): `Rows` (`asset`, `image`, `text`) + a constructor from track bytes + `Rows`, both flavors, `SCENE_TRACK`; **Ph4** (binding): `loadTrack(track, module, {assets, using})` (no `$fill` at load), `asset()`, `scene.draw`/`reset`, `trackTypes`; **Ph5**: corpus-size load + Chrome+Safari measurement. Codes `SCENE_{HOST,POSITION,KIND,PROPERTY,NAME,ASSET,USING,TRACK,DYNAMIC,VALUE}`. **Collides** with lib-retire-animation (scenery, text, caller) and lib-value-entry (caller) | lib-value-entry · lib-retire-animation · lib-world-objects · lib-route-camera · lib-layer-composer | **None** (decisions 74–77) — **T3 + T4 by Tiger's executive order 2026-12-01 (§4)** — the clearance park is overridden (the rows 3, 4, 7 and 8 precedent); standing T5 deferral over all five phases — each phase's Q goes into D (§5). The row stops at `implemented`. Built 2026-12-01…02 on local `main` (not pushed), five phases test-gated; D31–D35 booked (§5). Ph5: 492 Rust, 58 wasm, 121 binding, clippy `-D warnings` exit 0 in four forms, `tsc` green (`check-types` needs nightly, absent), goldens unblessed, `.d.ts` = Ph4's; `.wasm` 220 697 / 175 120. **Ph5 fixed a defect in `scenery`:** the store ignored placed objects (see lib-world-objects' note). Browser numbers: `.claude/research/scene-draw-browser-2026-12-02.md` (corpus mean 37 µs Chrome, 154 µs Chrome 4×, 29 µs Safari; no Safari trap at a 5 175-call chain). T8 awaits Tiger |
| road-file | **implemented** | 10 | 5 of 5 — T8 awaits Tiger | **decode, sample-table, caller** + new: `packages/moveby-build/` (a new private package: `road.schema.json`, `src/road.ts` `readRoad` (`ajv` first, then 7 codes), tests; root `bun.lock` +`ajv`; legend row at Ph1); the third flavor `tooling` (`packages/wasm-engine/Cargo.toml`, `packages/wasm-engine/package.json`, root `package.json` `check-types`); `contract.rs` (in no surface; this row puts it in `caller`, legend at Ph2); `tests/baseline_test.rs` (+1 test); `CLAUDE.md` §10 (test table, legend) — one route enum `RouteInput` in `EngineConfig` (16 test literals change); ROUTE section v2 (form 1 points, form 2 segments → `TrackSegment` + one shared `smooth_slopes`); change lists → `LaneSpan`/`FieldSpan`; `encode_road_bytes` under `#[cfg(feature = "tooling")]` → `dist-tooling/`; one-time extraction of the 2 committed roads (same frames, no bless) | lib-tagged-track | **None** — Q46 = (a) → 78, Q47 = (b) → 79, Q48 = (b) → 80, Q49 = (a) → 81; all answered and folded 2026-12-01 (T1 + T2, twice). **T3 + T4 by Tiger's executive order 2026-12-01 (§4)** — the clearance park is overridden (the rows 3, 4, 7, 8 and 9 precedent); standing T5 deferral over all five phases — each phase's Q goes into D (§5). The row stops at `implemented`. Built in the worktree `~/.local/share/opencode/worktree/c8f8ba/road-file`, branch `rfc/road-file`, base `bc98113` (= `main`: the docs commit on `44eeedc`, row 9 Ph3). **Base, recorded at `bc98113` before the first edit:** `bun run test` green — 486 Rust (243 × 2), 77 bun; `test:wasm` green — 42 (full) + 12 (lean); `.d.ts` `ecf34aff…` (full), `e22d660b…` (lean); `.wasm` 219 949 B full, 174 360 B lean; clippy 0 in both flavors; goldens unblessed. This row's board edits live on the branch until it merges. **Phase 1 verified 2026-12-01:** the package, the schema and the reader; 15 bun tests, `tsc` green; root `bun run test` 486 Rust + 92 bun; D36 booked. **Two departures from the plan's letter, by the agent, each reproduced before the change:** (1) `LANE_DASH` is dropped — the engine writes `dash` into every quad (`layers/road.rs:134`) and `track.bin`'s solid span carries 1/3, so a rule that forbids it would change the extracted road's `road` digest; (2) `along` entries name the sides that change (an unnamed side keeps its span, `null` ends it) and two sides with one tile, start and end form one `Both` span — the field emit makes one bucket per span (`layers/field.rs:147`), and `track.bin`'s left side is cut six times while its right side is one span. Tiger can reverse either at review. **Phase 2 verified 2026-12-02:** `RouteInput`, ROUTE v2 (both forms), `smooth_slopes`; 500 Rust (250 × 2), 54 wasm, 92 bun, clippy 0 in both flavors, `.d.ts` identical to the base, goldens unblessed; D37 booked. The run changed agents mid-phase (opencode → Claude Code). Added in the phase: the zero-length segment guard (schema `minimum: 0.01` + ROUTE reader). `to_segments` sits in `polyline.rs`, not `schema.rs` (a module cycle) — Tiger's call at review. **Phase 3 verified 2026-12-02:** the lane and field records, the points-form test; 504 Rust (252 × 2), 19 reader tests, clippy 0, goldens unblessed; D38 booked. **A departure, reproduced first:** a lane span that reaches the route's end (to 1 cm) is now OPEN after `validate_lanes` — a half-open span left the last sample at the default width, so a 4-lane road narrowed over the whole last straight (6.5 → 3.25 m on 200 m). No committed span ends there. Tiger can reverse it (the other option: `LaneSpan.end: Option`, LANES v2). **Phase 4 verified 2026-12-02:** the `tooling` flavor, `encode_road`/`encode_road_bytes`, `src/encode.ts`, `example.road.bin`; 765 Rust (255 × 3), three wasm legs green, 97 bun, clippy 0 in three flavors, `.d.ts` full + lean identical to the base, `dist-tooling` exports `encode_road_bytes` only (63 122 B), goldens unblessed; D39 booked. The flavor targets `nodejs`; the other exports are off there by `cfg_attr`. Not run: `bun run check-types` (it needs a `nightly` alias) — both `tsc` legs ran alone. **Phase 5 verified 2026-12-02:** `home.road.json` + `deployment-service.road.json`, their `.road.bin`, `extracted_roads_give_the_same_frames` green in both flavors with no bless; 771 Rust (257 × 3), 65 wasm, 100 bun, clippy 0; D40 booked. Self-review fixed two silent faults of Phase 1: `nullable` is `ajv`-only (an editor rejected `null` sides); metre values past ±1e7 wrapped in the `Int32Array`. `.wasm` 219 949 → 223 633 B full, 174 360 → 176 989 B lean. **Rebased onto `a8dcf77` and merged to `main` by Tiger's order, 2026-12-02 (§3)**, before T8; pushed to `origin/main` 2026-12-02 |
| moveby-build | **implemented** (T3 + T4 by Tiger's executive order 2026-12-02, §4; **OQ = ∅**) | 11 | 4 of 4 — T8 awaits Tiger | **decode** (`config_wire.rs`: `encode_road`/`encode_road_bytes` renamed `encode_track`/`encode_track_bytes` (Tiger 2026-12-02) and widened with the sprite grid + the font, `tooling` flavor only; the rename touches 10 files: `lib.rs`, comments in `rows.rs`/`layers/field/schema.rs`/`route/schema.rs`, `tests/{config_wire_test,road_tooling_wasm_test}.rs`; new tests in `tests/config_wire_test.rs`; text of decision 79 and `road-file.md`) + `packages/moveby-build/`: `src/encode.ts` `encodeRoad` → `encodeTrack`, widened (row 10's file; + its 2 tests), `package.json` (+ `moveby-lang` git dependency `git+ssh://…#<commit>`), new `atlas.schema.json`, the BMFont reader, `build()` core, the `moveby build <scene.moveby> <road.json> [atlas.json] [--out] [--watch]` command, a `declare module 'moveby-lang'` file, tests `build`/`diagnostics`/`watch.test.mts` + `tests/fixtures/build/`; root `bun.lock`. Codes `SCENE_{COMPILE,DEPTH,LIMIT,VERIFY,INTERNAL}`, `ATLAS_{SCHEMA,MISSING}`, `FONT_SCHEMA`; lines `file:line` / `file#/json/path` / `file`; atomic writes, exit 1/2; folder watch + filter + 50 ms debounce. **Collides** with row 10 (`decode`, `packages/moveby-build/src/encode.ts`) | scene-wasm-handoff · road-file · ext: ride commits + pushes the `"bun": "./src/index.ts"` export (ride `3f77e28`, on `origin/main` = `d694e20` on 2026-12-02: met) | **None** — Tiger 2026-12-02: Q54 (d) git dependency → 87 · Q50 (a) widen the road export → 82 · Q51a (a) a schema → 83 · Q51b (b) BMFont file + converter → 84 · Q52 (b) one code per class → 85 · Q53 (a) the most the source gives → 86 · Q55 (a) read the message → 88 · Q56 (c) folders with a filter → 89. **Q50 parts answered 2026-12-02:** owner = A (this row builds the engine change), name = rename to `encode_track_bytes` → folded into decision 82. **7 readings confirmed by Tiger 2026-12-02 ("It's all OK"), with the 2 extra renames `encode_track`/`encodeTrack`:** `declare module` shim for `tsc`; TS packs BMFont pixels, Rust derives u/v; font path relative to `atlas.json` + BMFont schema (`pages` = 1, no kerning); `SCENE_INTERNAL` for a compiler throw; no object read ⇒ file only; watched files = files the last build read; codes `ATLAS_SCHEMA`/`ATLAS_MISSING`/`FONT_SCHEMA`. **T3 + T4 by Tiger's executive order 2026-12-02 (§4)** — the clearance park is overridden (the rows 3, 4, 7, 8, 9 and 10 precedent); standing T5 deferral over all four phases — each phase's Q goes into D (§5). The row stops at `implemented`. **Base, recorded at `db1a8a1` (= `main` before the fold's commit `11f22c2`; docs only differ) before the first edit:** `bun run test` green — 780 Rust (260 × 3), 144 bun; `test:wasm` green — 44 (full) + 14 (lean) + 13 (tooling); `.d.ts` `d3782d79…` (full), `e3d3c750…` (lean), `f52f8ede…` (tooling); `.wasm` 224 561 B full, 177 909 B lean, 63 122 B tooling; road fixtures `16c01df7…` (example), `a3f1a2f7…` (home), `0953de24…` (track); goldens unblessed. ride `d694e20` = `origin/main`. **Phase 1 verified 2026-12-02:** 786 Rust (262 × 3), 71 wasm, 144 bun, clippy 0 in three flavors (`--all-targets`), both `tsc` green; `.d.ts` full + lean identical to the base; `dist-tooling` exports `encode_track_bytes` only (63 122 → 64 903 B); goldens unblessed. The page `.wasm` files keep the base's sizes; their bytes differ by a relocation only (the plan's Status says how). D41 booked. **Departures from the plan's letter:** 11 files, not 10 (`Cargo.toml`'s comment); `FieldGrid` → `AtlasGrid`; two typed-array arguments (`sprite_grid`, `font`); the glyph derive is `text_from_font` in `config_wire.rs`. **Phase 2 verified 2026-12-02:** `moveby build` builds the guide scene (one asset, one sign) from the scene, the road and `atlas.json`; 786 Rust, 71 wasm, 149 bun (144 + 5), both `tsc` green, clippy 0; the built `scene.wasm` = the committed guide module, byte for byte; `loadTrack` draws 50 frames with the language's values; TEXT and SCENERY = `SCENE_TRACK`'s sections; first compile 39 ms, next 12 ms; D42 booked. ride pinned at `d694e20`. **Phase 2 departures:** the compiler is an input of the core (`build(inputs, compiler)`; `src/language.ts`); `@types/node` is this package's devDependency; `engine-binding/package.json` exports `./errors`; `schema.ts` holds the validator's two sentences (moved from `road.ts`); an engine refusal at encode is a diagnostic with the engine's code (`WIRE_GLYPH_METRIC`); an unreadable named file exits 2, an unreadable font file is `FONT_SCHEMA` exit 1. **Phase 3 verified 2026-12-02:** every code's line and exit code pinned (`diagnostics.test.mts`, 27 tests): `SCENE_COMPILE`/`DEPTH`/`LIMIT` on the real compiler; `VERIFY`/`INTERNAL`/`HOST` through a stand-in (`run(args, io, control)`); 9 `checkScene` cases (the object's `file:line`, a leaf mapped to its object, an imported file's line; file only for `SCENE_NAME`/`POSITION`/`HOST`); road, atlas and font faults with their JSON path; `ATLAS_MISSING` for an asset, a sign and a tile; usage → 2; outputs unchanged after an error, no `.tmp` left; 786 Rust, 71 wasm, 176 bun (149 + 27), both `tsc`, clippy 0; D43 booked. **Phase 3 departures:** one diagnostic = one physical line (whitespace folded); the depth scene is generated (1200 lets × 24 parameters, ~1 s); five tests beyond the plan's list. **Phase 4 verified 2026-12-02:** `--watch` (`watch.ts`) builds again after each burst of saves, and never for its own writes; 13 tests run the real entry as a child process (the plan's six + seven "the watch never goes dead" cases); 786 Rust, 71 wasm, 189 bun, both `tsc`, clippy 0; D44 booked. **The row is `implemented` on local `main`; nothing pushed; T8 not opened.** **Phase 4 departures:** `shell.ts` (`buildOnce`) beside `command.ts` and `watch.ts` (no module cycle); the watch follows the files the last build asked for, found or not; a folder of interest that is not there is watched through its parent; a build that cannot read a file says its line too (`not built: a file cannot be read`); `run(args, io, control)` with a compiler and an `AbortSignal`; the watch test spawns `process.execPath` (the `bun` shim on `PATH` left 28 watchers alive; killed, fixed). The `bun` suite is 20 s (it was 6 s). Decision Queue round 5 not yet marked answered. **Found 2026-12-02 by row 13 (not fixed; this row's code):** `tsc --noEmit -p packages/moveby-build` is RED at `2572768` with the locked deps (TS 5.9.2, `@types/node` 22.20.7) — `src/scene.ts:173` TS2345, `Uint8Array<ArrayBufferLike>` → `BufferSource` in `new WebAssembly.Module(bytes)`; so `bun run check-types` exits 2. The "both `tsc` green" above does not hold |
| lib-package | **implemented** (T3 + T4 by Tiger's executive order 2026-12-02, §4; **OQ = ∅**) | 13 | 4 of 4 — T8 awaits Tiger | **packaging (new) + caller + texture + tests (lib-package's own and the binding's): `packages/moveby/**` — `package.json`, `scripts/build.ts`, `scripts/smoke.mts`, `tests/{pack,comments,types.test}.test.mts`, `tests/{tarball.mts,types/}`, `README`, `LICENSE`, `docs/`, `fixtures/` — + `caller` (`scene-module.ts`'s engine seam; `scene.ts`) , `texture` (`utils.ts` — the atlas URL) + `packages/wasm-engine/package.json` (the core target `web`, the pinned nightly) + `bunfig.toml` + `.gitignore` (`packages/moveby/bin/`, `*.tgz` — outside the plan's list, added at close-out) + `CLAUDE.md` §10 (the path row, the `packaging` legend row, the test rows) + `engine-binding/tests/{value-entry-glue,scene-atlas,errors}.test.mts` + 4 engine-sector comment lines (Phase 3)**: `@i7r.tech/moveby` from this repository — the prebuilt ship-recipe core (142 835 B, `--target web`), shaders inlined, compiled JS + `.d.ts`, `bin: moveby` with ride's compiler bundled from the git dep (98), no React, atlas by URL (102); the smoke projects (Vite + plain HTML) from the packed tarball; `npm publish --dry-run` green (a prerelease needs `--tag`) | lib-layer-composer · scene-wasm-handoff · moveby-build · ext: moveby-lang package layout | **None** — Q57–Q62 = decisions 98–103, folded 2026-12-02 |
| lib-ci | proposed (OQ1–OQ5 open) | 14 | — | `.github/**` (new) — no engine sector; it calls the gates of `CLAUDE.md` §10 as they are | lib-package (the pinned ship scripts, decision 99) | **OQ1–OQ5 open** (the RFC): the runner · the events · the ship job's trigger · the key for the git dep (87) · caching |
| docs-site | **implemented** — T8 awaits Tiger (T1 + T2 2026-12-02: Q63–Q73 answered → decisions 104–114, folded; **OQ = ∅**. **T3 + T4 by Tiger's executive order 2026-12-02 (§4, R8)**; standing T5 deferral over all three phases — each phase's Q goes into D. The row stops at `implemented`; nothing pushed; no deploy; committed as `2f04982` on `rfc/docs-site` and pushed to `origin/rfc/docs-site` (2026-12-02, Tiger's answer OQ4 = c). Status unchanged: T8 still open. **Clearance overrides, by Tiger's order:** row 13 is `implemented`, not `approved`; `bunfig.toml` is row 13's lock. The npm half of the dependency is met: `@i7r.tech/moveby@0.0.21-ywc` is `latest` on npm (published 2026-12-01, `gitHead` `259a5af` = `main`)) | 15 | 3 of 3 — T8 awaits Tiger (K = 3); D49–D51 booked | **site (new surface, legend row at Ph1):** `apps/site/**` (SvelteKit, `adapter-static`; own `package.json` + `bun.lock`, outside root `workspaces` — 112) + `CLAUDE.md` §10 (path, test and legend rows); `bunfig.toml` (`[test] root = "packages"` — 114; row 13's file until its `approved`) — no engine sector; reads `packages/moveby-build/*.schema.json` (113, read only) | lib-package (row 13) **`approved` AND first npm publish of `@i7r.tech/moveby`** (decision 107; Tiger's act, R6) ⇒ **PARKED** | **None** — answers 2026-12-02: Q73 b root `bun test` reads only `packages/` (`bunfig` `[test] root`), site tests = `bun run --cwd apps/site test` (114; root `bun test` finds `apps/site/tests/`, probed) · Q71 a site outside root `workspaces` (112; bun links `packages/moveby` over npm, probed) · Q72 a schemas from the workspace (113) · Q63 a (104) · Q64 c prebuilt variants (105) · Q65 a SvelteKit (106) · Q66 c published npm (107) · Q67 b Vercel, address at first deploy (108) · Q68 c one language page (109) · Q69 a `apps/site` (110) · Q70 b one Planned page (111). Phase 4 dropped (Q63 a). Drafted 2026-12-02 at Tiger's request, from the Quick Start sketch (3 stale points: name 97, grid 46, `moveby studio` 101). **Built 2026-12-02 by executive order, local `main`, uncommitted.** Base: 786 Rust, 199 bun (18 files), `index.d.ts` `852036ed…`. Final: `apps/site` 23 tests green, `build` 9 pages, Chrome `check` `playground: ok` (it also runs 4 Quick Start samples and the no-WebGL message), `check-types` 0; root `bun run test` exit 0, 786 Rust + 199 bun / 18 files = the base (one flaky `watch.test.mts:263` in a first run, green alone ×3 and in the second run); `packages/` untouched. Departures and the plan's Status say how the build differs. **Found for row 13 (not fixed; its files):** (1) the shipped `wasm_engine.d.ts` uses `Symbol.dispose` — `lib: ES2022` without `skipLibCheck` gives TS2550; (2) the field pass throws `FIELD_IMAGE_MISSING` from `scene.draw` before `scene.ready`, against the README's "draws nothing until it arrives". Not yet checked: the licence of `minecraft_fnt.json` + `glyphs.png` (before the first deploy) |
| showcase-page | **implemented** — T8 awaits Tiger (T3 + T4 by Tiger's executive order 2026-12-02 (§4, R8), Phase 1; **T6 fired by Tiger's render order 2026-12-02 — the live scene goes on the HOME page**, not a `/showcase` route; then a second executive order for EVERY phase; standing T5 deferral — D52–D54 owed; the row stops at `implemented`; nothing committed; clearance overridden by Tiger 2026-12-02, OQ4) | 17 | 3 of 3 (K = 3); all three test gates green 2026-12-02 (site 44 tests = 23 base + 5 + 16; `build`; `check-types` 0 errors; `check`: `showcase: ok`, `playground: ok`, `no WebGL: ok`; root `bun test` 199; `index.d.ts` hash `852036ed…`); **D52, D53, D54 booked** | **site** — new `apps/site/samples/showcase/**` (excerpts, OQ2/OQ3), `apps/site/src/routes/+page.svelte` (home render, Tiger's order 2026-12-02; `nav.ts` + `links.test.mts` untouched, so row 16's gate is not re-triggered), `apps/site/tests/showcase.test.mts`, `apps/site/scripts/check.mts`, `apps/site/scripts/curves.mts` + `build-samples.mts` (Ph3 sampler), `apps/site/src/lib/{curves.ts,CurvePlot.svelte,Curves.svelte}` + `apps/site/.gitignore` (`src/lib/generated/`), `apps/site/scripts/make-atlases.mts` + `apps/site/static/sprites.png` (cells 3–7, painted); reads the production scenes in `~/works/ride` (no write there) | docs-site (`implemented`, not `approved`): **override** for this row, Tiger 2026-12-02 (OQ4 = override). A change to `nav.ts` or `links.test.mts` means row 16's gate runs again. Build awaits one direct order (R8). | **OQ6 + OQ7 open (both before any commit or deploy):** **OQ6** — the two production libs (`lib/fn.moveby` 39 lines, `lib/engine.moveby` 49 lines; all 20 functions are reached by the excerpts, nothing to trim) ship whole in the site's JS bundle (`samples.ts` glob), which **breaks the OQ3 Constraint as written**: amend OQ3 (public whole) or exclude them from the bundle (`origin` is private today). **OQ7** — the `tiger_teaching` card shows a 1 m step at the seam (hop ends 6.999 m, `jump_game_right` starts at 6: a jump in `6.TA-duty.taDuty.moveby`): keep / fix in `~/works/ride` / replace. Answered 2026-12-02: OQ1 = a (real engine), OQ2 = excerpts, OQ3 = excerpts only, OQ4 = override, OQ5 = b (production text, sampled with the package's bundled compiler). Drafted from a private prototype artifact (https://claude.ai/artifact/6qumVdzsDz26p17eYPqgu3). **Phase 1 verified 2026-12-02 (uncommitted, branch `rfc/docs-site`):** `apps/site` 28 tests green (23 base + 5 in `tests/showcase.test.mts`), site `build` green, root counts not re-run (nothing outside `apps/site` written); 4 mutations turn the named tests red. **Found:** the library's `checkScene` (run by `moveby build` and `loadTrack`) refuses the production dialect `cell(N) { s, lateral, elevationM, scale }` (`SCENE_KIND`; the language compiles it) — Launch Night is rewritten into `image(<asset>) { x, y, z, … }` (new code, forced by OQ1 = a); Ph3's production excerpts are the fork **OQ5**; the sprite sheet paints cells 0–2 only (cells 3–7 reserved in `assets.json`, painted in Ph2). **Probed:** `time` rides beside `position`; a backward drag turns a `WHEN` block off and drops its `delta` snapshot (the next return restarts at 0); `delta time` counts from the landing frame, not from the block's road position. **Render order 2026-12-02:** Launch Night renders on the home page (`+page.svelte`, compact Playground); `showcase: ok` + 28 tests green; `road.json` declares lanes + fields and the scene holds a `text` sign (a no-sky list must be accepted); `check.mts` reads a 41×23 grid and pauses the clock (straight road; an un-paused read passes via `time`, not position); the `driving.ts` 100 %-black scare was a stale Chrome from a killed session, no code fault. **Phase 3 verified 2026-12-02 (uncommitted):** 8 excerpts + 2 libs in `samples/showcase/curves/`; `scripts/curves.mts` compiles each with `node_modules/@i7r.tech/moveby/bin/index.js` (not in the package `exports`; the exact version pins it) → `src/lib/generated/curves.json` (gitignored, written by `build-samples`); 16 new tests, each derived from the excerpt's own constants; 7 mutations (one per card family) turn the named test red; **found by the seam test:** the `tiger_teaching` card said "no step" while the hop ends ≈ 7 m and the bounce starts at 6 m — prose fixed, and the `log_1` / `chaos` claims narrowed to what a test shows; the `log_1` card cites line 591 (the `motion_projectile` line; `object log_1` is 584). Dirty before this plan, keep out of any commit: `quick-start/+page.svelte`, `moveby-build/src/cli.ts`. |
| landing-page | **implemented** (all 5 phases built by Tiger's executive order 2026-12-02, uncommitted; **final gates:** site `build` + `test` 64 tests (44 base + 20 in `landing.test.mts`), `check` = `showcase: ok` + `playground: ok` + `no WebGL: ok`, `svelte-check` 0 errors 0 warnings, root `bun test` 199 / 18 files = base, `index.d.ts` `852036ed…` unchanged; T8 awaits Tiger. **Phase 5 verified:** 3 variants `samples/showcase/{log_1,chaos,tiger_teaching}/` in the library dialect (`dynamic { position }`, imports of `../curves/lib/`), plots sampled from the BUILT `scene.wasm` (`rows.json`), 3 rows on `/` each with its own canvas (`CurveRows.svelte`), variant = production excerpt bit-exact over each sweep (max difference 0), 6 new row tests + 1 for the layout's "Next" row, each mutation red (rows.json value, row renamed, canvas on another variant, log placed behind the camera, one constant changed); `check` loads each row: waits off-screen, drives on-screen, still under reduced motion, stops at the first touch. **Departures:** asset sizes `log` 1 × 1 (ride 0.5) and `tiger` 6 × 6 (ride 3), so the object shows at the engine's 75° focal; reused sprite cells (post, parcel, comet); `seconds` 6 / 10 / 9 per row are my picks; each variant holds a `text` sign (every layer has content); the libs ship whole in each `scene.wasm` ⇒ +36 kB gz on the home load, **and a second public copy of `lib/*.moveby` (compiled, in 3 published `scene.wasm` files) — row 17 OQ6 is wider: no commit, no deploy before Tiger answers it**; the home lede lost the dialect note (rows build), `/showcase/` keeps it; `Playground.svelte` gains `data-variant`; D59 booked. **Phase 4 verified 2026-12-02:** 57 site tests (4 new in `landing.test.mts`), `check` green; `/showcase/` holds the scrubbing prose, the `delta` limit and 5 cards; `Curves.svelte` takes `ids`; `moveby build` refusing `cell(N)` with `SCENE_KIND` is a test (the dialect note on `/showcase/` claims it); D58 booked. Phase 3 verified 2026-12-02: 53 site tests; `size.mts` = Bun gzip level 9, 23 814 + 54 473 = 78 287 B for `0.0.21-ywc` (the plan's 77 853 B came from `gzip -9` with a file name in each header; the reference zlib gives 77 824 B, Node 24 gives 78 315 B — all three round to 24 + 54 = 78 kB); `links.test.mts` gains an allow-list of one link (bundlephobia, Tiger's size-fact decision); D57 booked. Phase 1 verified 2026-12-02: 46 site tests = 44 + 2, `check` green with the phone step over every route; D55 booked. Phase 2 verified 2026-12-02: 48 site tests, `check` green — the hero drives itself, the first touch stops it for good, it holds still under emulated reduced motion, the first screen fits 1280 × 800 and 390 × 844; D56 booked; **Tiger or a concurrent session added `autoplay` to `Playground.svelte` at 15:33** (Quick Start page) — `drive` is a separate additive prop, `autoplay` untouched) — **T3 + T4 by Tiger's executive order 2026-12-02 (§4, R8; OQ = ∅)**; standing T5 deferral over all five phases — D55–D59 owed (every comprehension question unanswered); the row stops at `implemented`; clearance overridden by the order (row 17 is `implemented`, not `approved`; nothing of rows 16–17 is committed); drafted 2026-12-02 at Tiger's request (`/ux-designer`: "Design a landing page"); Tiger chose "RFC + HTML mockup" and "Redesign `/` in place". **Base, recorded before the first edit:** `apps/site` 44 tests (8 files), `check` = `showcase: ok` + `playground: ok` + `no WebGL: ok`, `index.d.ts` `852036ed…` | 18 | 5 of 5 (K = 5) | **site** — `apps/site/src/routes/+page.svelte`, `+layout.svelte` (top-bar links on every page; no side nav on `/`), `src/lib/site.css`, `src/lib/nav.ts` (`TOP`), `src/lib/Playground.svelte` (`drive`, `data-variant`), `scripts/check.mts`, `scripts/size.mts` + `scripts/curves.mts` + `build-samples.mts` (size and the 3 row samples), new route `src/routes/showcase/`, `src/lib/Curves.svelte` (takes ids), `src/lib/CurveRows.svelte`, `src/lib/curves.ts` (`ROWS`, `curveOf`), 3 new variants `samples/showcase/<id>/`, new `tests/landing.test.mts`, `tests/links.test.mts` (one allowed link); nothing under `packages/` | showcase-page (row 17) **`approved`** — row 17 holds `+page.svelte` and `check.mts` ⇒ **PARKED**. A `nav.ts` change re-runs row 16's `links.test.mts` | **Answered 2026-12-02 (all):** OQ1 b (hero drives itself, a touch takes over) · OQ2 a (top-bar links on every page, no side nav on `/`) · OQ3 b, Tiger's wording "3D animation system in Rust, WebAssembly and WebGL." · OQ4 three curves (`log_1`, `chaos`, `tiger_teaching`), each plot + code + its OWN canvas running that code · OQ5 three facts: one package, the size (number measured from the installed package + bundlephobia link), "Raw WebGL. No 3D library in the bundle." · OQ8 b the other 5 cards + scrub prose move to a new route `/showcase/` (**reopens Tiger's render order; `nav.ts` re-runs row 16's `links.test.mts`**) · OQ10 a adapt the 3 excerpts to the library dialect (**row 17 OQ5 = b no longer holds for these 3 cards; row 17's tests on them follow the move**) · OQ11 a rows self-drive, visible-only. OQ6 a full design, five phases, no stop · OQ7 d no test with people (two guesses stay guesses: a still frame reads as a picture; the facts row answers "why here") · OQ12 b size = minify JS (`bun build --minify`) + gzip, plus gzip of the engine `.wasm` (77 853 B for `0.0.21-ywc`, bundlephobia 78 125 B, 0.35 % apart). **Open: None.** Bundlephobia headline (21 kB gz) is the JS file only; the 142 835 B engine is a separate asset. Mockup (not in `apps/site`): `.claude/research/landing-page-20261202/landing-mockup.html` |
| benchmark-page | **implemented** — T8 awaits Tiger; committed on `rfc/docs-site` 2026-12-02 (the home fact's `/benchmark/` link is in Tiger's staged `+page.svelte`, not in this commit). **Final:** site 84 tests = 79 pass + 5 base fail (unchanged); `benchmark.test.mts` 5/5, 2 mutations red; `check-types` 0/0; ONE Chrome `check` (Tiger's order) = showcase/playground/no WebGL/analytics ok (before the CSS-only bar recolour). Tiger review 2026-12-02: bar chunks smallest→biggest (moveby, Chrome, free) + higher-contrast colours (blue/orange, validated) + legend-order test. Tiger 2026-12-02: page + histograms print µs (`us()`, whole µs; snapshot stays ms; home fact stays ms); site 79 pass + 5 base fail, benchmark 5/5, `check-types` 0/0, Chrome `check` ok (58 s; covers the recolour too). Departures: no per-bar SVG `<title>` (concurrent `meta.test.mts`: one title per page); harness `sanity()` size defect fixed (timed frames proven 1280 × 720). D60 + D61 booked. **Ph1 verified 2026-12-02** (site 66 tests = 59 base pass + 2 new + 5 base fail unchanged; `svelte-check` 0/0; mutation: swapped GPU columns → `the page shows the snapshot` red); **Tiger's executive order 2026-12-02: "Skip the test gate. Run it once when you have done an implementation"** — the Chrome `check` runs ONCE after Ph2, not per phase (unit tests + `check-types` still per phase); D60 booked; T1 + T2 2026-12-02 (OQ1 a override · OQ2 b nav under "More" · OQ3 b "8.30"→"8.33" + test · OQ4 a harness stays in research, `analyze.mts --site`); **OQ = ∅**; **T3 + T4 by Tiger's executive order 2026-12-02 (§4, R8)**, standing T5 deferral over both phases; drafted at Tiger's request ("distill useful information for technical lead, engineering manager … constructs `benchmark` page under site and put href link to `+page.svelte:80`"); data = `.claude/research/frame-bench-20261202/` run-20261202, npm `0.0.21-ywc`. **Base:** site 64 tests = 59 pass + 5 fail (from edits staged before this plan: 2 in `showcase.test.mts` launch-night, 3 in `landing.test.mts` facts/curve rows), `check` 3 × ok, `index.d.ts` `852036ed…` | 19 | 2 of 2 (K = 2) | **site** — new route `apps/site/src/routes/benchmark/`, new `apps/site/src/lib/benchmark.json` (snapshot, < 20 kB) + `src/lib/FrameHistogram.svelte`, `src/routes/+page.svelte` (first fact: link line 80 + "8.33"), `src/lib/nav.ts` (`More` → Benchmark; re-runs row 16's `links.test.mts`), new `tests/benchmark.test.mts`; research `analyze.mts` gains `--site` (not a surface) | landing-page (row 18) + showcase-page (row 17) `approved`: **override** for this row, Tiger 2026-12-02 (OQ1 = a). **Collides 2026-12-02 with the OpenGraph work (Tiger: "No RFC, do it now", no row):** `+layout.svelte` now writes `<title>` + description + og/twitter tags from `src/lib/meta.ts`; the OG session removed `<svelte:head><title>` from `src/routes/benchmark/+page.svelte` and added a `/benchmark/` entry + `static/og/benchmark.jpg`; `tests/meta.test.mts` fails on a built page with no entry or with 2 `<title>`s | **None** |
| site-analytics | **in-progress:3** — **T3 + T4 by executive order 2026-12-02 (R8: OQ = ∅, and the order "TAKE OFF CLEARANCE with an EXECUTIVE ORDER … EVERY phases CONTINUOUSLY WITHOUT T5 gates interruption"); standing T5 deferral (R3): every phase advances on its test gate, every comprehension question goes into D (§5); stop at `implemented`, no T8; no commit, no deploy (R6)**. Before: **T1 + T2 2026-12-02: OQ1 a (new project, key in `analytics.ts`) · OQ2 b direct · OQ3 c `on_reject` + banner · OQ4 a slim · OQ5 a `ORIGIN` gate · OQ6 E1–E6 · OQ7 b web vitals (reopen trigger at Ph3) · OQ8 a `1.417.1`; folded; OQ3 c opened OQ9–OQ11, answered the same day: OQ9 a buffer ≤ 16 · OQ10 a banner + `/privacy/` = Ph2, a re-open link in the top bar · OQ11 a skip `$opt_in`; folded; OQ = ∅, T3 awaited Tiger**. Drafted 2026-12-02 at Tiger's request ("Could you help me setup PostHog, as well as collecting necessary metrics to [site](apps/site)?" — a request for help, not an order: R8 not invoked, nothing built). Precedent = interactive-resume `resume-analytics.md` + `apps/resume/src/lib/metrics/analytics.ts` (slim, idle init, `afterNavigate` `$pageview`, 16-event pre-init buffer, no throw) | 20 | 3 of 3 (Ph1 `verified:1`, Ph2 `verified:2`, Ph3 E2–E6 test gate green, E7 blocked on OQ7: all three on the test gate alone, D62–D64) | **site** — Ph2 (OQ10 a) also: new `src/lib/ConsentBanner.svelte`, new route `src/routes/privacy/`, `src/lib/meta.ts` + `static/og/` + `src/lib/nav.ts` entries (re-runs `meta.test`, `links.test`); new `apps/site/src/lib/analytics-core.ts` (pure: gate + 16-event buffer + no-throw, fake-transport tests) + `src/lib/analytics.ts` (thin, only `posthog-js` importer), `src/routes/+layout.svelte` (idle init + `afterNavigate`), `package.json` + `bun.lock` (`posthog-js` exact), new `apps/site/vercel.json` (OQ2 a only), Ph2 call sites `src/routes/+page.svelte` (install copy), `src/lib/Code.svelte`, `src/lib/Playground.svelte`; new `tests/analytics.test.mts`, `tests/published.test.mts` (+1 pin test), `scripts/check.mts` (`Network` domain, `analytics: 0 requests ok`) | — . **PARK OVERRIDDEN by Tiger 2026-12-02 (the order above; clearance-rule override):** `site` is still held by rows 17, 18 (`implemented`) and 19 (`in-progress:1`); `+page.svelte`, `meta.ts` and `Playground.svelte` carry uncommitted edits of those rows, so this row's own changes are in `.claude/tasks/site-analytics.patch` (18 files; hunks of other rows left out; the binary `static/og/privacy.jpg` is not in it); this row commits nothing | **OQ7 reopened 2026-12-02** (E7 web vitals: the Phase 3 reopen trigger fired: +32.2 kB brotli and a run-time script from `us-assets.i.posthog.com` loaded BEFORE a choice). E7 withheld; the plan cannot reach `implemented` until Tiger answers. See the plan's Open Questions |
| *external:* moveby-lang package layout | *`~/works/ride`, filed there as D21 (with D22 `InitError` path, D23 no browser entry), `6de2f74`; guide issues B1, B2, B5* | — | — | — (no write here) | — | `tsc` writes `out/src/index.js`, `package.json` names `out/index.js`: `import('moveby-lang')` fails; `parse-worker.mjs` misplaced (guide §10, probe C). Blocks row 13 (row 9 reads `out/src/` by path, decision 72). Row 11 needs no D21 fix: decision 87 loads the source through a `"bun"` export line (Tiger's ride tree, uncommitted 2026-12-02) |
| *external:* the consumers — `studio-preview` (12), `resume-on-moveby` (14) | *`~/works/interactive-resume`, its own board* | — | — | — (no write here) | lib-package | — |

## 3. Dependency picture

```
 STAGE 0   0 moveby-bootstrap (the copy builds and tests here; the GL spy green again)

 STAGE A   1 lib-baseline-gate ─► 2 lib-core-and-layers (also 0) ─┬─► 3 lib-tagged-track ─► 4 lib-layer-composer (also 2)
 STAGE B                                                         ├─► 5 lib-world-objects
                                                                 └─► 6 lib-route-camera

 STAGE C   7 lib-retire-animation (implemented; deleted the engine's animation)
           5 ─► 8 lib-value-entry (after 7: both write engine.rs)
           4, 5, 6, 8 (+ 7, order) ─► 9 scene-wasm-handoff ◄── ext: moveby-lang module, host table v2 (read only)

 STAGE D   3 ─► 10 road-file
           9, 10 + ext: package layout ─► 11 moveby-build
           4, 9, 11 + ext: package layout ─► 13 lib-package ─► interactive-resume: 12 studio-preview, 14 resume-on-moveby
           13's pinned ship scripts (99) ─► 15 lib-ci (the workflow; OQ1–OQ5 open)
           13 (approved + on npm) ─► 16 docs-site (the docs + playground app; OQ = ∅, T3 awaits Tiger)
           16 (site surface) ─► 17 showcase-page (the motion showcase page; clearance overridden by Tiger, 2026-12-02)
           17 (+page.svelte, check.mts) ─► 18 landing-page (the home page as a landing page; implemented, OQ = ∅)
```

**Accepted (T3, Tiger 2026-11-28):** row 6 `lib-route-camera`. Decision 54 took the app steps out of row
6, so Tiger confirms that its T3 holds. `scene-handoff-spike` (accepted the same day) was deleted on
2026-12-01, at Tiger's word ("you can simply remove tasks"): the language measured its module (guide §11),
and the browser number is Q38 of `scene-wasm-handoff`.

**Ordered (Tiger, 2026-11-28):** build rows 0 and 2, every phase, without a T5 stop. Each phase advances
on its test gate, and its comprehension question goes into `D` (§5). Rows 0 and 2 are `implemented`.

**Merged (Tiger, 2026-11-28):** rows 1, 0 and 2 are on `main`, by fast-forward, before review. Ship ran ahead
of `approved`. A merge changes no status: each row stays `implemented`, and T8 and `D` are still owed. Review
in this order: row 1 `4898a3d..08fe5ac`, row 0 `08fe5ac..c4288c6`, row 2 `c4288c6..a8a351a`.

**Ordered (Tiger, 2026-11-28, second order):** build rows 3 and 4. Tiger wrote: "start your works on both
`lib-tagged-track` and `lib-layer-composer` EVERY Phases CONTINUOUSLY WITHOUT T5 gates interruption".
The order confirms the T3 of row 3. Row 4 had no Open Question, so Claude reads the order as its T3 and
T4. Each phase advances on its test gate. Its comprehension question goes into `D` (§5). Row 2 is not
`approved`, so the order also overrides the clearance rule (`CLAUDE.md` §10) for rows 3 and 4.

**Row 13 `lib-package` is ready for T3.** Its survey found six forks (Q57–Q62); the next paragraph
records the answers. Row 11 `moveby-build`: Q50–Q56 are answered (decisions 82–89) and folded on 2026-12-02. It has no Open Question, and Tiger confirmed its seven readings the same day. Tiger's executive order of the same day is its T3 + T4 (§4). ride's `bun` export line is committed (`3f77e28`) and on `origin/main` (`d694e20`). Row 9
`scene-wasm-handoff` is `implemented` and on `main` (§3). Row 10 `road-file`: Q46–Q49 are answered (decisions 78–81) and folded on 2026-12-01. Tiger's
executive order of the same day is its T3 + T4 (§4). The row is `implemented` and on `main` (§3).

**Survey of row 13, 2026-12-02 (Claude; no state change).** `lib-package.md` said `OQ = ∅`. The survey
found six forks and wrote them into the RFC's Open Questions: **Q57** depend on `@i7r.tech/moveby-lang`
or bundle it (decision 90 amended 56; ride's `publish-package.md` leaves the step to this row) · **Q58**
where the ship `.wasm` is built and by which nightly (no CI here; the goldens have no skip) · **Q59** the
license, the first version, `engines.node` · **Q60** a build subpath for `studio-preview`, or `bin` only ·
**Q61** a URL atlas that is late or fails · **Q62** the Vite claim of F4, unsourced and unverified. **T3
waits for Q57–Q62.** No cards on the Decision Queue yet. **Folded the same day against `11f22c2`:** the
package name `@i7r.tech/moveby` (decision 97, Tiger: "the npm package name should be
`@i7r.tech/moveby`"); the core `.wasm` at 142 835 B raw with the ship recipe (`nightly-2025-10-27`;
144 469 B was 2026-11-27); coupling k at 2 files, not 7; the binding's exports; `loadTrack`'s third
argument and `asset()`; Decision 9 (56 amended). **The row's Writes were wrong:** Phase 2 (the atlas URL)
writes `caller` and `texture`, the web target writes `packages/wasm-engine/package.json`, and `packaging`
is not in the legend. The four phases still name no exact command; they get theirs after the answers. Do
not run this row in the main checkout while row 11 is in flight. **Answered the same day (decisions
98–103):** Q57 bundle, from the git dep (87) · Q58 local, the nightly pinned, `lib-ci` drafted as row 15 ·
Q59 Apache-2.0, `0.0.21-ywc`, `>=22` · Q60 `bin` only · Q61 a rejecting promise (`scene.ready`,
`SCENE_ATLAS` — Claude's readings, unconfirmed) · Q62 the probe ran and passed (Vite 8.4.0: dev serves
the URL from `node_modules`, build resolves it statically). Folded; the phases name exact gates; the
package is a new `packages/moveby/`. **Ready for T3.**

**Implemented (2026-11-28):** rows 0, 1, 2, 3 and 4. Tiger ordered every phase built without a stop. Each
phase advances on its test gate, and its comprehension question goes into the debt `D` (§5, D1–D15).
`approved` needs `D = ∅`. Review (T8) waits for Tiger.

**Whole-codebase review (Tiger's order, 2026-11-29).** Tiger: "Review the whole codebase within the
current branch. I (owner) waived my right to add my opinion. Please do a whole review and fix by your
own." That is T8 for row 5 (its branch), scope widened to the whole codebase, with **t_skip** — his
review waived by his own word, an explicit override of the Tier-3 no-waiver rule. Track C ran over
every `.rs`/`.ts`/`.glsl` file on the branch; every finding was reproduced before it was written; the
settle applied 11 fixes (6 fail-loud defects, 5 craft) with their killing tests. Rows 0–4's code was in
scope and in the findings; whether this review is also **their** T8 is Tiger's call — their status stays
`implemented`. Artifacts: `.claude/reviews/whole-codebase-063e3a5-claude-20261129.md` (the report) and
`…-diff-plan-20261129.md` (the applied plan + the gate record). T9 still needs `D = ∅` (D1–D20) and
Tiger's word. **Pushed, then merged to `main` by fast-forward (`0a860de..c7d7b05`) and pushed, by
Tiger's order ("commit and push", then "rebase and merge to main without PR", 2026-11-29) — before
`approved`, with D1–D20 still owed. The merge changes no status** (the rows 1, 0 and 2 precedent).

**Merged (Tiger, 2026-11-29):** `rfc/lib-split-by-owner` is on `main`, by fast-forward
`0a860de..c7d7b05`, without a PR. The range holds row 5's five build phases, the whole-codebase review
(track C, `t_skip`) and its 11 fixes, the two parallel sessions' docs (the animation-language-gap
inventory; the lib-world-objects diff plan — nothing applied), and the lib-world-objects answer fold.
A merge changes no status: row 5 stays `in-review`, rows 0–4 stay `implemented`, and T8/T9 and the debt
`D` (D1–D20) are still owed. The review's fixes touch rows 0–4's code too; they were gated against the
whole tree (339/339 both flavors, goldens unblessed, clippy 0, bun 37, wasm 56, `.wasm` byte-identical)
and re-run green on `main` after the merge. The branch and its remote stay for history.

**Rows 3 and 4 are on `main`.** `main` = `origin/main` = `0a860de`, a docs-only commit on `878ceca`, and
`878ceca` holds both rows. Review ranges:
- row 3: `7952fa5..b37c438`. The range also holds `7a58dde` (the board entries) and `8b4e38c` (a repair of
  a test that was already red, outside the row's Writes).
- row 4: `b37c438..878ceca`. The range also holds `a7e1fd4` (a golden-bless test removed) and `878ceca`
  (a docs fix).

**Merged (Tiger, 2026-12-01):** "merge to main". `rfc/lib-retire-animation` is on `main`, by fast-forward
`138a995..f9e5dd0` (9 commits), without a PR, before review. Gated again on `main` after the merge: 456
Rust, 44 wasm, 37 binding, clippy 0 in three forms, `build:stable`, `tsc`. A merge changes no status: row 7
stays `implemented`, and T8, T9 and D26–D29 are still owed. **Local only: `origin/main` is at `138a995`.**
The branch stays for history. Review range: `138a995..f9e5dd0`.

**Merged (Tiger, 2026-12-02):** "rebase and merge to main. Then run the verification gate."
`rfc/road-file` is rebased onto `a8dcf77` (row 9 Ph5) and is on `main`, by fast-forward, before review.
Pushed to `origin/main` the same day. Conflicts: this board, the `CLAUDE.md` test table, one import line in `tests/rows_test.rs`.
**Gate on the rebased tree:** 780 Rust (260 × 3), 71 wasm, 144 bun, clippy 0 in three flavors, both
`tsc`, goldens unblessed, page `.d.ts` identical to `a8dcf77`'s (`d3782d79…` full, `e3d3c750…` lean).
`.wasm` against `a8dcf77`: full 220 697 → 224 561 B, lean 175 120 → 177 909 B. The ship builds
(`build:full`, `build:core`, `build:tooling`) pass with `nightly-2025-10-27` named in place of
`nightly`, which this machine does not have.

**Answered and folded (2026-12-01):** row 9 `scene-wasm-handoff`, Q42–Q45 = decisions 74–77. Tiger:
Q42 (a) `origin_x`, `color_r` · Q43 (d) read each frame · Q44 (d) a `Rows` object · Q45 (a) read once.
The fold re-plans the row to K=5: a new Phase 2 moves the pivot and the colour into the value block
(9 `f32` per record; the frame check covers them like `alpha`), the load calls no `$fill`, and the
version-2 track format is unchanged (its reader steps over the two fields). The row has no Open Question.
Q41 (road values) stays on the Decision Queue for the resume's move. Q26 closed with the spike's
deletion. `ride-many-exports` dissolved: the language's `wasm-backend` (`implemented`) gives `$fill`
and `out[]`. **The language moved after the plan's pins:** `811eb66` (the verifier; the Rust runtime
retired) changed `src/wasm.ts`, `guide/running.md`, `guide/troubleshooting.md`; its `out/` is older
than `src/` by file time, so the Phase 1 fixture script stops until it is built again.

## 4. Collisions, drift and unowned work

**Collisions with interactive-resume's feature board: none.** The two repositories share no files
(decision 54). The history (LC1–LC3, waiver LW1) stays in interactive-resume's
`.claude/tasks/_library-extraction.md`.

**Drift, accepted with decision 54.** Engine and binding fixes that land in interactive-resume after
`663e262` are not in this copy. Known: `project-in-shader` (in progress); the in-review rows
`roadside-objects`, `adjustable-lanes`, `scenery-object-rotation`, `object-far-cull`; LC2's text port. A fix
that matters is ported here by its own row, or dropped.

**Order of Tiger, 2026-11-28 (row 2 before its prerequisites are `approved`).** The clearance rule
(`CLAUDE.md` §10) holds row 2 until rows 0 and 1 are `approved`. Tiger ordered rows 0 and 2 built after
reading that. So row 2 was built on rows 1 and 0 before their review. All three are now on `main` (§3).
**The risk that stays:** a review fix to row 0 or row 1 is a new commit on top of row 2, and must be checked
against row 2.

**Order of Tiger, 2026-11-28 (rows 3 and 4).** They are built on rows 0–2, which are not reviewed, and row 4
is built on row 3. A review fix to a lower row is a new commit under or on top of the later rows, and must
be checked against them.

**Decisions that wait for Tiger (from the build of rows 3 and 4):**
- Row 3: a track file cut between two sections loads with fewer layers (a section count would close it).
- Row 4: a missing field image can show at the first frame, not at `createScene` (a getter would close it).
- Row 4: Decision 2 says the last frame stays without `backdrop()`. With a default context it does not.

**`lib-split-by-owner` (proposed 2026-11-28, Tiger asked for it).** It moves code that rows 2, 3 and 4 wrote. It also writes files that rows 5, 9 and 10 write. Row 6 overlaps in `use` lines only. **Override of Tiger, 2026-11-28 (its OQ4 = b):** run it now, before rows 2, 3 and 4 are `approved`. The six answers are folded into the RFC. While it is in flight it holds every engine sector: rows 5, 6, 7, 8, 9 and 10 wait until it is `approved`. PR #1 must merge before its Phase 5 step 4. The six answers are not yet in `10-decisions.md` or on the Decision Queue.

**T3 + T4 by executive order, 2026-11-28.** Tiger's "TAKE OFF CLEARANCE … EVERY Phases CONTINUOUSLY
WITHOUT T5 gates interruption" (citing `CLAUDE.md:167`) is the R8 order on an `OQ = ∅` row: T3 `approve`
+ T4 `begin` compressed, with a standing T5 deferral over all five phases — the same shape as rows 3 and 4.
Each phase advances on its test gate alone; the AI still poses the ≤3-line question at the boundary and
books it into `D` (below). `test ✓` is never deferred. The build runs on branch `rfc/lib-split-by-owner`
off `main` `0a860de`; the row stops at `implemented` (T8 is Tiger's to ask for).

**T3 + T4 by executive order, 2026-11-29 (row 5, `lib-world-objects`).** Tiger's "TAKE OFF CLEARANCE
with an EXECUTIVE ORDER to start your works on `lib-world-objects.md` EVERY Phases CONTINUOUSLY
WITHOUT T5 gates interruption" is the R8 order on an `OQ = ∅` row: T3 `approve` + T4 `begin`
compressed, with a standing T5 deferral over all three phases — the same shape as rows 3, 4 and the
split. Each phase advances on its test gate alone; the AI still poses the ≤3-line question at the
boundary and books it into `D` (D21–D23, §5). `test ✓` is never deferred. The build runs on `main`
(the split merged here, §3); the row stops at `implemented` (T8 is Tiger's to ask for).

**Base repair (Tiger's pick, 2026-11-29, before row 6 begins).** World-objects phase 3 (`429a326`) moved
the label alpha into the ranges 6-tuple (`uniform3f` → `uniform4f`) but left the binding-side tests at
v1: `bun test` stood red at the base, 32/37 — three GL-spy goldens, the attribute-draw test, the text
store test; the stride-6 loop read the v1 5-float fixture, so the second label's `start` leaked in as
alpha 4 and the second draw vanished. Repaired test-only at `8261e00`: the fake engine's `TEXT_RANGES`
to the v2 6-tuple, the text test's uniform pin to `uniform4fCalls`, one `GL_GOLDEN_BLESS` (the golden's
diff is exactly the two uniform lines). 37/37 green; no engine file touched; outside every row's Writes
(precedent `8b4e38c`). **Row 6's base, recorded at `d9658e2`:** `cargo test` 349×2, clippy 0, test:wasm
56, `tsc` green, `.d.ts`/`.wasm` digests taken. The ship build (`bun run build`) is blocked on the
missing nightly toolchain; no gate of rows 6–13 needs it.

**T3 + T4 by executive order, 2026-11-29 (row 6, `lib-route-camera`).** Tiger's "TAKE OFF CLEARANCE
with an EXECUTIVE ORDER … EVERY Phases CONTINUOUSLY WITHOUT T5 gates interruption" is the R8 order on
an `OQ = ∅` row already `accepted`: T4 `begin`, standing T5 deferral over both phases — the same shape
as rows 3, 4, 5 and world-objects. Each phase advances on its test gate alone; the AI still poses the
≤3-line question at the boundary and books it into `D`. `test ✓` is never deferred. The row stops at
`implemented` (T8 is Tiger's to ask for).

**T3 + T4 by executive order, 2026-12-01 (row 7, `lib-retire-animation`).** Tiger: "TAKE OFF CLEARANCE
with an EXECUTIVE ORDER to starts your works on lib-retire-animation.md EVERY Phases CONTINUOUSLY
WITHOUT T5 gates interruption", citing `CLAUDE.md:167`. The R8 order on an `OQ = ∅` row: T3 `approve` +
T4 `begin`, with a standing T5 deferral over all four phases. The row was PARKED by the clearance rule, so
the order also overrides that rule for this row (the rows 3 and 4 precedent). Each phase advances on its
test gate alone. Its comprehension question goes into `D` (§5). The row stops at `implemented`.

**T3 + T4 by executive order, 2026-12-01 (row 8, `lib-value-entry`).** Tiger: "TAKE OFF CLEARANCE
with an EXECUTIVE ORDER to starts your works on lib-value-entry.md EVERY Phases CONTINUOUSLY
WITHOUT T5 gates interruption", citing `CLAUDE.md:167`. The R8 order on an `OQ = ∅` row: T3 `approve` +
T4 `begin`, with a standing T5 deferral over its one phase. The row was PARKED by the clearance rule, so
the order also overrides that rule for this row (the rows 3, 4 and 7 precedent). The phase advanced on
its test gate alone. Its comprehension question goes into `D` (D30, §5). The row stops at `implemented`.
The build did not switch to a branch: a concurrent session was editing `.claude/tasks/` in the same
working tree, and a `git switch` would have moved that session's next commit onto the build's branch.
The two commits sit on local `main`; nothing is pushed.

**T3 + T4 by executive order, 2026-12-01 (row 9, `scene-wasm-handoff`).** Tiger: "TAKE OFF CLEARANCE
with an EXECUTIVE ORDER to starts your works on scene-wasm-handoff.md EVERY Phases CONTINUOUSLY
WITHOUT T5 gates interruption", citing `CLAUDE.md:167`. The R8 order on an `OQ = ∅` row: T3 `approve` +
T4 `begin`, with a standing T5 deferral over all five phases. The row was PARKED by the clearance rule,
so the order also overrides that rule for this row (the rows 3, 4, 7 and 8 precedent). Each phase
advances on its test gate alone. Its comprehension question goes into `D` (§5). The row stops at
`implemented`. **Base, recorded at `a4f1360` before the first edit:** 466 Rust (233 × 2), 48 wasm,
39 binding, `.d.ts` `2ebc7858…` (full) and `89bf1dd6…` (lean), `.wasm` 216 375 B full and 170 081 B
lean, goldens unblessed. **No branch switch** (the row 8 precedent: the board and `road-file.md` were
edited at 20:50 by another session); the build sits on local `main`, and `.claude/tasks/` edits stay
unstaged. **One deviation from the plan's letter, by the agent:** the Phase 1 fixture script loads the
language's TypeScript *source* by path through bun's loader, not its built `out/src/`. Reason: ride's
`out/` (18:43) is older than its `src/` (20:17) — the verifier of `811eb66` is not in it — so the
plan's own guard stops the script there, and the two hard constraints forbid the remedy (write nothing
in ride; never run the language's build). Both constraints hold under the change (ride's status is
identical before and after a run), and the guard's purpose is stronger: the fixtures come from the
recorded commit's source itself, so they cannot be stale. Tiger can reverse it: rebuild `out/`, point
the import back, regenerate. **Phase 4, two tooling files outside the plan's list:** bun 1.3.10 cannot
load the engine's bundler-target entry (a `.wasm` import gives one default export), so no bun test had
loaded the real engine. `packages/engine-binding/tests/wasm-exports.ts` (a preload plugin) and a
`[test] preload` line in the root `bunfig.toml` let `bun test` import `@repo/wasm-engine` for real;
the scene tests need `build:stable` once. **One defect of this build, found in its own self-review and
fixed before it was presented:** the new query `Engine.first_asset_outside_grid` ran before O1 and
divided by an atlas count of 0 (a track the wire carries). Reproduced, made total, pinned natively and
at the seam. **Phase 5, one engine fix inside the row's `scenery` lock:** `SceneryLayer::new` now counts
the placed objects in the store (it counted the road-frame ones only, so a scene's images never drew —
the measurement found it; red test first; goldens and `.d.ts` unchanged). Phase 4's allocation test had
passed with no scenery pass; it now expects a scenery draw inside its thousand frames. **Phase 5, the measurement's
reporting:** an un-isolated page gets a 100 µs (Chrome) or 1 ms (Safari) clock, finer than no frame
here; the harness now sends COOP/COEP, and the page reports the clock step, the run's mean and the
share of frames that read a step, beside decision 71's median and p95. The timing is unchanged
(`performance.now()` around `scene.draw`).

**T3 + T4 by executive order, 2026-12-01 (row 10, `road-file`).** Tiger: "TAKE OFF CLEARANCE
with an EXECUTIVE ORDER to starts your works on @road-file.md EVERY Phases CONTINUOUSLY
WITHOUT T5 gates interruption", citing `CLAUDE.md:290` (R8). The R8 order on an `OQ = ∅` row: T3 `approve` +
T4 `begin`, with a standing T5 deferral over all five phases. The row was PARKED by the clearance rule, so
the order also overrides that rule for this row (the rows 3, 4, 7, 8 and 9 precedent): `decode` is held by
rows 3, 5 and 7, `caller` by rows 2–8. Each phase advances on its test gate alone. Its comprehension
question goes into `D` (§5). The row stops at `implemented`. **The pre-flight, by the order:** the folded
docs are committed on `main` (`bc98113`: `road-file.md`, `lib-package.md` and the board with rows 8 and 9's
open edits) and decisions 78–81 in interactive-resume (`8680f4b`; rows 62–77 are other sessions' edits and
stay uncommitted there); the branch fast-forwarded to `bc98113`; the base is recorded on row 10. The build
runs in the worktree, never in the main checkout (a concurrent session holds it for row 9).

**T3 + T4 by executive order, 2026-12-02 (row 11, `moveby-build`).** Tiger: "TAKE OFF CLEARANCE
with an EXECUTIVE ORDER to starts your works on @moveby-build.md EVERY Phases CONTINUOUSLY WITHOUT
T5 gates interruption", citing `CLAUDE.md:167`. The R8 order on an `OQ = ∅` row: T3 `approve` + T4
`begin`, with a standing T5 deferral over all four phases. The row was PARKED by the clearance rule
(`decode` is held by rows 3, 5, 7 and 10), so the order also overrides that rule for this row (the
rows 3, 4, 7, 8, 9 and 10 precedent). Each phase advances on its test gate alone. Its comprehension
question goes into `D` (§5). The row stops at `implemented`. **Pre-flight:** the fold is committed on
`main` (`11f22c2`). The board's "ride's `bun` line is not committed" was stale: ride `3f77e28` holds
it, and `origin/main` is `d694e20`. The build runs on local `main`; nothing is pushed.

**T3 + T4 by executive order, 2026-12-02 (row 13, `lib-package`).** Tiger: "TAKE OFF CLEARANCE
with an EXECUTIVE ORDER to starts your works on [lib-package.md] EVERY Phases CONTINUOUSLY WITHOUT
T5 gates interruption", citing `CLAUDE.md:167`. The R8 order on an `OQ = ∅` row (Q57–Q62 = decisions
98–103, folded): T3 `approve` + T4 `begin`, with a standing T5 deferral over all four phases. The row
was PARKED by the clearance rule (`caller` is held by rows 2–9, `decode` by rows 3, 5, 7, 10 and 11,
and every engine sector by row 5's `in-review`), so the order also overrides that rule for this row
(the rows 3–11 precedent). Each phase advances on its test gate alone. Its comprehension question goes
into `D` (§5, D45–D48). The row stops at `implemented` (T8 is Tiger's to ask for). The build runs on
local `main`; nothing is pushed. **Base, recorded at `2572768` before the first edit:** `.d.ts`
`d3782d79…` (full), `e3d3c750…` (lean), `14986cb2…` (tooling); `.wasm` (stable) 224 561 B full,
177 909 B lean, 64 903 B tooling; the ship-recipe core (bundler target, `nightly-2025-10-27`) at
142 835 B raw — the plan's number; the test counts follow in the RFC's Status.

**Work with no row yet:**
- `route_point(s)` (decision 51): an engine query that `resume-on-moveby` calls. It is engine code, so it
  belongs here.
- The road-frame object and label paths, and ROUTE v1. Row 7 `lib-retire-animation` took the animation
  part (springs, `expr.rs`, the anim decoders, `update`, `time`) on 2026-12-01. The rest waits for Fork F5
  (road values: 399 of the corpus's 584 channels), on the consumer side. Q41 on the Decision Queue.

## 5. Comprehension debt (D)

Questions that Tiger deferred. Each RFC holds the full text. `approved` needs this list empty.

| # | RFC | Phase | About |
|---|-----|-------|-------|
| D1 | lib-baseline-gate | 1 | which call arms a time animation, and with which clock |
| D2 | lib-baseline-gate | 2 | what the moved-object test's control protects against |
| D3 | moveby-bootstrap | 1 | what the type check needs before it can pass |
| D4 | moveby-bootstrap | 2 | for which horizon values the sky draw stops in the spy |
| D5 | lib-core-and-layers | 1 | why the pause check is in the façade, not in `Core` |
| D6 | lib-core-and-layers | 2 | where the field atlas check lives, and why |
| D7 | lib-core-and-layers | 3 | who decides a trigger slot after a paused seek |
| D8 | lib-core-and-layers | 4 | which of two faults is reported, and why |
| D9 | lib-tagged-track | 1 | what a v5 file cut at and just after a section end returns |
| D10 | lib-tagged-track | 2 | why the migrated track is 1 payload byte shorter and still equal |
| D11 | lib-tagged-track | 3 | which code one appended zero byte gives, and why |
| D12 | lib-layer-composer | 1 | which attribute arrays are still on during the sky draw, and who set them |
| D13 | lib-layer-composer | 2 | which code a list with two faults gets, and before or after the context |
| D14 | lib-layer-composer | 3 | which test sees a disable that comes before its draw |
| D15 | lib-layer-composer | 4 | when a missing field image shows, and with which code |
| D21 | lib-world-objects | 1 | why the per-corner near-clip cull stays in Rust and not in the vertex shader |
| D22 | lib-world-objects | 2 | which part of the card the pivot term `px·(N − X̂)` keeps in place, and when it vanishes |
| D23 | lib-world-objects | 3 | why `alpha` rides the per-label ranges tuple and not a 6th vertex float |
| D24 | lib-route-camera | 1 | at θ = 30° with `set_camera_offset(1.5, 2.0)`: which branch of `Camera::at` runs, and how far does the eye's z move |
| D25 | lib-route-camera | 2 | after the integrator removal: what two things does `engine.update(dt)` still do each frame |
| D16 | lib-split-by-owner | 1 | which `use` line died together with `MOCK_SEGMENTS`, and which wrong-way edge it closes |
| D17 | lib-split-by-owner | 2 | which item the contract split widens, and which two callers force it |
| D18 | lib-split-by-owner | 3 | which item the geometry split widens, and which two stores it sizes |
| D19 | lib-split-by-owner | 4 | why the owner codecs call the reader's methods, and where the impl must stay |
| D20 | lib-split-by-owner | 5 | which ROUTE codec stayed in the frame, and which cycle its placement avoids |
| D26 | lib-retire-animation | 1 | what made the old `track` dwells long, and why they fell to 180 |
| D27 | lib-retire-animation | 2 | what the label reader would misread if it ignored an animation bit |
| D28 | lib-retire-animation | 3 | why the removed "past" check could never be true any more |
| D29 | lib-retire-animation | 4 | why dropping `update` changed no drawn part, and what `state` still holds |
| D30 | lib-value-entry | 1 | a NaN in camera slot 1 and in card slot 4: which index the commit returns, how many of its two writes run, and the line that decides it |
| D31 | scene-wasm-handoff | 1 | `moved`: `image(look)` arrives as slot 1 with one dynamic input — which two comparisons in `sceneImage` accept it, and what code do slot 3 (a non-asset leaf) and slot 20 (a `with`-computed word) get |
| D32 | scene-wasm-handoff | 2 | a block with `scale` −1 at slot 10 and `origin_x` 1.5 at slot 11: which number `commit_value_block` returns, what `values` holds at 10 and 11 afterwards, and the line in `adopt_value_block` that makes it so |
| D33 | scene-wasm-handoff | 3 | a grid-only track with no TEXT section, and rows of an asset, an object and a label: which `SceneTrackError` `fit_scene_rows` returns, after how many of its three checks — and does the SCENERY section hold the asset afterwards |
| D34 | scene-wasm-handoff | 4 | the guide scene's 22 staging slots: which two no leaf feeds and where each gets its committed value; then a NaN `tree_1.scale` — which line of `Track.draw` throws, and what `position()` reads afterwards |
| D35 | scene-wasm-handoff | 5 | the corpus scene (193 placed objects, no road-frame object): what `max_scenery_draw_bytes()` returned before and after Phase 5, which line computes it — and which `if` in `SceneryPass` decided whether a page drew any image |
| D36 | road-file | 1 | a file whose `route.segments` is `[]` and whose `lanes` is `[{from: 50}]`: which of `ROUTE_SHORT` and `CHANGE_ORDER` does `readRoad` throw, and which call order in `readRoad` decides it |
| D37 | road-file | 2 | `segments: [{length: 80, rise: 4}, {length: 200}]`: in `smooth_slopes`, which two tangents does the first segment ramp between, and which heights does the second of them read |
| D38 | road-file | 3 | a lane span with `end` 199.98 on a 200 m straight: which comparison in `validate_lanes` decides whether it opens, and at `s` = 200 which branch of `lane_half_width` sets the width |
| D39 | road-file | 4 | `encodeRoad` gets a road whose last lane record and last field record end at `Infinity`: which function replaces each one, and with what |
| D40 | road-file | 5 | `deployment-service.road.json` ends its `lanes` with `{from: 2326}`: which line of `laneRecords` handles that entry, and what does the span before it get as its `end` |
| D41 | moveby-build | 1 | `encode_track` gets `sprite_grid = [8, 8, 1024]` and a whole font: which function refuses it, with which member — and is `encode` reached |
| D42 | moveby-build | 2 | the `guide` scene is built with no `atlas.json`, and the command prints `main.moveby:9 ATLAS_MISSING`: which function found the image `tree_1`, and from which two numbers of the plan did it compute the using word that the image binds |
| D43 | moveby-build | 3 | `atlas.json` names a font file that is not there: which function throws, with which exit code — and why is that not `2`, when a missing `road.json` is |
| D44 | moveby-build | 4 | the scene imports `./lib/more.moveby`, and `lib/` is deleted under the watch: which watcher's event starts the rebuild, with which name — and why does the next `follow` not put a watcher on `lib/` |
| D45 | lib-package | 1 | the bundle rewrites one specifier, `import("@repo/wasm-engine")` to `import("./engine/wasm_engine.js")`. Why must the web glue ship as its own file rather than inlined into `index.js` — which URL breaks when it is inlined, and where does that URL point with the file shipped as `dist/engine/wasm_engine.js` |
| D46 | lib-package | 2 | `engineReady` in `scene-module.ts` imports `@repo/wasm-engine` and reads `module.default`. In the workspace's tests the seam makes no call; in the shipped package it awaits one. Which call is that, where does the module it calls live in the package, and what makes the workspace's module skip it |
| D47 | lib-package | 3 | `docs/decisions.md` of the package says the `.wasm` is measured by brotli, while Decision 8's budget counts raw bytes. Both are true: name the two different questions the two numbers answer |
| D48 | lib-package | 4 | the smoke's Vite page draws twice: `scene.draw` before `await scene.ready` and once after. What is on the canvas after the first draw that is not after the second — and which two library pieces moved between them |
| D49 | docs-site | 1 | a page names `samples/quick-start/nope.ts`, a file that does not exist. At which line does the build stop, and why does that beat showing an empty code block |
| D50 | docs-site | 2 | the error page shows the message of `SCENE_DYNAMIC`. Which file holds that text, which file of the site reads it, and why does `reference.test.mts` not call the site's own `errorRows()` to get its expected rows |
| D51 | docs-site | 3 | the reader unticks `road()` in the playground. Which code does `createScene` give, which line of `Playground.svelte` catches it, and what is on the canvas afterwards, and why |
| D52 | showcase-page | 1 | `showcase.test.mts` reads `fw_b.shell`'s height from the engine's value block at `CAMERA + ASSETS.length * 2 + at * RECORD + 1`. With 5 assets, which slot number is that, and where does each of the four terms come from |
| D53 | showcase-page | 2 | the reader drags the slider from 120 to 30. Which outputs return to their old values, which do not, and which line of the scene decides that |
| D54 | showcase-page | 3 | `log_1` uses `motion_projectile(10, 0, spring(1.4285714286, 4, t))`. Why does it land with no speed, and what number would break that |
| D55 | landing-page | 1 | a visitor opens `/reference/cli/` on a 400 px phone: which element of `+layout.svelte` shows the four sections, which two rules of `site.css` put it on a second row, and why the sticky bar is not clipped when it wraps |
| D56 | landing-page | 2 | the visitor drags the hero slider once and lets go: which two handlers of the position input set `driving` to false, which block of `frame()` in `Playground.svelte` would move `position` again if they did not, and which function is the only place that sets `driving` back to true |
| D57 | landing-page | 3 | `package.json` pins a newer `@i7r.tech/moveby` and `bun install` runs, but `build-samples` does not: which file still holds the old size, which test turns red, and which comparison in it tells a stale file from a new package |
| D58 | landing-page | 4 | `Curves.svelte` takes a list of ids. Which line decides the five cards of `/showcase/`, and which test turns red if one card shows on both pages? |
| D59 | landing-page | 5 | `log_1` shows `y =` where the ride has `elevationM =`. Which formula stays the same, and which test turns red if someone changes its spring constant in the variant only? |
| D60 | benchmark-page | 1 | a new run raises only `whole.clear.p50` in `benchmark.json` by 0.10 ms. Which two numbers on `/benchmark/` change, which line of `benchmark.ts` computes one of them, and why does `the page shows the snapshot` stay green |
| D61 | benchmark-page | 2 | the GPU histogram's first bin (0.0–0.1 ms) holds 0 frames. How many `<rect class="bar">` does its figure draw against `counts.length`, which line of `FrameHistogram.svelte` decides it, and which assertion counts them |
| D62 | site-analytics | 1 | a visitor has not chosen, and 20 events arrive, then Accept: which 16 reach the transport, in what order, which branch of `capture()` drops the other 4, and what time does each replayed event carry? |
| D63 | site-analytics | 2 | a visitor opens `/`, presses the `/quick-start/` link, then Reject: which two `$pageview` URLs does PostHog get, in what order, and which line of `analytics-core.ts` keeps the first one from carrying the second page's URL? |
| D64 | site-analytics | 3 | the frame loop calls `report()` with the same code in 600 frames in a row: how many `playground_fault` events does PostHog get, and which line of `Playground.svelte` decides it? |
