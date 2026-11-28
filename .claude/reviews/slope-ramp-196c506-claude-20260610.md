# Track-C Code Review — slope-ramp (196c506)

```yaml
reviewer: claude
subject: slope-ramp (196c506)
date: 2026-06-10
verdict: SHIP WITH FIXES
paired_with: slope-ramp-tiger-20260610.md
```

## SCOPE

- **Enumeration**: `git diff 9416c1d 196c506` (commit 196c506 "feat: soft-hills implemented" = the slope-ramp RFC implementation; parent 9416c1d = hills). The review target is the COMMIT, not the working tree (working-tree drift excluded per Part II §4).
- **In-scope source reviewed** (`.rs`): `packages/wasm-engine/src/{track.rs, polyline.rs, consts.rs, lib.rs}` + the whole test suite via a dedicated §8 coverage agent (`tests/{track_test.rs, polyline_test.rs, real_world_test.rs}`).
- **Excluded (Part II §4)**: `.claude/tasks/{_index.md, slope-ramp.md}`, `CLAUDE.md` (docs/board), `Cargo.*`, non-inline shaders, and all working-tree drift.
- **Approx LOC of the diff**: ~190 source lines + ~250 test lines changed.
- **Book PDFs actually opened during verification** (inferred from surviving findings' `fromText`): Clean Code (`.claude/resources/2.pdf`) — Ch.2 "Use Searchable Names" (p.53–55), Ch.4 "Comments" / Misleading & Commented-Out Code (p.55, p.63–68), Ch.17 G25 (p.300–301, p.331–332); cross-checked against `PRINCIPLES.md` (§18 Names L461, §21 Comments L539) and `CODE_REVIEW.md` Part III §18 (L434) + Part IV (no blessing for bare epsilons / disabled-value comments).

## METHODOLOGY

Multi-agent fan-out: one reviewer per in-scope `.rs` file plus a §8 cross-cutting test-seam agent → adversarial per-finding verification with targeted book re-read (default disposition REFINE/DROP, never blanket CONFIRM) → synthesis. Each surviving candidate was reproduced by-construction against `git show 196c506:<file>` (and, for telescoping/secant claims, a `fractions`-exact rational proof on a non-uniform fixture). Part 0 calibration reconciliation applied throughout: **the book sets severity** (Clean Code / PRINCIPLES.md), **CLAUDE.md + CODE_REVIEW.md Part IV set what-to-flag-here** — on conflict, Part IV decides what is a finding, the book decides how bad it is.

## FINDINGS

Rows ordered by file, then BLOCKING-before-ADVISORY. No BLOCKING findings. Dedup by (principle, file:line).

| Principle | Reasoning | Proposed diff |
|---|---|---|
| **Named Threshold** · [ADVISORY] · `src/track.rs:155` | §18 (Clean Code Ch.2 "Use Searchable Names" p.53–55; CODE_REVIEW.md Part III §18). The new ramped-vs-flat gate `let ramped = r.abs() > 1e-6;` spells a bare `1e-6`. Reproduced: the literal `1e-6` now recurs across **FOUR** semantically-distinct sites — track.rs:112 (curvature straight-vs-arc), polyline.rs:229 (the hand-dup curvature one), track.rs:155 (this slope-rate gate), and lib.rs:321 (`span > 1e-6` zero-length-span guard). The candidate's "THIRD" undercounts by one. Line 155 is a genuinely-distinct *slope-rate* epsilon that only coincidentally shares the value — which is exactly why it needs its own searchable name. ADVISORY (§18 intrinsic Tag; a searchability/craft concern, not a gate or determinism miss; Part IV blesses no bare epsilon). | Inline (≤4 lines): see **Fix 1**. **Scope-narrowed**: own ONLY line 155. Do NOT rename the curvature sites (track.rs:112 / polyline.rs:229) here — hills' OPEN track-C Fix 2 already owns those under `STRAIGHT_CURVATURE_EPSILON`; re-proposing a different name for an unsettled finding is the Part V re-litigation hazard. Cross-reference and reconcile at the joint (C,T) settle once Tiger's hills track-T lands. |
| **Comment Must Never Lie** · [ADVISORY] · `src/polyline.rs:194-195` | §21 — **re-cited from the candidate's §18** (verified §18=Names, §21=Comments against PRINCIPLES.md; the backing chapter, Clean Code Ch.4 "Misleading Comments" p.55/p.63, *is* the §21 chapter). The Stage-3b comment's factual outcomes are all true (slope is C¹; rise telescopes to net e_last−e_first; absolute offset cancels), but its CAUSAL claim — "the secant's ½Δe₀ + ½Δe_last endpoint terms exactly cancel the per-edge trapezoidal deficit" — misattributes the mechanism. Reproduced by exact-rational proof (e=[0,3,7,2,10], L=[2,5,3,4]): each interior vertex's `ḡ_j·½(L_{j−1}+L_j)` reduces EXACTLY to `½(e_{j+1}−e_{j−1})` because the length-weighted secant *denominator* cancels the trapezoid half-weights; the interior then telescopes and the endpoint half-terms are leftover *boundary* terms — not a "deficit cancellation." The phrase "per-edge trapezoidal deficit" has no mathematical referent (the per-edge deficits −1/2, −45/16, 93/112, 22/7 sum to nothing the endpoint terms cancel). On a line-by-line-traceability codebase (Core Principle 2) a comment teaching the wrong *why* of a load-bearing invariant costs the tracer. ADVISORY: code is correct and ships; misattributes a *why*, not a wrong action; §21 is the under-served craft tier, not a BLOCKING gate. | Multi-line: see **Fix 2**. Also re-tag the finding header §18→§21. Exact wording is Tiger's call (math verified above). |
| **Dead Commented-Out Code (+§18 magic number)** · [ADVISORY] · `src/lib.rs:105-106` | §21 (Clean Code Ch.4 Commented-Out Code p.63–68; Part IV "a disabled-value comment is a finding, a forward-pointer TODO is not"). The commit parks `// velocity: 16.666667,` (a disabled value, no forward-pointer) above the new active `velocity: 20.0,`. Companion §18: `20.0` is a bare player-speed magic number while consts.rs names every other tuning constant. Both live on two adjacent lines, one field, one contiguous edit → ONE finding per [[feedback-dont-oversplit-colocated-findings]]. **Provenance correction (load-bearing)**: reproduced against git, the values **ROTATED in THIS commit** — at 9416c1d the active value was 16.666667 and the dead line was `// velocity: 50.0,`; 196c506 flipped 16.666667 to commented, deleted `// 50.0`, and introduced the *new* literal `20.0`. So this is **FRESH at 196c506**, NOT a stale carry-forward to discount: the current dead comment and current magic number did not exist at the parent. (The hills review flagged the *then-different* values against a different, still-UNSETTLED commit — nothing was fixed, nothing is re-litigated.) The candidate's "do NOT double-count against hills / carried-forward" synthesizer note is materially wrong and is corrected here. ADVISORY. | Inline (≤4 lines): see **Fix 3**. |

### Fix 1 — `src/track.rs:155` (+ `src/consts.rs`)

```diff
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@
 pub const SEGMENT_LENGTH: f32 = 0.5;
+/// Below this |slope_rate| a segment is treated as constant-slope (no parabolic ramp,
+/// so it keeps hills' closed form and the straight-merge). Distinct from the curvature
+/// straight-vs-arc epsilon (see hills Fix 2, STRAIGHT_CURVATURE_EPSILON) — same value,
+/// different meaning; named separately so each is grep-searchable to its intent.
+pub const RAMP_EPSILON: f32 = 1e-6;
--- a/packages/wasm-engine/src/track.rs
+++ b/packages/wasm-engine/src/track.rs
@@
-        let ramped = r.abs() > 1e-6; // a ramp makes y quadratic ⇒ it must tessellate (no straight-merge)
+        let ramped = r.abs() > RAMP_EPSILON; // a ramp makes y quadratic ⇒ it must tessellate (no straight-merge)
```

### Fix 2 — `src/polyline.rs:194-195` (comment-only; wording is Tiger's call, math verified)

```diff
--- a/packages/wasm-engine/src/polyline.rs
+++ b/packages/wasm-engine/src/polyline.rs
@@
-    // (Stage 4a), so the slope is continuous across every boundary (C¹ — no crease) AND the rise still
-    // telescopes to net: the secant's ½Δe₀ + ½Δe_last endpoint terms exactly cancel the per-edge
-    // trapezoidal deficit. None ⇒ all-zero tangents ⇒ slope = slope_rate = 0 (flat road, hills-identical).
+    // (Stage 4a), so the slope is continuous across every boundary (C¹ — no crease) AND the rise still
+    // telescopes to net: with the length-weighted secant, each interior vertex's tangent times its
+    // combined half-edges (ḡ_j·½(L_{j−1}+L_j)) reduces to exactly ½(e_{j+1}−e_{j−1}) — the secant
+    // denominator cancels the trapezoid weights — so the interior telescopes and the two endpoint
+    // half-terms ½(e1−e0)+½(e_{n-1}−e_{n-2}) complete the sum to e_last−e_first.
+    // None ⇒ all-zero tangents ⇒ slope = slope_rate = 0 (flat road, hills-identical).
```

### Fix 3 — `src/lib.rs:105-106` (+ optional `src/consts.rs`)

```diff
--- a/packages/wasm-engine/src/lib.rs
+++ b/packages/wasm-engine/src/lib.rs
@@
-            // velocity: 16.666667,
-            velocity: 20.0,
+            velocity: INITIAL_SPEED_MPS,
--- a/packages/wasm-engine/src/consts.rs
+++ b/packages/wasm-engine/src/consts.rs
@@
+/// Demo starting speed (m/s). Tuning value, not geometry.
+pub const INITIAL_SPEED_MPS: f32 = 20.0;
```

Minimum confirm-grade action if Tiger keeps the raw literal as deliberate in-flight demo tuning: delete only the dead `// velocity: 16.666667,` line (the §21 half is book-backed and Part-IV-confirmed; the §18 const extraction is the optional polish).

## VERDICT

**SHIP WITH FIXES.**

**The new slope-ramp geometry is correct — zero geometry findings, and that is the honest result.** The vertical math was reproduced by construction: the ramped branch's `y = y0 + g0·u + ½·r·u²` is the exact parabolic vertical curve, the per-step left-endpoint slant `surf += √(1+g(u_prev)²)·(u−u_prev)` is exact at `ds`, the `slope_rate==0` else-branch is bit-for-bit identical to hills' closed form (preserving the straight-merge and the byte-identical k=0 regression), the per-vertex length-weighted secant is C¹ across every boundary, and the importer's net-rise telescopes exactly to the decoded `e_last − e_first` (rational proof). No correctness, determinism, CQS, fail-loud, or representation-leak defect survived verification.

All three surviving findings are **ADVISORY craft items** (two §18/§21 searchable-name/comment, one §21 dead-comment). **Single most important fix: Fix 1** — name the new `1e-6` slope-rate threshold (`RAMP_EPSILON`), narrowed to track.rs:155 only and reconciled with the OPEN hills curvature-epsilon finding at the joint settle.

**Carried-forward label correction**: the lib.rs:105 velocity commented-out line is **NOT** a stale carry-forward from hills' review to discount — git proves the values rotated in this commit, making the finding fresh and fully applicable at 196c506. It is, however, **Tiger's demo-tuning, not slope-ramp geometry**, and is the lowest-stakes of the three.

## FIDELITY LEDGER

**Surviving findings — FROM TEXT (book + pages) vs FROM CACHE:**

| Finding | FROM TEXT (verified during this review) | FROM CACHE |
|---|---|---|
| §18 NamedThreshold `track.rs:155` | Clean Code Ch.2 "Use Searchable Names" p.53–55; Ch.17 G25 p.331–332; CODE_REVIEW.md Part III §18 (L434) + Part IV (no blessing) — re-read this session | — |
| §21 Comment Must Never Lie `polyline.rs:194-195` | Clean Code Ch.4 "Misleading Comments" p.63 + "inaccurate comments… delude and mislead" p.55 (`.claude/resources/2.pdf`); PRINCIPLES.md §18 (L461, Names) vs §21 (L539, Comments) — opened to correct the candidate's §18→§21 mis-citation | — |
| §21 DeadCommentedCode `lib.rs:105-106` | PRINCIPLES.md §21 quoting Clean Code Ch.4 Commented-Out Code p.63–68; §18 quoting Ch.17 G25 p.300–301; CODE_REVIEW.md Part IV (disabled-value-is-a-finding) | reviews/_index.md:51 + rfc-hills-9416c1d-claude-20260610.md (provenance cross-check, **overridden** by fresh git reproduction) |

**Dropped (false positives, one line each):**
- **§25 OneAbstractionLevel `track.rs:170-171`** — DROP. Fix A (helper for surf/u_prev) is structurally unsound (both accumulators are read in the post-loop advance L208-209); Fix B (`fn slant(g)`) is contraindicated by §20's own Don't (name-restates-body extraction of a single expression, PRINCIPLES.md L531). The body is one altitude (stateful left-endpoint Riemann sum), and the `ramped` branch is a load-bearing feature (byte-identical k=0). The candidate self-rated leans-DROP; on reproduction it lands fully DROP. No edit.
- **§8 TestBehindASeam `real_world_test.rs:164`** (importer→integrate composition untested on real data) — DROP. Vertical math is curvature-independent, so the composition has no interaction term; the property is already implied by (real-route C¹, tested) + (quadratic integration, synthetically tested). Guards glue where there is no glue → YAGNI / Part V manufactured-thoroughness. Part IV §8 "coverage ≠ test count" covers the class. No edit.
- **§8 TestBehindASeam `real_world_test.rs:184`** (near-tautological C¹ assert) — DROP. The real teeth (a wrong secant rule) are caught by the net-rise telescoping check (L189, 3.0 vs 2.5) and the worked-fixture literal-secant pins (polyline_test.rs:603-605); the flagged C¹ line is a redundant-but-correct structural/index guard (max jump 0 for correct AND wrong tangents alike). Reproduced harmless-redundant = non-defect, not a coverage hole. No edit.
