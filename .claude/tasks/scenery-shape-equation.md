# Task: Scenery Shape Equation — positional props derived from an authored curve (parametric `t` · `position`)

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> Today **every authored movement traces a straight line.** A spring moves one prop `from → to`; animate two props
> together (matched driver/`at`/config) and the point is `P(u) = P_from + g(u)·(P_to − P_from)` — a **vector lerp**:
> the shared easing `g(u)` changes *speed along* the segment, never its *direction* (overshoot runs past the endpoint
> **on the same line**). Keyframe chains generalize this to a **polyline** of straight runs; mismatched per-prop
> configs bend the path only as an unauthorable accident. **Curvature of the movement itself is inexpressible** — yet
> a rainbow arch and a **heart / butterfly / rose** alike need an authored curve — two props tracing
> `(x(t), y(t))` from a shared parameter. This RFC adds a third per-prop channel, **`shape`**: a positional prop declares
> `{ x: <source>, expr: "…" }` and is **computed each frame** as `y = f(variable)`, with **two variable sources in v1**
> (a third — **coupling** to another prop's resolved value — was evaluated and **DROPPED at OQ7**: `t` subsumes every
> graph via the identity `lateral = t`; reserved, additive re-add):
>
> - **`t` — the object's shared parameter track** (an authored `[t0, t1]` range, swept **linearly** by the v1.3
>   driver vocabulary — **one-shot** (default, holds `t1`) or **`loop: true`** (wraps, seamless on a closed curve —
>   OQ6). **`t` is a *parameter name*, NOT wall-clock**: the **default driver is `distance`** — `t` advances with
>   the **player's position along the road** (stop driving ⇒ the particle freezes; scrub ⇒ exact); the `time`
>   driver is the explicit opt-in. **Two props bound to the same `t` = a parametric curve** — the heart/butterfly/
>   rose/lemniscate/spirograph gallery (2026-07-03) becomes authorable as motion paths;
> - **`position` — the vehicle's arc-length** ("user's `s`"): `y = f(position)`, global, trigger-free, scrub-exact.
>
> The equation is a human string in `EngineConfig` (`"y = 16*sin(t)^3"`), **parsed once at `new Engine()`** by a
> **hand-rolled, zero-dependency recursive-descent parser** (~200 LOC, `expr.rs`) into a postfix program, evaluated
> per frame by a **fixed-stack machine** (O(instrs), zero alloc, f32). **`xprs` was evaluated and declined**
> (Design §3): first-ever runtime library deps (`miette` + `thiserror`), f64, v0.1.0. **Tradeoffs accepted:** ~200 LOC
> of parser to own; **one object traces the path** (seeing the whole heart at once needs trail/instancing — reserved);
> traversal speed follows `|P′(t)|` — no arc-length
> reparameterization (the particle stalls momentarily at a cusp). Amends `engine-scenery-objects.v1` additively
> (labelled **1.6.0-draft**; keyframes since landed **1.7.0-draft** extending O8 ⇒ shape **renumbers to the
> then-next version at its own landing** — Design §7.5; O10 stays free). Absent `shape` ⇒ **byte-identical**.
>
> **Requirement-engineered with Tiger 2026-07-03** (4 forks: ① derived-prop model ② positional-3 scope ③ hand-rolled
> parser ④ amend-in-place). **AMENDED same day** after Tiger's 16-curve gallery test: the pure `y = f(x-prop)` model
> covered 1/16 — Tiger directed **`t` and the user's `s` (`position`) into THIS RFC** as variable sources, folding the
> parametric extension in; the OQ round then **dropped coupling entirely** (OQ7) — v1 = `t` + `position`.
> **Cross-checked against `scenery-animation-keyframes` OQ2** (resolved + **implemented** 2026-07-03): no integrity
> break — and after OQ7, **zero integration rules**: shape ⊥ keyframes (the chain-sampled-span rule this cross-check
> produced was deleted with its only client; it lives on in the sibling's own `s_reach`, which adopted it — Design §7).

---

## Context

### What exists today

Per-frame scenery property resolution is one pure `&self` chain — `resolve_prop`
(`packages/wasm-engine/src/engine.rs:1083–1101`, verified 2026-07-03):

```
base   = animate[prop] ? spring::eval(spec, driver-value) : konst      // v1.3/1.4 closed-form spring
final  = oscillate[prop] ? base + spring::eval_oscillation(spec, self.time) : base   // v1.5 LFO (C1 compose)
```

Seven props resolve through it (`PropKind::ALL`, `contract.rs:273–281`); the emit builds the billboard from the
resolved values (Foundations §13); the zero-copy seam re-uploads every frame, so **animation features never touch the
renderer**. All of it is a pure function of `(config, self.position, self.time, trigger store)`.

### The real limitation — every movement is a straight line; path curvature is unauthorable

Every existing channel interpolates **one prop toward its target**, and that makes the traced path **linear by
construction**. The spring's closed form is *separable*: the constants `A, B` both scale with `y0 = from − to`, so
`value(u) = to + (from − to)·h(u)` — a lerp with weight `g(u) = 1 − h(u)` that depends only on the config, **not on
the endpoints**. Animate two props with a matched driver/`at`/config and both ride the *same* `g(u)`:

```
P(u) = P_from + g(u) · (P_to − P_from)          ← a STRAIGHT segment, whatever g(u) does
```

`g` being a spring (ease-in, overshoot) moves the point *along that segment* — overshoot runs **past the endpoint on
the same line** and comes back. Small numbers (`lateral −6→+6`, `elevation 0→9`, one `gentle` config): at `g = 0.25`
the point is `(−3, 2.25)`; at `g = 0.5`, `(0, 4.5)`; at overshoot `g = 1.074`, `(6.89, 9.67)` — every one satisfies
`elevation = 0.75·(lateral + 6)`. **A straight line, provably.** Keyframe chains (implemented 2026-07-03) generalize
this to a **polyline** — straight runs whose corners momentum rounds *emergently*; mismatched per-prop configs bend
the path too, but as a timing accident no one can author. Sometimes the movement itself needs to **curve** — and two
curved things are inexpressible today:

**1. Authored path curvature** (the rainbow):

```
   today — two matched springs                    shape channel (this RFC)
   elevation                                      elevation
    9 ┤                ___╱● (+6, 9)               9 ┤        ╭──╮   apex (0, 9)
      │             ╱                                │     ╭──╯  ╰──╮
      │          ╱      ← จุดวิ่งบนเส้นตรงเสมอ          │   ╭─╯        ╰─╮
      │       ╱           g(u) คุมแค่ speed           │  ╭╯            ╰╮
    0 ┤ ●  ╱                                       0 ┤──╯              ╰──
      └─┴─────┴─────┴─► lateral                      └──┴──────┴──────┴─► lateral
       −6     0    +6                                 −6       0      +6
```

With `shape`, the rainbow is the parametric pair over the shared `t` — the **identity trick**: `lateral = t`,
`elevationM = 9 − 0.25t²`, `range: [−6, +6]` — the emitted point is `(t, f(t))`, **on the authored curve at every
frame by construction**. The sweep's pacing distorts *when* the particle is *where along* the curve; it cannot
distort the curve.

**2. A parametric curve (the 2026-07-03 gallery test).** Tiger's 16 target shapes — heart, butterfly, rose,
cardioid, lemniscate, astroid, deltoid, hypo/epicycloids, folium, spiral, Lissajous, squircle, spirograph, trefoil,
damped wave — are, except the damped wave, **closed or self-intersecting**: one `x` has many `y`, so no single
`y = f(x)` exists (Tiger's own footnote). They need `(x(t), y(t))` over a **free parameter with an authored range**
(`0 ≤ t ≤ 12π`). The original v1 model had no free parameter at all — hence the amendment: a per-object **`t` track**
plus the raw **`position`** source. Post-amendment the gallery is **16/16 authorable as motion paths** (three need
the OQ2 fn-set additions `exp`/`sign`; folium needs a pole-free range — Design §4).

**Worked example (derive before code — Core Principle 2).** Rainbow: `y = 9 − 0.25x²` → at `x = −6`: `0`; at `0`:
`9`; at `+6`: `0`. Heart (parametric, scaled ×0.4, lifted +8 m):

```
shape: {
  t:          { range: [0, 6.2832], over: 40 },                                // one sweep over 40 m of approach
  lateral:    { x: "t", expr: "0.4 * 16*sin(t)^3" },                           // ±6.4 m across the road
  elevationM: { x: "t", expr: "0.4*(13*cos(t) - 5*cos(2t) - 2*cos(3t) - cos(4t)) + 8" },
}
```

Oracle points (computed in-test at P2): `t = 0` → `(0, 0.4·5+8 = 10)` (top dip); `t = π/2` → `(6.4, 0.4·4+8 = 9.6)`;
`t = π` → `(0, 0.4·(−17)+8 = 1.2)` (bottom tip). Tiger's `y = x^2 + 3x + 4` exercises the grammar corners: `y =`
prefix, `^`, implicit multiplication `3x`.

---

## Decision

Forks ①–④ resolved by Tiger in the 2026-07-03 requirement round; ⑤–⑥ are the same-day amendment (Tiger's direction
after the gallery test):

1. **Model — a shaped prop is `y = f(variable)`, computed each frame.** Two variable sources in v1 (⑤ + OQ7): the
   shared **`t` track** or **`position`**. The draft's third source — **coupling** to another prop's resolved
   value — was **dropped at OQ7** (`t` subsumes graphs via `x(t) = t`; reserved, additive re-add). Not
   `f(u)`-easing-replacement (rejected — a different feature).
2. **Scope — the positional 3.** Shaped props range over `{s, lateral, elevationM}`. Non-positional shaped props
   reserved.
3. **Parser — hand-rolled, zero-dep (`xprs` declined).** ~200-LOC recursive descent in `expr.rs`, compiled at
   construction to a postfix `ExprProgram`, evaluated on a fixed f32 stack. Fork record: Design §3.
4. **Contract — amend in place.** `engine-scenery-objects.v1`: `shape` joins `animate`/`oscillate`. New **O10** +
   **guarantee 13**; entry labelled `1.6.0-draft` — the keyframes sibling has since **landed as 1.7.0-draft
   (extending O8, no O collision)**, so shape renumbers to the then-next version at its own landing (§7.5).
5. **(Amendment) `t` and `position` are v1 variable sources.** `t` is **one shared per-object parameter track**
   `{ range: [t0, t1], driver, at, over, loop }`, swept **linearly** by the existing v1.3 driver vocabulary
   (distance default / time opt-in via the existing trigger-store pattern), in one of two modes (OQ6 ✅):
   **one-shot** (default — progress clamps to [0, 1], holds `t1`) or **`loop: true`** (progress wraps via
   `rem_euclid` — seamless on a closed curve). Two+ bindings on the same `t` form a **parametric curve**.
   `position` is the raw vehicle arc-length (trigger-free). Eased/keyframed `t` stays reserved.
6. **(Amendment) Keyframes cross-check.** `scenery-animation-keyframes` OQ2 (spring-**targets**, not waypoints) does
   **not** bend a shape — the curve is a pointwise constraint, immune to *where* a variable lags or overshoots. The
   one integration rule the cross-check produced (chain-sampled spans for a keyframed coupling-x) was **deleted with
   OQ7's coupling drop** — shape and keyframes are now fully orthogonal (Design §7).

---

## Architecture / Design

### §1. The model — three sources, one evaluator

| variable source | drives | trigger | determinism / scrub | expresses |
|---|---|---|---|---|
| **`t`** (shared param) | linear sweep of `[t0, t1]` — one-shot or `loop` (OQ6) | `at` + `over` (v1.3 vocabulary) | distance: pure in `position`, scrub-exact · time: the 6.2 carve-out (re-triggers) | **parametric curves** — the gallery (heart, butterfly, rose, …) |
| **`position`** | the vehicle's arc-length directly | none (global) | pure in `position`, scrub-exact | track-long function graphs (`y = f(position)` waves) |

Parametric strictly generalizes the graph — `x(t) = t` recovers any `y = f(x)` (the **identity trick**, the basis of
OQ7's coupling drop: the draft's third source bought only follow-an-existing-spring traversal, at the cost of a
resolve recursion + two extra domain-span rules — removed; reserved, additive re-add). Polar `r(θ)` needs no mode —
the author desugars inline (`lateral: "r·cos"`, `elevationM: "r·sin"` with `r` spelled out; the rose is
`"6*cos(5*t)*cos(t)"` / `"6*cos(5*t)*sin(t) + 7"`). **One caveat:** a figure holds only across coordinates bound to
the **same** `t` — a spring-`animate`d prop *beside* an `f(t)` prop disagrees about progress (spring `g(u)` vs
linear `u`) and the pair lands **off** the curve; bind every moving coordinate of the figure to `t`.

### §2. The expression engine (`expr.rs`) — grammar, compile, eval

**Grammar v1** (tokens: decimal numbers `digits[.digits]` — no scientific notation; identifiers; `+ − * / ^ ( )`):

```
input  := [ 'y' '=' ] expr                      leading "y =" accepted and stripped (OQ4)
expr   := term (('+' | '-') term)*
term   := factor (('*' | '/') factor | IMPLICIT factor)*     implicit multiplication ≡ explicit '*'
factor := ['-'] power                                        unary minus, below '^'  ⇒  -x^2 = -(x^2)
power  := atom ('^' factor)?                                 right-assoc  ⇒  2^3^2 = 2^9 = 512
atom   := number | VAR | 'pi' | fn '(' expr ')' | '(' expr ')'
VAR    := 'x' | 't' | 's'                                    STRICT (OQ4 ✅): the spelling must MATCH the declared
                                                             source — t-track ⇒ 't' · position ⇒ 's' ('x' has NO v1
                                                             source; it returns with the reserved coupling — OQ7).
                                                             parse() is context-free and RECORDS the spelling used;
                                                             O10 rejects a mismatch or a mixed-spelling expression
fn     := 'sin' | 'cos' | 'sqrt' | 'abs' | 'exp' | 'sign'    (OQ2 ✅ resolved — exp: butterfly/damped-wave;
                                                              sign: squircle; sign(0) = 0. Each ≈3 LOC)
IMPLICIT: a number / ')' / VAR directly followed by VAR, an identifier, or '('  ⇒  3x, 2t, 2(x+1), cos(2t)
          precedence identical to '*' (left-assoc):  1/2x = (1/2)·x
```

**Compile once at construction** → `ExprProgram`: a `Vec<Instr>` in postfix order plus its precomputed max stack
depth. `Instr = Push(f32) | LoadVar | Add | Sub | Mul | Div | Pow | Neg | Sin | Cos | Sqrt | Abs | Exp | Sign`:

```
"y = x^2 + 3x + 4"  ──parse──►  [LoadVar, Push 2, Pow, Push 3, LoadVar, Mul, Add, Push 4, Add]     depth 3
```

**Eval per frame** — a loop over the instrs with a **fixed `[f32; 16]` stack** (depth proven ≤ 16 at compile, O10):
O(instrs), **zero allocation, no recursion, f32 native** — the polyline-decoder craft grain. `Pow` is `f32::powf`.

**Bounds (bounded-config discipline):** expr string ≤ 8192 chars, ≤ 2048 tokens, ≤ 4096 instrs, depth ≤ 16
(OQ3 ✅, re-scaled 32× 2026-08-03) — all fail-loud at parse (O10). Gallery worst case, the butterfly axis
`sin(t)*(exp(cos(t)) - 2*cos(4t) - sin(t/12)^5)` ≈ 30 tokens / ≈ 18 instrs — comfortably inside either scale.
(No `let` / shared-subexpression bindings — the butterfly's `q(t)` is inlined into both axes; accepted,
Non-goal.)

### §3. Why hand-rolled and not `xprs` — the recorded fork (Tiger, 2026-07-03)

Facts from docs.rs (fetched 2026-07-03): `xprs` v0.1.0 (WTFPL) has the grammar we need via
`Xprs::try_from("…")?.bind("x")? → impl Fn(f64) -> f64`. Declined because:

- **It would be the first runtime library dependencies ever** in `wasm-engine` (`miette ^7.2` + `thiserror ^1.0`);
  `Cargo.toml` is deliberately `wasm-bindgen` + `js-sys` glue only (Cargo.toml:6–12), and the project *removed* serde
  by hand-rolling the decoder (−30.8% brotli, `engineconfig-decoder`, `529e462`). Both sibling animation RFCs carry
  "zero new runtime dependencies" as a Constraint (Core Principle 1).
- **f64 evaluator** (engine is f32), **v0.1.0 maturity**, **unmeasured wasm-size delta** (miette's diagnostics are
  dead weight — we flatten every error to a `JsError` string).
- The needed grammar is ~200 LOC of well-trodden recursive descent — Tiger-traceable (Core Principle 2),
  FACT-pinnable behind a pure seam (Principle 1, BLOCKING), and ours to grow three lines at a time.

**Revisit trigger:** if grammar demands outgrow ~300 LOC (multi-variable, user-defined functions), re-open the crate
fork — with the **measured-brotli gate** attached (`feedback_measure_full_impl_not_probe_for_footprint`).

### §4. Domain safety — fail-loud at construction, honestly bounded, per source

`f` can be partial (`/`, `sqrt`) — a NaN/∞ reaching the emit garbles a card silently (Principle 3 forbids). Policy
(OQ1 to ratify): **construction-time sampled-domain validation** — determine the variable's **reachable span** per
source, sample **N = 257** points inclusive, require every `f(xᵢ)` finite, else **O10 throws**:

| source | reachable span | pad |
|---|---|---|
| **`t`** | **exactly `[t0, t1]`** — linear + clamped/wrapped (`loop`'s `rem_euclid` keeps `u ∈ [0,1)`), no overshoot, no pad | — (this is what makes folium's pole *controllable*: pick a range excluding `t = −1`) |
| **`position`** | `[0, track_length()]` | — (this source samples **N = 1025** — OQ3 ✅: 6.15 m steps over 6.3 km, vs 24.6 m at 257) |

*(The spring-padded and chain-sampled rows left with OQ7's coupling drop — that analysis survives as §7.2 history,
already adopted by the keyframes sibling's own `s_reach`, and returns verbatim with the reserved re-add.)*

**Honest residual:** a pole strictly *between* samples escapes the grid (e.g. `1/(x − 2.000001)` — *corrected
at P1 from the draft's `2.0000001`, which f32-ROUNDS to exactly `2.0` (1e-7 < the half-ULP 1.19e-7 at 2.0), i.e.
lands ON the grid and is caught; `2.000001` is the nearest genuinely between-samples pole*; folium's
`t = −1` inside a `[−10, 10]` range lands at grid index 115.2 — **between** points). A dev-build
`debug_assert!(y.is_finite())` guards the emit; release accepts the documented residual. The P1 gate **pins both** —
one fixture the sampling catches, one it demonstrably misses; the P2 gate pins **folium-as-authored is O10-rejected**
when the pole sits on-grid, and range-restricted folium passes. Rejected alternatives: a silent per-frame
`is_finite() → konst` fallback (silent empty-as-success — Principle 3); a total-function grammar (drop `/`, `sqrt` —
crippling; `^` overflow survives anyway).

### §5. Resolution — source dispatch in `resolve_prop`, `t` resolved once per object

The shape channel is the **outermost** rule of the existing chain:

```
resolve_prop(obj, index, kind, konst):
    if let Some(binding) = obj.shape.get(kind) {                        // v1.6 — the shape channel
        let v = match binding.x {
            T        => self.resolve_shape_t(obj, index),                     // linear sweep (below); memoized
            Position => self.position,                                        // the vehicle's arc-length, raw
        };  // (a Prop(k) coupling arm — one-level recursion — was the OQ7 drop; reserved)
        return eval_expr(&binding.program, v);                          // y = f(v), the whole feature
    }
    …existing v1.3 spring base → v1.5 oscillation compose, unchanged…

resolve_shape_t(obj, index):                                            // ShapeParam { range, driver, at, over, looped }
    raw = match driver {
        Distance => (self.position − obj.s − at) / over,                // linear in approach distance
        Time     => armed ? (self.time − τ_t) / over : 0.0,             // the v1.3 trigger-store pattern —
    };                                                                  //   ONE extra slot per object for t
    u = if raw <= 0.0      { 0.0 }                                      // WAIT: parked at t0 before the trigger
        else if looped     { raw.rem_euclid(1.0) }                      // LOOP: wraps — u ∈ [0,1); seamless iff
        else               { raw.min(1.0) };                            //       curve(t0)=curve(t1). else: HOLD t1
    range[0] + u · (range[1] − range[0])
```

- **`t` is a parameter, not a clock.** The letter matches the gallery equations' notation; the *progression
  source* is the driver: **`distance` (default)** makes `t` a pure function of the **player's position** — drive
  10 of `over = 40` metres past the anchor and `t` is 25 % across `[t0, t1]`, stop and it freezes, scrub and it
  is exact — while **`time` is the explicit opt-in** (the only mode that consults the wall clock). Position-driven
  curves come in two flavours: relative windowed sweep (**distance-`t`**, anchored at the object) and absolute
  (**the `position` source**, spelled `s` in the expression).
- **`t` is shared and computed once per object per frame** (memoized in the emit walk) — two bindings on one `t`
  read the *same* value: that shared value **is** what makes the pair a parametric point `(x(t), y(t))`.
- **Time-driven `t`** reuses the v1.3 arm/reconcile machinery verbatim (one added trigger slot per object; `seek`
  reconciliation and the "re-triggers on scrub" weakening inherit unchanged).
- **`loop` changes no determinism class** (OQ6): a distance-driven loop is `rem_euclid` of a pure function of
  `position` — still pure, still scrub-exact; a time-driven loop simply never settles (perpetual at a standstill —
  the ambient case), inside the carve-out time-`t` already owns. An **open** curve's wrap is a deliberate jump
  (the conveyor/streaming idiom) — documented, not validated; a **closed** curve wraps seamlessly by construction.
- A `t` spec present with no `x:"t"` binding is O10-rejected (dead config), as is an `x:"t"` binding with no `t`
  spec. A constant expression (no variable) remains legal.
- **`cz`-sort with a shaped `lateral` is free** (the sort resolves through `resolve_prop` — the v1.3 rule).
- **Shaped `s` reuses the v1.4 anchor model**: authored `s` stays the cull/sort/driver anchor; `max_s_displacement`
  widens by `max |f(vᵢ) − authored s|` over the §4 sampling grid — one pass, two facts.
- **Single-channel (OQ5 ✅):** a shaped prop carries no `animate`/`oscillate` of its own (O10) — the `scale`
  precedent; `+oscillate`-on-top reserved.
- **Uniform world units:** the variable is metres (`position`) or the authored `t` range's own units; the
  equation is written in those units (scale inline: `0.4 * 16*sin(t)^3`).

### §6. Determinism & per-frame cost

**No new state beyond one optional `t` trigger slot** (time-driven `t` only — the v1.3 relaxation, reused not
widened). Determinism per source: **distance-`t` and `position` are pure functions of
`self.position`** — scrub-exact both directions, FACT-gate-able (contract 6.2, PRINCIPLES §11); time-`t` sits in the
existing 6.2 wall-clock carve-out (scrub re-triggers).

**Cost:** per shaped prop per visible object, one ≤128-instr stack loop (rainbow 9, heart axes ≈ 12/24, butterfly
≈ 18); `t` evaluated once per object. No binary search, no allocation, no divergence; the visible window is small
and bounded. Against the tightened emit hot path (`emit-hotpath-bounds`, `669244e`) this is a constant-factor
addition, invisible next to `Camera::project` (prod p50 0.39 ms, 86 % idle).

### §7. Cross-check — `scenery-animation-keyframes` (OQ1–7 resolved 2026-07-03), esp. OQ2

Tiger asked whether the keyframes RFC — since **implemented (T7) 2026-07-03**, now heading to in-review — threatens
this RFC's **shape integrity**. Verdict: **no break; one integration rule; two bookkeeping notes.**

1. **OQ2 semantics (spring-targets, not waypoints) cannot bend a shape.** The shape channel is a **pointwise
   constraint**: `y = f(x)` holds at *every* emitted frame for *whatever* value x resolves to. A keyframed x that
   lags, overshoots, or never touches an intermediate `value_k` moves the particle **along the curve differently**
   — never **off** the curve. *(With OQ7's coupling drop this scenario has no v1 surface — recorded because this
   argument is what proved the drop safe, and it governs the reserved re-add.)*
2. **The one real integration rule — domain spans.** The §4 two-state pad uses the v0=0 first-overshoot oracle
   `exp(−ζπ/√(1−ζ²))`. A keyframe chain **launches segments with carried v0 ≠ 0** (that *is* the momentum feature),
   so its excursions can exceed that bound — the analytic pad is **invalid** for chains. Rule (recorded in §4 + O10):
   a chain-animated coupling-x's span = min/max of the **dense-sampled chain** (its boundary table exists at
   construction — a cheap pure pass), + ε. **Already exercised:** the sibling implemented same-day, and its
   `s_reach` bound initially shipped exactly the invalid `reach+swing` v0=0 pad — an advisor caught it *citing this
   rule*, and it now **samples `eval_chain`** directly. The rule held before this RFC even built. **Post-OQ7:
   deleted from this RFC** — its only client (a chain-animated coupling-x) left with the coupling drop; it survives
   as the sibling's own practice and re-attaches verbatim if coupling returns.
3. **Endpoint semantics, stated honestly** *(reserved-path note — applies only if coupling returns)*. Their P1-d guarantee (final keyframe reached **byte-exact** after the
   settle distance) means a coupled shape's **endpoint is exact**; OQ2's lag/overshoot means an author must not
   expect the particle to pause **exactly at** `f(value_k)` for an *intermediate* keyframe — it passes near it, by
   design. Documented, accepted.
4. **`resolve_prop` merge is disjoint-but-adjacent.** Keyframes P3 edits *inside* the spring-base arm
   (`eval` → `eval_chain`); shape adds an *outer* early-return branch. Semantically independent; textually adjacent
   → the board's ⚠ soft order-sensitive reconcile (whoever lands second re-verifies the other's byte-identical pins).
5. **Contract bookkeeping — settled by the sibling's landing.** Keyframes landed as **`1.7.0-draft`, extending O8**
   (no new O-number) ⇒ no collision: **O10 stays free** for shape. This RFC's `1.6.0-draft` label is now sandwiched
   below the landed 1.7 — shape **renumbers to the then-next version (`1.8.0-draft`) at its own landing** per the
   board rule (`feedback_renumber_grep_all_refs`). Their `keyframes` cap `K_max = 8` is independent of this RFC's
   expression caps — no interaction.
6. *(Non-interaction, for completeness:)* the shaped prop itself remains **single-channel** — it refuses `animate`
   whether two-state or keyframed; a `t` track is deliberately **not** keyframable/easable in v1 (OQ6).
7. **Keyframes cannot subsume `f(t)` (re-assessment Q2, recorded).** Three concrete blockers: **(a) wrong curve
   family** — a chain segment is `target + e^(−γu)(A·cos Ωu + B·sin Ωu)`, a damped sinusoid; no keyframe choice
   traces `t²` *exactly*, and OQ2's chase-not-touch semantics means the chain doesn't even pass *through* authored
   samples (approximating a given curve is an inverse problem against the grain); **(b) structural capacity** —
   keyframes landed as fixed `[Keyframe; 8]` arrays priced into a 1136-B `Copy` struct; baking a butterfly needs
   hundreds of samples; **(c) baking = the rejected LUT** (`eval_expr` is already exact, O(≤128), zero-alloc).
   Conversely `f(t)` has no piecewise/momentum. **Two orthogonal primitives sharing one slot** — dynamics-authoring
   (targets + physics find the path) vs geometry-authoring (the path *is* the equation) — which is exactly why
   `shape` is a sibling channel under single-channel exclusivity, not a keyframe mode.

### §8. Module placement — `expr.rs`, a sibling leaf of `spring.rs`

The v1.3 OQ5 directive made `spring.rs` "the single home of … any future curve kinds." A 200-LOC parser + stack
machine inside it would bloat it past tracing comfort — **`expr.rs` joins as a second leaf of the same isolated
curve-engine family** (spring.rs = parametric springs/LFO, expr.rs = authored equations; both pure `cargo test`
seams, no `Engine` impl inside — `feedback_whole_impl_one_file_over_by_concern_split`). The OQ5 spirit — tune curves
without ripple into decode/emit/studio — holds across both files.

### §9. Foundations grounding (reference-attachment)

- **Foundations §4** (road-relative model; *RFC hook: a new DOF must derive from the parameterization, never be a
  stored world coordinate*). Every shape source derives road-frame values (`t` is a bounded parameter, `position`
  *is* the parameterization); world position is still recovered at emit as `C(s) + N(s)·lateral` + elevation —
  no stored world coordinate. ✅
- **Foundations §13** (axial billboards). Shape feeds the **same** resolved props the §13 emit consumes; **no
  render-path / GLSL / seam change** (the zero-copy seam re-emits per frame — the v1.3 Design §5 guarantee).
- **Foundations §1 + PRINCIPLES §11** (determinism) — Design §6.
- **Sources:** `engine.rs:1083–1101` (`resolve_prop`, verified), `contract.rs:262–296` (`PropKind`),
  `engine.rs:111` (`max_s_displacement`), `Cargo.toml:6–12` (glue-only stance), `engine-scenery-objects.v1.md`
  §6.12, `scenery-animation-keyframes.md` (OQ1–7 resolutions, boundary table), docs.rs/xprs (fetched 2026-07-03),
  `spring-animation-declarative-state-based-20260625.md` §4 (the overshoot oracle).

---

## Implementation Plan

> **K = 3** (the idle-oscillation shape). A phase exits `verified:N` only when the objective `test✓` gate is green
> **and** Tiger passes a ≤3-line comprehension question (T5 dual gate; deferral only by Tiger's explicit order,
> booked into `D`). `test✓` is never deferrable.

### Phase 1 — `expr.rs`: tokenizer + parser + compiler + fixed-stack eval (the pure seam)

1. Tokenizer (numbers, idents, ops, parens; caps), recursive-descent parser per §2 (optional `y =` strip; `x`/`t`/`s`
   spellings **recorded** for the O10 source-match, mixed spellings rejected at parse; implicit mult; `^`
   right-assoc; unary minus below `^`; fn set incl. `exp`/`sign`), postfix emission, compile-time depth (≤16),
   `eval_expr(&ExprProgram, v) -> f32`, and `finite_over(program, lo, hi, n)`.
2. **Test gate (objective):** `cargo test` — (a) **parse fixtures**: `"y = x^2 + 3x + 4"` → the exact §2 instr
   sequence; `"9 - 0.25*x^2"` → `{0, 9, 0}` at `x ∈ {−6, 0, +6}`; `"16*sin(t)^3"` and the full butterfly axis parse
   (alias `t`, `exp`, nested fns, `sin(t/12)^5`) with instr count ≤ caps; (b) **precedence pins**: `-x^2` at `x=3` →
   `−9`; `2^3^2` → `512`; `1/2x` at `x=4` → `2`; `2(x+1)` at `x=2` → `6`; `cos(2t)` ≡ `cos(2*t)`; `sign(0)` = 0,
   `sign(0-3)` = −1, `exp(0)` = 1; the recorded spelling is `t` for `"16*sin(t)^3"` and `x` for `"9 - 0.25*x^2"`;
   (c) **error pins**: unknown identifier `foo(x)`, unbalanced `((x`, dangling `x^2 +`, a **mixed-spelling
   `x + t`**, a 65-token expr, a depth-17 expr; (d) **determinism**: same `(program, v)` ⇒ bit-identical f32;
   (e) **domain pins**: `finite_over` **catches** `1/(x-2)` over `[0,4]` (pole on-grid) and **demonstrably misses**
   `1/(x-2.000001)` (the honest residual, pinned — the draft's `2.0000001` f32-rounds to exactly 2.0, on-grid ⇒ caught). `clippy` clean.
3. **Comprehension gate (subjective):** one unpredictable ≤3-line question.

### Phase 2 — schema + decode + O10 + `resolve_prop`/`t`-track + contract amendment

1. `contract.rs`: `ShapeVar { T, Position }` (the `Prop(PropKind)` coupling variant = the OQ7 drop — reserved),
   `ShapeParam { range, driver, at, over, looped }`
   (TS `loop?: boolean` default `false` — the Rust field is `looped`, `loop` being a keyword),
   `ShapeBinding { x, program }`, `SceneryShape { t, s, lateral, elevation_m }`,
   `SceneryObject.shape: Option<SceneryShape>`. `decode.rs`: the `shape` map + `{x, expr}` + `t` spec (js-sys, the
   `oscillate` twin); **compile the expr at decode/validate**. **O10** (`SCENERY_SHAPE`): parse failure / caps;
   **variable spelling ≠ declared source** (`t`-track ⇒ `t`, `position` ⇒ `s`; the `x` spelling has no v1 source —
   OQ4 ✅ + OQ7); single-channel violation; `t` spec ⊕ `x:"t"` bindings mismatch (either without the other);
   `range` non-finite or `t0 ≥ t1`; `over ≤ 0`/non-finite; per-source sampled-domain non-finite
   (§4 table; N = 257, **1025 for `position`** — OQ3 ✅). *Added at build (the fail-loud review dimension's
   live repro): `at` must be finite, and a **distance** sweep's worst case `(track_length + |at|)/over` must
   not overflow f32 — an infinite raw through the looped `rem_euclid` is NaN; the time driver (unbounded
   clock) instead saturates a non-finite wrap to `t1` at `resolve_shape_t`.*
2. `engine.rs`: the `resolve_prop` shape branch + `resolve_shape_t` (memoized per object; time-`t` adds one trigger
   slot — arm in `update`, reconcile in `seek`, the v1.3 pattern verbatim); extend `max_s_displacement` when
   `shape.s` is present.
3. Keep the contract amendment in sync (§1 scope, §4 schema + grammar, §5 O10, §6 guarantee 13, §9 — already
   drafted, labelled `1.6.0-draft`); **renumber to the then-next version at landing** (§7.5 — keyframes took 1.7).
4. **Test gate (objective):** `wasm-pack test --node` — decode round-trip of parametric + position specs;
   each O10 sub-rule throws (incl. `t`-mismatch both ways, `t0 ≥ t1`, folium-with-on-grid-pole rejected, **a
   `position` binding whose expr is spelled `t`** — the OQ4 source-match); absent `shape` decodes `None`. `cargo test` — (f) **the identity-trick rainbow**: `shape.lateral("t")` +
   `shape.elevationM("9 - 0.25*t^2")` over `range [−6, +6]` emits, at *every* sampled position, corners whose
   elevation equals `f(lateral_emitted)` **exactly** (the pointwise pin — both coordinates read one `t`);
   (g) **parametric invariant**: the §Context heart at three positions along the
   sweep emits `(lateral, elevation)` = the in-test oracle `(x(t), y(t))` at the resolved `t` — and both bindings
   read the **same** `t`; (h) **byte-identical-when-absent** (the v1.5 buffer, byte-for-byte); (i) a shaped
   `lateral` still composites back-to-front; (j) shaped `s` widens the cull by the sampled bound; (k) time-`t`:
   arm/hold/re-trigger across `update`/`seek` mirrors the v1.3 store pins; (l) **loop pins**: a `loop: true`
   distance track emits **byte-identically** at `raw` and `raw + 1` (the `rem_euclid` wrap), parks at `t0` before
   the trigger, and stays scrub-exact (pure in `position`). `clippy` clean.
5. **Comprehension gate (subjective):** one ≤3-line question.

### Phase 3 — studio authoring (the consumer)

1. `apps/studio`: a **shape editor** in `ObjectsPanel` — per positional prop: source select (`t` / `position`) +
   equation field; one shared `t` editor (range, driver, `at`, `over`) shown when any binding uses
   `t`. Threaded through `lib/objects.ts` → export/import round-trip. **Errors surface from the engine construction
   throw** (show the `JsError`; **no TS parser twin** — `feedback_codec_twin_pin_edge_cases`). Undo guarded by the
   existing diff/equality gate (`feedback_zundo_partialize_not_snapshot_gating`).
2. **Test gate (objective):** `bun test` (round-trip pins `shape` incl. the `t` track), `tsc --noEmit` 0, `eslint`
   changeset-clean, `next build` ✓; a headless capture of the heart scene renders the traced motion (the GL leg —
   `feedback_enumerate_what_gates_execute_vs_read`).
3. **Comprehension gate (subjective):** one ≤3-line question.

---

## Requirements

### Functional

- [ ] A positional prop may carry `shape: { x, expr }` with `x ∈ {t | position}` (coupling dropped — OQ7); it
      resolves each frame to `f(variable)`. Parametric: two+ bindings
      on the shared `t` trace `(x(t), y(t))` over the authored `[t0, t1]`, swept linearly by `at`/`over` under the
      v1.3 drivers — **one-shot** (holds `t1`) or **`loop: true`** (wraps; seamless on a closed curve).
- [ ] The 2026-07-03 gallery is authorable **as motion paths** (heart FACT-pinned in P2; butterfly/damped-wave via
      `exp`, squircle via `sign`; folium via a pole-free range).
- [ ] The equation is a human string (`"y = 16*sin(t)^3"`; optional `y =` stripped; the variable's spelling
      **matches the source** — `t`-track `t` · `position` `s`, the `x` spelling returning with the reserved
      coupling — O10), grammar per §2.
- [ ] A malformed / out-of-domain / chained / co-resident / `t`-mismatched spec throws `JsError` at `new Engine()`
      (O10), atomic.
- [ ] Absent `shape` ⇒ **byte-identical** to v1.5 (guarantee 6.1).
- [ ] (P3) RoadForge authors, previews, exports and re-imports shape bindings + the shared `t` track.

### Non-functional

- [ ] **Zero new runtime dependencies** (the ratified §3 fork).
- [ ] **No per-frame allocation**: construction-compiled programs; fixed `[f32; 16]` stack; `t` memoized per object.
- [ ] **Determinism**: distance-`t` and `position` are pure in `self.position` (scrub-exact); time-`t` reuses the
      existing 6.2 carve-out + trigger store (one added slot).
- [ ] **No renderer / GLSL / `engine-binding` change** — resolve-level only; the zero-copy seam carries it.
- [ ] Additive, non-breaking; version/O-number coordinated at landing.

---

## Non-goals

- **`xprs` (or any expression crate)** — declined 2026-07-03 (Design §3); revisit trigger + measured-brotli
  obligation recorded.
- **The coupling source** (`x` = another positional prop's resolved value — the curve *rides* an existing
  spring/LFO's dynamics) — **DROPPED at OQ7**: `t` subsumes every graph via the identity `x(t) = t`, and the drop
  deleted the resolve recursion, the spring/chain span rows of §4, and the whole §7.2 rule. Re-adding is **purely
  additive** (`ShapeVar` regains the prop variants; the no-chain O10 rules + chain-sampled spans return with it).
  Re-open on the first ride-existing-dynamics use case — noting the recorded overshoot-through-the-ground caveat
  (a `gentle` spring overshoots ~7.4 % *along the curve* past the landing point).
- **Eased / keyframed `t`** — v1 `t` is linear in driver units (constant-rate; exact domain). Spring-eased or
  keyframed `t` re-opens the chain-span rule on `t` itself; reserved.
- **Trail / phase-staggered instancing** — one object **traces** the path; *seeing* the whole heart at once needs a
  trail or N staggered copies (`scenery-repeat-primitive` is placement-only, no per-instance `t` phase). A distinct
  future feature.
- **Constant-space-speed / arc-length traversal** — `t` is linear in the *parameter*, so speed through space is
  `|P′(t)|`-shaped: the particle rushes where the curve's derivative is large and **momentarily stalls at a cusp**
  (`|P′| = 0` — e.g. the heart's bottom tip at `t = π`, where both `x′` and `y′` vanish). Constant metres-per-metre
  needs an arc-length reparameterization (a construction-time `t(s_arc)` table) — reserved.
- **Orient-along-path** — the sprite does not auto-face its motion direction (rotation props are not shaped in v1,
  and there is no derivative/`atan2` source); an arrow-like particle authors its rotation separately
  (spring/keyframes, manually synced). Moot for dot-like particles.
- **Per-binding independent `t` tracks** (two parametric systems on one object) — one shared `t` per object.
- **A polar mode flag** — author-desugared inline today (§1); revisit only if the desugar proves error-prone.
- **`f(u)` easing-replacement**, **non-positional shaped props**, **multi-variable `f(x₁, x₂)`** (chains were a
  coupling concept — gone with it), **`let`/shared-subexpression bindings**, **implicit-equation solving** (squircle/astroid author their parametric
  forms), **LUT baking**, **LFO-compose on the shaped prop** (single-channel, OQ5), **scientific notation**,
  **particle systems**, **collision** — out.

---

## Open Questions

> **ALL 7 OQs RESOLVED 2026-07-03 (Tiger) ⇒ `OQ = ∅`.** Answers folded (T1→T2); **T3 APPROVED + T4 BEGUN
> 2026-07-03** under Tiger's take-off-clearance executive order (T5 comprehension gates waived → the Qs book
> into `D`, discharged at in-review before T9; `test✓` never waived). Divergences from the recs, on
> record: **OQ4** (strict source-matched spelling over aliases), **OQ6** (+`loop` alongside one-shot). **OQ7 = DROP
> coupling** (per rec, precondition verified: `t` is position-driven by default, not a time variable).
>
> **🛬 IMPLEMENTED (T7) 2026-07-04 — all 3 phases, every test gate green** (cargo 214 · wasm-pack 25 ·
> bun 118 · clippy/tsc/eslint changeset-clean · `next build` · headless GL capture of the traced heart).
> Adversarially reviewed (Big-O + multi-dim workflow; rate-limit → inline synthesis); the review caught and
> fixed ONE fail-loud gap in-session (looped raw-overflow → NaN — the O10 distance bound + time-wrap
> saturation above). **D = {Q-P1, Q-P2, Q-P3}** pending in-review; scheduling state = the board.

- **OQ1 (lead) — ✅ RESOLVED 2026-07-03 → ratified as recommended (Tiger).** The **per-source domain-safety
  policy** (§4 table) binds: 257-point sampled spans (`t`-exact / whole-track; the spring-padded and chain-sampled
  rows, ratified here, later left with OQ7's coupling drop and return with it) + dev `debug_assert!` + the
  **documented between-samples residual** (P1 pins one caught fixture and one that demonstrably escapes). The rejected alternatives stay rejected: total-function grammar (crippling, and `^`
  overflow survives anyway); silent per-frame finite-guard (empty-as-success — Principle 3).
- **OQ2 — ✅ RESOLVED 2026-07-03 → the recommended six + `pi` (Tiger).** v1 fn set = `{sin, cos, sqrt, abs, exp,
  sign}` + `pi` (`exp` ← butterfly & damped-wave; `sign` ← squircle, with **`sign(0) = 0`** — the convention that
  dissolves the `cos/|cos|` 0/0 pole). **Out, deliberately:** `tan` (a pole factory; sin/cos cover it), `ln`/`log`
  (a second domain hazard with no gallery client), and `min`/`max` — noted at resolution: those are **not** a
  ±3-LOC add (two-argument ⇒ a comma token + arity handling in the grammar); re-open only with a use case.
- **OQ3 — ✅ RESOLVED 2026-07-03 → confirmed (Tiger); re-scaled 32× 2026-08-03 (Tiger).** Caps: expr ≤ **8192
  chars** / ≤ **2048 tokens** / ≤ **4096 instrs** / eval stack ≤ **16** (all fail-loud at parse, O10 — the
  bounded-config discipline). The 2026-07-03 numbers (256/64/128/16) held a 2–3× headroom over the gallery
  worst case, but SYNTHESIS_RULES.md §13 documented authors algebraically compressing piecewise `shape`
  expressions to stay under 256 chars — real authoring demand exceeded the gallery estimate, so the three
  parse-time-only caps (chars/tokens/instrs — no per-frame cost; `Vec`-backed, not fixed-size) were scaled
  32× together, preserving the original 4 chars/token and 2 instrs/token ratios so which cap fires first for
  a given expression shape is unchanged. `MAX_STACK` is untouched — it is the one cap with a per-frame cost
  (the fixed `[f32; 16]` eval-stack array), and depth tracks nesting, not length. Domain sampling **N = 257**
  (2⁸+1,
  endpoints inclusive) — **except the `position` source, which samples N = 1025** (2¹⁰+1: 6.15 m steps over the
  6.3 km track vs 24.6 m at 257; construction-time-only cost, ~10⁵ flops).
- **OQ4 — ✅ RESOLVED 2026-07-03 → SPLIT (Tiger):** ① the `y =` prefix **is accepted and stripped** (his stated
  input shape). ② the variable spelling is **STRICT — it must match the declared source**: `t`-track ⇒ `t` ·
  `position` ⇒ `s` (the coupling ⇒ `x` mapping, resolved here, went dormant with OQ7 — `x` is sourceless in v1). *(Diverges from the interchangeable-aliases rec — Tiger weighs catching
  source-mixups over paste-friendliness.)* Mechanics: `parse()` stays context-free and **records the spelling
  used**; **O10** rejects a spelling that mismatches the source **or an expression mixing spellings** (`x + t`).
  A constant expression (no variable) stays legal. Authoring consequence: a gallery formula bound to `position`
  is re-spelled with `s` (the damped wave becomes `exp(-0.1*abs(s))*sin(5s)`).
- **OQ5 — ✅ RESOLVED 2026-07-03 → full single-channel (Tiger, per rec).** A shaped prop carries **no `animate`
  and no `oscillate` of its own** — O10 throws on co-residency (the `scale` precedent; this includes **keyframed**
  `animate`, v1.7). The surfaced middle ground (allow `+oscillate` on top — mechanically cheap C1-compose,
  domain-sampling unaffected) is **reserved, not taken**: one writer per value in v1. Ambient life on a shaped
  object is authored on *other* props instead (e.g. `oscillate.rollDeg`).
- **OQ6 (amendment) — ✅ RESOLVED 2026-07-03 → TWO modes: linear one-shot + `loop` (Tiger; *diverges from the
  linear-only rec* — perpetual traversal wanted in v1).** `t` always sweeps **linearly** (`raw = (drv − at)/over`);
  the mode picks the wrap: **one-shot** (default) `u = clamp(raw, 0, 1)` — parks at `t0` before the trigger, holds
  `t1` after; **`loop: true`** `u = raw.rem_euclid(1)` once past the trigger — wraps forever, **seamless iff the
  curve is closed** (`curve(t0) = curve(t1)`; an open curve wraps with a deliberate jump — the conveyor/streaming
  idiom, **documented, not validated**). Domain stays exactly `[t0, t1]` in both modes (`u ∈ [0, 1]`) — the §4
  no-pad row survives. Determinism classes unchanged: a **distance-driven loop is a pure fn of `position`**
  (scrub-exact); a time-driven loop runs perpetually at a standstill inside time-`t`'s existing 6.2 carve-out.
  **Eased / keyframed `t` stays reserved.** Schema: `loop?: boolean`, default `false` (Rust field `looped` —
  `loop` is a keyword).
- **OQ7 — ✅ RESOLVED 2026-07-03 → DROP (Tiger, per rec).** Precondition verified before the call: **`t` is a
  parameter, NOT wall-clock** — its default `distance` driver advances with the *player's position along the road*
  (stop ⇒ freeze, scrub ⇒ exact); `time` is the explicit opt-in. v1 variable sources = **`t` + `position`**. The
  drop deleted: the one-level `resolve_prop` recursion + the no-chain O10 rules, the spring-padded and
  chain-sampled rows of §4, and the **entire §7.2 cross-feature rule** (shape ⊥ keyframes, fully). The `x` spelling
  is sourceless in v1 (returns with coupling). Re-add is **purely additive** (`ShapeVar` regains the prop
  variants); trigger = the first real ride-existing-dynamics use case (e.g. an elevation profile of a sprung `s` —
  noting the recorded overshoot-through-the-ground caveat).

---

## Constraints

- **Zero new runtime dependencies** — the ratified fork (Design §3); `Cargo.toml` stays glue-only (Core Principle 1;
  `engineconfig-decoder` precedent; the siblings' standing constraint).
- **Byte-identical absent** (`shape` omitted ⇒ v1.5 exactly) — FACT-pinned (P2 h).
- **Fail-loud at construction** (O10, atomic `JsError`) — never a silent NaN card (Core Principle 3;
  `feedback_build_time_input_not_untrusted`).
- **Risky math behind a pure `cargo test` seam** (Principle 1, BLOCKING) — `expr.rs` FACT-pinned before the emit
  calls it; fixture numbers from **in-test oracles, never prose** (`feedback_verify_review_finding_before_fixing`).
- **No per-frame allocation / no unbounded eval** — fixed stack, proven depth, instr cap; `t` once per object
  (the emit-hotpath-bounds grain).
- **No TS parser twin** — the studio surfaces the engine's construction error verbatim
  (`feedback_codec_twin_pin_edge_cases`).
- **Enumerate what gates execute vs read** — `cargo` (parser/eval/parametric math) · `wasm-pack test
  --node` (js-sys decode) · `bun`/`tsc`/`next build` + headless (studio + GL)
  (`feedback_enumerate_what_gates_execute_vs_read`).
- **ASCII / derive-before-code** at build time (`feedback_ascii_visualization`; Core Principle 2).
- **Version/O-number coordinated at landing** with the keyframes sibling; whoever lands second re-verifies the
  other's byte-identical pins at the shared `resolve_prop` seam (`feedback_renumber_grep_all_refs`; Design §7.4–7.5).

---

## Sub-tasks

**P1 — `expr.rs` (sketch):**

```rust
pub enum Instr { Push(f32), LoadVar, Add, Sub, Mul, Div, Pow, Neg, Sin, Cos, Sqrt, Abs, Exp, Sign }

/// Compiled once at construction; immutable. `depth` proven ≤ MAX_STACK at compile so `eval_expr` runs on a
/// fixed array — no per-frame allocation, no recursion (O10 caps the rest).
pub struct ExprProgram { instrs: Vec<Instr>, depth: usize }

pub fn parse(src: &str) -> Result<ExprProgram, ExprError>;       // §2 grammar; strips "y ="; x/t/s aliases
pub fn eval_expr(p: &ExprProgram, v: f32) -> f32;                 // fixed [f32; MAX_STACK] loop
pub fn finite_over(p: &ExprProgram, lo: f32, hi: f32, n: usize) -> bool;   // §4; also feeds max_s_displacement
```

**P2 — engine (sketch):** the Design §5 blocks verbatim (`resolve_prop` dispatch + `resolve_shape_t` + the one
`t` trigger slot arm/reconcile).

**P3 — studio:** `ObjectsPanel` shape editor (per-prop source select + expr `<input>`; shared `t` sub-editor);
engine `JsError` surfaced under the field; export/import round-trip pin.

---

## References

| Topic | File / URL |
|-------|-----------|
| Parent machinery (springs, drivers, `resolve_prop`, `PropKind`, trigger store) | `.claude/tasks/scenery-object-animation.md`; `packages/wasm-engine/src/engine.rs:1083` |
| Channel precedent (third per-prop channel, K=3 shape) | `.claude/tasks/scenery-idle-oscillation.md` |
| **Cross-checked sibling** (OQ2 targets-not-waypoints; boundary table; chain-span rule) | `.claude/tasks/scenery-animation-keyframes.md` (OQ resolutions 2026-07-03) |
| Contract to amend (entry labelled 1.6.0-draft — renumbers at landing, §7.5; O10; guarantee 13) | `.claude/contracts/engine-scenery-objects.v1.md` |
| Hand-rolled-over-library precedent + sizing method | `.claude/research/engineconfig-decoder-sizing-20260621.md`; `packages/wasm-engine/Cargo.toml:6–12` |
| `xprs` — the declined crate (facts as of 2026-07-03) | `https://docs.rs/xprs/latest/xprs/` |
| Overshoot oracle for the spring-span pad (v0=0 only — §7.2) | `.claude/research/spring-animation-declarative-state-based-20260625.md` §4 |
| Road-relative derived-state model (RFC hook) | `ENGINE_FOUNDATIONS.md` §4 |
| Axial billboard emit | `ENGINE_FOUNDATIONS.md` §13 |
| Determinism / idempotency | `ENGINE_FOUNDATIONS.md` §1 · `PRINCIPLES.md` §11 |
| Per-frame hot-path grain | `.claude/tasks/emit-hotpath-bounds.md` (`669244e`) |
