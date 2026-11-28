# Task: Scenery Idle Oscillation — a per-property LFO (perpetual ambient loop)

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> v1 scenery animation (`engine-scenery-objects.v1.4`) is **one-shot**: a property springs `from → to` and **settles**
> (distance driver = state-based, *freezes when stopped*; time driver = approach-armed, settles once). It deliberately
> **reserved "perpetual / idle oscillation"** (§9) — a sign that **bobs forever**, a flag that **waves**, a windmill
> that **spins** — because that flips the "freezes when stopped" character. v1.4 added a `self.time` wall-clock that
> advances even at a standstill, so the infrastructure now exists to un-reserve it **cheaply**. This RFC adds a
> per-property **oscillator (LFO)**: `value(t) = base + amplitude · wave(((self.time + phase) mod period)/period)` — a
> **pure function of `self.time`**, periodic by construction, **seamless at the wrap** when the waveform is periodic
> (a `sine` is C∞). It needs **no arm, no reconcile, no per-object trigger store** — emit stays `&self`. It is the
> **simplest** animation kind, and it **sidesteps the whole time-keyframe complexity** (no settle, no
> momentum-under-interruption, no session to reconcile). **Tradeoff accepted (the conscious flip):** it is
> **wall-clock**, not a pure function of `position` — so it is *not* strict-replay-deterministic (same bucket as the
> time driver, contract 6.2's carve-out) and *not* scrub-exact — but for **ambient** motion that is exactly correct
> (you want the flag to keep waving regardless of where you scroll). **Absent `oscillate` ⇒ byte-identical.**

---

## Context

**What v1 does** (`engine-scenery-objects.v1.4`, `232fa73`): a `SceneryObject.animate: SceneryAnimation` may carry a
`PropertyAnimation` (a closed-form damped spring) on any of the seven geometry props
(`rotationDeg`/`pitchDeg`/`rollDeg`/`scale`/`lateral`/`elevationM`/`s`), evaluated via `resolve_prop` in the emit.
The distance driver is a pure fn of `position` (freezes when stopped); the time driver arms on approach then settles
on the `self.time` clock (`engine.rs` — advances even at velocity 0). Both **settle to a final value**; the contract
twice **reserves "perpetual / never-settling idle oscillation" as a Non-goal** (`engine-scenery-objects.v1` §9; the
v1 animation RFC Non-goals).

**Why now.** The résumé scene wants **ambient life** — a road sign that sways, a banner that ripples, a wheel that
turns — motion that is *not* tied to approach or settling, that simply *lives* while you read. v1's spring can't
express it (it always settles). But v1.4 already shipped the one piece an ambient loop needs: **a clock that runs at
a standstill** (`self.time`). So the un-reserve is now a small, isolated addition — not new infrastructure.

**The model (an LFO — a low-frequency oscillator modulating a property).** Take `self.time`, fold it into a phase
with `mod period`, feed a periodic waveform:

```
self.time ─► u = ((self.time + phase) mod period) / period ∈ [0, 1)      (a sawtooth phase ramp)
                u
              1 ┤   ╱|   ╱|   ╱|
              0 ┤__╱ |__╱ |__╱ |___► self.time
                   ▲ wrap (1 → 0): the value JUMPS here UNLESS wave(0) == wave(1)  ← the one rule

value(t) = base + amplitude · wave(u):
   sine:      ∿∿∿∿∿     wave(u) = sin(2π u)   → wave(0)=wave(1)=0 AND wave'(0)=wave'(1) → C∞ seamless, FREE
   triangle:  /\/\/\     wave(0)=wave(1)       → C⁰ seamless (a velocity kink at the peaks — fine for a bob)
```

The `mod`'s wrap is the only subtlety, and a **periodic waveform dissolves it** — unlike a looping keyframe chain
(which would need the last keyframe to *settle onto* the first, carrying velocity across the seam). That is why this
is its own feature and not "keyframes with a `loop` flag": **no seam logic, no momentum, no keyframe table.**

---

## Decision

Add an optional per-property **oscillator** to `SceneryObject`: `oscillate: SceneryOscillation`, a map mirroring
`SceneryAnimation`'s slots **minus `s`** (six slots, OQ5), each an `Oscillation { waveform?, amplitude, period, phase? }`. A property with an
oscillator renders `base + amplitude · wave(((self.time + phase) mod period)/period)` — a **pure function of
`self.time`** evaluated in `resolve_prop`, **no arm / reconcile / trigger store / per-object runtime state** (emit
stays `&self`). `waveform` defaults to **`sine`** (trivially seamless); `phase` is in **seconds** (OQ6). A prop
**composes** spring + oscillation (**C1**, OQ2⊗OQ4): `final = (spring or base) + amplitude·wave` — the LFO is
**always on, riding the live spring value** (an envelope + an LFO tremolo; **no settle-gate, no turn-on snap**).
Compose is allowed on the **five unbounded props**; **`scale` is single-channel** (spring XOR osc — keeps its
domain guard simple) and **`s` is not oscillatable** (OQ5). **Absent `oscillate` ⇒ byte-identical.** It is
**wall-clock** (ambient): runs at a standstill, freezes only on pause (OQ7) — *not* position-scrubbable, by design.

---

## Architecture / Design

### Why this is the *simplest* animation kind (cheaper than the time driver, far cheaper than time-keyframes)

| | distance spring (v1) | time spring (v1.4) | **idle oscillation (this)** |
|---|---|---|---|
| driver | `position` (pure) | `self.time` + arm | `self.time` (no arm) |
| per-object runtime state | none | **trigger store** (`τ`, armed) | **none** ✅ |
| arm / reconcile FSM | none | yes (OQ8 — 3 cases) | **none** ✅ |
| settle / final value | yes | yes | **never (loops)** |
| emit signature | `&self` | `&self` (+ `update`/`seek` write the store) | **`&self` only** ✅ |
| seam handling | n/a | n/a | **none** (periodic waveform) |

The oscillator reads two things that already exist — `self.time` (a field) and the immutable `Oscillation` spec — and
returns a value. There is **nothing to store, arm, or reconcile**. That is the whole point of choosing an LFO over
"time-keyframes with a loop": it is a parametric wave, not a stateful session.

### The evaluator (the curve engine — lives with the spring)

In `spring.rs` (the "animation curve engine," isolated for dev tuning — v1 OQ5), add:

```
eval_oscillation(spec, time) -> f32:
    u    = ((time + spec.phase) mod spec.period) / spec.period      // ∈ [0,1)  — guard period > 0 at decode
    w    = match spec.waveform {                                   // wave ∈ [−1, 1], w(0)=w(1) (seamless)
             Sine     => sin(2π·u),                                 // 0 at u=0 (asc), +1 @ .25, −1 @ .75
             Triangle => 1 − 4·|frac(u + 0.25) − 0.5|,              // SAME phase convention as sine (not 1−4|u−.5|)
           }
    spec.amplitude · w                                             // the OFFSET added to the prop's base value
```

**Domain (which props are safe to perturb — the O9 guard + the `s` deferral).** Five props are **unbounded** —
`rotationDeg`/`pitchDeg`/`rollDeg`/`lateral`/`elevationM` accept any `base ± amplitude`. **`scale` must stay > 0**
(a non-positive scale inverts/collapses the card), so O9 guards `base − |amplitude| > 0`. **`s` would need three
things at once** — a clamp into `[0, track_length]` (else `sample()` of an out-of-range `s`), the v1.4 cull-widening,
and sort edges — for the *weakest* effect, so v1 **defers `s`** (OQ5): oscillate the six clean props, leave `s` to a
spring/keyframe.

`resolve_prop` **composes** (C1): `base = animate[prop] ? eval_spring(animate[prop], driver) : konst` (the spring
*or* the authored constant), `offset = oscillate[prop] ? eval_oscillation(oscillate[prop], self.time) : 0`,
`final = base + offset`. The LFO is **always on, riding the live `base`** — no settle-gate, no turn-on snap (the
rejected **C2** alternative gates the LFO until the spring settles, which needs a `settled?` predicate **and** an
amplitude fade-in to avoid a jump; C1 is the truly-stateless `+`). **Byte-identical** absent the spec (the `+ 0`
branch). A composed prop is **half position-deterministic** (the spring) **+ half wall-clock** (the LFO) — squarely
inside OQ1's carve-out. The `cz`-sort and `s`-anchor read `final` exactly as before (guarantee 12 extends).

**Small numbers** (sine, `amplitude = 10°`, `period = 2 s`, `phase = 0`): at `t = 0.5 s`, `u = 0.25`,
`sin(2π·0.25) = 1` ⇒ `+10°`; at `t = 1.0`, `u = 0.5`, `sin(π) = 0` ⇒ `base`; at `t = 1.5`, `u = 0.75`,
`sin(3π/2) = −1` ⇒ `−10°`; at `t = 2.0`, `u = (2 mod 2)/2 = 0` ⇒ `base` (**looped, no jump** — `sin(0) = sin(2π)`).

### Determinism — the honest bucket

The oscillation is a **pure function of `self.time`** (deterministic *given* the time value) — but `self.time` is the
**wall-clock** (accumulated `dt`, frame-pacing-dependent), so the rendered phase is **not replay-identical** across
runs and **not reconstructable from `position`** (a scrub doesn't move it). This is the **same carve-out the time
driver already took** from contract guarantee 6.2 (determinism is *position*-scoped; the wall-clock channel is
explicitly outside it). For **ambient** motion this is the correct behavior, not a regression: the flag should keep
waving wherever you scroll, and freeze only when the transport pauses (`self.time` stops on `set_paused`).

### Foundations grounding (reference-attachment)

- **Foundations §4** (road-relative model — geometry props are **derived**, not stored world coords). The oscillator
  only perturbs a **derived** property as a pure fn of `self.time`; no new stored world state. ✅
- **Foundations §13** (axial billboard emit). The oscillated props feed the **same** §13 corner construction v1
  already routes; **no render-path change** (the `scenary.ts` zero-copy seam re-emits per frame).
- **Foundations §1 + PRINCIPLES §11** (determinism/idempotency) — invoked **honestly**: the oscillation is *pure in
  `self.time`* but `self.time` is wall-clock, so it sits in the time driver's documented carve-out, not the
  position-deterministic core.
- **`self.time` source:** the v1.4 clock (`engine.rs` — "speed-INDEPENDENT, so a standstill still advances it"), the
  exact field this feature needs.

---

## Implementation Plan

> Phase exits `verified:N` on the objective `test✓` gate green **and** a ≤3-line comprehension Q (unless deferred).

### Phase 1 — the oscillator evaluator (`spring.rs`)

1. Add `Waveform { Sine, Triangle }` + `eval_oscillation(spec, time) -> f32` (the `mod`-phase + waveform above). Pure,
   no allocation, no state.
2. **Test gate (objective):** `cargo test --test spring_test` — **exact oracle in-test** (the v1 discipline,
   `[[feedback-verify-review-finding-before-fixing]]`): (a) **seamless wrap** — the value is **continuous** across
   the wrap (no jump: `eval(period − ε) ≈ eval(0)`), and periodic within fp tol. *(NOT byte-exact across a full
   period — `(t+period).rem_euclid` rounds differently than `t.rem_euclid`; the test caught this over-claim, the
   advisor discipline.)* (b) **shape** — sine peak/zero/trough
   at `u = .25/.5/.75` vs the `sin` oracle; triangle `wave(0)=wave(1)`, peak at `u=.5`; (c) **phase** — two specs
   differing only in `phase` are time-shifted copies; (d) **amplitude/period scaling** — doubling `amplitude` doubles
   the offset; halving `period` doubles the frequency.
3. **Comprehension gate (subjective):** one ≤3-line question.

### Phase 2 — schema + decode + emit + contract amendment

1. `contract.rs`: `Oscillation { waveform: Waveform, amplitude: f32, period: f32, phase: f32 }` (`phase` in seconds,
   OQ6); `SceneryOscillation` (**six** optional slots — the `SceneryAnimation` twin **minus `s`**, OQ5);
   `SceneryObject.oscillate: Option<SceneryOscillation>`.
2. `decode.rs`: `Oscillation::decode` + `SceneryOscillation::decode` (the `PropertyAnimation`/`SceneryAnimation`
   twins); wire `oscillate`. Validate (**O9** — number coordinated at landing with the sibling amenders): `amplitude`
   finite, `period` **> 0** & finite, `phase` finite, `waveform` a known enum; the **`scale` single-channel rule**
   (C1 compose is allowed on the five unbounded props, but `scale` in **both** `animate` and `oscillate` ⇒ error —
   this keeps `scale`'s guard a single-channel check; the combined spring-range + osc guard is reserved); and the
   **`scale` domain guard** — `base − |amplitude| > 0` when `scale` oscillates (no ≤ 0 = inverted / collapsed card).
   The five unbounded props compose freely (no guard); `s` is absent from the type (OQ5). Error code `SCENERY_OSC`
   (the `SCENERY_ANIM` twin).
3. `engine.rs` `resolve_prop`: **compose** `final = base + offset` (C1 — `base` = spring or konst, `offset` =
   `eval_oscillation(spec, self.time)` or 0); `set_scenery` stores the spec (immutable; **no precompute, O(1) eval**).
   `s` isn't oscillatable (OQ5) ⇒ **no `max_s_displacement`/cull interaction**. The `cz`-sort already re-reads
   `resolve_prop` per frame, so an oscillating `lateral`/`elevationM` sorts correctly for free.
4. Contract amend `engine-scenery-objects.v1` (additive; version + O-number **coordinated at landing** per the board's
   renumber rule — keyframes eyes 1.5.0/O9 too): `oscillate` schema, **O9**, **guarantee 12** extended (an
   oscillating prop = `base + amplitude·wave`, wall-clock, byte-identical absent), un-reserve idle oscillation in §9.
5. **Test gate (objective):** `cargo test --test scenery_test` — (a) an oscillating prop emits as a constant card =
   `base + eval_oscillation(spec, self.time)` at a fixed `self.time`; (b) **compose** — a prop with **both**
   `animate` + `oscillate` emits = `eval_spring(driver) + eval_oscillation(self.time)` (C1, byte-exact at a fixed
   `(position, self.time)`); (c) a non-animated / non-oscillating object is **byte-identical** to v1 — plus
   `wasm-pack test --node` (decode round-trip + the O9 rejections: `scale` in both channels, `scale` domain
   `base − |amplitude| ≤ 0`).
6. **Comprehension gate (subjective):** one ≤3-line question.

### Phase 3 — studio authoring + live preview

1. `apps/studio`: an **oscillator editor** in `ObjectsPanel` (per prop: waveform / amplitude / period / phase),
   feeding `oscillate`; the existing rAF loop already advances `self.time`, so the preview **loops live** with no new
   transport (the v1.4 `time()` readout pattern — no time-scrubber).
2. **Test gate (objective):** `bun test` round-trip (`Oscillation` ⇄ config; `scale` single-channel rule surfaced) + `tsc` +
   `next build`; headless capture shows a prop looping under play.
3. **Comprehension gate (subjective):** one ≤3-line question.

---

## Requirements

### Functional
- [ ] A property may carry an `Oscillation`; it renders `base + amplitude · wave(((self.time + phase) mod period)/period)`.
- [ ] `sine` (default) loops **seamlessly** (C∞); `triangle` loops seamlessly (C⁰).
- [ ] `phase` desyncs objects (two identical signs can bob out of step).
- [ ] A prop may **compose** `animate` + `oscillate` (C1: `final = base + amplitude·wave`, LFO always-on) on the five unbounded props; **`scale` is single-channel** (fail-loud O9 if both); **`s` not oscillatable**.
- [ ] Studio authors an oscillator and previews it looping live.

### Non-functional
- [ ] **`emit_scenery_into` stays `&self`** — no arm, no reconcile, no per-object runtime state (the simplest kind).
- [ ] **Byte-identical** absent `oscillate`.
- [ ] Eval is **O(1)** per prop — no precompute, no allocation (v1 oscillates only the six **unbounded** props ⇒ no cull/range interaction; `scale`'s one bound is a decode-time guard, `s` is deferred).
- [ ] Honestly **wall-clock** — not position-deterministic / not scrub-exact (the time-driver carve-out, stated in the contract).
- [ ] Zero new runtime dependencies.

---

## Non-goals
- **C2 gated composition** (the LFO turns on only *after* the spring settles) — reserved; v1 uses **C1** (LFO always-on, no gate / no turn-on snap). C2 needs a `settled?` predicate + an amplitude fade-in.
- **Composing on `scale`** (spring + osc on the same `scale`) — reserved (the combined spring-range + osc-amplitude domain guard); `scale` is single-channel in v1.
- **Looping keyframe chains** (`scenery-animation-keyframes` + a `loop` flag with a momentum-carrying seam) — a *different*, richer feature; this RFC is the parametric-wave LFO, no keyframe table.
- **Modulated oscillation** (LFO-of-LFO: amplitude/frequency themselves animated), **noise/Perlin ambient**, **per-axis phase coupling**, **non-periodic / evolving** motion.
- **Oscillating the object's `s`** (arc-length jitter) — reserved (OQ5): it alone needs a `[0, track_length]` clamp + the v1.4 cull-widening + sort edges, for the weakest effect; author `s` motion with a spring/keyframe.
- **Position-driven oscillation** (a wave over `s` rather than `t`) — that *is* expressible as a distance spring's domain; out of scope here.
- **Making the oscillation replay-deterministic** — it is wall-clock by design (ambient); strict replay stays the distance driver's job.

---

## Open Questions

**All 7 resolved 2026-06-28 (Tiger) ⇒ `OQ = ∅`. T3 APPROVED + T4 BEGUN + 🛬 IMPLEMENTED (T7) 2026-06-28** via take-off-clearance executive order (T5 comprehension gates waived → debt `D = {P1–P3 Qs}`, discharged at in-review; `test✓` ran every phase). Heading to in-review.

- **OQ1 (lead) — RESOLVED 2026-06-28 → YES (Tiger).** Un-reserve perpetual oscillation: the **wall-clock ambient** model is ratified — runs at a standstill, freezes on pause, *not* position-scrubbable (the conscious flip from v1's "freezes when stopped"; it widens the time-driver's 6.2 carve-out, accepted). The §9 un-reserve binds at the contract amendment.
- **OQ2 ⊗ OQ4 — RESOLVED 2026-06-28 → C1 COMPOSE + parallel map (Tiger).** A prop may carry **both** `animate` + `oscillate`; `final = (spring or base) + amplitude·wave` (**C1**: the LFO is **always on, riding the live spring** — an envelope + an LFO tremolo; **no settle-gate, no turn-on snap** — the gated **C2** alternative is rejected for its snap + the `settled?`/fade-in cost). Schema = a **parallel `oscillate` map** (additive — existing `animate` decode/tests untouched, byte-identical), *not* a union-per-slot (which would change the `animate` slot type). **Scope:** compose on the **five unbounded props**; **`scale` single-channel** (combined-range guard reserved), **`s` not oscillatable** (OQ5).
- **OQ3 — RESOLVED 2026-06-28 → `sine` + `triangle` (Tiger).** `triangle` shares `sine`'s phase convention — `wave(0) = 0` ascending, peak `.25`, zero `.5`, trough `.75` (`1 − 4·|frac(u + .25) − .5|`, *not* the naïve `1 − 4|u − .5|` which starts at the trough) — so flipping the waveform doesn't shift the bob; its kink sits at both extrema. `sawtooth`/`square` deferred (not seamless without a ramp).
- **OQ4 — RESOLVED with OQ2 above → parallel `oscillate` map.**
- **OQ5 — RESOLVED 2026-06-28 → SIX PROPS (Tiger).** Oscillatable = `rotationDeg` / `pitchDeg` / `rollDeg` / `scale` / `lateral` / `elevationM` — **five fully unbounded**; `scale` carries the one O9 domain guard (`base − |amplitude| > 0`). **`s` is deferred/reserved**: it alone needs a `[0, track_length]` clamp *and* the v1.4 cull-widening *and* sort edges, for the weakest effect (arc-length jitter) — author `s` motion with a spring/keyframe instead. (Same defer-the-complexity logic that deferred time-keyframes.)
- **OQ6 — RESOLVED 2026-06-28 → seconds (Tiger).** `phase` is in seconds (same unit as `period`, default 0).
- **OQ7 — RESOLVED 2026-06-28 → inherit (Tiger).** Pause/standstill inherits the v1.4 clock: **freezes on `set_paused`** (`self.time` stops), **runs at velocity 0** (`self.time` advances).

---

## Constraints
- **`emit_scenery_into(&self)` stays `&self`** — the oscillation is a pure read of `self.time` + the immutable spec; no per-object runtime state (Core Principle 2/13; the win over the time driver).
- **Seamless by construction** — only periodic waveforms (`wave(0) == wave(1)`); the `mod` wrap must not snap (FACT-pinned P1 a). `period > 0` enforced at decode (fail-loud O9, PRINCIPLES §7 — no `mod 0` / divide-by-zero).
- **Byte-identical absent** — `oscillate` omitted reproduces v1 exactly (`[[feedback-codec-twin-pin-edge-cases]]` for the decode twin).
- **Honest determinism** — the contract must **state** the wall-clock carve-out (not pure-fn-of-position, not scrub-exact), reusing the time driver's 6.2 exception; do not over-claim determinism (`[[feedback-verify-review-finding-before-fixing]]`).
- **FACT numbers from an in-test oracle** — sine/triangle values computed in-test, never asserted from prose (the v1 advisor catch).
- **Zero runtime dependencies; core stays dep-free** (`[[feedback-construction-time-config-over-builder]]`).
- **O-number / contract-version coordination** — `O9` and the draft version are coordinated *at landing* with the sibling amenders (keyframes, atlas-cells) per the board's renumber rule (`[[feedback-renumber-grep-all-refs]]`).

---

## Sub-tasks
- **P1.** `spring.rs`: `Waveform` + `eval_oscillation`; FACT pins (seamless wrap byte-exact · shape vs `sin` oracle · phase shift · amplitude/period scaling).
- **P2.** `Oscillation`/`SceneryOscillation`/`SceneryObject.oscillate` (TS + Rust); `decode` twins + O9 (finite, `period > 0`, `scale` single-channel + domain guard, `SCENERY_OSC`); `resolve_prop` compose branch; contract amend (schema, O9, guarantee 12, §9 un-reserve).
- **P3.** `ObjectsPanel` oscillator editor; round-trip + `scale` single-channel rule surfaced; live-loop preview (no scrubber).

---

## References

| Topic | File / URL |
|-------|-----------|
| Parent RFC (v1 spring animation, the `self.time` clock + `PropKind` machinery) | `.claude/tasks/scenery-object-animation.md` |
| Sibling (NOT this — the momentum keyframe chain; a `loop` flag there would be the *other* approach) | `.claude/tasks/scenery-animation-keyframes.md` |
| Contract to amend (the `animate` schema, guarantee 12, §9 reserved list) | `.claude/contracts/engine-scenery-objects.v1.md` |
| Road-relative derived-state model | `ENGINE_FOUNDATIONS.md` §4 |
| Axial billboard emit (the oscillated props feed it) | `ENGINE_FOUNDATIONS.md` §13 |
| Determinism / idempotency (invoked honestly — the wall-clock carve-out) | `ENGINE_FOUNDATIONS.md` §1 · PRINCIPLES §11 |
| The `self.time` wall-clock (advances at a standstill) | `packages/wasm-engine/src/engine.rs` (`update`: `time += dt`) |
