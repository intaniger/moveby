# Task: Scenery Animation Keyframes — momentum across multiple targets

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> The v1 scenery animation (`engine-scenery-objects.v1.4`) springs each property between **exactly two**
> states (`from → to`, one release at `at`). The spring research
> (`spring-animation-declarative-state-based-20260625.md` **§5.5**) proved that a two-state spring is
> *just a fixed spatial easing curve* — equivalent in kind to an ease-out-back bézier; **the damped-spring
> formalism only earns its keep at KEYFRAMES**, where a second target arrives before the first has settled
> and the **carried velocity** gives a momentum continuity that is "the genuinely-hard-to-author-as-béziers
> case." This RFC **un-reserves "keyframes-with-momentum"** (contract **§9**) by generalizing
> `PropertyAnimation` to a sorted sequence of `{at, value}` keyframes, evaluated as a **forward-carried
> closed-form chain** — still a *pure, deterministic, scrubbable* function of the driver (Foundations §4 /
> PRINCIPLES §11). The existing `from/to/at` two-state becomes the **2-keyframe special case (byte-identical)**.
> **Tradeoff accepted:** a small construction-time **boundary table** per animated keyframe chain (precomputed at
> `set_scenery`, the `max_s_displacement` grain) so per-frame eval stays `O(log K)`; and **v1 is
> distance-driver-only** — time-driver keyframes (the arm/reconcile interaction) and per-segment spring configs
> stay reserved.

---

## Context

**What v1 does** (`engine-scenery-objects.v1.4`, shipped `232fa73`): any of a `SceneryObject`'s seven geometry
properties (`rotationDeg`/`pitchDeg`/`rollDeg`/`scale`/`lateral`/`elevationM`/`s`) may carry one
`PropertyAnimation { driver, from, to, at, config }` — a damped oscillator evaluated **in closed form** (not
numerically stepped) as a pure function of the driver: `distance` (`d = position − s`, settles over
`responseDistance` m) or `time` (`self.time − τ_trigger`, settles over `responseDuration` s). It springs **one**
transition: held at `from` before `at`, eased `from → to` after. `emit_scenery_into(&self)` stays pure;
determinism (contract guarantee 6.2) and studio scrub-exactness hold for the distance driver.

**Why it is insufficient — the honest limit the research already named.** From the v1 research §5.5
*"what the spring actually buys, and what it doesn't"* (verbatim): *for a single two-state target the closed-form
spring `x(s)` is just a fixed spatial easing curve … you could bake the same waveform with hand-tuned bézier
control points. The closed-form-in-`s` model discards the one property the research names as springs' entire
reason to exist over tweens — interruptibility.* The spring **uniquely** earns its keep only at
*"keyframes with `(x, x′)` carried across boundaries: when a second target arrives before the first has settled,
momentum continuity is automatic and deterministic in `s` — the genuinely-hard-to-author-as-béziers case."*
The contract records this as a **reserved** extension twice (§4 line: *"keyframes-with-momentum … are reserved
(§9)"*; the v1 OQ2 honesty note). Today there is **no way** to author, say, a sign that yaws **toward** you on
approach, **holds** as you read it, then yaws **away** as you pass — three targets with momentum through each —
without three separate objects or a hand-faked curve that cannot carry velocity across a re-target.

**The model (research §5.5) — a step-function target the spring chases.** A property declares its target as a
**piecewise-constant function of the driver `u`**; the spring smooths the (discontinuous) steps into one C¹ curve:

```
target(u)                  the value the spring is chasing (a step function of the keyframes)
 v₂ ┤            ┌──────────              keyframes = [ {at₀,v₀}, {at₁,v₁}, {at₂,v₂} ]   (sorted by at)
 v₀ ┤────────┐   │                        target(u) = v_k  for  u ∈ [at_k, at_{k+1})
 v₁ ┤        └───┘                         before at₀: held at v₀ (rest)
    └────┬───┬───┬──────► u (driver: metres for distance)
       at₀  at₁  at₂

x(u)  (the spring chasing target, carrying momentum across each at_k):
        ╭─╮         ← overshoot: at at₂ the spring still carries velocity toward v₁,
 ──────╯   ╰──╮       so re-aiming at v₂ launches with v₀≠0 → a natural, momentum-ful curve
              ╰────   a bézier chain would either stop-restart at at₂ or need hand-tuned C¹ tangents
```

---

## Decision

Generalize a property's `PropertyAnimation` to carry **`keyframes: [{at, value}]`** (sorted ascending by `at`,
in driver-units). The animated value is the **closed-form damped spring chasing the step-function target**
(`target(u) = value_k` on `[at_k, at_{k+1})`), with the spring's `(value, velocity)` carried across each keyframe
boundary for C¹ continuity (momentum). **Keyframes are spring *targets*, not pass-through waypoints** — the value
**lags and overshoots** each `value_k` rather than touching it exactly at `at_k`; that lag/overshoot *is* the
momentum feature (a pass-through model would defeat the whole point and reduce to a bézier). The per-keyframe
**boundary states are precomputed once at `set_scenery`** (a pure fn of the immutable config — the same
construction-time derived-state pattern as the precomputed sample table), so per-frame eval is **`O(log K)`** and
stays a **pure, deterministic, scrubbable function of the driver with no per-frame spring state**. The existing
`from/to/at` two-state **desugars to the 2-keyframe chain `[{at₀, from}, {at, to}]`** and must stay
**byte-identical**. **v1 = distance driver only**; **time-driver keyframes, per-segment spring configs, and
perpetual/idle oscillation stay reserved** (§9).

---

## Architecture / Design

### The closed-form chain (the load-bearing decision — ratify as OQ1)

Each segment `k` (the interval `[at_k, at_{k+1})`, target `value_k`) is one closed-form damped-spring solution of
research **§4**, in the dimensionless `u = (drv − at_k)/L` (`L =` the chain's one `responseDistance`). The solver
needs the value **and its derivative** (v1 needed only the value): per the under-damped form,

```
y(u)  = e^(−γu) [ A·cos(Ωu) + B·sin(Ωu) ]                     y = x − value_k   (displacement from target)
y′(u) = e^(−γu) [ (−γA + ΩB)·cos(Ωu) − (ΩA + γB)·sin(Ωu) ]    A = y0 ,  B = (v0 + γ·y0)/Ω   (research §4.1)
```

**Precompute the boundary states once (Foundations §4/§5 grain — not a per-frame walk).** The spring's state at
each keyframe boundary `at_k` — call it `(b_k, ḃ_k)` (value, velocity) — is a **pure function of the immutable
keyframes + config, independent of the query `u`**: `(b₀, ḃ₀) = (value₀, 0)` (rest), and `(b_k, ḃ_k) =` segment
`k−1` (target `value_{k−1}`) evaluated at `at_k`. So compute the whole boundary table **once at `set_scenery`** —
the same construction-time derived-state pattern as the precomputed sample table / `max_s_displacement`, **not**
per-frame mutable state, so the v1 *"no per-frame spring state"* promise holds and scrubbing is unaffected (the
boundaries don't depend on `position`).

**Per-frame eval** at driver-value `u` is then `O(log K)`: **binary-search** the active segment `k` (largest
`at_k ≤ u`), then evaluate **one** closed-form segment — target `value_k`, initial
`(y0 = b_k − value_k, v0 = ḃ_k)`, at `(u − at_k)/L`. The carried `ḃ_k` becomes that segment's `v0` ⇒ **C¹
continuity = the momentum** a two-state spring (always `v0 = 0`) can never produce. *(A stateless
`O(active-segment)` forward re-walk per eval is the fallback if construction-time storage is unwanted; precompute
is preferred — it removes the per-eval walk and matches the project's precompute-the-table grain.)*

**Semantics (state plainly — Core Principle 2).** A keyframe `{at_k, value_k}` is a **spring target released at
`at_k`**, *not* a waypoint the value passes through: between releases the value eases toward `value_k` with lag and
(when the prior segment hadn't settled) overshoot — exactly the momentum a bézier-chain can't author. The **first
keyframe's `at₀` is semantically inert** — `target(u) = value₀` for all `u < at₁` regardless of `at₀` (it only
seeds the rest value `value₀`). The schema should reflect that (a separate `from: value₀` + `keyframes:[{at,value}]`,
or document/validate `at₀` as ignored) — OQ2.

**Exactness — where a target IS reached (the answer to "does it arrive at the final value?").** Because targets
are *chased, not passed through*, a value reaches `value_k` **exactly** only when the segment **settles** on it —
the v1 settle-snap: once `|y| < SETTLE_EPS` the eval returns the target **byte-exact**, velocity 0. Two
consequences, both **guaranteed and FACT-pinned**: **(1) the FINAL keyframe** `value_{n-1}` is held forever (no
next target), so the ride **always arrives at it exactly** once `position` passes the last segment's settle
distance (≈ a few `L` past `at_{n-1}`) — provided the track extends that far (the distance driver clamps at
`track_length`). **(2) an INTERMEDIATE** `value_k` is reached exactly only if its dwell `at_{k+1} − at_k ≥` that
settle distance; a shorter dwell leaves the spring mid-flight when the target flips → it never touches `value_k`
(the momentum feature, by design). This makes "the ride ends on the authored value" a guarantee, not a hope.

**Why one config per chain (rationale for OQ3 = single-config).** Because every segment shares the same `L`
(`responseDistance`), `du` is the same on both sides of a boundary, so the carried `dy/du` transfers **with no
rescale**. A *per-segment* config would force rescaling the carried velocity by `L_{k−1}/L_k` at each boundary —
extra surface for a unit bug, for marginal expressiveness. v1 takes **one `config` per `PropertyAnimation`**;
per-segment shape is reserved.

### The desugar (backward-compat — byte-identical, the P2 pin)

`from/to/at` lowers at decode to `keyframes = [{at: at₀, value: from}, {at: at, value: to}]` (`at₀ ≤ at`, the v1
rest hold). Segment 0 (target `from`, initial `(from, 0)`) has `y0 = 0, v0 = 0 ⇒ A = B = 0 ⇒ y ≡ 0` **exactly**
(no float drift), so the boundary carry into segment 1 is `(from, 0)` — identical inputs to the v1 two-state eval
⇒ **byte-identical output**. One evaluator path serves both (DRY — PRINCIPLES §8); the two-state is not a
separate code branch, it is data.

### Closed-form chain vs numerical stepping (the §5.4 table, extended)

The v1 §5.4 decision (closed-form, not the libraries' stepper) **carries to the chain unchanged**: pure fn of the
driver ⇒ determinism (PRINCIPLES §11; contract 6.2) ✅, studio scrub forward+backward ✅, `emit_scenery_into(&self)`
stays `&self` ✅. The chain adds only a small **construction-time** boundary table (the §4/§5 precompute grain, the
`max_s_displacement` category — *not* per-frame mutable state, so the v1 "no per-frame spring state" promise
holds); per-frame eval stays `O(log K)`, all closed-form. **Distance-only in v1** because that is the branch where
the whole chain is a pure fn of `position` (scrub-exact); the time driver's arm/reconcile + per-object trigger
store would multiply against multi-keyframe and already "scrub-weakens" (v1 §time-driver) — deferred (OQ4).

### Foundations grounding (reference-attachment)

- **Foundations §4** (road-relative model — state is `(s, …)`, world position **derived**; *RFC hook:* a DOF
  must derive from the parameterization, never be a stored world coordinate). The keyframe chain only computes
  **derived** geometry properties as a pure fn of the driver — no new stored world state. ✅
- **Foundations §13** (axial billboard — corners from `C(s) + N(s)·lateral`, projected via `Camera::project`).
  Keyframes feed the **same** animated props v1 already routes into the §13 emit; **no render-path change**
  (the `scenary.ts` zero-copy seam re-emits per frame).
- **Foundations §1 + PRINCIPLES §11** (determinism/idempotency) — the chain is a deterministic pure fn of
  `(position)` (distance driver), the property that makes the FACT-gate regression pins possible.
- **Primary math Source:** the spring research **§4** (per-regime closed form + the `A,B` constant-solving) and
  **§5.5** (the keyframe momentum-carry: *"carry `(x, x′)` across each boundary … solve `A,B` once per segment
  from the boundary `(y0,v0)`"*). The derivative `y′(u)` above is the §4.1 form differentiated.

---

## Implementation Plan

> Phases are small enough to trace line-by-line, each a testable MVP. A phase exits `verified:N` only when the
> objective `test✓` gate is green **and** Tiger passes a ≤3-line comprehension question (unless deferred — debt
> `D`). `test✓` is never deferrable.

### Phase 1 — the closed-form keyframe-chain evaluator (`spring.rs`)

1. Extend the evaluator with the closed-form **derivative** `y′(u)` per regime (under/critical/over-damped).
2. Add **`chain_boundaries(keyframes, config) → [(b_k, ḃ_k)]`** (pure fn of the config; the forward carry from
   segment 0, run **once** at construction) and the per-frame **`eval_chain(keyframes, boundaries, config, u) →
   value`** (binary-search the active segment + evaluate one closed-form segment from its precomputed boundary).
   Both pure; **no allocation in the per-frame path** (boundaries are a borrowed slice).
3. **Test gate (objective):** `cargo test --test spring_test` — FACT pins, **exact numeric oracle computed in the
   test** (NOT asserted from prose — the v1 advisor-catch discipline, `[[feedback-verify-review-finding-before-fixing]]`):
   (a) **desugar-equivalence** — a 2-keyframe chain `[{at₀,from},{at,to}]` is **byte-identical** to the v1
   two-state `eval`; (b) **momentum-carry** — a 3-keyframe chain whose middle segment has *not settled* at the
   next `at` produces a boundary `v0 ≠ 0` and an overshoot past the new target (cross-checked vs the
   `exp(−ζπ/√(1−ζ²))` overshoot oracle); (c) **settle-then-hold** — if a segment settles before the next `at`,
   the value holds the target with `v ≈ 0` (the next segment launches with no momentum);
   (d) **final-value-exact-when-arrived** (the guarantee Tiger asked to pin) — for a chain ending at
   `value_{n-1}`, once `position` has arrived **past the last segment's settle distance**, `eval_chain` returns
   **exactly `value_{n-1}`** (`assert_eq!`, byte-exact via the settle-snap — not `assert_approx`), **discriminated**
   by `assert_ne!` at a position just past `at_{n-1}` (still mid-flight) so the test can't pass trivially. The
   `assert_eq!` is legitimate *because* the snap returns the literal target, not a decayed exponential.
4. **Comprehension gate (subjective):** one ≤3-line question.

### Phase 2 — schema + decode + contract amendment (→ `1.5.0-draft`)

1. `PropertyAnimation` gains `keyframes?: [{at, value}]` (TS) / `keyframes: Vec<Keyframe>` (Rust); `from/to/at`
   **desugar** to a 2-keyframe chain at decode. Validate: keyframes **sorted strictly ascending by `at`**, all
   `value`/`at` finite, count `1 ≤ n ≤ K_max` (new **O9**; error `SCENERY_ANIM`).
2. Build the **boundary table** (`chain_boundaries`, P1) **once at `set_scenery`**, stored alongside the object's
   config (the `max_s_displacement` precedent — construction-time derived state, read `&self` per frame).
3. Prove the **`max_scenery_floats` bound** survives — keyframes + the boundary table live in the *config*
   (decoded/derived once), **not** the per-vertex emit, so the vertex floats are unchanged; the bound to prove is
   the **decode/config** keyframe cap `K_max` (the `scenery-repeat-primitive` proven-bound precedent), so a
   hostile config can't unbounded-allocate.
4. Amend `engine-scenery-objects.v1` **1.4 → 1.5.0-draft**: `keyframes` additive, the desugar, **O9**, an updated
   **guarantee 12** (closed-form chain, byte-identical desugar, **+ the final-value-reached-exactly guarantee** —
   the last keyframe value is byte-exact once `position` passes the settle distance), un-reserve keyframes in §9.
5. **Test gate (objective):** `wasm-pack test --node` decode round-trip incl. a multi-keyframe spec + the O9
   rejections (unsorted / too-many / non-finite) + the **byte-identical desugar** carried through decode.
6. **Comprehension gate (subjective):** one ≤3-line question.

### Phase 3 — emit integration (distance driver)

1. `resolve_prop` evaluates the property via `eval_chain` (distance driver); the `cz`-sort and the `s`-anchor model
   (guar. 12) read the chain's value exactly as v1 read the two-state.
2. **Test gate (objective):** `cargo test --test scenery_test` — an animated multi-keyframe property emits as a
   constant card whose value = `eval_chain(...)` at the test position (the v1 `animated_pitch...` pattern,
   extended); a single-transition object stays **byte-identical** to v1 (regression).
3. **Comprehension gate (subjective):** one ≤3-line question.

### Phase 4 — studio keyframe authoring + scrub-verify

1. A **keyframe list editor** in `ObjectsPanel` (add / remove / reorder; per-keyframe `at` + `value`; the chain
   shares one `config`), feeding the existing `animate` decode.
2. **Test gate (objective):** `bun test` round-trip (a multi-keyframe object survives export→import) + `tsc` +
   `next build`; headless scrub shows the momentum curve (forward = backward at a given `s`).
3. **Comprehension gate (subjective):** one ≤3-line question.

---

## Requirements

### Functional

- [ ] A property may carry `keyframes: [{at, value}]` (sorted by `at`); the value is the closed-form spring
      chasing the step-function target, with momentum carried across each boundary.
- [ ] The existing `from/to/at` two-state is byte-identical (the 2-keyframe desugar).
- [ ] The **final** keyframe value is reached **exactly** (byte-exact, via the settle-snap) once `position` arrives
      past the last segment's settle distance (track permitting); an intermediate value is exact only if its dwell
      `≥` the settle distance (else momentum carries through — by design). FACT-pinned (P1 d).
- [ ] Distance driver supported; the chain is a pure, scrub-exact function of `position`.
- [ ] Studio authors keyframes (add/remove/reorder, per-keyframe `at`+`value`).

### Non-functional

- [ ] `emit_scenery_into` stays `&self` (no per-frame spring state). Determinism (6.2 / PRINCIPLES §11) holds.
- [ ] Boundary states precomputed once at `set_scenery`; per-frame eval is `O(log K)` (binary-search + one
      closed-form segment), all closed-form, no per-frame allocation.
- [ ] Zero new runtime dependencies; keyframes + boundary table live in the cold config, not the per-vertex emit.

---

## Non-goals

- **Time-driver keyframes** — reserved. The `time` arm/reconcile + per-object trigger store against multi-keyframe
  is a separate design (and time already "scrub-weakens"); v1 is distance-only. (OQ4.)
- **Per-segment spring config** (different preset/`responseDistance` per keyframe) — reserved; one config per
  chain keeps the velocity-carry rescale-free.
- **Perpetual / never-settling idle oscillation** and **JS-supplied easing** — still reserved (§9), unchanged.
- **Looping / ping-pong / time-retiming** of keyframes — not in scope.
- **Keyframes on a non-geometry channel** (texture cell, colour) — out of scope.

---

## Open Questions

**All 7 resolved 2026-07-03 (Tiger) ⇒ `OQ = ∅`.** Status stays `proposed` (answers folded, T1→T2); awaiting Tiger's
explicit **T3 `approve`** to reach `accepted` (T4 refuses `begin` until then).

- **OQ1 (lead) — RESOLVED 2026-07-03 → closed-form (Tiger).** Ratify the **closed-form forward-carried chain** (pure
  fn of the driver, momentum carried across boundaries) over numerical stepping — exactly as v1 OQ1 ratified it for the
  two-state. Locks: per-frame = binary-search segment + one closed-form eval (`O(log K)`), boundary table precomputed
  at `set_scenery`, `emit_scenery_into(&self)` stays `&self`.
- **OQ2 — RESOLVED 2026-07-03 → spring-targets + `from`+`keyframes[]` + desugar (Tiger).** Keyframes are **spring
  targets** (lag/overshoot, *not* pass-through waypoints — the value never touches `value_k` exactly at `at_k`; the
  lag/overshoot *is* the momentum feature). Schema = a separate initial **`from: value₀`** + **`keyframes:[{at,value}]`**
  (the leading `at₀` is inert). The v1 `from/to/at` **desugars** to the 2-keyframe chain — **byte-identical**, one
  evaluator (DRY). **Exactness confirmed:** the **final** keyframe value *is* reached **exactly** (held-forever target
  + settle-snap, FACT-pinned P1 d) once `position` passes the settle distance (track permitting).
- **OQ3 — RESOLVED 2026-07-03 → one config per chain (Tiger).** One `config` per `PropertyAnimation` — every segment
  shares `L`, so the carried `dy/du` transfers **rescale-free** (no `L_{k−1}/L_k` unit-bug surface). Per-segment config
  is **reserved**.
- **OQ4 — RESOLVED 2026-07-03 → distance-only v1 (Tiger).** Time-driver keyframes **reserved**. Tiger's rationale (the
  sharper one): the **time/ambient need is already served by the sibling `scenery-idle-oscillation`** (a parametric LFO
  — *implemented* `T7` 2026-06-28), a genuinely *different* feature (perpetual wave, no settle/momentum/seam, `&self`
  only). "Move forever" → `oscillate`; "tell a story on approach + carry momentum" → distance-keyframes. The two needs
  split cleanly, so deferring the time driver here leaves nothing stranded (over the RFC's own arm/reconcile-cost
  argument).
- **OQ5 — RESOLVED 2026-07-03 → `K_max = 8` (Tiger).** Decode rejects a chain with `> 8` keyframes (`SCENERY_ANIM`);
  the `scenery-repeat-primitive` proven-bound discipline (a hostile/large config can't unbounded-allocate).
- **OQ6 — RESOLVED 2026-07-03 → confirmed (Tiger).** Hold `value₀` before `at₀` (rest, `v = 0`); if a segment settles
  before the next `at`, hold the target — the next segment launches with `v ≈ 0` (no stale momentum). Generalizes v1
  OQ6 monotone-holds.
- **OQ7 — RESOLVED 2026-07-03 → FULL-FLEDGED studio editor (Tiger).** *Diverges from the "minimal, reorder-as-followup"
  rec.* Ship the **full** keyframe editor in **P4**: add / remove / **reorder** (in v1, not deferred) + per-keyframe
  `at` + `value` + live scrub-verify of the momentum curve (forward = backward at a given `s`). The chain still shares
  one `config` (OQ3).

---

## Comprehension debt (D) — deferred under the take-off executive order, discharged at `in-review` before T9

The T5 comprehension gates were waived by executive order (`test✓` ran every phase). The ≤3-line questions,
booked here per the T5-deferral rule — Tiger answers each during `in-review` (a failed answer routes to the U5′
loop; T9 requires `D = ∅`):

- **D-P1 (spring math).** In `eval_segment`, why does the added `v0` term make the `n = 1` desugar **byte-identical**
  to the old two-state `eval` when `v0 = 0.0` — what IEEE property of `0.0 + x`, and why must it use separate
  `.cos()`/`.sin()` rather than `sin_cos()`?
- **D-P2 (bound).** Why is `K_max = 8` a **structural** bound rather than only a runtime check, and where in
  `decode.rs` is a `> 8` array rejected **before** any per-element allocation?
- **D-P3 (emit).** `boundaries` are filled in `set_scenery`, not per frame. What about `emit_scenery_into(&self)`
  would break if they were computed per-frame, and why does the construction-time precompute keep it `&self`?
- **D-P4 (studio).** The editor sorts keyframes by `at` on every write. Why must the exported chain be **strictly
  ascending**, and what does the engine do (O8) if it isn't?

---

## Constraints

- **Closed-form, pure fn of the driver** — deterministic / scrubbable (Foundations §1, PRINCIPLES §11; contract
  6.2). No iteration in `u`, no stored per-object spring state. `[[project_road_curve_architecture]]`-grade
  determinism is non-negotiable.
- **Byte-identical desugar** — the 2-keyframe lowering of `from/to/at` must not perturb a single v1 FACT pin
  (`[[feedback-codec-twin-pin-edge-cases]]` for the decode twin; `[[feedback-measure-full-impl-not-probe-for-footprint]]`
  if a bound is claimed).
- **FACT numbers come from an in-test oracle, never from prose** — the v1 advisor caught hand-computed overshoot
  fixtures; compute them in the test via the `exp(−ζπ/√(1−ζ²))` oracle + cross-check
  (`[[feedback-verify-review-finding-before-fixing]]`).
- **`emit_scenery_into(&self)`** stays `&self` — keyframes are read from the immutable config (Foundations §4 /
  Core Principle 2/13).
- **Zero runtime dependencies; keep the core dep-free** (`[[feedback-construction-time-config-over-builder]]`).
- **Bounded config** — `K_max` proven so a hostile/large config can't unbounded-allocate at decode
  (fail-loud O9, PRINCIPLES §7).
- **Enumerate what gates execute vs read** — `cargo` (native chain math), `wasm-pack test --node` (decode), studio
  `bun`/`tsc`/`next build` + headless (the GLSL/scrub) (`[[feedback-enumerate-what-gates-execute-vs-read]]`).

---

## Sub-tasks

- **P1.** `spring.rs`: the per-regime derivative `y′(u)`; `chain_boundaries` (precompute the `(b_k, ḃ_k)` table) +
  `eval_chain` (binary-search the active segment → one closed-form segment). FACT pins (a) desugar-equivalence,
  (b) momentum overshoot vs oracle, (c) settle-then-hold.
- **P2.** `PropertyAnimation.keyframes` (TS + Rust); decode desugar; O9 validation (sorted/finite/`≤ K_max`);
  contract `1.5.0-draft` (schema, desugar, O9, guarantee 12 update, §9 un-reserve); `K_max` bound proof.
- **P3.** `resolve_prop` via `eval_chain` (distance); the `cz`-sort + `s`-anchor read; v1 byte-identical
  regression.
- **P4.** `ObjectsPanel` keyframe list editor; export/import round-trip; headless scrub (forward = backward).

---

## References

| Topic | File / URL |
|-------|-----------|
| Parent RFC (v1 two-state animation) | `.claude/tasks/scenery-object-animation.md` |
| The spring math + the keyframe-momentum derivation | `.claude/research/spring-animation-declarative-state-based-20260625.md` §4, **§5.5** |
| Contract to amend (1.4 → 1.5.0-draft); §9 reserved list; guarantee 12 | `.claude/contracts/engine-scenery-objects.v1.md` |
| Road-relative derived-state model (RFC hook) | `ENGINE_FOUNDATIONS.md` §4 |
| Axial billboard emit (the animated props feed it) | `ENGINE_FOUNDATIONS.md` §13 |
| Determinism / idempotency | `ENGINE_FOUNDATIONS.md` §1 · PRINCIPLES §11 |
| DRY (one evaluator for two-state + chain) | PRINCIPLES §8 |
| Proven-bound discipline for a config array | `.claude/tasks/scenery-repeat-primitive.md` |
