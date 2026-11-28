# Task: Expr Multi-Arg Functions — `max` · `min` · `mix` · `step` · `clamp`

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Add a row there for this RFC. -->

## Summary

> The hand-rolled equation engine (`expr.rs`, the shared curve-engine leaf behind every `shape` binding — scenery
> **and** text) speaks only **unary** functions today: `sin cos sqrt abs exp sign`, each `fn '(' expr ')'`. This RFC
> adds the five **multi-argument** functions Tiger requested — `max(a,b)`, `min(a,b)`, `mix(a,b,t) = (1−t)·a + t·b`,
> `step(edge,x) = x<edge ? 0 : 1`, `clamp(x,lo,hi)` — all five **GLSL builtin functions**, continuing the expr
> language's GLSL-parity vocabulary (its existing `sin cos sqrt abs exp sign` are GLSL builtins too), and giving the
> CPU-side shape language piecewise on/off (`step`), blends (`mix`), and bounded envelopes (`min`/`max`/`clamp`). **The one real cost is paid once:**
> generalizing the parser's single-argument `atom` rule into a comma-separated **argument list** with a per-function
> **arity**; after that, all five functions are cheap arms. The accepted tradeoff: a slightly larger grammar and two
> new stack-arity classes (binary → `depth −1`, **ternary → `depth −2`**), whose stack-safety proof
> (`validate_program`) must be extended in lockstep or a hostile config-wire blob can underflow-panic `eval_expr` per
> frame. No new `#[wasm_bindgen]` export, **no `WIRE_VERSION` bump** (additive opcodes), and zero studio-UI change.

---

## Context

**What exists.** `expr.rs` compiles an authored string (`"y = 16*sin(t)^3"`) once at construction into a postfix
`ExprProgram`, then evaluates it per frame on a fixed `[f32; MAX_STACK]` stack — O(instrs), zero-alloc, no recursion
(`scenery-shape-equation` Design §8). The function grammar is **strictly unary** (`expr.rs:17,22`):

```text
atom := number | VAR | 'pi' | fn '(' expr ')' | '(' expr ')'
fn   := 'sin' | 'cos' | 'sqrt' | 'abs' | 'exp' | 'sign'
```

Each `fn` compiles to a unary `Instr` that **rewrites the top of stack in place** (`eval_expr`, `expr.rs:495-506`).

**Why `min`/`max` are absent — and why that reverses cleanly now.** `expr.rs:121-122` records the v1 exclusion
verbatim: *"`tan`/`ln`/`min`/`max` are deliberately OUT (pole factory / no gallery client / not-±3-LOC)."* Reading the
three reasons against the four names precisely:

- **"pole factory"** is the `tan`/`ln` objection (poles at `π/2+kπ`; undefined at `≤0`) — it **never applied to
  `min`/`max`**, which are finite-total on finite input.
- **"no gallery client"** applied to `min`/`max`: nothing in the v1 shape gallery needed them.
- **"not-±3-LOC"** applied to `min`/`max`: 2-argument functions need comma/arity machinery the unary `atom` rule
  cannot express — more than the ±3-LOC each unary fn cost.

This RFC discharges both `min`/`max` objections: the **client** is Tiger's request (plus GLSL-parity expressiveness),
and the **arg-list machinery** is built once here. `mix`/`step`/`clamp` were **never** on the v1 reject list — they are
net-new capability, not a reversal.

**The surface that must move in lockstep (the crux).** Adding an `Instr` variant is not local. Four `match`es over
`Instr` are **exhaustive** (Rust compile-errors on an unhandled variant — a fail-safe forcing function), and one over
raw bytes:

| consumer | file:line | role | on a new variant |
|----------|-----------|------|------------------|
| `eval_expr`        | `expr.rs:462` | per-frame evaluation | compiler forces an arm |
| `instr_opcode`     | `config_wire.rs:658` | wire **encode** (Instr→byte) | compiler forces an arm |
| `stack_depth`      | `expr.rs:366` | parse-time depth proof | ⚠ ends in `_ => {}` — silent |
| `validate_program` | `expr.rs:423` | **untrusted-wire** re-proof | ⚠ ends in `_ => …` (unary) — silent |
| `read_instr`       | `config_wire.rs:1095` | wire **decode** (byte→Instr) | `_ => BadProgram` (correct) |

The two `_`-wildcard matches are the trap: a **ternary** op that falls into the "unary" wildcard is proven as
`need ≥ 1 / shrink 0` instead of `need ≥ 3 / shrink 2` — a stack-invalid stream passes `validate_program`, and
`eval_expr` then does `top -= 2` on a 1-deep stack. Since `read_program` (`config_wire.rs:1087`) trusts
`validate_program` on an **untrusted** blob, that is a per-frame underflow panic on a hostile `.bin` — a Core
Principle 3 violation. The fix is to drop the wildcard in those two (below).

**No TS mirror.** The studio passes the raw authored string straight to `Engine::new` → `decode.rs` → `expr::parse`;
the only validator is the Rust tokenizer's closed set. There is no studio-side function palette or allowlist (grep:
none), so new functions are usable the instant the parser accepts them — **zero `apps/studio` change**.

---

## Decision

Generalize the parser's `atom` function rule from a single argument to a **comma-separated argument list sized by a
per-`FnKind` arity**, and add the five functions as new `Instr` variants: three **binary** (`Max`, `Min`, `Step` —
`depth −1`, joining the existing binary arms) and two **ternary** (`Mix`, `Clamp` — a **new** `depth −2` class).
`clamp` compiles to the **panic-free** `x.max(lo).min(hi)` (never `f32::clamp`, which panics when `lo > hi`). A wrong
argument count (`max(1)`, `mix(a,b)`) rejects with a **dedicated `ExprError::ArityMismatch`** unit variant (Tiger's
call, 2026-07-17) — distinct from `Syntax` at the Rust type level, matching every other `ExprError` arm's field-less
style. `decode.rs` still collapses every `ExprError` variant (this one included) to one generic JS key
(`.map_err(|_| err("expr"))`, `decode.rs:467`) — giving studio a distinct message per error kind is a separate,
deferred concern (Non-goals). The wire gains additive opcodes 14–18 with **no `WIRE_VERSION` bump** (existing bytes unchanged; an old engine meeting a new
opcode fails loud via `read_instr`'s `_ => BadProgram`, never a mis-read). `stack_depth` and `validate_program` are
converted to **exhaustive** matches (unary ops listed explicitly, `_` wildcard removed) so any future `Instr` variant
is a **compile error** in the stack-safety proofs rather than a silent mis-proof.

---

## Architecture / Design

### The stack machine gains a ternary class

Every `Instr` is one of four stack shapes. The two existing operand-consuming shapes (`grow +1`, `binary −1`) plus the
in-place unary rewrite already exist; **ternary (`−2`) is the one genuinely new shape.**

```
op class        arity  live-in → live-out   depth Δ   validate guard   members
─────────────────────────────────────────────────────────────────────────────────────────
Push / LoadVar    —      k    →  k+1           +1      max ≤ 16         Push, LoadVar
unary             1      k    →  k              0      need ≥ 1         Neg Sin Cos Sqrt Abs Exp Sign
binary            2      k    →  k−1           −1      need ≥ 2         Add Sub Mul Div Pow  + Max Min Step  ← P1
ternary           3      k    →  k−2           −2      need ≥ 3         Mix Clamp                            ← P2 (NEW)
```

**Ternary eval — the index care.** For `mix(a,b,t)` the parser emits `<a…> <b…> <t…> Mix`, so at `Mix` the operands are
`a` (deepest) `b` `t` (top). Read all three *before* shrinking, then write the result into `a`'s slot:

```
postfix:            … a   b   t   Mix
stack before Mix:  [ … , a , b , t ]        top ─┐
index:                 ↑     ↑     ↑              │  t = stack[top-1]
                     top-3  top-2  top-1          │  b = stack[top-2]
                                                  │  a = stack[top-3]
Mix:  top -= 2                                    │  stack[top-1] ← (1-t)·a + t·b
stack after Mix:   [ … , r ]                 top ─┘  (r sits in a's old slot; top-3 == new top-1)
```

`clamp(x,lo,hi)` reads `hi=top-1, lo=top-2, x=top-3` the same way. **`step(edge,x)`** (binary, non-commutative) has
`edge` deeper and `x` on top: after `top -= 1`, `stack[top]=x`, `stack[top-1]=edge`, result `= x < edge ? 0 : 1`.
`max`/`min` are the commutative simple case (`stack[top-1] = stack[top-1].max(stack[top])`).

### Argument-list parsing (paid once, in P1)

The unary `atom` Fn branch (`expr.rs:341-350`) parses exactly one `expr`. Generalize it to a loop sized by arity:

```rust
Some(Token::Fn(kind)) => {
    if self.bump() != Some(Token::LParen) { return Err(ExprError::Syntax); }  // fn without '(' — unrelated to arity
    self.expr()?;                              // first argument
    for _ in 1..kind.arity() {                 // arity-1 more, comma-separated
        if self.bump() != Some(Token::Comma) { return Err(ExprError::ArityMismatch); }  // too FEW args
        self.expr()?;
    }
    match self.bump() {
        Some(Token::RParen) => {}
        Some(Token::Comma) => return Err(ExprError::ArityMismatch), // too MANY args
        _ => return Err(ExprError::Syntax),                        // truly malformed / dangling
    }
    self.out.push(kind.instr());
}
```

Arity is enforced **structurally**, and the two violation shapes now raise the dedicated variant: `max(a)` → the loop
expects `,`, sees `)` → **`ArityMismatch`** (too few); `max(a,b,c)` → after `b` the trailing match expects `)`, sees
`,` → **`ArityMismatch`** (too many); `mix(a,b)` → same too-few shape → **`ArityMismatch`**. A missing `(` after the
fn name (`sin x`) or a missing `)` at end-of-input (`max(1`) are genuinely malformed syntax, not an arity count, and
still fall through to `Syntax` (traced above: pinned by the existing `error_fn_without_parens` test, unaffected). The
loop is written in **P1** with arity 2 (`max`/`min`/`step`); **P2** adds arity-3 `FnKind`s and the *same loop and
arity-error logic* handles them with zero new parser code — this is the "pay the arg-list cost once, ternary rides
it for free" thesis, demonstrated by construction. `Token::Comma` is a new single-char token counted toward
`MAX_TOKENS` like any other; it is consumed only inside this branch, so a stray top-level comma leaves a dangling
token caught by the existing `parser.pos != tokens.len()` check (`expr.rs:398`).

### Options considered

- **Arity-generic arg loop (chosen).** One `for _ in 1..arity()` covers 1/2/3-ary uniformly; adding a function is a
  `FnKind` variant + an `arity()` row + an `Instr` + eval/opcode arms. Minimal, uniform, extends to any future n-ary fn.
- **Hand-written per-arity branches** (`parse_binary_fn` / `parse_ternary_fn`). Rejected: duplicates the LParen/comma/
  RParen prelude at two sites (DRY, PRINCIPLES §20) for no gain over the loop.
- **`f32::clamp` for `clamp`.** Rejected — **panics** when `lo > hi`; `lo`/`hi` are runtime expression values
  unvalidatable at parse, so this is a per-frame panic waiting on a crafted input (Core Principle 3). `x.max(lo).min(hi)`
  is the panic-free equivalent (convention: `lo > hi ⇒ hi`), deterministic (§11).
- **Reuse `ExprError::Syntax` for arity mismatch.** Rejected (Tiger, 2026-07-17) — the initial v1 draft leaned this
  way since `decode.rs` collapses every variant to one generic key today anyway (no *current* user-visible
  difference), but a distinct `ArityMismatch` variant is worth the enum-arm cost on its own: precise `cargo test`
  pins (`Err(ArityMismatch)` vs `Err(Syntax)` are different assertions), and it's the type-level hook a future
  `decode.rs` threading pass would read from — without it, that follow-up would need to re-derive "was this an arity
  failure" from string matching or not at all.
- **Bump `WIRE_VERSION` 2→3.** Rejected — `decode` gates on `version != WIRE_VERSION` (strict equality, single
  version, `config_wire.rs:752`), so a bump **rejects every existing v2 `.bin`**. Additive opcodes change no existing
  byte; forward-incompat (new blob on old engine) already fails loud via `read_instr`'s `_ => BadProgram` — a rejection,
  not a mis-read, so the wire's "never mis-reads" invariant holds **without** a bump.

---

## Implementation Plan

Split **by arity**, not by file — `instr_opcode`/`eval_expr` are exhaustive over `Instr`, so adding a variant forces
touching `config_wire.rs` and `expr.rs` in the **same** phase (a file-based split would not compile). Each arity phase
is a compilable, testable MVP.

### Phase 1 — binary functions (`max`, `min`, `step`) + the arg-list machinery

1. `Token::Comma`; tokenize `,` (`expr.rs:170-181` byte match) and identifiers `max`/`min`/`step` (`:213-224`).
2. `FnKind::{Max,Min,Step}` + `fn arity(self) -> usize` (returns 2 for these; **1** for the six existing) + extend
   `FnKind::instr` (`:135-144`).
3. **`ExprError::ArityMismatch`** — a new unit variant (matching every sibling arm's field-less style), doc-commented
   like its neighbors (`:87-102`).
4. Generalize the `atom` Fn branch to the arity loop, raising `ArityMismatch` at the two arity-violation points and
   keeping `Syntax` for a genuinely missing `(`/`)` (above).
5. `Instr::{Max,Min,Step}` (`:47-62`); eval arms in `eval_expr` — `Max`/`Min` via `f32::max`/`min`, `Step` via the
   `edge`-below/`x`-on-top order.
6. **Convert `stack_depth` and `validate_program` to exhaustive matches** — list the six unary ops explicitly, drop the
   `_` wildcard, add `Max|Min|Step` to the binary arm (`−1` / `need ≥ 2`). No behavior change yet; this arms the
   compile-error safety net so P2 *cannot* forget the ternary arm.
7. Wire opcodes: `instr_opcode` `Max=>14, Min=>15, Step=>16` (`config_wire.rs:658`); `read_instr` `14=>Max,…`
   (`:1095`).
8. Update the stale module-doc grammar (`expr.rs:17` `atom` rule → arg-list form; `:22` `fn :=` set) and the
   `FnKind` comment (`:121-122`).
9. **Test gate (objective):** `cargo test -p wasm-engine` green, including new `expr_test.rs` pins —
   `parse_max_min_exact_postfix` (`max(3,2)` postfix + `eval_expr → 3.0`, `min → 2.0`), `parse_step_piecewise`
   (`step(edge,x)` both sides of the edge, incl. `x == edge ⇒ 1.0`), `error_fn_wrong_arity` (`max(1)` **and**
   `max(1,2,3)` ⇒ `Err(ExprError::ArityMismatch)`, distinct from `error_fn_without_parens`'s existing `Err(Syntax)`
   pin for `sin x`) — and the full existing gate unchanged.
10. **Comprehension gate:** AI asks one unpredictable ≤3-line question (e.g. trace which stack slot holds `edge` vs
    `x` at the `Step` arm, or why `max(1)` is now `ArityMismatch` while `sin x` stays `Syntax`).

### Phase 2 — ternary functions (`mix`, `clamp`)

1. `FnKind::{Mix,Clamp}` (`arity()` → 3); identifiers `mix`/`clamp` in the tokenizer. The P1 arg-list loop already
   parses arity 3 — no parser change.
2. `Instr::{Mix,Clamp}`. The four exhaustive `Instr` matches now **fail to compile** until handled — the forcing
   function fires:
   - `eval_expr`: `Mix` = `(1-t)·a + t·b`; `Clamp` = `x.max(lo).min(hi)` (**panic-free**, documented `lo>hi ⇒ hi`).
   - `stack_depth`: `Mix | Clamp => depth -= 2`.
   - `validate_program`: `Mix | Clamp => { if depth < 3 { return None; } depth -= 2; }`.
   - `instr_opcode`: `Mix => 17, Clamp => 18`; `read_instr`: `17 => Mix, 18 => Clamp`.
3. **Test gate (objective):** `cargo test -p wasm-engine` green, including:
   - `expr_test.rs` — `parse_mix_lerp_oracle` (`mix(0,10,0.25) = 2.5`, `t=0 ⇒ a`, `t=1 ⇒ b`), `parse_clamp_bounds`
     (below/in/above, **and** `lo>hi` returns `hi` without panic), `parse_ternary_depth` (a `mix` of `mix`s stays
     inside `MAX_STACK` / rejects past it as `TooDeep`), `error_ternary_wrong_arity` (`mix(a,b)` **and**
     `clamp(a,b,c,d)` ⇒ `Err(ExprError::ArityMismatch)` — the P1 arity-check logic handles arity 3 with no new
     parser code; this only adds the test cases).
   - **The stack-safety FACT pin (riskiest geometry, Principle 1):** `validate_program(&[Push(_),Push(_),Mix]) == None`
     (2 operands, ternary needs 3) **and** `validate_program(&[Push(_),Push(_),Push(_),Mix]) == Some(3)` — fails the
     instant `Mix` is mis-classified as unary.
   - `config_wire_test.rs` — a round-trip of a `shape` binding whose program uses `mix`/`clamp`/`step`
     (`roundtrip(config) == config`, no `WIRE_VERSION` change), and a hostile-blob pin: an opcode-17 stream with too
     few operands decodes to `Err(WireError::BadProgram(_))`, never a panic.
4. **Comprehension gate:** AI asks one unpredictable ≤3-line question (e.g. why `f32::clamp` is banned here; or why a
   ternary op in the old `_` wildcard would have passed `validate_program` yet crashed `eval_expr`).

---

## Requirements

### Functional

- [x] `max(3,2) = 3`, `min(3,2) = 2` — commutative binary extrema. (`parse_max_min_exact_postfix`)
- [x] `mix(a,b,t) = (1−t)·a + t·b` — `mix(0,10,0.25) = 2.5`; `t=0 ⇒ a`, `t=1 ⇒ b`. (`parse_mix_lerp_oracle`)
- [x] `step(edge,x) = 0.0` when `x < edge`, else `1.0` (so `x == edge ⇒ 1.0`). (`parse_step_piecewise`)
- [x] `clamp(x,lo,hi)` — `x` bounded to `[lo,hi]`; `lo>hi` returns `hi` (no panic). (`parse_clamp_bounds`)
- [x] Wrong argument count (`max(1)`, `mix(a,b)`, `clamp(a,b,c,d)`) rejects fail-loud at parse with a dedicated
      `ExprError::ArityMismatch` — distinct from `Syntax` at the Rust type level. (`error_fn_wrong_arity`,
      `error_ternary_wrong_arity`)
- [x] A config-wire `.bin` carrying these opcodes round-trips byte-exact and decodes on the lean `dist-core` flavor.
      (`roundtrip_multiarg_shape_program`; `cargo test -p wasm-engine --no-default-features` green (37/37
      `expr_test.rs`, 34/34 `config_wire_test.rs`) — NOT `--features studio`, which is a no-op since
      `default = ["studio"]`; `bun run build:core` wasm target also builds clean)

### Non-functional

- [x] `stack_depth` + `validate_program` are exhaustive over `Instr` (no `_` wildcard) — a future variant is a compile
      error, not a silent mis-proof. (verified: adding a variant without config_wire.rs's arms fails E0004 first)
- [x] No per-frame `panic!` reachable from any authored or wire-supplied program (`clamp`/underflow — Core Principle 3).
      (`hostile_ternary_underflow_rejected`, `validate_program_rejects_ternary_arity_underflow`)
- [x] `WIRE_VERSION` unchanged; every pre-existing v2 blob still decodes byte-identically. (still `2`; all pre-existing
      round-trip/fixture tests green unchanged)
- [x] No new `#[wasm_bindgen]` export; parser additions DCE from the lean flavor (sole caller `decode.rs` is
      `studio`-gated, `lib.rs:54`); eval/validate/opcode additions ship in **both** flavors. (`.d.ts` diffed
      byte-identical after `bun run build:full`; `bun run build:core` — the true `--no-default-features` wasm
      target — also builds clean; both flavors' `cargo test` green, confirmed genuinely distinct runs)
- [x] `MAX_STACK`/`MAX_TOKENS`/`MAX_INSTRS`/`MAX_CHARS` unchanged (a comma is one token; ternary transient depth is
      covered by the existing depth proof). (`parse_ternary_depth` proves the k=7/k=8 boundary at the existing cap)
- [x] Determinism preserved — same `(program, v)` ⇒ bit-identical `f32` (§11). (pre-existing `eval_is_bit_deterministic`
      unaffected; no new nondeterminism introduced — no floats read from anything but the fixed stack/args)

---

## Non-goals

- **No other functions.** `tan`/`ln` (pole factory), `mod`/`fract`/`smoothstep`/`atan2`/`pow2` — out; add later only
  with a client and a domain story.
- **No studio UI.** No function palette, autocomplete, or docs panel (none exists; raw-string authoring stands).
- **No `decode.rs` JS-key threading for `ArityMismatch`.** The new variant is a Rust-side type-precision win only —
  `decode.rs:467`'s `.map_err(|_| err("expr"))` still collapses every `ExprError` (this one included) to one generic
  JS key, so studio shows no distinct message today. Teaching `decode.rs` to forward a per-variant (or per-field)
  code is a separate, deferred concern.
- **No `WIRE_VERSION` bump / multi-version decode.** Teaching `decode` to accept a version *range* is a separate
  concern; here the wire stays v2 additively.
- **No `spring.rs` / oscillation change.** This is the `expr` leaf only; springs and LFOs are untouched.
- **No new variable sources or coupling.** The `x`/`t`/`s` spelling set and O10 validation are unchanged (functions are
  orthogonal to variables).

---

## Open Questions

None. (Was one: the arity-mismatch error code — resolved 2026-07-17, Tiger: a dedicated `ExprError::ArityMismatch`
unit variant, not a reuse of `Syntax`. See Decision for the full reasoning, including the `decode.rs` boundary caveat
carried forward into Non-goals.)

---

## Constraints

- **The stack-safety proof is BLOCKING and must move with the enum.** Every new `Instr` MUST be classified in
  `stack_depth` **and** `validate_program` with its true arity. These two are converted to exhaustive matches (no `_`)
  so the compiler enforces this — `read_program` trusts `validate_program` on untrusted wire input, so a mis-proof is a
  per-frame panic on a hostile blob (Core Principle 3 / PRINCIPLES §7; `feedback_shape_guard_match_sibling_depth`).
- **`ExprError::ArityMismatch` is a plain unit variant** — no payload (fn name / expected / got), matching every
  sibling arm's field-less style (`expr.rs:87-102`). A richer payload is only worth adding alongside the `decode.rs`
  threading follow-up (Non-goals) — don't pre-build it now for a consumer that doesn't exist yet.
- **No `f32::clamp` in `eval_expr`.** It panics on `lo > hi`; use `x.max(lo).min(hi)` and document the convention
  inline (the `sign(0)=0` comment at `expr.rs:501-505` is the precedent).
- **`read_instr` keeps its `_ => BadProgram`.** It matches over raw `u8`, so an unknown byte must fail loud — that
  wildcard is correct and stays (do not "make it exhaustive").
- **Additive wire only.** New opcodes take the next free values (14–18); no existing opcode/byte layout changes
  (`feedback_codec_twin_pin_edge_cases` — pin the round-trip *and* a truncated/short-operand hostile fixture).
- **Verify `.d.ts` unchanged** after the wasm rebuild — no new exported symbol crosses the seam
  (`feedback_macro_expands_to_wasm_bindgen_impl`).

---

## Sub-tasks

See the Implementation Plan phases. Concrete arms (P2 `eval_expr`, the riskiest):

```rust
// ternary — read all operands BEFORE shrinking; write into the deepest operand's slot.
Instr::Mix => {
    let t = stack[top - 1];
    let b = stack[top - 2];
    let a = stack[top - 3];
    top -= 2;
    stack[top - 1] = (1.0 - t) * a + t * b;
}
Instr::Clamp => {
    let hi = stack[top - 1];
    let lo = stack[top - 2];
    let x = stack[top - 3];
    top -= 2;
    // panic-free: f32::clamp PANICS when lo > hi (runtime expr values, unvalidatable at parse).
    // Convention: lo > hi ⇒ hi. Deterministic (§11), fail-loud discipline (CP3).
    stack[top - 1] = x.max(lo).min(hi);
}
```

---

## References

| Topic | File / URL |
|-------|-----------|
| Parent RFC — expr engine origin, grammar OQ1–OQ4, the v1 fn set | `.claude/tasks/scenery-shape-equation.md` |
| Grammar / parser (`atom` Fn branch, `term`) | `packages/wasm-engine/src/expr.rs:277-361` |
| `Instr` enum · `FnKind` · `instr()` (arity classes) | `expr.rs:44-62`, `:121-145` |
| Stack-safety proofs — **the crux** | `expr.rs:363-380` (`stack_depth`), `:415-456` (`validate_program`) |
| Per-frame eval seam (unary arms = the pattern to extend) | `expr.rs:458-510` (`eval_expr`) |
| Wire opcode codec (encode/decode) | `config_wire.rs:658-675` (`instr_opcode`), `:1071-1114` (`read_program`/`read_instr`) |
| `WIRE_VERSION` strict-equality gate (why no bump) | `config_wire.rs:63-69`, `:749-753` |
| `decode.rs` collapses every `ExprError` to one JS key (why `ArityMismatch` alone doesn't reach studio) | `decode.rs:467` — `.map_err(\|_\| err("expr"))` |
| FACT-pin homes (test gates) | `packages/wasm-engine/tests/expr_test.rs`, `tests/config_wire_test.rs` |
| Fail-loud at the untrusted boundary · build flavors | Foundations §6 (construction decoders / DCE); PRINCIPLES §7; Core Principle 3 |
| GLSL-builtin vocabulary (parity — expr already mirrors GLSL: `sin cos sqrt abs exp sign`) | GLSL ES 1.00 builtins; Foundations §7 |

*Reference-attachment note: the `expr` grammar/eval core is the isolated curve-engine leaf, deliberately outside the
graphics-domain Foundations §-cards (§1–16) — its load-bearing claims are backed by verified `file:line` + the parent
`scenery-shape-equation` RFC. Foundations §6/§7 are cited only for the wire/build-flavor/fail-loud and GLSL-parity
surfaces this RFC touches.*
