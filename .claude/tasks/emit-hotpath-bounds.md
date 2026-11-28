# Task: Per-Frame Emit Hot-Path — Tighten Strictly-Suboptimal Bounds (sample cursor · sprite index · field id-bucket)

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). RFC lifecycle FSM: CLAUDE.md § "SDLC & RFC Lifecycle". -->

## Summary

> Three **strictly-suboptimal** per-frame Big-O bounds in the emit hot path, surfaced by the 2026-06-28
> `/big-o-analysis` audit, removed as **code-quality / waste-elimination** — NOT a frame-time win. Each
> replaces a redundant per-element search/scan (that re-derives what the loop already holds) with an
> O(1)/amortized lookup. **No perf claim** (the arithmetic prize is tens of µs/frame ≈ <1 % of the
> 16.6 ms budget; prod p50 ≈ 0.39 ms / ~86 % idle) — built because the redundancy is a smell, the diff
> is contained + revertible, and two of three are byte-identical-by-construction. This **subsumes the
> buildable Phase 1 of `render-hotpath-simd.md`** (‹R1›+‹R2›) and extends it to the field pass + fixes a
> byte-identical gap that doc carried; `render-hotpath-simd` is retained as the hot-path audit + SIMD-DEFER verdict.

Three findings, ranked by realistic cost (all profiler-gated below the floor):

| # | Finding | Bound → target | Sector | Phase |
|---|---------|----------------|--------|-------|
| ① | Road + field per-quad/strip `sample()` re-binary-searches for an index the loop already holds | **O(W·log N) → O(W)** | `projection` | P1 (road) · P2 (field) |
| ② | Scenery `sprites.iter().find()` linear scan per visible object | **O(K·P) → O(K)** | `scenery` | P3 |
| ③ | Field id×span re-filter + per-frame `ids` sort | **O(D·S + S log S) → O(D·S)** (sort + alloc gone) | `projection` | P4 |

Sizes: **N** = track samples; **W** = visible-window quads (≪ N); **K** = in-view scenery objects;
**P** = sprite palette; **S** = field spans; **D** = distinct field texture-ids.

---

## Context

> Per the reference-attachment rule (CLAUDE.md § "SDLC & RFC Lifecycle"), read `ENGINE_FOUNDATIONS.md`
> §3 (C(s)/sample table), §1–§2 (project + emit), §5 (quad-strip mesh), §13 (billboards), §14 (the
> measure-the-bottleneck method behind a Profile Gate) first. The audit they consolidate:
> `session_log_20260628_*` (this session) and the prior `session_log_20260625_bigo_complexity_audit.md`.

The per-frame emit seam is the macro-generated `fill_*_and_view → refill_* → emit_*` zero-copy path
(`macros.rs` `zero_copy_pass!`), called every frame by the renderer alongside `update(dt)`. The four
emit bodies live in `engine.rs`; all geometry is a pure deterministic fn of `(track, player state)`
(Foundations §3, Core Principle 13). The audit found the per-frame cost dominated by ① with ②/③ as
small-constant gratuitous redundancy.

### ① The road/field per-quad `sample()` round-trip

`sample(s)` (engine.rs:1132) finds the bracketing pair for arc-length `s` by `partition_point` over the
**whole** table — **O(log N)** — then lerps. `emit_into` (engine.rs:445) walks the visible window
near→far and calls `sample()` **twice per quad** (`engine.rs:478-479`), so road emit is **O(W·log N)**.
But the breakpoints it samples are *table arc-lengths the loop already indexes*
(`samples[start+qi-1]`/`[start+qi]`, `engine.rs:475-476`) — so `sample()` binary-searches for a bracket
the loop is holding. `emit_field_span` (engine.rs:840) has the identical shape (its `sample(cut_b)` /
`sample(cut_t)`, `engine.rs:861-862`). The window indices `start`/`end` are already produced by one
`partition_point` pair in `visible_window` (engine.rs:428) — **O(log N), once/frame** — so the per-quad
searches are pure redundancy.

```
visible window  [w_lo ........................................ w_hi]      (engine.rs:428-439)
samples idx:    start-1   start  start+1  ...      end-1     end
   arc_length:   ≤ w_lo   > w_lo  ...                <w_hi    ≥ w_hi
breakpoints:    w_lo,    s[start], s[start+1], ..., s[end-1],  w_hi      ← strictly ↑ (integrate_track)
                  │         │                          │         │
quad 0      bottom┘     top ┘                          │         │
quad 1                  bottom ── top                  │         │
...                                              quad interior ──┘ top = w_hi

TODAY: each breakpoint → self.sample(s) → partition_point over ALL N samples (O(log N))   ‹R1›
       adjacent quads RE-sample the shared edge s[start+qi] (top of qi == bottom of qi+1) ‹R2›
```

### ② The scenery sprite-palette linear scan

`emit_scenery_into` culls to the in-view slice (binary search — good), then per visible object joins to
its sprite via `scenery.sprites.iter().find(|sp| sp.sprite == obj.sprite)` (engine.rs:943) — a linear
scan over the **P**-entry palette, per object ⇒ **O(K·P)**. The palette is fixed at `set_scenery`; the
mapping never changes per frame.

### ③ The field id×span re-filter

`emit_field_into` (engine.rs:801) builds the distinct texture-id list per frame
(`ids = field_spans.map(texture_id).collect(); sort_unstable(); dedup()` — **a per-frame heap Vec +
O(S log S)**, engine.rs:814-816), then for each of **D** ids `.filter(|s| s.texture_id == id)` re-scans
all **S** spans (engine.rs:822-826) ⇒ **O(D·S)** total. Spans are id-keyable in one pass.

### What is NOT a fixable bound (audit completeness)

- **Scenery's `K·log N`** comes from `sample(rendered_s)` (engine.rs:917) over an *animated* `s` — an
  arbitrary query with no in-hand bracket, and the spring can reorder objects (non-monotone). The log N
  there is **intrinsic** — no cursor applies. (This is why ① is road/field-only.)
- **`update`'s O(K_total)** `arm_time_triggers` full-scan (engine.rs:679) is the only non-windowed
  per-frame cost; trivial constant per object, no clean amortization under backward `seek`. Flagged, not built.
- **`horizon_ndc_y` O(W)** projections (engine.rs:382) — co-equal projection volume to road, but the
  highest projected point is non-monotone over the window ⇒ no algorithmic win. Out of scope.

---

## Decision

**Remove ①②③ as code-quality cleanups; no perf claim.** Ranked, gated below the floor (Profile Gate):

1. **① — a `sample_between(lo,hi,s)` seam + a forward cursor (road P1, field P2).** Extract `sample()`'s
   lerp body into `sample_between(lo, hi, s)`; `sample()` becomes `partition_point → sample_between`
   (byte-identical refactor). In `emit_into`/`emit_field_span`, **seed the cursor at the window/span
   index `visible_window` already computed** and advance it monotonically — `while
   samples[c].arc_length <= s { c += 1 }` — which lands on **exactly the bracket `partition_point` would
   choose** for each breakpoint `s` in the non-decreasing sweep, then call `sample_between(c-1, c, s)`.
   Output is **byte-identical by construction** (same bracket, same lerp); materialize each breakpoint
   **once** (sliding `bottom`/`top`, no Vec) to kill the shared-edge re-sample (‹R2›). **O(W·log N) → O(W)**.
2. **② — a sprite→index direct-address table (P3).** Build it once in `set_scenery`; the emit does an
   O(1) indexed lookup. **O(K·P) → O(K)**. (The textbook *just-do-it* cheap+safe cleanup.)
3. **③ — an in-place ascending-id bucket walk (P4).** Find the next-larger present `texture_id` by a single
   `min` (no `ids` Vec, no sort/dedup); spans still draw in ascending-id order. **O(D·S + S log S) → O(D·S)**
   — the per-frame `ids` allocation + sort are gone; the O(D·S) per-id filter stays (D, S tiny ⇒ the alloc
   was the only realistic cost). Counting sort (O(S)) was rejected: the `texture_id` domain is unbounded,
   and it would need a reusable scratch threaded through the `&self` emit for a sub-negligible win.

**No frame-time win is claimed.** The audit's arithmetic puts ① at ~tens of µs/frame (<1 % of the
16.6 ms budget); ②/③ are smaller. These are built because the redundancy is a smell and the diff is
contained + revertible (Profile Gate; `feedback_ship_cheap_safe_optimizations`,
`feedback_quantify_before_microoptimizing`). **T4: stays `proposed` until Tiger approves (T3).**

---

## Architecture / Design

### ① The forward cursor — byte-identical by construction (the load-bearing argument)

The crux is that the cursor reproduces `sample()`'s output **bit-for-bit**, so ① is a pure refactor with
zero behavioural risk. Two facts make it so:

**(a) The cursor IS an incremental `partition_point`.** `sample(s)` picks `hi =
partition_point(|p| p.arc_length <= s)` = the first index *strictly greater* than `s`; `lo = hi-1`. For
the emit sweep the breakpoint values are **monotone non-decreasing** (`w_lo ≤ s[start] ≤ … ≤ s[end-1] ≤
w_hi`). A cursor seeded at `start` (the value `visible_window` already returned) and advanced `while
samples[c].arc_length <= s { c += 1 }` lands on the *same* first-strictly-greater index for every `s` —
the standard monotone two-finger walk (CLRS Ch.17 amortized; the mergesort merge, KT Ch.5). Total
advance across the window = **O(W)**; the O(log N) seed is the `visible_window` cost, already paid.

Worked check (`N=6`, arc_lengths `[0, 2, 5, 5, 9, 12]`, a *degenerate* duplicate at idx 2/3):

```
 query s   partition_point(≤s)   cursor advance from prev c        hi  lo   curvature source = samples[lo]
   2            3 (first >2)       c:1→…→3 (skip s[1]=2, s[2]=5>2)   3   2     samples[2]   ✓ same
   5            4 (first >5)       c:3→4   (skip s[2]=s[3]=5)        4   3     samples[3]   ✓ same  ← duplicate handled
   9            5                  c:4→5                             5   4     samples[4]   ✓ same
```

The while-loop skips **all** equal elements exactly as `partition_point` does — so even a duplicate
arc_length resolves to the identical lower bracket (and `curvature`/divider take that lower bracket
*un-lerped*, engine.rs:1169,1181, so a wrong bracket would corrupt geometry — the cursor gets it right).

**(b) Reusing the lerp dissolves the `-0.0` trap.** `sample_between` is `sample()`'s lerp verbatim, so a
breakpoint at an exact table arc-length emits the same `t=0` lerp today's code emits — including any
`-0.0 → +0.0` flip (`lerp(a,b,0) = a + (b-a)·0`). The *old* `render-hotpath-simd` plan ("read the
interior breakpoint directly from `self.samples[…]`") would have returned the raw `-0.0` and diverged;
the seam avoids that. This is why ① supersedes that plan rather than copying it.

**Reality of duplicates (verified, don't assume).** `integrate_track` (track.rs:241) emits, per segment,
`[s0, s0+ds, …, s0+(steps-1)·ds]` with `(steps-1)·ds < L` (since `ceil(x) < x+1`), then the next segment
starts at `s0+L` — so arc_lengths are **strictly increasing** on any positive-length-segment track. A
duplicate arises only from a degenerate **zero-length straight** (`steps=1`, `s0 += 0`), which the
normal pipeline does not produce. ⇒ On real tracks the cursor is *trivially* identical; the duplicate
path is covered by a **unit test over a crafted `Vec<TrackPoint>`** (equal arc-lengths) driving the
extracted `sample_between` + cursor-advance free fns — `from_parts`/`demo*` build only
strictly-increasing tracks, so this guard lives at the free-fn unit level, not end-to-end. It is a
regression guard on the implementation (catches a future coder who drops the `while`-loop assuming
uniqueness), NOT the discharge of a live production risk.

### ② Direct-address vs hash

Sprite ids are small `u16` grid indices (`< cols·rows`, validated O2). A **direct-address table**
(`Vec<u32>` indexed by sprite id → palette index; CLRS Ch.11.1) is O(1) *worst-case*, no hashing,
cache-friendly — preferred over a `HashMap`. Built in `set_scenery` from the validated palette; the
emit's `else continue` fail-loud backstop (engine.rs:944, §3) stays. (Alternative: resolve the palette
index onto each `SceneryObject` at construction — same O(1), but couples the object model to the palette
order; the table keeps them decoupled.)

### ③ In-place ascending-id bucket walk

Replace the per-frame `ids` Vec (collect + sort + dedup) with a find-next-greater walk: track the last id
emitted and pick the smallest present `texture_id` strictly greater (one `min` scan), emitting each id's
spans in ascending-id order — byte-identical draw order. Removes the per-frame `ids` **allocation** + the
sort/dedup; **keeps** the O(D·S) per-id filter, so the bound is **O(D·S)**, not O(S). (D, S are tiny, so the
alloc was the only realistic cost. CLRS Ch.8.2 counting sort would reach O(S) but assumes a bounded id
domain this code never establishes, and would need a reusable scratch buffer plumbed through the `&self`
emit — net-negative here.)

### Why no broader rewrite

The cursor touches only *how a breakpoint's `TrackPoint` is obtained*; the window, the near→far order
(early-Z, depth-test), the `edge(±1)` corners, the all-or-nothing cull, and the vertex layout are
**unchanged**. No library, no architecture move, no machinery relocation (Core Principle 1, Foundations
§14). This is what makes all three one-commit-revertible (Profile Gate).

---

## Implementation Plan

K = 4 phases, dependency-ordered. Each is small enough to trace line-by-line yet yields a testable MVP.
A phase exits `in-progress:N → verified:N` only when **both** gates pass (test green AND comprehension Q).

### Phase 1 — `sample_between` seam + road forward cursor

1. Extract `sample_between(lo: usize, hi: usize, s: f32) -> TrackPoint` = the exact span/`t`/lerp body of
   `sample()` (engine.rs:1151-1185). Rewrite `sample(s)` to `let hi = partition_point(…).min(len-1); let
   lo = hi.saturating_sub(1); self.sample_between(lo, hi, s)`. Pure extraction ⇒ byte-identical; the
   existing suite must stay green with **zero** other changes (the seam lands first, alone).
2. In `emit_into`, replace the per-quad `self.sample(s_bottom)`/`self.sample(s_top)` with a forward
   cursor seeded at `start`: a closure `materialize(s)` that advances `while samples[c].arc_length <= s {
   c += 1 }` (clamp `c.min(len-1)`) then returns `sample_between(c-1, c, s)`. Walk the breakpoints
   `w_lo, samples[start..end].arc_length, w_hi` once via a sliding `let mut bottom = materialize(w_lo);
   for qi … { let top = materialize(next_s); emit(bottom, top); bottom = top; }` (kills ‹R2›, no Vec).
3. **Test gate (objective):**
   - **Characterization-first** (the safety net — nothing else pins `emit_into`'s absolute output): add a
     byte-for-byte snapshot of `vertex_buffer()` (the existing `EngineTestExt` accessor) over a sweep of
     `{Engine::demo() MOCK, a synthetic all-arc track, the real_world polyline}` × positions
     `{0, near edge, mid, far edge, track end, past end}`. Capture green on the **pre-refactor** build,
     then refactor green-to-green.
   - **Duplicate-arc bracket-equivalence unit guard:** extract `sample_between` and the cursor-advance as
     free fns over `&[TrackPoint]`; on a **crafted `Vec<TrackPoint>` with equal arc-lengths**, assert the
     cursor's `(lo,hi)` == `partition_point`'s and `sample_between == sample` for a monotone query list
     (no engine constructor — `from_parts`/`demo*` only build strictly-increasing tracks).
   - Existing suite stays green (incl. `fill_vertex_buffer_is_byte_identical_to_vertex_buffer`,
     `lanes_test` FACTs); no new clippy.
4. **Comprehension gate (subjective):** one unpredictable ≤3-line Q — e.g. *why is seeding the cursor at
   `start` (not 0) what keeps the seed O(log N) rather than O(N)?*, or *which single field, if taken from
   the wrong bracket on a duplicate arc-length, silently corrupts the road — and why curvature not heading?*

### Phase 2 — field forward cursor

1. Apply the same seam to `emit_field_span` (engine.rs:851-865): per span, seed a cursor at `start+qi_lo`
   (the index `span_strip_range` already yields, O(log W)/span) and forward-walk the span's strips,
   materializing `cut_b`/`cut_t` via `sample_between` (the span/window-boundary clamps still truly
   interpolate; interior strips index directly). Sum across spans = O(W) + O(S·log W) seeds.
2. **Test gate (objective):** byte-for-byte `field_buffer()` snapshot over the same track/position sweep
   (incl. a multi-span, multi-id field); existing field tests green
   (`lib_test.rs:463` UV, the field-store-fits guard).
3. **Comprehension gate:** one ≤3-line Q — e.g. *why must the cursor reseed per span instead of running
   one cursor across all spans like the road does?*

### Phase 3 — scenery sprite→index direct-address table

1. In `set_scenery`, build a `Vec<u32>` (or equivalent) mapping sprite id → palette index from the
   validated palette. In `emit_scenery_into`, replace `sprites.iter().find(...)` (engine.rs:943) with the
   indexed lookup; keep the `else continue` backstop.
2. **Test gate (objective):** byte-for-byte `scenery_buffer()` snapshot unchanged on the scenery
   fixtures; a unit test asserting the table's lookup == the old `find()` scan for every declared sprite
   (and that an out-of-range id maps to "absent", exercising the backstop).
3. **Comprehension gate:** one ≤3-line Q — e.g. *what validated precondition lets a direct-address `Vec`
   (not a HashMap) be safe here?*

### Phase 4 — field id-bucket (in-place ascending-id walk)

1. Replace the `ids` collect+sort+dedup with an in-place find-next-greater walk (the smallest `texture_id`
   strictly greater than the last emitted, one `min` scan), emitting buckets in ascending-id order; the
   per-id `.filter()` and its O(D·S) stay, the per-frame `ids` Vec + sort go.
2. **Test gate (objective):** byte-for-byte `field_buffer()` snapshot **and** identical `field_draw_ranges()`
   (the `[id, start, count]` triples, ascending) on a multi-id field; existing field tests green.
3. **Comprehension gate:** one ≤3-line Q — e.g. *what two orderings must the bucket walk preserve, and why
   does "smallest id greater than the last emitted" reproduce them byte-for-byte vs the old sort+dedup?*

---

## Requirements

### Functional

- [ ] P1/P2: `emit_into` and `emit_field_into` output is **byte-for-byte identical** before/after, over
      the track × position sweep (via `vertex_buffer()` / `field_buffer()`); the duplicate-arc
      bracket-equivalence covered by a crafted-`Vec<TrackPoint>` unit guard.
- [ ] P1: a single `sample_between(lo,hi,s)` seam is the one home of the lerp; `sample()` delegates to it.
- [ ] P3: `emit_scenery_into` resolves each sprite via an O(1) lookup built in `set_scenery`; output
      byte-identical; the fail-loud backstop intact.
- [ ] P4: field draw buckets are produced WITHOUT the per-frame `ids` Vec (find-next-greater walk, O(D·S)); `field_draw_ranges` order unchanged.
- [ ] The window/order/cull/edge/vertex-layout and `Engine::sample()`'s public contract are unchanged.

### Non-functional

- [ ] **No perf claim** (Profile Gate). Built as code-quality / waste-elimination; gated by
      behaviour-preserving tests, not benchmarks.
- [ ] No new crates / npm libs; raw WASM + WebGL unchanged (Core Principle 1, Foundations §7).
- [ ] Each phase is a one-commit-revertible, contained diff (`feedback_ship_cheap_safe_optimizations`).
- [ ] `cargo test` + `wasm-pack test --node` green; no new clippy.

---

## Non-goals

- **Scenery's `sample(rendered_s)` `K·log N`** — intrinsic (animated, non-monotone query); no cursor.
- **`arm_time_triggers` O(K_total)** and **`horizon_ndc_y` O(W)** — flagged in the audit, no clean win
  (non-amortizable under backward `seek`; non-monotone max). Not built.
- **SIMD / VRAM data-movement / project-in-shader** — owned by `render-hotpath-simd` (DEFER),
  `static-track-buffer`/`batched-track-streaming`, and `project-in-shader`. This RFC only *reads* them.
- **Any actual profiler run** — the prize is bounded arithmetically (Profile Gate); a DevTools capture
  on a one-commit-revertible cleanup is premature profiling (`feedback_ship_cheap_safe_optimizations`).
- **The compute-once-per-frame prelude** (`sample(position)`+`visible_window`+`camera_at` recomputed in
  ~5 passes) — a separate, orthogonal cleanup; noted in the audit, not bundled here.

---

## Open Questions

- **Priority — RESOLVED (Tiger, 2026-06-28): Executive (prio 0), ASAP.** Overrides the dead-last
  recommendation. Priority is orthogonal to status — this does NOT advance the FSM; the build still gates
  on **T3 `accepted`** (OQ = ∅ + Tiger's explicit approval).
- **Sequence vs `project-in-shader` (soft compose, `projection`) — RESOLVED by the executive priority.**
  At prio 0, ① lands **first**, against current `main` (`project-in-shader` is `proposed`/unbuilt at prio 4);
  the **C6** soft edge becomes project-in-shader's reconcile burden when it lands. The ① cursor changes
  only the breakpoint FETCH; project-in-shader rewrites the project+emit half — disjoint, clean reconcile.
- **Scenery-sector contention (P3) — RESOLVED (Tiger, 2026-06-28): BUNDLE all 4.** The build proceeds now
  under the executive order; the `scenery`-sector reconcile (P3 vs object-rotation/animation/idle-osc/
  atlas-cells/repeat/keyframes) is a **ship-time** concern (commit/merge), not a build blocker (`approved`
  is terminal and pre-Ship). P3 stays a tiny touch (`set_scenery` + the `find()` site).
- **Duplicate-arc fixture form — RESOLVED in design:** a crafted-`Vec<TrackPoint>` unit guard over the
  extracted `sample_between`/cursor free fns (`from_parts`/`demo*` build only strictly-increasing tracks);
  a build detail, not a T3 blocker.

---

## Constraints

- **Byte-identical is by construction, not by precondition** — the cursor is an incremental
  `partition_point` and `sample_between` reuses the lerp; the duplicate-arc test is a regression guard,
  not a correctness discharge (Architecture ①).
- **A correctness claim is a hypothesis until reproduced** (`feedback_verify_review_finding_before_fixing`).
  Every byte-identical claim is pinned by a *characterization-first* snapshot (current output captured
  green, then refactor green-to-green) — because **nothing currently pins `emit_into`'s absolute output**
  (FACT A/B was deleted by `depth-test`; `lib_test.rs:716` pins only path-equivalence, `lanes_test`
  pins relational FACTs).
- **Deterministic by construction** (Core Principle 13, Foundations §3) — the emit stays a pure fn of
  `(track, player state)`; the cursor introduces no iteration-order or time dependence.
- **Raw WASM + WebGL, zero libraries; WebGL-1 / GLSL ES 1.00** (Core Principle 1, Foundations §7).
- **Separate a book violation from a project idiom** (CODE_REVIEW.md Part 0) — ①②③ are double-work, not
  bugs; the road/field/scenery render correctly today.
- **ASCII for spatial/structural explanation; derive before asserting** (`feedback_ascii_visualization`,
  `feedback_line_by_line_understanding`).

---

## Expected Impact

*(Per `feedback_optimization_rfc_profile_gate`: surfaces = the board `Writes`, the transformation per
surface, the invariant held, the code retired — in named seams, not line numbers.)*

**Surfaces written:** `projection`, `scenery` (= board `Writes`).

| Surface | Before → After | Invariant held | Code retired |
|---------|----------------|----------------|--------------|
| `projection` — `emit_into` / `emit_field_span` / `sample` | per-quad/strip `sample()` binary search (O(log N)×~2W) → forward cursor + `sample_between` seam (O(W)) | road + field vertex stream **byte-identical** | the per-breakpoint `partition_point`; the shared-edge re-sample (‹R2›) |
| `projection` — `emit_field_into` | per-frame `ids` Vec (collect+sort+dedup) + per-id `.filter()` (O(D·S)) → find-next-greater ascending walk (O(D·S), no alloc) | `field_draw_ranges` ascending-id order **identical** | the per-frame `ids` allocation + sort/dedup (the O(D·S) filter stays) |
| `scenery` — `emit_scenery_into` / `set_scenery` | `sprites.iter().find()` per object (O(P)) → O(1) direct-address lookup built once | scenery vertex stream **byte-identical**; same sprite resolved; fail-loud backstop intact | the linear palette scan |

**Net per-frame:** dominant emit term **O(W·log N) → O(W)**; two small per-frame heap allocations removed
(the field `ids` Vec; cursor materialization avoids a breakpoint Vec). Memory: +O(P) construction-time
table (negligible).

---

## Profile Gate

> **Whether-to-gate first (`feedback_ship_cheap_safe_optimizations`): none of ①②③ needs a profiler
> gate.** The discriminant is **blast radius, not payoff** — each is a contained, one-commit-revertible,
> same-architecture diff with no machinery relocation, guarded by byte-identical / order-preserving /
> lookup-equivalence tests ⇒ **bounded downside**. A DevTools capture would cost more than build-and-keep
> (premature profiling). So: **ship for code-quality; claim no frame-time win.**

**The perf prize, bounded arithmetically (`feedback_quantify_before_microoptimizing`; the ARITHMETIC
gate archetype — no profiler):**

```
① removed cost = the eliminated binary searches:  ~2W (road) + ~2W (field) /frame, each O(log N) BRANCHY
   at W≈330, N≈2000 (log₂N≈11):  ~4·330·11 ≈ 1.5e4 comparisons + branch-mispredicts /frame
   ≈ tens of µs /frame   →   < 1 % of the 16.6 ms (60 fps) budget   →   below the perceptual floor
② K·P, ③ D·S:  tiny (K,P,S,D small) — the realistic ③ saving is the per-frame Vec alloc, not the compares
```

- **Pre-registered criterion:** perf-justified ⇔ removed cost is a *measurable fraction of the frame
  budget*. Computed ≈ <1 % ⇒ **NO-GO for perf.** (The variable ① scales with is **window density W and
  table size N** — not track length or velocity.)
- **Build-anyway (the recorded scheduling reason, distinct from perf-justified):** the redundancy is a
  smell — re-searching for indices already in hand (a DRY / correctness-of-expression defect, Foundations
  §14: "Aligns with Core Principle 1 alone is not a gate") — and the change removes two per-frame
  allocations. Bounded downside makes this positive-EV without a proven win.
- **Honest context, not a justification:** ①'s tens-of-µs is a non-trivial fraction of the **0.39 ms
  WASM p50** — but the user never waits on it (~86 % idle), so it is **not** a user-facing win. Recorded
  so it isn't mistaken for one. Mirrors `render-hotpath-simd`'s own anti-theater Profile Gate.

---

## Sub-tasks

- P1: `sample_between` extraction (sole diff) → green → road cursor + sliding materialize → snapshot +
  unit sweep + duplicate-arc `from_parts` fixture.
- P2: field cursor in `emit_field_span` (per-span reseed) → field snapshot.
- P3: `set_scenery` sprite→index table + emit lookup → scenery snapshot + scan-equivalence unit.
- P4: ascending-id-walk id-bucket in `emit_field_into` (no `ids` Vec) → `field_draw_ranges`-order pin.
- Ship-adjacent: update `render-hotpath-simd` (banner: ‹R1›+‹R2› relocated here) + the board C6 row.

---

## References

| Topic | File / URL |
|-------|-----------|
| Road emit + window walk; `visible_window`; `sample`/`sample_between` site | `packages/wasm-engine/src/engine.rs:445`, `:428`, `:1132` |
| Field emit (id-list, per-span strips) | `packages/wasm-engine/src/engine.rs:801` (`:814-826`), `:840` (`:861-862`) |
| Scenery sprite scan + cull | `packages/wasm-engine/src/engine.rs:881`, `:943` |
| `integrate_track` strictly-increasing arc_lengths (no duplicates on real tracks) | `packages/wasm-engine/src/track.rs:241` |
| Zero-copy emit seam (`zero_copy_pass!`) | `packages/wasm-engine/src/macros.rs` |
| Current pins (path-equivalence only; relational FACTs) | `tests/lib_test.rs:716`, `tests/lanes_test.rs` |
| Native test accessors (road/field/scenery bufs) + `from_parts` (takes an encoded polyline, not a table) | `src/test_ext.rs:28-30`, `engine.rs:589` |
| C(s) / sample table / arc-length monotonicity | `ENGINE_FOUNDATIONS.md` §3 (3D Math Primer 2e §13.1) |
| Project + emit; quad-strip mesh | `ENGINE_FOUNDATIONS.md` §1–§2, §5 |
| Billboards / sprite frame (② context) | `ENGINE_FOUNDATIONS.md` §13 |
| Measure-the-bottleneck method; "Core Principle 1 alone is not a gate" | `ENGINE_FOUNDATIONS.md` §14 |
| Amortized analysis / monotone two-finger walk (the cursor) | CLRS 3e Ch.17; Kleinberg-Tardos Ch.5 (mergesort merge) |
| Direct-address table (②) | CLRS 3e Ch.11.1 |
| Counting sort over small-int domain — ③'s REJECTED alternative (id domain unbounded; would need `&self` scratch) | CLRS 3e Ch.8.2 |
| Optimization-RFC discipline (Expected Impact + gate; whether-to-gate; bound-don't-build) | `feedback_optimization_rfc_profile_gate`, `feedback_ship_cheap_safe_optimizations`, `feedback_quantify_before_microoptimizing` |
| **Superseded buildable scope** — ‹R1›+‹R2› breakpoint cleanup (road-only, byte-identical gap) | `.claude/tasks/render-hotpath-simd.md` Phase 1 (retained as audit + SIMD-DEFER) |
| Soft-compose owner (`projection` emit closure) | `.claude/tasks/project-in-shader.md` (C6) |
| The audits this consolidates | `session_log_20260625_bigo_complexity_audit.md`, this session's log |
| Board: sectors, C6, scheduling | `.claude/tasks/_index.md` |
