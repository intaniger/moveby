# Task: Lane Divider Style — per-span pattern (dashed / solid / double) + free `#rgb` colour + configurable dash

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). -->
<!-- File/board key stays `lane-divider-type` (stable id); the title widened when OQ#1/#3 split the axes (2026-06-22). -->

## Status

**2026-06-22 — IMPLEMENTED (T7), pending review (T8).** All 3 phases built under Tiger's executive order
(continuous, T5 comprehension deferred → debt **D=3**, answered at in-review). Gates green (cargo test ·
clippy · wasm build · `wasm-pack test --node` 12/12 — the **decode seam executed**, 3 new lane-style cases ·
studio check-types/eslint/bun-test); a 7-dimension adversarial self-verification confirmed every correctness
dimension. **One scoped gap:** the GLSL is **static-verified** (8 attrs = the WebGL-1 floor, vert/frag
varyings match, branchless, the fragment-math mirror passes) but **not runtime-compiled** (no headless-GL in
the repo) — the **first studio launch is the real compile+link test**, which is the P3 visual review (Tiger's eyes). **Two as-built corrections to this plan** (both regression-guarded):
(a) the Context's "`split_segments_at` plants a vertex at every span boundary" held only for **width**
boundaries — the build adds an **every-span-boundary breakpoint** (`lane_breakpoints`) + a **per-quad
NEAR-sample emit** so a style-only boundary's discrete code never interpolates to a phantom blend; (b) the
`Double` band painted a spurious **inner edge-flank** — fixed by widening the edge-kill to
`DOUBLE_GAP + HALF_BAND_W` (a shared band const). Still **parked behind `adjustable-lanes` approval** (the
`engine-lanes.v1` → 1.1.0-draft contract freezes at lanes `approved`). Scheduling: `.claude/tasks/_index.md`.

**Design (all 3 OQs resolved 2026-06-22, Tiger):** the divider's **style** is **three orthogonal, per-span,
optional axes** — a **pattern** enum (`Dashed`/`Solid`/`Double`), a **free `#rgb` colour** (default white),
and **configurable dash** on/gap for dashed patterns — **option B** of the OQ#3 fork (colour split *out* of
the pattern enum, not folded in).

---

## Summary

> Make each lane divider's **style** configurable **per `laneSpans` item** along **three orthogonal,
> optional axes**: a **pattern** (`Dashed` = today, `Solid`, `Double`), a **free `#rgb` colour** (default
> white), and **`dashOn`/`dashGap`** dash lengths for dashed patterns. It rides the **exact machinery
> `adjustable-lanes` built**: each axis is a per-sample value carried like `half_width` (an
> `assign_lane_types` twin), emitted as new varyings, and the fragment selects the look **branchlessly**
> (Foundations §7). The divider **count/placement is already solved** — this is purely how each divider
> *looks*. **Per-span, not per-boundary:** one style for all `laneCount − 1` dividers in a span (per-boundary
> is a Non-goal — the GLSL-ES-1.00 dynamic-index wall, §B). **Absent every axis ⇒ dashed-white at 3/9,
> numerically-identical to today** (the additive `rotationDeg`/`laneSpans` precedent). **Colour reuses the
> studio's existing scenery-object colour stack** wholesale (native `<input type=color>`, `hexToRgb`, a
> `[0,1]` validator, a shape guard — **no new dependency**). The lone new cost the axes add: road stride
> **6 → 12**, packed into **8 GL attributes** (the WebGL-1 `MAX_VERTEX_ATTRIBS` floor, §C), and **two**
> build-time validators (`LANE_DASH`, `LANE_COLOR`).

---

## Context

`adjustable-lanes` (engine-lanes.v1, committed `57c306c`, **in-review**) made road width vary by lane span
and paints **one** divider style: a **dashed white** stripe at 3 m on / 9 m off. The fragment
(`shaders/road.frag.glsl:22–48`, verified against `57c306c`) finds the nearest interior lane boundary and
paints it:

```glsl
// road.frag.glsl — every divider is dashed white today (precision mediump float; branchless)
float s   = v_sScaled / v_scale;
float lat = v_lateralScaled / v_scale;                       // perspective-correct world-lateral
float dashOn   = 1.0 - step(DASH_ON_LENGTH, mod(s, DASH_PERIOD));  // 3 on / 12 period — GLSL consts
float m        = mod(lat + v_half, LANE_WIDTH);              // 0 at any boundary
float dist     = min(m, LANE_WIDTH - m);                     // world metres to the nearest boundary
float onDiv    = 1.0 - smoothstep(coreBand, halfBand, dist * v_scale); // the ~0.2 m stripe band
float interior = step(0.1, v_half - abs(lat));               // kill the two road EDGES
gl_FragColor   = mix(gl_FragColor, vec4(1.0, 1.0, 1.0, 1.0), dashOn * onDiv * interior); // (1,1,1) = white
```

Four facts the style plumbing must respect (verified against `57c306c`):

- **The engine does not retain `lane_spans`.** `from_parts` consumes them to overwrite each sample's
  `half_width` (`assign_lane_widths`, `track.rs:457`), then `from_samples` (`engine.rs:183`) stores only
  `samples` + velocity + `field_spans`. So each style axis must land **per-sample on `TrackPoint`**
  (`track.rs:62`, the `half_width` twin) and be read in the emit closure — `half_width` is the
  line-by-line template.
- **Road quads are type-constant — but only once a vertex lands at every span boundary.** The draw is
  non-indexed (`drawArrays`, `VERTS_PER_SEGMENT = 6` `consts.rs:202`, corners never shared between strips).
  ⚠ **As-built correction:** `lane_breakpoints` (`track.rs`) originally planted vertices only across **width**
  tapers, so a **style-only** boundary (same `laneCount`, different pattern/colour/dash) had **no** vertex —
  a quad straddling it would interpolate the discrete code into a phantom blend. The build closes this (§A):
  `lane_breakpoints` now **also plants a vertex at every span boundary**, and `emit_into` writes the **near
  (bottom) sample's** style on **all 4 corners** (not per-corner). With both, a per-quad discrete code is
  constant across each quad and **never interpolates** — the precondition that makes a *discrete* pattern
  code, *and* a per-span colour/dash, safe as varyings.
- **`DASH_ON_LENGTH`/`DASH_GAP_LENGTH` are GLSL consts mirroring Rust** (`consts.rs:40` ↔ `road.frag.glsl:8`
  — the hand-synced twin idiom). Making them **per-span configurable** turns the consts into **per-vertex
  varyings**; the Rust const becomes the **absent-default** (so the baseline is unchanged).
- **The studio already owns a colour stack.** `ObjectsPanel.tsx` carries a scenery-object `color:
  [number,number,number] // RGB 0..1` (`objects.ts:34`) through a native `<input type="color">`
  (`ObjectsPanel.tsx:175`) + `hexToRgb`/`rgbToHex` (`:21,:27`), validated `[0,1]` (`errors.ts:33`), with an
  import shape guard (`project.ts:140`). Divider colour **reuses all of it** — no new dependency, a proven
  pattern.

`Side` (`contract.rs:17`) is the established numeric-enum-across-the-seam pattern (`#[wasm_bindgen]` numeric
enum + `TryFrom<u8>` rejecting out-of-range at decode) — the template `DividerPattern` copies.

```
ASCII — per-SPAN style; one (pattern, colour, dash) for the whole cross-section of a span:

  laneSpans: [{0, 400, 2, Double, yellow}, {430, 900, 3, Dashed, white, on=2 gap=6}]

   ════════════════ s=0..400, 2 lanes ════════════════   ┄┄┄┄┄┄┄┄ s=430..900, 3 lanes ┄┄┄┄┄┄┄┄
   ──────────────────────────────────────────────────    ────────────────────────────────────────
       ║║  (Double, yellow centre — no-passing)                ┊  ┊   (Dashed white ×2, on=2 gap=6)
   ──────────────────────────────────────────────────    ────────────────────────────────────────

   per-span: every divider in a span shares ONE (pattern, colour, dash). "Yellow centre + white lanes"
   within ONE span needs per-BOUNDARY (a Non-goal — §B / GLSL-index wall). A no-passing STRETCH (all
   double-yellow) is per-span's natural use; author it as its own span.
```

---

## Decision

Make a divider's style **three orthogonal, optional, per-span axes**, each carried per-sample and selected
branchlessly — resolving the three Open Questions (2026-06-22, Tiger):

1. **Pattern** (OQ#1) — a `#[wasm_bindgen]` `DividerPattern` numeric enum `{Dashed (0, default), Solid (1),
   Double (2)}` + `TryFrom<u8>` (the `Side` twin). Three **shapes**, not five colour×pattern combos — the
   colour axis is split out (decision 3), so the combinatorial enum collapses.
2. **Dash** (OQ#1) — `Dashed` patterns carry **per-span `dashOn`/`dashGap`** (absent ⇒ the global
   `DASH_ON_LENGTH = 3.0` / `DASH_GAP_LENGTH = 9.0`). A continuous axis ⇒ two `f32`s, **not** an enum value;
   validated by a new **`LANE_DASH`** (finite & > 0).
3. **Colour** (OQ#3 = **option B**, free `#rgb`) — a **`dividerColor: [f32;3]`** (absent ⇒ white
   `[1,1,1]`, components `0..1`), validated by a new **`LANE_COLOR`** (finite & in `[0,1]`). Split *out* of
   the pattern enum (not folded), reusing the **scenery-object colour stack**. `Double` (OQ#2) ships in v1
   as the one band-SHAPE pattern.

All three resolve **per-sample** onto `TrackPoint` (the `assign_lane_widths` twin `assign_lane_types`), emit
as new road **varyings** (stride **6 → 12**, packed into **8 GL attributes** for the WebGL-1 floor — §C,
derived from `FLOATS_PER_VERTEX`, never hardcoded, board C3), and select the look **branchlessly** in the
fragment. **Per-span** (one style per span); **per-boundary is a Non-goal** (§B). Default-absent reproduces
today **numerically-identical** (the divider mechanism changed in `adjustable-lanes` P3, so this is a **FACT
gate** against emitted vertices, not a byte diff). The combinations cover the realistic vocabulary:
no-passing = `{Double, yellow}`, dashed-yellow warning = `{Dashed, yellow}`, solid edge-ish lane =
`{Solid, white}`, baseline = `{Dashed, white, 3/9}`.

---

## Architecture / Design

### A. Each style axis is a per-sample DOF, carried like `half_width` (per-span)

`DividerPattern` is a `#[wasm_bindgen]` numeric enum + `TryFrom<u8>` — a near-verbatim **`Side` twin**; the
dash + colour axes are plain optional fields:

```rust
// contract.rs — the Side twin (numeric enum across the seam; TryFrom rejects out-of-range at decode)
#[wasm_bindgen]
pub enum DividerPattern { Dashed, Solid, Double }   // 0..=2 (the band SHAPE; default Dashed)

// contract.rs — LaneSpan gains THREE optional axes (each absent ⇒ the baseline default)
struct LaneSpan {
    start, end, lane_count,
    divider_pattern: DividerPattern, // absent ⇒ Dashed
    divider_color:   [f32; 3],       // absent ⇒ [1,1,1] white
    dash_on:         f32,            // absent ⇒ DASH_ON_LENGTH  (3.0) — Dashed only
    dash_gap:        f32,            // absent ⇒ DASH_GAP_LENGTH (9.0) — Dashed only
}

// track.rs — TrackPoint carries the resolved per-sample style (the half_width twin); edge/emit read it
struct TrackPoint { …, half_width: f32, divider_pattern, divider_color: [f32;3], dash_on, dash_gap }
```

A new **`assign_lane_types(samples, spans, track_length)`** (the `assign_lane_widths` twin, `track.rs:457`)
overwrites each sample's four style fields from the **covering** span, called beside `assign_lane_widths` in
`from_parts` **only when spans exist** — so the no-spans baseline is untouched. The
validate → split → integrate → assign construction order is **unchanged**; style resolution slots beside
width with **no new construction phase, no new geometry**. `integrate_track` (`track.rs:264,293`) defaults
each sample to `{Dashed, white, 3.0, 9.0}` (so the no-spans baseline renders dashed-white unchanged).

**Decode is absent-tolerant (the `rotationDeg` precedent, *not* `req_*`).** Every axis is optional, so
`LaneSpan::decode` reads each via the **optional getter that defaults when absent** (the scenery-rotation
`rotationDeg` opt-with-default precedent), never `req_side`/`req_f32` (which error on absent). An out-of-range
**pattern** is rejected by `TryFrom<u8>` at decode (fail-loud, the `Side` precedent).

**Validators (fail-loud, build-time author errors — Core Principle 3, `[[feedback-build-time-input-not-untrusted]]`).**
Two new domain errors join the lanes `L1–L4` set, in span order, each a short stable `LaneError::code()` (no
`.wasm` prose, `[[feedback-wasm-seam-error-codes]]`):

| # | condition | code |
|---|---|---|
| L5 | `dash_on` or `dash_gap` present and ≤ 0 or non-finite (only meaningful for `Dashed`) | `LANE_DASH` |
| L6 | any `divider_color` component non-finite or ∉ `[0,1]` | `LANE_COLOR` |

**`assign_lane_types` mirrors `assign_lane_widths`'s covering-span lookup** (the same
`lane_discontinuities`/covering logic, `track.rs:457`), resolving the **discrete** style instead of the
smoothstepped width — so taper/gap behaviour is **consistent-with-width by construction**. A pattern/colour is
discrete (can't smoothstep), so across a taper between **contiguous** spans (`A.end == B.start`) the style
**switches discretely at the boundary** (samples below ∈ A, above ∈ B — the taper straddles a *covered*
boundary, **no** default blip); **only arc-lengths no span covers (gaps)** fall back to the default
`{Dashed, white, 3/9}` (the `half_width` "uncovered ⇒ `LANE_WIDTH`" precedent). *(Verify the covering
edge-case against `lane_half_width`'s body at implementation.)* **Dash params (`dash_on`/`dash_gap`) on a
non-`Dashed` pattern are *ignored*, not rejected** (build-time author model — harmless; keeps `LANE_DASH`
minimal); **colour applies to *every* pattern** — `{Solid, yellow}` / `{Double, yellow}` are exactly how
solid-/double-yellow are authored (the §D `mix(asphalt, v_color, …)` reads `v_color` for all three), so colour
is **never** ignored. **Per-segment lane fields stay a Non-goal** (authored by span, like `laneCount`).

### B. Per-boundary is a Non-goal — the GLSL-ES-1.00 wall

Per-*boundary* styles (each of the `laneCount − 1` dividers its own pattern/colour — the realistic "yellow
centreline + white lanes") are **deferred to a future RFC**. The fragment knows the *distance* to the nearest
boundary, not *which* one; recovering `k = floor((lat + v_half)/LANE_WIDTH + 0.5)` is cheap, but `style[k]`
hits two **GLSL ES 1.00** walls (Foundations §7): (1) **no portable dynamic uniform-array indexing in the
fragment stage**, and the style varies per-span so a uniform array can't carry it — the code must arrive as a
per-vertex **packed float**, unpacked with `floor`/`mod` (no bitwise); (2) `road.frag.glsl` is `precision
mediump float` (~2¹¹ exact-int), so packing up to 7 boundary codes overflows → **`highp` varyings** (optional
in WebGL-1 fragment shaders) — the same precision class as the cross-stage link error this repo already ate
(`[[feedback-glsl-cross-stage-uniform-precision]]`). Plus per-boundary authoring pain: a `dividers[]` array, a
**taper-migration ambiguity** (across a taper `laneCount` changes ⇒ the array length and old→new boundary
mapping change), and dynamic N−1 studio controls. The **escape hatch** (also out of scope) is to emit dividers
as their own **geometry strips** (each owns its style) — a new primitive class trading the free
perspective-correct fragment recovery (Foundations §5, "merge in data vs renderer"). **Per-side is rejected**
(a false economy — it can't single out the centreline at `lat = 0`). The fork is **cleanly binary**: per-span
(this RFC, small) or per-boundary (a separate, much larger feature).

### C. The vertex layout — stride 6 → 12, packed into the WebGL-1 8-attribute floor

The three axes add **6 floats** per vertex: `divider_pattern` (1), `dash_on`/`dash_gap` (2), `divider_color`
(3) — road stride **6 → 12** (derived from `FLOATS_PER_VERTEX`, never hardcoded; the zero-copy
`max_window_floats`/`max_draw_bytes` sizing follows the const, board C3). The buffer layout:

```
[ndc_x, ndc_y, sScaled, lateralScaled, scale, half,   pattern, dashOn, dashGap,   r, g, b]
   0      1       2          3           4     5          6       7       8        9 10 11
   └──────────────── 6 individual attribute floats ──┘   └─ a_divider (vec3) ─┘   └ a_color (vec3) ┘
```

**The binding constraint is GL attribute *slots*, not bytes.** WebGL-1's `MAX_VERTEX_ATTRIBS` has a
**baseline floor of 8** (this project designs to WebGL-1 baseline — Foundations §8, "works without
extensions"). The road binds **6 individual `attribute float`s** today (`road.ts:53–60`, `vertexAttribPointer
size=1`). Three more *individual* floats → **9 attributes > 8** — a portability break. **Fix: pack the new
fields into two `vec3` attributes** — `a_divider = [pattern, dash_on, dash_gap]` and `a_color = [r, g, b]`,
each bound `vertexAttribPointer(loc, 3, FLOAT, …)`. That lands at **8 attributes** = the floor (0 spare).
Footprint is a **non-issue** — the road buffer is **reused** (zero-copy `bufferSubData`, no per-frame realloc,
Foundations §6), so 12 floats vs 6 is ~negligible per the bounded per-frame window.

The `vec3` attribute is a **deliberate idiom shift** from the codebase's individual-`attribute float`
convention — **forced by the 8-slot floor**, flagged here so it is not re-litigated at review. *(Future
headroom, out of scope: if a later road attribute is needed, regroup the 6 existing floats into vecs — e.g.
`a_ndc` vec2 + `a_geom` vec4 — to free slots. The constraint is on attributes, not varyings:
`MAX_VARYING_VECTORS` ≥ 8 vec4 = 32 floats, nowhere near the new varyings.)*

### D. The shader — branchless pattern + colour + dash (Foundations §7)

The boundary geometry (`mod → dist → smoothstep(dist · v_scale)`) is **reused verbatim** — kink-free by the
already-proven `÷ v_scale` recovery. The three axes only **modulate** it, all branchless (`step`/`mix`, no
`if`/`else` — `[[feedback-shader-branching]]`); a GLSL `const` mirrors each Rust enum value:

```glsl
// new varyings: v_pattern (float code), v_dashOn, v_dashGap, v_color (vec3) — pass-through like v_half.
float period   = v_dashOn + v_dashGap;
float dashOn   = 1.0 - step(v_dashOn, mod(s, period));     // per-span dash via varyings (const = default)
float isCont   = step(0.5, v_pattern);                     // Solid(1)/Double(2) ⇒ continuous line
float isDouble = step(1.5, v_pattern);                     // Double(2) ⇒ the two-stripe band
float lineOn   = mix(dashOn, 1.0, isCont);                 // Solid/Double force the line on

float onSingle = 1.0 - smoothstep(coreBand, halfBand, dist * v_scale);  // today's single stripe AT the boundary
// `dist` is FOLDED (symmetric about the boundary), so ONE band at dist = DOUBLE_GAP lights BOTH flanking
// lines (m = DOUBLE_GAP and m = LANE_WIDTH − DOUBLE_GAP) — exactly two stripes, no spurious third/fourth:
float onDouble = 1.0 - smoothstep(coreBand, halfBand, abs(dist - DOUBLE_GAP) * v_scale);
float band     = mix(onSingle, onDouble, isDouble);        // Dashed/Solid ⇒ single · Double ⇒ two flanking

gl_FragColor = mix(gl_FragColor, vec4(v_color, 1.0), lineOn * band * interior); // free colour
```

`Double` is the **only band-SHAPE pattern** (two parallel stripes — a fragment-code change, not a parameter),
and the riskiest visual; it is **kink-free by construction** (the two flanking stripes are *one* folded
`÷ v_scale` band evaluated at `dist = DOUBLE_GAP`, kink-free exactly like today's single stripe). The new `DOUBLE_GAP` is a **Rust ↔ GLSL hand-synced const** (the DASH-const twin idiom,
`consts.rs ↔ road.frag.glsl`) — the **only** const-drift hazard, a visual-only failure invisible to headless
gates (so the P2 gate must reproduce the fragment math, not just compile). Colour is now a **varying**
(`v_color`), so the hardcoded white/yellow consts are gone — `mix(asphalt, v_color, …)`.

### E. Studio — one pattern dropdown + one colour swatch + two dash inputs per span

`LanesPanel` gains, per span: a **Radix `Select`** (`@radix-ui/themes`, already the panel's idiom — dashed /
solid / double); a **native `<input type="color">` colour swatch** (reusing `ObjectsPanel`'s
`hexToRgb`/`rgbToHex`); and **two number inputs** (`dashOn`/`dashGap`, shown only for the `Dashed` pattern).
The four axes thread through `lanes.ts` → `adapter.ts` → the store (undo-tracked) → `project.ts` (round-trip),
all **additive** with the absent-tolerant back-compat triad (opt default · `normalize` · shape guard — the
`rotationDeg` + scenery-`color` precedent; the `project.ts:140` `color`-array shape guard is the template, to
the same per-component depth `[[feedback-shape-guard-match-sibling-depth]]`). Pattern is self-validating
(enum); colour reuses the scenery `[0,1]` check.

---

## Implementation Plan

### Phase 1 — `DividerPattern` + the 3 config axes + per-sample carry + emit (engine) · `caller` `sample-table` `consts` `projection`

1. `DividerPattern` enum (`#[wasm_bindgen]`, `TryFrom<u8>`) in `contract.rs` (the `Side` twin); add
   `divider_pattern`/`divider_color`/`dash_on`/`dash_gap` to `LaneSpan` + `TrackPoint`. `LaneSpan::decode`
   reads each via the **optional** getter (the `rotationDeg` opt-with-default precedent; pattern via the
   `Side`-style `TryFrom`). Add `LaneError::LANE_DASH` (L5) + `LANE_COLOR` (L6).
2. `assign_lane_types(samples, spans, track_length)` (the `assign_lane_widths` twin) in `track.rs`; call it
   beside `assign_lane_widths` in `from_parts` (spans-non-empty guard). `integrate_track` defaults each sample
   to `{Dashed, white, 3.0, 9.0}`. `assign_lane_types` mirrors `assign_lane_widths`'s covering lookup — uncovered
   **gaps** ⇒ that default; contiguous-span tapers switch style discretely at the boundary (no blip).
3. Emit the 6 new floats per corner in `emit_into` (the `engine.rs` `vert` closure) → stride **6 → 12** via
   `FLOATS_PER_VERTEX`; in `passes/road.ts` pack them into **`a_divider` (vec3) + `a_color` (vec3)** —
   8 attributes total (the WebGL-1 floor, §C), stride from the const (no hardcode; `max_*` sizing rides it).
4. **Test gate (objective):** `cargo test` — (a) **regression:** default (no axes) emits `{Dashed, white,
   3/9}` per sample, geometry positions identical (the stride-12 FACT, not a byte diff — like P3); (b)
   **new:** a span with `{Double, yellow, …}` resolves those codes on its samples, the default where
   uncovered; (c) each style code is **constant across each quad** (the type-constant-quad property — pin it);
   (d) `LANE_DASH` rejects `dash_on ≤ 0`/non-finite, `LANE_COLOR` rejects a component ∉ `[0,1]`/non-finite.
5. **Comprehension gate:** one ≤3-line question — e.g. *why a per-vertex discrete pattern code (and a per-span
   colour) is safe as a varying here (trace the quad-boundary vertex from `split_segments_at`)*.

### Phase 2 — The shader looks (branchless) · `shader`

1. Add `v_pattern`/`v_dashOn`/`v_dashGap`/`v_color` (pass-through) to `road.{vert,frag}.glsl` + the per-pass
   binding (`passes/road.ts`, the `a_divider`/`a_color` vec3 attrs); add `DOUBLE_GAP` as a Rust↔GLSL twin
   const. Colour becomes the `v_color` varying (drop the hardcoded white).
2. Branchless selection (§D): `Dashed` = per-span dash via `v_dashOn`/`v_dashGap`; `Solid` = force `lineOn`;
   `Double` = two `± DOUBLE_GAP` stripes; `mix(asphalt, v_color, lineOn · band · interior)`.
3. **Test gate (objective):** `cargo test` — reproduce the fragment look per pattern (the
   `divider_painted`-style numerical mirror): default `{Dashed, white, 3/9}` numerically-identical to today's
   stripe; `Solid` paints continuously (no dash gaps); a custom `dashOn`/`dashGap` changes the on/off ruler;
   `Double` paints **exactly two** offset bands straddling the boundary (**not four / not asymmetric** — the
   `dist = min(m, LANE_WIDTH−m)` folded-distance check, the real `Double` risk); an arbitrary `v_color` tints;
   each **kink-free** (the curve FACT extended to the double band). A GL-spy (bun) confirms the road program
   compiles with the new varyings/attrs (8 ≤ floor).
4. **Comprehension gate:** e.g. *which arithmetic term turns a dash into a solid line, and which selects the
   two-stripe band — and why both stay branchless*.

### Phase 3 — RoadForge studio control · `apps/studio`

1. Per span in `LanesPanel`: a Radix `Select` (3 patterns) + a native `<input type="color">` swatch (reusing
   `ObjectsPanel`'s `hexToRgb`/`rgbToHex`) + two dash number inputs (shown for `Dashed`), undo-tracked in the
   store; thread the 4 axes through `lanes.ts`/`adapter.ts`/`project.ts` (additive round-trip + pre-style
   back-compat → `{Dashed, white, 3/9}`, the scenery-`color` shape-guard depth).
2. **Test gate (objective):** `bun test` / `tsc` — the adapter threads all four axes; round-trip preserves
   them; a pre-style project imports as `{Dashed, white, 3/9}`.
3. **Test gate (visual — Tiger's eyes):** a multi-span road previews each pattern + colour correctly (deferred
   to review, like the other studio phases).

> **Phase count.** K = 3 as planned (the lanes taper phase has **no analog** here), but P1 is now the fattest
> phase by far (enum + 3 axes + 2 validators + per-sample carry + emit + the attribute repack). Given Core
> Principle 2 (Tiger traces every line — a hard veto), I'd **lean K = 4**: split P1 into **P1a** (data model +
> the 3 axes + 2 validators + `assign_lane_types` resolution, `cargo`-tested as a pure fn, no emit) and **P1b**
> (emit the 6 floats + the stride 6→12 vec3 attribute repack, FACT-gated). Tiger's call at T3.

---

## Requirements

### Functional

- [ ] `new Engine({ polyline, laneSpans:[{…, dividerPattern, dividerColor, dashOn, dashGap}] })` renders that
      span's dividers in the chosen pattern + colour + dash.
- [ ] Every axis omitted ⇒ dashed-white at 3/9, unchanged.
- [ ] An out-of-range `dividerPattern` is rejected at decode (`TryFrom` — fail-loud); a bad `dashOn`/`dashGap`
      (`LANE_DASH`) or `dividerColor` (`LANE_COLOR`) throws at construction.
- [ ] `Dashed` / `Solid` / `Double` render correctly in any `dividerColor`; the two road **edges** stay
      unpainted; `Double` paints exactly two stripes.

### Non-functional

- [ ] Default (all axes absent) is **numerically-identical** to today (FACT-gated, Principle §13).
- [ ] The fragment stays **GLSL ES 1.00 + branchless** (Foundations §7); road stride derives from
      `FLOATS_PER_VERTEX` (now 12), packed into **≤ 8 GL attributes** (the WebGL-1 floor — C3, §C).
- [ ] Style resolution behind the pure-fn seam (`assign_lane_types`), `cargo test`-able (Principle §1).
- [ ] Engine stays a pure deterministic fn of `(track, laneSpans)` (Principle §13).
- [ ] Colour adds **no new dependency** (reuses the studio's scenery-object colour stack).

---

## Non-goals

- **Per-boundary divider style** (each of `laneCount − 1` dividers its own pattern/colour — the "yellow
  centreline + white lanes" realism) — the GLSL-ES-1.00 dynamic-index + `mediump`-precision walls (§B); a
  separate future RFC.
- **Per-divider geometry strips** — the escape hatch that dissolves the per-boundary wall, at a new-primitive
  cost (§B; Foundations §5).
- **Per-side** divider style — a false economy (can't single out the `lat = 0` centreline; §B).
- **Arbitrary dash *shapes*** beyond on/gap (dot-dash, dash-dot, variable-period) — only the dash **lengths**
  (`dashOn`/`dashGap`) vary; the on/off form is the existing `1 − step(on, mod(s, period))`.
- **Rumble strips / reflectors / textured markings** — the divider stays a flat shader fragment.
- **Configurable lane *width* / per-`TrackSegment` authoring** — reserved by the contract (§9), unchanged here.

---

## Open Questions

**None — all three resolved 2026-06-22 (Tiger), folded into the Decision:** (1) pattern set =
`{Dashed, Solid, Double}` + per-span `dashOn`/`dashGap`; (2) `Double` ships in v1; (3) colour is a **free
`#rgb` `dividerColor`** split out of the enum (option B), default white. The only decision left to T3 is the
**phase count** (K = 3, or split P1 → K = 4) — a build-shape preference, not a design fork.

## Constraints

- New fragment logic stays `step()`/`mix()`/`mod()` arithmetic — **no `if`/`else`** (Foundations §7,
  `[[feedback-shader-branching]]`).
- The new `DOUBLE_GAP` const is Rust↔GLSL hand-synced (the DASH-const twin idiom) — a visual-only drift
  hazard, so the P2 gate reproduces the fragment math, not just a compile
  (`[[feedback-glsl-cross-stage-uniform-precision]]` — visual/runtime failures are invisible to headless gates).
- Out-of-range `dividerPattern` fails loud at the seam (the `Side` `TryFrom<u8>` precedent); `dashOn`/`dashGap`
  and `dividerColor` fail loud via `LANE_DASH`/`LANE_COLOR` — short stable codes, no `.wasm` prose
  (`[[feedback-wasm-seam-error-codes]]`).
- Road stride **6 → 12**: bump `FLOATS_PER_VERTEX`, never hardcode the byte stride (C3); pack into **8 GL
  attributes** (two `vec3`s) to stay at the WebGL-1 `MAX_VERTEX_ATTRIBS` baseline floor (§C, Foundations §8).
- The default (every axis absent) must emit `{Dashed, white, 3/9}` on **every** sample (incl. the no-spans
  baseline), so the divider renders unchanged — the `half_width` / `assign_*`-only-when-spans pattern,
  FACT-gated.
- Colour reuses the studio scenery-object stack (`<input type=color>`, `hexToRgb`/`rgbToHex`, `[0,1]`
  validator, shape guard) — **no new dependency**.
- **Builds on `adjustable-lanes`'s landed tree** (the lanes split/assign/emit/contract + the stride-6 road
  vertex). Amends **`engine-lanes.v1` → 1.1.0-draft** additively (the scenery-rotation `rotationDeg`
  1.1.0-draft precedent). The contract is **DRAFT until lanes is `approved`** — this RFC reaches `accepted`
  only after that freeze + Tiger's T3.

---

## Sub-tasks

| Site | File | Change |
|------|------|--------|
| `DividerPattern` enum + 3 `LaneSpan` axes | `contract.rs` (`Side` twin) | numeric enum + `TryFrom<u8>`; `LaneSpan` gains `divider_pattern`/`divider_color`/`dash_on`/`dash_gap` |
| span decode (optional) | `decode.rs` | each axis via the **optional** getter (the `rotationDeg` opt-with-default, **not** `req_*`); pattern via `TryFrom` |
| `LANE_DASH` (L5) + `LANE_COLOR` (L6) | `contract.rs`/`track.rs` (`LaneError`) | new fail-loud codes (dash > 0 finite; colour finite ∈ [0,1]) |
| `assign_lane_types` + `TrackPoint` axes | `track.rs` (`assign_lane_widths` twin) | per-sample resolve **mirroring `assign_lane_widths`'s covering lookup**; `integrate_track` default `{Dashed, white, 3/9}`; gaps ⇒ default |
| from_parts wiring | `engine.rs` `from_parts` | call `assign_lane_types` beside `assign_lane_widths` (spans-non-empty) |
| emit the axes + repack attrs | `engine.rs` `emit_into` + `passes/road.ts` | emit 6 floats; stride **6→12** via `FLOATS_PER_VERTEX`; bind as `a_divider` + `a_color` vec3 (8 attrs, the floor) |
| varyings + the looks | `shaders/road.{vert,frag}.glsl` | `v_pattern`/`v_color`/`v_dashOn`/`v_dashGap`; branchless dashed/solid/double + `mix(asphalt, v_color, …)` |
| `DOUBLE_GAP` const | `consts.rs` + `road.frag.glsl` | Rust↔GLSL twin const |
| studio control + round-trip | `apps/studio` `LanesPanel`/`lanes.ts`/`adapter.ts`/`store.ts`/`project.ts` | Radix `Select` (pattern) + native colour swatch (reuse `ObjectsPanel`) + dash inputs; additive threading |

---

## References

| Topic | File / URL |
|-------|-----------|
| the contract this amends (→ 1.1.0-draft) + the `laneSpans` schema + `L1–L4` errors | `.claude/contracts/engine-lanes.v1.md` |
| the lanes feature this builds on (split/assign/emit/stride-6) | `.claude/tasks/adjustable-lanes.md`; commit `57c306c` |
| GLSL ES 1.00 + branchless shader (+ the dynamic-index wall behind §B's Non-goal) | `.claude/ENGINE_FOUNDATIONS.md` §7, `[[feedback-shader-branching]]`, `[[feedback-glsl-cross-stage-uniform-precision]]` |
| type-constant quads (the split plants boundary vertices) / merge-in-data | `.claude/ENGINE_FOUNDATIONS.md` §5, `[[feedback-merge-in-data-not-renderer]]` |
| the WebGL-1 8-attribute floor (`MAX_VERTEX_ATTRIBS`) behind §C's vec3 packing | `.claude/ENGINE_FOUNDATIONS.md` §8 |
| the lane authoring frame (`C(s)`, road-relative DOF) | `.claude/ENGINE_FOUNDATIONS.md` §3, §4 |
| the WASM↔JS seam + the stride-from-const rule (C3) + reused zero-copy buffer | `.claude/ENGINE_FOUNDATIONS.md` §6 |
| the numeric-enum-across-the-seam pattern (the `Side` twin) | `packages/wasm-engine/src/contract.rs:17` (`Side` + `TryFrom<u8>`) |
| the scenery-object colour stack reused for `dividerColor` (no new dep) | `apps/studio/components/ObjectsPanel.tsx:21,27,175`; `lib/objects.ts:34`; `lib/errors.ts:33`; `lib/project.ts:140` (shape guard) |
| the additive-back-compat precedent (`rotationDeg` 1.1.0-draft, opt-with-default decode) | `.claude/contracts/engine-scenery-objects.v1.md`; `.claude/tasks/scenery-object-rotation.md` |
