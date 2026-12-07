# CLAUDE.md — moveby: the method, the coding conduct, and the project

This file has three parts.

1. **§1–§9: the method.** How to write a plan. How a plan moves through states. The plain-language
   rule. Reference attachment. Knowledge keeping. Degraded mode. This part is the portable method,
   unchanged. Source: interactive-resume, `.claude/portable/CLAUDE.md` at commit `d1e54d6`.
2. **§A: coding conduct.** Four rules for the code itself. Source: the `CLAUDE.md` of
   `multica-ai/andrej-karpathy-skills` (MIT).
3. **§10: the project.** The test commands, the architectural commitments, the surfaces, the review
   procedure, the craft rules, and the knowledge of moveby.

Do not delete §1–§9. Do not change the state machine. §10 belongs to this project. Change it when the
project changes.

---

## 1. Adopt — the files this method expects

Create these before the first plan. The method reads and writes them.

| Path | Required | Purpose |
|------|----------|---------|
| `.claude/tasks/` | yes | One markdown file per plan (RFC). Prose only. |
| `.claude/tasks/_index.md` | yes | The **board**. The single source of truth for scheduling state. |
| `.claude/tasks/_template.md` | yes | The section skeleton every new plan copies. |
| `<memory>/MEMORY.md` | yes | The memory index. One line per memory file. Loaded each session. |
| `<memory>/session_log_*.md` | yes | One log per working session. |
| `<memory>/feedback_*.md` | yes | One durable rule per file, extracted from owner feedback. |
| `.claude/FOUNDATIONS.md` | optional | Domain knowledge cards. Add it when the project has a hard domain. |

`<memory>` is whatever directory the agent harness persists. Keep every memory file in one directory.

**One more thing is required: an automated test command.** Name the exact command in §10 — the test
command, the lint command, the build command. The lifecycle depends on it. A project with no
runnable test command cannot use the `verified` state honestly.

The word **gate** has exactly one meaning in this file: a condition a phase must pass to exit. There
are two of them, and no others — the **test gate** and the **comprehension gate** (§3.3).

---

## 2. Roles

Two roles exist. Keep them separate.

- **The owner** — the human. The owner decides. The owner holds the pen on scope, on design forks,
  and on every state transition.
- **The agent** — the AI. The agent researches, writes plans, builds, verifies, and keeps documents
  current.

### The asymmetry

The agent **never** does these things:

- Fire `approve` (T3) or `begin` (T4). Approval is the owner's word, not an inference.
- Defer a comprehension question on its own initiative.
- Open review (T8) unasked.
- Resolve an Open Question by picking the option it prefers.

The agent **is encouraged** to do these things without asking:

- Edit a plan document that went stale. Fold in a resolved answer. Correct a wrong `file:line`.
- Consolidate a plan document that grew a stack of update banners.
- Write a session log and a feedback file at the end of a session.
- Report a defect it finds in its own earlier work.

**The rule in one line: documents are the agent's to keep current. State transitions are the
owner's.** After a document edit, show the diff. The owner must be able to trace it.

---

## 3. The plan document (RFC)

### 3.1 When a plan is required

Write a plan before you implement a **feature**, a **behaviour change**, or a **refactor that moves
code across a module boundary**.

Do not write a plan for a typo fix, a comment, a rename inside one file, or a mechanical edit the
owner asked for directly.

An order to build is **not** permission to build without a plan. If the owner says "build it now"
and no plan exists, write the plan first. Then build.

### 3.2 The sections

Copy `_template.md`. Every plan has these sections, in this order.

| Section | Contains | Test of a good one |
|---------|----------|--------------------|
| **Summary** | The problem, the decision, the accepted cost. One short paragraph. | A reader can decide whether to read further. |
| **Context** | What exists today. Why it is not enough. File paths. An ASCII diagram for any spatial or data-flow claim. | A reader who never saw the code can follow it. |
| **Decision** | The chosen approach, in 2–4 sentences. The verdict, not the argument. | A reader who wants only "what did we decide" can stop here. |
| **Architecture** | The options considered. The chosen one, marked. The reason each other option lost. | Every rejected option states why it lost. |
| **Implementation Plan** | Phases, in dependency order. Each phase declares its two gates. | See §3.3. |
| **Requirements** | Functional and non-functional checkboxes. | Each item is observable. |
| **Non-goals** | What this plan could do but will not do, and why. | Scope creep has a written wall. |
| **Open Questions** | Unresolved forks. Each one framed as a decision the owner owes. Write *None* when empty. | The owner can answer each one without reading the code. |
| **Constraints** | Hard rules this plan must not break. Cite the file each rule comes from. | Each constraint has a source. |
| **References** | The sources this plan stands on. See §6. | Each load-bearing domain claim has one. |

**Build `_template.md` from this table.** Write one heading per row, in this order, with the Contains
column as an HTML comment under each heading. A new plan then starts with the obligations already in
place.

The plan holds **prose only**. Status, priority, phase number, dependencies, and the write-set live
on the board (`_index.md`). Never put scheduling state in the plan document. Two homes for one fact
produce two different facts.

### 3.3 Phase design

A phase is the unit of build and the unit of trust.

**Size rule: one phase, one MVP.** Make each phase small enough that the owner can trace it line by
line. Make it large enough to produce a testable result. If a phase cannot be tested, it is not a
phase — it is half of one.

Each phase declares two gates:

1. **The test gate (objective).** A machine-checkable pass condition. Name the exact command and the
   exact test name. "It works" is not a test gate.
2. **The comprehension gate (subjective).** At the phase boundary the agent asks the owner **one
   unpredictable question, three lines or shorter**. The owner must answer it correctly.

Write both gates into the phase text **before** you build the phase.

**The comprehension question tests tracing, not calculus.** Ask what a specific line does. Ask what
breaks if a value changes. Ask which branch runs for a given input. Do not ask the owner to compute
a derivative. Do not ask a yes/no question — the owner can pass a yes/no question without reading
anything.

### 3.4 The write-set and collisions

Every plan declares, on its board row, the **set of files or surfaces it rewrites**. This is its
write-set.

Two plans that hold the same surface cannot run at the same time. Record the collision on the board
before the second plan starts, not after two edits conflict.

Name your surfaces once, in a legend at the top of the board. Keep the set small and closed. A
surface is a group of files that change together, not one file.

### 3.5 Well-formedness — four conditions

A plan is **not well-formed** until all four hold. A plan that is not well-formed cannot be
approved.

1. **Every load-bearing domain claim carries a reference.** See §6. A claim with no source becomes
   an Open Question, not an assertion.
2. **The prose meets §5** (ASD-STE100).
3. **Every phase declares both gates**, with the test gate named exactly.
4. **Open Questions is complete.** Every fork the agent noticed is listed. A fork the agent silently
   chose is a defect in the plan, not a decision.

---

## 4. The lifecycle

The plan moves through a state machine. The board's **Status** column holds the current state.

### 4.1 States

Eight states. Six flat, two indexed by phase number `N`, where `K` is the phase count.

```
proposed → answered → accepted → in-progress:N → verified:N → implemented → in-review → approved
```

- `proposed` — written, not approved. Open Questions may be open.
- `answered` — the owner answered the Open Questions. The agent has not folded them in yet.
- `accepted` — approved to build. **This is the end of planning.**
- `in-progress:N` — phase `N` is being built.
- `verified:N` — phase `N` passed both gates.
- `implemented` — every phase is verified.
- `in-review` — under review. **The review procedure is out of scope for this file.**
- `approved` — terminal.

### 4.2 The transitions

```
δ : (state, event) → state          A pair that is not listed is a REFUSAL, not a no-op.

T1   (proposed,      answer)                = answered
T2   (answered,      fold)                  = proposed
T3   (proposed,      approve) [OQ = ∅]      = accepted          ── ends PLAN
T4   (accepted,      begin)                 = in-progress:1
T5   (in-progress:N, pass)                  = verified:N
T5'  (in-progress:N, fail)                  = in-progress:N     (self-loop)
T6   (verified:N,    next)    [N < K]       = in-progress:(N+1)
T7   (verified:K,    finish)                = implemented
T8   (implemented,   open)                  = in-review
T9   (in-review,     approve) [review ✓ ∧ D = ∅] = approved     ── TERMINAL
T10  (in-progress:N | verified:N, replan)   = proposed          (re-plan in place)

guards
  OQ = ∅    No Open Question is open.
  pass      test ✓ AND comp ✓
  fail      NOT test ✓ OR NOT comp ✓
  test ✓    The test gate is green. NEVER deferrable.
  comp ✓    The owner answered the ≤3-line question — OR the owner explicitly deferred it,
            which books the question into the debt D.
  D = ∅     No deferred comprehension question is unanswered.
```

```
   ┌──────────┐   T1  owner answers      ┌──────────┐
   │ proposed │ ───────────────────────► │ answered │      PLAN
   │          │ ◄─────────────────────── │          │
   └──────────┘   T2  agent folds in     └──────────┘
        │ ▲
        │ └── T10  re-plan in place, from in-progress:N or verified:N
        │
        │ T3  owner approves   [guard: OQ = ∅]
        ▼
   ┌──────────┐
   │ accepted │   end of PLAN
   └──────────┘
        │ T4  begin  —  REFUSE this event from every other state
        ▼
   ┌───────────────┐ ◄── T5'  self-loop: test red, or wrong answer
   │ in-progress:N │ ◄── T6   N < K, continue at phase N+1        IMPLEMENT
   └───────────────┘
        │ T5  test ✓ AND comp ✓
        ▼
   ┌────────────┐ ── T6  ──► in-progress:(N+1)   when N < K
   │ verified:N │ ── T10 ──► proposed            on a design flaw
   └────────────┘
        │ T7  N = K
        ▼
   ┌─────────────┐
   │ implemented │
   └─────────────┘
        │ T8  owner asks for review
        ▼
   ┌───────────┐   REVIEW — the procedure is out of scope
   │ in-review │
   └───────────┘
        │ T9  review ✓  AND  D = ∅  AND  owner approves
        ▼
   ┌──────────┐
   │ approved │   TERMINAL  →  ship from here
   └──────────┘
```

### 4.3 Binding rules

These rules control behaviour. Read them before you drive any transition.

**R1 — T4 refuse-rule.** `begin` is defined only at `accepted`. If asked to implement a plan in any
other state, **refuse and say why**. An unreviewed plan is not implementable. Explicit owner
approval at T3, with Open Questions resolved to *None*, is the only door out of planning.

**R2 — T5 dual gate.** A phase exits only when **both** gates pass. The test gate is green,
**and** the owner answered the comprehension question correctly. Failing either gate is the T5'
self-loop: fix the code, or explain again and ask again. Never start phase `N+1` on an unverified
phase.

**R3 — Deferral is the owner's call, never the agent's.** The owner may defer a phase's
comprehension question. The owner may defer per phase, or as a standing order over a whole build
("build every phase continuously; I will do comprehension at review"). A deferred phase advances on
the test gate alone. Three limits hold:

- The agent still **asks** the question at the phase boundary, and **books it into the debt `D`** on
  the board. The question stays concrete and answerable later.
- **`test ✓` is never deferrable.** The test gate is green at every phase. No exception.
- The agent **never** defers on its own initiative. With no explicit owner order, R2 is in force.
  One exception exists: **§9, degraded mode**, where no owner is reachable to give the order. The
  debt `D` still grows, and the plan still cannot reach `approved`.

Deferral does not weaken the comprehension requirement. It **relocates** it. T9 requires `D = ∅`, so
every deferred question is answered before the plan is approved.

**R4 — T10 re-plan in place.** A design flaw found during a build sends the plan back to `proposed`.
Revise the same document — there is no `superseded` state. The revised plan may renumber its phases.
After re-approval, the build restarts at the phase the revised plan declares. Phases the re-plan
invalidated are gone, and any deferred questions they booked drop with them.

**R5 — `in-review` is a black box.** This file does not define the review procedure. Define one in
§10, or make the state a single owner check. Keep the state itself. T9 requires the owner's explicit
approval **and** `D = ∅`.

**R6 — `approved` is terminal. Shipping is after it.** Commit, merge, and deploy after `approved`.
The plan stays `approved`. There is no `shipped` state.

**R7 — Priority is not a transition.** Priority is a board column. A lower number means higher
priority. The scheduler is **non-preemptive**: change the active plan only at a phase boundary, at
`implemented`, or at `approved`. Never abandon a phase in the middle for a more urgent plan.

**R8 — The executive order.** A terse imperative from the owner ("implement it now") can compress
T3 and T4 into one event, with a standing deferral over every phase. Two conditions must **both**
hold:

1. The design fork is closed. Either the plan shows `OQ = ∅`, or the owner just picked an option
   from a menu.
2. The message is a direct, unambiguous order to build. Not a question. Not "what do you think".

If either condition is missing, **do not self-invoke this pattern**. That would break R3.

An executive order compresses the transitions. It never waives the plan document (§3.1) and never
waives the test gate.

---

## 5. Plain language — ASD-STE100

**Rule: write every plan document's prose in ASD-STE100 Simplified Technical English.**

ASD-STE100 is a controlled English standard from aerospace maintenance documentation. It exists so a
reader under load reads once and understands once.

### 5.1 What it means in practice

- Short sentences. One clause each.
- Active voice.
- Imperative mood for instructions.
- One approved meaning per word. Do not use one word for two ideas in one document.
- No chained subordinate clauses.
- No two independent clauses joined by a semicolon. Use two sentences.
- No long noun chains.

### 5.2 Scope

**Applies to:** the prose of a plan document — Summary, Context, Decision, Architecture, Non-goals,
Open Questions, Constraints. Also applies to a written answer to a genuine question from the owner.

**Does not apply to:**

- **Code identifiers, file paths, commands, and `file:line` citations.** These stay exact. The rule
  governs the prose around a fact, never the fact.
- **Board notes.** The board has its own dense, abbreviated convention. It serves scanning many rows
  at once. Do not rewrite board notes into STE-100.
- **User-facing published copy.** Marketing text, UI strings, and documentation for end users follow
  the product's voice, not this rule.

### 5.3 Not retroactive

The rule applies to new documents, and to any document you are already editing. Do not sweep an old
document into STE-100 only because the rule now exists. Touch an old document's register only when
you edit it for another reason.

### 5.4 The failure signature

Audit new prose against these four signs. Each one means the document is not well-formed:

- A long compound sentence.
- Passive voice where an actor exists.
- A trade-off buried in the middle of a paragraph.
- A word used with two different meanings in the same document.

**Where drift concentrates:** in text added fast, across several quick turns — an answered Open
Question, a scope change, a phase split. Re-read the **newly added** prose before you call the
document settled.

### 5.5 The structural companion

STE-100 controls the sentence. These five rules control the document. Use both.

1. **Concept before mechanism.** Say what the thing is before you say how it works.
2. **An ASCII diagram before any spatial or data-flow numbers.** The reader needs the shape before
   the measurements.
3. **Every "we chose X" names X's cost.** A decision with no stated cost is not a decision. It is an
   advertisement.
4. **Frame each Open Question as a decision the owner owes.** Give the options. Give each option's
   cost. Do not hide a fork inside prose.
5. **No dead taxonomy.** Do not list categories the document never uses again.

---

## 6. Reference attachment and grounding tiers

A plan makes claims about the domain. Each load-bearing claim needs a source.

### 6.1 The grounding tiers

Record which tier each source belongs to.

| Tier | What it is | How to use it |
|------|------------|---------------|
| **Tier 1** | A primary source the agent can open — a book in the repository, a specification, a paper. | Read the exact page. **Cite it by page or section.** Never paraphrase from memory. |
| **Tier 2** | A named authority the agent cannot open here — a standard, a well-known reference. | **Name it and cite it.** Never re-derive its result. |
| **Tier 3** | The project's own code, board, and memory files. | **Verify against the current tree** before you cite. A memory is a point-in-time observation, not live state. |

### 6.2 The well-formedness rule

**A plan that asserts a domain fact with no reference is not well-formed.** When you cannot back a
claim, do not assert it. Fold the gap into an Open Question.

This is the producer side. §6.3 is the consumer side.

### 6.3 The foundations document

For a project with a hard domain, keep one `FOUNDATIONS.md`. It holds the domain knowledge that
sharpens planning, before any code exists.

Write it as numbered **cards**. Each card has five parts:

| Part | Contains |
|------|----------|
| **Fundamental** | The transferable truth, grounded in a cited source. |
| **This project** | How this codebase realizes it. Verified against current code. Cite `file:line`. |
| **RFC hook** | **What a plan touching this concept must declare, and in which section.** |
| **Failure mode** | The specific mistake this card prevents. |
| **Source** | The tier and the exact citation. |

**The RFC hook is what makes reference attachment enforceable.** Without it, a foundations document
is a reading list. With it, a card states an obligation a plan must meet. The plan cites the card,
and the card says what the plan must declare.

Open the foundations document **first**, before you write a plan. Read the map, then read the one or
two cards your plan touches.

---

## 7. Knowledge keeping — five kinds of document, five rules

This is the part most projects get wrong. **The persistence rule differs per document kind.** Know
which kind you are editing before you edit it.

| Kind | Rule |
|------|------|
| **Plan / RFC** | **Current state.** It says what is true now, top to bottom. |
| **Board / index** | **Single source of truth for scheduling.** Update the row at every transition. |
| **Foundations** | **One home per fact.** Route to the fact; never copy it. |
| **Session log** | **History** — with one amendment rule. |
| **Memory leaf** | **One durable rule per file.** A point-in-time observation, not live state. |

### 7.1 Plan — current state, not a changelog

A plan document accumulates state across sessions. Do **not** keep that history inside the live
document as a stack of update banners and struck-through text.

- **One status section, dated.** Collapse every banner into one `## Status — latest (YYYY-MM-DD)`.
  State the current state, what shipped, where the build diverged from the plan, and the measured
  result. Put it at the top.
- **Delete struck-through text. Do not stack it.** Replace `old new` with `new`. If the change
  itself matters, write one line in the status section.
- **Resolve an Open Question in place.** A resolved question becomes its answer, or moves into the
  Decision section. It does not become a struck-through question with a note.
- **Trigger:** consolidate at any settle or ship boundary. Also consolidate the moment you notice
  two or more stacked banners. Do this without being asked.

The history is not lost. It is in version control, in the session logs, and in the review record.
Duplicating it inside the plan only rots — the old text and the new text drift apart, and the plan a
future reader needs is buried.

### 7.2 Board — the scheduling source of truth

One row per plan. Columns: **plan · status · priority · phase (`N` of `K`) · write-set ·
depends-on · collides-with · notes**.

- Update the row at **every** transition. A board that lags is worse than no board.
- Keep the debt `D` visible — the deferred comprehension questions, per plan.
- Before you trust a board row, **check it against version control**. The board records intent. The
  repository records fact. When they disagree, the repository wins, and you fix the board.
- The board is exempt from §5. Its dense style serves scanning.

### 7.3 Foundations — an orientation map, never a fact copy

When you consolidate content into an authoritative document, **do not copy facts it already owns**.

Inline an **orientation map** instead: what the thing is, plus routing pointers ("fact X → §N").
Leave every constant, formula, and line reference in its single home. Cross-link the source.

A second copy of a fact is a second thing to maintain. The two copies drift. The drift is silent.
This is exactly the failure an authoritative document exists to prevent.

**Also check the premise of an instruction to inline.** An instruction to "inline document X" claims
X holds current, non-duplicate content. Verify that claim first. When the claim fails — X is stale,
or the facts already live in the cards — say so plainly, ship the map, and offer the literal inline
if the owner still wants it.

### 7.4 Session log — history, amended for code drift only

Write one log per working session that changed code, reviewed code, or made a decision.

Name it `session_log_YYYYMMDD_<slug>.md`. Use eight sections:

1. **Initial Prompt** — the owner's exact words. Verbatim. No paraphrase. Misreading starts here.
2. **What The Agent Understood** — the mental model that drove the first attempt. Write it even when
   it was wrong. Especially when it was wrong.
3. **What The Agent Did** — actions in order. Decisions, not narration.
4. **What The Owner Changed Manually** — the owner's direct edits, at diff level. This section is the
   ground truth on what the right answer looked like.
5. **The Correct Understanding** — the real requirement, now visible. Write it so a future agent
   implements it correctly on the first try.
6. **Miscommunication** — the root cause of the gap between §2 and §5. Be specific. Write *None* when
   there was none.
7. **Next Steps** — the work that follows, in order. One line each, starting with a verb. Name the
   target file.
8. **What Worked** — non-obvious approaches the owner accepted without correction. Write *None* when
   the session was purely corrective.

**The amendment rule has two halves. Do not mix them.**

- **A later refactor made the log's code descriptions stale → amend §3, §4, §5, §7, §8 in place.**
  Rewrite the identifiers and signatures to the current names. The log's job is forward-looking. A
  future agent must read it and get the target state directly.
- **A later analysis corrected an earlier session's conclusion → record the correction forward, in
  the new log.** Do not rewrite the old conclusion. Keep §1 and §6 as written in every case. They
  are genuine history. Rewriting a past conclusion erases what was known when.

### 7.5 Memory leaf — one durable rule per file

A memory leaf holds one extracted fact or rule. One fact, one file.

```markdown
---
name: <short-kebab-case-slug>
description: <one line — used to decide relevance during recall>
metadata:
  type: user | feedback | project | reference
---

<The fact. For `feedback` and `project`, follow with the two lines below.>

**Why:** <what happened that produced this rule — quote the owner where possible>

**How to apply:** <the concrete trigger and the concrete action>
```

Types:

- `user` — who the owner is. Role, expertise, preferences.
- `feedback` — a correction, or a confirmed non-obvious approach. **Always include the why.**
- `project` — ongoing work, a goal, or a constraint the code does not record. Convert every relative
  date to an absolute date.
- `reference` — a pointer to an external resource.

Link related leaves with `[[other-leaf-name]]`. Link generously. A link to a leaf that does not
exist yet marks work worth doing. It is not an error.

**Write a feedback leaf whenever the owner corrects you, or confirms a non-obvious approach you were
not sure about.** This is the highest-value memory type. It is how the next session avoids this
session's mistake.

**Before you write, check for a leaf that already covers the fact.** Update that file instead of
creating a second one. **Delete a leaf that turns out to be wrong.** A wrong memory is worse than no
memory.

Do not save what the repository already records — the code structure, a past fix, the commit
history. If asked to remember one of those, ask what was non-obvious about it, and save that.

### 7.6 The memory index

`MEMORY.md` is the index. It is loaded into context at the start of every session.

- **One line per memory file.** A link, plus a hook of a few words.
- **Never put content in the index.** The index routes. The leaf holds.
- Group the lines by kind: session logs, feedback, project, reference.
- **Compact it as it grows.** Move old session-log lines into an archive file, and leave one line
  pointing at the archive. Keep the recent lines and every feedback line in the live index.

---

## 8. Update triggers — what to write, and when

Use this table at the end of every unit of work.

| Event | Update |
|-------|--------|
| A plan reaches any new state | The board row. Every time. |
| A phase passes both gates | The board row's phase number. |
| A phase advances on a deferral | The board row's debt `D`, with the exact question. |
| The owner answers an Open Question | The plan — fold the answer into the prose, present tense. Then delete the question. |
| A code change makes a plan's `file:line` wrong | The plan. Correct the citation. |
| A plan grows two or more stacked banners | The plan. Consolidate to one dated status section. |
| A domain fact is learned from a Tier-1 or Tier-2 source | The foundations document. Add or extend a card, with the citation. |
| A refactor makes an old session log's code descriptions stale | That log, in place — §3, §4, §5, §7, §8 only. |
| A later analysis corrects an earlier conclusion | The **new** log. Never the old one. |
| The owner corrects the agent | A `feedback_*.md` leaf, plus one line in `MEMORY.md`. |
| The owner confirms a non-obvious approach | The same. A confirmation is as valuable as a correction. |
| A session ends that changed code | A session log, plus one line in `MEMORY.md`. |
| A memory leaf is found to be wrong | Delete the leaf. Delete its index line. |

**Do the update in the same session.** A document you plan to fix later is a document that stays
wrong.

---

## 9. Degraded mode — when the owner is not present

This method assumes a human at every phase boundary. Sometimes there is none — a solo run, a
scheduled run, an automated pipeline. Keep the method. Degrade it in one specific way.

**What still holds, with no owner present:**

- **`test ✓` is never deferrable.** The test gate is green at every phase. This is the one invariant
  that survives the owner's absence. It is why §1 requires a runnable test command.
- **The plan document is still written first.** No plan, no build.
- **Every phase still poses its comprehension question**, and books it into the debt `D`. Write the
  question down. Do not invent an answer. **The agent never answers its own comprehension
  question** — a self-answered question tests nothing.
- **T9 still requires `D = ∅`.** With no owner, the plan **cannot reach `approved`**. It stops at
  `implemented` or `in-review`, and it waits.

**What changes:** the agent may run T5 on the test gate alone, and continue through the phases. This
is the standing deferral of R3, applied by necessity rather than by order. Record it on the board as
such, so the owner sees on return that every comprehension question is still owed.

**What the agent must never do in this mode:** fire T3, fire T9, close an Open Question by choosing,
or mark a plan `approved`. An absent owner is not a silent yes.

---

## A. Coding conduct — four rules

Source: the `CLAUDE.md` of [`multica-ai/andrej-karpathy-skills`](https://github.com/multica-ai/andrej-karpathy-skills)
(MIT), branch `main`, read on 2026-11-28. The text is unchanged. Only the heading levels and the
heading numbers differ.

Behavioral guidelines to reduce common LLM coding mistakes. Merge with project-specific instructions as needed.

**Tradeoff:** These guidelines bias toward caution over speed. For trivial tasks, use judgment.

### A.1 Think Before Coding

**Don't assume. Don't hide confusion. Surface tradeoffs.**

Before implementing:
- State your assumptions explicitly. If uncertain, ask.
- If multiple interpretations exist, present them - don't pick silently.
- If a simpler approach exists, say so. Push back when warranted.
- If something is unclear, stop. Name what's confusing. Ask.

### A.2 Simplicity First

**Minimum code that solves the problem. Nothing speculative.**

- No features beyond what was asked.
- No abstractions for single-use code.
- No "flexibility" or "configurability" that wasn't requested.
- No error handling for impossible scenarios.
- If you write 200 lines and it could be 50, rewrite it.

Ask yourself: "Would a senior engineer say this is overcomplicated?" If yes, simplify.

### A.3 Surgical Changes

**Touch only what you must. Clean up only your own mess.**

When editing existing code:
- Don't "improve" adjacent code, comments, or formatting.
- Don't refactor things that aren't broken.
- Match existing style, even if you'd do it differently.
- If you notice unrelated dead code, mention it - don't delete it.

When your changes create orphans:
- Remove imports/variables/functions that YOUR changes made unused.
- Don't remove pre-existing dead code unless asked.

The test: Every changed line should trace directly to the user's request.

### A.4 Goal-Driven Execution

**Define success criteria. Loop until verified.**

Transform tasks into verifiable goals:
- "Add validation" → "Write tests for invalid inputs, then make them pass"
- "Fix the bug" → "Write a test that reproduces it, then make it pass"
- "Refactor X" → "Ensure tests pass before and after"

For multi-step tasks, state a brief plan:
```
1. [Step] → verify: [check]
2. [Step] → verify: [check]
3. [Step] → verify: [check]
```

Strong success criteria let you loop independently. Weak criteria ("make it work") require constant clarification.

---

**These guidelines are working if:** fewer unnecessary changes in diffs, fewer rewrites due to overcomplication, and clarifying questions come before implementation rather than after mistakes.

---

## 10. moveby — the project section

Everything above is the method. Everything here is moveby. Change this section when the project
changes.

moveby (`@i7r.tech/moveby`) is a library. It holds a pseudo-3D road renderer in Rust → WASM → raw WebGL, its
TypeScript binding, and a scene language. It was extracted from `~/works/interactive-resume`
(decision 54). The engine and the binding were copied with the same paths.

| Path | What it holds |
|------|---------------|
| `packages/wasm-engine/` | the Rust crate, with three build flavors: `studio` on, `studio` off, and `tooling` |
| `packages/engine-binding/` | the TypeScript binding and the GLSL shaders |
| `packages/moveby-build/` | the build-time TypeScript: the `road.json` and `atlas.json` schemas, their readers, the encoder, and the `moveby build` command (`src/cli.ts`). Its compiler is the npm package `@i7r.tech/moveby-lang`, pinned at one exact version |
| `packages/moveby/` | the published package `@i7r.tech/moveby`: its build (`scripts/build.ts`: the binding bundled, the engine's ship core, the `.d.ts`, and the `moveby` command in `bin/`, plus the two agent files it writes last — `llms/` holds the sources, `scripts/llms.ts` the generator, `docs/llms.txt` and `docs/llms-full.txt` are outputs, never in git), its pack and type tests, and the smoke (`scripts/smoke.mts`: a Vite project and a plain HTML page from the packed tarball) |
| `apps/site/` | the documentation and playground site (SvelteKit, `adapter-static`, Vercel). **Outside the root workspace**: it has its own `package.json` and `bun.lock`, and installs `@i7r.tech/moveby` from npm at one exact version (decisions 107, 112). Its samples (`samples/`) are real files that its tests build and type-check. At each build the site copies the package's agent files (`llms.txt`, `llms-full.txt`) from the installed package into `static/` |
| `.claude/tasks/_library-extraction.md` | **the board**: the single source of truth for scheduling |

This repository has no `.claude/tasks/_index.md`. Where a copied document names that file, read the
board above.

### The test command

| Command | What it proves |
|---------|----------------|
| `bun run test` (at the repository root) | all tests: the Rust tests in the three flavors, then the bun tests (they need `build:stable` once, the package build of `packages/moveby` once, and the compiler that `bun install` fetches: `@i7r.tech/moveby-lang` comes from the npm registry) |
| `cargo test`, `cargo test --no-default-features` and `cargo test --no-default-features --features tooling` (in `packages/wasm-engine/`) | the Rust tests, in the three flavors |
| `bun run --cwd packages/wasm-engine test:wasm` | the JS-boundary tests, in the three flavors |
| `bun test` (at the repository root) | the binding tests, the error-code test, the GL spy, the scene module's tests against the real engine, and the `moveby-build` tests, and the pack, comments and type tests of `packages/moveby` (they need `build:stable` once, and the package's tests need `bun run --cwd packages/moveby build` once — that build runs the engine's ship `build:core`, so it needs the pinned nightly; `bunfig.toml` preloads `packages/engine-binding/tests/wasm-exports.ts`, through which bun loads the engine) |
| `cargo clippy` (in `packages/wasm-engine/`) | lint. No new warning is accepted |
| `bun run check-types` | builds the engine and type-checks the binding and `moveby-build` |
| `bun run --cwd packages/wasm-engine build:stable` | the gate build. It writes `dist/` (full flavor), `dist-core/` (lean flavor) and `dist-tooling/` (the build's encoder, for Node) |
| `bun run build` | the ship build. It needs a nightly toolchain |
| `bun run --cwd packages/moveby build` | the package build. It runs the ship `build:core` (the pinned nightly) and writes `packages/moveby/dist/` and `bin/` |
| `bun run --cwd apps/site test` | the site's tests: every sample builds with the installed package's `moveby build` and type-checks against its `.d.ts`, the site uses the npm copy and not the workspace. It needs `bun run --cwd apps/site build` once (the link and reference tests read `apps/site/build/`), Node 22 or later on `PATH` (or `MOVEBY_NODE`), and the npm registry for `bun install` in `apps/site`. Root `bun test` does not run it (`bunfig.toml`: `[test] root = "packages"`, decision 114) |
| `bun run --cwd apps/site check` | the playground's Chrome check: a separate Chrome instance opens the built site and draws every variant at three positions with two layer lists, shows the library's error for a refused list, runs four Quick Start samples in a plain page, and shows the WEBGL_UNSUPPORTED message with no WebGL. Prints `playground: ok`. It needs `build` first, and Chrome (or `CHROME_PATH`) |
| `bun run --cwd apps/site build` | the site's build: `moveby build` on every sample, then `vite build` to `apps/site/build/` |
| `bun run packages/moveby/scripts/smoke.mts` | the first program from the packed tarball: Vite and a plain page in Chrome, then `npm publish --dry-run`. It needs the npm registry and Chrome |

A plan names the exact command and the exact test of each phase (§3.3). Three more rules hold for every
plan:

- **Record the base first.** Before the first edit of a plan, record the test count and the build
  outputs of the base commit. Each phase compares against that record.
- **Prove the JS surface.** After a change to `#[wasm_bindgen]`-exported code, diff
  `dist/wasm_engine.d.ts` and `dist-core/wasm_engine.d.ts` against the base
  (`.claude/DO_AND_DONTS.md`, "After refactoring `#[wasm_bindgen]`-exported code").
- **Never bless a golden in a plan that says "byte-identical".** The goldens of `lib-baseline-gate`
  (`packages/wasm-engine/tests/baseline_test.rs`) pass only on macOS arm64 with rustc 1.94. A digest
  change is a defect.

### Architectural commitments

These choices are load-bearing. Do not propose around one for convenience. When a shortcut trades a
stated goal for simpler code, name the trade-off and let the owner decide.

1. **Raw WASM + raw WebGL is the right tool.** The stack is Rust → WASM → raw WebGL, with no graphics
   library. It has two goals. Minimal time per frame: no library abstraction overhead, no hidden
   draw-call indirection, no garbage-collected scene graph. Minimal memory footprint: library bundles
   and runtime allocations are excluded by design. Never suggest Three.js, Babylon, p5, or any
   higher-level library for convenience. In an explanation, treat the low-level detail as the feature.
2. **The owner must understand every line before a commit.** See "Working with the owner".
3. **The output is deterministic.** The geometry and the projection are a pure function of the track and
   the player state. No iteration order and no clock may enter the vertex path (`PRINCIPLES.md` §11).
   This is what makes the byte-identical regression guards possible.
4. **One crate.** "Modules in one crate: `core.rs` and one file for each layer. A review keeps the
   layers apart." (decision 31). No layer reads another layer.

### Working with the owner

The owner is Tiger. He does not commit code that he cannot trace line by line. This is a veto on the
work. For how to explain a project to him, read `.claude/PERSONA_TIGER_HOWTO.md`.

- Before you write a new function or block, explain the concept it implements, and why.
- After you write code, walk through it line by line when it has unfamiliar territory: GL math, GLSL,
  projection geometry, coordinate transforms, the Rust ↔ WASM boundary.
- When a concept has math (a dot product, an angle integration, a coordinate transform), show the
  derivation with small concrete numbers first. Then show the code.
- Never say "this handles X". Show how it handles X.
- Keep each increment small enough that the owner can verify it in his head before the next one.
- Use his existing mental models as bridges: pub/sub for the GPU pipeline, protobuf stride for the
  vertex layout, a ring buffer for the per-frame WASM → GPU path.
- A correctness claim is a hypothesis until it is reproduced. Prove it with numbers or by
  construction. A screenshot is not a proof.

**After the owner edits a file himself, re-read it.** A direct edit means that the current approach is
wrong. It is not only about that edit. Read the changed file, say what changed and why, and confirm
before you write more.

### Self-review before you present code

Your first draft of any code is a hypothesis, not a deliverable. Before you present code you wrote or
changed as done, and always before you suggest that the owner commits it, review it the way you would
review a stranger's code. Follow `.claude/CODE_REVIEW.md` on your own diff.

The self-review runs before the owner sees the code. It must catch what a line-by-line read does not
show: a `panic!` on untrusted input, a silent empty-as-success buffer, a comment that is now false, a
spelled-again projection or emit prelude.

Scale the rigor to the change:

| Change | Self-review |
|--------|-------------|
| Rename, one-liner, comment, mechanical edit | Run the `CODE_REVIEW.md` Part III checklist in your head. No fan-out. |
| New function, block, or refactor in ordinary code | Triage the diff against every `PRINCIPLES.md` §1–§30 check (`CODE_REVIEW.md` Part II §1 step B), with its Part IV list of deliberate idioms. |
| Geometry, projection, decode, or integration math; or anything reachable from untrusted JS input | The full playbook: triage, then reproduce every correctness claim against the code before you assert it (Part II §7), then an adversarial book re-read for each BLOCKING or borderline call. For high-stakes geometry, add an independent verification pass before you call it done. |

Disciplines that never bend:

- Reproduce a correctness claim before you assert it. Use a numerical or a by-construction proof.
- Do not over-flag the settled idioms of this repository. Calibrate to this section and to
  `CODE_REVIEW.md` Part IV.
- Separate a book violation from a missed project gate before you give a severity.
- A clean result is the honest result. Do not make a change to look thorough.
- If a review finds a defect in code you already presented, say so and fix it. Do not hide it in the
  next diff.

Report what you reviewed, what you found, and what you changed. Silence is not a passed review.

### Surfaces (the write-set legend)

A surface is a group of files that change together. The set is closed. A plan's board row names the
surfaces it writes. The files are as of commit `878ceca`. A plan that moves a file corrects this table.

| id | surface | files |
|----|---------|-------|
| `projection` | the camera, the per-frame emit, the behind-camera cull | `camera.rs`, `core.rs`, `route/sample.rs`, `base/atlas.rs`, `layers/road.rs`, `layers/field.rs` + `layers/field/mesh.rs`, `layers/scenery.rs`, `layers/text.rs` + `layers/text/layout.rs` |
| `sample-table` | the `TrackPoint` format and its integration | `route/track.rs`, `route/schema.rs` |
| `decode` | the track-file codec and the polyline decoder | `config_wire.rs` (frame) + the per-owner `wire.rs` files, `base/wire.rs`, `route/polyline.rs`, `base/varint.rs` |
| `shader` | the GLSL source and the vertex layout | `engine-binding/src/shaders/*.glsl` |
| `vram-buffer` | the vertex store, the upload path, the draw call | `macros.rs` (`zero_copy_pass!`), `engine.rs` (the fill methods and the range getters), `engine-binding/src/passes/*.ts`, `engine-binding/src/utils.ts` |
| `consts` | the engine constants | `base/consts.rs` |
| `caller` | engine construction, the JS-object decoder, the JS entry, the scene module's loader | `engine.rs`, `rows.rs`, `contract.rs`, `decode.rs`, `test_ext.rs`, `engine-binding/src/scene.ts`, `engine-binding/src/scene-module.ts`, `engine-binding/src/client.ts`, `engine-binding/src/errors.ts` |
| `texture` | image and atlas upload, sampler state | `engine-binding/src/utils.ts` (`uploadGridAtlas`), `engine-binding/src/passes/field.ts`, `engine-binding/src/passes/scenery.ts`, `engine-binding/src/passes/text.ts` |
| `scenery` | the object model, its rules, its emit, and its pass | `layers/scenery.rs` + `layers/scenery/{schema,wire}.rs`, `engine-binding/src/passes/scenery.ts`, `engine-binding/src/shaders/scenery.*.glsl` |
| `text` | the glyph model, its rules, its emit, and its pass | `layers/text.rs` + `layers/text/{schema,wire,layout}.rs`, `engine-binding/src/passes/text.ts`, `engine-binding/src/shaders/text.*.glsl` |
| `light` | the scene's lights: the ambient and the sky colour, the light records, the uniforms the lit shaders read, and the visible halos | `layers/light.rs`, `engine-binding/src/shaders/light.glsl`, `engine-binding/src/passes/glow.ts`, `engine-binding/src/shaders/glow.*.glsl` |
| `packaging` | the published package: its build, its manifest, its shipped docs, its tests | `packages/moveby/**` |
| `build` | the build command: its schemas, its readers, its encoder, its CLI, its tests | `packages/moveby-build/**` |
| `site` | the documentation and playground site: its pages, its samples, its build and its tests | `apps/site/**`, `bunfig.toml` (`[test] root`). It reads `packages/moveby-build/*.schema.json` and writes nothing outside `apps/site/` |

A path with no directory is in `packages/wasm-engine/src/`. A path that starts with `engine-binding/` is
in `packages/`. `vec.rs` holds math primitives and is never a lock.

### Scheduling rule (the clearance predicate)

```
schedulable(R) ⟺ status(R) ∈ {proposed, accepted}
               ∧ ∀ d ∈ blocked_on(R): resolved(d)              -- decisions settled (e.g. D1)
               ∧ ∀ e ∈ evolves_from(R): status(e) = approved   -- prerequisite shipped

clear-to-start-concurrently(R, R') ⟺ schedulable(R) ∧ schedulable(R')
               ∧ writes(R) ∩ writes(R') = ∅                    -- disjoint sectors
               ∧ no CONFIRMED Collides edge (R, R')

IN-FLIGHT R' (in-progress / in-review / implemented) HOLDS writes(R') as locks:
   any R with writes(R) ∩ writes(R') ≠ ∅ is PARKED until R' lands (= approved).
Non-preemptive: re-select the active RFC only at a phase boundary (verified:N, implemented, approved).
```

On this board, `evolves_from(R)` is the row's **Depends-on** column, and `blocked_on(R)` is its **OQ**
column. The owner may override the rule for one row. Record the override on the board.

### Review procedure

The `in-review` state runs the two-track machine `M_review` of `.claude/CODE_REVIEW.md` Part I. Track C
is the agent's review (`.claude/workflows/code-review.js`). Track T is the owner's own review. T9 fires
only when `M_review` reaches `settled`, the debt `D` is empty, and the owner explicitly approves. T8 is
the owner's to ask for.

### Craft rules

Read these before you write or review code:

| File | What it holds |
|------|---------------|
| `.claude/DO_AND_DONTS.md` | GLSL, Rust, and WASM ↔ JS rules. The calibration baseline for what is a deliberate idiom here. |
| `PRINCIPLES.md` | §1–§30, distilled from the books. Pure theory. The book is the standard in a review. |
| `PRINCIPLES.calibrated.md` | The owner's adherence status per principle. A heat-map for a review. |
| `AUTHOR_PROFILE.md` | How this author writes code. It feeds the self-review. |
| `.claude/CODE_REVIEW.md` | The review playbook, the per-principle checklist, the `M_review` machine, and the Part IV list of deliberate idioms. |

§A.3 (surgical changes) has one addition here. When your change makes a comment false, correct the
comment (`PRINCIPLES.md` §21). That correction is part of your change.

Book-derived principles (Clean Architecture, Clean Code, SICP) calibrated to this project. Each row is a trigger + a pointer; the full good/bad/reasoning lives in `PRINCIPLES.md §N` and is read on demand — don't inline it here. Rows are ordered leverage-first: `[INCONSISTENT]`/`[GAP]` principles (where this author actually slips) on top, the one `[STRONG]` row last. `Tag` is intrinsic review severity, independent of current adherence. When a row folds in a companion principle, the companion is named in the Do/Don't text and cited in `Detail`.

| # | Principle | Tag | Do | Don't | Detail |
|---|-----------|-----|----|-------|--------|
| 1 | Test behind a seam | [BLOCKING] | Keep GL/WASM-boundary code a thin shell; put projection/integration/decode math behind pure fns tested by `cargo test`. The gate (FACT A/B, polyline) must cover the **riskiest** geometry — painter's order, near-clip, decode (§8) | Bury geometry inside the draw/bind path; let the suite skip the hard cases | PRINCIPLES.md §8, §12 |
| 2 | Command-query separation | [BLOCKING] | A fn named/used as a query returns without mutating; keep per-frame mutation to the one ring-buffer seam — which already *is* §1's "state confined to one place behind a narrow seam" | Mutate to produce a "read" (the pop-then-push "peek" anti-pattern); scatter mutable state outside the ring buffer | PRINCIPLES.md §19, §1 |
| 3 | Fail loud, not silent | [BLOCKING] | Surface a decode/sample/parse failure as a `Result`/`Option`/explicit error across the WASM→JS seam | Return a truncated or empty-as-success buffer that renders blank/garbled; `panic!` in the per-frame hot path — it poisons the instance (test-time FACT A/B asserts are a different context and fine) | PRINCIPLES.md §7 |
| 4 | Hide the representation | [BLOCKING] | Reach a value's data through its own selectors (extends *struct methods* / *no derived fields* in the Rust rules below) | Chain through intermediates (`a.b().c().d()`) or write another struct's fields directly | PRINCIPLES.md §10 |
| 6 | One abstraction level per fn | [ADVISORY] | Keep every statement in a fn at one altitude; express track→sample→project→emit as small, single-purpose, composable steps (§13) | Mix frame/track policy with low-level float twiddling in one body; let one fn grow into "the oversized exception" | PRINCIPLES.md §25, §13 |
| 7 | Correctly-spelled names | [ADVISORY] | Spell identifiers right the first time — a typo ossifies (every later ref copies it; a grep for the correct spelling misses them). Mirrored as a Rust craft rule below | Ship a misspelled variant/field/error string, or a leading `_` on a field that is actually read | PRINCIPLES.md §18 |
| 8 | Name the combination (DRY) | [ADVISORY] | Hoist a repeated multi-step shape into one named fn — or a closure/generic parameterized by the step that differs (§20) | Re-spell the same projection/integration/emit prelude at several call sites | PRINCIPLES.md §20 |
| 13 | Deterministic by construction | [BLOCKING] | Keep WASM geometry/projection a pure, deterministic fn of (track, player state) — it is what makes the FACT A/B regression guards possible | Introduce iteration-order- or time-dependent output into the vertex/projection path | PRINCIPLES.md §11 |

The Rust rules that the table names are in `.claude/DO_AND_DONTS.md`. The table names the guards
FACT A/B. `depth-test` removed them. The byte-identical guard today is the golden set of
`lib-baseline-gate` (`packages/wasm-engine/tests/baseline_test.rs`).

### Knowledge

| What | Where |
|------|-------|
| Engine foundations | `.claude/ENGINE_FOUNDATIONS.md`. Read it first, before you propose a plan. Cite the §N card that a plan builds on. |
| The decision list | `~/works/interactive-resume/docs/engine-library/10-decisions.md`. Decision 54 keeps `docs/engine-library/` in that repository. Each Open Question that blocks T3 is a row there. |
| Plans that built this engine | `.claude/tasks/_history.md` is the index. The plan files are in `.claude/tasks/`. |
| Engine research and contracts | `.claude/research/` and `.claude/contracts/`. |
| Review records | `.claude/reviews/`. `_index.md` there is the list. |
| Tier-1 books | `~/works/interactive-resume/.claude/resources/`. They are not in this repository. Cite a page. Never commit a book. |

**Memory.** The memory directory is the directory that the agent harness persists for this
repository (`~/.claude/projects/-Users-intaniger-works-moveby/memory/` in Claude Code). `MEMORY.md`
there is the index (§7.6). It holds the feedback rules, the owner profile, and the logs of moveby
sessions. The logs from before 2026-11-28 are in the memory directory of interactive-resume.

### Session policy

§7.4 and §7.5 give the format. These are the rules of this repository:

- At the end of a session that changed code, reviewed code, or made a decision, write one log in the
  memory directory. Use the 8 sections of `session_log_template.md` there. Add one line to
  `MEMORY.md`.
- Read all the feedback rules before you start any work.
- When the owner says **"All right"**, the session-log line in `MEMORY.md` is final. Confirm its date,
  its filename, and its one-line summary.
- When the owner corrects you, or confirms a non-obvious approach, write one `feedback_<slug>.md` file
  in the memory directory. Add one `Feedback:` line to `MEMORY.md` (the filename and a one-line rule).
