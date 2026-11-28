---
reviewer: claude
subject: scenery-shape-equation (commit 9234581)
date: 2026-07-04
verdict: SHIP-SHAPE — 0 BLOCKING · 3 ADVISORY · 4 NOTE (1 raw finding refuted by its skeptic)
mode: independent
paired_with: none
---

# Principled Review — scenery equation-shape channel (`9234581`)

> **Independent review** (CODE_REVIEW.md I.2d) via the `principled-code-review` skill — Clean Code ·
> Clean Architecture · SICP, calibrated to CLAUDE.md / CODE_REVIEW Part IV (*the book sets severity,
> the project decides what to flag*). Run on Tiger's `/principled-code-review` after the feature
> committed. **Review-only** — findings reported with proposed diffs, **nothing applied**; dispositions
> are Tiger's. Distinct from the build's own self-review (which ran during implementation and caught
> the looped-`rem_euclid`-NaN BLOCKING pre-commit): this pass is the *book* lens on the committed diff.

## 1. Scope & method

Subject: **`9234581`** — the whole shape changeset (16 files, +2212/−48: `expr.rs` + tests, contract/
decode/engine shape machinery, studio editor + guards + banner). Docs commit `d5ae0cb` read for spec
context, not reviewed as code. Everything pre-existing (spring/keyframes machinery `c4fbb72`, the emit
walk, the studio store) is **co-resident** — out of scope by provenance.

Method: 3 book-lens finder agents (CC newspaper pass · CA SOLID/boundaries/Dependency-Rule · SICP
abstraction-barriers/state) → **one adversarial skeptic per finding** (reproduce against the commit ·
provenance · book-passage applicability · severity discriminator), all 14 agents completed (no
rate-limit casualties this run) → reconciled against the reviewer's own inline newspaper pass.
11 raw findings → 1 refuted → 10 confirmed → **7 unique** after dedup (two findings were discovered
independently by 2–3 lenses — convergence noted per finding).

## 2. The architecture read (CA) — clean

- **Dependency Rule holds, strengthened**: `expr.rs` enters as the *innermost* pure leaf (zero deps —
  not even crate siblings); `contract.rs`, `decode.rs`, `engine.rs` all point inward to it. No outward
  leak.
- **The decode-boundary-compiles-the-string decision is Humble-Object-clean**: the adapter *invokes*
  inner policy (`expr::parse`) and maps errors to its key convention; the grammar never leaks into the
  adapter, no TS parser twin exists (verified — the studio guards check container structure only).
- **SRP/validate growth**: the O10 family arrived as the extracted `shape_bad` beside `anim_bad`/
  `osc_bad` — the established per-family seam, `cargo`-testable at the exact rule.
- **OCP**: a new *function* is additive inside one file (closed enum, 4 co-located arms). A new
  *variable source* touches ~5 dispatch sites — accepted by the RFC's reserved-coupling design
  ("purely additive re-add"), with F2 below as the one site-pair that must not drift.

## 3. Findings (deduped; the book citation is the severity authority)

| # | Sev | Where | Finding (lens convergence) | Proposed fix |
|---|-----|-------|---------------------------|--------------|
| **F1** | **ADVISORY** | `apps/studio/lib/errors.ts:29` + `ObjectsPanel.tsx` tooltip | **The help advertises U+2212 (−) as an allowed operator; the tokenizer accepts ASCII `-` only** (bytes `e2 88 92` verified by hexdump; `tokenize` rejects any non-ASCII byte as `Syntax`). An author pasting a formula from Wikipedia/Wolfram — or copying the operator *from the tooltip itself* — gets rejected by a banner that re-displays the offending glyph as legal. Manifests **today** on the feature's own validator surface; still fails loud, internal workbench ⇒ ADVISORY not BLOCKING. *(CC ch7 — accurate error context.)* | ASCII `-` in both strings (2 chars), **or** alias U+2212→`-` in `tokenize` (3 LOC; friendlier to math-source paste — Tiger's call which). |
| **F2** | **ADVISORY** | `contract.rs:935` (`shape_bad`) × `engine.rs:724` (`shape_reach`) | **The per-source sampling grid `(lo, hi, N)` is spelled twice** — and the widening's `span_over(…)?` inside `filter_map` *silently skips an object's cull margin* the moment the copies diverge; its safety rests solely on the comment "Some — O10 validated finite". The RFC's own reserved coupling re-add edits exactly these span rows. Found **independently by all three lenses** (G5 · CA ch8 OCP · SICP §2.1 one-owner-per-representation); Part IV's parallel-twins carve-out covers behaviours (passes/strides/trigger loops), not a single cross-file *fact*. Correct today ⇒ ADVISORY. | Hoist one `pub(crate) fn sample_domain(binding, t, track_length) -> (f32, f32, usize)` beside the `SHAPE_*` consts in `contract.rs`; both sites call it — "one sweep, two facts" becomes *structural*, and the coupling re-add has one home. |
| **F3** | **ADVISORY** | `expr.rs:368` (`stack_depth`) | **The depth proof's `_ => {}` wildcard forfeits exhaustiveness on one half of the `Instr` twin interpreters.** `eval_expr` matches all 14 variants (a new variant is a compile error there); `stack_depth` — the *sole memory-safety license* for the unchecked `[f32; 16]` indexing — silently counts any future variant as depth-neutral. A push-class v2 variant (e.g. a `LoadProp` for the reserved coupling) would under-prove depth ⇒ `stack[16]` OOB panic on the hot path, the exact §3 catastrophe the fixed-stack design excludes. Both lenses that read `expr.rs` found it (G4 overridden-safeties · SICP §2.4 additivity). Correct today ⇒ ADVISORY. | Replace `_ => {}` with the explicit `Instr::Neg \| Sin \| Cos \| Sqrt \| Abs \| Exp \| Sign => {}` arm — zero runtime cost; every new variant then compile-errors in **both** interpreters until its arity is declared. |
| F4 | NOTE | `errors.ts:29` × `ObjectsPanel.tsx` tooltip | The allowed-grammar prose is hand-spelled twice on the TS side, ungated against `expr.rs`'s real token set — a v2 fn-set change strands stale help on the error-explanation path. *(C2.)* | One exported `EXPR_HELP` fragment interpolated into both strings. |
| F5 | NOTE | `expr.rs:203/226/234` | The `MAX_TOKENS` guard is re-spelled ×3 inside `tokenize` (the multi-char arms `continue` past the loop-bottom copy). *(G5/§20 — the author's documented [GAP].)* | Route every token through one capped-push closure. |
| F6 | NOTE | `ObjectsPanel.tsx` (`ShapeEditor`) | `if (value?.t) lastT.current = value.t;` **writes a ref during render** — benign today (idempotent from props, no transitions in the studio) but against React's documented render-purity rule. *(CC ch3 no-side-effects.)* | Stamp `lastT` in the `write()` event path (before `onChange(cleaned)`), not the render body. |
| F7 | NOTE | `engine.rs` (`PropTriggers.shape_t` vs the emit local `shape_t`) | **One identifier, two quantities**: the trigger slot holds the arm *timestamp* τ (seconds — the store's own grain: every slot holds τ), the emit local + `resolve_prop` param hold the resolved *parameter value* t (curve units). Same file, same `Option<f32>`. *(N4.)* | Rename the value side (`resolved_t` / `track_t`), keep the slot's grain-consistent name. |

**Refuted (the skeptic layer earning its keep):** the CC lens flagged the new decode-wasm tests for
re-spelling the JSON engine scaffold "against the file's extracted-closure precedent" — the skeptic
proved the precedent claim **inverted** (the parent file has ~8–12 *inline* scaffolds and exactly one
within-test closure; the new tests follow the real grain proportionally, `with_expr` mirroring
`base(osc)`). At most a whole-file DAMP-vs-DRY observation, owned by the co-resident file. Dropped.

## 4. Calibration record (what was correctly NOT flagged)

- `resolve_prop`'s 5th argument (the `shape_t` memo threading) — CC F-class by the book; evaluated
  and accepted: the alternative (a per-object context struct) buys nothing at one parameter, and the
  threading is what makes guarantee 13's memoization *structural*.
- The `konst` fail-soft backstop, the dev `debug_assert` domain tripwire, the lateral double-resolve,
  the doc-comment density, `pub` test-reach fields — all Part IV / ratified-OQ idioms; no lens flagged
  them (the up-front calibration held).
- Sub-threshold watch-items from the inline pass, recorded not filed: `span_over` names the input
  interval but returns the output value-span (doc disambiguates); the arm/reconcile shape-`t` blocks
  re-spell the per-prop three-way at site-count 2 (the `push_quad` skip-at-2 prior).

## 5. ② Harvest

No new `feedback_*.md` warranted — every confirmed finding maps to rules already written
(`PRINCIPLES §20` G5-drift, §18-adjacent naming, CC ch7 error accuracy); log **no-delta** per
CODE_REVIEW I.2e. One observation worth carrying: **the U+2212 class** (typographic glyphs in
user-facing strings that a byte-level parser rejects) is new *content* for review prompts on any
future text-input feature — noted here, not yet a standing rule (first occurrence).

## 6. Disposition & next step

All 7 findings are **fix-at-will** quality items — none blocks the RFC's in-review path; the D
comprehension debt (Q-P1..Q-P3) is unaffected. If Tiger wants the ①-fixes applied, the natural batch
is F1+F3 (2-line + 1-line, both close live-ish traps) and F2 (the one structural hoist) — say the word
and they land as a scoped `fix:` commit with the tripwire-relevant tests re-run.
