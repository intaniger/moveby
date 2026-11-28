# Task: Adjustable Dash Length (decouple gap from dash)

<!--
  RFC LIFECYCLE — a guarded finite automaton M = (Q, Σ, δ, q₀, F). Formal model + binding rules
  in CLAUDE.md § "SDLC & RFC Lifecycle" (δ is partial: an undefined (state, event) pair is a REFUSAL).
  States (8):  proposed → answered → accepted → in-progress:N → verified:N → implemented → in-review → approved
-->

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). RFC lifecycle FSM: CLAUDE.md § "SDLC & RFC Lifecycle". -->

## Summary

The centre-line dash is hard-wired to a symmetric **3 m on / 3 m off** pattern. We want the gap
length to be set independently of the dash length — concretely **3 m on / 9 m off**. The current
shader expresses the pattern with a parity trick (`1 − mod(floor(s/PERIOD), 2)`) that *structurally
assumes on-length == gap-length*, so it cannot represent an asymmetric pattern. The decided fix
replaces it with a full-period-modulo scheme and two independent compile-time constants
(`DASH_ON_LENGTH`, `DASH_GAP_LENGTH`), updates the Rust per-frame **dash anchor** to subtract whole
*full* periods (now 12 m, not 6), and retires the now-dead `RUMBLE_LENGTH`. Tradeoff accepted: the
dash period stays a **compile-time** constant pair, duplicated across Rust and GLSL and kept in sync
by comment (no runtime uniform) — same coupling discipline as today.

---

## Context

The dashed centre stripe is computed entirely in the **fragment shader** from a perspective-correct,
anchor-relative arc-length `s`. The Rust side bakes nothing about the dash except the *anchor* it
subtracts for `mediump` precision.

**Today's pattern (symmetric 3/3):**

```
world arc-length s →
  0     3     6     9    12    15    18   (metres)
  |#####|.....|#####|.....|#####|.....|
   ON    off   ON    off   ON    off
  └─ DASH_PERIOD = 3 ─┘
  └──── full period = 2·DASH_PERIOD = 6 ────┘
```

The shader (`packages/engine-binding/src/webgl.ts:78`):
```glsl
const float DASH_PERIOD = 3.0;            // webgl.ts:59
float dashOn = 1.0 - mod(floor(s / DASH_PERIOD), 2.0);   // even chunk = ON, odd = off
```
This works *only because* on-length equals gap-length: every `DASH_PERIOD` chunk is wholly on or
wholly off, alternating by parity. There is no knob for "on for 3, off for 9".

The Rust anchor (`packages/wasm-engine/src/lib.rs:199-200`):
```rust
let dash_period = RUMBLE_LENGTH as f32 * SEGMENT_LENGTH;          // 6 × 0.5 = 3.0
let dash_anchor = (self.position / (2.0 * dash_period)).floor() * (2.0 * dash_period);  // ×6
```
The anchor must be a whole multiple of the **full** period so that `mod(s − anchor, period)` equals
`mod(s, period)` — i.e. subtracting the anchor must not slide the pattern. Today the full period is
`2·dash_period = 6`, so the anchor steps in 6 m.

`RUMBLE_LENGTH` (`consts.rs:13`, value 6) is a vestige of the old per-strip baked-flag approach
("how many consecutive strips share the same dashed value before flipping"). Post-merge it is read
**only** at `lib.rs:199` to compute `dash_period`; the comment now lies (there are no per-strip
flags). grep confirms: the const definition, the `use` import, and that one use site are its only
occurrences.

**Desired pattern (asymmetric 3/9):**

```
world arc-length s →
  0     3              12    15             24   (metres)
  |#####|..............|#####|..............|
   ON    gap (9 m)      ON    gap (9 m)
  └ on=3 ┘
  └──────── full period = on + gap = 12 ────────┘
```

---

## Decision

Replace the symmetric parity trick with a **full-period-modulo** dash: introduce two independent
**compile-time** constants `DASH_ON_LENGTH = 3.0` and `DASH_GAP_LENGTH = 9.0` (full period =
`DASH_ON_LENGTH + DASH_GAP_LENGTH = 12.0`). The fragment shader becomes branchless
`dashOn = 1.0 − step(DASH_ON_LENGTH, mod(s, FULL_PERIOD))`. The Rust dash anchor subtracts whole
*full* periods (`floor(pos / FULL_PERIOD) · FULL_PERIOD`, now 12 m) to preserve the phase. Remove the
dead `RUMBLE_LENGTH`. The dash length stays compile-time (no runtime uniform); the Rust↔GLSL value
duplication remains comment-synced, exactly as the existing `DASH_PERIOD` pair is today.

---

## Architecture / Design

### Why the parity trick can't be reused

`1 − mod(floor(s/P), 2)` partitions the line into equal `P`-wide chunks and turns alternating chunks
on/off. The on-region and off-region are therefore **always the same width** (`P`). Asymmetry needs
two lengths, which the single `P` cannot encode. We must mod by the *full* period and compare against
the *on* length within it.

### Option A — full-period modulo + `step` (CHOSEN)

```glsl
const float DASH_ON_LENGTH  = 3.0;
const float DASH_GAP_LENGTH = 9.0;
const float DASH_PERIOD     = DASH_ON_LENGTH + DASH_GAP_LENGTH;   // 12.0
// phase ∈ [0, 12);  ON when phase < 3.
float dashOn = 1.0 - step(DASH_ON_LENGTH, mod(s, DASH_PERIOD));
```
`step(edge, x)` = 0 when `x < edge`, 1 when `x ≥ edge`; `1 − step` is 1 on the dash, 0 in the gap —
branchless, matching the project's no-`if`-in-GLSL rule. `mod(s, 12)` is exact for the visible window
(`s ≥ 0` always — see Constraints), so no negative-`mod` edge case.

- **Pro:** directly parameterised by two independent lengths; same instruction class (`mod`/`step`)
  as today, no warp divergence.
- **Con:** introduces a multi-constant relationship the GLSL must keep consistent with Rust — already
  true today for the single value, not a new *kind* of coupling.

### Option B — runtime uniform (`u_dashOn`, `u_dashGap`) — REJECTED for now

Pass the two lengths as `uniform float`s set from JS. Lets the pattern change without a recompile.
Rejected: nothing in the request needs runtime mutation ("i.e. length=3 and none=9" is two fixed
values), and a uniform adds a per-frame upload + a JS-side source of truth for a value that never
changes — against the minimal-footprint ethos. Listed as a Non-goal; revisit only if a real
"change the dash live" requirement appears.

### Test seam (Principle 1)

The property that actually **changes** is the **anchor invariant**: the full period moves 6 → 12, and
correctness hinges on `dash_anchor(pos)` being an exact multiple of the full period (otherwise the
pattern slides as the player drives). That is pure, deterministic Rust math → put it behind a pure fn
and cover it with `cargo test`:

```rust
/// Largest whole number of FULL dash periods at or below `pos`.
fn dash_anchor(pos: f32) -> f32 {
    (pos / DASH_FULL_PERIOD).floor() * DASH_FULL_PERIOD
}
```

The cargo gate asserts the **invariant**, not the rendered output:
- `dash_anchor(pos)` is an exact multiple of `DASH_FULL_PERIOD` for a spread of `pos`;
- phase-preservation: `mod(s − dash_anchor(pos), FULL) == mod(s, FULL)` (to f32 tolerance) for
  sampled `(s, pos)` with `pos ≤ s`.

**Honesty note:** this gate verifies the *anchor*, the genuinely risky and Rust-testable part. The
dash *formula* lives in GLSL and stays guarded only by the sync comment, as today — a Rust `dash_on`
mirror would be a parallel implementation, not the shipped shader, so the rendered dash is **not**
claimed as test-covered. (Optionally add a Rust `dash_on(s)` mirror as documentation of intent, but
do not let the test gate's wording imply it verifies the GLSL.)

---

## Implementation Plan

> **One phase.** The shader change and the anchor change are **coupled** and must ship together: a
> new shader (full period 12) with the *old* 6 m anchor breaks — `mod(s − 6, 12) ≠ mod(s, 12)` when
> `pos ∈ [6, 12)`, so the pattern jumps 6 m each time the player crosses a 6 m boundary. (The reverse,
> new 12 m anchor + old shader, happens to stay correct because 12 is a multiple of 6 — but that is
> not the end state.) The whole change is ~6 lines + one test, well within line-by-line traceability.

### Phase 1 — Asymmetric dash (constants + anchor + shader + test)

1. `consts.rs`: add `pub const DASH_ON_LENGTH: f32 = 3.0;` and `pub const DASH_GAP_LENGTH: f32 = 9.0;`
   and `pub const DASH_FULL_PERIOD: f32 = DASH_ON_LENGTH + DASH_GAP_LENGTH;` (or compute the sum at
   the use site). **Remove** `RUMBLE_LENGTH` and its `use` import.
2. `lib.rs`: extract `fn dash_anchor(pos: f32) -> f32` (above); replace the inline
   `dash_period`/`dash_anchor` lines with a call to it. Update the stale `≈ 50 m` window comment at
   `lib.rs:196` (the window is ~134 m at `VIEW_DISTANCE = 128` today, ~140 m with full period 12) and
   note the precision envelope is essentially unchanged (~0.14 m granularity at the far, sub-pixel
   end), so the 6 → 12 enlargement is a non-issue.
3. `webgl.ts`: replace `DASH_PERIOD = 3.0` + the parity `dashOn` line with the Option-A constants and
   `1.0 − step(DASH_ON_LENGTH, mod(s, DASH_PERIOD))`; rewrite the sync comment to point at the new
   Rust constants and the on/gap split.
4. **Test gate (objective):** a new `cargo test` (e.g. `dash_anchor_is_full_period_multiple` /
   `dash_anchor_preserves_phase`) asserting the two invariant properties above is green, and the full
   suite stays green (currently 17 passing).
5. **Comprehension gate (subjective):** AI asks one unpredictable ≤3-line question (e.g. "why must the
   anchor step by 12 and not 3?" / "what breaks if we keep the old `1−mod(floor(s/P),2)` shader with
   on=3, gap=9?"); Tiger must answer correctly to reach `verified:1`.

---

## Requirements

### Functional

- [ ] Centre-line renders **3 m dash, 9 m gap**, world-anchored (does not slide as the player drives).
- [ ] Dash on-length and gap-length are independently settable constants (changing one does not force
      the other).
- [ ] No visible seam/jump in the dash when the player crosses period boundaries.

### Non-functional

- [ ] Fragment shader stays branchless (no `if`/`else`; `step`/`mod`/`mix` only).
- [ ] No new per-frame allocation or upload; dash params remain compile-time.
- [ ] Rust↔GLSL constant values kept in sync by comment at both sites (same discipline as the
      existing `DASH_PERIOD`).
- [ ] Anchor invariant covered by `cargo test`.

---

## Non-goals

- **Runtime-adjustable dash** (uniform-driven, change-live). Not requested; adds a per-frame upload
  and a second source of truth. Deferred — see Architecture Option B.
- **Per-segment / per-road-type dash variation** (different patterns on different stretches).
- **A compile-time Rust↔GLSL consistency check** (the values stay comment-synced, as today). Worth a
  future task but out of scope here.

---

## Open Questions

*None.* (Compile-time vs runtime is resolved in the Decision: compile-time. The concrete values are
given by the request: on = 3 m, gap = 9 m.)

---

## Constraints

- **Anchor must be an exact multiple of the FULL period.** Subtracting the anchor must not change the
  dash phase; `floor(pos / FULL_PERIOD) · FULL_PERIOD` satisfies this. This is the BLOCKING invariant
  the test gate guards. (CLAUDE.md Core Principle 13 — deterministic by construction; Principle 1 —
  test the riskiest math behind a seam.)
- **Shader `s` is non-negative in the visible window.** `dash_anchor(pos) ≤ pos < w_lo ≤ s`, so
  `s − anchor ≥ 0` and `mod` never sees a negative argument. Do not introduce an anchor that can
  exceed `w_lo`.
- **Keep the Rust and GLSL constant values identical** — duplication is comment-enforced; a silent
  drift scrambles the dash. (Same coupling the codebase accepts today.)
- **No dead constants.** `RUMBLE_LENGTH` becomes fully unused → remove it (no `#[allow(dead_code)]`,
  no keep-for-later). Per the no-dead-code / no-suppression feedback rule
  (`feedback_collaboration_session_20260604.md`). If Tiger wants it kept for a future rumble-strip
  feature, that surfaces in review.
- **No `if`/`else` in GLSL** (`feedback_shader_branching.md`).
- **Stripe varying unchanged** — `v_offset` / `inStripe` (`feedback_dash_stripe_projection.md`) is
  orthogonal to the dash phase and must not be touched.

---

## Sub-tasks

See Phase 1 above — the change is small enough that the phase steps *are* the sub-task breakdown.

Concrete diff sketch:

**`consts.rs`**
```rust
// remove:
// pub const RUMBLE_LENGTH: usize = 6;

/// Centre-line dash: metres painted, then metres skipped. Independent — set either freely.
/// MUST stay in sync with DASH_ON_LENGTH / DASH_GAP_LENGTH in webgl.ts (comment-enforced).
pub const DASH_ON_LENGTH: f32 = 3.0;
pub const DASH_GAP_LENGTH: f32 = 9.0;
pub const DASH_FULL_PERIOD: f32 = DASH_ON_LENGTH + DASH_GAP_LENGTH; // 12.0
```

**`lib.rs`** (replace lines 199-200; update import on line 11 and comment on line 196)
```rust
fn dash_anchor(pos: f32) -> f32 {
    (pos / DASH_FULL_PERIOD).floor() * DASH_FULL_PERIOD
}
// ...
let dash_anchor = dash_anchor(self.position);
```

**`webgl.ts`** (replace lines 57-59 and 75-78)
```glsl
// Dash: DASH_ON_LENGTH m painted, DASH_GAP_LENGTH m skipped, repeating every DASH_PERIOD m.
// MUST match consts.rs DASH_ON_LENGTH / DASH_GAP_LENGTH. Keep the two in sync.
const float DASH_ON_LENGTH = 3.0;
const float DASH_GAP_LENGTH = 9.0;
const float DASH_PERIOD     = DASH_ON_LENGTH + DASH_GAP_LENGTH; // 12.0
// ...
// phase ∈ [0, 12);  ON for the first DASH_ON_LENGTH metres of each period.
float dashOn = 1.0 - step(DASH_ON_LENGTH, mod(s, DASH_PERIOD));
```

---

## References

| Topic | File / URL |
|-------|-----------|
| Dash phase shader (current parity trick) | `packages/engine-binding/src/webgl.ts:57-83` |
| Dash anchor (Rust) | `packages/wasm-engine/src/lib.rs:191-200`, emit at `:310` |
| Dash constants source | `packages/wasm-engine/src/consts.rs:5,13` |
| Why ndcX stripe varying, not raw worldX | `feedback_dash_stripe_projection.md` |
| Quad-diagonal artifact (why varyings live in NDC) | `feedback_quad_diagonal_artifact.md` |
| No `if`/`else` in GLSL | `feedback_shader_branching.md` |
| No dead-code / no suppression | `feedback_collaboration_session_20260604.md` |
| Vertex Z absolute / shader owns player-relative | `feedback_vertex_z_absolute.md` |
