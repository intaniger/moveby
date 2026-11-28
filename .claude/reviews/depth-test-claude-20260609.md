---
reviewer: claude
subject: depth-test (commit da340ad)
date: 2026-06-09
verdict: SHIP WITH FIXES — 1 ADVISORY (bundled test, clippy/§18), no BLOCKING; depth-test core SHIP 0 findings
paired_with: depth-test-tiger-20260609.md
---

<!--
  Track-C report — Claude's code-review WORKFLOW run (CODE_REVIEW.md Part I, track C; the I.2d
  multi-agent workflow, not the inline shortcut). Re-run on Tiger's request "as if under T8 again."
  Workflow run: wrrpa8vjm (7 agents, ownership-by-location → adversarial-verify → synthesize).
  SUPERSEDES the earlier inline track-C pass. Joins track-T (depth-test-tiger-20260609.md) at reconcile.
-->

## Track-C report (workflow run `wrrpa8vjm`)

**Scope** — Subject: commit **`da340ad`** ("feat(ai): `gl.enable(gl.DEPTH_TEST)` instead of painter order"), which landed the depth-test RFC **plus** two bundled files. Reviewed the **7 changed code files** (Part II §4 — excludes `dist/` generated wasm, `Cargo.*`, `bun.lock`, and the `.md` docs/board):

| File | Role | Verdict |
|---|---|---|
| `engine-binding/src/webgl.ts` | depth-test: GL state + shader (`u_scaleNear/Far`, `depthNdc`, `gl_Position.z`, `w=1`) + cached uniforms | **SHIP** (0) |
| `wasm-engine/src/consts.rs` | depth-test: `SCALE_NEAR/FAR` + the pure `depth_ndc` seam | **SHIP** (0) |
| `wasm-engine/src/lib.rs` | depth-test: `Engine::depth_bounds()` + `.rev()`→near→far flip | **SHIP** (0) |
| `wasm-engine/tests/depth_test.rs` | depth-test: the cargo gate | **SHIP** (0) |
| `wasm-engine/tests/lib_test.rs` | depth-test: FACT A/B + planar-module deletion + import trim | **SHIP** (0) |
| `wasm-engine/tests/real_world_test.rs` | **bundled** (not depth-test): new real-data elevation smoke test | **SHIP WITH FIXES** (1 ADVISORY) |
| `apps/web/scripts/encoded-elevation.mts` | **bundled**: encoded-elevation producer (already SHIP'd at `6e7ece4`) | **SHIP** (0) |

**Methodology** — Multi-agent **ownership-by-location** (one reviewer per file, each reads the whole change for context but reports only its file), each running CODE_REVIEW.md Part II triage off the `PRINCIPLES.md` cache, calibrated to `CLAUDE.md`/Part IV, armed with the depth-test deliberate-design context. Correctness claims reproduced by-construction (Part II §7); the lone finding reproduced via `cargo clippy`. Verify phase (adversarial book re-read) was a no-op — zero BLOCKING/borderline candidates survived triage, so nothing needed confirming against a chapter (Part II §1 step C: clear-cut ADVISORY stands on cache).

**Findings**

| Principle | Reasoning | Proposed diff |
|---|---|---|
| `[Names — spell similar concepts consistently / clippy::unnecessary_map_or]` · `[ADVISORY]` · `real_world_test.rs:86` (bundled, not depth-test) | The lockstep-dedupe predicate uses `.map_or(true, \|l\| …)` where the idiom is `.is_none_or(\|l\| …)`. **Reproduced**: `cargo clippy --tests` emits `clippy::unnecessary_map_or` (on-by-default) with that exact autofix. Two non-BLOCKING layers: (a) the repo's de-facto clippy-clean-before-settle convention (observed in session logs, *not* a codified `CLAUDE.md` gate — rests on convention); (b) a **§18 consistency miss** — the source this test mirrors, `polyline.rs:122`, **already uses `is_none_or`** for the byte-identical predicate, so the test diverges from the idiom it copies. Clean Code Ch.2 (p.20) mandates *consistency*, not the specific API → ADVISORY craft parity, not a book-BLOCKING defect. Test passes; behaviour identical (`None => true` ≡ `is_none_or`). | `Fix ① ↓` |

**Fix ①** — `real_world_test.rs:86` (the clippy autofix)
```diff
--- a/packages/wasm-engine/tests/real_world_test.rs
+++ b/packages/wasm-engine/tests/real_world_test.rs
@@ the lockstep-dedupe predicate
-            .map_or(true, |l: &(f64, f64)| {
+            .is_none_or(|l: &(f64, f64)| {
                 (l.0 - xz[i].0).hypot(l.1 - xz[i].1) >= 1e-9
             });
```

**Blessed non-findings** (triaged across all 7 agents, dropped with cause — armed so reconcile / a future review doesn't re-file; Part IV / Part V #1):
- **depth-test core, 0 findings.** The GLSL `depthNdc` ↔ Rust `depth_ndc` **sync-mirror** (constants single-sourced via `depth_bounds`→uniforms; only the 1-line formula mirrored because GLSL can't call Rust) — the `DASH_*` idiom, **not §20**. The GLSL shell is **honestly** un-unit-testable; the seam (`depth_ndc`) **is** cargo-pinned (`depth_test.rs`) — **not a §8 gap**. `clamp()` is branchless (no GLSL `if`). The `getUniformLocation`→`uniform1f` no-null-guard is **safe by construction** (a uniform feeding `gl_Position` can't be dead-stripped) and outside §7's decode-seam scope. The comment rewrites correctly retire every claim the change falsified (no §18/§21 lie).
- **`Engine::depth_bounds(&self)` ignoring `self` — NOT a finding** (workflow ruled it a settled idiom; track-T independently *flagged-then-ACCEPTED* it). It's the wasm-bindgen instance-method idiom (`engine.depth_bounds()`) + the file's struct-methods-over-free-fns convention; the §18 constant-as-field rule governs *fields*, not receiver-ignoring methods. Flagging it = Part V #1 re-litigation. **Both tracks converge: keep it.**
- **FACT A/B + `planar_road_needs_no_depth_buffer` deletion** = correct coverage **migration** (the depth buffer subsumes the painter's-order no-op proof; the deleted module's own SCOPE note pre-declared its expiry). `cargo test` green after (5/5 `lib_test`, 2/2 `depth_test`).
- **`encoded-elevation.mts`**: the `da340ad` diff is **~100% Prettier reformat** over already-SHIP'd code (the one semantic token, `<T>`→`<T,>`, is a parse-identical no-op). Not re-litigated (Part V #1).
- **`real_world_test.rs` otherwise clean**: test-context `assert!`/`unwrap` are §7-exempt; the `enu`/`dedupe` re-derivations mirror *private* `polyline.rs` fns across the test-crate boundary (the blessed `tests/` idiom, like the GLSL mirror); the lockstep dedupe is a *purposeful* divergent copy.

**Verdict — SHIP WITH FIXES.** The **depth-test conversion is SHIP, zero findings** across its 5 files — a clean, RFC-faithful change with the riskiest geometry behind a cargo-pinned seam + char-diff. The lone ADVISORY is a trivial clippy/idiom-parity fix in a **bundled** test file that rode in on the commit.

**Fidelity ledger** — All dispositions **FROM CACHE** (`PRINCIPLES.md` §7/§8/§11/§18/§19/§20/§21/§25 + Part IV); **no book chapter re-read** (zero BLOCKING/borderline survivors — the depth-map correctness was settled by *numerical* proof + char-diff, the stronger check). The one ADVISORY's clippy claim was reproduced directly via `cargo clippy --tests`. One agent's done-gate advisor call was rate-limited; it fell back to inline by-construction verification (logged).
