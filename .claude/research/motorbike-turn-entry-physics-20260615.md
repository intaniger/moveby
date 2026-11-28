# Research — Motorbike Physics Entering a Turn: single-track lean + clothoid-trajectory camera world-x

**Date:** 2026-06-15 · **Method:** `/deep-research` workflow `wf_990dc35b-61b`, **completed** (6 angles · 28 sources · 102 claims · 25 verified → **23 confirmed, 2 refuted** · 8 synthesized findings · 5 open questions). The run spanned **three resumes** across two session-usage-limit walls — each resume replayed the 112-file journal (zero re-gather) and advanced the live tail; the final resume (after the cap cleared) ran `synthesize` to completion. Confidence labels and refutations below are the workflow's own adversarial 3-vote verdicts. · **Seeds:** the camera-lean RFC (first lateral camera DOF). · **Prompt:** `.claude/prompts/research-motorbike-turn-entry-physics.prompt.md`.

> **Provenance note.** §1–§5 are the workflow's verified findings (each tagged with its confidence + source indices `[n]` into §6). Two items are **derived inline** from a *confirmed* finding and are tagged **[derived]**: the closed-form offset `e(s)=c·s³/6` (from Finding 5's confirmed `κ=c·s`) and the worked numbers. Everything tagged **[spike]** is a tuning-spike item the verified evidence does **not** settle.
>
> **Cross-check (2026-06-15).** Independently cross-checked against a ChatGPT deep-research pass (`.claude/resources/ChatGPT-motorbike-turn-research.md`). **Both passes converge on the entire backbone** — steady lean, clothoid `κ_ref=κ₀+c·s` fixing P1/C6, Fresnel, `world-x=C(s).x+N(s).x·e(s)`, feed-forward+Stanley tracking, transient = plant roll-state with timing = spike, full-multibody = source-not-port — mutual confirmation that **raises** confidence. **This report is repo-verified**; the ChatGPT pass explicitly could not inspect the repo (its engine facts are *prompt-assumed*), so on sign/frame/constants this report is authoritative. Additions folded in from the cross-check are tagged **[xcheck]**; the **one genuine divergence — the plant — is reframed as a fork (Q2)**, where ChatGPT's literally-written coupled matrix carries an *unflagged* upright-linearization defect, so it is not a correction to this report.

---

## 1. The two yields, stated up front

### Yield 1 — natural lean angle θ entering a turn

**Steady-state ideal lean** — **confidence HIGH** (Finding 0; `[1]` Cossalter Ch.4 "Steady Turning" + `[3]` arXiv 1611.03857 eq.56, independent re-derivation from a full nonlinear single-track model; `[0]` corroborating)
```
θ_steady(κ, v) = arctan( v²·κ / g ) = arctan( v² / (g·R) )            (κ = 1/R)
```
Centripetal-vs-gravity moment balance for a point-contact narrow track: `tan θ = a_lat/g = v²κ/g`.
**Worked check [derived]:** v=20 m/s, R=50 m (κ=0.02) → tan θ=0.815, **θ≈39°** — consistent with the 0.4/0.8 rad trim leans in the Sharp–Limebeer examples `[15]`.

**Finite-tyre-width correction** — **confidence MEDIUM** (Finding 1; `[9]` patent US 10,369,977; `[0]` corroborating: "fat tyres lean more, ~30% more for a 12-inch tyre"). *Additive, not a replacement:*
```
φ_real = α + γ          α = point-contact ideal lean,  γ = positive correction toward inside
explicit (Cossalter steady-turn) [xcheck]:                       ← the concrete form ChatGPT supplies
  φ_corr = θ_i + arcsin( t·sin θ_i / (h − t) ),   θ_i = arctan(v²κ/g)
  t = tyre cross-section radius,  h = CG height   (γ grows with t and θ_i, shrinks as h rises)
```
The contact patch migrates onto the tyre shoulder when leaned, so point-contact **under-predicts**. The workflow grounded the *direction* on a single patent (its α uses mass+axle-load, not the clean arctan); the **cross-check independently confirms it and supplies the explicit Cossalter formula** above — a **few-degrees** refinement (engineering inference, not a universal constant) → treat γ as a **[spike]** refinement, default off.

**Entry transient θ(s)** — **confidence MEDIUM, and the SHAPE is UNSETTLED** (Finding 3). What the verified evidence **supports**: a bounded, rate-limited roll-in **exists** (a bike provably cannot lean instantaneously), its time-scale set by the single-track model's three speed-dependent eigenmodes — **capsize** (low-freq non-oscillatory roll), **weave** (~1–4 Hz roll+yaw+steer), **wobble** (~6–10 Hz steer); capsize self-stabilises as speed rises (`[15]`,`[12]`, Cossalter corroborating). What the evidence **refutes**: the specific "smooth/over-damped, **no overshoot**, settles in **~1 s**" claim (arXiv 1611.03857) was **REFUTED, vote 1-2**. ⇒ whether the buildup overshoots or is over-damped, and the precise entry time, are **[spike]** quantities to validate against measured roll-in data — *not* assertable here. (The advisor's `L_t≈V·τ_roll` coupling idea survives as a design lever, but `τ_roll` is itself a spike value, not "~1 s".) **[xcheck] Measured envelope** (ChatGPT, Padua/Cossalter lane-change data — not independently re-verified here, but consistent): a real Aprilia Mana 850 lane-change peaked at ~**+1.76 / −1.12 rad/s** (13.64 m/s) and ~**+1.58 / −1.10 rad/s** (15.35 m/s); slalom peaks ~**0.46–1.24 rad/s** — implying a roll-in of **~0.1–1 s**. This *constrains* the spike (tenths-of-a-second to ~1 s) and **independently lands on the same hedge** that refuted the strong "~1 s smooth" claim — a confidence-booster, not a conflict.

### Yield 2 — camera world-x, from a clothoid reference tracked by a single-track model

**The reference curvature** (Finding 5, HIGH): a clothoid (Euler spiral) has curvature **linear in arc length**
```
κ_ref(s) = κ_start + c·s          c = dκ/ds = sharpness (const per clothoid segment)
```
Fresnel parameterisation `x=∫sin(s²/2a²)ds, y=∫cos(s²/2a²)ds` (`[20]`,`[22]`,`[23]`); it is the ASAM-OpenDRIVE-canonical `<spiral>` that ramps a straight (κ=0) into an arc *"without leaps in curvature"* `[21]` — the exact fix for the engine's P1 step.

**The deliverable equation — the lateral offset the camera tracks.** Decompose **`e(s) = e_ref(s) + ẽ(s)` [xcheck]**: the **precomputed** clothoid-reference offset from the raw centreline + the **runtime** plant tracking error. World-x recovers from the road frame:
```
θ_ref(s) = c·s²/2                          (heading accrued, ∫κ)
e_ref(s) ≈ c·s³/6   [derived, ENTRY only]   leading-order deviation from the entry tangent
           → ~L_t²/(6R) at the transition end (small-angle, L_t≪2R) — an ENTRY estimate, NOT the
             whole-corner profile; over the arc the offset settles into the transition-"shift"
             regime ~L_t²/24R (the SAME e_ref at a later station, not a different quantity).
           ⇒ compute the exact e_ref(s) by NUMERICALLY integrating the Fresnel form + projecting
             onto the road frame, PRECOMPUTED into the sample table — [xcheck]; don't ship the closed form.
camera.pos.x = C(s).x + N(s).x · ( e_ref(s) + ẽ(s) )              ← world-x recovery (Finding 7)
              (optional, only if the horizon rolls: + h·sin θ_lean(s) toward inside)    [spike, P2]
```
**Worked entry estimate [derived]:** L_t=20 m, R=50 m → e_ref(L_t)≈**1.3 m** (smooth-only). Sign: apex pinned to `sign(κ)` (inside, +N); corridor `|e(s)| ≤ roadHalfWidth − vehicleHalfWidth` (4.0 m − half-width) — Finding 7, HIGH. *(Correction via cross-check: the earlier draft called `L_t²/24R` a "different quantity"; it is the **same** `e_ref` evaluated mid-corner — `c·s³/6→L_t²/6R` is the entry-transition value, `~L_t²/24R` the sustained-arc value; the exact profile is numerical, as ChatGPT emphasises.)*

---

## 2. The method, resolved end-to-end (Q1 → Q2 → Q3)

### Q1 — the clothoid reference (planning) — Finding 5, HIGH
`κ_ref(s)=κ_start+c·s` spliced at each `Straight↔Arc` boundary turns the discontinuous centreline-curvature **step** into a continuous ramp (bike turns in *before* the geometric corner), making the tracked `e(s)` and lean continuous across the boundary (**C6**) where raw centreline κ is not. Open sub-choices: transition **length/sharpness `c_max`**, **placement** (centred on the boundary vs fully before), and **smooth-only vs apex-offset** — all **[spike]** (Open Q0). The cross-check **recommends smooth-only as the v1 default** (lowest-parameter, already fixes P1 + turns in early); apex-seeking is a *secondary offline* extension (clothoid-spline optimisation in the corridor).

**[xcheck] Explicit corner construction** (ChatGPT; ASAM/KTH/Lambert-backed) — replace a straight–arc–straight corner with **line–clothoid–arc–clothoid–line**:
```
κ_ref(s) = 0                    s < s_in
         = c·(s − s_in)         s_in    ≤ s < s_in+L_t       c = |κ_a|/L_t,  |c| ≤ c_max
         = κ_a                  s_in+L_t ≤ s < s_out
         = κ_a − c·(s − s_out)  s_out   ≤ s < s_out+L_t
         = 0                    s ≥ s_out+L_t
```
**[xcheck] Sign caveat for porting:** ASAM OpenDRIVE / most clothoid literature use **κ>0 = LEFT** — *opposite* this engine's κ>0=right (`[[reference-asam-opendrive]]`). The magnitude form above is sign-free; **flip the sign when porting any ASAM/OpenDRIVE clothoid formula** and apply the engine sign at the end. (This report is repo-verified on the convention; the ChatGPT pass, prompt-assumed, flags the same hazard.)

### Q2 — the plant — a FORK, not a forced split (Findings 2, 4 + caveats; **reframed by cross-check**)
The brief wanted *one* single-track object whose roll *is* the lean. At hand-implementable fidelity this is a **genuine fork with distinct validity domains** — the workflow leaned to (A), the ChatGPT pass to (B); **neither is strictly correct**, so the RFC must choose:

- **(A) Decoupled — kinematic-bicycle lateral + a large-angle roll-to-trim equation.** Lateral: kinematic bicycle `ẋ=v·cos(ψ+β), ẏ=v·sin(ψ+β), ψ̇=(v/lr)·sin β`, `β=arctan((lr/(lf+lr))·tan δf)` (Finding 4, HIGH; `[18]`; two params, **no roll DOF**, validity-bounded lat-accel ≲ 0.5 μg). Roll: a *separate* inverted-pendulum-style equation, damping picked to settle at `θ_steady`. **✓ settles correctly at 39°; ✗ loses the steer↔roll (countersteer) coupling.**
- **(B) Coupled roll–steer matrix [xcheck] — `M q̈ + vC₁q̇ + (gK₀+v²K₂)q = f`, `q=[φ,δ]`** (Meijaard 2007 benchmark `[16]` / Whipple–Sharp) wrapped in road-following kinematics `ẽ̇=v·sinψ_e, ψ̇_e≈v(κ(δ)−κ_ref), κ(δ)≈tanδ/L`. **✓ countersteer-faithful, only 2-DOF (hand-implementable).** ⚠ **but the benchmark matrix is linearized about UPRIGHT, STRAIGHT-AHEAD motion (equilibrium φ=0)** — it models roll *perturbations about upright* and does **not** trim to `θ_steady` at 39°. ChatGPT recommends it **without flagging this**; used directly at corner-entry lean it is **out of its linearization domain**. A large-lean turn needs a nonlinear/trim-aware version.

**Resolution.** The steer↔roll coupling matters most for *initiation* (the countersteer impulse) and stability — less for the bulk roll-in to trim. A pragmatic **large-angle-valid path that needs neither extreme**: keep the **quasi-static lean** `θ=arctan(v²κ_ref/g)` and add the **first-order steering lag** (Q3) for the natural roll-in. The full Sharp / Sharp & Limebeer multibody (Finding 2, HIGH; `[15]`,`[19]`,`[12]`; rear-frame lateral+yaw+**roll**, front twist+steer, *steer torque in / steer angle emergent* — the physical basis of countersteering; ≥8th order, *"at the limit of practicality for hand analysis"*) stays a **SOURCE for equations, not a port**. Decide (A) vs (B) vs quasi-static+lag in the spike (Open Q2). *(Supersedes the earlier "`one object` SPLITS — forced" framing: it is a fork, and (B) keeps the object unified at the cost of the upright-linearization caveat.)*

Note: *"kinematic is enough"* in the strong empirical sense (200 ms kinematic ≈ 100 ms dynamic) was **REFUTED (1-2)** — verify the equivalence at this engine's speeds.

### Q3 — the tracking law (planner → plant) — Finding 6, HIGH (`[24]` Snider 2009, `[27]` arXiv 2205.07762)
Three concrete, hand-implementable steering laws follow `κ_ref(s)` + lateral/heading error:
1. **Curvature feed-forward:** `δ = arctan(L·κ_ref)` (exact bicycle `tan δ = L/R`; small-angle `δ≈L·κ_ref`).
2. **Pure pursuit** = proportional control on cross-track error at look-ahead `ℓ_d`: `κ = 2·sin α/ℓ_d = (2/ℓ_d²)·e_ld` (gain `2/ℓ_d²`, `ℓ_d` tuned vs speed).
3. **Stanley** = heading + lateral feedback: `δ = θ_e + arctan(k·e_fa/v_x)` (provable exponential cross-track convergence).
Full additive form: `δ_des = δ_ff + g(k1·θ_D + arctan(k2·e_D))` — the inner `arctan` saturates large initial offsets so they don't demand unbounded steer. The cross-check **recommends feed-forward + Stanley as the v1 default** (one low-parameter expression mixing cross-track, heading, speed-scaling, and curved-reference feed-forward; Stanley is globally asymptotically stable in the kinematic loop; feed-forward is *required* on curves or cross-track error grows). **Entering-the-turn behaviour:** pursuit *cuts corners*, Stanley *overshoots* (Snider) → gains are **[spike]** for feel (Open Q3). **[xcheck] First-order steering lag** `δ̇ = τ_δ⁻¹(δ_cmd − δ)` (Stanley's steering-response model) is the simplest dynamic realisation — and, layered on the quasi-static lean, **delivers a large-angle-valid roll-in without the coupled roll–steer matrix** (Q2 resolution); set `τ_δ` from the measured roll-rate envelope (~0.1–1 s). *Caveat:* these laws are validated on **car plants (no roll DOF)** — they are the model-agnostic **steering geometry**, correctly silent on the motorcycle roll.

---

## 3. Per-claim verdicts (C1–C6 from the prompt)

| Claim | Verdict | Basis |
|---|---|---|
| **C1** steady lean `tan θ=v²κ/g` | **CONFIRMED · HIGH** | Finding 0 — `[1]` Cossalter Ch.4 + `[3]` arXiv 1611.03857 eq.56 |
| **C2** finite-tyre-width `φ=α+γ`, leans *more* | **CONFIRMED · MEDIUM** | Finding 1 — `[9]` patent + `[0]`; magnitude = `[spike]` (single patent) |
| **C3** entry transient | **SPLIT:** *exists & rate-limited* CONFIRMED (Finding 3, ~1–10 Hz modes); *shape/~1 s* **REFUTED (1-2)** → `[spike]` |
| **C4** clothoid `κ_ref` + single-track tracking | **CONFIRMED · HIGH**, with the **plant fork** (Q2: decoupled-(A) vs coupled-matrix-(B), cross-check): clothoid `[20/21/23]` + kinematic-bicycle `[18]` / Whipple matrix `[16]` + roll eq. `[15]` + tracking `[24/27]` |
| **C5** sign/frame/corridor | **CONFIRMED · HIGH** | Finding 7 — apex = sign(κ) inside (+N); corridor `|e|≤4.0−vehHalf` |
| **C6** survives the κ-step | **CONFIRMED · HIGH** | Finding 5 — ASAM clothoid ramps κ continuously `[21]` |

---

## 4. Confidence calibration & caveats (the workflow's own honest reporting)

- **The transient SHAPE is the most valuable half (per P1) and is UNSETTLED.** The high-confidence *steady-state* lean (3-0) must **not** bleed confidence into the transient. The "smooth/no-overshoot/~1 s" claim was **REFUTED (1-2)**. Survives: a bounded rate-limited transient exists, time-scale ~1–10 Hz. Does not survive: overshoot-vs-overdamped, the ~1 s entry time.
- **"Kinematic is enough" not fully justified** — the 200 ms-kinematic ≈ 100 ms-dynamic equivalence was **REFUTED (1-2)**. Kinematic bicycle is valid but validity-bounded (lat-accel ≲ 0.5 μg).
- **The "one object" is a FORK at hand fidelity** (see Q2, reframed by cross-check): (A) kinematic-bicycle + separate roll equation (settles at 39°, decoupled) **vs** (B) coupled Whipple/Meijaard roll–steer matrix `[16]` (countersteer-faithful but *upright-linearized* — ChatGPT recommends it without flagging this). Pragmatic large-angle path: quasi-static lean + first-order steering lag. Sharp&Limebeer is a source for equations, not a port.
- **Source-quality notes:** φ=α+γ leans on a single patent (corroborators confirm direction only); two primary PDFs (Sharp&Limebeer p1408 `[15]`; ASAM spiral `[21]`) repeatedly failed direct WebFetch — those claims rest on WebSearch page-extraction + independent corroboration, not a verbatim page load. A **capsize-vs-weave labeling inversion** exists between the motorcycle convention (cited) and the bicycle-benchmark convention (Meijaard/Schwab 2007 `[16]`) — terminological, not physical, but must travel with any "capsize" statement. Fresnel coordinates differ only by an x↔sin/cos orientation reflection between sources.

---

## 5. RFC seed — open questions for the implementation RFC (tuning spike)

Framed in Foundations §4 (road-relative DOF, sample-table-derived) / §3 (C(s), κ-sign) / §11 (corridor):

0. **Clothoid `L_t` / `c_max` + placement + smooth-only-vs-apex.** Biggest feel knob; apex-offset makes `e(s)` non-monotone and likely wants a **precomputed** `e(s)` over a per-frame window solve.
1. **Roll-in transient shape & entry time** — over-damped vs overshoot, the roll-mode time constant at this engine's stylized speeds. The refuted "~1 s smooth" means **validate against measured roll-in numbers**, don't assert.
2. **Plant fork (A vs B vs C)** — (A) kinematic-bicycle lateral tracker (`lf, lr`, `L`) + separate large-angle roll-to-trim eq. (settles at `θ_steady`, decoupled) · (B) coupled Whipple/Meijaard roll–steer matrix `[16]` (countersteer-faithful, but **upright-linearized → needs a nonlinear/trim-aware form for 39° lean**) · (C) quasi-static lean + first-order steering lag (large-angle-valid, simplest). Pick one; set `L`/`lf`/`lr` and roll damping as named tuning inputs.
3. **Tracking law & gains** — pure-pursuit `ℓ_d(v)` vs Stanley `k` vs additive `δ_ff+δ_fb`; corridor margin; per-frame-over-window vs precomputed `e(s)`. (Pursuit cuts corners, Stanley overshoots.)
4. **Camera-roll for lean *visualisation* only (P2)** — horizon tilts (POV) or stays level (chase); if it rolls, optionally add `Δx≈h·sin θ` on top of `e(s)`. Does **not** affect the load-bearing world-x.

---

## 6. Sources (28)

**Lean & tyre.** `[1]`/`[4]` Cossalter *Motorcycle Dynamics* (Ch.4 Steady Turning) · `[3]` Shayak (Cornell) arXiv 1611.03857 (eq.56 ideal lean; the *refuted* ~1 s transient) · `[0]` Wikipedia Bicycle & motorcycle dynamics · `[9]` patent US 10,369,977 (φ=α+γ) · `[7]` tandfonline Cossalter tyre paper · `[2]` Camber thrust · `[13]` Countersteering · `[8]` Munden lean-angle · `[5]` Grip-vs-lean · `[6]` Limebeer/Sharp Leseprobe · `[10]` Foale *Handling & Chassis Design*.
**Single-track plant.** `[15]` Sharp & Limebeer 2001, *Multibody Sys. Dyn.* 6:123-142 (p1408 — roll DOF) · `[19]` Sharp 1971 JMES 13(5) · `[12]` Sharp 2001 *Veh. Sys. Dyn.* 35(4-5) · `[18]` Kong et al. IEEE IV 2015 (kinematic/dynamic bicycle) · `[16]` Meijaard et al. 2007 (linearized benchmark) · `[17]` Sharp Springer ch. · `[11]` tandfonline 2023 · `[14]` iieta.
**Clothoid reference.** `[21]` **ASAM OpenDRIVE §9.4 Spiral** · `[20]` Euler spiral · `[22]` Fresnel integral · `[23]` Levien, *The Euler spiral: a mathematical history* (UCB EECS-2008-111). Repo: `[[reference-asam-opendrive]]`, `[[reference-commonroad-euler-spiral]]`.
**Tracking.** `[24]` Snider, *Automatic Steering Methods…*, CMU-RI-TR-09-08 · `[27]` Qin & Li, arXiv 2205.07762 · `[25]` pure-pursuit/Stanley/MPC · `[26]` thomasfermi pure-pursuit.
**Refuted (not load-bearing):** the ~1 s smooth transient `[3]` (1-2); the 200 ms-kinematic ≈ 100 ms-dynamic equivalence `[18]` (1-2).

**[xcheck] Additional sources surfaced by the ChatGPT pass** (cited there; *not independently re-verified by this workflow* — use as leads, the convergent ones reinforce the findings above): Maceira (motorcycle→Whipple roll–steer matrix); Persson et al. (cascaded desired-lean / steer-for-balance bicycle controller); Hoffmann/Thrun et al. 2007 (Stanley GAS proof + feed-forward-on-curves); Scheuer & Laugier (continuous-curvature planner — a car must *stop* at a curvature discontinuity, hardening P1); Coulter (pure-pursuit report — look-ahead trade-off); KTH clothoid-smoothing & Lambert/Lundberg clothoid-spline optimisation (corridor-constrained apex extension); **Padua / Cossalter lane-change roll-rate data** (the measured ~0.1–1 s roll-in envelope).
