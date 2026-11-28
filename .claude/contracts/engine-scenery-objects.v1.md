# Engine Client Contract — Scenery: Objects Input API (v1)

| | |
|---|---|
| **Contract** | `engine-scenery-objects` |
| **Version** | `1.7.0-draft` — **AMENDED 2026-07-15** (`scenery-rotation-origin.md`, additive in place): the 3-axis rotation gains a configurable **pivot** — an optional **`rotationOrigin: [originX, originY]`** (CSS `transform-origin` convention, `[0,1]×[0,1]`, default **`[0.5,0]`** = foot-center) about which the WHOLE `R = R_yaw·R_pitch·R_roll` turns, so a rolled card spins about its **hub** (a windmill), a **hinged edge** (a gate), or its **top** (a hanging sign) instead of only its foot. Implemented as a per-corner translation `Δ = px·(N(s)−right') + py·(up−up')` (`(px,py)` = the origin in card-local metres): at **zero rotation** `right'=N(s)`, `up'=up` EXACTLY ⇒ `Δ=0` ⇒ **byte-identical for ANY origin** (the pivot perturbs only a *rotated* card), and at the default `[0.5,0]` `px=py=0` ⇒ the v1.4 foot-pivot emit **byte-for-byte**. The `cz` sort *key* (on the base foot) is **unmoved**; the origin is **bounded to the card** so the off-foot render translation stays ≤ card-size — the same small-window residual a yawed card already leaves (6.10/OQ3). `rotationOrigin` is **STATIC** (the angles animate; the pivot does not). New **O11** (`SCENERY_ORIGIN` — the `[0,1]²` bound is load-bearing, rejected loud not clamped) + extended **guarantee 10**. **The X2 binary wire (`config_wire`) does NOT yet carry it** — the header byte is saturated, so wire-carriage is a `WIRE_VERSION 2→3` follow-up; until then a windmill authored + previewed in studio (the JS-object `new Engine` path) does **not** reach the resume's binary-wire ship path. External/unbounded + facing-axis (ê_z) pivots reserved (§9). Renumbers to the then-next version at its own landing. Binds at T3 of `scenery-rotation-origin.md`. — **AMENDED 2026-07-03** (`scenery-animation-keyframes.md`, additive in place): `PropertyAnimation` generalizes from the two-state `from → to` to a **keyframe chain** — `from` + optional **`keyframes: [{at, value}]`** (1..=8 sorted targets, **distance-only for `n ≥ 2`**; the cap is STRUCTURAL — a fixed array, so a hostile config cannot unbounded-allocate) — the closed-form damped spring **carrying `(value, velocity)` across each boundary** for C¹ **momentum** (the value lags/overshoots each target — the genuinely-hard-to-author-as-béziers case the v1 research §5.5 named as the spring's only value over a fixed easing curve). Evaluated as a **forward-carried closed-form chain** (per-boundary states precomputed ONCE at `set_scenery`, the `max_s_displacement` grain — NOT per-frame state, so emit stays `&self`; per-frame eval is **`O(log K)`** = binary-search the active segment + one closed-form solve), still a **pure, deterministic, scrubbable** fn of the driver. The v1 `from/to/at` **desugars to the `n = 1` chain — byte-identical** (one evaluator; the two-state is data, not a branch). **Extends O8** (keyframe `at`/`value` finiteness, STRICTLY-ascending `at`s, `n ∈ 1..=8`, multi-keyframe ⇒ distance; a `> 8` array is rejected at the decode boundary before allocation) + **guarantee 12** (the FINAL keyframe value is reached BYTE-EXACT once the driver passes the last segment's settle distance). ONE config per chain (OQ3, rescale-free carry); per-segment config, time-driver keyframes, and looping stay reserved (§9). Absent `keyframes` ⇒ **byte-identical to 1.6**. Binds at T3 of `scenery-animation-keyframes.md`. — **AMENDED 2026-07-03** (`scenery-shape-equation.md`, additive in place; **same-day amendment** after Tiger's 16-curve gallery test folded the parametric extension in): a `SceneryObject` gains an optional **`shape`** map — three shaped slots (the positional props `s` / `lateral` / `elevationM`), each a **`ShapeBinding { x, expr }`** — the prop becomes a **derived value `y = f(variable)`**, computed EACH FRAME, where the **variable source** (TWO in v1 — a third, **COUPLING** to another prop's resolved value, was **DROPPED at RFC OQ7**: `t` subsumes every graph via the identity `x(t) = t`; reserved, additive re-add) is: the object's **shared parameter track `t`** (a `ShapeParam { range: [t0,t1], driver, at, over, loop }` swept **linearly** by the v1.3 driver vocabulary — the **default driver is `distance`**, i.e. `t` advances with the PLAYER'S POSITION, not the wall clock — **one-shot** (default: clamped, holds `t1`) or **looping** (`loop: true`, `rem_euclid` wrap, `u ∈ [0,1)` — seamless on a closed curve, a deliberate jump on an open one); **two+ bindings on the same `t` = a PARAMETRIC curve**: the heart / butterfly / rose / lemniscate / spirograph gallery as motion paths, the rainbow via the identity pair `lateral = t` + `elevationM = f(t)`), or the vehicle's **`position`** ("user's `s`" — global, trigger-free). `expr` is a human equation string (`"y = 16*sin(t)^3"`, optional `y =` prefix; the variable's spelling must MATCH its source — `t`-track `t` · `position` `s`; the `x` spelling returns with the reserved coupling, O10) **compiled at `new Engine()` by a hand-rolled zero-dep parser** (`expr.rs`; `xprs` DECLINED — it would be the crate's first runtime library deps, miette+thiserror) into a postfix program run on a fixed 16-deep f32 stack (construction-bounded, zero per-frame alloc; `t` memoized once per object per frame; a time-driven `t` adds ONE trigger slot, the v1.3 arm/reconcile pattern verbatim). **Single-channel** (no `animate`/`oscillate` on the shaped prop); domain validated at construction by **per-source sampled spans** (`t`: exactly `[t0,t1]`; `position`: `[0, track_length]` — the spring-padded/chain-sampled rows left with the dropped coupling source, and re-attach with it). Determinism per source: **distance-`t` and `position` are pure in `self.position`** (scrub-exact); time-`t` = the 6.2 carve-out. Shaped `s` reuses the v1.4 anchor/cull-widening; shaped `lateral` feeds the `cz`-sort. New **O10** + **guarantee 13** (keyframes since landed as **1.7**, extending O8 — no collision; this entry **renumbers to the then-next version at its own landing**). Absent `shape` ⇒ **byte-identical to the pre-`shape` contract**. Binds at T3 of `scenery-shape-equation.md`. — **AMENDED 2026-06-28** (`scenery-idle-oscillation.md`, additive in place): a `SceneryObject` gains an optional **`oscillate`** map — six slots (every geometry prop **except `s`**), each an **`Oscillation { waveform, amplitude, period, phase }`** — a per-property **LFO** rendering `base + amplitude·wave(((self.time + phase) mod period)/period)`, a **pure fn of `self.time`** (no arm / reconcile / trigger store), **COMPOSED** onto the spring/base (`final = base + offset`, **C1** always-on). `sine` (default) / `triangle` are SEAMLESS at the wrap; it is **wall-clock** (runs at a standstill, freezes on pause) and so sits **outside** the 6.2 position-determinism guarantee, like the time driver. `scale` is **single-channel** (spring XOR osc) + a domain guard (`base − |amplitude| > 0`); the five unbounded props compose freely. `phase` in **seconds**. Absent `oscillate` ⇒ **byte-identical to 1.4**. New **O9** + **guarantee 12** extended; un-reserves perpetual oscillation (§9). Binds at T3 of `scenery-idle-oscillation.md`. — **AMENDED 2026-06-27** (`scenery-object-animation.md`, additive in place): rotation goes **3-axis** — `pitchDeg` / `rollDeg` join `rotationDeg` (guar. 10; `R = R_yaw·R_pitch·R_roll`, trading the world-up "standing billboard" invariant for free tilt) — and **all 7 geometry props animate**, including the object's **`s`** so it travels the road ("fixed anchor / render moves": the authored `s` stays the cull/sort/driver anchor, the cull widens by the max displacement — guar. 12). Absent the new fields ⇒ byte-identical to 1.3. Earlier in this amendment (1.3): any of a `SceneryObject`'s **`rotationDeg` / `scale` / `lateral` / `elevationM`** may carry an optional **`animate`** that springs the property `from → to` — a **damped oscillator in CLOSED FORM** (not numerically stepped), released by an **approach-distance trigger** `at` (`d = position − s`). Two **drivers**: **`distance`** (default) settles over `responseDistance` m as a pure fn of `self.position` (freezes when stopped, exact scrub); **`time`** settles over `responseDuration` s on a new `self.time` clock (continues while stopped), via a bounded **per-object trigger store** (set in `update`, reconciled in `seek` — the one runtime-state relaxation; the time-prop emit is then a fn of `(position, time, arm-history)`, scrub re-triggers). Curve engine is **internal Rust** (named presets; **no JS easing**), isolated for dev fine-tuning. Absent `animate`/`driver` ⇒ **byte-identical to 1.2** (6.1). New **O8** + **guarantee 12** + a `time()` accessor. Binds at T3 of `scenery-object-animation.md`. _Prior — **1.2.0-draft AMENDED 2026-06-23** (`scenery-atlas-cells.md`, additive in place): a `Sprite` gains an optional **`cellSpan: [cols, rows]`** (default `[1, 1]`) so a sprite may span a **rectangular block of atlas cells** (a fine grid serves a small cone *and* a tall tree / wide gantry without bloating every cell). Its UV is the **block's outer rect**, ½-texel inset **on the outer edges only** — the interior cell joins the block spans are **not** inset (the image flows continuously across them, else a multi-cell sprite gets internal seam-stripes). `cellSpan = [1,1]` ⇒ **byte-identical to 1.1** (the single-cell UV is unchanged). New **O7** (the block must fit the grid) + **guarantee 11**. Bound at T3 + **IMPLEMENTED 2026-07-05 (scenery-atlas-cells P1: `Sprite.cell_span`, `grid_cell_uv` block, O7)**._ _Prior — **1.1.0-draft AMENDED 2026-06-21** (`scenery-object-rotation.md`, additive): an optional **`rotationDeg`** (degrees, default `0`) **yaws the card about world-up** — `h(α) = right·cos α + tangent·sin α`, vertical stays world-up; `rotationDeg = 0` ⇒ **byte-identical to 1.0** (6.1); new **O6** + **guarantee 10**; roll/pitch reserved (§9)._ _Prior — **REDESIGNED 2026-06-16; OQ4 `discard`→blend 2026-06-17**:_ objects are an **explicit JS-authored list** of individual billboards (no WASM scatter, no `SceneSpan`/`SceneKind`), sprites are **grid indices** into a grid atlas (UV computed, not authored), the two kinds (roadside / overhead) collapse into **one uniform record**. Resolves OQ3; dissolves `SceneSpan`/`SceneKind`. Prior rulings hold: OQ1 (groundless → default whole-track field), OQ2 (elevation knob), OQ4 (alpha **blend**), OQ5 (`NEAREST`/no-mips), OQ6 (`scenery` board sector), OQ7 (always `÷scale`). Still a **draft — Tiger reviews**; binds at T3 of `roadside-objects.md` (+ the v1.1/v1.2 amender RFCs), frozen at `approved`. |
| **Role** | What an OpenAPI/Swagger doc is to an HTTP API, this is to the WASM engine — the **client reference** `apps/web/app/page.tsx` codes against to declare **scenery objects** and bind their sprite atlas. |
| **Server analog** | a `wasm.Engine` instance (`packages/wasm-engine`) |
| **Client** | `apps/web/app/page.tsx` |
| **Owner RFC** | `.claude/tasks/roadside-objects.md` (§§1–7; **K = 6**: ST0 spike · ST1 model · ST2 atlas · ST3 emit+pass · ST4 occlusion · ST5 scene) |
| **Depends on** | **`engine-scenery-field.v1.md`** — objects extends the *same* `EngineConfig` envelope and reuses its constructor mechanics (serde boundary, `from_parts`, atomic fail-loud) + the zero-copy seam. Implemented **after `roadside-field` is `approved`** (the field is the ground occluder + the proven `texImage2D` path). |
| **Shared-envelope note** | Two contracts now describe members of one `EngineConfig` (`fields[]` here `scenery`). The constructor envelope should eventually factor into an **`engine-construction.v*.md`** both reference (the field contract's §7 anticipated this). Flagged, not done. |

Engine facts verified against the working tree at `1912e79` + field F3: the field seam objects mirrors
(`emit_field_into`, `field_draw_ranges`, `fill_field_and_view`, `max_field_draw_bytes`) is in `lib.rs`;
`TRACK_HALF_WIDTH = 4.0` (`track.rs:18`). Re-verify at pickup (`feedback_renumber_grep_all_refs`).

---

## 1. Scope

**In scope (v1):** declaring **scenery objects** as the `scenery` member of the construction config,
plus binding their JS-owned sprite **atlas**. An object is a **textured billboard** (a quad), **never
camera-facing** (RFC §1/Decision 1). Its horizontal axis defaults to the road normal `N(s)` (face along
`T(s)`) and, since **v1.1**, may be **yawed about world-up** by `rotationDeg` (degrees) into any heading
in the road plane, and — since **v1.4** — **pitched / rolled** off world-up by `pitchDeg` / `rollDeg` (the full
3-axis rotation, §6.10; v1.4 trades the always-vertical "standing billboard" invariant for free tilt). The
**pivot** the rotation turns about is configurable — since **v1.x** (`scenery-rotation-origin.md`),
`rotationOrigin` (a 2-D in-plane point, CSS transform-origin convention, default foot-center) makes a rolled
card spin about its hub / a hinged edge / its top instead of only its foot (§6.10). External / facing-axis
pivots reserved (§9).

**Since v1.2** (`scenery-atlas-cells.md`): a sprite may span a **rectangular block of atlas cells** —
`cellSpan: [cols, rows]` (default `[1, 1]` = a single cell, byte-identical to v1.1) — so one fine grid
holds small and large sprites alike; its UV is the **block's outer rect**, inset on the outer edges only
(§4).

**Since v1.3** (`scenery-object-animation.md`): any geometric property (`rotationDeg`/`scale`/`lateral`/`elevationM`)
may **animate** — an optional `animate` spec springs it `from → to` as a **closed-form damped oscillator**, released by an
approach-distance trigger, driven by **distance** (default; a pure fn of `self.position`, freezes when stopped) or **time**
(a new `self.time` wall-clock that continues while stopped). Absent `animate`, every object is its v1.2 constant
(byte-identical, 6.1). **v1.5 adds perpetual/idle oscillation** (`oscillate` — a per-property LFO, composed onto the spring). **v1.7 generalizes `animate` to keyframes-with-momentum** (`from` + `keyframes: [{at, value}]`, the spring carrying `(value, velocity)` across each boundary; the v1 `from/to/at` desugars to the byte-identical `n = 1` chain). JS-supplied easing stays **reserved** (§9).

**Since v1.6 (draft)** (`scenery-shape-equation.md`): a **positional** prop (`s`/`lateral`/`elevationM`) may instead be
**derived** — `shape: { x, expr }` computes it each frame as `y = f(variable)`, the variable being the object's
**shared linear parameter track `t`** over an authored `[t0, t1]` range (distance-driven by default — the player's
position, not the wall clock; one-shot or `loop`; **two bindings on one `t` = a parametric curve** — heart /
butterfly / rose class, and the rainbow via the identity `lateral = t`), or the vehicle's **`position`**. (A third
source — coupling to another prop — was dropped at RFC OQ7; reserved.) Single-channel; grammar + caps in §4; O10 in
§5; guarantee 13.

**One uniform record — no scene-type scatter, no two kinds.** The client **predefines the placement
list in JS** (a tree line, a village, a gantry — generated however it likes) and registers it via the
config; WASM does **no scatter**. Each object is placed individually at `(s, lateral, elevation)`, and
the *same* record expresses everything:
- a **roadside object** — `lateral` offset to the side, `elevation 0` (on the ground);
- an **overhead sign** — `lateral 0` (over the road), `elevation = clearance` (you drive under it), a
  **wide sprite** (road-spanning comes from the sprite's world size).

"Overhead" is a **convention** (lateral 0 + lifted + wide sprite), not a distinct type.

**Out of scope (reserved — §9):** the field/ground (its own contract); WASM-side scatter / scene-type
generators (JS owns placement); meshes; lighting; collision; alpha-test **cutout** `discard`
(v1 uses **blend** — OQ4); `LINEAR`/mipmaps (OQ5); multiple atlases (v1 is one grid sheet);
post-construction mutation. *(The `÷scale` perspective-UV is **in** v1 — OQ7, mirrors the field.)*

---

## 2. Lifecycle — construction-time, immutable (shared with the field)

Identical to `engine-scenery-field.v1` §2: built **complete and immutable** from one
`new wasm.Engine(config)`; **no builder, no mutation window**. The **object list is JS-authored** and
passed in the config; at construction WASM **validates it, sorts it by `s`** (so the per-frame window
is a binary-search slice, like the road) and sizes the GL store — all at `new()`, full parity with the
road/field zero-copy seam. Construction is **atomic**: any error throws `JsError`, no engine.

*(v1.3: the **config** remains fully construction-immutable — `animate` specs are decoded and frozen at `new()` like every
other member. The `time` driver's per-object trigger store and the `self.time` clock are **runtime** state, *not* config —
derived like `position`, never authored or mutated by the client; §3, §6.12.)*

> **No WASM scatter.** The previous design's deterministic WASM scatter (PRNG + scene-type generators)
> is **removed** — placement is JS's job (RFC §2 superseded). The engine stays deterministic *at its
> boundary* (output is a pure function of the track + the fixed object list — guarantee 6.2);
> reproducible *scatter*, if wanted, is the client's concern (seed its own generator). This mirrors how
> JS already authors the polyline — placement data is **input**, not geometry; WASM still produces every
> vertex.

---

## 3. Operations

Objects add **no new operation** — they extend the **shared constructor** (`engine-scenery-field.v1`
§3.2) with a `scenery` config member, and reuse `track_length()`. The atlas is bound JS-side, never
crossing this API (§4).

**Since v1.3** (time-driven animation, §6.12): the engine gains a small **runtime** surface — a new `self.time` wall-clock
(seconds) that **`update(dt)` advances after its `paused` guard** (pause freezes it; a standstill — `velocity = 0`, playing
— does **not**), exposed by a **`time() → f32`** accessor (transport HUD); and **`seek(meters)` additionally reconciles the
per-object time-trigger store** (§6.12). These touch runtime state only — the **config stays construction-immutable** (§2).

**Construction order** (extends the field's):
1. Decode `polyline` (+`elevation`) → samples; resolve field `null` ends.
2. Validate `fields` (E1–E4), then **`scenery`** (O1–O5, §5), table order, **atomic**.
3. **Sort** `scenery.objects` by `s`; store the sprites table + the atlas grid.
4. Size road / field / **scenery** GL stores; build complete.

---

## 4. Schemas

```ts
// objects do NOT use Side — `lateral` is signed. SceneKind / SceneSpan are GONE.
export interface Sprite {                   // a used atlas cell (or block): its world size (UV comes from the grid)
  sprite: number;                           // grid index of the block's TOP-LEFT cell, 0 ≤ sprite < cols*rows — identity AND (via grid) the UV origin
  worldSize: [number, number];              // [width_m, height_m] — semantic, author-set (tree ≠ cone ≠ gantry)
  cellSpan?: [number, number];              // v1.2 — [spanCols, spanRows] block size, default [1,1] = single cell; UV = the block's outer rect (§4)
}
export interface SceneryObject {            // one billboard, placed individually by JS
  s: number;                                // arc-length along the road (0 ≤ s ≤ track_length)
  lateral: number;                          // SIGNED metres from the centreline (− left, + right; 0 = over the road)
  sprite: number;                           // grid index into the atlas (joins to a Sprite)
  elevationM?: number;                      // default 0 — lift above the shoulder ground; signed
  scale?: number;                           // default 1 — multiplier on the sprite's worldSize
  rotationDeg?: number;                     // default 0 — YAW about world-up, degrees (+ = CW from above: right→tangent)
  pitchDeg?: number;                        // v1.4 — default 0 — PITCH about the card's right axis (tilt top forward/back)
  rollDeg?: number;                         // v1.4 — default 0 — ROLL about the card's facing normal (tilt in its own plane)
  rotationOrigin?: [number, number];        // v1.x (draft) — the PIVOT the 3-axis rotation turns about, CSS transform-origin
                                            // convention: originX ∈ [0,1] (0 left, .5 center, 1 right), originY ∈ [0,1] (0 foot,
                                            // 1 top). Default [0.5,0] = foot-center ⇒ byte-identical (cancels at zero rotation).
                                            // Bounded to the card (O11); STATIC (not animatable — the angles animate, not the pivot)
  animate?: SceneryAnimation;               // v1.3 — optional per-property springs; absent ⇒ all constants (byte-identical, 6.1/12)
  oscillate?: SceneryOscillation;           // v1.5 — optional per-property idle LFO, COMPOSED onto animate/base (C1); absent ⇒ byte-identical
  shape?: SceneryShape;                     // v1.6 (draft) — optional derived positional props y = f(x) (§6.13); absent ⇒ byte-identical
}
// v1.3 — declarative spring animation (closed-form, distance- or time-driven; §6.12, RFC scenery-object-animation.md)
export type SpringPreset    = "gentle" | "wobbly" | "stiff" | "noWobble";  // sets overshoot character ζ (internal-Rust (k,c) table)
export type AnimationDriver = "distance" | "time";                          // default "distance" (byte-identical when absent)
export interface SpringConfig {
  preset?: SpringPreset;                    // default "gentle"
  responseDistance?: number;                // METRES  — settle scale when driver = "distance"; default 15
  responseDuration?: number;                // SECONDS — settle scale when driver = "time";     default 1.0
}
// v1.7 — keyframes-with-momentum (scenery-animation-keyframes.md). A property may chase a SEQUENCE of targets;
// the spring carries (value, velocity) across each boundary for C¹ momentum (the case a bézier can't author).
export interface Keyframe { at: number; value: number; }   // a spring TARGET released at `at` (lags/overshoots; not a waypoint)
export interface PropertyAnimation {
  driver?: AnimationDriver;                 // "distance" (default) | "time". A MULTI-keyframe chain is distance-only (O8; time reserved, OQ4).
  from: number;                             // rest value (value₀), held before the first release
  // ONE of two authoring shapes, both lowered to the same closed-form keyframe chain:
  keyframes?: Keyframe[];                    // NEW: 1..=8 sorted targets (strictly ascending `at`). The spring chases each on [at_k, at_{k+1}).
  to?:   number;                            // LEGACY (desugar): the single target; with `at`, becomes keyframes=[{at, to}] — byte-identical to the v1 two-state.
  at?:   number;                            // LEGACY arming trigger — approach distance d (= position − s). distance: default −responseDistance; time: default 0.
  config?: SpringConfig;                     // ONE config per chain (OQ3): a shared L makes the carried dy/du transfer rescale-free across boundaries.
}
export interface SceneryAnimation {         // each entry optional — only animated properties appear
  rotationDeg?: PropertyAnimation;          // yaw
  pitchDeg?:    PropertyAnimation;          // v1.4
  rollDeg?:     PropertyAnimation;          // v1.4
  scale?:       PropertyAnimation;
  lateral?:     PropertyAnimation;
  elevationM?:  PropertyAnimation;
  s?:           PropertyAnimation;          // v1.4 — springs the RENDERED position; authored `s` stays the cull/sort/driver anchor (6.12)
}
// v1.5 — idle oscillation (a per-property LFO; §6.12, RFC scenery-idle-oscillation.md). Composed onto animate/base: final = base + amplitude·wave.
export type Waveform = "sine" | "triangle";  // default "sine"; both SEAMLESS at the mod-period wrap (sawtooth/square reserved)
export interface Oscillation {
  waveform?: Waveform;                       // default "sine"
  amplitude: number;                         // peak offset from base (prop units: deg / m / scale-factor)
  period:    number;                         // SECONDS per cycle (> 0)
  phase?:    number;                         // SECONDS offset, default 0 — desyncs identical objects
}
export interface SceneryOscillation {        // SIX slots — every geometry prop EXCEPT s (s not oscillatable, OQ5)
  rotationDeg?: Oscillation;
  pitchDeg?:    Oscillation;
  rollDeg?:     Oscillation;
  scale?:       Oscillation;                 // single-channel: NOT alongside an `animate.scale` spring; base − |amplitude| > 0 (O9)
  lateral?:     Oscillation;
  elevationM?:  Oscillation;
}
// v1.6 (draft) — equation-shaped derived props (§6.13, RFC scenery-shape-equation.md). A shaped prop is computed
// EACH FRAME as y = f(variable); the variable source is the object's shared parameter track `t` or the vehicle's
// `position` (a drafted third source — coupling to another prop — was DROPPED at RFC OQ7; reserved).
// TWO+ props bound to the same `t` = a PARAMETRIC curve.
// Grammar (compiled at the DECODE BOUNDARY inside `new Engine()` by the hand-rolled zero-dep `expr.rs`;
// caps ≤8192 chars / ≤2048 tokens / ≤4096 instrs / stack ≤16 (re-scaled 32× 2026-08-03) — parse/caps
// throw at decode with the `expr` key,
// the cross-field rules are O10's — §5):
//   input := ["y" "="] expr;  ops + − * / ^ (right-assoc), unary minus (below ^: -x^2 = -(x^2)), parens,
//   implicit multiplication (3x, 2t, cos(2t) — precedence ≡ '*');  atoms: number (no sci-notation),
//   the variable — spelling MUST match the source (t-track t · position s; the x spelling returns with the
//   reserved coupling; mismatch/mixed ⇒ O10. RFC OQ4 ✅ resolved: strict, diverging from the aliases rec), pi,
//   sin|cos|sqrt|abs|exp|sign( expr )   — the v1 starter set (RFC OQ2; sign(0) = 0)
export type ShapeVar = "t" | "position";     // v1 sources. "t" = the shared track below (distance-driven by
                                             //   default — the player's position); "position" = the vehicle's raw
                                             //   arc-length ("user's s"). The coupling values ("s"/"lateral"/
                                             //   "elevationM" — another prop's resolved value) were DROPPED at
                                             //   RFC OQ7: reserved, additive re-add.
export interface ShapeParam {                // required iff some binding uses x:"t"; ONE per object (shared)
  range: [number, number];                   // [t0, t1], finite, t0 < t1 — the authored domain (e.g. [0, 6.2832])
  driver?: AnimationDriver;                  // "distance" (default) | "time" — the v1.3 vocabulary
  at?: number;                               // arming approach distance d = position − s (both drivers); default 0
  over: number;                              // > 0 — metres (distance) / seconds (time) one LINEAR sweep spans
  loop?: boolean;                            // default false — true: u wraps (rem_euclid) instead of holding at 1;
}                                            //   seamless iff curve(t0) = curve(t1); an open curve jumps (documented)
                                             // t = t0 + u·(t1 − t0);  raw = (drv − at)/over;  u = 0 before the trigger;
                                             // one-shot: u = min(raw, 1) → holds t1;  loop: u = raw.rem_euclid(1)
export interface ShapeBinding {
  x: ShapeVar;
  expr: string;                              // e.g. "y = 16*sin(t)^3" — authored in the props' own world units
}
export interface SceneryShape {              // THREE shaped slots (v1); each single-channel (O10)
  t?: ShapeParam;                            // the shared parameter track for x:"t" bindings
  s?:          ShapeBinding;
  lateral?:    ShapeBinding;
  elevationM?: ShapeBinding;
}
export interface SceneryConfig {
  atlas:   { cols: number; rows: number; pxWidth: number; pxHeight: number };  // grid sheet (atlasId 0); UV = f(sprite, grid) + ½-texel inset
  sprites: Sprite[];                         // world size per used grid index
  objects: SceneryObject[];                  // the explicit placement list (JS predefines it)
}
// EngineConfig (shared) gains one optional member:
export interface EngineConfig {
  polyline: string;
  elevation?: string | null;
  fields?: FieldSpan[];
  scenery?: SceneryConfig;                   // absent ⇒ no objects (byte-identical baseline, 6.1)
}
```

```rust
// (§4 Rust blocks show the original serde derives; serde was since removed — engineconfig-decoder `529e462`.
//  The live shape is decoded by the hand-rolled `decode.rs` (js-sys). `cellSpan` decodes via opt_u32_array::<2>
//  default [1,1], the `dividerColor` opt_f32_array twin — NOT #[serde(default)].)
pub struct Sprite {
    sprite: u16,
    world_size: [f32; 2],
    cell_span: [u32; 2],   // v1.2 — [spanCols, spanRows]; absent ⇒ [1, 1] (single cell, byte-identical)
}

// v1.3: SceneryObject is no longer Copy (it owns an optional SceneryAnimation). Decoded by the hand-rolled
// decode.rs (js-sys) — `animate` + its nested specs decode via the opt_*/struct helpers, the cellSpan/dividerColor twin.
pub struct SceneryObject {
    s: f32, lateral: f32, sprite: u16,
    elevation_m: f32,                  // 0.0 = on the ground
    scale:       f32,                  // 1.0
    rotation_deg: f32,                 // 0.0 = down-road facing (v1.1 yaw)
    pitch_deg: f32,                    // v1.4 — 0.0 = upright; tilt top forward/back (about the card's right axis)
    roll_deg: f32,                     // v1.4 — 0.0 = upright; tilt in the card's plane (about the facing normal)
    animate: Option<SceneryAnimation>, // v1.3 — None ⇒ all properties constant (byte-identical, 6.1/12)
}

// v1.3 — closed-form spring specs (internal Rust). The (k,c)/ζ table + γ_u + regime math live ISOLATED in `spring.rs`
//   (the §6.12 / §1-BLOCKING "test behind a seam"), so a dev fine-tunes presets/curves there with no ripple (OQ4/OQ5).
#[derive(Clone, Copy)] enum Driver { Distance, Time }                    // absent ⇒ Distance
#[derive(Clone, Copy)] enum Preset { Gentle, Wobbly, Stiff, NoWobble }   // → (k, c) in spring.rs; absent ⇒ Gentle
pub struct PropertyAnimation {
    driver: Driver,
    from: f32, to: f32,
    at: f32,                           // approach-distance arm trigger (default −response_distance | 0, by driver)
    preset: Preset,
    response_distance: f32,            // metres  (distance driver); default 15
    response_duration: f32,            // seconds (time driver);     default 1.0
}
pub struct SceneryAnimation {          // each Option — only animated properties are Some
    rotation_deg: Option<PropertyAnimation>,  // yaw
    pitch_deg:    Option<PropertyAnimation>,  // v1.4
    roll_deg:     Option<PropertyAnimation>,  // v1.4
    scale:        Option<PropertyAnimation>,
    lateral:      Option<PropertyAnimation>,
    elevation_m:  Option<PropertyAnimation>,
    s:            Option<PropertyAnimation>,  // v1.4 — the rendered position (anchor = authored s; 6.12)
}

// v1.6 (draft) — the shape channel. `expr` is COMPILED at decode/validate into a postfix `ExprProgram`
// (hand-rolled parser, expr.rs — ZERO new runtime deps; `xprs` declined). The string never lives in the engine;
// depth/length are construction-bounded (O10) so per-frame eval is a fixed-stack loop, zero allocation.
// `t` is resolved ONCE per object per frame; a time-driven `t` adds ONE trigger slot (the v1.3 pattern verbatim).
enum ShapeVar { T, Position }                // Prop(PropKind) — the coupling source — dropped at RFC OQ7 (reserved)
pub struct ShapeParam { range: [f32; 2], driver: Driver, at: f32, over: f32, looped: bool }   // linear sweep;
                                             // looped ⇒ rem_euclid wrap (TS `loop` — renamed: Rust keyword)
pub struct ShapeBinding { x: ShapeVar, program: ExprProgram }
pub struct SceneryShape {
    t:           Option<ShapeParam>,         // shared by every x:"t" binding
    s:           Option<ShapeBinding>,
    lateral:     Option<ShapeBinding>,
    elevation_m: Option<ShapeBinding>,
}
// SceneryObject gains: shape: Option<SceneryShape>   (None ⇒ byte-identical, 6.1/13)

#[derive(serde::Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AtlasGrid { cols: u32, rows: u32, px_width: u32, px_height: u32 }  // px_* → the ½-texel UV inset (§4)

#[derive(serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SceneryConfig {
    atlas: AtlasGrid,
    #[serde(default)] sprites: Vec<Sprite>,
    #[serde(default)] objects: Vec<SceneryObject>,
}
// EngineConfig gains: #[serde(default)] scenery: Option<SceneryConfig>
// NO SceneKind, NO SceneSpan, NO Placement enum, NO scatter PRNG, NO Side dependency.
```

**Sprite identity = grid index; UV is computed (½-texel inset).** The atlas is a uniform `cols × rows`
grid; a sprite is its **cell index** (row-major). The renderer derives the UV rect — never
hand-authored. ⚠ The naive bound `(col+1)/cols` lands **exactly on the next cell's first texel**, so it
**bleeds the neighbour sprite** at the seam — the §12 grid-atlas hazard, and the one `NEAREST` does
*not* dodge (under blend a neighbour's edge texel would composite in as a faint ghost). So the UV insets **half a texel** into the
cell (needs the atlas pixel size, carried in `atlas`):
```
cellPx = pxWidth / cols                              (texels per cell in x; y analogous from rows/pxHeight)
col0 = sprite % cols ,  row0 = sprite / cols          (the block's TOP-LEFT cell; integer division)
[sc, sr] = cellSpan                                   (v1.2; default [1, 1])
u0 = (col0·cellPx + 0.5)/pxWidth ,  u1 = ((col0 + sc)·cellPx − 0.5)/pxWidth      (v0,v1 analogous, row0 + sr)
```
**v1.2 multi-cell — inset the OUTER edges only.** The `+0.5`/`−0.5` insets apply to the **four outer
edges of the block** (the formula above, with `col0 + sc`). The **interior** cell joins a multi-cell
block spans are **NOT** inset — the texels flow continuously across them, so a `2×2` sprite reads as one
continuous image; insetting each interior boundary would stripe a half-texel seam into the sprite's
middle. The formula gives this for free: it computes only the block's *outer* `[u0, u1] × [v0, v1]`, so
interior boundaries never appear. `cellSpan = [1, 1]` ⇒ `u1 = ((col0+1)·cellPx − 0.5)/pxWidth` —
**literally v1.1's single-cell expression**, byte-identical (guarantee 11).
*(Alternative — keep `atlas` pixel-free `{cols,rows}` and require a ≥1 px **transparent gutter** between
cells; the bleed then lands on transparent texels (alpha 0 → they contribute nothing to the blend). The inset is preferred — robust,
no authoring discipline. Inset-vs-gutter is a small T3 sub-choice.)*
`worldSize` (metres) is the one datum the grid can't give (semantic), so `sprites[]` declares it per
used index; the drawn quad is `worldSize × object.scale`. A wide sprite at a wide `worldSize` with
transparent margins reads correctly — blend composites those margins to nothing (alpha 0), so they vanish (no stretch artifact).

**Atlas model.** v1 is **one** JS-owned grid sheet (`atlasId 0`), RGBA, bound once → one `drawArrays`
(the field's bucket pattern, here `N = 1`). Multiple atlases are a **reserved** extension (§9) — the
renderer already buckets.

> **NPOT-legal** (contrast the field). Sub-rect sampling with `CLAMP_TO_EDGE` + `NEAREST` + no mipmaps
> (OQ5) means WebGL-1's NPOT restriction (which bites only `REPEAT`/mips) does **not** apply — the
> sprite sheet needs **no power-of-two** dimensions, unlike the field's `REPEAT` tile.

---

## 5. Errors (fail-loud — Core Principle 3)

Every error **throws `JsError` at `new Engine(...)`**, atomic, never deferred. **Structural** (serde:
missing `atlas`/`cols`, wrong type, unknown key) throws first. **Domain (O1–O5)** in table order:

| # | condition | message shape |
|---|---|---|
| O1 | `atlas.cols/rows/pxWidth/pxHeight < 1`, or `pxWidth % cols ≠ 0` / `pxHeight % rows ≠ 0` (cells must be whole texels) | `scenery atlas: cols/rows/px ≥ 1 and px divisible by cols/rows` |
| O2 | a `sprites[]` entry: `sprite ≥ cols*rows`, a duplicate `sprite`, or `worldSize ≤ 0`/`NaN` | `scenery sprite {i}: index out of grid / duplicate / bad size` |
| O3 | an `object.sprite` not declared in `sprites[]` (the join key) | `scenery object: sprite {i} not declared` |
| O4 | `object.s < 0`, `> track_length()`, or `NaN`; or `lateral`/`elevationM` `NaN` | `scenery object: s {s} out of [0, {len}] / NaN field` |
| O5 | `object.scale ≤ 0` or `NaN` | `scenery object: scale must be > 0` |
| O6 | `object.rotationDeg` non-finite (`NaN` / `±∞`) — any finite degree is legal (heading wraps mod 360, no range clamp) | `scenery object: rotationDeg must be finite` (code `SCENERY_ROTATION`) |
| O7 | **(v1.2)** a `sprites[]` entry whose `cellSpan` block overflows the grid (`col0 + cellSpan[0] > cols`, `row0 + cellSpan[1] > rows`, or a `cellSpan` component `< 1`) — extends O2's sprite-entry check | `scenery sprite {i}: cellSpan block out of grid` (code `SCENERY_SPRITE`) |
| O8 | **(v1.3; extended v1.7 keyframes)** a `PropertyAnimation` with non-finite `from` or `responseDistance`/`responseDuration` `≤ 0`/non-finite; **or** a keyframe count outside `1..=8`; **or** any live keyframe `at`/`value` non-finite; **or** the live `at`s not **strictly ascending**; **or** a **multi-keyframe chain (`n ≥ 2`) on the `time` driver** (time-keyframes reserved, OQ4). A `> 8`-keyframe array is rejected earlier, at the **decode boundary** (the bounded-config guard, before allocation). | `scenery object {i}: bad animation spring (finite from + response > 0; keyframes 1..8, finite, strictly ascending; multi-keyframe ⇒ distance)` (code `SCENERY_ANIM`) |
| O9 | **(v1.5)** an `Oscillation` with non-finite `amplitude`/`phase`, or `period ≤ 0`/non-finite; **or** `scale` BOTH sprung and oscillating (single-channel); **or** an oscillating `scale` with `base − \|amplitude\| ≤ 0` (would invert/collapse the card) | `scenery object {i}: bad idle oscillation (finite amplitude/phase, period > 0; scale single-channel & base − \|amp\| > 0)` (code `SCENERY_OSC`) |
| O10 | **(v1.6 draft)** a `ShapeBinding` whose **variable spelling mismatches the declared source** (`t`-track ⇒ `t`, `position` ⇒ `s`; the `x` spelling has no v1 source); a shaped prop that ALSO carries `animate`/`oscillate` (single-channel); a `t` mismatch (a `ShapeParam` with no `x:"t"` binding, or an `x:"t"` binding with no `ShapeParam`); a `ShapeParam` with non-finite `range`, `t0 ≥ t1`, non-finite `at`, or `over ≤ 0`/non-finite *(`at` added at build — a NaN `at` would poison `resolve_shape_t` past the domain sampler, a silent garble)*; a **distance**-driven `ShapeParam` whose worst-case sweep overflows f32 — `(track_length + \|at\|)/over` must be finite *(added at build: a finite-but-subnormal `over` passes the naive row, yet the infinite raw it produces turns the looped `rem_euclid` wrap into NaN; the time driver's clock is construction-unbounded, so its residual saturates AT the wrap to `t1` instead — never NaN)*; or an `f` non-finite at any sampled point of the variable's reachable span (N = 257; **1025 for `position`**; per-source: `t` exactly `[t0, t1]`; `position` over `[0, track_length]`). **A parse/caps/mixed-spelling failure (≤8192 chars / ≤2048 tokens / ≤4096 instrs / eval stack ≤16) throws EARLIER, at the decode boundary** with the failing key — the expression is COMPILED at decode so the string never enters the engine (the O8 `> 8`-keyframes bounded-config precedent; an expression's parseability is its type-validity, the `Side`/anchor rule) | `scenery object {i}: bad shape (spelling/single-channel/t-pairing/t-spec/domain)` (code `SCENERY_SHAPE`); parse/caps ⇒ the decode key (`expr`) |
| O11 | **(v1.x draft, scenery-rotation-origin)** `rotationOrigin` non-finite, **or** `originX ∉ [0,1]`, **or** `originY ∉ [0,1]` — the pivot must lie ON the card. Unlike O5/O6 this range is **load-bearing, not a convenience clamp**: an off-foot pivot translates the card off its foot-keyed `cz` sort/cull anchor, and `[0,1]×[0,1]` keeps that translation ≤ card-size (the residual a yawed card already lives with — 6.10/OQ3). Rejected loud, not clamped. | `scenery object {i}: rotationOrigin must be finite and within [0,1]×[0,1]` (code `SCENERY_ORIGIN`) |

**Unknown `driver` / `preset` string ⇒ a decode-boundary error, not O8.** Like `side` or a text label's
`anchor`, a spring enum's *validity is its type* (§4): an unknown value cannot be stored as an
`AnimationDriver` / `SpringPreset`, so it is rejected at the **decode boundary** (a field-key error) and never
reaches the `SCENERY_ANIM` domain check. It is still a build-time, atomic, fail-loud construction throw (the
`Side` precedent); only the error *channel* differs (a field key, not the `SCENERY_ANIM` code). The
implementation took this **Path B** (parse-at-decode) over carrying raw strings to O8 — flagged for in-review
ratification (the RFC's debt `D`).

**No `lateral` magnitude rule** — objects may sit anywhere: beside the road (`abs(lateral) > HALF_WIDTH`),
at the edge, or **over it** (`lateral 0`, the overhead case). The old "must be outside the edge"
constraint is **gone** (it contradicted overhead). **Objects may overlap freely** — each is a separate
quad composited back-to-front (guarantee 6), so overlaps resolve correctly (no overlap error). All these are build-time-author
programming errors (`feedback_build_time_input_not_untrusted`) — caught loud, no runtime recovery.

---

## 6. Behavioural guarantees

1. **Byte-identical baseline.** `scenery` absent ⇒ road + field bytes/pixels are byte-for-byte today's;
   the object pass emits nothing, its draw skipped.
2. **Determinism + immutability** (Core Principle 13). The engine's output is a pure function of
   `(track, the fixed object list)` — `cargo test`-able behind a `&self` emit seam (which tests the
   *riskier* projection/billboard geometry, not placement arithmetic). The list is **JS-authored, fixed
   at construction** (no mutation path); any *scatter* reproducibility is the client's concern (the
   engine owns no PRNG). **(v1.3 qualifier:** distance-driven animation stays fully within this — still a pure function of
   `(track, objects, self.position)`. A **time**-driven property additionally depends on `(self.time, arm-history)` — the
   runtime trigger store mutated in `update` / `seek` (§3, §6.12) — so it is deterministic only *given the update/seek
   history*; FACT-pin it with those inputs fixed. See guarantee 12.)
3. **Depth / occlusion** (Foundations §9). Every vertex carries `a_scale = CAMERA_DEPTH/cz` →
   `gl_Position.z = depthNdc(a_scale)` (`w = 1`) for the depth **test**; the pass runs `depthMask(false)`
   (guarantee 6), so objects are **tested against** rendered geometry but **write no depth of their own**.
   Occlusion is per-pixel: an object **over the road** (`lateral 0`) has its *lower* body occluded by the
   road's own (already-written) depth where they overlap on screen, while its *elevated* body projects
   above the crest silhouette and correctly **peeks** (drawn against sky); one **beside the road** is
   occluded by the field (guarantee 9).
4. **Render order — objects draw LAST**, after the field's horizon **sky-overpaint** (`webgl.ts`
   render(): clear-ground → road → field → sky-overpaint → **objects**). Load-bearing: the overpaint is
   a colour-only clear of the band above the horizon, so objects drawn before it would be erased —
   tree-tops over a crest and *entire* overhead gantries. Depth survives the overpaint, so drawing last
   still occludes correctly. *(Renderer-owned; documented as a dependency.)*
5. **Fixed down-road facing** (RFC §1). Horizontal axis = road normal `N(s)`, face along `T(s)`;
   **camera-independent** (no `Camera::right()`). Exactly face-on only on a straight; angles on a bend,
   edge-on as you draw level (accepted).
6. **Alpha blend** (OQ4 — 2026-06-17, reversed from `discard`). The fragment outputs the texel unchanged
   (`gl_FragColor = texture2D(…)` — no `discard`, no branch); the renderer enables `BLEND`
   (`SRC_ALPHA, ONE_MINUS_SRC_ALPHA` — straight-alpha *over*, matching the non-premultiplied upload) and
   runs the pass with `depthMask(false)`. Objects draw **back-to-front** — a valid order always exists (flat billboards don't interpenetrate, so
   RTR p.203's no-correct-order case can't arise); v1 computes it over the small visible window, **reverse-s**
   (the reverse of the field's near→far walk) being zero-cost and exact on a straight, with a
   **`cz = dot(ray, forward)` sort** (cheap — `N_visible` is small; keyed on the buffer's OWN depth metric,
   not Euclidean camera distance, which can disagree at large lateral offset) the order-correct fallback where
   the road bends (s-order and view-depth diverge there; ST3/ST4 chooses + verifies). Blend preserves the
   atlas's anti-aliased fringe (≈45k texels, 4.3%, at partial alpha — a `0.5` cutout would re-harden them
   into a crawling staircase) and is **branchless** (`feedback_shader_branching` — no carve-out). Occlusion
   is intact (guarantee 3): the depth **test** stays on and opaque geometry already wrote depth; only the
   object pass's own depth **write** is suppressed. The pass **restores `depthMask(true)` after** — the write-mask
   also gates `gl.clear(DEPTH_BUFFER_BIT)`, so a leftover `depthMask(false)` no-ops the *next* frame's depth
   clear → depth corrupts from frame 2 (caught by a scenery-*present* GL-spy / frame-2 check, not the absent
   baseline, where the pass never runs). Cutout `discard` reserved (§9).
7. **One uniform record — `base.y = ground + elevation`** (OQ2). `base = C(s) + N(s)·lateral` (signed
   `lateral`); `base.y = sample(s).center.y + elevationM` (default 0 = on the ground; positive lifts;
   negative drops toward true off-road ground). The quad is `sprite.worldSize × scale`, faces `T(s)`.
   **Overhead = a convention**: `lateral 0` + `elevationM = clearance` + a wide sprite — no separate type.
8. **Grid atlas, index sprites, NPOT-legal** (OQ5). One JS-owned grid sheet; a sprite is a grid **index**
   (identity + computed UV, ½-texel-inset so neighbour cells don't bleed — §4); `worldSize` per sprite
   × per-object `scale`. RGBA + `CLAMP_TO_EDGE` +
   `NEAREST` + no mips ⇒ no POT requirement, and the §12/§13 sampling hazards (black fringe, mip-coverage
   collapse) **cannot occur** — they are `LINEAR`/mip artifacts, dodged by `NEAREST`/no-mips (independent
   of blend-vs-cutout; blend composites correctly via straight alpha — guarantee 6). One bind + draw
   (multi-atlas reserved). `LINEAR`+mips reserved (§9).
9. **Groundless spans — accept + document** (OQ1). The depth test hides a behind-crest object only where
   rendered geometry wrote nearer depth. **The whole-track `width: Infinity` field is the recommended
   default scene** (`fields: []` still = bare road), so ground is everywhere in the normal path and a
   behind-crest object cannot leak. A leak requires deliberately leaving a field gap under scenery over a
   crest. Enforcement / horizon-clip reserved (§9).
10. **Rotation — 3-axis yaw / pitch / roll** (v1.1 yaw; **v1.4** adds pitch + roll, `scenery-object-animation.md`).
   The card carries three angles (degrees, default 0): **`rotationDeg`** = YAW about world-up, **`pitchDeg`** =
   PITCH about the card's right axis (tilts the top forward/back), **`rollDeg`** = ROLL about its facing normal
   (tilts the card in its own plane). They compose as `R = R_yaw · R_pitch · R_roll` applied to the card's local
   frame (ê_x = right = N(s), ê_y = world-up, ê_z = tangent = T(s)), pivoting about the base foot-center
   `C(s) + N(s)·lateral`; a corner is `foot + lx·right' + ly·up'` over the rotated card axes. At **all three = 0**
   this is the pre-rotation `center + N·(lateral ± half_w)` **byte-for-byte** (guarantee 6.1, tested by
   `rotation_zero`); at **pitch = roll = 0** with **any yaw** it reproduces the v1.1 `h(α) = right·cos α + tangent·sin
   α` up to floating-point **association** (≤ 1 ULP — the same math, regrouped — so a *rotated* card's exact bytes
   are not promised, only its geometry). **v1.4 deliberately surrenders v1.1's
   world-up "standing billboard" invariant** — pitch/roll tilt the vertical axis off world-up (the §13
   bottom-anchored illusion no longer holds for a tilted card; this is the reason they were reserved, now wanted).
   All three are **animatable** (guarantee 12). Determinism holds (`R` is a pure fn of the fixed angles).
   Everything else — `elevationM`, `scale`, the grid UV (8), the `cz` back-to-front sort (6, keyed on the
   rotation-independent **base**), the depth test (3), the blend pass (6) — is **untouched**; rotation moves only
   the four corner offsets.
   **The pivot is configurable — `rotationOrigin`** (v1.x draft, `scenery-rotation-origin.md`). The whole `R`
   pivots about `rotationOrigin` (CSS transform-origin convention: `originX ∈ [0,1]`, `originY ∈ [0,1]`, in the
   card's own plane) instead of the welded foot. Implemented as a translation of each corner —
   `corner = foot + lx·right' + ly·up' + Δ`, `Δ = px·(N(s)−right') + py·(up−up')` with `(px, py)` the origin in
   card-local metres — so at **zero rotation** `right' = N(s)`, `up' = up` exactly ⇒ `Δ = 0` ⇒ **byte-identical
   for ANY origin** (the pivot moves only a *rotated* card), and at the default **`[0.5, 0]`** (foot-center)
   `px = py = 0` ⇒ `Δ = 0` ⇒ the v1.4 foot-pivot emit **byte-for-byte**. `rotationOrigin` is **STATIC** (the
   angles animate; the pivot they turn about does not). The origin is **bounded to the card** (**O11**) so the
   off-foot translation stays ≤ card-size — the same small-window `cz`-sort/cull residual a yawed card already
   leaves (6.10/OQ3, the sort *key* on the base is unmoved); external / facing-axis (ê_z) pivots reserved (§9).
11. **Multi-cell sprites — block UV, byte-identical at `[1,1]`** (v1.2, `scenery-atlas-cells.md`). A
   sprite's optional `cellSpan: [sc, sr]` (default `[1, 1]`) makes it span an `sc × sr` block of cells
   from its `sprite` **top-left** cell index; the UV is the block's **outer** rect, ½-texel inset **on the
   outer edges only** — the interior cell joins the block spans are **not** inset (§4), so the block reads
   as one continuous image (per-join insetting would seam-stripe it). The drawn quad is still
   `worldSize × scale` — **one quad, no extra verts or draw**; only the UV rect widens. `cellSpan = [1, 1]`
   ⇒ the v1.1 single-cell UV **byte-for-byte** (the formula collapses to `(col0+1)`). **O7** rejects a block
   that overflows the grid. Everything else — the emit, blend (6), projection, depth (3), the `÷scale` UV
   (8), rotation (10) — is untouched; multi-cell moves only the UV rect's right/bottom bound.
12. **Animation — closed-form springs, distance- or time-driven** (v1.3, `scenery-object-animation.md`). A property with an
   `animate` spec is a **damped-harmonic-oscillator evaluated in CLOSED FORM** — a pure value function `eval(spec, drv)`,
   *never* numerically stepped (RFC Design §2; determinism intact). It springs `from → to`, released by an
   **approach-distance trigger** (`d = position − s` crossing `at`), eased by a preset's ζ over a normalized variable
   (the `γ_u = 4` settle convention; the `(k,c)`/ζ table + regime math isolated in `spring.rs` for dev fine-tuning — OQ5).
   Two **drivers**:
   - **`distance`** (default) — `drv = d`, settles over `responseDistance` metres; a **pure function of `self.position`**, so
     it **freezes when the vehicle is stopped** and the studio **scrubs it exactly both directions** (state-based).
   - **`time`** — the distance trigger **arms** the spring (records `τ_trigger = self.time` in a bounded **per-object trigger
     store**), then `drv = self.time − τ_trigger` settles over `responseDuration` seconds on the new `self.time` clock — so it
     **continues while the vehicle is stopped** ("finishes as you pull up"). This is the one deliberate runtime-state
     relaxation: arming runs in `update`, the store is **reconciled in `seek`** (scrub *back* before the trigger un-arms;
     *across* it arms-at-now; an in-region nudge **holds** `τ_trigger`), so a time prop is a function of
     `(position, time, arm-history)` — deterministic given that history (FACT-gate-able), but its scrub **re-triggers**
     rather than reproducing play-through timing.
   v1.3 is **two-state monotone** — `from → to`, then **holds `to`** after passing (no return, no pulse). **v1.7**
   (`scenery-animation-keyframes.md`) generalizes this to a **keyframe chain** — `from` + `keyframes: [{at, value}]`
   (1..=8, **distance-only for `n ≥ 2`**): the spring chases each target in turn, **carrying `(value, velocity)`
   across every boundary** for C¹ **momentum** (the value lags/overshoots each target — the case a bézier can't
   author). Evaluated as a **forward-carried closed-form chain** (the per-boundary states precomputed once at
   construction, the `max_s_displacement` grain; per-frame eval is **`O(log K)`** — binary-search the active segment
   + one closed-form solve), still a **pure, deterministic, scrubbable fn of the driver**. The v1 `from/to/at`
   **desugars to the `n = 1` chain — byte-identical** (one evaluator; the two-state is data, not a branch). **The
   FINAL keyframe value is reached BYTE-EXACT** once the driver passes the last segment's settle distance
   (held-forever target + the `SETTLE_EPS` snap) — an INTERMEDIATE value is exact only if its dwell ≥ the settle
   distance, else the momentum carries through (by design). **Since v1.4 all
   SEVEN geometric properties** (`rotationDeg` / `pitchDeg` / `rollDeg` / `scale` / `lateral` / `elevationM` / `s`) may
   animate; the machinery is **open-for-extension** for future properties (PRINCIPLES.md §14/§28 — additive). Curve logic is
   **internal Rust** — **no JS-supplied easing** (§9). Absent an `animate` spec (or `driver`), the property is its constant —
   **byte-for-byte** guarantee 6.1. **The `s` property is special** (v1.4): it springs the object's **rendered** road
   position, but the authored `s` stays the **fixed anchor** for the cull, the back-to-front sort, AND the driver reference
   (`d = position − anchor_s`) — so the spring never self-references and the binary-search window stays valid; the cull just
   **widens by the max `s`-displacement** so an object whose render moved it into view isn't dropped ("fixed anchor, render
   moves"). Interaction: animated **`lateral` feeds the `cz` sort** and animated **`s` re-samples the road frame** (both
   resolved *before* the key — guarantee 6); `rotationDeg`/`pitchDeg`/`rollDeg`/`scale` move only corner offsets and
   `elevationM` is `cz`-neutral (`forward.y = 0`), so the depth test (3), blend (6), grid UV (8), rotation (10) and multi-cell
   UV (11) are otherwise **untouched** — animation moves the values corners project to, **not** the object count or vertex
   layout, so the `engine-binding` render path (Appendix A) needs **no change**.

   **v1.5 — idle oscillation, COMPOSED** (`scenery-idle-oscillation.md`). A property may **also** carry an `oscillate`
   spec: a per-property **LFO** `eval_oscillation(spec, self.time) = amplitude · wave(((self.time + phase) mod period)/period)`,
   a **pure fn of `self.time`** with **no arm / reconcile / trigger store** (the simplest kind). `resolve_prop` returns
   **`base + offset`** — `base` = the spring value (or the constant), `offset` = the oscillation (or **exactly 0**:
   absent the spec, `base` is returned unchanged, so a `-0.0` base is byte-preserved — byte-identical-when-absent holds).
   `sine`/`triangle` are **seamless at the `mod` wrap** (`wave(0) == wave(1)`); the LFO is **always on, riding the live
   `base`** (C1 — no settle-gate, no turn-on snap). It is **wall-clock**: runs at a standstill, freezes on pause, and so
   sits **outside** the 6.2 position-determinism guarantee (the same carve-out as the `time` driver) — by design, for
   ambient motion. Six props (NOT `s`, OQ5); **`scale` is single-channel** (not alongside an `animate.scale` spring) with
   the **`base − |amplitude| > 0`** domain guard (O9); the five unbounded props compose freely. Render path again
   **unchanged** (it moves values, not vertex layout).

13. **Shape — derived positional props `y = f(variable)`** (v1.6 draft, `scenery-shape-equation.md`). A positional
   prop (`s`/`lateral`/`elevationM`) carrying a `shape: { x, expr }` is **computed each frame** by `resolve_prop`
   from its declared **variable source** — two in v1 (a third, **coupling** to another prop's resolved value, was
   **dropped at RFC OQ7**; reserved, additive re-add): the object's **shared `t` track** (`ShapeParam`: `t = t0 + u·(t1 − t0)`,
   `raw = (drv − at)/over`, `u = 0` before the trigger — **one-shot** (default): `u = min(raw, 1)`, holds `t1`;
   **`loop: true`**: `u = raw.rem_euclid(1)` — wraps forever, **seamless iff `curve(t0) = curve(t1)`** (an open
   curve jumps, deliberately; a wrap phase past f32 resolution — an INFINITE raw, reachable only by the
   unbounded time clock under a tiny `over` — saturates to `t1`, never NaN); a distance-driven loop stays a
   **pure fn of `position`** (scrub-exact), a
   time-driven loop runs perpetually at a standstill inside the same 6.2 carve-out; distance or time driver, a
   time-`t` arming one trigger slot via the v1.3 update/seek pattern; **memoized once per object per frame**, so
   two+ bindings on `t` read the SAME value — that shared value is what makes the pair a **parametric point
   `(x(t), y(t))`**), or the vehicle's **`position`** (raw arc-length, trigger-free). Consequences, all by
   construction: a parametric pair traces the authored curve over `[t0, t1]` **exactly** — pacing changes *when*
   the particle is *where along* the curve, never the curve (the rainbow is the identity pair `lateral = t` +
   `elevationM = f(t)`); determinism per source — **distance-`t` and `position` are pure fns of `self.position`**
   (scrub-exact both directions), time-`t` occupies the same 6.2 wall-clock carve-out as the time driver (scrub
   re-triggers). The equation is **compiled at construction** (hand-rolled zero-dep parser; grammar + caps §4;
   **per-source domain sampling** O10) and evaluated on a fixed f32 stack — zero per-frame allocation, O(≤128
   instrs) per shaped prop per visible object. A shaped prop is **single-channel** (no `animate`/`oscillate` on itself — O10, incl. the v1.7
   keyframed `animate`); a **shaped `lateral` feeds the `cz`-sort**; a **shaped `s` reuses the v1.4
   anchor model** — authored `s` stays the cull/sort/driver anchor, `max_s_displacement` widens by
   `max |f(vᵢ) − s|` over the same sampling grid.
   Absent `shape` ⇒ **byte-for-byte** guarantee 6.1.

---

## 7. Reference client — the `page.tsx` call site

The scene is **predefined in JS** — here a tiny local helper places a tree line; everything else is
explicit:

```tsx
// JS owns placement — build the object list however you like (seed your own RNG if you want it stable):
const trees = [];
for (let s = 0; s < 2000; s += 6) {
  const side = (s % 12 < 6) ? -1 : 1;                       // deterministic here; Math.random() is fine too
  trees.push({ s, lateral: side * 8, sprite: 60 });          // sprite 60 = a tree cell
}

let engine;
try {
  engine = new wasm.Engine({
    polyline:  atob(POLYLINE),
    elevation: atob(ELEVATION),
    fields: [{ start: 0, end: null, side: wasm.Side.Both, width: Infinity, textureId: 0 }],  // ground everywhere (OQ1)
    scenery: {
      atlas:   { cols: 8, rows: 8, pxWidth: 256, pxHeight: 256 },  // the one grid sheet (256² → 32px cells)
      sprites: [
        { sprite: 60, worldSize: [6, 9] },                    // tree
        { sprite: 5,  worldSize: [12, 4] },                   // gantry (wide)
      ],
      objects: [
        ...trees,                                             // roadside trees (on the ground, lateral ±8)
        { s: 1500, lateral: 0, elevationM: 5.5, sprite: 5 },  // OVERHEAD gantry: lateral 0 + lifted + wide sprite
      ],
    },
  });
} catch (e) {
  console.error("Failed to build engine / scenery:", e);
  return;                                                     // fail-loud: a bad config never starts the loop
}
```

**Atlas setup — bind the one sprite sheet** (JS-owned RGBA; the H1 pipeline; NPOT OK):

```js
// RoadRenderer.setSceneryAtlas(bitmap):
const blob   = await (await fetch(spritesUrl)).blob();        // RGBA PNG/WebP with alpha (e.g. objects-sprite.webp)
const bitmap = await createImageBitmap(blob, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
const tex    = gl.createTexture();
gl.bindTexture(gl.TEXTURE_2D, tex);
gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, bitmap);   // straight (non-premult) alpha → the blend source (guar. 6)
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);           // grid cells → no REPEAT → NPOT OK
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);             // no mips → no minification/coverage artifact (guar. 8)
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);             // crunchy retro
```

`RoadRenderer.render(engine, timestamp)` stays the single entry — the object pass rides inside it,
**last** (6.4): enable `BLEND` + `depthMask(false)` → bind the atlas → one `drawArrays` over the visible
object window **back-to-front** (6.6) → restore `depthMask(true)` + disable `BLEND`.

---

## Appendix A. Renderer-facing surface (informative — RFC ST1/ST3, not the client contract)

Non-normative; mirrors the field seam. Internal, not client-facing:

```rust
pub const SCENERY_FLOATS_PER_VERTEX: usize = 5;   // [ndc_x, ndc_y, scale, uScaled, vScaled] — the field's LITERAL layout (scale at idx 2 = depth source AND ÷ divisor); perspective UV (OQ7: always ÷scale, mirrors field byte-for-byte)
struct Object { s: f32, lateral: f32, elevation: f32, scale: f32, rotation_deg: f32, sprite: u16, animate: Option<SceneryAnimation> }  // post-validate, sorted by s; v1.3 animate (§6.12)
                                                  // NO Placement enum — overhead is just lateral 0 + elevation + wide sprite; rotation_deg yaws (v1.1)
                                                  // (illustrative, frozen at v1.3 — the live struct also carries pitch/roll (v1.4), the [f32;2] rotation_origin pivot (v1.x), oscillate, shape)

pub fn scenery_buffer(&self) -> Vec<f32>;          // pure &self emit — cargo-test byte-identical seam
pub fn fill_scenery_and_view(&mut self) -> js_sys::Float32Array;   // PRODUCTION zero-copy view (reused scratch)
pub fn max_scenery_draw_bytes(&self) -> usize;     // sized from the object count at construction
// (cargo-test twin, off the JS surface — the field fill_field_buffer twin:)
pub fn fill_scenery_buffer(&mut self) -> usize;    // refill the reused vbuf, return the float count
```

> **No `scenery_draw_ranges` (ST3 decision).** v1 has exactly ONE atlas (`SceneryConfig.atlas`), so the
> whole pass is ONE `drawArrays` — there are no per-texture buckets to bucket by (unlike the field's
> multi-`texture_id`). The renderer draws `view.length / SCENERY_FLOATS_PER_VERTEX` verts directly from the
> zero-copy view; a `[start, count]` query would be a redundant per-frame `Vec` allocation the zero-copy
> seam exists to avoid. A future multi-atlas v2 would reintroduce a bucket query.

- **Emit (per visible object):** `base = C(s) + N(s)·lateral`, `base.y = sample(s).center.y +
  elevation`; corners `base ± h·(w/2) [+ up·height]` with `(w, height) = sprite.worldSize × scale` and the
  **yawed** horizontal axis `h = right·cos α + tangent·sin α` (`α = rotationDeg`; α=0 ⇒ `h = N(s)`, face
  along `T(s)`, the byte-identical baseline — guar. 10); UV from the **block** grid formula (`sprite` top-left + `cellSpan`, `cols`, `rows`, `pxWidth/pxHeight`)
  with the **outer-edge-only** ½-texel inset (§4; `cellSpan [1,1]` = single cell, byte-identical), each
  component **× that corner's `scale`** (the `÷scale` recovery — OQ7); project the 4
  corners via `Camera::project`; emit 6 verts (`[ndc_x, ndc_y, scale, uScaled, vScaled]` — the field's literal order).
  **v1.3:** before building the corners, each animated property is resolved by `eval(spec, drv)` (`drv = position − s` for
  `distance`; `self.time − τ_trigger` for `time`), animated `lateral` **first** (it feeds the `cz` sort). Layout/stride is
  unchanged — animation moves only the values, so the zero-copy seam carries it for free (§6.12).
- **Sizing:** `max_scenery_floats = N_objects · 6 · 5`; the visible window is a binary-search slice of
  the s-sorted objects. JS pre-allocs once at `max_scenery_draw_bytes()`, then per frame
  `bufferSubData(0, fill_scenery_and_view())`.
- **Program:** a second GLSL program — vertex = pass-through + `depthNdc(a_scale)` (`w=1`), forwards
  `a_uvScaled` + `a_scale`; fragment = `gl_FragColor = texture2D(u_atlas, v_uvScaled / v_scale)`
  (perspective UV — the field's `÷scale`; no `discard`). The renderer runs the pass with `BLEND`
  (`SRC_ALPHA, ONE_MINUS_SRC_ALPHA`) + `depthMask(false)`, last (6.4/6.6). **Back-to-front** is established
  in the Rust EMIT — it cz-sorts the visible objects far→near (`cz = (base − eye)·forward`, the buffer's
  own depth metric) — so the single `drawArrays` over the view preserves that order.

---

## 9. Versioning & reserved extensions

- **v1 additive-only** — absent `scenery` reproduces today exactly (6.1); **v1.1** added optional
  `rotationDeg` (yaw); **v1.2** (`scenery-atlas-cells.md`) added optional `cellSpan` (multi-cell sprite
  blocks) + **O7** + **guarantee 11**; **v1.3** (`scenery-object-animation.md`) added optional `animate` (a two-state
  closed-form spring per geometric property, `distance`- or `time`-driven) + **O8** + **guarantee 12** + a `time()`
  accessor; **v1.4** (`scenery-object-animation.md`) added optional `pitchDeg` / `rollDeg` (the full 3-axis
  rotation, guarantee 10) and made all geometry — incl. the new pitch/roll and the object's `s` (the object
  travels along the road, "fixed anchor, render moves") — **animatable** (guarantee 12) — each additive
  (absent / default `[1,1]` / `0` / absent `animate` ⇒ the prior version byte-for-byte); **v1.5**
  (`scenery-idle-oscillation.md`) added optional **`oscillate`** — a per-property **LFO** (idle/ambient loop),
  `base + amplitude·wave`, pure fn of `self.time`, **composed** onto the spring/base (C1) — + **O9** + extended
  **guarantee 12**; on the 6 non-`s` props (`scale` single-channel), absent ⇒ byte-for-byte v1.4; **v1.6 (draft)**
  (`scenery-shape-equation.md`) added optional **`shape`** — positional props derived as `y = f(variable)` from the
  shared linear parameter track `t` over an authored range (**parametric pairs** — the heart/butterfly/rose gallery
  as motion paths; one-shot or `loop`), or the vehicle `position` (a drafted third source — coupling to another
  prop — was dropped at RFC OQ7, reserved); the equation compiled at construction by
  a hand-rolled zero-dep parser (`xprs` declined) — + **O10** + **guarantee 13**; absent ⇒ byte-for-byte the
  pre-`shape` contract (keyframes since landed as **v1.7** extending O8 — the `shape` entry renumbers to the
  then-next version at its own landing); **v1.7**
  (`scenery-animation-keyframes.md`) generalized `PropertyAnimation` to a **keyframe chain** — `from` +
  `keyframes: [{at, value}]` (1..=8, **distance-only for `n ≥ 2`**), the closed-form spring **carrying momentum
  across each boundary** — **extending O8** + **guarantee 12** (final-value-exact); the v1 `from/to/at` desugars to
  the `n = 1` chain, so absent `keyframes` ⇒ **byte-for-byte the prior version**. One config per chain; per-segment
  config, time-driver keyframes, and looping stay reserved; **v1.x (draft)** (`scenery-rotation-origin.md`) added
optional **`rotationOrigin`** — the 2-D in-plane **pivot** the 3-axis rotation turns about (CSS transform-origin
convention, bounded to the card) — + **O11** + extended **guarantee 10**; default `[0.5,0]` = foot-center, and
**any** origin at zero rotation ⇒ **byte-for-byte the prior version** (the origin cancels at identity rotation);
**external / unbounded pivots** and a **3-D facing-axis (ê_z) origin** stay reserved (below).
- **Reserved (post-T3 / v2):** WASM-side scatter / scene-type generators (v1 is JS-authored placement);
  alpha-test **cutout** `discard` (OQ4 — blend is v1); `LINEAR`+mipmaps (OQ5); **multiple atlases** (`atlases[]` + per-object `atlasId`; the renderer
  already buckets); **non-rectangular / per-cell-flipped sprite regions** (v1.2 `cellSpan` is a rectangular
  contiguous block); per-object `worldSize` override; per-sprite default elevation; collision; **animation extensions** —
  the **C2 gated** + **scale/s** compose, **per-segment spring config** and **time-driver keyframes** (v1.7 is
  one-config, distance-only for `n ≥ 2`), **looping / ping-pong keyframes** (the seam would carry momentum onto the
  first target), **numerical spring stepping**, a **global wall-clock trigger decoupled from the object**, and **JS-supplied easing**
  (live callback *or* author-time baker; a future non-spring curve would be a serializable *data* spec — bézier/LUT,
  Rust-evaluated — never JS); **shape extensions** (v1.6) — **the coupling source** (`x` = another prop's resolved value; dropped at RFC OQ7 —
  `t` subsumes graphs via the identity `x(t) = t`; its no-chain rules and the spring-padded/chain-sampled span rows
  return with it), eased/keyframed `t` (v1 `t` is linear — one-shot or `loop`), per-binding independent `t` tracks,
  a polar mode flag (author-desugared inline today), **trail / phase-staggered instancing** (seeing the whole curve
  at once — one object only *traces* it), non-positional shaped props, multi-variable `f(x₁, x₂)`,
  `let`/shared-subexpression bindings, LFO-compose on a shaped prop, an expression-parser crate (re-opens the §6.13
  fork with a measured-brotli gate); static VRAM bake; post-construction mutation.
- A breaking change bumps the file (`…v2.md`); the old version stays for calibration.

---

## References

| Topic | Source |
|---|---|
| Owner RFC: geometry, render pass | `.claude/tasks/roadside-objects.md` §§1–7 |
| **v1.2 amender:** multi-cell sprites (`cellSpan`, block UV, O7) + the unified-atlas direction | `.claude/tasks/scenery-atlas-cells.md` |
| **v1.1 amender:** `rotationDeg` (yaw about world-up) | `.claude/tasks/scenery-object-rotation.md` |
| **v1.3 amender:** `animate` (closed-form springs, distance/time drivers, O8, the `self.time` clock) | `.claude/tasks/scenery-object-animation.md` |
| **v1.6 amender (draft):** `shape` (derived props from parametric `t` / `position` — coupling dropped at OQ7; the hand-rolled expression grammar, O10) | `.claude/tasks/scenery-shape-equation.md` |
| **v1.3 research:** spring philosophy, the damped-oscillator closed form, the `t→s` reparameterization | `.claude/research/spring-animation-declarative-state-based-20260625.md` |
| **v1.3 open-for-extension** (property + curve axes) — data-directed additivity | `PRINCIPLES.md §14 / §27 / §28` |
| Pre-OQ diff plan + the OQ rulings tally | `.claude/reviews/roadside-objects-diff-plan-20260616.md` |
| **Shared constructor + envelope** (serde boundary, `from_parts`, atomicity, `EngineConfig`) | `.claude/contracts/engine-scenery-field.v1.md` §2/§3.2/§4/§5 |
| The field — ground occluder + texture-path pioneer | `.claude/tasks/roadside-field.md` |
| Depth hook (`a_scale`, `w=1`); render order (sky-overpaint) | `ENGINE_FOUNDATIONS.md` §9; `packages/engine-binding/src/webgl.ts` render() (455-466) |
| Texturing — atlas grid / NPOT-`CLAMP` rule / filtering | `ENGINE_FOUNDATIONS.md` §12 |
| Sprites & billboards — fixed facing, cutout vs blend, alpha hazards | `ENGINE_FOUNDATIONS.md` §13 |
| Texture pipeline (H1 JS-only) + the sample atlas | `.claude/research/texture-delivery-pipeline-20260611.md`; `.claude/resources/objects-sprite.webp` |
| Road-relative `(s, lateral)` frame; `Camera::project` | `ENGINE_FOUNDATIONS.md` §4, §1–§2 |
| Zero-copy upload seam objects mirrors | `.claude/tasks/zero-copy-vertex-upload.md`; `lib.rs` (`fill_field_and_view`) |
| Deterministic-by-construction; no `if/else` colour branch (**blend is natively branchless** — no `discard` carve-out needed) | `memory/feedback_shader_branching.md`; `PRINCIPLES.md §11` |
| Build-time input ⇒ ADVISORY decode failures | `memory/feedback_build_time_input_not_untrusted.md` |
