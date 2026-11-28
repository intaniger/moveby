# Task: Expr `select` Function — a native conditional, additive to `step`/`mix`

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> The equation engine (`expr.rs`) lets an author express a piecewise value only by composing two GLSL-parity
> functions: `mix(a, b, step(edge, x))` — "if `x < edge` then `a` else `b`," spelled as a nested arithmetic blend.
> Tiger flagged that idiom as hard to read (and, having just reviewed the *GLSL* fragment shader where the identical
> idiom is load-bearing for GPU warp-divergence avoidance, asked whether it's inefficient here too — it isn't:
> `expr.rs` runs on the WASM/CPU side, where a real branch has no divergence cost). This RFC adds one new function,
> **`select(edge, x, a, b) = if x < edge { a } else { b }`**, as a direct native conditional — additive, opcode 19,
> no `WIRE_VERSION` bump, coexisting with `step`/`mix` rather than replacing them (already-authored equations and
> exported `.bin` configs are untouched). The one substantive design consequence — `select` changes what the O10
> domain-safety sampler can prove about a piecewise expression's unselected branch — is worked out in Architecture
> below and must be a decision Tiger signs off on explicitly, not an implicit side effect.

---

## Context

**What exists today (post `expr-multiarg-functions`, committed `a78a0e3`).** `expr.rs` compiles an authored string
into a postfix `ExprProgram` and evaluates it per frame on a fixed `[f32; MAX_STACK]` stack (`scenery-shape-equation`
Design §8). The function set is eleven names across three arity classes:

```text
unary (1 arg, rewrite top in place):    sin cos sqrt abs exp sign
binary (2 args, depth −1):              max min step
ternary (3 args, depth −2):             mix clamp
```

`step(edge, x)` (`expr.rs:610-614`) is **already implemented as a genuine Rust `if`**:

```rust
Instr::Step => {
    top -= 1;
    let x = stack[top];
    let edge = stack[top - 1];
    stack[top - 1] = if x < edge { 0.0 } else { 1.0 };
}
```

It only *speaks* branchless-arithmetic to the DSL author, because the grammar has no boolean type or comparison
operator — `step`'s 0.0/1.0 output is the sole way an authored expression can represent "which side of a threshold."
To turn that into a *value* select, the author must feed it through `mix`:

```rust
Instr::Mix => {
    let t = stack[top - 1];
    let b = stack[top - 2];
    let a = stack[top - 3];
    top -= 2;
    stack[top - 1] = (1.0 - t) * a + t * b;   // expr.rs:618-624
}
```

**Why this composition is a worse deal on CPU than it looks.** Two costs `mix(a, b, step(edge, x))` pays that a
native conditional would not:
1. **Arithmetic overhead** — `(1-t)*a + t*b` costs 2 multiplies + a subtract + an add, evaluated every frame, to
   recover a result a plain `if` gets for the price of one branch.
2. **A poisoning failure mode `if` doesn't have.** IEEE-754 `0.0 * inf = NaN` — so if the *discarded* side of a
   `mix` (weight exactly 0 or 1) is itself non-finite, the multiply-by-zero does **not** cleanly zero it out; the
   `NaN` propagates through the `+` and poisons the whole result, even though that side was "not selected." A plain
   `if x < edge { a } else { b }` has no such failure mode — the untaken branch's *value* is computed (postfix has no
   jumps — see Architecture) but never combined arithmetically with the taken one, so its finiteness is irrelevant to
   the result.

**This is a CPU-only readability/cost question, not the GLSL warp-divergence one.** `ENGINE_FOUNDATIONS.md §16`
("warps hide latency, divergence wastes lanes") is *why* `road.frag.glsl` composes `step`/`mix` instead of branching
— GPU fragments in one warp execute in lockstep, so a data-dependent `if` there forces every fragment in the warp
down both paths. `expr.rs`'s `eval_expr` is a scalar Rust loop running once per object per frame on the CPU; nothing
about that cost model applies. Tiger's original ask conflated the two files; this RFC is scoped to the one where a
native conditional is a straightforward win (`packages/wasm-engine/src/expr.rs` only — the GLSL shaders are
untouched, and the standing `feedback_shader_branching` discipline there stays in force).

---

## Decision

Add **`select(edge, x, a, b)`** as a new **quaternary** `Instr`/`FnKind` — the first 4-argument function in the
grammar. Semantics: `if x < edge { a } else { b }`, computed by a genuine Rust `if`, not arithmetic. The
`edge`/`x` argument order and comparison (`x < edge`) are copied verbatim from `step`'s existing convention, so
`select(edge, x, a, b)` is exactly `mix(a, b, step(edge, x))` collapsed into one call with identical threshold
semantics — an author who already knows `step` transfers the mental model directly.

- **Additive, coexists with `step`/`mix`.** Per Tiger's explicit call this session: no removal, no deprecation.
  Every equation authored or exported before this RFC keeps parsing and decoding byte-identically.
- **Wire opcode 19**, following `instr_opcode`/`read_instr`'s existing 14–18 numbering (`config_wire.rs:728-748`,
  `:1095`-adjacent). **No `WIRE_VERSION` bump** — same reasoning `expr-multiarg-functions` already established:
  additive opcodes change no existing byte; an old engine meeting opcode 19 fails loud via `read_instr`'s
  `_ => BadProgram`, never a mis-read.
- **The arg-list parser needs zero changes.** `expr-multiarg-functions`'s arity loop (`expr.rs:389-406`,
  `for _ in 1..kind.arity()`) is already generic in the arity count — `FnKind::Select::arity() = 4` is handled by
  the existing loop with no new parser code. The genuinely new work is a **fourth stack-shape class**
  (`stack_depth`/`validate_program` currently classify unary/binary/ternary explicitly, `expr.rs:426-550`) and the
  `eval_expr`/`instr_opcode`/`read_instr` arms.
- **The domain-safety consequence (Architecture, below) is accepted, not deferred.** `select` makes the O10
  `finite_over` check *more precise* for piecewise expressions (it now only requires the *selected* branch to be
  finite at each sampled point, not both) — a genuine improvement over `mix`'s conservative "both sides everywhere"
  requirement, but a change in what the check proves, and it must be understood before this ships.

---

## Architecture / Design

### The stack machine gains a quaternary class

```
op class        arity  live-in → live-out   depth Δ   validate guard   members
─────────────────────────────────────────────────────────────────────────────────────────
Push / LoadVar    —      k    →  k+1           +1      max ≤ 16         Push, LoadVar
unary             1      k    →  k              0      need ≥ 1         Neg Sin Cos Sqrt Abs Exp Sign
binary            2      k    →  k−1           −1      need ≥ 2         Add Sub Mul Div Pow Max Min Step
ternary           3      k    →  k−2           −2      need ≥ 3         Mix Clamp
quaternary        4      k    →  k−3           −3      need ≥ 4         Select                        ← NEW
```

**Eval — the index care, extending the ternary diagram exactly one slot deeper.** `select(edge,x,a,b)` parses its
arguments left to right, so the postfix emits `<edge> <x> <a> <b> Select` — `edge` deepest, `b` on top:

```
postfix:            … edge   x    a    b   Select
stack before:      [ … ,  edge ,  x  ,  a ,  b ]         top ─┐
index:                    ↑        ↑      ↑     ↑              │  b    = stack[top-1]
                        top-4    top-3  top-2  top-1           │  a    = stack[top-2]
                                                                │  x    = stack[top-3]
                                                                │  edge = stack[top-4]
Select: top -= 3                                                │  stack[top-1] ← if x<edge {a} else {b}
stack after:       [ … , r ]                              top ─┘  (r sits in edge's old slot; top-4 == new top-1)
```

```rust
// select(edge,x,a,b): postfix emits <edge> <x> <a> <b> Select — read all four BEFORE shrinking. Pure
// conditional move (a CPU-side `if`, not GLSL's branchless composition — no warp-divergence concern
// off the render path, ENGINE_FOUNDATIONS §16). Mirrors Step's edge/x order and `x < edge` convention.
Instr::Select => {
    let b = stack[top - 1];
    let a = stack[top - 2];
    let x = stack[top - 3];
    let edge = stack[top - 4];
    top -= 3;
    stack[top - 1] = if x < edge { a } else { b };
}
```

`stack_depth`/`validate_program` gain the mirror of the ternary arm, one slot wider:

```rust
Instr::Select => {
    if depth < 4 { return None; }
    depth -= 3;
}
```

### Nesting-depth bound — `select` is the first function that makes nesting the natural idiom

`mix`/`clamp` nest incidentally; `select`'s *motivating use case* is nesting, to build an N-way piecewise function
from binary splits: `select(e1, s, r1, select(e2, s, r2, select(e3, s, r3, r4)))`. Worth deriving by hand rather than
asserting, the way `expr-multiarg-functions` derived its own `T(k)=2k+1` ternary-nesting formula.

Let `d(k)` = the max transient stack depth **contributed by** a chain of `k` nested `select`s (each `edge`/`x`/region
arg a bare literal — one `Push`, depth 1 — with the last argument recursively another `select`), measured above
whatever was already on the stack when the chain starts.

- **Base case**, `k=0` (a plain literal, no `select`): `d(0) = 1` (one `Push`).
- **Recursive step**: evaluating `select_k` pushes `edge_k`, `x_k`, `a_k` (contributed depth 3), then evaluates the
  nested `select_{k-1}` **on top of those three still-live values** (contributed depth `3 + d(k-1)` at its peak),
  which collapses to one result just before `Select_k` fires (pops 4, pushes 1 → contributes 1 after). The peak for
  the whole chain is the deeper of the two: `max(3 + d(k-1), 4)`. Since `d(k-1) ≥ 1` always, `3 + d(k-1) ≥ 4`, so:

  ```
  d(k) = 3 + d(k-1),  d(0) = 1   ⇒   d(k) = 3k + 1
  ```

- **Small-number check**: `d(1) = 4` (one `select`: push edge,x,a,b = 4 live, matches the table's "need ≥ 4" guard
  exactly). `d(2) = 7`, `d(3) = 10`, `d(4) = 13`, `d(5) = 16`.

Against `MAX_STACK = 16`: `3k+1 ≤ 16 ⇒ k ≤ 5`. **Five nested `select`s (a 6-region piecewise function) is the ceiling
when every operand is a bare literal**, and this is a *best case* — a region/edge that is itself a compound
sub-expression (e.g. `sin(t)+cos(t)`, transient depth >1 while it's being computed) tightens the achievable `k`
further, the same caveat `expr-multiarg-functions`' `parse_ternary_depth` test documented for `mix`-of-`mix`. This is
comfortably inside the OQ3 32× headroom (Task: char/token/instr caps, 2026-08-03) and requires **no MAX_STACK
change** — `select` is a depth-Δ of −3 per node, the same shape class of cost `mix`/`clamp` already proved safe at
this cap, just one node wider.

### The domain-safety consequence — `select` proves a *sharper* fact than `mix` does, and that's the decision to bless

`finite_over`/`span_over` (`expr.rs:645-665`, the O10 validator's per-source domain check, `contract.rs:1125,1195`)
sample `eval_expr(program, v)` at N evenly-spaced `v` and require the **whole-expression output** finite at every
sample. With `mix(a, b, step(edge, x))`, IEEE-754's `0*inf = NaN` (Context, above) means a non-finite value on
*either* side propagates into the sampled `y` regardless of which side `step` selected — so the check, in effect,
requires **both** `a` and `b` finite across the **entire** sampled domain, not just their own active region. That's
conservative but safe: it never lets a genuinely-poisoned frame through.

With `select`, only the *value actually written to the result slot* feeds `y` — `a`'s or `b`'s value is computed
(the postfix VM has no jumps; both sub-expressions still run every call, Architecture above) but the untaken one is
**discarded**, never arithmetically combined. So a `select`-based piecewise expression whose *inactive* branch is
non-finite somewhere it's never selected will now **pass** `finite_over` where the `mix`-based equivalent of the same
expression would have **failed** it.

This is not a bug — it's a strictly more precise reading of what "this piecewise function is finite" should mean (a
region only needs to be finite where it's *used*, not everywhere), and it does not weaken the per-frame invariant:
`resolve_prop`'s `debug_assert!(y.is_finite(), …)` (`engine.rs`) checks the same *selected* value the sampler now
checks, so the two stay consistent. But it is a real change in what O10 guarantees for a `select`-using binding, and
it is exactly the kind of fact a T5 comprehension question should probe before this ships — flagged here as a
decision, not left implicit.

### No perf-win framing

Flat postfix, no jump instructions — `select` does not skip evaluating the untaken branch (Architecture above);
both `a` and `b` are always fully computed. The saving versus `mix` is `mix`'s 2 multiplies + subtract + add traded
for one branch — real, but noise-level, not a hot-path win worth citing as motivation. This RFC's case is
readability (one call instead of a nested nested pair) and the sharper finite-domain semantics above; Tiger's
original "might not be efficient" framing was correct for the GLSL file he was actually thinking of (Context) and
roughly a wash here — naming that honestly per Core Principle 1, rather than overclaiming a speedup.

### Options considered

- **Binary `select(edge, x, a, b)` (chosen, Tiger's call this session).** Minimal grammar surface — one function,
  reuses the existing arity-generic arg-list loop, mirrors `step`'s existing edge/x convention exactly.
- **N-way piecewise `match(x, edge1, edge2, …, a, b, c, …)` (declined, Tiger's call this session).** A genuine
  variable-arity pattern-match would need a new arity-checking shape (not fixed-N like every existing function) and
  a bigger stack-safety proof; deferred until an equation with 3+ regions is actually authored and nested `select`
  (≤5 deep, above) proves insufficient in practice.
- **Remove `step`/`mix`, replace entirely (declined, Tiger's call this session).** Breaking — any already-authored
  equation or exported `.bin`/JSON config using `step`/`mix` would stop parsing/decoding. `select` ships purely
  additive instead.

---

## Implementation Plan

One phase — `select` is a single new arity class, and (per Decision) the arg-list parser needs no change, so unlike
`expr-multiarg-functions`'s binary/ternary split there is no smaller compilable MVP to stop at partway.

### Phase 1 — `select`, quaternary

1. `FnKind::Select` (`arity()` → 4); tokenizer identifier `"select"` → `Token::Fn(FnKind::Select)` (`expr.rs:267-270`
   neighborhood); `FnKind::instr` arm.
2. `Instr::Select` (`expr.rs:58-78`); `eval_expr` arm (Architecture above — exact index diagram).
3. **`stack_depth` and `validate_program`** (`expr.rs:426-550`, both already exhaustive over `Instr` post-multiarg —
   the compiler forces this arm the instant `Instr::Select` exists): `if depth < 4 { return None; } depth -= 3;`.
4. Wire: `instr_opcode` `Select => 19` (`config_wire.rs:728-748`); `read_instr` `19 => Select`.
5. Doc sweep: module-doc grammar (`expr.rs` top), the `FnKind` arity-class comment (`expr.rs:140-142`), this
   session's already-fixed `scenery-shape-physics-equations.chatgpt.prompt.md` grammar block (add `select`),
   `apps/studio/lib/errors.ts`'s `expr` key (add `select`), `engine-scenery-objects.v1.md`'s grammar comment (only
   if it is judged current-fact rather than dated OQ2 narrative — `scenery-shape-equation.md`'s own OQ2 paragraph
   stays untouched, matching the precedent `expr-multiarg-functions` set).
6. **Test gate (objective):** `cargo test -p wasm-engine` green (both default and `--no-default-features` flavors,
   confirmed genuinely distinct per `expr-multiarg-functions`'s own corrected claim), including new `expr_test.rs`
   pins:
   - `parse_select_exact_postfix` — `select(edge,x,a,b)` postfix + `eval_expr` both sides of the edge, **and**
     `x == edge` (⇒ `b`, matching `step`'s existing `x == edge ⇒ 1.0` convention).
   - `select_equals_mix_of_step` — an **oracle test**: for several `(edge, x, a, b)` tuples, assert
     `eval_expr(select_program, x) == eval_expr(mix_of_step_program, x)` — proves the new function is the exact
     collapse of the idiom it replaces, not just independently "looks right."
   - `parse_select_nesting_depth` — reproduces the `d(k) = 3k+1` derivation: a 5-deep literal-operand `select` chain
     parses (`Some(16)`), a 6-deep chain rejects `TooDeep` — the FACT pin for the honest bound above, not just an
     assertion of it.
   - `select_discards_nonfinite_untaken_branch` — the domain-safety FACT pin for the Architecture consequence:
     build a program `select(0, s, 1/s, 0)` (branch `1/s` is non-finite as `s→0` from the discarded side) and assert
     `finite_over` accepts it over a domain straddling 0 from the *selected* side, where the `mix(0, 1/s, step(0,s))`
     equivalent is separately asserted to **reject** the same domain — the two assertions side by side are the
     proof that this is a deliberate precision gain, not an accidental hole.
   - `error_select_wrong_arity` — `select(a,b,c)` and `select(a,b,c,d,e)` ⇒ `Err(ExprError::ArityMismatch)`.
   - `config_wire_test.rs` — a round-trip of a `shape` binding whose program uses `select` (`roundtrip(config) ==
     config`, `WIRE_VERSION` unchanged), and a hostile-blob pin: an opcode-19 stream with too few operands decodes
     to `Err(WireError::BadProgram(_))`, never a panic (mirrors `hostile_ternary_underflow_rejected`).
7. **Comprehension gate — POSED, DEFERRED into debt `D` per Tiger's standing T5 waiver (2026-08-04 executive
   order, CLAUDE.md:167).** Objective test gate (step 6) is green on both feature flavors — non-deferrable, and
   it passed. The question itself, to be answered and PASSED before `approved`/T9:

   > **Q (D1):** In the `Instr::Select` arm (`expr.rs:648-656`), `b = stack[top-1]` and `edge = stack[top-4]` —
   > `b` is read from the shallowest index and `edge` from the deepest. Trace why: which argument of
   > `select(edge,x,a,b)` gets pushed onto the postfix stack FIRST, and which LAST — and does that match, or
   > invert, the order the source text is written in?

   Booked into `D` on the board row below; cleared at `in-review` per T9's `D=∅` guard.

---

## Requirements

### Functional

- [x] `select(edge, x, a, b) = a` when `x < edge`, else `b` (so `x == edge ⇒ b`, matching `step`'s convention).
      (`parse_select_exact_postfix`)
- [x] `select(edge, x, a, b) ≡ mix(a, b, step(edge, x))` — bit-for-bit oracle match. (`select_equals_mix_of_step`)
- [x] A 5-deep literal-operand nested `select` chain parses; a 6-deep chain rejects `TooDeep`.
      (`parse_select_nesting_depth`)
- [x] `select` discards a non-finite untaken branch — passes `finite_over` where the equivalent `mix` composition of
      the same expression fails it. (`select_discards_nonfinite_untaken_branch`, grid-aligned over `[-4,4]` @ N=257
      so the pole at `s=0` lands exactly on sample index 128 — same discipline as `domain_pole_on_grid_is_caught`.)
- [x] Wrong argument count (`select(a,b,c)`, `select(a,b,c,d,e)`) rejects with `ExprError::ArityMismatch`.
      (`error_select_wrong_arity`)
- [x] A config-wire `.bin` carrying opcode 19 round-trips byte-exact and decodes on the lean `dist-core` flavor.
      (`roundtrip_select_shape_program`, `hostile_select_underflow_rejected` — both feature flavors green.)

### Non-functional

- [x] `stack_depth` + `validate_program` stay exhaustive over `Instr` (no `_` wildcard) — `Instr::Select` is a
      compile error until both are updated. (Verified: build failed until both arms were added, per plan.)
- [x] No per-frame `panic!` reachable from any authored or wire-supplied program (underflow on a hostile
      opcode-19 blob rejects at `validate_program`, never panics `eval_expr`). (`hostile_select_underflow_rejected`)
- [x] `WIRE_VERSION` unchanged (still 4); every pre-existing v2+ blob (including ones using `step`/`mix`) still
      decodes byte-identically — full existing suite green on both flavors.
- [x] `MAX_STACK`/`MAX_TOKENS`/`MAX_INSTRS`/`MAX_CHARS` unchanged (not touched by this RFC).
- [x] No new `#[wasm_bindgen]` export; parser additions DCE from the lean flavor same as the multiarg precedent;
      `.d.ts` byte-identical after rebuild (`wasm-pack build --release --target bundler`, diffed byte-for-byte —
      zero-diff).
- [x] Determinism preserved — same `(program, v)` ⇒ bit-identical `f32` (§11; `eval_is_bit_deterministic` and the
      oracle test's `.to_bits()` comparisons exercise this for `Select` specifically).

---

## Non-goals

- **No N-way `match`/pattern-matching function.** Declined this session (Options considered) — nested `select`
  (≤5 deep for literal operands) covers the near-term need; revisit only if that ceiling is actually hit.
- **No removal or deprecation of `step`/`mix`.** Additive only, per Tiger's explicit call.
- **No GLSL-side change.** `road.frag.glsl`'s `step()`/`mix()` branchless composition is untouched — the
  warp-divergence discipline (`feedback_shader_branching`) stays in force there; this RFC is CPU-side only.
- **No studio UI change.** No function palette, autocomplete, or docs panel — same as `expr-multiarg-functions`.
- **No `decode.rs` JS-key threading.** `select`'s errors collapse into the same generic `"expr"` studio key as every
  other `ExprError` variant, same deferred status as `expr-multiarg-functions` left `ArityMismatch` in.
- **No `WIRE_VERSION` bump / multi-version decode.**

---

## Open Questions

None — scope (binary `select`, additive not replacing) was resolved interactively with Tiger this session (two
choices, both "Recommended" options accepted); the domain-safety and nesting-depth consequences that would otherwise
be Open Questions are worked out and stated as decisions in Architecture above, for Tiger to bless or reject at T3.

---

## Constraints

- **The stack-safety proof is BLOCKING and must move with the enum**, same discipline as `expr-multiarg-functions`
  (`feedback_shape_guard_match_sibling_depth`): `Instr::Select` must be classified in both `stack_depth` and
  `validate_program` with its true arity (need ≥4, depth −3) — `read_program` trusts `validate_program` on
  untrusted wire input, so a mis-proof is a per-frame panic on a hostile blob.
- **`select`'s `edge`/`x` order and `x < edge` comparison must match `step`'s exactly** — a divergent convention
  between the two would silently break the `select_equals_mix_of_step` oracle identity and confuse any author who
  knows one and reaches for the other.
- **Additive wire only.** Opcode 19, no existing byte changes (`feedback_codec_twin_pin_edge_cases` — pin the
  round-trip *and* a truncated/short-operand hostile fixture).
- **Verify `.d.ts` unchanged** after the wasm rebuild (`feedback_macro_expands_to_wasm_bindgen_impl`).

---

## Sub-tasks

See Implementation Plan. The one arm worth pre-committing in the doc (mirrors `expr-multiarg-functions`'s own
"riskiest geometry" callout):

```rust
Instr::Select => {
    let b = stack[top - 1];
    let a = stack[top - 2];
    let x = stack[top - 3];
    let edge = stack[top - 4];
    top -= 3;
    stack[top - 1] = if x < edge { a } else { b };
}
```

---

## References

| Topic | File / URL |
|-------|-----------|
| Parent RFC — expr engine origin, grammar OQ1–OQ4, the v1 fn set | `.claude/tasks/scenery-shape-equation.md` |
| Immediate precedent — arity-generic arg-list loop, exhaustive-match forcing function, `step`/`mix` semantics this RFC extends | `.claude/tasks/expr-multiarg-functions.md` (committed `a78a0e3`) |
| `Instr` enum · `FnKind` · arity classes | `packages/wasm-engine/src/expr.rs:58-78`, `:144-186` |
| Arg-list parser (already arity-generic — no change needed) | `expr.rs:389-406` |
| Stack-safety proofs — the crux | `expr.rs:426-495` (`stack_depth`), `:497-550` (`validate_program`) |
| Per-frame eval seam, `Step`/`Mix`'s existing arms (the pattern extended) | `expr.rs:556-637` (`eval_expr`), esp. `:610-624` |
| Domain-safety sampler (the Architecture consequence) | `expr.rs:645-665` (`span_over`/`finite_over`); `contract.rs:1125,1195` (O10 call sites) |
| Wire opcode codec | `config_wire.rs:728-748` (`instr_opcode`), `:1095`-adjacent (`read_instr`) |
| GPU warp divergence — why the GLSL discipline does NOT apply here | `ENGINE_FOUNDATIONS.md §16`; `feedback_shader_branching.md` (the standing GLSL rule, unaffected) |
| Char/token/instr cap headroom this nesting bound sits inside | Task 1 this session — `MAX_CHARS`/`MAX_TOKENS`/`MAX_INSTRS` 32× re-scale, 2026-08-03 |

*Reference-attachment note: following the parent leaf's own precedent, `expr.rs`'s core claims are backed by
verified `file:line` + the two prior expr RFCs, not the graphics-domain Foundations §-cards — this RFC cites §16
only as the contrastive reference explaining why the GPU-side discipline is out of scope here.*
