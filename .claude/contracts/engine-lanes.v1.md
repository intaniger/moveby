# Engine Client Contract — Road Lanes: Lane-Spans Input API (v1)

| | |
|---|---|
| **Contract** | `engine-lanes` |
| **Version** | `1.1.0-draft` — **AMENDED 2026-06-22** (`lane-divider-type.md`, additive in place): each `laneSpans` item gains an optional **divider style** — a **`dividerPattern`** enum (`Dashed`/`Solid`/`Double`, default `Dashed`), a **free `#rgb` `dividerColor`** (default white, components `0..1`), and **per-span `dashOn`/`dashGap`** (default `3`/`9` m, `Dashed` only). Every axis absent ⇒ **dashed-white at 3/9, numerically-identical to v1** (guarantee 10). New **L5 `LANE_DASH`** + **L6 `LANE_COLOR`**; the road vertex stride grows **6 → 12** packed into **8 GL attributes** (the WebGL-1 `MAX_VERTEX_ATTRIBS` floor). **Per-boundary / per-lane style reserved** (§9). _Prior — **v1 DRAFT (Tiger reviews)**; binds at **T3 of `adjustable-lanes.md`**, frozen at `approved`._ Declares the optional **`laneSpans`** member of the construction `EngineConfig`: distance ranges with a `laneCount`, resolved to a **per-sample road width** with **smooth C¹ tapers**, plus a **divider at every interior lane boundary** (dashed-white in v1; styleable per-span in v1.1). The lateral/width twin of `engine` elevation (hills `slope` + slope-ramp `slope_rate`). |
| **Role** | What an OpenAPI/Swagger doc is to an HTTP API, this is to the WASM engine — the **client reference** `apps/studio` codes against to declare **lane spans** (the previewable lane editor, RFC P4). |
| **Server analog** | a `wasm.Engine` instance (`packages/wasm-engine`) |
| **Client** | `apps/studio` (the lane-spans editor → `lib/adapter.ts` → `EngineConfig`) |
| **Owner RFC** | `.claude/tasks/adjustable-lanes.md` (§§1–7; **K = 4**: P1 per-sample width + spans + resolver · P2 smooth taper · P3 divider shader spike · P4 studio lane editor). **v1.1 amendment:** `.claude/tasks/lane-divider-type.md` (per-span divider style — pattern / colour / dash). |
| **Depends on** | the **shared `EngineConfig` envelope** (`engine-scenery-field.v1.md` §2/§3.2/§4/§5) — `laneSpans` is a new optional member alongside `fields`/`scenery`/`text`, reusing the **construction-time, immutable, atomic fail-loud** mechanics. Config decoded by the **hand-rolled `decode.rs`** (js-sys, `engineconfig-decoder` `529e462` — **serde is gone**), not serde. |
| **Shared-envelope note** | A fourth contract now describes a member of one `EngineConfig` (`fields` · `scenery` · `text` · **`laneSpans`**). The constructor envelope should eventually factor into an **`engine-construction.v*.md`** all four reference (the field contract's §7 anticipated this). Flagged, not done. |

Engine facts verified against the working tree at HEAD (`f471502` + this branch): the config is decoded by
`EngineConfig::decode` (`decode.rs:306`, js-sys); `TRACK_HALF_WIDTH = 4.0` (`track.rs:16`, the value this
RFC replaces with a per-sample `half_width`); the road emit + the field apron read `edge(sign)`
(`engine.rs:397-400`, `geometry.rs:144`). Re-verify at pickup ([[feedback-renumber-grep-all-refs]]).

---

## 1. Scope

**In scope (v1):** declaring **lane spans** as the optional `laneSpans` member of the construction
config. A lane span is a **distance range** `[start, end)` carrying an integer **`laneCount`** (`1..=8`).
The engine resolves the spans to a **per-sample road half-width** (`laneCount × LANE_WIDTH / 2`,
`LANE_WIDTH = 4.0` held constant), inserts a **smooth C¹ taper** (`LANE_TAPER_M = 30 m` wide, Tiger
2026-06-21) wherever the count changes, and paints a **dashed divider at every *interior* lane boundary**
(`laneCount − 1` per span;
the two road **edges** are never painted). Absent / empty `laneSpans` ⇒ a uniform **2-lane / 8 m** road
with a single centre stripe — **today's road, byte-identical**.

**In scope (v1.1, `lane-divider-type.md`):** each `laneSpans` item carries an optional **divider style** along
three orthogonal axes — a **`dividerPattern`** (`Dashed` = v1, `Solid`, `Double`), a **free `#rgb`
`dividerColor`** (default white), and **per-span `dashOn`/`dashGap`** dash lengths (`Dashed` only). The style is
**per span** (every interior divider in a span shares it); **per-boundary** style is reserved (§9). Every axis
absent ⇒ the v1 dashed-white divider, **numerically-identical** (guarantee 10).

**Authoring is by span, never per-segment.** The client declares *distance ranges* (a span is "from
`s = 0` to `s = 400`, 2 lanes"); the engine maps spans onto the track and **owns the taper** between
adjacent counts. The polyline's GPS-edge segments are an internal detail the client never edits
(Architecture §A). **Lane width is constant** (`LANE_WIDTH`), so width varies only by `laneCount`.

**Out of scope (reserved — §9):** configurable lane width (`LANE_WIDTH` is constant); per-`TrackSegment`
authoring; solid **edge** lines / rumble strips / **per-lane or per-boundary** divider style (v1.1 styles the
interior dividers **per span** — pattern/colour/dash — but the two **edges** are still never painted, and all
dividers in a span share one style); speed-scaled or per-boundary taper length (`LANE_TAPER_M` is one const); a steerable vehicle
/ lateral DOF (the camera stays on the centreline); banking / cross-slope (the cross-section stays
horizontal); per-segment road **texture** (the `roadforge-segments` payload-only half).

---

## 2. Lifecycle — construction-time, immutable (shared with field/scenery/text)

Identical to `engine-scenery-field.v1` §2: built **complete and immutable** from one
`new wasm.Engine(config)`; **no builder, no mutation window**. The **lane-span list is JS-authored** and
passed in the config; at construction WASM **validates it** (`L1`–`L6`, §5 — `L5`/`L6` are the v1.1 style validators), **splits the segment list at
each span (and taper) boundary** so a boundary mid-straight gets its own sample (RFC §B), resolves the
per-sample `half_width` (constant within a span, smoothstep across a taper), and sizes the GL store — all
at `new()`. Construction is **atomic**: any error throws `JsError`, no engine. The road width and divider
geometry are then a **pure function of `(track, laneSpans)`** for the engine's life (guarantee 2).

---

## 3. Operations

Lanes add **no new operation** — they extend the **shared constructor** (`engine-scenery-field.v1` §3.2)
with a `laneSpans` config member, and reuse `track_length()` for span-bound validation. No atlas, no
per-frame call: the width + dividers ride the **existing road pass** (one program, one VBO), so the only
seam change is the road vertex **stride 5 → 6** in v1 (the new `v_half`), grown to **12** in v1.1 by the
divider-style axes (Appendix A).

**Construction order** (extends the shared envelope's; **lanes are the one validator that runs *before*
integration**, because the split rewrites the segment list `integrate_track` consumes — the others need
the post-integration `track_length`):
1. Decode `polyline` (+`elevation`) → `TrackSegment`s; resolve field `null` ends.
2. **`laneSpans` validate + split (L1–L4, + the v1.1 per-span style validators L5/L6), pre-integration:** `track_length = Σ seg.length` (the
   horizontal length, known before integration — the split is length-preserving); validate the spans,
   **split** the segment list at each span/taper boundary, assign per-segment width (constant or a taper
   ramp).
3. `integrate_track` the (split) segments → samples, each carrying `half_width`.
4. Validate `fields` (E1–E4), `scenery` (O1–O6), `text` (T1–T9) against the now-known
   `samples[last].arc_length` — table order, **atomic** (these need the integrated length).
5. Size the road / field / scenery / text GL stores; build complete.

---

## 4. Schemas

```ts
export interface LaneSpan {
  start: number;        // arc-length where the span begins (0 ≤ start < end ≤ track_length)
  end: number;          // arc-length where it ends (exclusive)
  laneCount: number;    // integer 1..=8 — lanes in this span; width = laneCount × LANE_WIDTH (= 4 m)
  // ── v1.1 (lane-divider-type.md) — optional per-span divider style; all absent ⇒ v1 dashed-white (6.10) ──
  dividerPattern?: DividerPattern;          // 0=Dashed (default) · 1=Solid · 2=Double
  dividerColor?: [number, number, number];  // RGB 0..1 — default [1,1,1] white; applies to EVERY pattern
  dashOn?: number;                          // metres painted (default 3) — Dashed only, else ignored
  dashGap?: number;                         // metres gap    (default 9) — Dashed only, else ignored
}
export enum DividerPattern { Dashed = 0, Solid = 1, Double = 2 }  // v1.1 — the band SHAPE (numeric, across the seam)
// EngineConfig (shared) gains one optional member:
export interface EngineConfig {
  polyline: string;
  elevation?: string | null;
  fields?: FieldSpan[];
  scenery?: SceneryConfig;
  text?: TextConfig;
  laneSpans?: LaneSpan[];   // absent / [] ⇒ uniform 2-lane / 8 m road (byte-identical baseline, 6.1)
}
```

```rust
// contract.rs — a PLAIN struct (no serde; decoded by the hand-rolled decode.rs, engineconfig-decoder)
pub struct LaneSpan {
    pub start: f32, pub end: f32, pub lane_count: u32,
    // v1.1 (lane-divider-type.md) — optional divider style, resolved per-sample onto TrackPoint:
    pub divider_pattern: DividerPattern,   // absent ⇒ Dashed
    pub divider_color:   [f32; 3],         // absent ⇒ [1.0, 1.0, 1.0] white
    pub dash_on:         f32,              // absent ⇒ DASH_ON_LENGTH  (3.0)
    pub dash_gap:        f32,              // absent ⇒ DASH_GAP_LENGTH (9.0)
}
#[wasm_bindgen] pub enum DividerPattern { Dashed, Solid, Double }  // v1.1 — the Side twin (numeric + TryFrom<u8>)
// EngineConfig gains:  pub lane_spans: Vec<LaneSpan>   (decode.rs: opt_array + decode_each, the `fields` twin)

// decode.rs — LaneSpan::decode (mirrors FieldSpan::decode):
//   start:     req_f32(v, "start")
//   end:       req_f32(v, "end")
//   lane_count: req_u32(v, "laneCount")   // int_in_range rejects non-integer / negative; L1 bounds the 1..=8
//   v1.1 — each OPTIONAL (the rotationDeg opt-with-default precedent, NOT req_*):
//   divider_pattern: opt enum via TryFrom<u8>, absent ⇒ Dashed   ·   divider_color: opt [f32;3], absent ⇒ white
//   dash_on / dash_gap: opt_f32, absent ⇒ DASH_ON_LENGTH / DASH_GAP_LENGTH   (L5 LANE_DASH validates > 0 finite)
```

**Gaps between spans default to 2 lanes.** A span list need not tile the track; any arc-length not
covered by a span is the **default `laneCount = 2`** (`LANE_WIDTH`-per-lane = today's width). A taper is
inserted at every count change, including span↔default-gap transitions.

**Constant lane width.** Width is `laneCount × LANE_WIDTH` (`LANE_WIDTH = 4.0` m); the half-width the
engine carries per sample is `laneCount × LANE_WIDTH / 2` (= `4.0` at `laneCount = 2`, today's
`TRACK_HALF_WIDTH`). `LANE_WIDTH` is **not** a config field (reserved, §9).

---

## 5. Errors (fail-loud — Core Principle 3)

Every error **throws `JsError` at `new Engine(...)`**, atomic, never deferred. **Structural** (a
non-number `start`, a non-integer `laneCount`, a missing key) is caught by `decode.rs` first (the key as
the message). **Domain (L1–L6)** in span order, via a `LaneError::code()` short **stable** code (no
`format!` prose in the `.wasm` — the WASM-seam rule, [[feedback-wasm-seam-error-codes]]; `apps/studio`
translates it, like `SCENERY_ROTATION`):

| # | condition | code |
|---|---|---|
| L1 | `laneCount` ∉ `1..=8` (0 = no road; > 8 = absurd, Tiger 2026-06-21) | `LANE_COUNT` |
| L2 | `start < 0`, `end > track_length()`, `start ≥ end`, or any non-finite | `LANE_BOUNDS` |
| L3 | two spans overlap (after sort by `start`) | `LANE_OVERLAP` |
| L4 | two count-change boundaries closer than `LANE_TAPER_M` (their tapers would collide) | `LANE_TAPER` |
| L5 | `dashOn`/`dashGap` present and ≤ 0 or non-finite (**v1.1**; `Dashed` only — ignored on Solid/Double) | `LANE_DASH` |
| L6 | a `dividerColor` component non-finite or ∉ `[0,1]` (**v1.1**) | `LANE_COLOR` |

All six are **build-time-author programming errors** (the config is machine-generated by the studio
adapter — [[feedback-build-time-input-not-untrusted]]): caught loud, no runtime recovery, no
empty/garbled buffer. (L5/L6 are the **v1.1** divider-style validators.) A span list is **not** required to tile the track (gaps default to 2 lanes, §4), so
a gap is **not** an error.

---

## 6. Behavioural guarantees

1. **Identical baseline.** `laneSpans` absent / `[]` ⇒ the road is uniform `half_width = LANE_WIDTH = 4.0`
   everywhere, no split, no taper ⇒ the default road **renders identically to today**: geometry
   **byte-for-byte** through the width phases (RFC P1–P2, stride unchanged), then **position-identical**
   once the divider attributes bump the road stride 5→6 (RFC P3 — the projected `ndc_x/y` are unchanged;
   only the buffer's attribute set differs). The lone divider at `L = 0` is the current centre stripe
   (numerically identical — guarantee 7).
2. **Determinism + immutability** (Core Principle 13). Road width + divider placement are a pure function
   of `(track, laneSpans)`, fixed at construction (no mutation path) — `cargo test`-able behind the
   `&self` emit seam (which tests the *riskier* projection/divider geometry, not span arithmetic).
3. **Constant-lane-width resolution.** Within a span, `half_width = laneCount × LANE_WIDTH / 2`; the road
   edge is `C(s) ± right(s) · half_width` (Foundations §3). Lane width is invariant; only `laneCount`
   moves the edge.
4. **Smooth C¹ taper, tessellated in the data** (Foundations §5, the slope-ramp twin). Where `laneCount`
   changes, `half_width` smoothsteps `h0 → h1` over `LANE_TAPER_M` — a **C¹ edge** (no corners). The
   taper sub-segment is **tessellated by the producer** (the `slope_rate`-on-a-straight machinery), never
   the renderer; a constant-width straight keeps the merge (one quad). No hard width steps.
5. **Interior dashed dividers; edges unpainted.** Each span paints `laneCount − 1` interior lane-boundary
   dividers (at `L = −half_width + k·LANE_WIDTH`, `k = 1..laneCount−1`) with the **existing dash pattern**
   (`DASH_ON_LENGTH`/`DASH_GAP_LENGTH`, surface-length ruler); the two road **edges** (`k = 0`,
   `k = laneCount`) are never painted. Through a taper the divider set **migrates** as `half_width`
   varies (a lane visibly added / dropped).
6. **Perspective-correct, kink-free markings** (Foundations §2, the gated P3 spike). The divider isoline
   is the **perspective-correct world-lateral** recovery `lat = v_lateralScaled / v_scale` (the proven
   dash `s`-recovery form — **not** the rejected un-divided `sign·scale`; the divide is the distinction,
   [[feedback-dash-stripe-projection]]/[[feedback-quad-diagonal-artifact]]), so the `L = 0` isoline is
   **straight across the triangle seam** (no `<`/`>` kink). Proven numerically, not asserted (RFC P3
   FACT gate); fallback = the `offset / v_scale` NDC form (curve-foreshortened, exact on a straight).
7. **Markings numerically-identical at baseline.** Because the divider **mechanism** changes (centre-
   relative `offset` → world-lateral `lat` + per-vertex `v_half`), the default's single stripe is
   **numerically**, not byte, identical to today's — proven by the P3 FACT gate against the emitted
   vertices (a byte diff is wrong here, the buffer changed).
8. **The field follows the edge.** The grass apron re-emits the road edge (`geometry.rs`), which now
   reads the per-sample `half_width`, so the ground **butts the real road edge through a taper** — no
   road/field gap (a correctness requirement, guarantee, not a nicety).
9. **Depth / occlusion inherited** (Foundations §9). Dividers are road-surface fragments — they ride the
   road's own depth-written pass (`w = 1`, `depthNdc(a_scale)`); no new depth behaviour. A wider road
   occludes exactly as the road does.
10. **Per-span divider style — additive, numerically-identical baseline** (v1.1, `lane-divider-type.md`).
   Each span carries an optional **pattern** (`Dashed`/`Solid`/`Double`), a free **`#rgb` colour** (default
   white), and **`dashOn`/`dashGap`** (default 3/9, `Dashed` only) — resolved **per-sample** onto `TrackPoint`
   (the `assign_lane_widths` twin `assign_lane_types`, covering-span lookup) and selected **branchlessly** in
   the road fragment (`step`/`mix`, no `if`/`else`; Foundations §7). Every axis absent ⇒ the v1 dashed-white
   divider, **numerically-identical** (not byte — the road stride grows 6→12, so the proof is a FACT gate
   against emitted vertices, like guarantee 7). Style is **constant within a span** (the split plants a vertex
   at every boundary ⇒ a per-vertex code never interpolates to a phantom style); **colour applies to every
   pattern**, dash only to `Dashed`. **Per-boundary / per-lane style is reserved** (§9 / the GLSL-ES-1.00
   dynamic-index wall).

---

## 7. Reference client — the `apps/studio` call site

Lane spans are authored in the studio's lane editor (RFC P4), threaded into the shared `EngineConfig` by
`lib/adapter.ts` (the `fields` precedent) and previewed live:

```ts
// lib/adapter.ts — EngineConfig gains laneSpans; roadProjectToEngineConfig forwards it:
export type EngineConfig = {
  polyline: string;
  elevation?: string;
  scenery?: SceneryOut;
  text?: { font: GlyphTable; labels: RoadLabelOut[] };
  laneSpans?: LaneSpan[];                     // absent ⇒ uniform 2-lane road (6.1)
};

// A two-then-three-lane road with the taper auto-inserted at 400..430:
const config = {
  polyline:  encodeComposite(clips).polyline,
  laneSpans: [
    { start: 0,   end: 400, laneCount: 2 },   // 8 m, 1 centre divider
    { start: 430, end: 900, laneCount: 3 },   // 12 m, 2 dividers — taper auto @ 400→430 (L4 guards collisions)
  ],
};

let engine;
try {
  engine = new wasm.Engine(config);
} catch (e) {
  // fail-loud: a bad span (LANE_COUNT / LANE_BOUNDS / LANE_OVERLAP / LANE_TAPER / LANE_DASH / LANE_COLOR) never starts the loop.
  // apps/studio translates the short code to a UI banner (the errors.ts SCENERY_ROTATION pattern).
  console.error("Failed to build engine / lanes:", e);
  return;
}
```

The Preview rebuilds the immutable engine per edit (and `seek`s back to the playhead, the studio idiom);
no per-frame lane call — the width + dividers are baked into the road pass at construction.

---

## Appendix A. Renderer-facing surface (informative — RFC P1–P3, not the client contract)

Non-normative; internal, not client-facing. The resolved width is carried per sample; the divider is a
road-pass shader change.

**As built (the `(b'')` realization).** Width is a **per-sample `TrackPoint.half_width`** — `TrackSegment`
is **unchanged** (no `half_width`/`half_width_rate` field, no `WidthProfile` enum). The split plants the
dots; a post-pass assigns the smooth profile. Observably identical to the `WidthProfile`-on-segment sketch
this appendix first drafted, at far lower churn (no `TrackSegment` literal touched).

```rust
// track.rs — width is a PER-SAMPLE field; edge() reads it (no param); the apron + horizon_ndc_y inherit it.
struct TrackPoint { /* … */ half_width: f32 }            // edge(sign) reads self.half_width

// engine.rs from_parts — lanes resolve BEFORE integrate_track (the one validator that rewrites segments):
fn validate_lanes(spans, sum_seg_length) -> Result<Vec<LaneSpan>, LaneError>;  // L1–L6 (+v1.1 style) + sort (track.rs)
fn lane_breakpoints(spans, track_length) -> Vec<f32>;              // arc-lengths a dot must land on (taper fine-grid)
fn split_segments_at(segments, breakpoints) -> Vec<TrackSegment>; // plant a dot per boundary (length-preserving slope carry)
fn assign_lane_widths(samples, spans, track_length);              // overwrite half_width: step + centered LANE_TAPER_M smoothstep
//   length = Σ seg.length (pre-integration; the split is length-preserving, so it equals track_length).
//   The C¹ taper + tessellation come from lane_breakpoints (fine-grid dots) + assign_lane_widths (the smooth
//   profile) — NOT a per-segment WidthProfile enum. integrate_track is untouched (it never sees a LaneSpan).
```

- **Road vertex stride 5 → 6.** The `emit_into` `vert` closure (`engine.rs:438`) emits
  `[ndc_x, ndc_y, sScaled, lateralScaled, scale, half]` (was `[…, offset, scale]`): `lateralScaled =
  sign · half_width · scale` (the world-lateral, recovered `÷ v_scale`) and `half = half_width` (the
  per-vertex varying). Stride derives from `FLOATS_PER_VERTEX` (now 6) — never hardcoded (board C3); the
  zero-copy `max_floats`/`max_draw_bytes` sizing follows the const.
- **Road fragment shader** (`shaders/road.frag.glsl`, branchless GLSL ES 1.00): `lat = v_lateralScaled /
  v_scale`; `m = mod(lat + v_half, LANE_WIDTH)`; `dist = min(m, LANE_WIDTH − m)`; `onDiv = 1 −
  smoothstep(0.75·hw, hw, dist·v_scale)` (same band/AA as today's stripe, `hw = 0.1·v_scale`); `interior =
  step(0.1, v_half − abs(lat))` kills the two edges. `gl_FragColor = mix(…, dashOn · onDiv · interior)`.
  `LANE_WIDTH` is a GLSL `const` mirroring the Rust const (the DASH-const duplication idiom). The grid
  **anchor** (edge- vs centre-anchored `mod`) is a P3-spike-decided detail (the divider-migration visual).
- The road shader already carries depth-test's `u_scaleNear`/`u_scaleFar` (it is **not** uniform-free);
  `v_half` is a new **varying**, no new uniform.

**v1.1 (`lane-divider-type.md`) — renderer-facing delta.** The three style axes add **6 floats** per vertex
(`divider_pattern`, `dash_on`, `dash_gap`, `r`, `g`, `b`) ⇒ road vertex stride **6 → 12** (from
`FLOATS_PER_VERTEX`, never hardcoded; the zero-copy `max_*` sizing follows). They bind as **two `vec3`
attributes** — `a_divider = [pattern, dash_on, dash_gap]` + `a_color = [r, g, b]` — landing at **8 GL
attributes**, the WebGL-1 `MAX_VERTEX_ATTRIBS` baseline floor (Foundations §8; a deliberate idiom shift from
the individual-`attribute float` convention, **forced** by the floor — 9 individual floats would exceed it).
New varyings `v_pattern`/`v_dashOn`/`v_dashGap`/`v_color`; the fragment selects **branchlessly**:
`isCont = step(0.5, v_pattern)` forces the line continuous (Solid/Double); `isDouble = step(1.5, v_pattern)`
swaps the single boundary band for **two** `± DOUBLE_GAP` flanking stripes (one folded-`dist` term — exactly
two, no spurious third); `mix(asphalt, v_color, lineOn · band · interior)` tints with the free colour.
`DOUBLE_GAP` is a new Rust↔GLSL twin `const` (the DASH-const idiom). No new uniform.

---

## 9. Versioning & reserved extensions

- **v1 additive-only** — absent `laneSpans` reproduces today exactly (6.1). A later optional field (a
  per-span attribute) that defaults to the v1 behaviour is a minor bump.
- **v1.1 (`lane-divider-type.md`)** realized that minor bump — optional per-span
  `dividerPattern`/`dividerColor`/`dashOn`/`dashGap`, each absent ⇒ v1 dashed-white (6.10). Itself
  additive (a later per-span attribute that defaults to v1.1 behaviour is another minor bump).
- **Reserved (post-T3 / v2):** **configurable lane width** (per-span or global `laneWidth`; v1 holds
  `LANE_WIDTH` constant); **per-`TrackSegment`** authoring (v1 authors by span); **speed-scaled / per-
  boundary taper** (`LANE_TAPER_M` is one const); **solid edge lines / rumble strips** (the two road edges
  are never painted); **per-lane / per-boundary divider style** (v1.1 styles **per span** — each of the
  `laneCount − 1` dividers its own pattern/colour is the GLSL-ES-1.00 dynamic-index + `mediump`-precision
  wall; the escape hatch = per-divider geometry strips, both deferred); **arbitrary dash *shapes*** beyond
  `dashOn`/`dashGap` on/off (dot-dash, variable-period); **asymmetric lanes** (a span is symmetric about the
  centreline); **banking / cross-slope**; per-segment road **texture** (the `roadforge-segments` half); a
  steerable-vehicle lateral DOF + lane-keeping collision (`abs(lateral) + halfVehicle ≤ half_width` — the
  `(s, lateral)` payoff, Foundations §4/§11).
- A breaking change bumps the file (`…v2.md`); the old version stays for calibration.

---

## References

| Topic | Source |
|---|---|
| Owner RFC: width DOF, taper, divider shader, studio editor | `.claude/tasks/adjustable-lanes.md` §§1–7 |
| **v1.1 amender:** per-span divider style (pattern/colour/dash) + the WebGL-1 `MAX_VERTEX_ATTRIBS` floor | `.claude/tasks/lane-divider-type.md`; `ENGINE_FOUNDATIONS.md` §8 |
| v1.1 colour reuses the scenery-object colour stack (native `<input type=color>`, `[0,1]` validator) | `apps/studio/components/ObjectsPanel.tsx`; `lib/objects.ts`; `lib/errors.ts` |
| **Shared constructor + envelope** (`EngineConfig`, atomic fail-loud, `from_parts`) | `.claude/contracts/engine-scenery-field.v1.md` §2/§3.2/§4/§5 |
| Hand-rolled config decode (js-sys, serde removed) | `.claude/tasks/engineconfig-decoder.md`; `packages/wasm-engine/src/decode.rs` |
| `edge(s) = C(s) ± right·halfWidth`; road-relative `(s, lateral)` frame | `ENGINE_FOUNDATIONS.md` §3, §4 |
| Merge/tessellate in the data producer, not the renderer | `ENGINE_FOUNDATIONS.md` §5; `memory/feedback_merge_in_data_not_renderer.md` |
| The slope/slope-ramp twin (`VerticalProfile`, data-side tessellation, C¹) | `packages/wasm-engine/src/track.rs:142`; `.claude/tasks/slope-ramp.md` |
| Perspective-correct varying recovery (`s = sScaled/scale`); kink-free stripe | `ENGINE_FOUNDATIONS.md` §2; `memory/feedback_dash_stripe_projection.md`, `feedback_quad_diagonal_artifact.md` |
| GLSL ES 1.00 + branchless shader (the "uniform-free" prose is stale post-depth-test) | `ENGINE_FOUNDATIONS.md` §7; `memory/feedback_shader_branching.md` |
| Short stable WASM-seam error codes (no `.wasm` prose) | `memory/feedback_wasm_seam_error_codes.md` |
| Build-time input ⇒ author-error decode failures | `memory/feedback_build_time_input_not_untrusted.md` |
| Studio adapter (`RoadProject → EngineConfig`) | `apps/studio/lib/adapter.ts` |
