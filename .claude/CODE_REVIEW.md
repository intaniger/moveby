# Code Review Guideline — Interactive Resume

How to review code in this repo. Distilled from `PRINCIPLES.md` (the 30 book-derived
principles), `PRINCIPLES.calibrated.md` (per-§N author Status overlay), `AUTHOR_PROFILE.md` (how this author actually writes code), `CLAUDE.md`
(the project's calibration baseline), and the multi-agent review run on
`packages/wasm-engine` that produced `.claude/reviews/wasm-engine-review-20260607.md`.

---

## Part 0 — Prime directives

**Two prime directives, in tension — resolve them in this order:**

1. **The book is the standard.** Severity and the existence of a violation come from
   Clean Architecture / Clean Code / SICP as captured in `PRINCIPLES.md §1–§30`. A
   finding is not real because a reviewer dislikes the code — it is real because a
   named principle, backed by a cited chapter, says so.
2. **`CLAUDE.md` is the calibration baseline for *this* renderer.** It decides which
   book-blessed-but-locally-deliberate choices are *not* findings. When the generic
   principle and a `CLAUDE.md` rule appear to conflict, `CLAUDE.md` wins on
   calibration (what to flag here), the book wins on severity (how bad it is).

> **Do NOT import `AUTHOR_PROFILE.md`'s "Deliberate idioms — NOT defects" list.** That
> list describes the Go controller (`cd-compose-deployment`) and the Rust codemod
> (`swc-whitelabel`, Rust edition 2024) — *not* this WASM renderer. Note the codemod is
> the *same language* as the renderer (Rust); the reason not to import its idioms is the
> *domain*, not the language — a snapshot-test or `Errorable`-accumulator idiom that fits
> a TSX-scanning codemod is not automatically right for a per-frame GL renderer. Load
> `AUTHOR_PROFILE.md` only for the *general* authoring-personality signal (§ "Use Status
> as a heat-map" below). The renderer's own deliberate-idiom list is Part IV.

---

## Part I — The review state machine (`in-review` / the Tiger-Review loop)

> **Where to start.** Just running a review? The how-to is **Parts II–V** (the **Quick reference** at the end is the cheat-sheet). Part I is the RFC-mode *governance* machine — an **independent** review skips it entirely.

Parts II–V are *how Claude reviews*. This part is the **human-in-the-loop machine** an
RFC's review runs inside — the inner FSM of the outer SDLC `in-review` node (`CLAUDE.md`
§ "SDLC & RFC Lifecycle", entered by **T8**, exited by **T9**). It applies **only to an
RFC-triggered review**; an *independent* run (I.2d) is a one-shot pass of Parts II–V with
no machine.

### I.1 The spine — why a Tiger review (the delta is the signal)

The repo is built on one idea: **the delta between two mental models is the signal worth
capturing.** Session logs §6 capture the gap between Claude's first model and the
corrected one; `feedback_*.md` harden it into a rule; the Self-Review Policy makes Claude's
first draft a hypothesis. **A Tiger-authored review is that same epistemic event applied to
*review judgment*** — the gap between Claude's review and Tiger's.

So the machine produces **two outputs, not one**:
1. **Fixes** to the diff under review, and
2. **Durable calibration** — each generalizable disagreement teaches the *next* review (a
   **Part IV** do-not-flag entry, a **Part III** checklist row, or a `feedback_*.md`).

Output #2 is the point — a Tiger review isn't a third pair of eyes on one diff, **it teaches
the reviewer**, which is why the full two-track machine concentrates at the top of the
rigor ladder (I.2f), not on every change.

Settled framing (do not re-litigate):
- **Independent, not blind.** True blindness is impossible (Tiger sees the code; Claude
  can't unsee its own diff). The value is that **Tiger's judgment is independent ground
  truth** — do not claim "blind."
- **Claude's self-review IS its side of the pair.** The Self-Review Policy pass *promoted
  to a file* in `.claude/reviews/` is track C; Tiger's independent review is track T. No
  separate "paired" pass.
- **Authority rule (the tie-break spine):** **Tiger owns *what to flag here* (calibration);
  the book owns *how bad it is* (severity)** — a live extension of the two prime directives
  at the top of this document.
- **Primary subject = Claude-authored diffs.** Reviewing legacy / third-party code is a
  valid *secondary* use (independent mode, I.2d), not the spine.

### I.2 Settled design decisions

#### I.2a Two review tracks are *orthogonal* (statechart AND-state), not sequential
`claude-reviewed` and `tiger-reviewed` are **two independent regions**. T8 **forks** both;
either finishes in any order; concurrent; neither blocks. The only synchronization is the
**join barrier** (`reconciled`), guarded by *both regions done*.
- **Region C is an automatic entry action** — entering `in-review` launches the code-review
  **workflow** (I.2d); its completion is the event `c` that files the track-C review.
- **Region T is Tiger's manual review** (`t`) — *or* a **waiver** `t_skip` (I.2f).
- *Soft discipline (not enforced):* if Tiger reads Claude's file before writing his, the
  delta weakens from anchoring; the concurrent / Tiger-first path is delta-preserving.

#### I.2b Artifacts (the "tape")
- `.claude/reviews/<subject>-claude-<date>.md` — track C (the workflow's report).
- `.claude/reviews/<subject>-tiger-<date>.md` — track T (Tiger's independent review).
- Frontmatter: `reviewer: claude|tiger`, `subject:`, `date:`, `verdict:`, `paired_with:`, plus a track-T **`status:`** (`IN PROGRESS` | `complete`) — a track-T that is `IN PROGRESS` (or carries `verdict: pending`) is machine-evidently **`¬T`** (I.2h), so the join refuses `reconcile`.
- `wasm-engine-review-20260607.md` was an independent-mode run → back-label `reviewer: claude`.
- **`settle` artifact — the diff plan:** the grouped unified `git diff` (I.2e), written to a
  markdown file `.claude/reviews/<subject>-diff-plan-<date>.md` (one fenced `diff` code block
  per group — the diff is the content, not prose) and **presented for Tiger's review before it
  is applied** to the working tree.

#### I.2c Reconcile bucket → disposition (the heart)

| Bucket | Authority | Disposition |
|--------|-----------|-------------|
| **both flagged** | — | confirmed **defect** → fix (U5) |
| **only Claude flagged** | Tiger adjudicates | real miss → defect · else **false-positive** → harvest to **Part IV** (do-not-flag) |
| **only Tiger flagged** | Tiger is ground truth | **calibration-gap** → harvest to **Part III** row or a `feedback_*.md` |
| **severity conflict** | **book** breaks the tie | re-read the cited chapter (Part II §6) → **resolve** BLOCKING vs ADVISORY |

This table *is* the authority rule (I.1) made operational. *Vocabulary:* the severity-conflict
row's verb is **resolve** — deciding a severity is part of `adjudicate` (U4), **not** the
`settle` state (U5).

#### I.2d Track C is a WORKFLOW, dual-mode
The code review is a reusable **workflow** that **executes Parts II–V** (triage → adversarial
book re-read → synthesize; the 16-agent `wasm-engine-review-20260607.md` run is the working
template). **One workflow, two callers**, differing only in scope enumeration + the subject label:
- **RFC mode** — the **entry action** of `in-review`. Subject = the RFC's changeset (diff
  since `accepted`). Output is event `c`, wired INTO the fork/join machine.
- **Independent mode** — a standalone manual invocation. Subject = caller-specified (branch /
  path / whole-package per Part II §4's default). Produces a report and **stops — not in any FSM**.

**Boundary:** the workflow produces track C and halts — it cannot run reconcile/adjudicate
(a workflow can't block mid-run on Tiger's file or rulings). RFC-mode → the file feeds the
join; independent-mode → the file is a standalone report.

#### I.2e `settle` emits a grouped unified diff (outputs #1 + #2 in one artifact)
`settle` (U5) emits **one unified `git diff`**, grouped and labeled:
- **① source fixes** — defect fixes (+ test additions).
- **② calibration** — the harvested **Part IV** / **Part III** / `feedback_*.md` edits.

**Claude ALWAYS writes the diff plan to a file before applying it.** The grouped ①/② diff is
emitted to `.claude/reviews/<subject>-diff-plan-<date>.md` (I.2b) and **presented for Tiger's
review first** — the plan-before-apply gate (Core Principle 2: Tiger reads the trace before it
lands; nothing is applied silently). Only on his go-ahead is the diff applied to the **working
tree (uncommitted)** so the test gate is real; it is the **trace artifact for T9**. At `Ship`
(post-`approved`) the groups become **two commits** (① feature commit, ② "review-harvest"
commit); `Ship` commits them. No conflict with "review-only" — that governs the track-C
*workflow* (which only proposes), not `settle`.

**Harvest is generalizable-only:** `harvested* = calibration written ∨ logged "no delta"`.
So group ② is usually empty — present only when a *teachable* delta surfaced.

#### I.2f Waiver — rigor-ladder gated; explicit `t_skip`
- Gated by the **Self-Review Policy rigor ladder** (no new threshold):
  - **Tier 3** (geometry / projection / decode / untrusted-input): track T **mandatory** — no waiver.
  - **Tiers 1–2** (mechanical / ordinary code): waiver **allowed**.
- A waiver is an explicit **`t_skip`** token — never a timeout/default (so a busy Tiger can't
  *silently* degrade the machine into rubber-stamp mode). It satisfies the join with an
  **empty** Tiger review (`T = ∅`) and is **illegal at Tier 3**.
- **A waived review runs the same machine, degenerately:** with `T = ∅`, reconcile yields
  **only-Claude buckets** (no both / only-Tiger / severity-conflict). You still *adjudicate*
  Claude's solo findings; `settle` can emit ① fixes + ② Part-IV false-positive harvest — but
  **no Part-III calibration-gap** (that needs an independent track T). The weaker
  teaching-signal is why the waiver is confined to the low-risk tiers.

#### I.2g Review never goes backward
- **No `in-review → proposed`.** A design flaw found in review does **not** move the current
  RFC; it's captured as a **new `proposed` RFC** (fresh entry), while the current RFC settles
  its real defects and proceeds to `approved`.
- **Always-inline fixes.** Every defect-fix happens in the `U5′` self-loop; there is **no**
  kickback to `in-progress:N`. The comprehension guarantee is restored at **T9** (Tiger won't
  sign off on a trace he can't follow); `in-review` is also where any **T5-deferred** comprehension
  questions are finally answered — clearing the debt `D` that the outer T9 guard requires empty
  (`D=∅`, CLAUDE.md SDLC).
- **Net:** `in-review` exits only *forward* to `approved` (T9); the only loop is `U5′`. This
  keeps the outer FSM's δ unchanged (T10's re-plan domain stays `in-progress|verified`).

#### I.2h Track-T is *Tiger's* — a Claude scaffold is a TEMPLATE, and only Tiger's explicit declaration fires `t`

Two failures (2026-06-09 depth-test), both now **forbidden** — each destroys the very delta the two-track machine exists to capture (I.1):

1. **No voice-over.** When Tiger asks Claude to "generate a track-T file for me," Claude produces a **TEMPLATE awaiting Tiger's review** — the `Principle | Reasoning | Proposed diff` skeleton plus, at most, **explicitly-labelled `grounding (Claude)` corroboration** (a reproduced fact, a `file:line`). Claude must **NOT** assert findings, severities, dispositions, or a verdict **in Tiger's name** — those are Tiger's ground-truth *calibration* judgment (the authority rule, I.1); a Claude-authored disposition presented as Tiger's **fabricates** the signal the track exists to record. The scaffold's frontmatter is `status: IN PROGRESS`, `verdict: pending` until Tiger fills it.
2. **A file is not a finished region.** The mere **existence** of a `<subject>-tiger-<date>.md` does **NOT** fire `t` and does **NOT** satisfy the join. Region T completes **only when Tiger EXPLICITLY declares track-T complete** — `t` is Tiger's *word*, not a file's presence. A track-T marked `status: IN PROGRESS` / `verdict: pending`, or that says "more findings pending," is **`¬T`**: `reconcile` stays the partial-δ refusal (I.3), and Claude may **not** reconcile / adjudicate / settle / write a diff-plan off it (`[[feedback-no-settle-before-track-t-finished]]`).

**Operational rule:** after Claude files track-C and scaffolds any track-T, **STOP at `(C,¬T)`** and wait for Tiger's explicit "track-T done." Driving the machine past that on a scaffold is the same premature-apply trap as settling before review — one step earlier. (If Tiger never asked for a scaffold, Claude authors **no** track-T content at all.)

### I.3 The machine — `M_review` (final)

The inner machine of the `in-review` node. It exists **only in RFC mode**. A flat FSM can't
natively express "both regions must finish," so the fork is modelled as a **product automaton**
over the two regions' completion `(C?, T?)` — the same flat-δ style as the outer machine.

```
M_review = (Q, Σ, δ, q₀, F)

Q  = { (¬C,¬T), (C,¬T), (¬C,T), (C,T),  reconciled, adjudicated, settled }
q₀ = (¬C,¬T)                 instantiated by the outer T8 (implemented → in-review)
F  = { settled }             reaching it = the outer T9's "inner✓" guard
Σ  = { c, t, t_skip, reconcile, adjudicate, settle, refix }

  c       = Claude review file committed   (← the code-review WORKFLOW completing; the entry action)
  t       = Tiger DECLARES track-T complete (← Tiger, by his WORD — NOT a <subject>-tiger-<date>.md merely existing; a status: IN PROGRESS / verdict: pending file is still ¬T, I.2h)
  t_skip  = Tiger explicitly WAIVES his review   (legal only at rigor Tiers 1–2; illegal at Tier 3)

δ : partial — an undefined (q, σ) is a REFUSAL, not a no-op (same discipline as the outer machine)

  Uc1   δ((¬C,¬T), c)              = (C,¬T)
  Uc2   δ((¬C,T),  c)              = (C,T)
  Ut1   δ((¬C,¬T), t | t_skip)     = (¬C,T)          T = the review set (∅ if t_skip)
  Ut2   δ((C,¬T),  t | t_skip)     = (C,T)
  U3    δ((C,T),   reconcile)      = reconciled      ← JOIN: reconcile defined ONLY at (C,T)
  U4    δ(reconciled, adjudicate)  = adjudicated     Tiger rules contested findings; book breaks ties
  U5    δ(adjudicated, settle)     = settled         [diff applied ∧ test✓ ∧ harvested*] → emits ①/② diff
  U5′   δ(adjudicated, refix)      = adjudicated      (self-loop — the ONLY fix loop)

  harvested*  =  calibration written  ∨  logged "no delta"          (generalizable-only)
  NO edge to `proposed` and NONE to `in-progress:N`: review never goes backward (I.2g).
```

Three load-bearing properties:
- **The join is a partial-δ refusal.** `reconcile` is defined *only* at `(C,T)` — you can't
  reconcile until both regions are done. Same trick as the outer T4 refuse-rule.
- **`c` and `t`/`t_skip` commute.** From `(¬C,¬T)`, either order reaches `(C,T)` — the
  "independent, any order, neither blocks" decision (I.2a) made formal. `(¬C,T)` is the
  *delta-preserving* path (Tiger files before reading Claude's).
- **`U5′` loops on `adjudicated`, not `settled`.** A red re-test doesn't change the verdict —
  the finding is still a defect — so you re-*execute* (refix), you don't re-*judge*. The
  decision is made once (`adjudicate`); the discharge may iterate (`settle`/`refix`).

```
 outer T8: implemented ─► in-review
                            │ entry / launch code-review WORKFLOW   (→ will emit  c )
                            ▼
                        (¬C,¬T) = q₀
                        │      │
                     c  │      │  t / t_skip       (concurrent · commutative · neither blocks)
                        ▼      ▼                   t_skip legal only at Tiers 1–2 (waiver)
                     (C,¬T)  (¬C,T)
                        │      │
              t/t_skip  │      │  c
                        ▼      ▼
                       (C,T) ──────── join satisfied; reconcile defined ONLY here  (T = ∅ if waived)
                            │ U3 reconcile   — Claude diffs the two files into buckets (I.2c)
                            ▼
                       reconciled
                            │ U4 adjudicate — Tiger rules contested findings; book breaks severity ties
                            ▼
                       adjudicated ◄─┐
                            │        │ U5′ refix (re-test red → keep fixing; ALWAYS inline)
                            │ U5 settle  [diff applied ∧ test✓ ∧ harvested*]  → emits grouped ①/② diff
                            ▼
                        settled = inner✓
                            │ outer T9: settled ∧ D=∅ ∧ Tiger approves
                            ▼
                        approved   (exits in-review)
```

**Who drives each event:** `c` = the workflow (auto) · `t` = Tiger · `t_skip` = Tiger (Tiers
1–2) · `reconcile` = Claude (mechanical diff into buckets) · `adjudicate` = Tiger + the book ·
`settle` = Claude (fix + harvest) + the test gate · `approve` (T9) = Tiger. That split *is* the
spine (I.1): Tiger owns calibration, the book owns severity.

### I.4 Status & next steps (the machine is specified; not yet built)

- The `code-review` **workflow** (I.2d) is **speced but not built** — the
  `wasm-engine-review-20260607.md` run is its working template. Build it as a reusable saved
  workflow (`Workflow({name:'code-review', args:{mode, subject}})`); dry-run independent mode
  against `wasm-engine` to reproduce that report.
- Producer artifacts: the review **frontmatter convention** (I.2b) — **DONE** (in use on every review
  file: `reviewer · subject · date · verdict · paired_with`); the **Reviews index** — **DONE** as
  `.claude/reviews/_index.md` + a MEMORY.md pointer (one row per review/diff-plan + harvested
  calibration — built there, *not* as a `CLAUDE.md` table, to match the Session-Logs/Feedback→MEMORY.md
  convention). The **`tiger-review` template** (same `Principle | Reasoning | Proposed diff` shape, *not*
  bound to cite book pages — Tiger's review is the human ground-truth of calibration) — its **authoring
  discipline is now I.2h**: Claude may scaffold the skeleton + explicitly-marked `grounding (Claude)`
  corroboration on Tiger's request, but every finding / severity / disposition / verdict is **Tiger's**,
  and the file stays `status: IN PROGRESS` until Tiger declares it complete. First exercised (and the
  voice-over failure mode caught) on `depth-test`, 2026-06-09.
- The `M_review` δ above is **not yet wired into `CLAUDE.md`'s** SDLC section — its "Review is
  a nested machine" binding rule points here. Wire the formal δ in only on Tiger's explicit say-so.
- Parked until the loop has run a few times: Tiger-as-adversarial-verifier; Tiger meta-reviews
  Claude's *review* for Part V anti-patterns.

---

## Part II — The Review Playbook (process)

### 1. The core loop: cached triage → adversarial book re-read → synthesize

The review that works is **hybrid**, not "read everything from the books every time":

```
A. Enumerate scope          (git ls-files; exclude build/config/generated)
B. Triage off the cache     (run every PRINCIPLES.md check → CANDIDATE findings)
C. Re-read the book ONLY for BLOCKING or BORDERLINE candidates  (confirm/refine/drop)
D. Synthesize               (dedup, drop, order, one report + fidelity ledger)
```

- **B is cheap and full-coverage.** `PRINCIPLES.md` already carries each principle's
  Review check, its intrinsic tag, and its `Source:` line. Triage every in-scope line
  against all 30; mark each candidate `confirm` (cache reasoning suffices) or
  `borderline` (could be a deliberate idiom / hinges on a nuance the summary lacks).
- **C is expensive and targeted.** Only re-read a book chapter when the finding is
  `[BLOCKING]` (always confirm before blocking a merge) or `borderline` (re-read to
  settle the call). Clear-cut `[ADVISORY]` findings stand on the cache — say so.
- A **clean file is a good result.** Return zero findings rather than manufacturing
  noise. On a curated codebase the dominant failure mode is *false positives*, not
  misses.

### 2. Severity comes from the Tag, not from adherence — and the re-read can downgrade

`PRINCIPLES.md` separates two axes; keep them separate:

- **Tag** = intrinsic severity. `[BLOCKING]` (correctness, safety, durable-state,
  security, load-bearing architectural erosion) vs `[ADVISORY]` (design quality /
  maintainability). A badly-violated principle keeps its tag.
- **Status** (`[STRONG]`/`[INCONSISTENT]`/`[GAP]`) = how well *the author* follows it
  across the two reference repos. This is **not** severity — it is a *heat-map of
  where to look harder* (see §3 below).

A principle's Tag can be intrinsic *and* a finding can be BLOCKING on project calibration
alone — don't conflate the two. §12's BLOCKING is **intrinsic** (the seam / Humble-Object
principle itself). What CLAUDE.md's seam row (+the §8 gate) adds is a **project-calibrated coverage gate**
layered on top ("cover the riskiest geometry"), so a *finding* may be BLOCKING purely on
that gate. When you re-read the book to confirm such a finding, distinguish a **book
violation** from a **project-gate miss**: if the cited chapter does not itself mandate the
specific thing flagged, it is a project-policy note, not a book-BLOCKING defect —
**downgrade it to ADVISORY and say why.** In this session, *both* §12 findings were
coverage-gap findings tagged BLOCKING on project calibration, then downgraded to ADVISORY
because Clean Code Ch. 9 (FIRST) governs test *cleanliness*, not branch coverage, and
Clean Architecture Ch. 23 (Humble Object) was already satisfied by the existing seam.

### 3. Use Status as a heat-map — weight the `[GAP]` principles

`AUTHOR_PROFILE.md` predicts where this author reliably slips (its Status axis lives in `PRINCIPLES.calibrated.md`). The `[GAP]` principles —
**§18 Names**, **§20 DRY (Name the Combination)**, **§21
Comments / no dead-comment-code** — are under-served *wherever they apply*. The
`[INCONSISTENT]` principles (§1, §7, §8, §10, §12, §15, §19, §25) are live disagreements the author resolves both
ways. Spend proportionally more attention there.

> Empirical confirmation from this session: of 7 surviving findings, **4 were §18 (names ×2)
> or §20 (DRY ×2)** — two of the three `[GAP]` principles (§21 didn't fire). The heat-map is
> real; trust it.

### 4. Scope discipline — review the source, not the scaffolding

In scope: tracked **`.rs` source** (read entry-point → core → leaf:
`lib.rs` → `track.rs`/`polyline.rs`/`camera.rs` → `vec.rs`/`consts.rs`/`utils.rs`).

Out of scope, always exclude even when tracked:
- `Cargo.toml`, `Cargo.lock`, `package.json`, `.gitignore` — config, not principle targets.
- `target/`, `pkg/`, `*.wasm`, wasm-bindgen glue — build output / generated.
- The **GLSL "no `if/else` in fragment shaders"** rule (`.claude/DO_AND_DONTS.md`) applies
  **only if** shader source appears as a string literal inside a `.rs` file. No inline
  shader string ⇒ out of scope for a Rust-package review.

### 5. Fan-out shape (when running it multi-agent)

This is a small package (~1558 LOC) — one careful agent can hold the whole thing. When
you do fan out (e.g. via the `Workflow` tool), the shape that worked:

- **Ownership-by-location.** One reviewer per file; each reads the *whole* package for
  context but reports only findings whose violating line lives in its file. Prevents
  the same issue being counted by two reviewers.
- **Whole-package principles get a dedicated cross-cutting agent.** §8 ("does the suite
  cover the *riskiest* geometry — painter's order, near-clip, decode?") cannot be judged
  from any single file, so it falls through the per-file cracks unless one agent owns it.
- **Verify streams per-candidate.** Each BLOCKING/borderline candidate gets its own
  adversarial book-re-read agent; these run as the reviews land (pipeline, not barrier).
- **Synthesize once at the end** — dedup, drop, order, emit.

### 6. Adversarial verification — the book is the standard, default to REFINE/DROP

When re-reading a chapter to settle a finding, be a skeptic, not a rubber stamp:

- If the chapter text does **not squarely support** flagging *this specific code*,
  default to **REFINE** (narrow/correct the framing) or **DROP** — do not CONFIRM on a
  plausible-but-unsupported reading.
- **Never fabricate page numbers.** If you cannot locate the chapter, set
  `from_text = false`, say so, and fall back to explicit cached judgment.
- Locate a chapter → exact PDF page index with the tested recipe (books live in
  `.claude/resources/`: `1.pdf` = Clean Architecture, `2.pdf` = Clean Code, `3.pdf` =
  SICP):

  ```sh
  # First hit ≈ Table of Contents; the chapter BODY is a later hit followed by prose.
  pdftotext -layout .claude/resources/<N>.pdf - \
    | awk -v RS='\f' 'tolower($0) ~ /<lowercased heading phrase>/{print NR}'   # NR = 1-based PDF page
  # Then read the passage as text (cheap, exact — no image render):
  pdftotext -f <first> -l <last> -layout .claude/resources/<N>.pdf -
  ```

- Record every confirmed finding's provenance in a **Fidelity ledger**: FROM TEXT
  (book + pages re-read) vs FROM CACHE (`(from PRINCIPLES.md)`). The ledger is the
  anti-hallucination check — a `[BLOCKING]` finding that survives only on the summary,
  not the pages, must not stay BLOCKING.

### 7. Verify a finding before reporting or fixing it (a finding is a hypothesis)

`feedback_verify_review_finding_before_fixing.md` is binding: reproduce a correctness
claim against the actual source before it drives a verdict or a diff. Prefer a
**numerical / by-construction proof** over a screenshot, especially for a *negative*
("this does not overlap", "this window stays < 2π"). Never reason about depth ordering
without checking screen-space overlap first.

> This session's one BLOCKING finding (the `polyline.rs` varint panic) was confirmed by
> reading lines 42–78 directly and constructing the triggering byte (`_` = 0x5F ⇒
> `b = 32`, not `< 32` ⇒ the loop re-reads `bytes[i]` past the end). A prior session had
> already added a *different* truncation guard, so the claim was not assumed — it was
> reproduced.

### 8. The deliverable — review-only, one report

- **Review only.** Do **not** edit, stage, commit, or push the reviewed source. Propose
  diffs; the author applies them. (Writing the *report* to `.claude/reviews/` is the
  deliverable, not a code edit — that's fine.)
- One markdown table, rows ordered **by file, then BLOCKING before ADVISORY**:

  | Principle | Reasoning | Proposed diff |
  |---|---|---|

  - **Principle** cell: `` `[Short Name]` `` · `` `[BLOCKING]`/`[ADVISORY]` `` · `path:line`.
  - **Reasoning**: root cause + *why* it violates the principle; cite book + chapter +
    pages for text-confirmed findings, mark `(from PRINCIPLES.md)` for cache-only ones.
  - **Proposed diff**: in the author's idiom (Part IV). ≤4 changed lines inline as a
    unified diff with `path` + `@@` context; longer → `Fix N ↓` in the cell and the full
    ```` ```diff ```` block labelled `Fix N` below the table.
- Top: a **Scope line** (how enumerated, files reviewed, files excluded, ~LOC, which
  PDFs were present) and a 2–3 line **Methodology note** (hybrid triage + targeted
  re-read; the calibration reconciliation of Part 0).
- Bottom: a **Verdict** — `SHIP` / `SHIP WITH FIXES` / `DO NOT SHIP` + the single most
  important fix — and the **Fidelity ledger**.

---

## Part III — The Principle Checklist (what to check, per principle)

The leverage-first set, mirroring `CLAUDE.md`'s Core Principle 3 (book-derived principles) table. Each row: the
renderer-specific review-check, the intrinsic tag, and the `PRINCIPLES.md §N` to
re-read when confirming. Order matches CLAUDE.md (the `[GAP]`/`[INCONSISTENT]` ones the
author actually slips on first; the `[STRONG]` one last).

| # | Check in *this* renderer's terms | Tag | Re-read |
|---|----------------------------------|-----|---------|
| **§8** | Is GL/WASM-boundary code a thin shell with projection/integration/decode math behind pure `cargo test`-able fns? Does the suite (FACT A/B, polyline) cover the **riskiest** geometry — painter's order, near-clip, decode? A gap here is a *coverage* finding, not a *test-style* one. | [BLOCKING] | §8 |
| **§19** | Does any fn named/used as a query mutate to produce its answer (the pop-then-push "peek")? Is per-frame mutable state confined to the one ring-buffer seam, or scattered? | [BLOCKING] | §19, §1 |
| **§7** | Does a decode/sample/parse failure surface as a `Result`/`Option`/explicit error across the WASM→JS seam — or get swallowed as a truncated/empty-as-success buffer that renders blank? Any `panic!` reachable on the per-frame hot path or from untrusted JS input? (test-context FACT A/B panics are exempt — Part IV.) | [BLOCKING] | §7 |
| **§10** | Is a value's data reached through *its own* selectors, or via train-wreck chains (`a.b().c().d()`) / direct writes to another struct's fields? | [BLOCKING] | §10 |
| **§25** | Does every statement in a fn sit at one altitude, or does frame/track policy tangle with low-level float-twiddling in one body? Is `track→sample→project→emit` expressed as small composable steps? | [ADVISORY] | §25, §13 |
| **§18** | Any misspelled variant/field/error string (a typo ossifies — every later ref copies it, a grep misses it)? A leading `_` on a field that is actually read/serialized? A bare, recurring numeric threshold that should be a searchable named const? A comment that now *lies* about the code (stale κ values, "worst case s=300")? | [ADVISORY] | §18 |
| **§20** | Is the same multi-step shape (κ-extraction `match`, the `center ± right·W` edge formula, a projection/emit prelude) re-spelled at several sites instead of hoisted into one named fn / a closure parameterized by the differing step? | [ADVISORY] | §20 |
| **§11** | Is WASM geometry/projection a pure deterministic fn of (track, player state)? Any iteration-order- or time-dependent output in the vertex/projection path that would break the FACT A/B guards? | [BLOCKING] | §11 |

The remaining principles (the `[STRONG]`/where-applicable set — §2, §3, §4, §5, §6, §14, §16, §17, §24, §26, §27, §28) rarely fire on this renderer — but check them when the change touches their
domain (e.g. §13 one-reason-to-change when a fn crosses ~50 lines; §5/§6 if a module
starts importing a framework/lib type into the geometry core). **Two more are
leverage-worth, not "rarely-fired"**, and are easy to miss because they sit outside the
CLAUDE.md Core Principle 3 table: **§15 (ISP/CRP, `[INCONSISTENT]`)** — flag a single fat
conversion/interface every caller pulls in wholesale — and **§21 (Comments / no
dead commented-out code, `[GAP]`, in the §3 heat-map)** — flag any disabled
implementation parked behind a `// TODO:` (a short forward-pointer comment is fine; a
commented-out code block is not). Re-read the matching `PRINCIPLES.md §N` before flagging.

### Rust craft rules (from `.claude/DO_AND_DONTS.md` — reviewer checklist)

These are `§10`/`§18`/`§20` made concrete for Rust. Flag a violation; they are the
author's stated idiom, so the *correct* form is also the expected fix shape:

- **Struct methods over free fns** — an operation *on* a type is an `impl` method
  (`q.dot(forward)`), not `dot_v3(q, forward)`. When extracting a struct to its own
  module, mark the struct **and its fields** `pub`/`pub(crate)`.
- **Name fns after the domain operation**, not a lifecycle role or generic verb:
  `integrate_arc`/`integrate_track` (same verb, different scope), never `precompute_*`,
  `compute_*`, `get_*`, or a name that understates the return (`arc_position` for a fn
  that also returns θ).
- **`use std::f32::consts as math;`** — aliased everywhere, never inline-qualified.
- **No single-letter *struct fields*** — `arc_length`, not `s`, even when `s` is the
  textbook symbol. (Idiomatic short *loop* indices like `i` are fine — the rule is about
  fields, which are read cold.)
- **No stored derived data** — if a field is always computable from another
  (`right = (cosθ, −sinθ)` from `heading`), compute it on demand via a method.
- **No constant-as-field** — a field that never varies across instances
  (`half_width: 4.0`) is a `const`, not a field.
- **Type names describe what the type IS**, not its role — `TrackPoint`, not
  `TrackSample`/`Entry`/`Record`.
- **Drop return values no caller uses** — if every call site `_`s a tuple slot, remove
  it from the return type.
- **Name intermediates in multi-step derivations** — `TAN_75_DEG` then
  `CAMERA_DEPTH = 1.0 / TAN_75_DEG`, never a bare `0.2679491924`. Keeps the chain
  traceable line-by-line (the trace-every-line veto, Core Principle 2).
- **Inline a single-use thin wrapper; don't widen the API for it.** A method that (a) has exactly
  one call site, (b) is a thin combinator over an existing operation — *not* a §10 data-selector that
  hides a type's representation — and (c) is pinned by no test, belongs **inlined at that call site**,
  not on the type's public API; the one-abstraction-level (§25) win it bought is preserved inline.
  **Carve-outs — do NOT flag:** (i) §10 data-selectors on public types (`edge`, `curvature`,
  `right_x`, `tangent_x`): §10 *wants* these reachable, and the "operation on a type is an `impl`
  method" idiom keeps them `pub`; (ii) anything a `tests/` integration crate calls — those are
  **separate crates**, so they need full `pub` (not `pub(crate)`); see the Part IV `tests/`-location
  idiom. Visibility is the *secondary* lever: a kept method with no cross-module/test consumer may
  simply be private (cf. `Camera::right()`). (wasm-batch track-T T2: `Camera::project_quad` — one
  call site, a thin wrap of `project`, no test — is the clean instance, inlined by T2. It is *not* a
  visibility tweak: the method is removed, not privatised.)

### Simplify-lens depth — probe below whole-function merges (`/simplify`)

When running the `/simplify` emit-geometry / validation lenses (or any "is this minimal?" pass), "the whole
functions are genuinely different" is **not** where probing stops — that was the roadside-objects court's
**lens-gap**: track-C declared the Rust emit "clean / genuinely-different shapes" and missed a class of wins
Tiger's pass surfaced. Probe four more axes before calling a region minimal:

- **Shared sub-primitives** inside otherwise-different fns — the 2-triangle winding `corners[0,1,2,0,2,3]`,
  identical across three diverging emits (`push_quad`).
- **Nesting depth** — `emit_field_into` ran 4-deep; a bucket-bookkeeping shell + a per-span helper flattens it.
- **Comment-density triplication** — a ~38%-comment module with three near-identical SAFETY/why blocks is a
  LOC win (one canonical explanation + terse per-instance pointers).
- **Derived fields** — fields that are pure fns of other fields — *but* mind the per-frame-read caveat: a
  memoization read on the hot path (even a dev `debug_assert`) stays a field
  (`feedback_per_frame_dev_assert_recompute.md`).

The lens set was thorough on the axes it ran; the gap was the axes it didn't run. (roadside-objects-simplify
diff-plan §2, 2026-06-19.)

---

## Part IV — Settled decisions / deliberate idioms — NOT findings (this renderer)

This is the renderer's *own* do-not-flag list (the replacement for AUTHOR_PROFILE's
two-repo — Go controller + Rust codemod — list). Flagging any of these is a false positive. On a codebase with 24 codified
principles and multiple prior review sessions, **re-litigating a settled decision is the
single largest false-positive risk** — arm every reviewer with this list up front.

- **Raw WASM + raw WebGL, zero graphics libraries — intentional.** It buys minimal
  time-per-frame and minimal memory footprint. **Never** propose Three.js/Babylon/p5/any
  higher-level library as "simpler." If a shortcut trades memory or frame-time for code
  simplicity, name the tradeoff and let the author decide — don't file it as a defect.
- **Test-context `panic!` / asserts are exempt from §7.** The FACT A/B regression
  guards `panic!`/assert at test time by design (CLAUDE.md's fail-loud row carves this out). §7
  targets the per-frame hot path and the WASM→JS decode seam, not the test module.
- **Positional variant tuples carry position** (`SegmentKind(f32)`-style) — a deliberate
  design from `session_log_20260604_getsegments.md`. Don't flag a variant carrying a
  field as "should be a struct."
- **`cargo test` assert-style unit tests behind a pure seam are the strategy** — FACT
  A/B plus the track/polyline/camera asserts (CLAUDE.md's seam row) are the gate; there is *no*
  `insta`/snapshot harness in this package (verified: zero `insta` references, 51
  `assert_eq!`/`assert!` sites), so do **not** import swc-whitelabel's "snapshots are the
  sole strategy, don't expect `assert_eq`" idiom — that is the codemod's idiom, not the
  renderer's. The §8 *coverage* question still stands: the suite must reach the riskiest
  geometry (painter's order, near-clip, decode) — coverage ≠ test count.
- **Unit tests live in `tests/` (separate integration *crates*), not `#[cfg(test)] mod` blocks in
  `src`.** Deliberate (the src→`tests/` migration; `lib_test.rs`/`polyline_test.rs`/`track_test.rs`).
  Its consequence is load-bearing for *visibility* review: geometry internals are `pub` — and
  JS-irrelevant fields are `#[wasm_bindgen(skip)] pub` (`Engine::position`, `Engine::samples`) —
  **solely so the separate test crate can reach them** (`Engine::sample`, `integrate_arc`, `decode`,
  `xz_to_segments`; their doc-comments say so). Do **NOT** flag such a `pub` / `skip pub` as §10/§6
  over-exposure or a minimize-public-surface violation — it is the deliberately-accepted cost of
  testing geometry behind the §8 pure seam from a *separate crate*. (This is the `tests/`-reachable
  carve-out the Part III "inline a single-use thin wrapper" rule names; and it is why "mark `pub` when
  extracting" is about cross-**crate** test reach, not only parent/child module visibility.)
- **`// TODO`-gated future work is fine only if it is not dead commented-out code.** §21
  forbids parking a built feature as commented-out lines. A short forward-pointer TODO is
  fine; a disabled implementation block is a finding.
- **An active dev-tuning toggle is NOT §21 dead commented-out code.** A parked alternate value
  swapped in place during tuning — demonstrably flipped across commits (e.g. `from_polyline`'s
  `velocity`: `50 → 16.666667 → 20 → 40` over `9416c1d`/`196c506`/HEAD + a working-tree flip) — is the
  author's deliberate affordance, not a disabled *implementation block*. Do **not** flag the parked
  `// velocity: …` line (§21) nor §18-name the active literal: const-extraction's friction is exactly
  what the toggle avoids, and `from_polyline` is the demo entry point, not shipped geometry. (The §21
  bullet above still bites a parked *feature*; a *tuning scalar's* alternate value is the carve-out.)
  Settled rfc-hills reconcile, 2026-06-13 (Tiger: "just leave a little mess there, it's fine").
- **Deliberately-parallel twins are not a §20 duplication to merge — the cleanup is relocation, not collapse.**
  The field↔scenery render passes, the two character-identical vertex shaders, and the separate
  `FIELD_FLOATS_PER_VERTEX`/`SCENERY_FLOATS_PER_VERTEX` strides (`consts.rs`: "a future change to one stride
  can't silently shift the other") are parallel on purpose. Do **not** flag the parallel shader bodies or the
  twin strides as a duplication to collapse — a merge asserts them identical forever. The scaffolding *around*
  the twins (a bind primitive, construction setup) DRYs freely; inline clutter is fixed by **relocation** (the
  six shaders → `engine-binding/src/shaders/*.glsl`) or **encapsulation** (sibling `RoadPass`/`FieldPass`/
  `SceneryPass` under `SceneRenderer`), never by collapsing the twins. (roadside-objects court; see the
  `DO_AND_DONTS.md` twin-symmetry rule + `feedback_twin_boundary_dry_vs_relocate.md`.)
- **A standard combinator with zero crate precedent, and a parameterized test under `#[track_caller]`, are not
  findings.** "We've never used `.transpose()` here" is not a violation — a standard, behaviorally-identical
  combinator (`Option<Result> → Result<Option>`) *establishes* precedent; don't flag it as obscure. A
  parameterized test helper is fine once `#[track_caller]` restores the fired-scenario report; don't flag it as
  a Core-Principle-2 traceability loss. "No precedent" / "too dense to trace" are priors, not vetoes
  (`feedback_no_precedent_not_a_veto.md`).

Excluded-from-scope (Part II §4) — `Cargo.*`, `package.json`, `target/`, non-inline shaders.

---

## Part V — Reviewer anti-patterns (lessons from the 2026-06-07 run)

- **Re-litigating settled decisions.** The dominant noise source on a curated codebase.
  If `CLAUDE.md` or `.claude/DO_AND_DONTS.md` bless it, it is not a finding — full stop.
- **Letting a project's BLOCKING tag masquerade as a book violation.** Separate
  "project gate" from "book principle". Two §12 findings were correctly downgraded this way.
- **Reporting an unreproduced correctness claim.** A panic/overlap/ordering claim is a
  hypothesis until reproduced against the source (Part II §7).
- **Dedup-blind reporting.** Symmetric cross-file DRY (the same extraction seen from two
  files) gets double-counted — dedup by `(principle, file:line)` before synthesis.
- **Mis-citing the principle.** This run flagged `lerp`'s `#[wasm_bindgen]` as a §12
  Humble-Object violation; the book pages *bless* a pure extracted fn behind a thin
  boundary. The smell (an unused export widening the JS surface) was real but belonged to
  a footprint/YAGNI concern, not the cited chapter. Cite the chapter that actually fits,
  or drop it.
- **Manufacturing findings to look thorough.** Zero findings on a clean file is the
  correct, honest result.

---

## Quick reference — running a review

```
1. git ls-files <package> | grep '\.rs$'        # enumerate scope
2. read entry-point → core → leaf, build the model
3. triage every PRINCIPLES.md §1–§30 check → candidates (mark confirm | borderline)
4. drop anything Part IV blesses                # calibrate to CLAUDE.md, NOT AUTHOR_PROFILE
5. for each BLOCKING or borderline:
     - reproduce correctness claims against source   (Part II §7)
     - pdftotext-locate + read the cited chapter      (Part II §6)
     - CONFIRM / REFINE / DROP, default to REFINE/DROP
6. dedup, order by file then BLOCKING-first, emit the table + verdict + fidelity ledger
7. review-only: propose diffs, do not edit/commit
```

*Related: `PRINCIPLES.md` (full principle text + book sources), `PRINCIPLES.calibrated.md`
(per-§N author Status overlay), `AUTHOR_PROFILE.md` (authoring personality / heat-map),
`CLAUDE.md` (Core Principle 3) +
`.claude/DO_AND_DONTS.md` (Do/Don'ts) = calibration baseline, `.claude/reviews/`
(past review reports),
`feedback_verify_review_finding_before_fixing.md`.*
