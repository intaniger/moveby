---
reviewer: claude
subject: f85dbbd "ai: merge-straight-quads" (commit changeset, reviewed as-committed)
date: 2026-06-07
verdict: SHIP
mode: independent (commit-by-commit series; RFC already approved — report and stop, no reconcile)
paired_with: (Tiger's track-T review of f85dbbd, pending)
---

# Code Review — `f85dbbd` *merge-straight-quads* (track C)

## Scope

- **Enumerated:** `git show f85dbbd --stat`; reviewed **as-committed** via `git show f85dbbd:<path>`
  (later commits moved κ −0.1→−0.02 and VIEW_DISTANCE 48→128, so the working tree is *not* the subject).
- **In scope (the changeset):**
  `packages/wasm-engine/src/lib.rs` (sample() binary search, vertex_buffer pair-walk, `Dashed` enum removed, tests),
  `packages/wasm-engine/src/track.rs` (sparse `integrate_track` + explicit final endpoint),
  `packages/wasm-engine/src/consts.rs` (`DRAW_DISTANCE`→`VIEW_DISTANCE`, `NEAR_PLANE` added),
  `packages/engine-binding/src/webgl.ts` (vertex+fragment shaders: dash moved to the fragment via `sScaled/scale`).
- **Excluded:** `.claude/tasks/merge-straight-quads.md` (546-line RFC doc — design artifact, not a principle target).
- **Size:** 315 source lines changed (lib.rs 270, track.rs 80, webgl.ts 55, consts.rs 15; the 546-line task doc excluded).
- **Tier:** 3 (geometry / projection / decode math) — full playbook + numerical reproduction required.
- **Books present:** `1.pdf` Clean Architecture, `2.pdf` Clean Code, `3.pdf` SICP.

## Methodology

Hybrid (CODE_REVIEW.md Part II): held the whole changeset, triaged all 24 `PRINCIPLES.md` checks calibrated to
Part IV, then ran an **adversarial refutation** workflow — agents tried to *break* each correctness claim numerically
against `git show f85dbbd:…`, plus a breadth miss-catcher and an adversarial book re-read (default REFINE/DROP) on
every escalated/borderline candidate. Two refuter agents (C3, C7) repeatedly drifted onto the repo's *other* review
infrastructure; their claims were closed **empirically by the reviewer** instead — a scratch worktree at `f85dbbd`,
the committed test suite (10/10 green), and three targeted probes (all green). Calibration per Part 0: CLAUDE.md
decides *what to flag here*, the book decides *how bad*. This is **independent mode** — the report stops here; reconcile
is Tiger's to start when his track-T file lands.

## Correctness — every load-bearing claim REPRODUCED and HELD (would be BLOCKING if wrong)

| # | Claim | Verdict | Proof |
|---|-------|---------|-------|
| C1 | Perspective-correct dash: `s = sScaled/scale` recovers true arc-length; no `</>` diagonal kink | **HOLDS** | By construction `sScaled = CD + (s−anchor)·scale` and `scale = −ndc_y/2` (FACT A) are *both globally affine in ndc_y* ⇒ GPU affine interp is exact and identical across the triangle diagonal. Numeric: worst `|s_rec − true|` over 4000 interior pixels = **5.9e-14 m**; diagonal-seam mismatch ≤ **2.2e-16** |
| C2 | `dash_anchor` preserves dash parity; new per-pixel `dashOn` == removed `Dashed::from` | **HOLDS** | Exact algebraic identity: `floor(2d)//2 == floor(d)` (0 counterexamples over [0,100) @1e-3) ⇒ old white ⇔ `floor(d)` even ⇔ new `dashOn`. anchor is a multiple of `2·dash_period` ⇒ shifts `floor(s/PERIOD)` by an even int ⇒ `mod 2` invariant |
| C3 | `sample()` strictly generalizes the old O(1) index *and fixes* a latent past-end `fract()` bug | **HOLDS** | Reviewer probe at `f85dbbd`: sparse-straight sample exact, `curvature=0` (piecewise, not lerped), heading constant, **past-end pins** to last sample (old `fract(large idx_f)` did not). Indirectly driven by the green FACT A test |
| C4 | FACT B test change (index→arc-length) did not weaken coverage; `<2π` holds | **HOLDS** | Same window count (2665), same length (48 m); `worst_sweep = 4.8 rad < 2π`. No 48 m window spans the ±0.05 inflection (arcs are 50 m apart ⇒ `p<50 ∧ p+48>100` is unsatisfiable) |
| C5 | Sparse `integrate_track` + explicit final endpoint is complete; demo `Straight(1000)` renders | **HOLDS** | 11 worktree probes: table strictly increasing, joins continuous, count exact (63 for the cited case), trailing-straight non-empty at pos=900. All edge cases (empty/single/adjacent-straights/arc-tail) correct |
| C7 | Window math + `NEAR_PLANE` flash fix correct; capacity bound valid | **HOLDS** | Committed `no_empty_frames_while_on_track` green (flash gone). Reviewer probes: capacity bound never exceeded over the whole track @60fps, every buffer a whole number of quads, no degenerate quad when a sample lands exactly on `w_lo` |

Also confirmed safe: removing `vertex_count()` leaves no dangling caller (`webgl.ts` derives count from `le / 5`);
`TrackPoint.curvature` from `sample()` is read by neither the hot path nor `Camera::at`, so `curvature: a.curvature`
is correctness-neutral but the *correct* piecewise value.

## Findings (all ADVISORY — none BLOCKING)

| Principle | Reasoning | Proposed diff |
|---|---|---|
| `[Stale comment]` `[ADVISORY]` `webgl.ts:221` · **RESOLVED at HEAD** | The vertex-layout comment read `[ndc_x, ndc_y, dashed, scale, depth]`, but the `bindAttr` calls two lines below bind `a_sScaled@2, a_offset@3, a_scale@4` (and `lib.rs:160` documents the same) → actual layout is `[ndc_x, ndc_y, sScaled, offset, scale]`. The `dashed` token was **freshly broken by this commit** (it renamed `a_dashed`→`a_sScaled`); `scale,depth` predated it. A comment that lied — the Self-Review Policy's named blind-spot. Book: Clean Code Ch. 4 *Comments*, filed in the project's §7 checklist row. **Already fixed at HEAD** (see Reconciliation). **FROM TEXT.** | Fix 1 ↓ (historical — no longer actionable) |
| `[DRY across seam]` `[ADVISORY]` `webgl.ts:57‑59` · **still present at HEAD** | `const float DASH_PERIOD = 1.0;` in the GLSL fragment duplicates the Rust `dash_period = RUMBLE_LENGTH·SEGMENT_LENGTH`, kept in sync only by the adjacent "Keep the two in sync" comment. If either Rust const changes, the dash silently desyncs across the WASM/JS seam. **This hazard materialized in commit 5fb54b8**, which changed the period `1.0→3.0` and required a *3-place lockstep edit* (Rust `RUMBLE_LENGTH 2→6`, the GLSL const, *and* the comment) — done correctly, but the burden is the point. PRINCIPLES.md §8 (DRY) — *(from cache)*. | Note ↓ (no clean ≤4‑line diff; design options below) |
| `[Misleading comment]` `[ADVISORY, borderline]` `webgl.ts:57` · **still present at HEAD** | "Dash repeats every DASH_PERIOD metres (one dash, then one gap)" — the visible cycle is **2·DASH_PERIOD** (a dash *then* a gap); within one `DASH_PERIOD` it is all-dash *or* all-gap. Now worse at HEAD (period 3.0 → 6 m cycle). Low-stakes precision. §7 — *(from cache)*. | Fix 2 ↓ |
| `[One abstraction level]` `[ADVISORY]` `lib.rs:171` (`vertex_buffer`, ~140 lines) · **still present at HEAD** (`:183`) | The body mixes ~4 altitudes: frame policy (`dash_anchor`, the `[w_lo,w_hi]` window + early return, the `partition_point` breakpoint search), mid-level geometry (`center ± right·HALF_WIDTH` corner builds), projection (4-corner `match…continue`), and buffer packing (the `emit` closure). This commit **aggravated** it — it added the anchor/window/breakpoint blocks inline atop the pre-existing corner/project/emit loop. Clean Code Ch. 3 Stepdown Rule; the litmus passes — `visible_window()`, `quad_breakpoints()`, `quad_corners(bottom,top)`, `emit_quad(…)` are real level-drops, not restatements. Part IV does not bless `vertex_buffer` as a god-fn; Core Principle 1 shields *libraries*, not pure helper fns (zero runtime cost). **FROM TEXT** (Clean Code Ch. 3, pp. 67-69). | Refactor (see note) |
| `[Test coverage]` `[ADVISORY]` (whole changeset) · **still present at HEAD** | The dash recovery (`sScaled/scale` + parity) lives in **GLSL** — uncatchable by `cargo test`. The **Rust-side** half (`dash_anchor` parity-preservation) *is* unit-testable but has no test. C1/C2 prove it correct today; nothing guards it against regression — and 5fb54b8's period change is exactly the kind of edit that could have broken it (it didn't, but only by hand-care). Downgraded from project-BLOCKING (Part II §2): Clean Code Ch. 9 FIRST / Clean Arch Ch. 23 govern test *cleanliness* + the seam, not branch coverage, and the pure seam exists. *(from cache)*. | Fix 3 ↓ (add the testable half) |

### Fix 1 — `webgl.ts:221` stale layout comment (HISTORICAL — already applied at HEAD; shown for the commit-by-commit record)
```diff
--- a/packages/engine-binding/src/webgl.ts
+++ b/packages/engine-binding/src/webgl.ts
@@ render():
-    // Buffer layout: [ndc_x, ndc_y, dashed, scale, depth,  ndc_x, ndc_y, ...]
-    //                    0      1      2       3      4
+    // Buffer layout: [ndc_x, ndc_y, sScaled, offset, scale,  ndc_x, ndc_y, ...]
+    //                    0      1      2        3       4
```

### Fix 2 — `webgl.ts:57` dash-period comment precision
```diff
--- a/packages/engine-binding/src/webgl.ts
+++ b/packages/engine-binding/src/webgl.ts
@@ FRAGMENT_SHADER_SRC:
-  // Dash repeats every DASH_PERIOD metres (one dash, then one gap). Must equal the Rust
+  // The dash state toggles every DASH_PERIOD metres (full dash+gap cycle = 2·DASH_PERIOD). Must equal the Rust
   // dash_period = RUMBLE_LENGTH(2) × SEGMENT_LENGTH(0.5) = 1.0 m. Keep the two in sync.
```

### Fix 3 — add the unit-testable half of the dash math (§1)
```rust
// lib.rs, #[cfg(test)] — guards the parity-preservation invariant C2 proved:
#[test]
fn dash_anchor_preserves_parity() {
    let dash_period = RUMBLE_LENGTH as f32 * SEGMENT_LENGTH; // 1.0
    for &pos in &[0.0_f32, 0.4, 1.9, 2.1, 500.0, 1234.5] {
        let anchor = (pos / (2.0 * dash_period)).floor() * (2.0 * dash_period);
        for k in 0..200 {
            let s = pos + k as f32 * 0.25;
            let with    = ((s - anchor) / dash_period).floor() as i64 & 1;
            let without = (s / dash_period).floor() as i64 & 1;
            assert_eq!(with, without, "anchor flipped dash parity at pos={pos} s={s}");
        }
    }
}
```

### Note — §8 DASH_PERIOD cross-seam duplication (design, no clean inline diff)
Two zero-/low-cost options, your call: **(a)** template-inject the value into the shader source from one shared TS
constant at compile (still a Rust↔TS mirror, but one source of the *number*); **(b)** pass it as a `uniform float`
set once per program (negligible per-frame cost — set at init, not per draw). Either removes the silent-desync hazard.
The merge-correctness is unaffected; left as a note, not a SHIP blocker.

### Note — §6 `vertex_buffer` decomposition (refactor, not an inline diff)
Extract `visible_window(&self) -> Option<(f32,f32)>`, `quad_breakpoints(w_lo,w_hi) -> (usize,usize)`,
`quad_corners(&bottom,&top) -> [Vec3;4]`, and `emit_quad(…)`; the top-level body then reads
`track → sample → project → emit` as composable steps. Pure Rust, inlines at zero runtime cost.

## Dropped candidates (false positives — recorded for calibration transparency)

- **`max_quads` "⌈⌉" comment (§7)** — DROP. The premise was *inverted*: the comment states the correct upper bound;
  `(VIEW/SEG) as usize` floors. For the integer constants (48/0.5 = 96) all three agree; `max_quads` only sizes a
  `Vec::with_capacity` hint, so even a non-integer ratio is harmless. The comment is the truthful party.
- **Stripe `0.1` magic const (§7/§8)** — DROP. Premise false: the `0.1` is *unchanged* by this commit (byte-identical
  in the parent); the commit only fixed its stale neighbour comment (0.05→0.1). Single-use, small-scope; §7 targets
  *recurring* thresholds. (Unlike `DASH_PERIOD`, `0.1` has no Rust twin to keep in sync — the naming asymmetry is principled.)
- **`track.rs:133` zero-length straight → non-monotonic table (§3)** — DROP. A degenerate zero-length segment yields a
  harmless **zero-area quad** (invisible, not blank/garbled), and `sample()`'s `span>1e-6` guard returns a correct
  point — no swallowed failure, so not a §3 fail-loud case. (The "unreachable from the demo" angle is *not* the
  load-bearing reason — the deployed track is polyline-decoded, not `Engine::new()` — the harmless-output argument is.
  Latent robustness note below.)
- **`track.rs:140` `.min(seg.length)` clamp (§3)** — DROP. Redundant-but-honest defensive guard; provably never
  reached for `len>0` (verified by brute-force grid). The author's stated intent; settled-idiom, mis-cited principle.

## Out-of-scope observations (NOT findings against `f85dbbd` — carried forward for the series)

- **FACT B proof soundness for the *current* tree.** At `f85dbbd` the `<2π` single-arc reasoning is sound (C4: no
  window spans a sign change). But a **later** commit set κ=−0.02 *and* VIEW_DISTANCE=128; a 128 m window can then span
  `Arc(+0.05)+Straight50+Arc(−0.05)` (110 m), an S-curve for which the correct simple-curve bound is total turning
  `< π`, not `< 2π`. The FACT A `y=0` bijection still carries the no-depth-buffer conclusion regardless, so it is
  non-load-bearing — but **flag this when reviewing the commit that bumped VIEW_DISTANCE**.
- **`polyline.rs` varint panic (BLOCKING).** Re-confirmed reproducible (`decode("_p~iF~ps|U_")` → index-out-of-bounds,
  reachable from `#[wasm_bindgen] from_polyline`). Already filed in `wasm-engine-review-20260607.md`; `polyline.rs` is
  not in this commit's changeset.
- **Mediump horizon dash flicker** (~0.035 m, top scanlines) is the documented/accepted PoC limitation the
  `dash_anchor` mechanism *bounds* (control with anchor=0 → ~0.96 m scramble). Not a new defect.

## Reconciliation against HEAD (commit-by-commit status)

Findings are real *as introduced by `f85dbbd`*; status below is whether they survive to `HEAD` (`11ba8ba`). Commits
after `f85dbbd` touching these files: `5fb54b8 ai: polyline integration`, `11ba8ba ai: context updated`.

| Finding | At HEAD | Note |
|---|---|---|
| 1 · `webgl.ts:221` stale layout comment | **RESOLVED** | comment now reads `[…, sScaled, offset, scale]`. Fix 1 is historical. |
| 2 · §8 DASH_PERIOD cross-seam dup | **present** | period changed `1.0→3.0` in 5fb54b8 — the §8 sync hazard manifested as a correct-but-manual 3-place lockstep edit (`RUMBLE_LENGTH 2→6`, GLSL const, comment). No active desync; parity still holds (anchor is a multiple of `2·3.0`). |
| 3 · §7 dash-period comment | **present** (verbatim) | now slightly more misleading (3 m period ⇒ 6 m cycle). Fix 2 still applies. |
| 4 · §6 `vertex_buffer` altitude mix | **present** (`lib.rs:183`) | anchor/window/breakpoint still inline; no helpers extracted. |
| 5 · §1 dash-anchor parity test | **present** (still absent) | no `cargo test` guards the Rust-side parity; 5fb54b8's period change rode on hand-care alone. |

## Verdict: **SHIP**

No BLOCKING findings. The merge's geometry, dash recovery, parity, sampling, windowing, and flash fix are all
provably correct (numerically reproduced + test-backed at `f85dbbd`). Five ADVISORY items, none gating; finding 1 is
already fixed at HEAD.

**Single most important LIVE fix (Fix 3, §1):** add the Rust unit test that pins `dash_anchor` parity-preservation.
It is the cheapest guard on the one invariant that is (a) correctness-critical, (b) only proven by hand today, and
(c) directly exposed to regression by exactly the kind of edit `5fb54b8` just made (changing the dash period). The
§6 `vertex_buffer` decomposition is the larger but lower-urgency cleanup.

## Fidelity ledger

- **C1, C2, C4, C5** — correctness reproduced numerically / by-construction against `git show f85dbbd:…` (refutation workflow). **FROM SOURCE.**
- **C3, C7** — reproduced by the reviewer: scratch worktree at `f85dbbd`, committed suite 10/10 green + 3 targeted probes green. **FROM SOURCE.**
- **`webgl.ts:221` §7 stale comment** — Clean Code Ch. 4 *Comments*, pp. 53-55; parent-diff confirmed `dashed` freshly stale. **FROM TEXT.**
- **`vertex_buffer` §6** — Clean Code Ch. 3 *Functions* / Stepdown Rule, pp. 67-69; parent-diff confirmed the commit aggravated the altitude span. **FROM TEXT.**
- **§8 DASH_PERIOD dup, §7 dash-period comment, §1 coverage** — PRINCIPLES.md §8/§7/§1; §1 downgrade per Part II §2. **FROM CACHE.**
- **Dropped candidates** — book verifiers re-read Clean Code Ch. 2/Ch. 4/Ch. 7 (`2.pdf`); each fails the squarely-supports test. **FROM TEXT.**

*Workflow note: of 8 refuter agents across 2 runs, 4 (the C3/C7 slots) drifted onto the repo's other review
infrastructure despite anti-drift guards. The orchestrator closed C3/C7 empirically rather than re-delegating. A
calibration lesson for the code-review workflow: claim-refuter agents need stronger isolation from in-repo review
artifacts (or the claim should be the only review-shaped text in their context).*
