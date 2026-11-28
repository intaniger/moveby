# Task: Scenery Object Animation — declarative springs, distance- or time-driven (state-based by default)

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> Today every scenery property — `rotationDeg`, `scale`, `lateral`, `elevationM` — is a **constant** baked at
> construction (`scenery-object-rotation` added the last of them). This RFC lets any of them **animate** via a declarative
> damped-spring borrowed from react-motion / react-spring (declare a **destination + physical knobs**, let the spring find
> the path), evaluated in **closed form** — *not* numerically stepped the way the libraries do. Each property picks a
> **driver**:
>
> - **`distance` (default, recommended)** — the spring is a pure function of road-distance `s`; the driving variable is
>   approach distance `d = position − s`. This keeps the emit a pure `&self` function (determinism guarantee 6.2 intact),
>   makes the studio timeline **scrub correctly forward *and* backward**, needs **no per-object animation state**, and
>   **freezes when the vehicle is stopped** (it is a function of *where* you are, not *how long* you've waited) — the right
>   model for most drive-through scenery.
> - **`time` (opt-in)** — for motion that must **continue while the vehicle is stopped** (e.g. a sign that *finishes*
>   turning to face you after you pull up and stop). The spring is **approach-triggered** (the distance `d` crossing `at`
>   ARMS it, so it stays tied to *this* object) and then **time-paced** (it settles over a `responseDuration` in *seconds*
>   on a new engine wall-clock, `self.time`). This is the one capability `distance` cannot give — and it is **deliberately
>   a constraint relaxation**, not a free driver-swap: it needs a small **per-object trigger-time store** (the only runtime
>   animation state in the design), the emit for a time-driven property is a function of `(position, time, arm-history)`
>   rather than position alone, and **exact timeline scrub weakens** for time-driven props (a `seek` *re-triggers* via
>   level-reconciliation rather than reproducing play-through timing). The **closed-form evaluator and its FACT pins are
>   unchanged** in both modes — only the driving variable and its units differ (Design §3, §7).
>
> The proposal amends `engine-scenery-objects.v1` additively (`1.2.0-draft → 1.3.0-draft`); absent an animation spec, every
> object renders **byte-identical to today** (guarantee 6.1), and a property with no `driver` defaults to `distance`.
> **`engine-binding`'s render path needs no change** — the zero-copy seam already re-emits + re-uploads the scenery buffer
> every frame.

Research backing: **`.claude/research/spring-animation-declarative-state-based-20260625.md`** (deep-research, 23 sources,
23 verified claims) — the spring math, the library philosophy, and the `t→s` re-parameterization derivation.

---

## Context

### What exists today

A scenery object is emitted by `Engine::emit_scenery_into` (`packages/wasm-engine/src/engine.rs:738`). For each visible
object it reads **four constant** properties off the record and builds one world-space quad on the road frame
(Foundations §4):

```
base   = C(s) + N(s)·lateral                 lateral  — constant, signed metres across-road
base.y = sample(s).center.y + elevationM     elevationM — constant lift
half_w = sprite.worldSize[0] · scale · 0.5   scale     — constant size multiplier
h(α)   = right·cos α + tangent·sin α          rotationDeg (α) — constant yaw about world-up
```

These four are **frozen at construction** — there is no lever that varies them as the vehicle moves. The render path that
consumes the emit (`packages/engine-binding/src/passes/scenary.ts`) already does the one thing animation needs: **every
frame** it calls `engine.fill_scenery_and_view()`, `bufferSubData`s the result, and `drawArrays` (`scenary.ts:113,146`).
The geometry is *already* re-streamed each frame from a `&self` Rust emit — the engine is not a static VRAM bake. So
"animate a property" reduces to "make the emit read a value that depends on the vehicle's position," with **no new upload
machinery** and **no renderer/GLSL edit**.

### What is genuinely new — and why `s` is the default driver (and `t` the opt-in exception)

The engine already has a perfect clock: `self.position` (arc-length `s`), advanced by `update(dt)`
(`engine.rs:260`), scrubbable by `seek(meters)` (`engine.rs:273`), pausable by `set_paused` (`engine.rs:279`). The road
itself is already a pure function of `self.position`; everything about it (and the studio's whole transport model) works
*because* of that purity. **The default animation driver rides the same clock.** The user's original framing — "*state-
based… `s`-based*" — is exactly the engine's grain, and is why `distance` is the **default**: a property that is a **pure
function of `self.position`** stays deterministic, regression-testable, and — critically for `apps/studio` — **scrubbable**
(drag the timeline to any `s`, forward or backward, and the animated state is exact, instantly). The opt-in `time` driver
(below) is the one deliberate departure, for motion that must continue at a standstill.

react-motion / react-spring are the **conceptual** source (declare a destination, let damped-spring physics find the
path — robust to interruption, no hand-authored easing curve; research §1). But they are **time-integrated**: they step a
`(position, velocity)` state forward by wall-clock `dt` with semi-implicit Euler (research §3). Porting that stepping
verbatim would (a) make the emit stateful (`&mut self` + a per-object `(x,v)` store the immutable config has no home for),
(b) make output depend on frame-pacing / `Δs` history (breaks determinism 6.2), and (c) **break the studio scrub** (a
backward or abrupt `seek` desyncs a forward-only integrator). The re-parameterization is the whole game — and the math
permits a far better fit than copying the stepper (see Design).

**The deliberate exception — an opt-in `time` driver.** Distance is the default *and* the recommended grain for the
reasons above. But one behaviour is genuinely outside it: motion that must keep going **while the vehicle is stopped** — a
sign that finishes turning to face you after you pull up. Position is frozen at a standstill, so a distance-driven spring
freezes too; only a wall-clock can advance it. So the RFC adds a second, opt-in driver: a new `self.time` accumulator
(advanced by `update(dt)` whenever the sim ticks and is not paused — *independent of speed*, so a parked-but-playing
vehicle still advances it). Critically, this is **not** the libraries' free-running, frame-paced numerical stepper (still
rejected — Design §2): the time spring is still evaluated in **closed form**, it is **approach-triggered** (distance arms
it, so it stays tied to *this* object), and it stores only a single **trigger time** per animated property — not a
`(position, velocity)` integrator. The costs are real and owned in Design §7: a small per-object trigger store, a
non-pure-in-position emit for time props, and weaker scrub (seek re-triggers). It buys exactly one thing distance cannot:
**animation that completes on the wall clock at a standstill.**

---

## Decision

1. **Animate by closed-form spring, a pure evaluation — not a numerical step.** The damped-harmonic-oscillator solution is
   independent-variable-agnostic (research §4); evaluate `x(drv)` directly for whichever driving variable the property uses
   (approach distance, or elapsed-since-arm time). We deliberately **do not** copy the libraries' numerical stepping in
   *either* driver — they step because their targets change at unpredictable *wall-clock* moments; ours are
   approach-triggered at known `s`, which inverts the trade (Design §2). For the **default `distance`** driver this keeps
   `emit_scenery_into(&self)` pure in `self.position`, preserves determinism (6.2), makes the studio scrub exact both
   directions, and needs **zero per-object animation state**. The opt-in `time` driver (Decision 5) relaxes the last two
   minimally — by design, with eyes open.
2. **A two-state spring per property** (`scenery-object-animation.v1` core): each of `rotationDeg`, `scale`, `lateral`,
   `elevationM` may carry an optional `PropertyAnimation { driver?, from, to, at?, config? }` — the property springs
   `from → to`, released by an **approach-distance trigger** `at` (`d = self.position − object.s`) in *both* drivers, then
   eased by a damped oscillator over a **`responseDistance` (metres)** (`driver: "distance"`, default) or a
   **`responseDuration` (seconds)** on the wall clock (`driver: "time"`, Decision 5). The response knob decouples the
   settle scale from the preset's overshoot character `ζ` (Design §3). Absent a spec, the property is its existing constant
   — **byte-identical** (guarantee 6.1).
3. **Driver-specific stopped-behaviour — both intentional.** A **distance** property is a pure function of `self.position`,
   so a paused/stopped vehicle **holds** its animated state at the current `s` (state-based — a feature for most scenery).
   A **time** property instead **continues on the wall clock until it settles**, then holds (the "finishes as you pull up
   and stop" behaviour). What stays a **Non-goal** in *both* drivers is **perpetual / never-settling idle motion** (a flag
   waving forever): a damped spring always settles, so ambient looping would need a separate oscillator primitive — out of
   scope.
4. **Additive contract amendment, `1.2.0-draft → 1.3.0-draft`** (`engine-scenery-objects.v1.md` §9 "additive-only"). New
   schema (`PropertyAnimation` + `driver` + `animate`, `SpringConfig` + `responseDuration`), new error rule **O8**, new
   **guarantee 12**, a new `self.time` engine-clock accessor. **`engine-binding` render path unchanged** (Design §5).
5. **An opt-in `time` driver — approach-triggered, time-paced, closed-form.** Any property may set `driver: "time"`: the
   distance `d = position − s` crossing `at` **arms** the spring (so it stays tied to *this* object), which then settles
   over a **`responseDuration` (seconds)** on the new `self.time` clock — continuing even while the vehicle is stopped. The
   closed-form `eval()` and its FACT pins are **unchanged** (a driving-variable + units swap, Design §3). The cost is a
   **constraint relaxation**, owned in Design §7: a bounded **per-object trigger-time store** (set in `update`, reconciled
   in `seek`), an emit that is a function of `(position, time, arm-history)` for time props, and **weaker exact scrub** for
   those props (seek re-triggers rather than reproduces). Distance remains the default; absent `driver`, byte-identical.

---

## Architecture / Design

### 1. The re-parameterization `t → s` (derive before code — Core Principle 2)

The spring is a damped harmonic oscillator (research §2, verbatim from react-motion `stepper.js` / react-spring
`SpringValue.ts`):

```
m·x″ = −k·(x − target) − c·x′         m=1; k = stiffness/tension, c = damping/friction
```

**Define it directly in `s`** (primes = `d/ds`). Its closed-form solution is the same per-regime form regardless of the
independent variable (research §4; Chong/LibreTexts §5.3). Let `y = x − target`:

```
UNDER-damped   (ζ<1):  y(u) = e^(−γu) [ A·cos(Ωu) + B·sin(Ωu) ]    γ = c/2 (decay rate),  Ω = √(ω0²−γ²),  ω0 = √k
CRITICALLY     (ζ=1):  y(u) = (A + B·u)·e^(−γu)                     ζ = c/(2√k) (damping RATIO — NOT c, NOT γ)
```

with constants from the boundary `(y0, v0)` at `u=0`: **`A = y0`, `B = (v0 + γ·y0)/Ω`** (under-damped; critical: `B =
v0 + γ·y0`). *(Full derivation + the over-damped branch: research §4.)*

**Why velocity never enters (and the "feel" is speed-invariant).** A spring *defined in `s`* is by construction a function
of position. Its character is also independent of drive speed: viewing an `s`-spring in *time* at speed `v` (`d/dt =
v·d/ds`) gives effective `k_t = k·v²`, `c_t = c·v`, so the damping ratio `ζ_t = c·v/(2√(k·v²)) = c/(2√k) = ζ` — **`v`
cancels** (research §5.3, my derivation). Drive at 5 m/s or 50 m/s and a sign reaches full size at the **same metre-mark**;
only the wall-clock duration scales. This is precisely the desired "animation is a property of *where you are*, not how
fast" — and it *dissolves* the research's open stability question (which only bites a *time*-integrated process; we
evaluate a function of position).

**The `time` driver reuses the same closed form.** A time-driven spring is the closed form evaluated in *seconds since
arm* instead of *metres of approach* — i.e. the libraries' own native parameterisation, but still **evaluated** (closed
form) rather than **stepped** (numerical). The velocity-independence argument above is a *distance*-mode property (it asks
how an `s`-spring looks in time); a time-mode spring is simply *defined* in time, so its settle time in seconds is authored
directly by `responseDuration`. Same evaluator, same regimes, same FACT pins — only the driving variable and its unit
change (Design §3, §7).

### 2. Closed-form vs numerical stepping — the load-bearing call

The libraries step numerically (research §3) **because their context is interactive** — targets change at unpredictable
wall-clock instants and re-solving the closed-form constants on each interrupt is fiddly. **Our context is the opposite**
(targets authored at *known* `s`), which flips every axis:

| Axis | Closed-form `x(s)` ✅ | Numerical stepping in `s` (library default) ❌ |
|---|---|---|
| Determinism (Core Principle 13; contract guar. 6.2) | pure fn of `s` | output depends on `Δs` history / frame pacing |
| Studio **scrub** (`engine.seek`, forward **and** back) | evaluate at any `s` instantly | a forward-only integrator desyncs on a back/abrupt seek |
| Construction-immutable config (no mutable per-object store) | stateless | needs a per-object `(x,v)` animation store |
| `emit_scenery_into(&self)` stays pure `&self` | yes | becomes `&mut self` with frame state |
| Simplicity *here* | no accumulator, no settle bookkeeping | accumulator + state machine |

**Verdict: closed-form.** *Do not copy the stepper.* This is the single most important consequence of the research, and
the lead Open Question to ratify (OQ1).

**This holds for the `time` driver too.** A time-driven spring still uses the closed form — it stores a single **trigger
time** per property and evaluates `x(self.time − τ_trigger)`. That is far less state than the libraries' stepper (a full
`(position, velocity)` integrator advanced every frame) and stays frame-pacing-independent: at a fixed `(self.time,
τ_trigger)` the value is exact, however many frames it took to get there. So even where we relax statelessness (Design §7)
we relax it **minimally** — one scalar per armed property, not a per-frame integrator.

### 3. The two-state spring model + the `responseDistance` adaptation

Per property, the declarative spec is react-spring's `from`/`to`, anchored in approach-distance `d = self.position −
object.s`:

```ts
type SpringPreset = "gentle" | "wobbly" | "stiff" | "noWobble";   // sets ζ (overshoot character) — research §2.2 table
type AnimationDriver = "distance" | "time";                       // default "distance" (byte-identical to today)
interface SpringConfig  {
  preset?: SpringPreset;
  responseDistance?: number;   // METRES — settle scale when driver = "distance"; default 15
  responseDuration?: number;   // SECONDS — settle scale when driver = "time";    default 1.0
}
interface PropertyAnimation {
  driver?: AnimationDriver;   // "distance" (default) | "time"
  from: number;   // rest value, held before release
  to:   number;   // destination, settled after release
  at?:  number;   // ARMING trigger — approach distance d in BOTH drivers.
                  // distance: default −responseDistance; spring then progresses over responseDistance metres.
                  // time:     default 0 (arm when you reach the object — decoupled from responseDistance);
                  //           arming records τ_trigger; spring then settles over responseDuration SECONDS.
  config?: SpringConfig;
}
// SceneryObject gains:
interface SceneryObject { /* … s, lateral, sprite, elevationM?, scale?, rotationDeg? … */
  animate?: { rotationDeg?: PropertyAnimation; scale?: PropertyAnimation; lateral?: PropertyAnimation; elevationM?: PropertyAnimation; };
}
```

**`driver` is a driving-variable swap, not new math.** `eval()` stays the pure closed-form function; the *caller* feeds it
the right driving variable and the config supplies the matching scale. `distance` → `u = (d − at)/responseDistance` (the
existing path). `time` → the property is armed when `d` crosses `at` (Design §7), and thereafter `u = (self.time −
τ_trigger)/responseDuration` (release at `u = 0`). Identical regimes, identical FACT pins; only the *unit* of `u`'s
denominator (metres vs seconds) and the *source* of its numerator (approach distance vs elapsed-since-arm) differ. `at`
itself is an **approach distance in both modes** — it is what *arms* the spring; the modes differ only in what *paces* the
settle afterwards.

**The `responseDistance` knob is the one genuine `t→s` adaptation** (research §5.2). In the libraries `(k,c)` set *both*
the shape (`ζ`) *and* the timescale (settle ≈ 4/γ **seconds**); feeding metres straight in would settle in ≈ 0.6 m of
road. So we **decouple**: the **preset sets only `ζ`** (how bouncy), and **`responseDistance` sets the spatial scale** by
normalizing the evaluation variable `u = (d − at)/responseDistance` so the **envelope decays to ≈ 2 % at `u = 1`** (the
"4 decay-constants ≈ settled" convention: `γ_u = 4`, `ω0_u = 4/ζ`, `Ω_u = 4·√(1−ζ²)/ζ`). Author meaning: *"spring to `to`,
`gentle`, over 15 m."* (The exact settle convention — `γ_u = 4` vs 5, envelope-vs-displacement — is OQ5.)

**Worked fixture** (`gentle`, ζ≈0.639; the closed-form shape, in the preset's native units — research §4 worked example,
recomputed + advisor-checked): a 90°→0° release (`from=90, to=0, v0=0`) gives `A=90, B≈74.8`; in amplitude-phase form
`117·e^(−7u')·cos(8.43u'−0.694)` it crosses 0 at `u'≈0.27`, overshoots to **−6.6°** at `u'≈0.37` (oracle: peak overshoot
`exp(−ζπ/√(1−ζ²)) = 7.36 %` of swing), envelope < 1° by `u'≈0.68`. These become Phase-1 FACT-gate pins (`u'` = native; the
engine then rescales to `responseDistance` per the `γ_u=4` normalization).

> **Honest framing — what the spring buys here, and what it doesn't (advisor flag).** For a *single* two-state target the
> closed-form `x(s)` is just a **fixed spatial easing curve** — equivalent *in kind* to an ease-out-back bézier. The
> closed-form-in-`s` model **discards interruptibility**, which the research names as springs' *entire* reason to exist
> over tweens (research §1.2). What genuinely transfers is the **authoring model** ("declare endpoints + physical knobs
> `ζ`/`responseDistance`", friendlier than bézier handles), **not** the interruptible dynamics. The spring *uniquely*
> earns its keep at **keyframes with `(x, x′)` carried across boundaries** (a second target arriving before the first
> settles → automatic momentum continuity, deterministic in `s`, awkward to author as béziers). **This is a real scoping
> question (OQ2):** ship two-state v1 and frame the spring-ness as the forward-looking keyframe extension it unlocks — or
> pull a minimal keyframe case into v1 so the spring demonstrates its distinctive value now?

### 4. Interaction with the existing pass — what changes, what doesn't

- **`cz` back-to-front sort** (`engine.rs:761-773`, guarantee 6): keyed on `base = C(s)+N(s)·lateral`, `cz = (base−eye)·
  forward`. **Only an animated `lateral` perturbs this key** — `forward.y = 0` makes `cz` height-independent (so animated
  `elevationM` doesn't touch it), and `rotationDeg`/`scale` move only the corner *offsets*, not `base` (the rotation RFC
  already established the sort is rotation-independent). **Fix:** evaluate animated `lateral` *before* computing the sort
  key (in `time` mode that evaluation consults the property's trigger slot, Design §7, but the sort logic is unchanged).
  Narrow, exact.
- **Depth / occlusion** (guarantee 3): each corner still carries `a_scale = CAMERA_DEPTH/cz` and is projected by
  `Camera::project`; animation only moves corners in world space → depth test unaffected.
- **UV / grid / blend** (guarantees 6, 8): per-corner, value-independent → untouched.
- **Determinism** (6.2 / Core Principle 13): a **distance** property is a pure function of `(fixed record,
  self.position)`; a **time** property is a pure function of `(fixed record, self.position, self.time, τ_trigger)`, where
  `τ_trigger` is itself deterministic given the update/seek history (Design §7). Either way the `cargo test` emit seam
  stays FACT-gate-able with the inputs pinned, and the riskier math lives behind a pure fn (§1 "test behind a seam",
  BLOCKING) — the evaluator never sees the driver, only `(spec, drv)`.
- **Cost**: per animated property per visible object, `+1 exp + 1 sincos + a few muls` — the visible window is small and
  bounded; an object with no `animate` pays nothing (the constant path). Negligible vs the projection already running.

### 5. `engine-binding` — no render-path change (a guarantee, not an omission)

`SceneryPass.draw()` (`scenary.ts:103-153`) already, every frame: `fill_scenery_and_view()` → `bufferSubData` →
`drawArrays`, over a buffer sized once to `max_scenery_draw_bytes()` with a fixed `[ndc_x, ndc_y, scale, uScaled,
vScaled]` 5-float stride. Animation changes the **values** the corners project to — **not** the object *count* (so the
buffer size is unchanged), **not** the vertex *layout* (so the stride and attribute binds are unchanged). Therefore the
entire `engine-binding` scenery pass — program, shaders, VBO, draw — is **untouched**. The "implementation over
`engine-binding`" is: *confirm + pin* that the zero-copy seam carries animated geometry for free (a render-equivalence
note, not a code change). The work is wholly in `wasm-engine` (+ the `apps/studio` authoring UI).

### 6. Contract amendment surface (`v1.2 → 1.3.0-draft`, additive)

- **§4 schema** — `SceneryObject` gains optional `animate?: { rotationDeg?, scale?, lateral?, elevationM? }`, each a
  `PropertyAnimation`; new `PropertyAnimation` (+ `driver`) and `SpringConfig` (+ `responseDuration`) types (TS) /
  `#[derive]`-free decode structs (Rust, the hand-rolled `decode.rs`, mirroring how `cellSpan`/`dividerColor` decode).
  `EngineConfig` unchanged.
- **§5 errors** — new **O8** (`SCENERY_ANIM`): a `PropertyAnimation` with non-finite `from`/`to`/`at`, `responseDistance`
  or `responseDuration` `≤ 0` / non-finite, or an unknown `preset` / `driver` ⇒ throw at `new Engine(...)`, atomic,
  fail-loud (build-time author error, `feedback_build_time_input_not_untrusted`).
- **§6 guarantees** — new **guarantee 12 (Animation)**: a property with an `animate` spec is a **closed-form damped spring**
  released by an **approach-distance trigger** (`d = position − s` crossing `at`). With `driver: "distance"` (default) it
  settles over `responseDistance` metres and is a **pure function of `self.position`** that **freezes when position is
  held** (state-based, exact scrub). With `driver: "time"` it settles over `responseDuration` seconds on `self.time`,
  **continuing while the vehicle is stopped**, and is a function of `(self.position, self.time, τ_trigger)` where
  `τ_trigger` is the deterministic arm-time (set in `update`, reconciled in `seek` — Design §7); its scrub is
  deterministic-but-re-triggering, not play-through-exact. Absent the spec, both reproduce guarantee 6.1 byte-for-byte. The
  `cz`-sort reads animated `lateral` first (§4).
- **engine API** — `update(dt)` additionally advances a new `self.time` clock (after the `paused` guard); a `time()`
  accessor exposes it (studio HUD / transport). `seek` reconciles the per-object trigger store, which is **internal engine
  state** (not in the immutable config).
- **§1 scope / §9 reserved** — animation moves from the reserved list into v1.3 (two-state, closed-form, **distance- or
  time-driven**); **perpetual / never-settling idle oscillation**, a **global wall-clock trigger decoupled from the
  object**, **keyframes-with-momentum**, and **numerical stepping** stay reserved.

### 7. The `time` driver — the engine clock, the per-object trigger store, and the scrub reconciliation

This is the one place the design **relaxes** the no-runtime-state thesis, so it is specified in full (Core Principle 2).

**(a) The clock.** A new `self.time: f32` accumulator (seconds), initialised `0.0`, advanced in `update(dt)` *after* the
existing `paused` early-return: `self.time += dt`. Consequences, by construction:
- **Paused freezes it** (the early-return skips the add) — pause halts every time spring, as expected.
- **Speed-independent** — `self.time` does not read `self.velocity`, so a vehicle at a **standstill but still playing**
  (`velocity = 0`, not paused) keeps advancing `self.time`. *This is the whole point* — it is what lets a time spring
  finish while you are stopped. (`update` / the `paused` guard: `engine.rs:260`.)
- **`seek` does not touch it** (`seek` sets `position` only — `engine.rs:273`); scrubbing the distance playhead does not
  advance wall-clock time. See (d).

**(b) The trigger store.** One `Vec`, sized **once** at construction to the scenery-object count — no per-frame allocation,
the only runtime animation state in the design. Each entry holds, per animatable property, an `Option<f32>`: `None` = not
yet armed, `Some(τ)` = armed at `self.time == τ`. (A property that is absent or `distance`-driven never uses its slot.)
Bounded, flat, cache-friendly — a single scalar per armed property, not a `(position, velocity)` integrator (Design §2).

**(c) Arming — in `update`, never in the emit.** The emit must stay `&self` (the render path calls it every frame), so
arming is a `&mut self` step folded into `update`, *after* the position/time advance: for each scenery object and each of
its `time`-driven properties, compute `d = self.position − obj.s`; if the slot is `None` **and** `d ≥ at`, set it to
`Some(self.time)`. Level-triggered (the *condition*, not the edge), so it is robust to frame pacing — a single pass over
the in-range scenery, the same bounded window the emit already walks. (The arm *frame* is quantized to ±1 `dt`, so the
Phase-3 FACT pins drive a **fixed** `dt` sequence — the wall-clock elapsed itself is exact, `Σdt`, framerate-independent.)

**(d) Scrub reconciliation — the owned cost.** `seek(meters)` jumps `position` without advancing time, so the trigger
store can disagree with the new position. `seek` therefore **reconciles** (a `&mut self` step): for each `time`-driven
property, re-evaluate `d = position − obj.s` and —
- `d < at` → **un-arm** (`None`): seeking *back before* the trigger rewinds it.
- `d ≥ at` and **not already armed** → **arm at the current `self.time`** (`Some(self.time)`): seeking *forward past* the
  trigger (without playing through) marks it armed at the seek instant — we never observed the real crossing time.
- `d ≥ at` and **already armed** → **keep `τ_trigger`** (mirror `update`'s `is_none()` guard): a small in-region nudge must
  **not** re-stamp the clock and snap a still-settling spring back to `from`.

The result is **deterministic given the update/seek history** (so still FACT-gate-able from a pinned sequence — §4), but it
does **not** reproduce play-through timing: a `seek` that *crosses* the trigger *re-triggers* a time spring rather than
replaying it (an in-region nudge holds it). This is the honest, accepted weakening of the studio's "scrub is exact both
directions" guarantee — it holds for `distance` props, and degrades to "deterministic-but-re-triggering" for `time` props.
(Distance props are untouched: their value is a pure function of the seeked `position`, exact as before.)

**(e) What the emit reads.** For a `time`-driven property the emit computes `u`'s numerator from the stored trigger:
`elapsed = self.time − τ_trigger` (or returns `from` if the slot is `None`), then `eval` with `(at = 0, scale =
responseDuration)`. Distance props are unchanged. The `cz`-sort still reads animated `lateral` first (Design §4); in time
mode that read consults the trigger slot, but the sort logic is identical.

**(f) Why not stateless? (recorded for the trace.)** "Finishes when you stop at the sign" requires knowing *how long since
you arrived*, which is a time integral of the arrival event — inherently history-dependent. The only stateless alternative
(a global wall-clock mark decoupled from the object) does not tie the animation to *this* object, so it cannot express the
chosen behaviour. The per-object trigger time is the **minimum** state that does — one scalar per armed property.

---

## Implementation Plan — prerequisite-ordered, each phase independently testable

> Build order mirrors `feedback_build_order_real_curve` ("each step independently testable"): the **risky math first**
> (the pure closed-form evaluator, isolated + FACT-pinned), then the config wiring, then the **engine clock + trigger
> store** the `time` driver needs, then the emit integration, then the studio consumer. **K = 5** (the `time` driver adds
> Phase 3 — the runtime-state relaxation; the original distance-only plan was K = 4). Phases 1–4 are the engine (a
> shippable contract amendment any client can author); Phase 5 is `apps/studio`.

### Phase 1 — The closed-form spring evaluator (pure Rust fn, isolated) · the §1 "test behind a seam" core
1. New `spring.rs` (or a `scenery`-module leaf): a pure `fn eval(anim: &PropertyAnimation, drv: f32) -> f32` — resolve
   `(at, scale)` from the driver (`distance` → `(anim.at, responseDistance)`; `time` → `(0.0, responseDuration)`), compute
   `ζ` from the preset's `(k,c)`, normalize `u = (drv − at)/scale` with `γ_u = 4`, select regime (under-damped vs the
   `noWobble`≈critical branch), solve `(A,B)` from `(y0 = from−to, v0 = 0)`, return `to + e^(−γ_u·u)[A cos(Ω_u u) + B sin
   (Ω_u u)]`; below release (`u ≤ 0`) return `from`; beyond settle (envelope < ε) snap to `to`. The shape math is identical
   for both drivers — the driver only selects `(at, scale)`.
2. **Test gate (objective):** `cargo test` green, with FACT pins — (a) `u≤0 ⇒ from`; (b) `u→∞ ⇒ to` (envelope snap);
   (c) the `gentle` 90°→0° fixture matches the hand-computed closed form at the zero-crossing / overshoot / settle marks
   (Design §3, the recomputed numbers) within tol; (d) the `noWobble` branch is monotone *within tol* (pin the ζ≈0.997
   under-damped→critical branch policy — the overshoot is sub-ε but nonzero); (e) determinism — same `(anim, drv)` ⇒ same
   output; (f) the **time** path: a `time` spec with `responseDuration` produces the same shape as the matching `distance`
   spec (driver swap, not new math). `clippy` clean.
3. **Comprehension gate:** AI asks one unpredictable ≤3-line question.

### Phase 2 — Schema + decode + validation (config wiring) · prereq P1
4. `PropertyAnimation` (+ `driver`) / `SpringConfig` (+ `responseDuration`) decode in `decode.rs` (js-sys, the
   `cellSpan`/`dividerColor` twin); `animate` on the scenery-object decode; **O8** in `validate_scenery` (the
   `SceneryError` enum + `code()` `SCENERY_ANIM`), covering bad `responseDuration` and unknown `driver`. Amend the contract
   doc §4/§5.
5. **Test gate (objective):** `wasm-pack test --node` — a bad spec (non-finite `from`/`to`/`at`, `responseDistance` or
   `responseDuration ≤ 0`, unknown `preset`/`driver`) throws the right `JsError` per O8; a valid spec (each driver) decodes
   to the expected struct; absent `animate` decodes to `None`; absent `driver` defaults to `distance`. (Decode runs at the
   **wasm↔JS** seam — `wasm-pack`, not native `cargo`; `feedback_enumerate_what_gates_execute_vs_read`.)
6. **Comprehension gate:** one ≤3-line question.

### Phase 3 — The engine clock + per-object trigger store + arm/reconcile (the `time`-driver runtime state) · prereq P2
7. Add `self.time: f32` (init 0.0), advanced in `update` after the `paused` guard (`self.time += dt`); a `time()`
   accessor. Add the trigger store `Vec` (sized once at construction, `Option<f32>` per animatable property). **Arm** in
   `update` (level-triggered: `d ≥ at` & `None` ⇒ `Some(self.time)`); **reconcile** in `seek` (un-arm where `d < at`,
   arm-at-now where `d ≥ at`). Design §7. Amend contract §6 (engine-API note).
8. **Test gate (objective):** `cargo test` — (a) `update` advances `self.time` only when not paused, **independent of
   velocity** (a `velocity = 0`, unpaused tick still advances time); (b) an object's `time`-prop slot arms exactly when `d`
   first crosses `at` over an update sequence; (c) `seek` **back** before the trigger un-arms, `seek` **forward** across it
   (from unarmed) arms at the current `self.time`, **and an in-region nudge of an already-armed prop preserves `τ_trigger`**
   (the regression guard — no snap back to `from`); (d) determinism — a fixed update/seek sequence yields a fixed trigger
   store. `clippy` clean.
9. **Comprehension gate:** one ≤3-line question.

### Phase 4 — Emit integration + the `cz`-sort fix + contract guarantee · prereq P1, P2, P3
10. In `emit_scenery_into`: for each visible object, **evaluate animated `lateral` first** (feed the `cz`-sort key — Design
    §4), then `rotationDeg`/`scale`/`elevationM`. Per property the driving variable is driver-dependent: `distance` →
    `eval(a, self.position − obj.s)`; `time` → `eval(a, self.time − τ_trigger)` (or `from` if unarmed). Build the quad with
    those values. Amend the contract §6 (guarantee 12) + §1/§9.
11. **Test gate (objective):** `cargo test` — (a) **`no_animate_is_byte_identical`** (no `animate` ⇒ the pre-amendment
    scenery buffer, byte-for-byte — guarantee 6.1); (b) a `distance` `rotationDeg` at a chosen `self.position` emits corners
    matching `eval`; (c) a `time` `rotationDeg` at a chosen `(self.position, self.time, armed τ)` emits corners matching
    `eval`, **and keeps changing with `self.time` while `self.position` is held** (the stopped-at-the-sign behaviour);
    (d) a card with animated `lateral` (either driver) still composites back-to-front (the sort key reads the animated
    lateral); (e) the existing GL-spy bun suite unchanged (emit-only, no renderer edit). `clippy` clean.
12. **Comprehension gate:** one ≤3-line question.

### Phase 5 — Studio authoring (the consumer) · prereq P4
13. Thread `animate` (+ `driver` / `responseDuration`) through `apps/studio/lib/objects.ts` (author model →
    `SceneryObject`); add per-property animation controls to `ObjectsPanel` (driver toggle, from/to/at/preset,
    responseDistance **or** responseDuration); pass through the engine adapter + the export/import JSON round-trip. **Verify
    both drivers:** a `distance` prop scrubs exact both ways (paused-frozen, resets on a backward seek); a `time` prop
    **previews under play** (let the clock run — incl. at a standstill) and **re-triggers** on a backward seek (the owned
    scrub behaviour, Design §7). Guard the editable animation fields with a diff/equality gate so they do not flood undo
    history (`feedback_zundo_partialize_not_snapshot_gating`).
14. **Test gate (objective):** `tsc --noEmit` 0, `bun test` green (extend the objects round-trip test to pin `animate` —
    both drivers — through build + export/import), `eslint` on the changeset, `next build` ✓. (GLSL/runtime visual is the
    studio launch — `feedback_enumerate_what_gates_execute_vs_read`.)
15. **Comprehension gate:** one ≤3-line question.

---

## Requirements

### Functional
- [ ] Any of `rotationDeg`, `scale`, `lateral`, `elevationM` may carry a `PropertyAnimation { driver?, from, to, at?,
      config? }`; the property springs `from → to`, released by the **approach-distance trigger** `at` (`d = position −
      s`), as a **closed-form** function — of `self.position` (`driver: "distance"`, default) or of `self.time` since arm
      (`driver: "time"`).
- [ ] A **`time`-driven** property **continues to settle while the vehicle is stopped** (the "finishes as you pull up"
      behaviour), then holds; a **`distance`-driven** property **freezes** when stopped.
- [ ] Absent an `animate` spec, every object renders **byte-identical to today**; absent `driver`, defaults to `distance`
      (guarantee 6.1 / 12).
- [ ] A malformed spec throws `JsError` at construction (O8), atomic, fail-loud.
- [ ] `responseDistance` (metres, distance) / `responseDuration` (seconds, time) sets the settle scale; the preset sets the
      overshoot character `ζ`.
- [ ] (P5) RoadForge can author, preview, scrub, and export/import an object's animation in **either driver** (time props
      preview under play).

### Non-functional
- [ ] **Determinism preserved** — a `distance` property's emit is a pure function of `(track, fixed object list,
      self.position)`; a `time` property's is a pure function of `(…, self.position, self.time, τ_trigger)` with
      `τ_trigger` deterministic given the update/seek history. Both FACT-gate-able with inputs pinned (Core Principle 13;
      the closed-form evaluator behind a pure `cargo test` seam — Principle 1, BLOCKING).
- [ ] **No per-frame allocation; the only runtime animation state is the bounded per-object trigger store** (one
      `Option<f32>` per animatable property, sized once at construction — Design §7). The immutable *config* model is
      untouched; the trigger store is engine runtime state, like `position` / `time`
      (`feedback_construction_time_config_over_builder`).
- [ ] **No renderer / GLSL / `engine-binding` change** — geometry is emitted in Rust; the zero-copy seam carries it
      (Design §5).
- [ ] **Studio scrub** — **exact** both directions for `distance` props; **deterministic-but-re-triggering** for `time`
      props (seek reconciles the trigger store — Design §7d). The accepted cost of the `time` driver.
- [ ] Additive, non-breaking — absent `animate` reproduces v1.2 exactly; absent `driver`, `distance`.

---

## Non-goals

- **Perpetual / never-settling idle oscillation** (a flag waving *forever* at a standstill) — a damped spring always
  settles, so ambient looping needs a separate oscillator primitive; out of scope. The `time` driver gives *one-shot*
  motion that completes while stopped, **not** perpetual motion (Decision 3).
- **A global wall-clock trigger decoupled from the object** (fire at `t = N` s regardless of where you are) — out; the
  `time` driver is **approach-triggered** so it stays tied to *this* object (Design §7; the resolved fork — see OQ8 note).
- **Numerical spring stepping** (the library default) — reserved; rejected for this engine in *both* drivers (Design §2 —
  even the `time` driver evaluates the closed form, storing one trigger time, not a `(position, velocity)` integrator).
- **JS-supplied easing functions** (a live per-frame callback, *or* an author-time JS baker) — rejected (OQ5). A live
  callback negates determinism / FACT / serialization / scrub (OQ1); easing is **internal Rust** only, isolated in
  `spring.rs` for developer fine-tuning. Arbitrary non-spring curves, *if* ever needed, are a future **data-curve** spec
  (serializable bézier / LUT, Rust-evaluated — §26/§28), **not** JS.
- **Keyframes with momentum continuity** (the spring's *distinctive* value — Design §3 honesty note) — the natural v1.3+
  extension; **OQ2** asks whether to pull a minimal case into v1.
- **Camera-facing / look-at animation** — the contract forbids camera-facing (Decision 1); animated `rotationDeg` yaws
  about world-up only, to *fixed* targets.
- **Animating `text-rendering`'s road-anchored labels** — cut (OQ7); no current use case and text-rendering is unbuilt.
  The scenery and text emit paths are separate, so nothing here blocks it later — revisit in `engine-text.v1` only if a
  need appears.
- **Animating non-geometric properties** (sprite/atlas cell → flipbook, alpha/tint) — geometry props only (`rotationDeg`,
  `scale`, `lateral`, `elevationM`); flipbook UV is a separate axis (reserved).
- **Collision / physics interaction** — scenery stays decoration; the deferred Foundations §11 concern is untouched.

---

## Open Questions

> **STATUS 2026-06-27: `OQ = ∅` → APPROVED (T3) → BUILT → `implemented` (T7).** All K=5 phases are gated (see
> the Implementation log at the foot of this doc); `D = {Q-P1…Q-P5}` awaits discharge at `in-review`. Original
> approval + build context below:
>
> **`OQ = ∅` (all 11 resolved) → APPROVED (T3) → BUILDING (T4).** Tiger's take-off-clearance executive
> order approved the RFC and began implementation; **T5 comprehension gates are WAIVED** (executive order, CLAUDE.md:167) —
> each phase's ≤3-line Q is still posed and **booked into debt `D`**, discharged at `in-review` before `approved`. The
> objective `test✓` gate is **NOT** waived — green at every phase.

- **OQ1 — Ratify closed-form over numerical stepping. ✅ RESOLVED 2026-06-27 → closed-form** (Tiger ratified the
  recommendation). Design §2 argues it decisively for *this* engine (determinism, scrub, statelessness) — and it holds for
  *both* drivers (even `time` evaluates the closed form, storing one trigger time, not a `(x,v)` integrator). *(Was the
  lead question.)*
- **OQ2 — Two-state v1, or pull a minimal keyframe case in? ✅ RESOLVED 2026-06-27 → two-state v1** (Tiger's scope call).
  Rationale: **targets are always the author's static specification, never dynamically user-driven at runtime** — so the
  interruptible-momentum case that justifies keyframes ("a second target arriving before the first settles") never arises.
  The two-state spring is therefore exactly right *as a physically-parameterized easing curve* (the authoring-model win
  over béziers — Design §3 honesty note); **keyframes-with-momentum stay reserved (v1.4+).**
- **OQ3 — Driver: relative approach distance `d = position − s` vs absolute `position`. ✅ RESOLVED 2026-06-27 → relative**
  (Tiger). Intuitive ("as you near *this* object"), and it is what arms *both* drivers — distance progresses in `d`; time
  arms when `d` crosses `at`.
- **OQ4 — Which properties in v1? ✅ RESOLVED 2026-06-27 → all four** (`rotationDeg`/`scale`/`lateral`/`elevationM`).
  **Tiger's directive: design open-for-extension for future properties** (PRINCIPLES.md §14 Open-Closed, §28 data-directed
  additivity). The axis of expected change is *new animatable properties* — close against it: define the property set
  **once** as a uniform enum/table that decode, validation, the trigger store, and `eval` iterate over; the *only*
  per-property code is a localized (read-the-constant-default, apply-the-scalar-to-the-quad) pair, compiler-guided by an
  exhaustive `match`. Adding a 5th property is then an **additive entry + its two hooks**, not edits scattered across
  schema / decode / emit / trigger store / studio (the §14 "same type-dispatch repeated across functions" smell).
  Calibration (Core Principle 1): **zero runtime cost** — a compile-time enum/`const` table, *not* dynamic dispatch in the
  hot emit, and no trait-object registry (that would be over-abstraction here).
- **OQ5 — Config surface + settle convention. ✅ RESOLVED 2026-06-27 → named presets, internal Rust only, NO JS** (Tiger).
  Author surface = named presets (`gentle`/`wobbly`/`stiff`/`noWobble`, research §2.2) + `responseDistance` /
  `responseDuration`, `γ_u = 4`, `responseDistance` default 15 m. **No JS-supplied easing** — *neither* a live per-frame
  callback *nor* an author-time JS baker (both assessed and rejected: a live callback negates OQ1 determinism / FACT /
  serialization; a JS baker is unneeded). All curve logic is **internal Rust**. **Separation directive (Tiger): keep the
  curve engine isolated in its own module** (`spring.rs`, the §1 "test-behind-a-seam") — the single home of the
  `preset → (k,c)/ζ` table, the regime math, the `γ_u` constant, and any future curve kinds — so a **developer can
  fine-tune presets / `(k,c)` / `γ_u` / add a curve kind by editing only that module**, with no ripple into decode / emit /
  studio (open-for-extension on the *curve* axis, §14/§28 — complements OQ4's *property* axis). The config carries only the
  preset *name*; the tunable numbers live in Rust.
- **OQ6 — Return-on-departure / re-trigger. ✅ RESOLVED 2026-06-27 → monotone, holds `to`** (Tiger). v1 springs
  `from → to` on approach and **holds `to`** after passing — no return-to-`from`, no pulse. Return/pulse stays deferred to
  keyframes (OQ2, reserved v1.4+).
- **OQ7 — Does `text-rendering`'s road-anchored label inherit animation? ✅ RESOLVED 2026-06-27 → CUT (out of scope now)**
  (Tiger: "no use case for it now"). Text-label animation is **not specified** in this RFC — the scenery emit and the text
  emit are separate paths, so cutting it removes a speculative cross-feature note and adds nothing to v1. If a use case
  appears once `text-rendering` is actually built, it is **`engine-text.v1`'s call then** — not pre-specified here.

### Added by the `time`-driver amendment

- **OQ8 — `seek` reconciliation policy for `time` props. ✅ RESOLVED 2026-06-27 → as recommended** (Tiger). Scrub *back*
  before the trigger → **un-arm**; scrub *across* the trigger → **arm at that instant**; nudge *within* the armed region →
  **hold `τ_trigger`** (no reset — the §7d bug-fix). Deterministic given the update/seek history; "scrub re-triggers on a
  crossing" is the documented, accepted behaviour. *(Also records the resolved fork: the `time` driver is
  **approach-triggered**, not a global clock.)*
- **OQ9 — `self.time` vs `paused` / standstill (ratify). ✅ RESOLVED 2026-06-27 → as designed** (Tiger). `self.time`
  advances on every unpaused `update` *independent of velocity* — **pause freezes** time springs; a **standstill
  (velocity 0, playing) does not** (what lets a sign finish while you are stopped).
- **OQ10 — Studio preview/scrub for `time` props. ✅ RESOLVED 2026-06-27 → preview-under-play + `time()` readout** (Tiger:
  "only [a play] button"). The distance playhead does not reproduce time-spring state (§7d), so v1 previews time props
  **under Play** (incl. at a standstill) and surfaces a `time()` readout in the transport. **No dedicated time-scrubber**
  (a recorded `t(s)` profile for exact time-prop scrubbing is a documented follow-on).
- **OQ11 — `responseDuration` default + one knob or two. ✅ RESOLVED 2026-06-27 → two separate knobs** (Tiger). Distinct
  `responseDistance` (metres, distance driver) and `responseDuration` (seconds, time driver) — separate config fields and
  separate studio inputs, the active one chosen by `driver` (no unit ambiguity). `responseDuration` **default 1.0 s**.

---

## Constraints

- **Byte-identical baseline** (guarantee 6.1 / 12, Core Principle 13) — `animate` absent ⇒ no change, byte-for-byte.
- **Fail-loud at the construction boundary** (Core Principle 3, §5/O8) — a malformed spec ⇒ `JsError`, never a silent
  default or a `NaN` that renders garbage.
- **Deterministic by construction** (§13 calibration; `feedback_*` determinism) — a `distance` value is a pure fn of
  `(track, object, self.position)`; a `time` value is a pure fn of `(…, self.time, τ_trigger)` with `τ_trigger`
  deterministic given the update/seek history. **No `(x,v)` integrator, no iteration-order dependence** — the trigger store
  is the *one* deliberate runtime state (one scalar per armed property, Design §7), and the FACT gate pins it.
- **The `time` driver's relaxation is bounded and owned** (Design §7) — the only new runtime state is the per-object
  trigger store (sized once, no per-frame alloc); arming lives in `update` / `seek` (`&mut self`), never in the `&self`
  emit; the scrub weakening (re-trigger) is documented, not silent.
- **Open-for-extension for new animatable properties** (Tiger's OQ4 directive; PRINCIPLES.md §14 Open-Closed / §28
  data-directed) — the property set is defined **once** (a uniform enum/table); adding a future property is **additive**
  (one entry + a localized read-default / apply-to-quad pair, exhaustive-`match`-guided), never scattered edits across
  schema / decode / emit / trigger store / studio. **Zero runtime cost** — compile-time dispatch, not a per-frame indirect
  call (Core Principle 1).
- **Risky math behind a pure-fn seam** (Principle 1, BLOCKING; `feedback_no_precedent_not_a_veto` — a standard combinator
  is fine) — the closed-form evaluator is `cargo test`-pinned before it touches the emit.
- **No renderer / GLSL touch; reuse the zero-copy seam** (Core Principle 1; Design §5) — emit-only, like the rotation RFC.
- **Verify before it hardens into tests** (`feedback_verify_review_finding_before_fixing`) — the worked closed-form
  numbers were advisor-corrected (Design §3); recompute any fixture independently before pinning.
- **ASCII / derive-before-code for the math** (`feedback_ascii_visualization`, `feedback_line_by_line_understanding`).
- **Studio round-trip integrity** (P5) — export then import preserves every `animate` field exactly (both drivers).

---

## Sub-tasks

**P1 — the evaluator (sketch; `spring.rs`):**

```rust
// Closed-form damped-spring value at driving-variable `drv` (engine-scenery-objects.v1.3 guar. 12).
// Pure fn of (spec, drv) — no state. The driver selects (at, scale); u normalizes scale so the envelope
// settles at u≈1 (γ_u=4). distance: drv = d = position−s. time: drv = self.time−τ_trigger (release at u=0).
pub fn eval(a: &PropertyAnimation, drv: f32) -> f32 {
    let (at, scale) = match a.driver {
        Driver::Distance => (a.at, a.response_distance),
        Driver::Time     => (0.0,  a.response_duration),   // armed → release at u=0, paced in seconds
    };
    let u = (drv - at) / scale;                   // dimensionless; below release ⇒ rest
    if u <= 0.0 { return a.from; }
    let zeta = a.preset.zeta();                   // c/(2√k) from the preset's (k,c); research §2.2
    let g = 4.0;                                  // γ_u: 4 decay-constants ≈ settled at u=1 (OQ5)
    let (y0, v0) = (a.from - a.to, 0.0);
    let y = if zeta < 1.0 {                       // under-damped (gentle/wobbly/stiff)
        let w  = g / zeta;                        // ω0_u = γ_u/ζ
        let om = w * (1.0 - zeta*zeta).sqrt();    // Ω_u
        let (a_, b_) = (y0, (v0 + g*y0) / om);
        (-g*u).exp() * (a_*(om*u).cos() + b_*(om*u).sin())
    } else {                                      // critically damped (noWobble): (A + B·u)e^(−γu)
        let (a_, b_) = (y0, v0 + g*y0);
        (-g*u).exp() * (a_ + b_*u)
    };
    if y.abs() < SETTLE_EPS { a.to } else { a.to + y }
}
```

**P3 — the clock + trigger store + arm/reconcile (sketch; `engine.rs`):**

```rust
// in update(dt), AFTER the `if self.paused { return }` guard:
self.time += dt;                                   // speed-independent — advances at a standstill
for (i, obj) in self.scenery.iter().enumerate() {  // bounded: in-range objects, like the emit
    let d = self.position - obj.s;
    for p in obj.animate.time_props() {            // each time-driven property
        let slot = &mut self.scenery_triggers[i][p];
        if slot.is_none() && d >= obj.animate.at(p) { *slot = Some(self.time); }   // level-triggered ARM
    }
}

// in seek(meters), after `self.position = meters.clamp(..)`, RECONCILE:
for (i, obj) in self.scenery.iter().enumerate() {
    let d = self.position - obj.s;
    for p in obj.animate.time_props() {
        let slot = &mut self.scenery_triggers[i][p];
        if d < obj.animate.at(p) { *slot = None; }              // region exit → un-arm
        else if slot.is_none()   { *slot = Some(self.time); }   // crossed in via seek → fresh arm at now
        // else: already armed & still in-region → KEEP τ_trigger (an in-region nudge must not reset to `from`)
    }
}
```

**P4 — emit integration** (`emit_scenery_into`, per visible object; the driving variable is driver-dependent):

```rust
// drv(p): distance → position−s ; time → time−τ_trigger (None ⇒ unarmed ⇒ rest at `from`)
let drv = |p| match obj.animate.driver(p) {
    Driver::Distance => Some(self.position - obj.s),
    Driver::Time     => self.scenery_triggers[i][p].map(|t0| self.time - t0),
};
let val = |p, konst| obj.animate.get(p).map_or(konst, |a| match drv(p) {
    Some(x) => eval(a, x),
    None    => a.from,                                                             // armed-not-yet ⇒ from
});
let lateral = val(LATERAL, obj.lateral);   // FIRST — feeds the cz sort key
// … cz = (base(lateral) − eye)·forward, sort …
let rot   = val(ROTATION,  obj.rotation_deg);
let scale = val(SCALE,     obj.scale);
let elev  = val(ELEVATION, obj.elevation_m);
// … build the quad with (lateral, rot, scale, elev) exactly as today …
```

*(Sketch — the real code threads `(i, obj)` explicitly rather than capturing them in closures, to satisfy the borrow checker.)*

---

## References

| Topic | File / URL |
|-------|-----------|
| **Research backing** — spring philosophy, the damped-oscillator math (closed form per regime), the `t→s` re-parameterization | `.claude/research/spring-animation-declarative-state-based-20260625.md` (run `wf_475a9ced-4fa`) |
| Amended contract (the target) | `.claude/contracts/engine-scenery-objects.v1.md` §1/§4/§5/§6/§9 (`1.2.0 → 1.3.0-draft`) |
| Structural precedent — additive optional `SceneryObject` field, emit-only | `.claude/tasks/scenery-object-rotation.md` (the `rotationDeg` amendment) |
| Owner RFC of the base feature | `.claude/tasks/roadside-objects.md` |
| Current emit (where animation slots in) | `packages/wasm-engine/src/engine.rs:738-844` (`emit_scenery_into`); the `cz` sort `:761-773` |
| The clock — `update(dt)` / `seek` / `set_paused` / `position()` | `packages/wasm-engine/src/engine.rs:260-291` |
| **`time` driver — clock + per-object trigger store + arm/reconcile** | Design §7; new `self.time` + trigger `Vec` in `engine.rs` (`update`:260 / `seek`:273) |
| **`time` driver — decision & owned cost (per-object state, scrub re-triggers)** | Decision 5; Design §2 / §7; OQ8–11 |
| Render path (no change) — per-frame `fill_scenery_and_view` + fixed stride | `packages/engine-binding/src/passes/scenary.ts:103-153` |
| Foundations — road-relative `(s, lateral)` model, `C(s)+N(s)·lateral` | `ENGINE_FOUNDATIONS.md` §4 |
| Foundations — billboards/sprites (fixed-facing, world-up) | `ENGINE_FOUNDATIONS.md` §13 |
| Foundations — depth/occlusion (unchanged) | `ENGINE_FOUNDATIONS.md` §9 |
| Foundations — determinism / FACT gate | `ENGINE_FOUNDATIONS.md` §11; `PRINCIPLES.md §11` |
| Decode twin (js-sys, `cellSpan`/`dividerColor`) | `packages/wasm-engine/src/decode.rs`; `memory/feedback_codec_twin_pin_edge_cases.md` |
| Studio consumer (P5) | `apps/studio/lib/objects.ts`, `ObjectsPanel`, the export/import payload |
| Build-time input ⇒ fail-loud, not untrusted | `memory/feedback_build_time_input_not_untrusted.md` |
| Gates: what executes vs reads (wasm-pack for decode, studio for GLSL) | `memory/feedback_enumerate_what_gates_execute_vs_read.md` |
| Construction-time immutable config (no builder, no mutation) | `memory/feedback_construction_time_config_over_builder.md` |

---

## Implementation log — T5 deferred comprehension debt (`D`)

> Under Tiger's take-off executive order (CLAUDE.md:167) each phase advances on `test✓` alone; the ≤3-line
> comprehension question is **posed and booked here**, answered at `in-review` before `approved` (T9 guard
> `D = ∅`). `test✓` itself is never waived.

- **P1 — closed-form evaluator · `test✓` 2026-06-27** (`spring_test` 6/6; `clippy` clean for the changeset).
  *Co-resident note:* 3 `lanes_test` reds are pre-existing — the uncommitted `LANE_WIDTH 4.0→3.25` WIP (proven:
  all 13 pass when `consts.rs` is stash-reverted); `track.rs`/`lanes_test.rs` are not in this changeset, so they
  are not fixed here.
  **Q-P1 (booked):** In `eval`, the under-damped constant is `B = γ_u·y0/Ω_u` (with `v0 = 0`). What would
  `B = 0` do to the motion just after release, and why does the *zero-velocity-at-release* boundary condition
  force `B` to be nonzero?
- **P2 — schema + decode + O8 validation · `test✓` 2026-06-27** (`scenery_test` 16/16 incl. the O8 rejects +
  the `+∞` regression guard; `decode_wasm_test` 15/15 under `wasm-pack test --node`; `clippy` clean).
  **⚠ Design decision needing your in-review ratification — Path B (parse-at-decode):** the contract O8 row
  had listed "unknown preset/driver" as a `SCENERY_ANIM` (validate-time) error, but the live `Driver`/`Preset`
  enums have no "unknown" variant, so an unknown string MUST reject at the **decode boundary** (the
  `Side`/`anchor` precedent — "validity IS the type"). I implemented Path B and amended contract §5 to match;
  `SCENERY_ANIM` is now the numeric-domain check only. (Path A — carry raw strings to O8 — has no precedent and
  re-parses; rejected. **Override at in-review if you disagree.**)
  **Q-P2 (booked):** In `PropertyAnimation::decode`, why must `driver` and `response_distance` be resolved
  BEFORE `at` is filled — and what would the distance-mode `at` default become if `at` were read first?
- **P3 — engine clock + per-object trigger store + arm/reconcile · `test✓` 2026-06-27** (`scenery_test` 19/19
  incl. clock advance/pause/standstill, arm-on-cross-records-time, and the seek-reconcile un-arm/arm/hold;
  `clippy` clean). `self.time` + `Vec<PropTriggers>` (the ONE runtime state, sized in `set_scenery`); arming
  in `update` (level-triggered, `is_none()`-guarded), reconcile in `seek` (Design §7d). OQ4: `PropKind` +
  `ALL` + `get` is now the single property-set accessor (it replaced P2's `props()`).
  **Q-P3 (booked):** In `arm_time_triggers` the condition is `slot.is_none() && d >= at`. If you drop the
  `is_none()` and arm whenever `d >= at`, what happens to an in-flight time spring's value every frame past
  the trigger, and why?
- **P4 — emit integration + cz-sort + guarantee 12 · `test✓` 2026-06-27** (`scenery_test` 23/23: byte-identical
  baseline, distance + time rotation matching `eval`, the stopped-at-the-sign progression, animated `lateral`
  feeding the sort + build; `clippy` clean). `emit_scenery_into` reads each property via `resolve_prop`
  (distance ⇒ `eval(spring, position−s)`; time ⇒ `eval(spring, time−τ)` or `from` while unarmed); animated
  `lateral` is resolved first for the cz key. **Renderer untouched** (no `engine-binding`/GLSL edit — the
  `road.frag.glsl` `M` is pre-existing WIP, not mine), so guar. 5/§5 holds; the GL-spy bun suite (apps/studio)
  + the wasm rebuild are exercised at P5.
  **Q-P4 (booked):** The emit sort pass indexes `scenery_triggers[lo + wi]` (absolute), not `[wi]`
  (window-relative). Why must the trigger store be indexed by the absolute object index, and what breaks with
  the window-relative `wi`? *(Now also test-backed — advisor flagged that single-object tests can't reach this
  path; added `time_emit_indexes_the_absolute_object_not_the_window_slot`: two objects, the earlier culled so
  `lo = 1`, which a `wi`-bug fails.)*
- **P5 — studio authoring (the consumer) · `test✓` 2026-06-27** (`tsc --noEmit` clean; `bun test` 73/73 incl.
  the animate threading + export/import round-trip + malformed-guard + the GL-spy `webgl-buffer-upload`;
  `eslint` clean on the changeset — 2 pre-existing `scripts/*` turbo-env warnings are co-resident, not mine;
  `next build` ✓; wasm rebuilt, `.d.ts` += `time()` additive only). `objects.ts` (+animate types, threaded
  through `buildScenery`), `project.ts` (shape guard to sibling depth + round-trip), `errors.ts`
  (`SCENERY_ANIM`), `ObjectsPanel` (per-property spring editor — driver / from / to / preset / response / at),
  `store.ts` (the existing reference-gate already covers animate edits — no new gate needed), and the
  `TransportBar`/`Preview`/`store` `time()` wall-clock readout (OQ10 — `t = N.N s`, advances under Play even
  at a standstill). The runtime
  scrub-verify (animation visible in the studio) is the studio launch, per
  `feedback_enumerate_what_gates_execute_vs_read`.
  **Q-P5 (booked):** A `time`-driven spring previews only under Play, not by dragging the distance timeline.
  Why does a distance `seek` NOT advance a time spring, and which engine method must run for it to progress?

**Status: `implemented` (T7) 2026-06-27** — all K=5 phases built + gated (`test✓` every phase). `D = {Q-P1 …
Q-P5}` is booked, to be discharged at `in-review` (the T9 guard `D = ∅`) before `approved`. Next: **T8 — open
the review** (`M_review`: track-C workflow + Tiger's track-T → reconcile → settle), where the 5 comprehension
questions are answered and the Path-B (OQ-decode) call is ratified.

### Scope addition 2026-06-27 — v1.4: 3-axis rotation (pitch + roll) + `s` as an animatable property

After `implemented`, Tiger requested two extensions (both decided via AskUserQuestion):

1. **Roll + pitch** (the rotation axes reserved in `scenery-object-rotation.md` — v1.1 shipped yaw only):
   implement the **full 3-axis rotation** and make all three angles **animatable now**. The emit composes
   `R = R_yaw · R_pitch · R_roll` over the card's local frame (ê_x = right = N(s), ê_y = world-up, ê_z =
   tangent), pivot at the base foot-center; a corner is `foot + lx·right' + ly·up'`. **Byte-identical at
   yaw = pitch = roll = 0** (the pre-rotation baseline — verified by `rotation_zero`); at pitch = roll = 0 with
   any yaw it reproduces the v1.1 yaw up to ≤ 1 ULP (FP association). Pitch/roll geometry is pinned by the new
   `pitch_90` / `roll_90` emit-pins, animated pitch by `animated_pitch_emits_as_a_constant_pitch_of_eval`. This
   **deliberately surrenders** v1.1's world-up "standing billboard" invariant (the reason they were reserved).

2. **`s` as an animatable property** — the object **travels along the road** (its rendered position springs
   `from → to`). Decision: **"fixed anchor, render moves"** — the authored `s` stays the immutable **anchor**
   for the cull, the back-to-front sort, AND the driver reference (`d = position − anchor_s`), so the spring
   **never self-references** (the `s`↔driver circularity Tiger flagged) and the binary-search window stays
   valid; the emit samples the road frame at the **rendered** `s`, and the cull **widens by the max
   `s`-displacement** (computed once in `set_scenery`) so an object whose render moved it into view isn't
   dropped. (`s` is a property, not a driver — the earlier `setDriver` relative↔absolute boundary-drop is
   unaffected.)

**Property set 4 → 7** (`rotationDeg`/`pitchDeg`/`rollDeg`/`scale`/`lateral`/`elevationM`/`s`), all via the OQ4
`PropKind` exhaustive-match machinery (one variant + field + emit arm each — no scattered edits). Contract amended
to **`1.4.0-draft`** (additive: §4 schema, guarantee 10 = 3-axis, guarantee 12 = 7 props + the `s` anchor model,
O6 extends to pitch/roll finite, §1/§9). **`test✓`:** cargo `scenery_test` **28/28** (+ `pitch_90` / `roll_90` /
`s_animation` / `animated_pitch...`, `rotation_zero` byte-identical) · `clippy` clean · `wasm-pack` decode **15/15** · studio `tsc` +
`bun` **74/74** + `eslint` changeset-clean + `next build` ✓ · wasm rebuilt (`.d.ts` unchanged — the new props are
config-only). No comprehension-debt booked (these were implemented directly, not under the T5 executive-order waiver).
