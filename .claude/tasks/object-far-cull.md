# Task: Object depth culls — a camera far bound (`cz`) + a road-position "past" bound (`s`) for scenery + text

<!--
  RFC LIFECYCLE — a guarded finite automaton M = (Q, Σ, δ, q₀, F). Formal model + binding rules
  in CLAUDE.md § "SDLC & RFC Lifecycle" (δ is partial: an undefined (state, event) pair is a REFUSAL).
  States (8):  proposed → answered → accepted → in-progress:N → verified:N → implemented → in-review → approved
                  │           │          │   T4 (refuse unless `accepted`)              T8         T9 (terminal)
                  └ T1 ──────►│◄─ T2 ────┘   in-progress:N ⇄ verified:N cycle, N=1..phases_total
                  re-plan (T10): in-progress:N / verified:N ──► proposed   (re-accepted build starts at the revised plan's declared phase)
-->

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> The road stops rendering past `VIEW_DISTANCE` because its geometry is never *built* beyond that
> arc-length window (M4). Scenery objects and text labels get an analogous arc-length pre-filter
> (cull to `[w_lo, w_hi]` in their authored `s`), but that is only a **proxy** for camera-relative
> distance — it can diverge from the engine's own depth metric `cz` on a bend, or when an object's
> rendered position (via `s`/`lateral` animation) moves outside the window that admitted its anchor.
> `Camera::project` has no upper `cz` bound (only the near-cull `CULL_MIN_CZ`), so an object that slips
> through renders in full, clipped only by the depth map's `.clamp(-1,1)` cosmetic backstop — it does
> not disappear the way the road does. **Decision:** add a second, symmetric bound `CULL_MAX_CZ =
> NEAR_PLANE + VIEW_DISTANCE` and apply it at the two "object" emit sites (`emit_scenery_into`,
> `emit_text_into`) using the `cz` each already computes for its back-to-front sort — not inside
> `Camera::project` itself, which stays untouched to avoid a far-edge repeat of the near-edge
> "merge-quad cull flash" on the road's own merged straights. Tradeoff accepted: this is a second,
> independent guard layered on top of the existing `s`-window, not a replacement for it — both still
> run.
>
> **▶ Amendment (2026-07-10) — a near / "past" cull.** Everything above is the SHIPPED far-cull (`cz >
> CULL_MAX_CZ`; commit `53ee232`, currently `in-review`). A second, **distinct unit** is appended below
> (§ *Amendment — Near / "past" cull*): drop a scenery object / text label whose animation- or
> shape-resolved **rendered** `s` has fallen more than a 10 m grace buffer (`CULL_PAST_MARGIN_M`) **behind
> the player** ("you have driven past it"). **`OQ = ∅`** (all 3 answered 2026-07-10) → Tiger's T3
> `approve` + T4 `begin`, with a standing T5 comprehension-deferral order ("implement continuously,
> without T5 layover") → **both phases `verified` on the objective test gate, state now `implemented`**
> (2026-07-10) — `CULL_PAST_MARGIN_M` in `consts.rs`, the near-cull folded into both `emit_scenery_into`
> and `emit_text_into`, 6 new tests (3 scenery + 3 text), full `cargo test` (261) + `cargo clippy
> --all-targets` green. Each phase's comprehension question is booked into the debt `D` (below the
> Implementation Plan) — `D` clears at `in-review`, before `approved` (T9 guard), not here.

---

## Context

**What exists today.** Per `ENGINE_FOUNDATIONS.md §15` ("Acceleration: culling & LOD"): *"The engine's
culls are one-dimensional and data-side, exploiting `C(s)`: behind-camera `cz < CULL_MIN_CZ`
(`consts.rs:69`)... and the `[position+NEAR, +VIEW_DISTANCE]` arc-length window (`consts.rs:32`)...
view-frustum culling collapsed to one interval test on a sorted table... **Scenery's plan reuses the
same shape: instances sorted by `s` ⇒ the per-frame window is a binary-search slice**."* Concretely:

| Consumer | What bounds it | Mechanism | Camera-relative? |
|---|---|---|---|
| **Road** (`emit_into`) | never builds geometry past `w_hi` | `visible_window()`, `engine.rs:489-501` (M4) | not needed — bounded by construction |
| **Field** inner edge | walks the SAME `visible_window()` breakpoints | `emit_field_into`/`emit_field_span`, `engine.rs:967-1097` | inherits the road's bound |
| **Field** outer (lateral) edge | `clip_lambda` caps `λ` so `cz` stays ≤ `NEAR_PLANE+VIEW_DISTANCE` | `geometry.rs:171-184` | **yes** — an actual `cz` bound |
| **Scenery objects** | authored `s` ∈ `[w_lo−margin, w_hi+margin)` | `emit_scenery_into`, `engine.rs:1109-1127` | **no** — arc-length proxy only |
| **Text labels** | authored `s` ∈ `(w_lo−margin, w_hi+margin)` | `emit_text_into`, `engine.rs:1417-1435` | **no** — same proxy |

Scenery/text are pre-filtered on their **authored anchor** `s`, not on the camera-relative depth the
engine actually uses everywhere else (`cz`). `Camera::project` (`camera.rs:97-112`) culls only the
near side:

```rust
if cz < CULL_MIN_CZ {          // camera.rs:104 — behind/at the camera
    return None;
}
let scale = CAMERA_DEPTH / cz;  // no upper bound on cz at all
```

A point directly ahead with a very large `cz` does **not** go off-screen — `scale → 0` pulls
`ndc_x, ndc_y → 0`, i.e. it shrinks toward the vanishing point, still on-screen. Nothing in the GPU's
fixed-function clip catches it either (`culling-strategy.md` M5: `w=1, z=0` ⇒ the near/far clip-space
test is `-1 ≤ 0 ≤ 1`, always true). So the **only** thing that has ever stopped a far object from
rendering is a producer-side decision not to build it — which the road has (M4) and scenery/text only
*approximate* (the `s`-window).

**Why the proxy leaks.** The `s`-window bounds arc-length distance from the player to the object's
anchor. Arc length is always ≥ the straight-line distance between the same two points, so for an
object sitting *on* the centerline with no animation, `cz ≲ VIEW_DISTANCE` holds automatically — this
is why the gap is usually invisible. Two things break it:

```
  ── (1) large lateral offset on a bend ──────────────────────────────────────────────
                                                                    ↖ object, lateral = −110 m
  player ───────────╮                                          ↖
   (s=20)            ╲   bend (κ=+0.05, turns 85.9°)         ↖
                       ╲___________________________________↖●  anchor s=100 (well inside the
                                                                 s-window: w_hi=180.25 at s=20)
  The bend rotates the object's own right(s) frame ~86° away from the camera's forward/right axes,
  so a lateral offset that would normally be ⊥ to `forward` (contributing nothing to cz) instead
  projects PARTLY ALONG it. Verified against the compiled engine, not asserted from prose
  (Self-Review Policy — reproduce before asserting):

      lateral=0     -> cz= 51.36        (object_s=100, player s=20, MOCK track)
      lateral=-100   -> cz=151.11
      lateral=-110   -> cz=161.09  ***   > CULL_MAX_CZ (160.25) — past where the ROAD itself
      lateral=-150   -> cz=200.99         ever draws — yet `scenery_buffer()` still emits a
                                           full quad (30 floats) for every one of these. No
                                           animation involved: a fully static object.

  ── (2) `s`/`lateral` animation renders the object OUTSIDE the window that admitted its anchor ──
  `max_s_displacement` (engine.rs:1119-1122) deliberately WIDENS the admission window so an
  animated object whose RENDERED position moves INTO view (anchor outside, render inside) isn't
  wrongly dropped. The existing comment already anticipates the flip side: "the extra objects this
  admits get projection-culled in the build below" — but today "the build below" only culls the
  NEAR side (`Camera::project`'s `cz < CULL_MIN_CZ`). Nothing culls the FAR side, so an object
  admitted because its rendered position might move IN can just as easily render way past VIEW_DISTANCE
  when the animation instead moves it OUT.
```

Both are real, reproducible mechanisms, not edge-case theorizing — (1) above is a direct, numeric
reproduction against `Engine::demo_with_scenery` + `scenery_buffer()` (the same seam `scenery_test.rs`
exercises). Text labels share the identical shape: `text-rendering` v1.1 collapsed the old camera/road
anchor union to **road-only** (`contract.rs:825-826`), so every label is `s`-anchored exactly like a
scenery object, and `emit_text_into` (`engine.rs:1417-1468`) computes the identical `cz` for its own
back-to-front sort — the same gap, same fix shape.

**Studio confirmed on the same path.** `apps/studio/components/Preview.tsx` builds a real
`wasm.Engine` from `@repo/engine-binding/client` and calls into it directly (not a mocked/alternate
render path) — so the studio's live preview and the deployed page hit the exact code this RFC changes.

---

## Decision

Add `CULL_MAX_CZ = NEAR_PLANE + VIEW_DISTANCE` (`consts.rs`) — the camera-relative twin of the
existing `CULL_MIN_CZ` — and reject an object/label whose `cz` (the same depth value each emit fn
already computes for its back-to-front sort key) exceeds it, **at the two emit sites**
(`emit_scenery_into`, `emit_text_into`), not inside `Camera::project`. The bound is not a new number:
it is exactly the expression `SCALE_FAR` and `clip_lambda`'s `lambda_far` already use for "where the
depth window ends" — objects now clip at precisely the same camera-relative boundary the road's own
far edge sits at, no new tuning knob. The existing `s`-window pre-filter is **untouched** — this is an
additional, independent guard downstream of it (closes exactly the gap the "extra objects this admits
get projection-culled in the build below" comment already anticipated, for the far side).

---

## Architecture / Design

### Why not extend `Camera::project` itself (the seemingly "obvious" fix)

`Camera::project` is the `projection` sector — shared by the road, field, scenery, and text. Adding
`cz > CULL_MAX_CZ ⇒ None` there would apply uniformly, which sounds clean but is exactly the
known-hazardous move `feedback_global_projection_change_breaks_inverse_roundtrips.md` warns about
("a global `Camera::project` edit breaks every... pass"). Concretely: the road's far boundary vertex is
constructed to land *at* `w_hi` (`visible_window`, `engine.rs:489-501`), i.e. `cz` at/near
`CULL_MAX_CZ` **by construction, every frame, on every merged straight** — which is exactly why
`depth_ndc`'s `.clamp(-1,1)` backstop exists ("a far vertex whose cz rounds a hair past the window").
A hard `cz > CULL_MAX_CZ ⇒ None` inside `project()` would, on the float-rounding hair-over case,
`None`-out that boundary vertex — and because the road's near-plane merge already taught this project
that an all-or-nothing cull on a **merged** quad has blast radius = the **whole straight**
(`feedback_merge_quad_cull_flash.md`), this would reintroduce that exact flash, at the far edge instead
of the near one. `ENGINE_FOUNDATIONS.md §15`'s own RFC hook names this requirement directly: *"the
blast radius of a wrong cull — an all-or-nothing cull on a merged primitive flashes the whole primitive
out."*

Scenery cards and text glyphs are **not** merged — each is its own small, independent quad group, so a
false cull there drops one card/label, never a whole straight. That is the safe blast radius, and it is
only available at the per-object emit sites, not inside the shared `project()`.

### Where exactly the check runs

Both emit fns already compute `cz = (base − eye)·forward` as their back-to-front sort key — the
project's own established "distance" metric here (**not** Euclidean: *"the buffer's OWN depth metric...
NOT Euclidean distance, which disagrees at large lateral offset on a bend"*, `roadside-objects.md`
contract guarantee 6 — the same asymmetry this RFC's repro exploits). The far-cull reuses that exact
value — no new computation, no new granularity decision (per-object, matching the sort key, not
per-corner):

```
  emit_scenery_into:  .map(|obj| { ... (cz, index, obj, lp, shape_t) })
                          .filter(|entry| entry.0 <= CULL_MAX_CZ)     ← NEW
                          .collect()

  emit_text_into:     for label in &text.labels {
                          ...
                          let cz = base.sub(cam.pos).dot(cam.forward);
                          if cz > CULL_MAX_CZ { continue; }            ← NEW
                          order.push((cz, label, base, r, height_scale));
                      }
```

### Field and road: surveyed, no change needed

Field's inner edge inherits the road's window; its outer/lateral edge already has its own `cz`-bound
via `clip_lambda` (`geometry.rs:171-184`) — it is the one consumer that got this right from the start.
The road needs nothing — M4 bounds it by construction. Both are noted here for a complete survey (per
`culling-strategy.md`'s own style) but neither is touched.

### Alternatives considered

| Option | Verdict |
|---|---|
| Cull inside `Camera::project` (global) | **Rejected** — far-edge merge-quad-flash risk on the road; touches a shared sector for no added benefit over the surgical option |
| Tighten the `s`-window's margin math instead | **Rejected** — the margin exists to correctly *admit* animated objects; shrinking it would wrongly drop legitimately-visible ones. The gap is that nothing bounds the *rendered* position, which only a `cz` check (evaluated after animation resolves) can do |
| A distance-fade / alpha LOD instead of a hard cull | **Not this RFC** — `roadside-objects.md` §6 already names a distance-fade LOD as a *future, unowned* fill-rate mitigation (`ENGINE_FOUNDATIONS.md §15`'s "alpha LOD" concept). Tiger asked for objects to be "clipped out" like the road — a hard cull. A future fade is not precluded; `CULL_MAX_CZ` is the natural boundary such a fade would approach |
| Per-corner far cull (mirroring the near-cull's per-corner all-or-nothing `projects!`) | **Rejected in favor of per-object** — the sort key is already per-object `cz`; a card's own size is small relative to `VIEW_DISTANCE`, and per-object matches the granularity every other decision in this function already uses (sort, `s`-window) |

---

## Implementation Plan

### Phase 1 — `CULL_MAX_CZ` + scenery far-cull

1. Add `pub const CULL_MAX_CZ: f32 = NEAR_PLANE + VIEW_DISTANCE;` to `consts.rs`, placed beside
   `CULL_MIN_CZ`/`NEAR_PLANE`, doc-commented as the camera-relative far bound (the `CULL_MIN_CZ` twin).
2. In `emit_scenery_into` (`engine.rs`), add `.filter(|entry| entry.0 <= CULL_MAX_CZ)` between the
   `.map(...)` that builds `order` and its `.collect()`.
3. Update the fn's doc comment to name the new guard alongside the existing `s`-window cull.
4. **Test gate (objective):** a new `cargo test` (`scenery_test.rs`) pinning the repro above
   (`object_s=100, lateral=-110, player position=20` on the MOCK track ⇒ `cz≈161.09 > CULL_MAX_CZ` ⇒
   `scenery_buffer()` must be empty) + a control just under the bound that still renders + the full
   existing suite green (no byte-level change for any in-window, non-edge-case content).
5. **Comprehension gate (subjective):** AI asks one unpredictable ≤3-line question; Tiger must answer
   correctly to reach `verified:1`.

### Phase 2 — text far-cull (mirrors Phase 1)

1. In `emit_text_into` (`engine.rs`), compute `cz` into a local binding and `continue` past it when
   `cz > CULL_MAX_CZ`, before pushing to `order` — mirrors Phase 1's shape for the loop-based (not
   iterator-chain) structure of this fn.
2. Update the fn's doc comment analogously.
3. **Test gate (objective):** a new `cargo test` (`text_test.rs`) mirroring Phase 1's repro (a
   `RoadLabel` at the same bend/lateral shape) + full suite green.
4. **Comprehension gate (subjective):** AI asks one unpredictable ≤3-line question; Tiger must answer
   correctly to reach `verified:2`.

### Phase 3 — DRY the far-bound expression (separable polish)

`NEAR_PLANE + VIEW_DISTANCE` is currently re-spelled at 3 sites (`SCALE_FAR`, `FIELD_MAX_LATERAL`,
`clip_lambda`'s `lambda_far`) even before this RFC's 4th (`CULL_MAX_CZ` itself, which is *named*, not a
re-spell). This phase points the three existing sites at the new constant instead of the raw
expression — a pure, value-preserving substitution (Principle 8, name the combination). Optional:
Phases 1-2 stand alone and ship the actual fix without this.

1. `consts.rs`: `SCALE_FAR = CAMERA_DEPTH / CULL_MAX_CZ`; `FIELD_MAX_LATERAL = CULL_MAX_CZ /
   CAMERA_DEPTH`.
2. `geometry.rs`: `clip_lambda`'s `lambda_far` numerator becomes `CULL_MAX_CZ − cz_e`; add
   `CULL_MAX_CZ` to the `use crate::consts::{...}` import.
3. **Test gate (objective):** full existing suite green with **zero** new tests needed — every value
   these constants produce is unchanged (same float expression, just named), so the existing
   byte-identical regressions are the proof.
4. **Comprehension gate (subjective):** AI asks one unpredictable ≤3-line question; Tiger must answer
   correctly to reach `verified:3` → `finish` → `implemented`.

---

## Requirements

### Functional

- [ ] A scenery object whose `cz` exceeds `CULL_MAX_CZ` is not emitted, regardless of whether its
      authored `s`-anchor was admitted by the existing arc-length window.
- [ ] The same holds for text labels.
- [ ] Every object/label that was rendering *within* the camera-relative depth window before this
      change continues to render byte-identically (this is a pure additional filter, not a
      replacement for the `s`-window).

### Non-functional

- [ ] `Camera::project`'s signature and behavior are unchanged — road and field are untouched.
- [ ] No new allocation in the per-frame hot path (the filter reuses the already-computed `cz`).
- [ ] `cargo test` + `cargo clippy` clean; no wire/contract version bump (this is an internal render
      behavior fix, not a config-schema or wire-format change).

---

## Non-goals

- **Touching `Camera::project`.** Global near/far culling stays exactly as it is — this RFC adds a
  *sibling* check at the two object emit sites, not a change to the shared projection fn.
- **The field's ground plane.** Already camera-relative-bounded via `clip_lambda`; surveyed above, no
  change.
- **The road.** Never needs this — bounded by construction (M4).
- **Distance-fade / alpha LOD.** A separate, unowned future performance/pop-in mitigation
  (`roadside-objects.md` §6, `ENGINE_FOUNDATIONS.md §15`). This RFC's hard cull is the fade's natural
  "fully faded" endpoint, not a competing design.
- **Re-tuning `VIEW_DISTANCE` itself, or the `s`-window's margin math.** Both stay as they are; this
  RFC adds a downstream guard, it does not touch the existing admission logic.

---

## Open Questions

None. The bound (`NEAR_PLANE + VIEW_DISTANCE`), its placement (the two emit sites, not
`Camera::project`), and the granularity (per-object `cz`, matching the existing sort key) are each
settled by direct precedent already in the codebase (`SCALE_FAR`, `clip_lambda`, contract guarantee 6)
— none is a fork that needs Tiger's input before `accepted`.

---

## Constraints

- **Raw WASM + WebGL, zero libraries** (Core Principle 1) — trivially satisfied; this is a pure Rust
  arithmetic comparison, no new dependency.
- **Don't edit `Camera::project` globally** — `feedback_global_projection_change_breaks_inverse_roundtrips.md`
  + `feedback_merge_quad_cull_flash.md` (the far-edge analog of the documented near-edge hazard).
- **`cz`, not Euclidean distance, is the project's established "distance" metric for scenery/text**
  (`roadside-objects.md` contract guarantee 6) — the far-cull must use the same metric already used for
  sorting, or the two would disagree.
- **Determinism** (Core Principle 3 / PRINCIPLES §11) — the new filter is a pure fn of `(track, player
  state, object config)`; no new nondeterminism.
- **A correctness claim is a hypothesis until reproduced** (`feedback_verify_review_finding_before_fixing.md`)
  — the Context section's numbers are a direct probe against the compiled engine, not hand-derived
  trigonometry.

---

## Sub-tasks

- After `implemented`, update `culling-strategy.md`'s M1-M5 catalogue (a living survey document) to
  record this as the scenery/text-side far-cull sibling of M1 — not gated by T5, a documentation-sync
  follow-up.

---

## ═══════════════ Amendment — 2026-07-10 — Near / "past" cull (road-position `s`) ═══════════════

> **Scope & FSM.** The sections above are the SHIPPED far-cull (`cz > CULL_MAX_CZ`; `53ee232`,
> `in-review`). This amendment is a **distinct `proposed` unit** — its Open Questions gate *its* `accepted`
> (T3), not the far-cull's. No file rename (the `(object-far-cull.md)` doc-comment refs in `engine.rs`
> stay valid). Board: a new `proposed` row registers it; the FSM transitions stay Tiger's.

### Why this is NOT "the far-cull, mirrored"

Tempting to call it the near-side twin of the far bound. It is not — and getting the justification wrong
would mislead the trace. The far-cull cleans up an **invisible leak** (objects shrinking toward the
vanishing point that were never meant to draw). The near-cull is the **opposite**: *every object it
uniquely removes is currently on-screen.* Walk the cases for an object whose **rendered** `s` is behind
the player:

| Case | `cz` today | Culled today by | Near-cull changes it? |
|---|---|---|---|
| behind the player · **straight** road | `< 0` (behind camera) | `Camera::project`'s `CULL_MIN_CZ` | no — redundant |
| behind the player · config has **no `s`-animation/shape** (`margin = 0`) | — | the `s`-window **pre-filter** admits only `o.s > w_lo − margin = w_lo > position` (`engine.rs:1127`), so nothing behind is even admitted | no — redundant |
| **rendered `s` behind player · on a bend · lateral offset** (reachable only once `margin > 0` admits a behind object, or `s`-animation/shape swings a rendered position back) | **`> 0` (in front — visible)** | **nothing** | **← the ONLY case it changes** |

So the near-cull is a **deliberate semantic filter** — *"past = gone"* — not leak cleanup. On a bend the
road curves away, so an object behind you in arc-length can still sit in the camera frustum and render;
the near-cull **removes it while it is visible.** That on-screen removal *is* the feature, and it is the
one thing that needs an eyes-open sign-off (OQ-N1, Core Principle 2).

The **only** thing it shares with the far-cull is **code shape**: reuse a value the emit already computes
— the far-cull reuses `cz` (`engine.rs:1166`); the near-cull reuses `rendered_s` (`engine.rs:1153`) — one
predicate, at the same per-object emit site. (The near-cull cannot even live in `Camera::project` for a
more basic reason than the far-cull's merge-quad-flash argument: `project(world: Vec3)` is a pure
world-point → NDC map with no notion of road-position `s` at all, so an `s`-based cull is *intrinsically* a
per-object emit-site check — there is nowhere else for it to go.)

**Metric asymmetry — the load-bearing idea.** Far uses `cz`; near uses `s`. This is deliberate, not an
oversight:

- *"too far to see"* is a **camera-distance** question → `cz` (exactly what `VIEW_DISTANCE` bounds).
- *"already passed it"* is a **road-position** question → `s`. `cz` **cannot** express "past": on a bend a
  behind-in-`s` object has `cz > 0`, indistinguishable from a genuinely-ahead one. Only comparing the
  object's own `rendered_s` against the player's `s` (`self.position`) captures ordering along the road.

### The geometry, grounded (reproduced against the compiled engine, then reverted)

MOCK track, seg 1 = Arc κ=0.05 over s∈[50, 80] (turns ≈85.9°). Player at s=80 (end of the arc). A **static**
probe of `cz = (base − eye)·forward` — the SAME `static_object_cz` helper `scenery_test.rs` already ships
(reproduce-before-asserting, `feedback_verify_review_finding_before_fixing.md`):

```
                                    ● object  (rendered_s = 50 → 30 m BEHIND the player in arc-length)
                          lateral +45 ↗          …yet it sits IN FRONT of the camera:
   arc κ=0.05                  ↗                     cz = 24.94   ( > 0 ⇒ passes project(), RENDERS today )
  (turns ~86°)             ↗
   ┌────────────────────↗ ● player @ s=80, looking down the s=80 tangent
   │  s=50            s=80          The 86° bend swung the s=80 forward axis so far around that the
   │                   │            s=50 anchor — 30 m back down the road — projects AHEAD of it.
   s=0 ─────────────────  (straight seg 0)

   STRAIGHT control:  player=40, object_s=20 (20 m behind), lateral +30  →  cz = −20.0
                      (behind the camera ⇒ CULL_MIN_CZ already drops it — the near-cull is a NO-OP off the bends)
```

`player=80, object_s=50, lateral=+45 → cz=24.94`: a card **30 m past the player that still draws**. The
straight-road control (`cz=−20`) shows the near-cull is provably inert everywhere except bends.

### Decision

At the two object emit sites, once the rendered position is resolved, drop the object/label whose
**rendered** `s` has fallen more than `CULL_PAST_MARGIN_M` behind the player — a grace distance
(**Tiger, 2026-07-10: "add some buffer, i.e. 10 metres before it's gone"**), not an instant cut the moment
`rendered_s` ticks below `self.position`:

```
  new constant (consts.rs):    pub const CULL_PAST_MARGIN_M: f32 = 10.0;   // how far behind, in metres,
                                                                            // before the near-cull fires

  emit_scenery_into  (engine.rs:1153):  rendered_s = resolve_prop(obj,  …, PropKind::S,     obj.s,   shape_t)
                                         … drop this entry when  rendered_s < self.position - CULL_PAST_MARGIN_M   ← NEW
  emit_text_into     (engine.rs:1450):  s_rendered = resolve_text_prop(label, TextPropKind::S, label.s, shape_t)
                                         if s_rendered < self.position - CULL_PAST_MARGIN_M { continue; }          ← NEW
```

```
   ── ungrace (buffer = 0, what OQ-N1 originally described) ──────────────────────────────────────
   … ─────────●──────────────────▶ player            an object crosses `s = player` and vanishes
              gone the instant                        THAT SAME FRAME — no grace, even if still on-screen
              rendered_s < position                    on a bend (the OQ-N1 concern, at its sharpest)

   ── with CULL_PAST_MARGIN_M = 10 ────────────────────────────────────────────────────────────────
   … ──────●═══════════●─────────▶ player            the object rides 10 m behind the player, still
         gone here    crossed s=player,               drawing, before the cull fires — softens the pop
     (rendered_s        still visible for
      < player−10)      another 10 m of travel
```

The buffer is a plain **named constant**, not a per-object/per-config authored field — it applies uniformly,
matching the style of `NEAR_PLANE`/`VIEW_DISTANCE`/`CULL_MAX_CZ` (engine-wide tuning knobs, not scene
content). **10 m is a starting default, freely retunable** — nothing else in the engine derives from it.

`rendered_s` (`resolve_prop` / `resolve_text_prop`) already folds in BOTH the spring/keyframe animation
AND the shape equation (`shape_t` from `resolve_shape_t`, `engine.rs:1149`). **That single value answers
the whole "animated object / shape equation that changes its `s`" concern** — the cull compares the
*drawn* position, never the authored anchor. Comparing `obj.s` instead would be the bug: an object whose
anchor is ahead but whose spring swings it behind (or the reverse) would be mis-culled.

### Correctness property — why the existing suite stays byte-identical

For **any config with no `s`-animation and no `s`-shape** (`max_s_displacement = 0`) the near-cull is a
provable **no-op**: with `margin = 0` the pre-filter (`engine.rs:1127`) admits only `o.s > w_lo = position
+ NEAR_PLANE > position`, and every such object has `rendered_s = o.s > position + NEAR_PLANE`. The buffer
only makes this safer: `NEAR_PLANE (0.25) > -CULL_PAST_MARGIN_M (-10)` always holds, so `rendered_s >
position + NEAR_PLANE > position - CULL_PAST_MARGIN_M` — the cull condition is never true, with **9.75 m of
headroom to spare**, not a knife-edge boundary. ⇒ **byte-identical for every `s`-static config** — which is
nearly the whole existing fixture set (the byte-identical regressions are the proof). The exemption is **the
config, not the individual object**: `max_s_displacement` is one *fleet-global* `f32` (`fold(max)` over all
objects, `engine.rs:755/790` — the code's own "fleet-global saturation" note), so once *any* object carries
an `s`-spring/shape, `margin > 0` widens the admission window for the whole fleet, and a *static-position*
object can then be admitted at `o.s < position - CULL_PAST_MARGIN_M` and get near-culled. That is **correct,
not a regression**: such an object is genuinely more than 10 m behind the player, exactly what "past = gone"
removes. So the precise claim is: the near-cull removes *only* objects whose rendered `s` has fallen more
than `CULL_PAST_MARGIN_M` behind the player, and is a strict no-op whenever the config has no
`s`-animation/shape. (An existing `s`-animated fixture stays green **iff** it never renders an object more
than 10 m behind the player — true of every current test, which places objects ahead; verify at implement
time rather than assuming.) *Behavioral note:* an object whose `s` **oscillates across the `position −
CULL_PAST_MARGIN_M` plane** will blink in/out each cycle — inherent to any hard cull at a moving boundary,
the twin of the far-cull's flicker at `CULL_MAX_CZ`; an author animating an object's `s` with that much
swing this close behind the player is asking for it. **What the buffer does NOT fix:** it delays the cull,
it does not remove the OQ-N1 concern that a still-on-screen object can vanish — the reproduced repro
(`player=80, object_s=50 → 30 m behind, cz=24.94`, visible) is well past a 10 m buffer and still gets culled
mid-screen on the bend. The buffer softens the boundary case (a card 3–4 m behind no longer pops the instant
it crosses your position); it does not make the bend-side pop-out disappear.

### Where exactly — placement caveat (scenery)

The far-cull is a `.filter(|entry| entry.0 <= CULL_MAX_CZ)` on the tuple's `cz` field; `rendered_s` is
**not** carried in that tuple (only `lp = sample(rendered_s)` is). So the near-cull is folded into the same
`.map(...)` stage — a combined `.filter_map` returning `None` when `rendered_s < self.position -
CULL_PAST_MARGIN_M` **or** `cz > CULL_MAX_CZ` (or `rendered_s` is added to the guard). An implement-phase
detail; **no** new per-frame cost — the value is already computed at line 1153. Text is a plain loop, so it
is a second `continue`, exactly like its far-cull `continue`.

### Performance (near-cull) — Big-O of re-evaluating every frame (Tiger, OQ-N3 follow-up)

The near-cull is stateless — `rendered_s < self.position - CULL_PAST_MARGIN_M` is recomputed fresh every
frame, never cached. Cost, checked against the actual per-frame structure of each emit fn, not assumed:

| Path | Existing per-frame cost (before this RFC) | Near-cull's marginal cost | Total |
|---|---|---|---|
| **Scenery** | `O(log P)` admission (two `partition_point` binary searches, P = total scenery objects) + `O(W)` per-object work (`resolve_shape_t`, `resolve_prop` — each ≤`O(log K)` for a K≤8 keyframe chain — `sample`, `cz`) | `O(1)` per object already inside the `O(W)` loop, reusing `rendered_s` already computed for `sample`/`cz` — no new value, no new pass, no new allocation | `O(log P + W)` — unchanged class |
| **Text** | `O(N_labels)` linear scan (no window binary-search — `emit_text_into` already walks every label; pre-existing) | `O(1)` per label already inside that `O(N)` loop | `O(N_labels)` — unchanged class |

Neither path gains a new complexity class; the near-cull rides inside a loop that already visits every
candidate for other reasons. (Caveat inherited, not introduced: the codebase's pre-existing "fleet-global
saturation" property, `engine.rs:766-770` — a single track-spanning `s`-shape can widen `margin` enough to
admit the whole fleet, degrading scenery's `W → P` — is a pre-existing, separately profiler-gated cost the
near-cull does not worsen; it just adds one more `O(1)` check to however many objects admission already
decided to visit that frame.)

**Why stateless, not cached, from a pure cost standpoint (reinforces OQ-N3):** a cached "already passed"
flag would read in `O(1)` too — same order, no asymptotic win — while costing `O(P)` new memory (one flag
per object) plus the write-path/reset-semantics design burden OQ-N3 already named as materially bigger
scope. There is no complexity payoff available from statefulness here, only added memory and design cost.

**Post-implementation confirmation (`/big-o-analysis`, 2026-07-10) — the check is a fail-FAST, not just a
free `O(1)` add-on.** The as-landed placement puts the near-cull's `if`/`continue` *before* the rest of the
per-candidate work, not after: scenery's `return None` sits before `sample(rendered_s)`, the `lateral`
resolve, the `base` `Vec3` build, and the `cz` dot product; text's `continue` sits before 3 more
`resolve_text_prop` calls, `sample`, the `base` build, and `cz`. So for every object/label the near-cull
actually drops, this is a **constant-factor speedup** versus pre-amendment code (fewer flops spent on
something that gets thrown away), not merely a neutral extra branch — and it partially *mitigates* the
inherited fleet-global-saturation worst case (`W → P`) by fail-fasting the far-behind fraction of a
blown-up admission set before it pays for `sample`/`base`/`cz`. Complexity class is unchanged either way
(`O(log P + W)` scenery, `O(N_labels)` text); no new allocation. Loop-invariant framing (CLRS Ch.2):
`order` after visiting index `i` of the window holds exactly the surviving subset of `[lo, i)` — a
monotonic narrowing of the pre-amendment post-hoc filter, so any object/label that would have survived the
old code still does (the byte-identical claim above, structurally, not just by test).

### Implementation Plan (near-cull) — a distinct 2-phase unit (`K = 2`)

> **Landed 2026-07-10, under Tiger's T3 approve + T4 begin + a standing T5 comprehension-deferral order**
> ("implement continuously, without T5 layover"). Both phases hit `verified:N` on the objective test gate
> alone (`test✓` — never itself deferrable, and stayed green throughout); each phase's ≤3-line
> comprehension question is posed below and **booked into the debt `D`**, per the T5-deferral rule — `D`
> clears at `in-review`, before `approved` (T9 guard), not here. State: `implemented`.

**Phase 1 — `CULL_PAST_MARGIN_M` constant + scenery near-cull.** ✅ `verified:1` (test✓; comprehension
deferred → `D`).
1. Add `pub const CULL_PAST_MARGIN_M: f32 = 10.0;` to `consts.rs`, doc-commented as the grace distance (in
   metres of arc-length) an object may sit behind the player before the near-cull drops it.
2. In `emit_scenery_into`, drop an entry whose `rendered_s < self.position - CULL_PAST_MARGIN_M` (fold into
   the existing far-cull filter as a combined `.filter_map`, reusing the `rendered_s` already bound at line
   1153).
3. Update the fn doc-comment to name the near/"past" guard (with its buffer) beside the far guard + the
   `s`-window.
4. **Test gate (objective — MUST discriminate on a TRIPLE constraint, PLUS a buffer control).** The fixture
   MUST be an **`s`-animated** object: a static behind object is eaten by the pre-filter first, so a static
   test passes with or without this code and verifies *nothing* (the exact trap the far-cull session log
   recorded for its `s`-overshoot fixture). The **cull** case must simultaneously satisfy **(A)** its
   rendered position is culled (`rendered_s < player - CULL_PAST_MARGIN_M`), **(B)** it *survives the
   fleet-global-margin pre-filter* (`anchor > w_lo − margin`), and **(C)** it renders today (`cz > 0` on the
   bend) — miss any one and the test is inert. A worked config that hits all three (NEAR_PLANE = 0.25 ⇒
   `w_lo = 80.25` at player=80):
   > authored anchor `s = 70`, an `s`-spring `70 → 50` settled by the test's driver ⇒ `s_reach ≈ 20` ⇒
   > `margin ≈ 20`, so `anchor 70 > w_lo − margin = 60.25` ✓ **admitted (B)**; `rendered_s = 50 < player −
   > CULL_PAST_MARGIN_M = 70` ✓ **culled (A)**; `lateral = 45` ⇒ `cz = 24.94` (grounded above; `cz` depends
   > only on `(rendered_s, lateral, player)`, *not* the anchor, so the static-probe number transfers) ✓
   > **renders today (C)** ⇒ `scenery_buffer()` empty after the fix.
   Control 1 (ahead): same shape whose `rendered_s` stays *ahead* of the player ⇒ still renders one quad.
   **Control 2 (within the buffer — the new behavior this phase introduces):** a fixture whose `rendered_s`
   lands in `(player - CULL_PAST_MARGIN_M, player)` (e.g. `rendered_s = 75` at `player = 80`, 5 m behind) ⇒
   must **still render one quad** — this is what distinguishes "buffered" from the ungraced `rendered_s <
   player` rule, and needs its own assertion, not just an absence of failure. **Reproduce the (A,B,C) triple
   against the compiled engine, do not assume it** (the admission arithmetic is tight). Full existing suite
   green (byte-identical for every `s`-static config, per the property above).
5. **Comprehension gate (deferred → booked into `D`):** *"The scenery filter changed from `.map(...)
   .filter(cz ≤ CULL_MAX_CZ)` to `.filter_map(...) .filter(...)`, with the near-cull's `return None` placed
   BEFORE `let lp = self.sample(rendered_s)`. Why does that ordering — not just the predicate itself — make
   the near-cull a fail-FAST rather than a neutral extra check?"* (Answer key: the early return skips
   `sample`, the `lateral` resolve, the `base` build, and the `cz` dot product for every object it drops —
   strictly less work than the old code did for the same discarded object, not an added `O(1)` on top of
   unchanged work — confirmed in the Performance section's post-implementation note above.)
   **Landed:** `emit_scenery_into`'s `.map` → `.filter_map`, `CULL_PAST_MARGIN_M` in `consts.rs`
   (`consts.rs`, beside `CULL_MAX_CZ`), 3 new tests in `scenery_test.rs` (the (A,B,C) cull case + Control 1
   ahead + Control 2 within-buffer, all against the compiled engine, plus the existing far-cull suite) — 40
   scenery tests green, full `cargo test` green (261 total), `cargo clippy --all-targets` clean (one
   pre-existing, unrelated `real_world_test.rs` warning, not touched by this diff). `s_reach` was exported
   from `spring.rs` at the crate root (`lib.rs`) to let the test compute the SAME admission-margin value
   `set_scenery` derives, rather than hand-deriving it — same precedent as the already-exported
   `eval_chain`/`chain_boundaries`.

**Phase 2 — text near-cull (mirrors Phase 1).** ✅ `verified:2` (test✓; comprehension deferred → `D`).
1. In `emit_text_into`, add `if s_rendered < self.position - CULL_PAST_MARGIN_M { continue; }` after line
   1450 (before the far-cull `cz` block, so a past label skips the rest of its per-label work too).
2. Update the fn doc-comment analogously.
3. **Test gate (objective):** mirror Phase 1's (A,B,C)-discriminating fixture **and its within-buffer
   control** in `text_test.rs` (an `s`-animated `RoadLabel`) + full suite green.
4. **Comprehension gate (deferred → booked into `D`):** *"Why is the near-cull's `continue` placed BEFORE
   the far-cull's `cz` computation in `emit_text_into`, rather than after (or combined into one `if`)?"*
   (Answer key: placing it first lets a near-culled label skip the `cz` dot product too — the near-cull is
   cheaper to evaluate (`rendered_s` is already in hand; no `Vec3` math), so checking it first fail-fasts
   the far-cull's own cost as well, not just the rest of the per-label resolve chain; combining into one
   `if` would work but loses the individually-traceable "why" comment for each guard.) → `finish` →
   `implemented`. **Landed:** the `continue` in `emit_text_into` (before the `cz` block), 3 mirrored tests
   in `text_test.rs` (a new `far_spring` helper for custom `at`/`response_distance`, since the file's
   existing `spring()` hardcodes both) — 27 text tests green.

*(No DRY phase — one comparison per site, nothing to hoist.)*

### Requirements (near-cull) delta

- [x] A scenery object / text label whose **rendered** `s` has fallen more than `CULL_PAST_MARGIN_M` (10 m)
      behind the player is not emitted, even when it would otherwise project in front of the camera on a
      bend. (`billboard_is_culled_when_rendered_s_falls_more_than_the_buffer_behind_the_player`,
      `road_label_is_culled_when_rendered_s_falls_more_than_the_buffer_behind_the_player`.)
- [x] An object/label within the `CULL_PAST_MARGIN_M` grace distance behind the player still renders.
      (`billboard_within_the_past_buffer_still_renders`, `road_label_within_the_past_buffer_still_renders`.)
- [x] Every object/label in a config with no `s`-animation/shape (`margin = 0`), and every object still
      ahead of the player (or within the buffer behind it), renders byte-identically. (Full pre-existing
      suite green — 261 tests total; the two Control-1-ahead tests added for the `.filter_map` refactor
      itself.)
- [x] The cull reads the animation/shape-resolved `rendered_s`, **never** the authored `obj.s`/`label.s`.
      (Both fixtures use anchors that would be dropped/kept differently than their rendered position —
      confirmed by the (B) admission-vs-(A) cull split in each cull test.)
- [x] No new per-frame allocation or computation beyond a stack comparison (reuses the already-resolved
      rendered `s`); the near-cull adds `O(1)` per object/label already visited by the existing loop, no
      new complexity class — and is a fail-FAST for dropped candidates, not merely neutral (see
      *Performance* above, post-implementation `/big-o-analysis` note).

### Non-goals (near-cull) delta

- **A "rearview" / keep-visible-after-passed opt-out.** The design treats every passed object as gone. If a
  future scene wants an element to persist after the player passes it, that needs an explicit per-object
  flag — a separate RFC, not this one (OQ-N1's sub-question, confirmed closed 2026-07-10: no opt-out).
- **Re-tuning the `s`-window pre-filter or its `max_s_displacement` margin.** Untouched; the near-cull is a
  downstream rendered-position guard, exactly as the far-cull is.

### Open Questions (near-cull — these gate THIS amendment's `accepted`, T3)

**✅ OQ = ∅ as of 2026-07-10 — all 3 answered by Tiger.** The T3 guard (`OQ = None`) is now satisfied; per
the T3 refuse-rule, firing `accepted` (and beginning implementation) still needs Tiger's **explicit**
`approve` — resolving the OQs is not itself the approval. Recorded here for the trace, resolutions repeated
inline below each OQ.

- **OQ-N1 — confirm "past = gone" even for a still-visible object on a bend. ✅ ANSWERED (Tiger, 2026-07-10):
  yes — the `CULL_PAST_MARGIN_M = 10.0` grace buffer (Decision section above) is the adopted mechanism and
  is accepted AS SUFFICIENT: no fade/tolerance layer for the far-behind-but-still-visible case, and no
  rearview keep-visible opt-out (stays a Non-goal, unchanged).** Recorded for the trace: static &
  straight-road cases were already handled by the pre-filter + `CULL_MIN_CZ`; the buffer changes **when**
  the cull fires (a card drifting only a few metres behind gets a 10 m grace window instead of popping the
  instant it crosses `s = position`), not **whether** it can remove a still-on-screen card — on a hairpin,
  an object more than 10 m behind can still be mid-screen (the reproduced `cz=24.94` case, 30 m behind) and
  the near-cull removes it anyway. Tiger's call: that residual is accepted, not a defect to chase further.
- **OQ-N2 — threshold: `rendered_s < self.position` vs `rendered_s < w_lo` (= `position + NEAR_PLANE`).
  ✅ ANSWERED (Tiger, 2026-07-10): proceed with the simpler/more efficient — `self.position`.** Efficiency
  is a genuine wash, checked rather than assumed: `w_lo` (`visible_window()`) and `self.position` (a plain
  struct field) are BOTH already in scope at each emit site, and either anchor hoists to one subtraction
  per frame, not per object — no cost difference. Simplicity decides, and there's a concrete reason beyond
  "matches the literal request": since `w_lo = self.position + NEAR_PLANE`, anchoring to `w_lo` would
  **silently shrink the authored buffer by `NEAR_PLANE`** — `CULL_PAST_MARGIN_M = 10.0` would deliver only
  9.75 m of real grace, an off-by-`NEAR_PLANE` surprise nobody reading `10.0` would expect. Anchoring to
  `self.position` gives exactly the authored 10 m, no hidden coupling to an unrelated constant. (The
  Decision section above already used `self.position` — this closes the choice, no pseudocode change
  needed.)
- **OQ-N3 — does "past" stay past under reverse, or is it re-evaluated every frame? ✅ ANSWERED
  (Tiger, 2026-07-10): re-evaluation every frame — stateless.** `self.position` is not
  monotonic: `packages/scroll-ride/src/ride.ts`'s `rideSpeedStep` has a documented reverse gesture ("keep
  scrolling up past the stop to go backward"), and the studio's `Preview.tsx` timeline scrubber
  (`pendingSeekMeters`) jumps `position` either direction for authoring/preview. As specified
  (`rendered_s < self.position - CULL_PAST_MARGIN_M`, recomputed every frame — **stateless**), an object
  that was culled reappears automatically the moment `position` drops back within the buffer of its
  `rendered_s`. The alternative is
  **sticky** — once passed, gone for good, even under reverse — which reads closer to OQ-N1's "linear
  story" framing taken literally. **Recommendation: stateless**, for four reasons: (1) **determinism**
  (Core Principle 3 / PRINCIPLES §11) — a pure fn of `(track, player state, object config)`; sticky needs
  new mutable per-object "seen" state, a materially bigger design than this amendment; (2) the studio's
  scrub-preview needs the drawn frame to match the actual position, not a history-dependent "stays gone"
  state, or WYSIWYG authoring breaks; (3) **existing precedent in this exact codebase already answers this
  the stateless way** — `dynamic-speed-limit`'s `stopStep` "served" flag (a forced-stop's one-shot marker)
  is explicitly documented `// cleared on reverse` (`ride.ts:257`); (4) **no complexity payoff from
  statefulness** — a cached "seen" flag reads `O(1)`, same order as recomputing the comparison fresh, so
  caching buys zero asymptotic speed-up while costing `O(P)` new memory (see *Performance* above). If
  sticky is actually wanted, it is out of scope for this 2-phase amendment — a separate RFC (state, and its
  reset semantics, would need their own design).

---

## References

| Topic | File / URL |
|-------|-----------|
| Culling & LOD as one-dimensional, data-side interval tests; the blast-radius RFC hook | `ENGINE_FOUNDATIONS.md §15` (Real-Time Rendering 4e §19.2-19.9, pp. 830-858) |
| Perspective divide; `cz` culled only on the near side; no upper bound today | `ENGINE_FOUNDATIONS.md §2`; `packages/wasm-engine/src/camera.rs:97-112` |
| Sprites/billboards as axial billboards on the road frame | `ENGINE_FOUNDATIONS.md §13` |
| The current M1-M5 catalogue; "no CPU lateral/vertical frustum cull" gap | `.claude/tasks/culling-strategy.md` |
| Road's arc-length content window (M4); field inner edge shares it | `packages/wasm-engine/src/engine.rs:482-501` (`visible_window`) |
| Field's own camera-relative outward clip (the one consumer already correct) | `packages/wasm-engine/src/geometry.rs:165-184` (`clip_lambda`) |
| Scenery emit + the `s`-window pre-filter + the margin-widening comment this RFC completes | `packages/wasm-engine/src/engine.rs:1097-1268` (`emit_scenery_into`) |
| Text emit + its `s`-window pre-filter | `packages/wasm-engine/src/engine.rs:1414-1468` (`emit_text_into`) |
| `cz` (not Euclidean) as the deliberate distance metric; the large-lateral-on-a-bend disagreement | `.claude/tasks/roadside-objects.md` contract guarantee 6, §5 |
| Distance-fade LOD as a separate, unowned future concern | `.claude/tasks/roadside-objects.md` §6 |
| The near-edge precedent for why a global `project()` edit is hazardous | `memory/feedback_merge_quad_cull_flash.md`, `memory/feedback_global_projection_change_breaks_inverse_roundtrips.md` |
| Reproduce-before-asserting discipline (applied to this RFC's own repro numbers) | `memory/feedback_verify_review_finding_before_fixing.md` |
| Text now road-only anchored (no camera-anchored exception to carve out) | `packages/wasm-engine/src/contract.rs:825-826` |
| **(near-cull)** The rendered (animation + shape) `s` the near-cull reuses — scenery / text | `packages/wasm-engine/src/engine.rs:1153` / `:1450` (`resolve_prop` / `resolve_text_prop`, `PropKind::S`); shape via `resolve_shape_t` `:1149` |
| **(near-cull)** The `s`-window pre-filter that already drops static-behind objects (why the discriminating test needs an *animated* object) | `packages/wasm-engine/src/engine.rs:1127-1128` (scenery), `:1441` (text) |
| **(near-cull)** Geometry reproduced: behind-in-`s`, positive `cz` on the κ=0.05 bend (`object_s=50, lateral=+45, player=80 → cz=24.94`; straight control `cz=−20`) | scratch probe via `tests/scenery_test.rs::static_object_cz`, reverted 2026-07-10 |
| **(near-cull)** `CULL_PAST_MARGIN_M` — the 10 m grace buffer before the near-cull fires (Tiger, 2026-07-10) | new constant, `packages/wasm-engine/src/consts.rs`, beside `CULL_MIN_CZ`/`CULL_MAX_CZ`/`NEAR_PLANE` |
| **(near-cull)** Precedent for stateless-under-reverse (grounds OQ-N3's recommendation) | `packages/scroll-ride/src/ride.ts:257` (`stopStep`'s "served" flag, `// cleared on reverse`) |
