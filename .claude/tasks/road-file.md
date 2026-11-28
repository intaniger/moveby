# Task: road-file — `road.json`, a developer-friendly road, with both route forms

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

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
    "grid": [8, 8],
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
- Each change list entry runs to the next entry. An entry never copies the one before it. So there is no
  `end`, and no overlap error.
- `lanes`: `count` 1–8 (default 2); `divider` `"dashed"`, `"solid"` or `"double"`; `color` `"#rrggbb"`;
  `dash` `[on, gap]`, default `[3, 9]`, dashed only. Width per lane is `LANE_WIDTH = 3.25` m
  (`base/consts.rs:20`); a count change tapers over `LANE_TAPER_M = 30` m (`base/consts.rs:25`).

**The engine's types today.**

| road.json | engine | file |
|---|---|---|
| a segment | `TrackSegment { length, kind: Straight \| Arc { curvature }, slope, slope_rate }` | `route/track.rs:19-39` |
| `gps` points | polyline text → `(lat, lng)` → local metres → `xz_to_segments` | `route/polyline.rs:86-143, 238` |
| a lane entry | `LaneSpan { start, end, lane_count, divider_pattern, divider_color, dash_on, dash_gap }` | `route/schema.rs:38-58` |
| an `along` entry | two `FieldSpan { start, end, side, sprite, cell_span, … }`, one per side | `layers/field/schema.rs:51-73` |

- The GPS path smooths the vertical profile so that the slope is C¹ and the net rise is kept
  (slope-ramp, "construction A"; `polyline.rs:180-202`).
- **The polyline text is lossy.** Google's codec stores 1e-5° (about 1.1 m). The two committed roads are
  already at that grain, so they convert to numbers with no loss: `n / 1e5` and `(100 n) / 1e7` are the
  same real number, so both divisions give the same `f64`.

**Foundations.** §3: the route is `C(s)`, built by integrating segments; a `turn` is a constant-κ arc,
`κ = turn_rad / length`, positive right (the same sign as `SegmentKind::Arc`). The GPS import keeps the
κ-sign rule of §3's hook. §4: lanes are sample data (`half_width`, divider), as today.

---

## Decision

1. **`road.schema.json`** (JSON Schema draft 2020-12) describes the file. Editors validate against it.
2. **The reader** checks every rule the schema cannot say, with a code each: `ROUTE_FORM` (both forms, or
   neither), `ROUTE_HEIGHT` (heights on some points only), `ROUTE_SHORT` (fewer than 2 GPS points or no
   segment), `CHANGE_ORDER` (a `from` that does not increase, or a first `from` that is not 0),
   `CHANGE_PAST_END` (a `from` past the route's length), `FIELD_TILE` (an unknown tile name),
   `LANE_DASH` (`dash` on a divider that is not dashed).
3. **A new ROUTE section version, 2,** holds a form byte and numbers:
   - form 1, points: per point `lat`, `lng` as `i32` at 1e-7°, and `height` as a signed varint in cm
     (or no heights);
   - form 2, segments: per segment `length` in cm, `turn` in 0.001°, `rise` in cm.
   ROUTE version 1 (the polyline text) still decodes until `resume-on-moveby`.
4. **Segments become `TrackSegment`s directly**: a straight when `turn` = 0, else an arc with
   `κ = turn·π/180 / length`. Their rises go through the same vertical smoothing as GPS heights, so both
   forms look the same on a hill and keep the net rise.
5. **The change lists become spans** the engine already validates (`LaneSpan`, `FieldSpan`). The engine
   rules (L1–L4, E1–E5) still run, as a second check.
6. **The first road files** come from the two committed tracks by a one-time extraction: decode the
   track, write `road.json` in the `gps` form.

---

## Architecture / Design

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **A numeric ROUTE form (chosen)** | a new decoder branch | the file holds what the author wrote; no text codec inside bytes (map §9, Trace B) |
| Encode `gps` as Google polyline text, as today | none | loses precision past 1e-5°; keeps the 12-layer chain the extraction is cutting |
| Segments converted to GPS points by the build | none in the engine | a `turn: 45` becomes an approximation of itself |
| Keep vertical creases in `segments` (literal slopes) | no smoothing code | creases show on a hill (the hills RFC history); the two forms would differ |

### Where the converter lives (G2, decision 44: option (b))

The reader and converter run at build time. Three homes:

| G2 option | What it means here | Cost |
|---|---|---|
| (a) TypeScript in the build | a TS encoder for ROUTE, LANES and FIELD | a second codec beside Rust's, held equal by round-trip tests per section |
| (b) Rust compiled to WASM for the build only | the build calls Rust's `encode` | a tooling build of the engine crate; `serde`-free JSON reading in Rust, or JS reads the JSON and passes structs |
| (c) a Rust CLI | the build writes JSON, a binary encodes it | a native binary in an npm workflow |

---

## Implementation Plan

### Phase 1 — the schema and the reader

1. Write `road.schema.json`. Write the reader and its seven checks in the build: JavaScript reads
   the JSON, and the Rust encoder, compiled to WASM, writes the bytes (G2, decision 44).
2. Tests: the example above, one test per code, and a schema test (each example file validates).
3. **Test gate (objective):** the reader's tests green.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — the segments route in the engine

1. Add ROUTE version 2, form 2 (segments). Build `TrackSegment`s and run the vertical smoothing.
2. Tests: a straight 100 m segment gives a 100 m track; `turn: 90` over `length: 157.08` ends at heading
   π/2 within 1e-4; `rise: 4` over 80 m ends 4 m up within 1e-4; a negative `turn` turns left.
3. **Test gate (objective):** `cargo test` (both flavors) green; `lib-baseline-gate` green with no bless.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:2`.

### Phase 3 — the points route and the change lists

1. Add ROUTE version 2, form 1 (points). Convert lanes and `along` to spans. Write the encoder for the
   three sections.
2. Round-trip tests: `road.json` → sections → `decode` → the expected `EngineConfig` parts.
3. **Test gate (objective):** the round-trip tests green.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:3`.

### Phase 4 — the first road files

1. The extraction writes `home.road.json` and `deployment-service.road.json` from the two tracks.
2. Test `extracted_roads_give_the_same_frames`: rebuild each track with its ROUTE, LANES and FIELD from
   the extracted file and its SCENERY and TEXT from the old track. `lib-baseline-gate` must give the same
   digests, with no bless.
3. **Test gate (objective):** that test green.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:4`.

---

## Requirements

### Functional

- [ ] Both route forms load. A `segments` road needs no map.
- [ ] Every reader error has a code, a JSON path and a message.
- [ ] The two extracted roads give the same frames as today.

### Non-functional

- [ ] No polyline text in any file this RFC writes.
- [ ] The schema validates in VS Code with no plugin (a `$schema` key in the file).

---

## Non-goals

- **The CLI** (`moveby build`). `moveby-build` calls this reader.
- **Joined GPS captures.** A separate join tool, later (decision 45).
- **The atlas image and grid metadata (H2).** `fields.grid` names the grid; the image stays a page option
  (`lib-layer-composer`).
- **Speed zones and stops.** They stay in the apps (decision 1).

---

## Open Questions

*None.* The converter is Rust, compiled to WASM for the build only (G2, decision 44). Joined GPS
captures go through a separate join tool, later (decision 45).

---

## Constraints

- **One signed field** (`feedback_one_signed_field_over_direction_pair.md`): `turn`, positive clockwise.
- **One word per meaning** (`feedback_one_word_per_meaning.md`): `from` everywhere; no `start`/`at`.
- **Fail loud** (Core Principle 3): every reader rule has a code.
- **Build-time input is trusted only after the reader** (`feedback_build_time_input_not_untrusted.md`);
  the engine's own decoder stays adversarial.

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
| Segments and arcs | `packages/wasm-engine/src/route/track.rs:19-39` |
| The GPS importer | `packages/wasm-engine/src/route/polyline.rs:86-143, 238` |
| Lane and field spans | `packages/wasm-engine/src/route/schema.rs:38-58` + `layers/field/schema.rs:51-73`; `base/consts.rs:20` |
| Route as `C(s)`, lanes as samples | `.claude/ENGINE_FOUNDATIONS.md` §3, §4 |
| The track sections | `.claude/tasks/lib-tagged-track.md` |
