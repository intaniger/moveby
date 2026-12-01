# Task: road-file — `road.json`, a developer-friendly road, with both route forms

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Status — latest (2026-12-02)

All 5 phases are built and pass their test gates. The plan is `implemented`. It is on `main`, rebased
onto `a8dcf77` and merged by Tiger's order. It is pushed to `origin/main`. It is not reviewed (T8). Tiger's executive
order deferred every comprehension question: D36 to D40 below.

The two committed roads, as `road.json` files, draw the committed goldens bit for bit, with no bless.
Measured against `a8dcf77`: `.wasm` full 220 697 → 224 561 B, lean 175 120 → 177 909 B, and
`dist-tooling/` is new at 63 122 B. Both page `.d.ts` files are identical to `a8dcf77`'s.
Gate on the merged tree: 780 Rust (260 × 3), 71 wasm, 144 bun, clippy 0, both `tsc`.
`bun run check-types` does not run on this machine: there is no `nightly` toolchain. Its three builds
pass with `nightly-2025-10-27` in its place.

The build differs from the letter of this plan in these places. Tiger can reverse each one at review.

- There is no `LANE_DASH` code. An `along` entry names only the sides that change (Phase 1).
- A segment is at least 0.01 m long: the schema says it, and the ROUTE reader refuses a length that is
  not above 0. The importer divides by the length, so a 0 cm segment gives a blank road.
- `RouteInput` is a type in `route/schema.rs`. Its method `to_segments` is in `route/polyline.rs`, the
  importer. `route/track.rs` imports `schema.rs`, so `to_segments` in `schema.rs` closes a module cycle.
  Module placement is Tiger's decision.
- ROUTE form 1 (points) was built in Phase 2, with its decoder. Phase 3 added its test.
- A lane span cannot end at the route's end with a number. The reader does not know the engine's length,
  and the span is half-open, so the last sample stays at the default width. On a straight, the road then
  narrows over the whole straight. So `validate_lanes` makes a span that reaches the end (to 1 cm) open
  (`end` = ∞), and the records say `Infinity` for "to the route's end". The cost is a tolerance rule in
  the engine. The other option was an optional `end` and a LANES version 2.
- 12 test files changed for the new route input, not 7.
- In the `tooling` flavor, every other `#[wasm_bindgen]` is off (`cfg_attr`), so `encode_track_bytes` is
  the one export. The wasm tests of the page's surface still compile and run there.
- The `tooling` flavor builds with `--target nodejs`, not `bundler`: the build loads it in Node.
- The export gives a whole track file: the format byte, then ROUTE, LANES and FIELD.
- The encoder refuses numbers that do not have the record layout (`WIRE_UNSUPPORTED`).
- A metre value in `road.json` is at most 10 000 km. A larger one wrapped around in the `Int32Array`.
- The schema says "string or null" with `anyOf`. The first form, `nullable`, is an `ajv` keyword. An
  editor rejected a side named `null`.
- The verdict test reads the two real road files as valid, because their names state no verdict.
- `moveby-build` (2026-12-02, decision 82) renamed the export `encode_road_bytes` to
  `encode_track_bytes`, and `encodeRoad` to `encodeTrack`. It also takes the sprite grid and the font.
  The names below are the current ones.

Known limits, not fixed here:

- The encoder does not run the lane and field rules. A fault such as `LANE_TAPER` shows when the track
  is loaded, not at build.
- `CHANGE_PAST_END` accepts a `from` equal to the route's length. A span that starts there fails at load.
- The track decoder does not bound a route's length. This was already true of a polyline.
- The smoothing spreads a rise over the neighbour segments. `[80 m, rise 4] [200 m]` is 2.57 m high at
  80 m, and 4 m high at the end. The net rise is kept. The rise of one segment is not.

## Summary

Tiger decided that the road is a separate file (decision 5), that lanes and fields go in it (decision 6),
that it takes both a `segments` route and a `gps` route (S4, decision 16), and approved its shape: change
lists, named tiles, words in place of numbers, heights on their points, and one signed `turn`, positive
clockwise (decision 11). Today a road exists only inside a `.bin`, as a Google polyline string and an
elevation string, and only the studio can make one. This RFC defines `road.json` with a JSON Schema,
reads and checks it, and converts it into the track's ROUTE, LANES and FIELD sections. It adds a new
ROUTE form that holds points or segments as numbers, not as text codecs. It writes the first road files
from the two committed tracks, and proves that they give the same frames. The cost: a second route path
in the engine (segments), and a converter in Rust, compiled to WASM for the build only (G2, decision 44).
The converter is a third flavor of the crate, `tooling` (decision 79). The reader is TypeScript, in a new
package, `packages/moveby-build/` (decision 78). A validator reads the schema at build (decision 80).
The grid of the field tiles lives in `atlas.json`, not in `road.json` (decision 81).

---

## Context

**The approved shape** (on the Quick Start Artifact; decision 11):

```json
{
  "version": 1,
  "route": {
    "segments": [
      { "length": 120 },
      { "length": 80, "turn": 45, "rise": 4 },
      { "length": 200, "turn": -30 }
    ]
  },
  "lanes": [
    { "from": 0, "count": 2, "divider": "dashed" },
    { "from": 300, "count": 3, "divider": "solid", "color": "#ffffff" }
  ],
  "fields": {
    "tiles": { "grass": 0, "sand": 9 },
    "along": [
      { "from": 0, "left": "grass", "right": "grass" },
      { "from": 250, "left": "sand", "right": "grass" }
    ]
  }
}
```

- `route` holds `segments` (`length` m; `turn` degrees over the segment, positive clockwise; `rise` m) or
  `gps` (`lat`, `lng`, `height`). Not both. `height` is on every point or on none (`ROUTE_HEIGHT`).
- Each change list entry runs to the next entry. The last entry runs to the route's end. So there is no
  `end` key, and no overlap error.
- A lane entry with the defaults alone (`count` 2, `dashed`, white, `[3, 9]`) closes the lane spans there.
  It writes no span, so the road is the default from its `from` on.
- `lanes`: `count` 1–8 (default 2); `divider` `"dashed"`, `"solid"` or `"double"`; `color` `"#rrggbb"`;
  `dash` `[on, gap]`, default `[3, 9]`. The engine carries `dash` on every divider and draws it on a
  dashed one only. Width per lane is `LANE_WIDTH = 3.25` m (`base/consts.rs:26`); a count change tapers
  over `LANE_TAPER_M = 30` m (`base/consts.rs:31`).
- `fields` names its tiles only. `atlas.json` holds the grid of the field tiles (decisions 46, 81).
- An `along` entry names the sides that change. A side the entry does not name keeps its span. A side
  named `null` has no field from `from` on. A named side's span runs to the next entry that names that
  side, or to the route's end.

**The engine's types today.**

| road.json | engine | file |
|---|---|---|
| a segment | `TrackSegment { length, kind: Straight \| Arc { curvature }, slope, slope_rate }` | `route/track.rs:20-41` |
| `gps` points | polyline text → `(lat, lng)` → local metres → `xz_to_segments` | `route/polyline.rs:51-133, 163-241, 259` |
| a lane entry | `LaneSpan { start, end, lane_count, divider_pattern, divider_color, dash_on, dash_gap }` | `route/schema.rs:38-58` |
| an `along` entry | one `FieldSpan { start, end, side, sprite, cell_span, … }` per named side | `layers/field/schema.rs:51-73` |

- The GPS path smooths the vertical profile so that the slope is C¹ and the net rise is kept
  (slope-ramp, "construction A"; `polyline.rs:199-226`).
- **The polyline text is lossy.** Google's codec stores 1e-5° (about 1.1 m). The two committed roads are
  already at that grain. The polyline decoder gives `n as f64 * 1e-5`. For a coordinate on that grain,
  the ROUTE reader does the same arithmetic (`route/wire.rs`, `e7_to_degrees`), so the two forms give
  the same `f64`. The heights follow the same rule at the decimetre (`cm_to_metres`).

**Foundations.** §3: the route is `C(s)`, built by integrating segments; a `turn` is a constant-κ arc,
`κ = turn_rad / length`, positive right (the same sign as `SegmentKind::Arc`). The GPS import keeps the
κ-sign rule of §3's hook. §4: lanes are sample data (`half_width`, divider), as today.

---

## Decision

1. **`road.schema.json`** (JSON Schema draft 2020-12) describes the file. It lives at
   `packages/moveby-build/road.schema.json`. Editors validate against it.
2. **The reader is TypeScript** (decision 78): `packages/moveby-build/src/road.ts`, one function,
   `readRoad`. It checks every rule the schema cannot say, with a code each: `ROUTE_FORM` (both forms, or
   neither), `ROUTE_HEIGHT` (heights on some points only), `ROUTE_SHORT` (fewer than 2 GPS points or no
   segment), `CHANGE_ORDER` (a `from` that does not increase, or a first `from` that is not 0),
   `CHANGE_PAST_END` (a `from` past the route's length), `FIELD_TILE` (an unknown tile name).
   **A validator reads the schema first** (decision 80): `ajv`, draft 2020-12. The schema is the one
   home of the rules of shape. A schema fault gets the code `ROAD_SCHEMA`, with the path that the
   validator gives. The schema admits no unknown key. It admits the key `$schema`.
   `readRoad` gives the route as an `Int32Array` (`[form, flags, …records]`: form 1 points, form 2
   segments) and the route's length. `dash` on a solid or double divider is not a fault.
3. **A new ROUTE section version, 2,** holds a form byte and numbers:
   - form 1, points: per point `lat`, `lng` as `i32` at 1e-7°, and `height` as a signed varint in cm
     (or no heights);
   - form 2, segments: per segment `length` in cm, `turn` in 0.001°, `rise` in cm.
   ROUTE version 1 (the polyline text) still decodes until `resume-on-moveby`.
4. **The route input of `EngineConfig` is one enum with three forms** (Architecture, option B):
   `Polyline`, `Points`, `Segments`. One method, `to_segments`, gives the `TrackSegment`s of each form.
   A segment with `turn` = 0 gives a straight. Another `turn` gives an arc with
   `κ = turn·π/180 / length`. The rises go through the same vertical smoothing as GPS heights, so both
   forms look the same on a hill and keep the net rise.
5. **The change lists become spans** the engine already validates (`LaneSpan`, `FieldSpan`). The engine
   rules (L1–L6, E1–E6) still run, as a second check.
6. **The first road files** come from the two committed tracks by a one-time extraction: decode the
   track, write `road.json` in the `gps` form.
7. **The tooling build** (decision 79; Foundations §6 hook). A third cargo feature, `tooling`, holds one
   `#[wasm_bindgen]` export, `encode_track_bytes`. The export gives the ROUTE, LANES and FIELD sections as
   bytes. It is `#[cfg(feature = "tooling")]`. The page's `.wasm` is the lean flavor, built with
   `--no-default-features`. The export does not exist there (Q17; `lib-package` Decision 2).
8. **The export takes plain numbers in typed arrays, one record layout per section**
   (Architecture, option D). JavaScript validates. Rust encodes. No JSON text crosses the boundary.
9. **The grid of the field tiles lives in `atlas.json`** (decisions 46, 81). `road.json` has no
   `fields.grid`. `encode_track_bytes` takes the grid as four numbers: `cols`, `rows`, `px_width`,
   `px_height` (`AtlasGrid`, `base/atlas.rs:14-19`). `moveby-build` (decision 82) gave the export its
   current name, and two more arguments: the sprite grid and the font.

---

## Architecture / Design

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **A numeric ROUTE form (chosen)** | a new decoder branch | the file holds what the author wrote; no text codec inside bytes (map §9, Trace B) |
| Encode `gps` as Google polyline text, as today | none | loses precision past 1e-5°; keeps the 12-layer chain the extraction is cutting |
| Segments converted to GPS points by the build | none in the engine | a `turn: 45` becomes an approximation of itself |
| Keep vertical creases in `segments` (literal slopes) | no smoothing code | creases show on a hill (the hills RFC history); the two forms would differ |

### The build-time path (decisions 44, 78 and 79)

```
 road.json ──► readRoad (TypeScript) ──► numbers in typed arrays ──► encode_track_bytes (Rust, tooling build)
               packages/moveby-build/      schema (ajv), then 6 codes   packages/wasm-engine/, feature `tooling`
                                                                              │
                                                              ROUTE v2 · LANES · FIELD, as bytes
                                                                              ▼
                                                    a track, with SCENERY and TEXT from other RFCs
```

The reader and the encoder run at build time, in Node. Neither ships in the page.

| Part | Home | Build |
|---|---|---|
| `road.schema.json` | `packages/moveby-build/road.schema.json` | none |
| `readRoad` | `packages/moveby-build/src/road.ts` | none |
| the validator (`ajv`, decision 80) | `packages/moveby-build/src/road.ts` | none. A dependency of that package only |
| `encode_track_bytes` | `packages/wasm-engine/src/config_wire.rs` | `tooling` → `dist-tooling/` |

The crate has three builds after this RFC:

| Build | Script (`packages/wasm-engine/package.json`) | Features | Holds |
|---|---|---|---|
| `dist/` | `build:stable:full` | default (`studio`) | the authoring surface: `Engine::new(JsValue)`, `encode_config_bytes` |
| `dist-core/` | `build:stable:core` | `--no-default-features` | the page's `.wasm`: `from_config_bytes`, render |
| `dist-tooling/` | `build:stable:tooling` | `--no-default-features --features tooling` | `encode_track_bytes` only |

### Options considered — the route input

`EngineConfig` holds the route as two strings today (`contract.rs:18-19`). A numeric route needs another
input.

| Option | Cost | Verdict |
|---|---|---|
| **B. One enum, `RouteInput`, with three forms (chosen)** | `EngineConfig` changes shape. 16 test literals in 7 files change with it. `decode.rs` changes one site. `engine.rs` changes `from_parts` and its two callers. | one route input. A track with no route, or with two routes, cannot be written |
| C. A second, optional field beside `polyline` | no test literal changes | two route inputs in one struct. "Both set" and "neither set" can be written. `from_parts` must pick one |

### Options considered — the arguments of `encode_track_bytes`

| Option | Cost | Verdict |
|---|---|---|
| **D. Typed arrays, one record layout per section (chosen)** | the field order of each record is a contract. One round-trip test per section pins it. | no key name in Rust. No JSON text crosses the boundary |
| E. One `JsValue` object per section | Rust reads each key with `js-sys`, as `decode.rs` does. The key names live in two languages. | a second reader of the same keys |
| F. A builder class with typed setters (the `Rows` precedent, decision 76) | one method per field of three sections. Its gain is a typed signature. | Q44 chose it for the page, where the signature is public. One TypeScript file calls this export. The round-trip test pins the order |

### Options considered — the rules of shape

| Option | Cost | Verdict |
|---|---|---|
| **G. A validator reads the schema at build, `ajv` (chosen, decision 80)** | one dependency in the build-time package. One step maps a validator error to a code, a path and a message | the schema is the one home of the rules of shape |
| H. The reader checks each rule of shape by hand | no dependency | each rule has two statements, the schema and the TypeScript. A drift test must list each rule. A rule that the test does not list drifts in silence |

---

## Implementation Plan

**Before Phase 1:** record the base (`CLAUDE.md` §10). The counts of `bun run test`. The digests of
`dist/wasm_engine.d.ts` and `dist-core/wasm_engine.d.ts` after `bun run build:stable`.

### Phase 1 — the package, the schema and the reader

1. Make the package `packages/moveby-build/` (`@repo/moveby-build`, private): `package.json`,
   `tsconfig.json` (the flags of `packages/engine-binding/tsconfig.json`), `road.schema.json`,
   `src/road.ts` (`readRoad`) and `tests/road.test.mts`. The example files are in `tests/fixtures/road/`.
   A name states its verdict: `valid.<name>.road.json`, or `invalid.<CODE>.<name>.road.json`.
   The package depends on `ajv` (decision 80), so `bun.lock` changes. `readRoad` runs in two steps.
   First the validator reads the schema and gives `ROAD_SCHEMA`. Then the 6 checks give their codes.
   The root script `check-types` adds `tsc --noEmit -p packages/moveby-build`.
2. Tests: the approved example reads. One test per code. Two tests for `ROAD_SCHEMA`: a wrong type, and
   an unknown key. One schema test: each example file gets the verdict that its name says. One valid
   example file has a `$schema` key. Each test reads its input from the example files, so a test and its
   input have one home.
3. **Test gate (objective):** at the repository root, `bun test packages/moveby-build/tests/road.test.mts`
   is green, with these tests: `the approved example reads`, `the gps form reads: a height on every point`,
   `the gps form reads: no height`, `ROUTE_FORM: both forms`,
   `ROUTE_FORM: neither form`, `ROUTE_HEIGHT: a height on some points only`, `ROUTE_SHORT: one gps point`,
   `ROUTE_SHORT: no segment`, `CHANGE_ORDER: a from that does not increase`,
   `CHANGE_ORDER: a first from that is not 0`, `CHANGE_PAST_END`, `FIELD_TILE`,
   `ROAD_SCHEMA: a wrong type`, `ROAD_SCHEMA: an unknown key`,
   `each example file gets its verdict`. `tsc --noEmit -p packages/moveby-build` is green.
   `bun run test` at the root is green. The Rust counts are the counts of the base.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — the route enum and the segments form, in the engine

1. `route/schema.rs`: `RouteInput` with the forms `Polyline { encoded, elevation }`, `Points` and
   `Segments`, and the method `to_segments`. `contract.rs`: `EngineConfig.route` replaces `polyline` and
   `elevation`. `engine.rs`: `from_parts` takes the route input and calls `to_segments`. `decode.rs`: its
   two lines build `RouteInput::Polyline`. `config_wire.rs` and `route/wire.rs`: the ROUTE section reads
   version 1 and version 2. `write_route` writes version 1 for `Polyline` and version 2 for the two other
   forms. `route/polyline.rs`: the slope smoothing (`polyline.rs:199-226`) becomes one function,
   `smooth_slopes`. The GPS path and the segments path call it. The 16 test literals change.
   `CLAUDE.md` §10: the surface `caller` gains `contract.rs`.
2. Tests, in a new file `tests/road_route_test.rs`: `segments_straight_100m_gives_a_100m_track`,
   `segments_turn_90_over_157_08m_ends_at_heading_pi_over_2`, `segments_rise_4_over_80m_ends_4m_up`,
   `segments_negative_turn_turns_left`. In `tests/config_wire_test.rs`: `route_v2_segments_round_trip`.
3. **Test gate (objective):** in `packages/wasm-engine/`, `cargo test` and `cargo test --no-default-features`
   are green. `cargo clippy` and `cargo clippy --no-default-features` show no new warning.
   `cargo test --test baseline_test` is green with no bless: `BASELINE_BLESS` is not set, and `git status`
   shows no change under `tests/fixtures/baseline/`. After `bun run build:stable`, `dist/wasm_engine.d.ts`
   and `dist-core/wasm_engine.d.ts` are identical to the base.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:2`.

### Phase 3 — the points form and the change lists

1. `RouteInput::Points` decodes from ROUTE version 2, form 1. Its points take the path of a decoded
   polyline: `(lat, lng)` → local metres → `xz_to_segments`. `src/road.ts` gives the numbers of the change
   lists. `laneRecords`: 9 numbers per entry (`start`, `end`, `lane_count`, `divider`, `r`, `g`, `b`,
   `dash_on`, `dash_gap`). `fieldRecords`: 4 numbers per `along` entry and side (`start`, `end`, `side`,
   `tile`). The last span of a list runs to the route's end: its record's `end` is `Infinity`, and the
   encoder puts the end in. The engine rules still run on the decoded spans.
2. Tests. Rust, in `tests/road_route_test.rs`: `points_route_gives_the_segments_of_the_same_polyline`.
   In `tests/lanes_test.rs`: `a_lane_span_that_ends_at_the_routes_end_covers_the_last_sample`.
   Bun, in `tests/road.test.mts`: `each_lane_entry_becomes_a_span_record`,
   `each_along_entry_becomes_two_field_records`.
3. **Test gate (objective):** in `packages/wasm-engine/`, `cargo test` and `cargo test --no-default-features`
   are green, and `cargo test --test baseline_test` is green with no bless (as in Phase 2). At the root,
   `bun test packages/moveby-build/tests/road.test.mts` and `tsc --noEmit -p packages/moveby-build` are
   green.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:3`.

### Phase 4 — the tooling build and the encoder

1. The flavor. `packages/wasm-engine/Cargo.toml`: the feature `tooling = []`.
   `packages/wasm-engine/package.json`: the export `./tooling`, the scripts `build:tooling` and
   `build:stable:tooling`, a third leg in `test` and in `test:wasm`, and `build:stable` calls the new
   script. The root `check-types` builds the tooling flavor before it checks `packages/moveby-build`.
   `CLAUDE.md` §10: the test table gains the tooling leg.
2. The export. `config_wire.rs`: `encode_track_bytes`, under `#[cfg(feature = "tooling")]`. Its arguments
   are typed arrays: the route (`Int32Array`), `laneRecords` (`Float32Array`), `fieldRecords`
   (`Float32Array`) and the field grid as four numbers: `cols`, `rows`, `px_width`, `px_height`
   (`AtlasGrid`, `base/atlas.rs:14-19`). It builds the three sections and calls the
   section writers. It does not call `decode.rs`. `src/encode.ts` loads `@repo/wasm-engine/tooling` and
   calls the export.
3. Tests. Native, in `tests/config_wire_test.rs`: `road_sections_round_trip` and
   `road_example_bytes_are_the_committed_fixture` (the file `tests/fixtures/road/example.road.bin`). The
   wasm boundary, in a new file `tests/road_tooling_wasm_test.rs` (`feature = "tooling"`, wasm32):
   `encode_track_bytes_gives_the_committed_bytes`. The lean gate, `tests/core_flavor_wasm_test.rs`: its
   `cfg` also requires `not(feature = "tooling")`. Bun, in `tests/road-encode.test.mts`:
   `road_json_gives_the_committed_bytes` (it reads `tests/fixtures/road/valid.example.road.json`).
4. **Test gate (objective):** in `packages/wasm-engine/`, `cargo test --no-default-features --features tooling`
   is green, `cargo clippy --no-default-features --features tooling` shows no new warning,
   `bun run test:wasm` is green on three legs, and `bun run build:stable` is green.
   `dist/wasm_engine.d.ts` and `dist-core/wasm_engine.d.ts` are identical to the base.
   `dist-tooling/wasm_engine.d.ts` is new, and `encode_track_bytes` is its one moveby export. At the root,
   `bun run test` is green, and
   `bun run --cwd packages/wasm-engine build:stable:tooling && bun test packages/moveby-build/tests`
   is green.
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:4`.

### Phase 5 — the first road files

1. The extraction, in Rust: `tests/road_extract.rs`, `write_extracted_roads`, runs only with
   `ROAD_EXTRACT=1`. It decodes `tests/fixtures/home.bin` and `tests/fixtures/track.bin`, and it writes
   `packages/moveby-build/tests/fixtures/road/home.road.json` and `deployment-service.road.json` in the
   `gps` form. The two files are committed.
2. The rebuild, in bun: `tests/extracted-roads.test.mts`, `extracted_road_bytes_match_the_committed_fixtures`.
   It reads each `.road.json`, encodes it, and compares the bytes with
   `packages/wasm-engine/tests/fixtures/road/home.road.bin` and `track.road.bin` (ROUTE, LANES, FIELD).
   `ROAD_FIXTURES=1` rewrites the two files. The grid of each ride is a literal in the test. It is the
   grid of the old `.bin`.
3. `tests/baseline_test.rs`: `extracted_roads_give_the_same_frames`. For each ride, the route, the lanes
   and the fields come from the `.road.bin`. SCENERY and TEXT come from the old `.bin`. `replay` gives the
   lines of the committed goldens.
4. **Test gate (objective):** in `packages/wasm-engine/`,
   `cargo test --test baseline_test extracted_roads_give_the_same_frames` is green, in both flavors.
   `BASELINE_BLESS` is not set. `git status` shows no change under `tests/fixtures/baseline/`. At the
   root, `bun run --cwd packages/wasm-engine build:stable:tooling && bun test packages/moveby-build/tests/extracted-roads.test.mts`
   is green.
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:5`.

---

## Comprehension questions (deferred)

- **D36, Phase 1.** A file whose `route.segments` is `[]` and whose `lanes` is `[{from: 50}]`: which
  of `ROUTE_SHORT` and `CHANGE_ORDER` does `readRoad` throw, and which call order in `readRoad`
  decides it?
- **D37, Phase 2.** `segments: [{length: 80, rise: 4}, {length: 200}]`: in `smooth_slopes`, which two
  tangents does the first segment ramp between, and which heights does the second of them read?
- **D38, Phase 3.** A lane span with `end` 199.98 on a 200 m straight: which comparison in
  `validate_lanes` decides whether it opens, and at `s` = 200 which branch of `lane_half_width` sets
  the width?
- **D39, Phase 4.** `encodeTrack` gets a road whose last lane record and last field record end at
  `Infinity`: which function replaces each one, and with what?
- **D40, Phase 5.** `deployment-service.road.json` ends its `lanes` with `{from: 2326}`: which line of
  `laneRecords` handles that entry, and what does the span before it get as its `end`?

---

## Requirements

### Functional

- [x] Both route forms load. A `segments` road needs no map.
- [x] Every reader error has a code, a JSON path and a message.
- [x] The two extracted roads give the same frames as today.

### Non-functional

- [x] No polyline text in any file this RFC writes.
- [ ] The schema validates in VS Code with no plugin (a `$schema` key in the file).
- [x] `encode_track_bytes` is absent from `dist-core/wasm_engine.d.ts` and from `dist/wasm_engine.d.ts`.
- [x] `ajv` is a dependency of `packages/moveby-build/package.json` only.
- [x] `road.schema.json` has no `fields.grid`.

---

## Non-goals

- **The CLI** (`moveby build`). `moveby-build` calls this reader.
- **Joined GPS captures.** A separate join tool, later (decision 45).
- **The atlas image and `atlas.json`.** The grid of the field tiles comes from `atlas.json` (decisions
  46, 81). This RFC takes the grid as four numbers. It does not read `atlas.json`. `moveby-build` reads
  it (row 11). The image stays a page option (`lib-layer-composer`).
- **Speed zones and stops.** They stay in the apps (decision 1).

---

## Open Questions

*None.* Decisions 44, 45, 78, 79, 80 and 81 close the forks: the converter, the joined captures, the home
of the reader, the tooling flavor, the validator and the grid of the field tiles.

---

## Constraints

- **One signed field** (`feedback_one_signed_field_over_direction_pair.md`): `turn`, positive clockwise.
- **One word per meaning** (`feedback_one_word_per_meaning.md`): `from` everywhere; no `start`/`at`.
- **Fail loud** (Core Principle 3): every reader rule has a code.
- **Build-time input is trusted only after the reader** (`feedback_build_time_input_not_untrusted.md`);
  the engine's own decoder stays adversarial.
- **A tooling export never ships in the page's `.wasm`** (Q17; `lib-package.md` Decision 2; the
  Foundations §6 hook). `encode_track_bytes` is `#[cfg(feature = "tooling")]`.
- **The validator is a dependency of the build-time package only** (decision 80). It is not a dependency
  of `wasm-engine` or of `engine-binding`.

---

## Sub-tasks

**ST1 — a `turn` and its arc.** `turn: 90`, `length: 157.08` → `κ = (π/2) / 157.08 = 0.0100000` (R =
100 m). The heading grows by `κ·length = π/2`. A positive κ is a right turn (`route/track.rs:21`), so the road
bends toward +X from a +Z start.

---

## References

| Topic | File / URL |
|-------|-----------|
| Decisions 5, 6, 11, 16 | `docs/engine-library/10-decisions.md` |
| The approved shape | Quick Start Artifact `1GKLHpb2MbTAhM1k2bNZGk`, "Writing a road file" |
| Segments and arcs | `packages/wasm-engine/src/route/track.rs:20-41` |
| The GPS importer | `packages/wasm-engine/src/route/polyline.rs:51-133, 163-241, 259` |
| Lane and field spans | `packages/wasm-engine/src/route/schema.rs:38-58` + `layers/field/schema.rs:51-73`; `base/consts.rs:26` |
| Route as `C(s)`, lanes as samples | `.claude/ENGINE_FOUNDATIONS.md` §3, §4 |
| The track sections | `.claude/tasks/lib-tagged-track.md` |
| Decisions 46, 55 | `docs/engine-library/10-decisions.md` (the field grid and `atlas.json`) |
| Decisions 78, 79 | `docs/engine-library/10-decisions.md` (the reader's home; the tooling flavor) |
| Decisions 80, 81 | `docs/engine-library/10-decisions.md` (the validator; the grid of the field tiles in `atlas.json`) |
| The grid as the engine holds it | `packages/wasm-engine/src/base/atlas.rs:14-19`; `.claude/tasks/moveby-build.md` (H2, `atlas.json`) |
| A tooling export never ships in the page | Q17 (Decision Queue); `.claude/tasks/lib-package.md` Decision 2; `.claude/ENGINE_FOUNDATIONS.md` §6 hook |
| The flavors and the export gate | `packages/wasm-engine/Cargo.toml:14-30`; `packages/wasm-engine/src/lib.rs:53,72`; `packages/wasm-engine/package.json:14-25` |
| The route input today | `packages/wasm-engine/src/contract.rs:17-29`; `engine.rs:174-207, 410-420`; `decode.rs:402-403` |
| The baseline harness | `packages/wasm-engine/tests/baseline_test.rs:1-37` |
