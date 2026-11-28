# Task: <Title>

<!--
  RFC LIFECYCLE — a guarded finite automaton M = (Q, Σ, δ, q₀, F). Formal model + binding rules
  in CLAUDE.md § "SDLC & RFC Lifecycle" (δ is partial: an undefined (state, event) pair is a REFUSAL).
  States (8):  proposed → answered → accepted → in-progress:N → verified:N → implemented → in-review → approved
                  │           │          │   T4 (refuse unless `accepted`)              T8         T9 (terminal)
                  └ T1 ──────►│◄─ T2 ────┘   in-progress:N ⇄ verified:N cycle, N=1..phases_total
                  re-plan (T10): in-progress:N / verified:N ──► proposed   (re-accepted build starts at the revised plan's declared phase)

  Scheduling state — Status (the 8 states above) · Phase N of K (only while in-progress/verified) ·
  Priority (integer, LOWER = higher; 0 = drop everything; orders the backlog non-preemptively; never a
  transition) · decided (YYYY-MM-DD the RFC reached `accepted`) · deps · writes — lives in the TASK
  BOARD .claude/tasks/_index.md, NOT here. Register a new RFC as a row there; this doc is prose only.
-->

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

<!-- Authorship register: every section below MUST be written in ASD-STE100 Simplified Technical
     English — short single-clause sentences, active voice, imperative for instructions, one approved
     meaning per word (CLAUDE.md § SDLC & RFC Lifecycle, "Plain-language authorship"). Consult the
     /explain-to-me skill while drafting, or as a review pass before this RFC reaches `proposed`. Code
     identifiers, file paths, and file:line citations stay exact — this rule governs the prose around
     them, never the facts. -->

## Summary

> One short paragraph: what problem this solves, what was decided, and the key tradeoff accepted.
> Should be enough to decide whether to read further.

---

## Context

<!-- What exists today and why it is insufficient. Include code paths, file references, and ASCII
     diagrams for any spatial or data-flow explanation. -->

---

## Decision

<!-- State the chosen approach in 2–4 sentences. Distinct from the rationale — this is the verdict,
     not the argument. Readers who only need "what did we decide" should stop here. -->

---

## Architecture / Design

<!-- Comparison of options considered (if applicable), with the chosen one marked. Include the
     reasoning that ruled out each alternative. -->

---

## Implementation Plan

<!-- Phases in dependency order. Each phase is minimal enough for Tiger to trace line-by-line, yet
     big enough to yield a testable MVP. A phase exits (in-progress:N → verified:N) only when BOTH
     gates pass: (1) the automated test gate is green, AND (2) Tiger answers a ≤3-line comprehension
     question. Failing either is a self-loop — re-work / re-explain / re-ask. Stop and verify before
     moving on; never start phase N+1 until phase N is `verified`. -->

### Phase N — <name>

1. Step
2. Step
3. **Test gate (objective):** <observable, machine-checkable pass condition — e.g. a `cargo test` name>
4. **Comprehension gate (subjective):** AI asks one unpredictable ≤3-line question; Tiger must answer correctly to reach `verified:N`.

---

## Requirements

### Functional

- [ ] …

### Non-functional

- [ ] …

---

## Non-goals

<!-- Explicit scope limits. List things that *could* be done here but won't be, and why.
     Prevents scope creep and documents deferred decisions. -->

- …

---

## Open Questions

<!-- Unresolved design points that a future task must address before this area is touched again.
     May be empty — write *None* if so. -->

- …

---

## Constraints

<!-- Hard rules that must not be violated. Cross-reference the feedback files they come from. -->

- …

---

## Sub-tasks

<!-- Detailed breakdown of each implementation phase, with code snippets where helpful. -->

---

## References

| Topic | File / URL |
|-------|-----------|
| … | … |
