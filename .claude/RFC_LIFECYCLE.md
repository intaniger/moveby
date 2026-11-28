# RFC Lifecycle — the formal model

The guarded finite automaton behind the **SDLC & RFC Lifecycle** section of `CLAUDE.md`, plus its
ASCII picture. `CLAUDE.md` keeps the binding rules (T4 refuse-rule, T5 dual gate, T5 deferral, T10
re-plan, the priority rule) resident; this file holds the δ table they refer to. Read it before
driving any status transition on the task board (`.claude/tasks/_index.md`).

---

**Formal model** — the lifecycle is a guarded finite automaton; the ASCII diagram below is its picture.

```
M = (Q, Σ, δ, q₀, F)            guarded finite automaton;  phase bound  K = phases_total

Q  = { proposed, answered, accepted, implemented, in-review, approved }       (the 6 flat states)
     ∪ { in-progress:N , verified:N  |  N ∈ {1..K} }                          (2 phase-indexed bands)
q₀ = proposed                   initial state
F  = { approved }               terminal / accepting state
Σ  = { answer, fold, approve, begin, pass, fail, next, finish, open, replan } input alphabet (events)

guards   OQ=∅ : no Open Questions remain      pass ≡ test✓ ∧ comp✓      fail ≡ ¬test ∨ ¬comp
         where  test✓ = automated test gate green (NEVER deferrable) ,  comp✓ = Tiger passes the
                ≤3-line comprehension Q — OR Tiger has EXPLICITLY deferred it, which discharges comp✓
                for this phase and books the Q into the debt D (see the T5-deferral rule).
         D=∅ : deferred-comprehension debt is clear — D holds the unpassed Qs of phases that advanced
                on test✓ + a deferral; Tiger PASSING one removes it (a FAILED deferred Q is re-explained
                in the `in-review` U5′ loop and STAYS in D until it passes; a flaw it surfaces routes
                through CODE_REVIEW.md I.2g). The T9 guard requires D=∅, so no RFC is `approved` carrying
                comprehension debt (Core Principle 2 relocated, not waived).

δ : Q × Σ ⇀ Q   (partial — an undefined (q, σ) pair is a REFUSAL, not a no-op)

  T1    δ(proposed,       answer)              = answered
  T2    δ(answered,       fold)                = proposed
  T3    δ(proposed,       approve)  [OQ=∅]     = accepted              ── ends PLAN
  T4    δ(accepted,       begin)               = in-progress:1
  T5    δ(in-progress:N,  pass)                = verified:N
  T5′   δ(in-progress:N,  fail)                = in-progress:N         (self-loop)
  T6    δ(verified:N,     next)     [N < K]    = in-progress:(N+1)
  T7    δ(verified:N,     finish)   [N = K]    = implemented
  T8    δ(implemented,    open)                = in-review
  T9    δ(in-review,      approve)  [inner✓ ∧ D=∅] = approved          ── TERMINAL
  T10   δ(in-progress:N | verified:N, replan)  = proposed              (re-plan in place)

invariants
  (gate)      ∀ q ≠ accepted :  δ(q, begin) ↑   — `begin` is defined ONLY at `accepted`, so the
              in-progress band is reachable solely via  accepted —begin→ in-progress:1.
              This IS the T4 refuse-rule, stated formally.
  (liveness)  every accepting run  q₀ ⇒* approved  visits  accepted  before any  in-progress:N,
              visits  verified:K  before  implemented,  and clears  D=∅  (PASSES every deferred
              comprehension Q)  before  approved.

scheduling (orthogonal to M — a relation over the SET of RFCs, never a transition of one)
  priority  p : RFC → ℤ≥0 ,  lower = higher (0 = drop everything).  The scheduler is NON-PREEMPTIVE:
  it may re-select the active RFC only at a phase boundary
        B = { verified:N just entered }  ∪  { implemented, approved }.
```

```
                 T1: Tiger answers OQ
        ┌──────────────────────────────────┐
        │                                   ▼
   ┌──────────┐                       ┌──────────┐
   │ proposed │◄──── T2: AI folds ────│ answered │      ── PLAN ──
   └──────────┘     answers in        └──────────┘
        │ ▲
        │ │ T10: design flaw found mid-build → re-plan in place
        │ │      (re-accepted build starts at the REVISED plan's declared phase)
        │ └──────────────────────────────────────────────┐
        │ T3: Tiger EXPLICITLY approves (guard: OQ = None) │
        ▼                                                 │
   ┌──────────┐                                           │
   │ accepted │  ── end of Plan ──                        │
   └──────────┘                                           │
        │ T4: AI begins impl — GUARD: source == `accepted`, else REFUSE
        ▼                                                 │
   ┌───────────────┐  T5: test gate green AND Tiger       │
   │ in-progress:N │──── passes ≤3-line comprehension Q ─┐│   ── IMPLEMENT ──
   └───────────────┘                                     ▼│
        ▲   ▲ T5′ self-loop (test red OR Q failed)  ┌────────────┐
        │   └───────────────────────────────────────│ verified:N │──── T10 ──┘
        │ T6: verified:N, N<K → next phase           └────────────┘
        └─────────────────────────────────────────────────┘ │ T7: N==K
                                                              ▼
                                                       ┌─────────────┐
                                                       │ implemented │
                                                       └─────────────┘
                                                              │ T8: AI opens review
                                                              ▼
                                                       ┌───────────┐   ── REVIEW ──
                                                       │ in-review │   inner: self-review →
                                                       └───────────┘   CODE_REVIEW.md → Tiger
                                                              │ T9: inner steps pass    review → reconcile
                                                              │     AND Tiger approves
                                                              ▼
                                                       ┌──────────┐
                                                       │ approved │  TERMINAL ──Ship──► next RFC
                                                       └──────────┘
```
