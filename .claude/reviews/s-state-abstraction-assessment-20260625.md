# Assessment — How `wasm-engine` + `engine-binding` store & use `s` (arc-length), and whether to abstract it into a contract for better extensions

| | |
|---|---|
| **Written** | 2026-06-25 |
| **Synced** | 2026-06-29 — re-verified against current HEAD; state model updated (see changelog) |
| **Scope** | `packages/wasm-engine/` (Rust core) + `packages/engine-binding/` (TS GL passes) + the de-facto host `apps/studio/` |
| **Baseline** | branch `rfc-hills-settle`, HEAD `0785c14` (was `b4e0700` at first writing) |
| **Method** | direct read of all core files + an 8-agent workflow (4 coverage / 3 adversarial verify / 1 design critic), every load-bearing claim reproduced against `file:line`; 2026-06-29 sync re-pinned every citation against current code. |
| **Kind** | architecture assessment (analysis + recommendation), not a fix-diff. |

---

## 🔄 Sync changelog (2026-06-29) — what changed since first writing

Five commits landed (`232fa73` → `0785c14`). Two touch this assessment's core thesis; **the rest leave the recommendations intact**. A separate `whole-project-principled-claude-20260629.md` review found the new code architecturally **SOUND (0 BLOCKING)**.

1. **⚠️ Invariant 1 is now *actually* broken — exactly as this doc predicted, but via animation, not branching.** `9f13c70` + `232fa73` (scenery animation v1.2–1.4: springs, idle-oscillation, 3-axis rotation, `s`-travel) added a **`time: f32` clock** (`engine.rs:41`) **and** a **mutable, history-dependent animation arm-store** `scenery_triggers: Vec<PropTriggers>` (`engine.rs:106`). So the dynamic state is no longer `position` alone — it is **`(position, time, scenery_triggers)`**. The original ⚠️ box warned a future feature would falsify "everything but `position` is immutable"; it has. The fix is the same: **write the contract to the *durable* invariant** (§5.A).
2. **The `s` primitive split in two (perf).** `669244e` (`emit-hotpath-bounds`) added a **monotone cursor** path — `cursor_advance` (`geometry.rs:132`, an incremental `partition_point`) + the shared `sample_between` lerp (`geometry.rs:96`) — for the near→far road/field emit walk, beside the random-access `sample(s)` (`engine.rs:1192`, now also delegating to `sample_between`). One interpolation home, two access modes (§2.1).
3. **Tuning only (no architectural effect):** `LANE_WIDTH` 4.0 → **3.25** (`consts.rs:21`, GLSL twin `road.frag.glsl` updated in lockstep), `CAMERA_HEIGHT` → 2.0.
4. **Nothing was abstracted.** No `frame_view`/`FrameContext`, no `engine-construction.v*.md` — **all four proposals (A–D) remain un-built**, and the **stale "three programs" comments still stand** (`road.ts:9/11`, `field.ts:10/12`, `scenary.ts:11/13`). The envelope-debt note now appears in **five** contracts (field §7, objects, text, lanes, branching), each "flagged, not done."
5. **New test invariants to preserve:** `tests/cursor_test.rs` (the cursor equals binary-search `sample`) and `tests/spring_test.rs` (the spring closed-form FACT pins).

> **Net:** the recommendations are unchanged and **A is now more urgent** — the dynamic-state surface it must document grew (`time` + the arm-store), and the envelope debt is in five places.

---

## Verdict (read this first)

The engine's runtime state is **still remarkably small**, but it is **no longer a single scalar**. The dynamic state is now **`(position, time, scenery_triggers)`**: `position: f32` (the player's arc-length `s`, `engine.rs:34`), `time: f32` (a wall-clock animation clock, `engine.rs:41`), and `scenery_triggers` (a per-object spring arm-store, `engine.rs:106`). `s` is consumed through `sample(s)` (`engine.rs:1192`, random access) plus a monotone `cursor_advance`/`sample_between` walk (`geometry.rs:132/96`) in the emit hot path, and `visible_window(position)` (`engine.rs:434`). Every per-frame emit still re-derives the same `(player, cam, window)` prelude.

**Yes, abstract it — but *sharpen* the scalar-`s` seam, do not *generalize* it.** The team's roadmap proves the strategy: `engine-branching.v1` will *collapse* a fork back into **one monotonic scalar-`s` table** so `sample`/`visible_window`/`emit_into` stay byte-untouched; and the animation that just landed kept the geometry single-valued, adding a **separate** small time/arm-store rather than making `s` polymorphic. The abstraction that helps extensions is a **crisper, documented, zero-cost seam**, never a flexible/polymorphic one (a `ScenePass` trait or a multi-curve `sample` would put indirection on the per-quad hot path for *zero* frame-time payoff — the Core Principle 1 anti-pattern).

Three things to do, in priority order:

1. **Write the contract that was already flagged as debt** (`engine-construction.v*.md`) — the literal "into contract" ask — **to the *durable* invariant** (see the ⚠️ below). It must now also codify `time` + the animation arm-store + the two `s`-access modes.
2. **Extract a per-frame `frame_view()` query** (the minimal form of "FrameContext") — it kills a real 5-site duplication that exists *now* and makes the must-agree coupling unspoofable.
3. **Do *not* extract a `Track` struct yet, and *never* a `ScenePass` trait** — both were tested and fail on this codebase's own rules.

> ⚠️ **The fact that reframes everything — now confirmed, not predicted.** When first written this doc warned: *"everything but `position` is immutable" is about to be false.* It now **is** false. Animation added `time` (`engine.rs:41`) and a **mutable, history-dependent** arm-store (`scenery_triggers`, `engine.rs:106`, armed by `update`, **reconciled by `seek`** at `engine.rs:353`); branching will later add `active` and re-derive `self.samples`. A contract that freezes "samples immutable / position-only" ships a *lying document*. The durable invariant to codify is: **dynamic state = `(position, time, animation arm-store, +active)`; the *source* tables (samples, fields, scenery, text) are immutable from construction; every per-frame output is a *deterministic* function of that dynamic state** (Core Principle 13 still holds — no randomness, no iteration-order dependence; it is simply a small stateful sim now, not a pure function of `position`).

---

## 1. The state model — what stores `s`, and what actually changes

### 1.1 Dynamic vs. immutable (current)

```
Engine (engine.rs:30-137)
├─ DYNAMIC (mutated after construction)
│   ├─ position : f32            ← player's s. update() += v·dt (:334) · seek().clamp (:352)        ── sim
│   ├─ time     : f32            ← animation clock. update() += dt AFTER pause guard (:335),         ── sim (NEW)
│   │                              velocity-INDEPENDENT; seek() does NOT touch it (:352)
│   ├─ scenery_triggers : Vec<PropTriggers>  ← "the ONE runtime animation state" (:106): per-object  ── sim (NEW)
│   │                              spring arm-slots; armed by update, RECONCILED by seek (:353). History-dependent.
│   ├─ aspect   : f32            ← per-frame viewport input; set_aspect (:328); alters ndc_x each frame
│   ├─ velocity : f32            ← set_velocity — gates how position evolves
│   └─ paused   : bool           ← set_paused   — gates whether position/time evolve
│
└─ IMMUTABLE (precomputed once at construction — from_parts engine.rs:606 / set_scenery)
    ├─ samples       : Vec<TrackPoint>   ← the s-indexed spatial table (THE curve)   ⚠️ re-derived by select_arm (branching, future)
    ├─ field_spans / scenery / text      ← s-placed content (validated + s-sorted)
    ├─ scenery_sprite_index : Vec<u32>   ← O(1) sprite-id → palette join (perf 669244e §②, :116)   (NEW)
    ├─ max_s_displacement : f32          ← widens the scenery cull for s-animated objects (:111)     (NEW)
    └─ max_*_floats / *_vbuf / *_ranges  ← the zero-copy upload machinery, sized once
```

Honest scoping (verified): `position` is the sim variable; **`time` is a second sim input** (it advances even at `velocity == 0`, which is what lets a time-driven spring finish at a standstill — `engine.rs:35-38`); `aspect` is a per-frame *viewport* input that changes emitted `ndc_x` (`camera.rs:111`, via `camera_at` `engine.rs:593`). A precise contract says **`(position, time, scenery_triggers, aspect)` feed the per-frame emit; `(position, time, scenery_triggers)` is the simulation state.**

### 1.2 The construction pipeline (`from_parts`, `engine.rs:606`)

`decode → validate-lanes → split-segments → integrate_track → assign widths/styles → validate fields/scenery/text → from_samples (size zero-copy stores) → set_scenery / set_text`. Atomic + fail-loud: any error throws a short stable code before any engine exists. `decode.rs` is the hand-rolled inverse of `contract.rs` and **`EngineConfig::decode` (`decode.rs:495-513`) is already an executable "envelope"** — a 6-line body, one line per member, where the choice of helper (`req_*`/`opt_*`/`decode_each`) *is* the req/opt/default policy. The member set is unchanged (`polyline, elevation, fields, lane_spans, scenery, text` — `contract.rs:118`); the animation/spring/oscillation growth is all **nested under `scenery`** (`SceneryConfig → SceneryObject → SceneryAnimation/SceneryOscillation`, `contract.rs:200-340`).

---

## 2. How `s` is used — the primitives, two rulers

### 2.1 The `s` resolvers (now: one lerp home, two access modes)

- **`sample(s) → TrackPoint`** (`engine.rs:1192`): `partition_point` on `arc_length` for the bracketing pair, then delegates the interpolation to the shared `sample_between` (`geometry.rs:96`). **Random access** — used by scenery/text/`seek`/`horizon_ndc_y` at arbitrary `s`.
- **The monotone cursor walk** (`669244e`): the road/field emit no longer calls `sample()` per corner. It carries a forward **cursor** (`cursor_advance`, `geometry.rs:132` — an incremental `partition_point` that only ever moves forward as the strip walks near→far) and calls `sample_between` directly — O(1) amortized per corner instead of O(log n). Both access modes reach the **same `sample_between` lerp selector** (one interpolation home — the DRY/abstraction-barrier the whole-project review praised, §4 there).
- **`visible_window(position) → Option<(w_lo, w_hi, start, end)>`** (`engine.rs:434`): `w_lo = position + NEAR_PLANE`, `w_hi = w_lo + VIEW_DISTANCE` clamped to track end; `start/end` are `partition_point` **indices** into `samples`. `None` once the player is past the track end.

This split *reinforces* the "keep `samples` + its walk in one struct" conclusion (§5.C): the cursor is a transient per-frame local threaded through the emit, not engine state.

### 2.2 The two rulers (a contract MUST state both)

| Ruler | Field | Role | Evidence |
|---|---|---|---|
| **Horizontal** | `arc_length` | the **lookup KEY** — *every* `partition_point` (sample, visible_window, cursor_advance, `max_window_quads`, `span_strip_range`) | `engine.rs:1192,434`; `geometry.rs:40,84,132` |
| **Slant** | `surface_length` | a **PAYLOAD ruler** for the dash phase + field/scenery UV — *never* an index | `engine.rs:451` (dash); `geometry.rs` (`emit_field_trapezoid` UV) |

The dash and field tiles are spaced in **surface_length** and anchored on the *player's* surface_length (`dash_anchor`/`field_tile_anchor`, `geometry.rs:21-31`) so a climb doesn't foreshorten stripes. (`track.rs` is **unchanged** since first writing — all its citations below stay valid.)

### 2.3 The interpolation table (the precise, load-bearing clause)

Interpolation now lives in **`sample_between` (`geometry.rs:96`)** — `sample()` and the cursor both call it. The field-by-field rules are unchanged (verified `track.rs:64-80` for the fields; `geometry.rs:96` for the lerp):

- **Lerped by the arc-length fraction `t`** = { `center.{x,y,z}`, `heading`, `surface_length` (*exact* — genuinely linear in `s` within a segment), `half_width` (*approximate* — it lerps between two samples that already bake a construction-time C¹ smoothstep, sub-`ds` error) }. `t` itself is an **arc-length** fraction.
- **Lower-bracket, NEVER lerped** = { `curvature`, `divider_pattern`, `divider_color`, `dash_on`, `dash_gap` } — five discrete fields, not "divider style" as one thing.
- This discrete read is **sound only because a vertex is planted at every span boundary** (`lane_breakpoints`, `track.rs:387`) so no boundary lies strictly between brackets. State that precondition or the rule is unsound.

---

## 3. How the (FOUR, not three) GL sub-programs work together

> **§21 stale-comment finding (STILL OPEN as of 2026-06-29):** `road.ts:9/11`, `field.ts:10/12`, `scenary.ts:11/13` still say *"the three programs … all three share the SAME depthNdc."* There are **four** (road, field, scenery, text; `text.ts:13` correctly omits the count). Fix on next touch — or adopt the count-free phrasing the contract should use: *"N parallel programs share the `depthNdc` + `·scale` convention."* (`engine-text.v1.md`'s "Three contracts" is *correct* today — don't false-positive it.)

### 3.1 The per-frame orchestration (`SceneRenderer.render`, `webgl.ts:74`)

```
render(t):
  set_aspect(W/H)  →  update(dt)  →  clear ALL to ground colour + depth
  enable DEPTH_TEST, depthFunc LEQUAL                                         (one shared w=1 depth space)
  road.draw()                          ── always; opaque; writes depth        (FIRST)
  field?.draw()                        ── opaque ground; depth-tests vs road  (order-free per-pixel)
  scissor sky overpaint above horizon_ndc_y()                                 (colour-only; depth survives)
  scenery?.draw()                      ── billboards; BLEND, depthMask off, cz-sorted back-to-front
  text?.draw()                         ── glyphs; road group depth-tested, HUD group depth-test OFF
```

Each conditional pass is built **iff `engine.max_*_draw_bytes() > 0`** (`webgl.ts:57-71`) — the construction-time gate that mirrors "this config channel is present." No channel ⇒ no program ⇒ byte-identical baseline.

### 3.2 What the four programs SHARE (the real, zero-cost abstractions — already present)

- **The `[ndc_x, ndc_y, scale, …]` head**, where `scale = CAMERA_DEPTH / cz` is **dual-purpose**: the depth source (`depthNdc(scale)` in the vertex shader) **and** the fragment's `÷` divisor for perspective recovery under `w = 1` (Arch B). Confirmed across all four frags.
- **One depth formula, one source.** `depth_ndc` is Rust-owned (`consts.rs:110`) and replicated **byte-identically** into 4 GLSL copies, fed `u_scaleNear/u_scaleFar` from `engine.depth_bounds()`. A hand-maintained cross-language twin — the highest-risk un-contracted coupling (a drift is invisible to headless gates; cf. `feedback_glsl_cross_stage_uniform_precision`). The `LANE_WIDTH`/`DOUBLE_GAP` consts in `road.frag.glsl` are the same kind of twin (now 3.25, updated in lockstep with `consts.rs:21`).
- **The upload seam.** `zero_copy_pass!` (`macros.rs`) generates `max_*_draw_bytes` + `fill_*_and_view` (a `Float32Array` view over WASM memory, consumed before the next WASM call) — the GL store is sized once, `bufferSubData`'d per frame, never reallocated. **This is the template a new pass should slot into.**

### 3.3 What they do NOT share — the emit prelude duplication (the real defect at HEAD)

All five `s`-consuming sites independently recompute the prelude:

| Site | player | cam | window | `window == None` disposition |
|---|---|---|---|---|
| `emit_into` (`:451`) | ✓ | ✓ | ✓ | `return` (nothing) |
| `emit_field_into` (`:827`) | ✓ | ✓ | ✓ | `return` (after a config-empty guard first) |
| `emit_scenery_into` (`:936`) | ✓ | ✓ (lazy, after cull) | ✓ | `return` |
| `emit_text_into` (`:1108`) | — | ✓ (unconditional) | road group only | **HUD group still emits** (outside the window guard) |
| `horizon_ndc_y` (`:388`) | ✓ | ✓ | ✓ | `return 0.0` (a **sentinel**, not "nothing") |

The duplication is real **and** an *implicit must-agree contract* (road + field must share breakpoints for the watertight inner edge). Three different `None` dispositions ⇒ the gate is **irreducibly per-pass** — see §5.B. (Scenery's emit additionally reads `time` + `scenery_triggers` *inside* its body via the animated-value helper, `engine.rs:1079-1098` — that is pass-specific, not part of the shared prelude, so it does not change B's shape.)

---

## 4. The extension cost today (worked through `engine-branching.v1`)

Adding one content layer touches **~7 sites in lockstep**:

1. `contract.rs` — struct + `*Error` enum + pure validator.
2. `decode.rs` — one `impl T { fn decode }` (field-for-field codec twin) + **one** line in `EngineConfig::decode` (`:495`). (Cheap: every primitive helper already exists; `decode_each` covers any array member. The animation work proved this — v1.2–1.4 added `Driver`/`Preset`/`PropertyAnimation`/`Oscillation`/`Waveform` decoders by *reusing* the helper library, no new envelope line since they nest under `scenery`.)
3. `engine.rs` — a field + a `set_*` sizer + an `emit_*_into` + a `zero_copy_pass!` invocation (+ any runtime state, as animation added `time`/`scenery_triggers`).
4. `lib.rs` — re-export.
5. **GLSL** — a new program; **hand-copy `depthNdc`** verbatim (GLSL has no `#include`; the only guard is a comment + a hoped-for grep).
6. **TS** — a `Pass` class + `passes/index.ts` + `webgl.ts` orchestration (gate, draw-order, GL state).
7. **`apps/studio`** — `adapter.ts` `EngineConfig` member + the `max_*_draw_bytes` gate + an atlas setter + `errors.ts` codes + editor UI.

Plus a **rebuild tax** the host pays: all *construction* content is immutable, so any structural edit bumps `configKey`, **rebuilds the whole Engine + `seek`-restores position + remounts the `<canvas>`** because `SceneRenderer` has **no `dispose()`** (still the #1 deferred binding item). And the TS `EngineConfig` type is **not** the real envelope — the host injects a `fields`/`Side.Both` channel the type omits, straight through the untyped `JsValue` boundary.

Branching is the proof of the "sharpen" thesis: it adds **no** new GL program, texture, or draw call — the stub rides the existing road pass; the only change is the road buffer capacity and an O(L) `rederive_drivable`. The multi-valuedness is paid **at construction/select-time, never per frame** — the same cost-placement discipline animation followed (the spring closed-form is evaluated per object per frame, but as a *pure* `eval`, no per-frame allocation or integration; `spring.rs`).

---

## 5. Recommendation — sharpen, ranked

### A — Documented `engine-construction.v*.md` / `s`-state contract — **DO (rank 1), to the durable invariant**

The literal "into contract" ask, and **pre-flagged debt** in **five** contracts (field `§7`, objects, text, lanes, branching). Five contracts now each describe a member of one `EngineConfig`.

It must codify (each clause verified above):
- the **durable dynamic-state set** — `(position, time, scenery_triggers, +active)` — **not** "position only" (which animation already falsified). State that `seek` advances `position` *and reconciles the arm-store* but **not** `time`; that `update` advances both clocks + arms triggers; that output is a deterministic fn of that state.
- the **animation model** (now real, not hypothetical): distance-driver `drv = position − s`; time-driver `drv = time − τ_arm`; idle oscillation `f(time)`; the damped-spring closed-form lives **isolated** in `spring.rs` (`eval`/`eval_oscillation`, pure fns) — the "test behind a seam" exemplar.
- the **two `s`-access modes** — random `sample(s)` vs the monotone `cursor_advance`+`sample_between` emit walk — both via the one `sample_between` lerp home.
- the **two-ruler** model + the **exact interpolation table** (§2.2–2.3) — the part most likely to be mis-stated.
- the **`·scale` + `depthNdc` Rust↔GLSL mirror** (§3.2) — the highest-risk cross-language coupling.
- the **construction envelope** (the 6 `EngineConfig` members + per-member req/opt/default policy currently only encoded by decode-helper choice) and the **`s`-animation cull widening** (`max_s_displacement`, so a spring can move an object into view without being culled).
- the **two-tier JS surface**: *host/transport* `{new, track_length, seek, set_paused, set_velocity, position, time, free}` vs *binding/render* `{set_aspect, update, horizon_ndc_y, depth_bounds, max_*_draw_bytes, fill_*_and_view, *_draw_ranges}`; and the **construction-immutability invariant + its host cost** (rebuild + `seek`-restore + canvas remount; the missing `dispose`).

### B — A per-frame `frame_view()` query (minimal "FrameContext") — **DO (rank 2), the only fix for a defect that exists now**

```rust
/// The shared per-frame prelude. A pure CQS query of (position, aspect); None-window kept explicit.
fn frame_view(&self) -> (TrackPoint, Camera, Option<(f32, f32, usize, usize)>) {
    let player = self.sample(self.position);
    let cam = self.camera_at(&player);
    (player, cam, self.visible_window())   // window stays Option — callers branch as today
}
```

Reframed honestly — **B stands on correctness + readability, not speed**:
- **It is perf-NEUTRAL, not a win.** The five prelude sites are *five separate WASM-boundary calls* from the JS loop — `horizon_ndc_y()` then the four `fill_*_and_view` (each invoking one `emit_*_into`). A `frame_view()` called *inside* each entry point packages the three sub-calls; it does **not** dedup across the five, so the prelude is still computed **5× per frame**. Reaching 1× would need a `self`-side cached frame view (new mutable state — and the memoized-derived-state trap `feedback_per_frame_dev_assert_recompute` warns against) or a single emit-all entry point (a bigger restructure). And it doesn't matter: prior traces (p50 ≈ 0.39 ms, ~86 % idle) make any saving negligible — don't lean on perf in either direction (`feedback_measure_full_impl_not_probe`).
- **It does ripple into signatures** — threading the prelude into each `emit_*_into` touches the `zero_copy_pass!` refill arm. Surface that cost, don't call it free.
- **Not "removes the branch"** — `window` **must** stay `Option` and each pass keeps its own `None` branch (the **text HUD draws past track-end outside the window guard**; `horizon` returns the `0.0` sentinel). A naive "compute once, early-return on None" would silently kill the windshield HUD — a Core Principle 2 trap.
- Pass-specific `dash_anchor`/`tile_anchor` (and scenery's `time`/trigger reads) stay in-pass.
- **Its real value is making the must-agree coupling unspoofable** (road + field sharing identical breakpoints by construction, not by convention) and removing the duplicated *code*.
- The CQS *query* form captures that without threading a new struct type through every signature.

### C — A `Track` struct owning `samples` + the `s`-queries — **DEFER (rank 3); refuted as pitched**

Tested and it does **not** cleanly separate. Two horns, both costly:
- **(a)** `Track` owns `samples` + pure queries, emit stays in `Engine`: but `visible_window` returns **indices** into `samples`, and `emit_into`/`emit_field_span`/`horizon_ndc_y` do **raw indexed access** — *and now the cursor walks `samples` too*. `Track` would have to leak `pub(crate) fn samples(&self) -> &[TrackPoint]` ⇒ the `a.b().c().d()` chain **Core Principle 4 (Hide the representation, BLOCKING)** forbids.
- **(b)** `Track` also owns the emit: then it absorbs `Camera`, the cursor, the field/scenery/text bodies, and — via `horizon → camera_at → self.aspect` — **viewport state**, becoming a God-object that defeats its own goal and trips `feedback_whole_impl_one_file`.

Branching does **not** need it (plain `Vec<TrackPoint>` fields + `rederive_drivable` + a re-slicing stub). Re-open at the **N-way** fork — the N+1 site where multiple resident tables genuinely exist (`feedback_dry_worth_scales_with_site_count`).

### D — A `ScenePass` trait unifying the emit bodies — **REJECT (rank 4), now even more so**

Hot-path dynamic dispatch = the Core Principle 1 anti-pattern, and the passes are **less** substitutable than ever: road stride **12** vs field/scenery/text **5**; ranges `u32` (field) / `f32` (text) / absent (road, scenery); each has distinct GL state; and **scenery's emit has diverged hard** — springs, idle-oscillation, 3-axis rotation, multi-cell sprites, `s`-travel (v1.2–1.4) that the others have nothing analogous to. The genuinely shared seams (`push_quad!`, `projects!`, the `·scale` vert closure, `zero_copy_pass!`, and now `sample_between`) are **already** abstracted at zero cost.

### Generalize vs. sharpen — the acid test (re-confirmed)

The reserved roadmap is all additive over the scalar-`s` seam: **N-way fork** = more resident arm tables + a wider index; **merge** = a second concatenation rule still yielding one monotonic table; **per-arm decoration** = per-arm spans indexed by the arm's own `arc_length`; the **steerable `(s, lateral)`** payoff = a *second scalar* in the frame, not multi-valued `s`. **Animation just demonstrated the pattern**: a whole new behaviour (springs/oscillation) landed as a **separate `(time, arm-store)` channel** beside the untouched single-valued geometry — sharpen, not generalize. The only genuine breaker of scalar monotonicity is **loops / a free-roam road network** — a `road-branching.md` Non-goal that pays graph complexity for zero hot-path gain.

---

## Appendix — provenance & coverage

- **Method.** Orchestrator read all core files directly. A workflow ran 4 coverage agents (`decode`, `glsl`, `studio`, `tests`), 3 adversarial verifiers (FrameContext-None, Track-privacy, s-contract-rulers), and 1 design critic — each fed the thesis to *attack*, not re-derive. ~648k subagent tokens. The 2026-06-29 sync re-pinned every citation against current HEAD `0785c14` and folded in the `time`/cursor/animation reality.
- **Invariants any abstraction must preserve** (confirmed present in `tests/`): `fill_vertex_buffer_is_byte_identical_to_vertex_buffer`, `dense_track_view_is_stable_and_fits_the_store`, `dense_track_field_view_fits_the_field_store`, `fill_scenery_buffer_…_fits_the_store` (zero-copy sizing — never overflow the `unsafe` view), `no_text_declared_emits_a_byte_identical_baseline` / `rotation_zero_emit_is_byte_identical…` / `zero_slope_rate_is_byte_identical…` (additive baselines), `depth_ndc_walks_monotonically…`, `seek_clamps_to_track_bounds`, `straight_window_emits_a_single_quad` / `arc_window_is_not_merged` (the merge), `camera_label_anchor_lands_at_its_ndc_position…` (the aspect-sensitive inverse-projection round-trip), **plus (new) `tests/cursor_test.rs`** (the cursor walk equals random-access `sample`) and **`tests/spring_test.rs`** (the spring closed-form FACT pins). B and C must preserve every one; B's `frame_view` is byte-safe against them precisely because `sample`/`camera_at`/`visible_window` remain pure functions of `(position, aspect)`.
- **Cross-check.** The independent `whole-project-principled-claude-20260629.md` review rated the new code (`669244e`) architecturally **SOUND (0 BLOCKING · 0 ADVISORY)** — the cursor + sprite-index + id-bucket are clean; the lone watch-item is a name unification (`advance`/`materialize`). Consistent with this assessment's "sharpen worked" reading.
- **Actionable side-finding (independent of the abstraction decision):** the §21 stale "three programs" comments at `road.ts:9/11`, `field.ts:10/12`, `scenary.ts:11/13` — **still open**.
