# Research — Spring-physics declarative animation, re-parameterized from time `t` to road-distance `s`

> **Purpose.** Distil the *principles* behind react-motion (chenglou) and react-spring (pmndrs) — declarative,
> physics-based alternatives to CSS duration+easing — and work out the math for adapting them into a **simple,
> declarative, `s`-driven (not time-driven)** animation for scenery objects (the `roadside-objects.md` billboard
> pass). Feeds the RFC `.claude/tasks/scenery-object-animation.md`.
>
> **Method.** `/deep-research` workflow (5 angles → 23 sources fetched → 105 claims extracted → **25 adversarially
> verified, 23 confirmed / 2 killed**). Run `wf_475a9ced-4fa`, 2026-06-25. Verified findings are cited verbatim;
> **the `s`-reparameterization is explicitly a coverage gap** — no verified source covers it, so §5 below is
> labelled **SYNTHESIS** (sound math, not sourced) and carries my own derivations.

---

## 0. The one-paragraph answer

react-motion and react-spring share one load-bearing thesis: **you declare a *destination value* and let a damped-spring
simulation find the path — you never author an easing curve over a fixed duration.** The justification is
*interruptibility*: a duration+easing tween produces visually wrong motion the instant the goal changes mid-flight,
whereas a spring recomputes continuously from the current `(position, velocity)`, so a re-target needs no special
handling. The physics is a **damped harmonic oscillator** `m·x″ = −k·(x−target) − c·x′` (Hooke restoring force toward
the target + viscous damping), tuned by two constants (stiffness `k`, damping `c`; mass `m=1` by default). Both
libraries *integrate* this numerically with **semi-implicit (symplectic) Euler** and stop when **both** velocity and
displacement-to-target fall under a precision threshold. **For our engine the key realisation is that we should NOT
copy their numerical stepping** — it carries hidden time-state that would break determinism and the studio's timeline
scrub. The same ODE has a **closed-form solution that is independent-variable-agnostic**: substitute `s` for `t` and
evaluate `x(s)` directly. That gives a spring that is a **pure function of road-distance `s`** — deterministic,
scrubbable, reversible, and *stateless* — which is strictly more on-brand for this engine than what the libraries do,
and actually simpler.

---

## 1. The transferable principle — declare the destination, not the tween  *(VERIFIED, high)*

**Finding 1.1 — the core thesis.** Animate by declaring a destination value + a spring config; physics determines the
motion. *(3-0; merged claims 0+9)*

> react-motion README, verbatim: *"For 95% of use-cases of animating components, we don't have to resort to using
> hard-coded easing curves and duration. Set up a stiffness and damping for your UI element, and let the magic of
> physics take care of the rest."*
> Wiki, verbatim: `spring(10, {stiffness:120, damping:17})` = *"animate to value 10, with a spring of stiffness 120 and
> damping 17"* — a **destination value + spring config**, not a curve over a duration.
> — `github.com/chenglou/react-motion`, `/wiki`

**Finding 1.2 — *why* springs beat tweens: interruptibility.** *(3-0/2-1; merged 1+2)*

> README, verbatim: *"This way, you don't have to worry about petty situations such as interrupted animation
> behavior."* FAQ: *"If your animation is interrupted mid-way, you'd get a weird completion animation if you
> hard-coded the time."* chenglou, issue #68: *"The API works for normal tweens, but as soon as you try some
> interruptible stuff the curve begins to look weird."*
> **Mechanism:** the simulation recalculates from the current `(position, velocity)`, so a mid-flight target change
> needs no special-casing. This is *the* transferable reason to prefer a destination-driven spring over an authored
> tween. — `github.com/chenglou/react-motion`, `/issues/68`

**Finding 1.3 — react-spring is explicitly goal-driven, and separates the stepper from the render loop.** *(3-0; merged
11+13+14)*

> Docs, verbatim: *"Springs don't have a defined curve or a set duration"*; quoting Andy Matuschak (ex-Apple UIKit):
> *"Animation APIs parameterized by duration and curve are fundamentally opposed to continuous, fluid interactivity."*
> Declarative shape: `useSpring({ from:{x:0}, to:{x:1} })`. Imperative duality: *"Run animations without re-rendering —
> Use our imperative API methods to run animations without updating state"* (maintainer #1436: *"The API allows spring
> to animate outside of the react-render loop."*).
> **Takeaway for a non-React engine:** the `from`/`to` declarative shape, and the **separation of the physics evaluator
> from any render/frame loop** — the evaluator is a pure `(state, target) → value` function the renderer calls.
> — `react-spring.dev/common/configs`, `/docs/concepts/imperative-api`, `github.com/pmndrs/react-spring`

---

## 2. The physics — damped harmonic oscillator  *(VERIFIED, high)*

**Finding 2.1 — the ODE.** Acceleration = Hooke restoring force toward target + viscous damping opposing velocity.
*(3-0; merged 6+10)*

```
m·x″ = −k·(x − target) − c·x′           (Hooke + viscous damping)
```

> react-motion `src/stepper.js`, verbatim: `const Fspring = -k * (x - destX); const Fdamper = -b * v; const a =
> Fspring + Fdamper;` with comment *"usually we put mass here, but for animation purposes, specifying mass is a bit
> redundant"* (so **m=1, never divided**).
> react-spring `SpringValue.ts`, verbatim: `springForce = -config.tension*0.000001*(position-to);  dampingForce =
> -config.friction*0.001*velocity;  acceleration = (springForce+dampingForce)/config.mass`.
> — react-motion #384, `react-spring.dev/common/configs`, react-spring #797

**Finding 2.2 — config + canonical presets.** *(3-0; merged 7+8)*

| Library | Params | Defaults | Role |
|---|---|---|---|
| react-motion | `stiffness`, `damping`, `precision` | 170, 26, 0.01 | `stiffness`=`k`, `damping`=`c` |
| react-spring | `mass`, `tension`, `friction`, `precision` | 1, 170, 26, 0.01 | `mass`=`m`, `tension`≙`k`, `friction`≙`c` (up to fixed internal `ms↔s` scaling: `k=1e-6·tension`, `c=1e-3·friction`) |

> react-motion `src/presets.js`, verbatim: `noWobble{170,26}`, `gentle{120,14}`, `wobbly{180,12}`, `stiff{210,20}`.

These `(k, c)` pairs are **ready-made tuning references**. Computing the damping ratio `ζ = c/(2√(k·m))` (m=1) for each:

| Preset | `k` | `c` | `ζ = c/(2√k)` | regime | character |
|---|---|---|---|---|---|
| `noWobble` | 170 | 26 | **0.997** | ≈ critically damped | reaches target, no overshoot |
| `gentle` | 120 | 14 | **0.639** | under-damped | slight overshoot, soft |
| `stiff` | 210 | 20 | **0.690** | under-damped | snappy, small overshoot |
| `wobbly` | 180 | 12 | **0.447** | under-damped | pronounced overshoot/bounce |

**Porting hazard (from the research caveats):** the library `damping`/`friction` is the **viscous coefficient `c`**, *not*
the dimensionless damping ratio `ζ`, *nor* the decay rate `γ = c/(2m)` used in the closed-form math below. Three
different quantities — convert deliberately.

**Finding 2.3 — settle/rest detection.** At rest only when **both** `|velocity|` and `|displacement-to-target|` < precision,
then **snap to target and zero the velocity**. *(3-0; merged 4+12+21)*

> react-motion `stepper.js`, verbatim: `if (Math.abs(newV) < precision && Math.abs(newX - destX) < precision) {
> reusedTuple[0] = destX; reusedTuple[1] = 0; return reusedTuple; }`.
> react-spring scales the default precision with displacement magnitude (0→1 ⇒ 0.001, 0→100 ⇒ 0.1) so large moves don't
> fire `onRest` late (PR #797). **Refuted (1-2):** `precision` does *not* also round the in-flight value — it is the
> **rest threshold only**. — react-motion #384, react-spring #797, `react-spring.dev/common/configs`

---

## 3. How the libraries integrate it  *(VERIFIED, high/medium)*

**Finding 3.1 — semi-implicit (symplectic) Euler, fixed timestep.** Update **velocity first**, then position **from the
just-updated velocity**. *(3-0; merged 5+19)*

```
a    = (−k·(x−target) − c·v) / m
v   += a · Δ          // velocity first
x   += v · Δ          // position from the NEW velocity  ← the defining trait of symplectic Euler
```

> react-motion `stepper.js`, verbatim: `const newV = v + a * secondPerFrame; const newX = x + newV * secondPerFrame;`
> (Motion.js fixes `msPerFrame = 1000/60` with a per-frame accumulator). react-spring shipped `SpringValue.ts`
> `advance()`: same scheme. — react-motion #384, react-spring #797
>
> **This is the recommended numerical recipe** *if one steps at all* — substitute a fixed step in `s` for the fixed step
> in `t`. (We will argue in §5 that for this engine the **closed form** is better than stepping.)

**Finding 3.2 — rebound (the Origami lineage) uses fixed-timestep RK4.** *(2-1, medium; mirror cross-verified)*

> `Spring.java`: `SOLVER_TIMESTEP_SEC = 0.001`, `MAX_DELTA_TIME_SEC = 0.064`; *"Perform an RK4 integration … weighted
> sum of the 4 derivatives."* react-motion's own `stepper.js` uses semi-implicit Euler, **not** RK4 — RK4 is
> rebound/Origami's choice. Both are valid fixed-timestep recipes for the same ODE. — facebookarchive/rebound

**Finding 3.3 — adaptive timestep was *explored* but is not shipped.** *(2-1, medium — DO NOT cite as shipped)*

> react-spring PR #797 explored `dt = 100/ω0` (ω0 = √(tension/mass)), `numSteps = ceil(deltaTime/dt)`, to cut iterations
> from ~10–20 to ~2–3 — but the author notes it *"isn't so great compared to analytical"* and **the shipped
> `SpringValue.ts` uses a fixed step**. Useful only as a tuning idea: *tie the sub-step size to `ω0` for stiff springs.*

---

## 4. The closed form — the key to an `s`-driven spring  *(VERIFIED math, high)*

**Finding 4.1 — per-regime analytical solution** of `x″ + 2γx′ + ω0²x = ω0²·target`, where `ω0² = k/m`, `γ = c/(2m)`
(decay rate), split by `ω0` vs `γ` (equivalently `ζ` vs 1). Let `y = x − target` (displacement from target); `y` obeys
the homogeneous equation. *(3-0; merged 15+16+17+18; Chong/LibreTexts §5.3, cross-checked vs Wikipedia.)*

```
UNDER-damped   (ω0 > γ,  ζ<1):   y(u) = e^(−γu) [ A·cos(Ωu) + B·sin(Ωu) ],   Ω = √(ω0² − γ²)
CRITICALLY     (ω0 = γ,  ζ=1):   y(u) = (A + B·u) · e^(−γu)
OVER-damped    (ω0 < γ,  ζ>1):   y(u) = C₊·e^(−(γ−Γ)u) + C₋·e^(−(γ+Γ)u),     Γ = √(γ² − ω0²)
```

> *"This closed form is the no-wobble/analytical alternative to numerical integration: an `s`-driven engine could
> evaluate `x(s)` directly per regime instead of stepping, gaining exact determinism and trivial scrubbing/reversibility
> — at the cost of re-solving constants whenever the target changes mid-flight."* — research finding, verbatim.

**Solving the constants from boundary conditions** (my derivation, under-damped case — the default; for an evaluator
that starts each spring at a known `(y0, v0)` at `u=0`):

```
y(0) = A                       ⇒  A = y0
y′(0) = −γA + ΩB = v0          ⇒  B = (v0 + γ·y0) / Ω
x(u) = target + e^(−γu)[ A·cos(Ωu) + B·sin(Ωu) ]
```

Critically-damped: `A = y0`, `B = v0 + γ·y0`. Over-damped: solve the 2×2 from `y0 = C₊+C₋`, `v0 = −(γ−Γ)C₊ −(γ+Γ)C₋`.

**Worked numeric example** (`gentle`, k=120 c=14 m=1; a sign yawing from 90°→0° as you approach, target=0, y0=90°, v0=0):
`γ=7`, `ω0=√120≈10.95`, `Ω=√(120−49)=√71≈8.43`, `ζ≈0.639`. Then `A=90`, `B=(0+7·90)/8.43≈74.8`, so
`x(u)=e^(−7u)[90·cos(8.43u)+74.8·sin(8.43u)]`. At `u=0`: `90°` ✓. In amplitude-phase form, `bracket = R·cos(8.43u−φ)`
with `R=√(90²+74.8²)=117.0`, `φ=atan2(74.8,90)=0.694`. So it **crosses 0** (faces you) at `8.43u−0.694=π/2` ⇒
**`u≈0.27`**; **overshoots** to ≈ **−6.6°** at `u≈0.37` (independent oracle: peak overshoot `=exp(−ζπ/√(1−ζ²))=
exp(−2.61)=7.36%` of the 90° swing); and its envelope `117·e^(−7u)` falls below 1° by **`u≈0.68`**. **`u` is the
dimensionless spring variable — §5.2 maps it to metres via `responseDistance`.** *(These are the FACT-gate fixtures for
the closed-form evaluator — recomputed + cross-checked 2026-06-25 after an advisor caught an earlier miscalculation.)*

---

## 5. SYNTHESIS — re-parameterizing from time `t` to road-distance `s`

> **Honesty flag (research caveat, verbatim):** *"None of the 23 verified claims directly address Angle 5… No verified
> source covers scroll-linked/scrubbed springs… treat any `s`-driving statements as SYNTHESIS INFERENCE, not verified
> findings."* Everything in §5 is **reasoning from the verified math of §4**, plus my own derivations. Present to Tiger
> as argument, not as a sourced result.

**5.1 The substitution is valid.** The closed form of §4 solves the ODE in *whatever* the independent variable is. Define
the spring directly in `s`: `x″(s) = −k·(x−target) − c·x′(s)` (primes now `d/ds`). Then `x(s) = target +
e^(−γΔ)[A·cos(ΩΔ) + B·sin(ΩΔ)]`, `Δ = s − s₀`. The spring now **settles over a DISTANCE, not a duration.**

**5.2 The spatial scale must be authored — the one genuine adaptation.** In the libraries, `k` and `c` jointly set *both*
the shape (`ζ`) *and* the timescale (settle-time ≈ 4/γ **seconds**). Plug metres straight in and the spring settles in
≈ 4/7 ≈ **0.6 m** of road — far too fast. So **decouple shape from scale:** evaluate the closed form in a dimensionless
`u = Δ / L`, where `L` (metres) is an author-set **`responseDistance`** (how far the spring takes to settle), and the
**preset `(k,c)` sets only `ζ`** (the overshoot character). This `responseDistance` knob is the deliberate addition that
porting time→space requires; it has no analogue in the libraries because their unit is fixed at seconds.

**5.3 Velocity-independence — proof that the "feel" is speed-invariant.** A spring *defined in `s`* is, by construction, a
pure function of position — velocity never enters. But it is worth proving that the *character* is right. Ask what an
`s`-spring looks like in **time** at constant drive speed `v` (using `d/dt = v·d/ds`, so `x′(t)=v·x′(s)`,
`x″(t)=v²·x″(s)`):

```
v²·x″(s) = −k·(x−target) − c·v·x′(s)      (the s-ODE, both sides ×v²… see below)
⇒  x″(t) = −(k·v²)·(x−target) − (c·v)·x′(t)
   effective time-stiffness  k_t = k·v²        effective time-damping  c_t = c·v
   damping ratio  ζ_t = c_t / (2√(k_t·m)) = c·v / (2√(k·v²)) = c/(2√k) = ζ      ← v CANCELS
```

So **the overshoot character `ζ` is invariant to drive speed**; only the wall-clock timescale changes (`ω0,t = √(k_t) =
v·ω0` ⇒ faster drive plays the *same spatial animation* faster in time). This is exactly the behaviour we want from an
`s`-driven scene: **the animation is a property of *where you are on the road*, not how fast you drive** — drive at
5 m/s or 50 m/s and a sign reaches full size at the same metre-mark. (At varying `v` an extra `a·x′(s)` term appears in
the *time* view, but we never integrate in time — we evaluate `x(s)` — so it is irrelevant.)

**5.4 Closed-form vs numerical stepping — for THIS engine, closed form wins decisively.** The libraries step numerically
(§3) because their context is *interactive*: targets change at unpredictable wall-clock moments, and re-solving the
closed-form constants on every interrupt is fiddly. **Our context is the opposite** — targets are authored at *known*
`s`-positions — which flips the trade entirely:

| Axis | Closed-form `x(s)` | Numerical stepping in `s` (the library default) |
|---|---|---|
| Determinism (Core Principle 13; contract guar. 6.2) | ✅ pure fn of `s` | ❌ output depends on Δs history / frame pacing |
| Studio timeline **scrub** (`engine.seek`, forward **and** backward) | ✅ evaluate at any `s` instantly | ❌ stepper desyncs on a backward/abrupt seek |
| Construction-immutable config (no mutable per-object store) | ✅ stateless | ❌ needs a per-object `(x,v)` animation store |
| `emit_scenery_into(&self)` stays pure `&self` | ✅ | ❌ becomes `&mut self` with frame state |
| Simplicity *here* | ✅ no accumulator, no state machine | ❌ accumulator + settle bookkeeping |

The headline: **do not copy the libraries' stepper — use the closed form they avoid.** Their reason to avoid it (interactive
re-solves) is a reason we don't share. This is the single most important design consequence of the research.

**5.5 Re-targeting / keyframes in `s`.** "Declare the destination, not the tween" becomes: a property declares its **target as a
piecewise function of `s`** (simplest: a step from a rest value to an active value at the object's approach; general:
keyframe targets at several `s`-marks). The spring is the operator that turns that (possibly discontinuous) target signal
into a smooth, naturally-eased, overshooting `x(s)`. Each piece is one closed-form segment; **carry `(x, x′)` across each
boundary** for C¹ continuity (momentum through keyframes) — solve `A,B` once per segment from the boundary `(y0,v0)`. All
finite, all deterministic, all evaluated at construction or lazily; nothing per-frame but the evaluation.

> **Honesty note — what the spring actually buys, and what it doesn't.** For a *single* two-state target (rest→active),
> the closed-form spring `x(s)` is just a **fixed spatial easing curve** — equivalent *in kind* to an ease-out-back
> bézier; you could bake the same waveform with hand-tuned control points. **The closed-form-in-`s` model discards the
> one property the research names as springs' entire reason to exist over tweens — *interruptibility*** (§1.2): with
> immutable config and a fixed step-target, there is no "goal changes mid-flight" to recompute from. So what genuinely
> transfers is the **authoring model** ("declare endpoints + physical knobs `ζ`/`responseDistance`", friendlier than
> picking bézier handles), **not** the interruptible dynamics. The spring formalism *uniquely* earns its keep only at
> **keyframes with `(x, x′)` carried across boundaries**: when a second target arrives before the first has settled,
> momentum continuity is automatic and *deterministic in `s`* — the genuinely-hard-to-author-as-béziers case, and the
> honest argument for "spring, not easing curve." A two-state v1 is best sold as *physically-parameterized easing*, with
> the interruptible-spring value framed as the keyframe extension it unlocks.

---

## 6. Open questions the research surfaced (carried into the RFC)

1. **(Coverage gap, would need a 2nd research pass.)** How do production scroll-linked systems (GSAP ScrollTrigger
   `scrub`, Framer Motion `useScroll`, CSS scroll-driven animations) *actually* drive a spring by progress — do they
   re-time a `t`-solution against scroll, or genuinely integrate the ODE in the scroll variable? Not answered by any
   verified source; our §5 picks "evaluate the closed form in `s`" on first principles.
2. **Stability of stepping-in-`s` under varying `v`** — moot **iff** we choose closed form (§5.4); only bites if a future
   variant steps numerically.
3. **Closed form vs stepping** — resolved here (§5.4: closed form) for this engine, but it *is* the load-bearing RFC
   decision and Tiger should ratify it.
4. **Rest/precision semantics in distance** — should the settle test be on `dx/ds` + displacement (distance-relative,
   mirroring react-spring's magnitude-scaled precision)? With closed form we mostly don't *need* a settle test (the
   value is exact at every `s`), but a "snap to target beyond `s_settle`" cutoff keeps far objects exactly at rest and
   avoids evaluating decayed exponentials.

---

## 7. Refuted / do-not-repeat

- ❌ *"`precision` controls both in-flight value rounding **and** the rest threshold"* — **refuted 1-2**. Correct model:
  `precision` is the **rest threshold only**.
- ⚠️ *"react-spring ships `dt=100/ω0` adaptive timestep"* — **exploratory PR, not shipped**; shipped is fixed-step
  symplectic Euler. Don't cite as library behaviour.
- ⚠️ tension/friction equal `k`/`c` only up to fixed internal `1e-6`/`1e-3` scaling — they share the *roles*, not SI
  equality.

---

## 8. Sources

**Primary (verbatim-cited):** `github.com/chenglou/react-motion` (README/wiki/#68/#384) · `react-spring.dev/common/configs`
· `react-spring.dev/docs/concepts/imperative-api` · `github.com/pmndrs/react-spring` (#797) · facebookarchive/rebound
`Spring.java` · Chong/LibreTexts *Complex Methods for the Sciences* §5.3 (damped HO general solution) ·
`en.wikipedia.org/wiki/Semi-implicit_Euler_method`.

**Secondary / practitioner:** `gafferongames.com/post/integration_basics` (explicit vs symplectic Euler vs RK4) ·
`toqoz.fyi/springs.html` (analytical damped spring as a pure `(pos,vel,target)→(pos,vel)` function — *the* most
transferable practitioner source for a deterministic re-implementation) · `beltoforion.de/en/harmonic_oscillator` ·
react-spring-visualizer.com · joshwcomeau.com/animation/scroll-driven-animations · motion.dev/docs/scroll ·
gsap.com/docs/v3/Plugins/ScrollTrigger · MDN scroll-driven-animations/Timelines.

**Stats:** 5 angles · 23 sources fetched · 105 claims · 25 verified (23 confirmed / 2 killed) · 11 synthesised findings.
Full run: `wf_475a9ced-4fa`; raw output `tasks/wjf2dwo2d.output`.
