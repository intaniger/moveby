//! FACT pins for the hand-rolled equation engine (`expr.rs`) — the scenery-shape-equation P1 gate:
//! (a) parse fixtures · (b) precedence pins · (c) error pins · (d) determinism · (e) domain pins,
//! including the HONEST between-samples-pole residual (OQ1: one pole the sampler catches, one it
//! demonstrably misses). All fixture numbers derive from in-test arithmetic, never prose.

use wasm_engine::expr::{
    ExprError, Instr, MAX_CHARS, MAX_INSTRS, MAX_STACK, MAX_TOKENS, VarSpelling, eval_expr,
    finite_over, parse, span_over, validate_program,
};

// ── (a) parse fixtures ────────────────────────────────────────────────────────────────────────────

/// Tiger's own example exercises the grammar corners at once: the `y =` prefix (stripped), `^`, and
/// implicit multiplication `3x`. The postfix is pinned EXACTLY (RFC §2), and its proven stack depth
/// is 3 (LoadVar·Push = +1 each: [1] x, [2] 2, pow [1], [2] 3, [3] x ← the max, mul [2], add [1] …).
#[test]
fn parse_tiger_example_exact_postfix() {
    let p = parse("y = x^2 + 3x + 4").expect("well-formed");
    assert_eq!(
        p.instrs,
        [
            Instr::LoadVar,
            Instr::Push(2.0),
            Instr::Pow,
            Instr::Push(3.0),
            Instr::LoadVar,
            Instr::Mul,
            Instr::Add,
            Instr::Push(4.0),
            Instr::Add,
        ]
    );
    assert_eq!(p.depth, 3);
    assert_eq!(p.spelling, Some(VarSpelling::X));
    // f(3) = 9 + 9 + 4 = 22 (exact in f32)
    assert_eq!(eval_expr(&p, 3.0), 22.0);
}

/// The rainbow arch: 9 − 0.25x² hits {0, 9, 0} at x ∈ {−6, 0, +6} — exact (0.25·36 = 9 in f32).
#[test]
fn parse_rainbow_and_eval_oracle_points() {
    let p = parse("9 - 0.25*x^2").expect("well-formed");
    assert_eq!(p.spelling, Some(VarSpelling::X));
    assert_eq!(eval_expr(&p, -6.0), 0.0);
    assert_eq!(eval_expr(&p, 0.0), 9.0);
    assert_eq!(eval_expr(&p, 6.0), 0.0);
}

/// The heart's x-axis: `sin(t)^3` must bind as (sin(t))³ — the fn atom is closed before `^` applies.
#[test]
fn parse_heart_x_axis() {
    let p = parse("16*sin(t)^3").expect("well-formed");
    assert_eq!(p.spelling, Some(VarSpelling::T));
    assert!(p.instrs.len() <= MAX_INSTRS);
    // t = pi/2: sin = 1 ⇒ 16; t = 0 ⇒ 0.
    assert_eq!(eval_expr(&p, std::f32::consts::FRAC_PI_2), 16.0);
    assert_eq!(eval_expr(&p, 0.0), 0.0);
}

/// The gallery's worst-case axis (the butterfly) parses comfortably inside every cap: nested fns,
/// `exp`, implicit `4t`, a fractional argument `t/12`, and a 5th power.
#[test]
fn parse_butterfly_axis_inside_caps() {
    let p = parse("sin(t)*(exp(cos(t)) - 2*cos(4t) - sin(t/12)^5)").expect("well-formed");
    assert_eq!(p.spelling, Some(VarSpelling::T));
    assert!(p.instrs.len() <= MAX_INSTRS, "instrs = {}", p.instrs.len());
    assert!(p.depth <= 16, "depth = {}", p.depth);
}

/// The heart's y-axis evaluates its own oracle: at t = 0, 0.4·(13 − 5 − 2 − 1) + 8 = 10.
#[test]
fn parse_heart_y_axis_oracle_at_zero() {
    let p = parse("0.4*(13*cos(t) - 5*cos(2t) - 2*cos(3t) - cos(4t)) + 8").expect("well-formed");
    let y = eval_expr(&p, 0.0);
    assert!((y - 10.0).abs() < 1e-5, "y(0) = {y}");
}

/// A constant expression (no variable) is legal and records NO spelling — it binds to any source.
#[test]
fn parse_constant_expression_records_no_spelling() {
    let p = parse("3 + 4*pi").expect("well-formed");
    assert_eq!(p.spelling, None);
    assert_eq!(eval_expr(&p, 123.0), 3.0 + 4.0 * std::f32::consts::PI);
}

/// The `position` source's spelling is `s` (OQ4 strict) — the re-spelled damped wave parses under it.
#[test]
fn parse_damped_wave_records_s() {
    let p = parse("exp(-0.1*abs(s))*sin(5s)").expect("well-formed");
    assert_eq!(p.spelling, Some(VarSpelling::S));
}

// ── (a2) multi-arg parse fixtures (expr-multiarg-functions) ─────────────────────────────────────────

/// `max(3,2) = 3`, `min(3,2) = 2` — commutative binary extrema, postfix pinned exactly.
#[test]
fn parse_max_min_exact_postfix() {
    let m = parse("max(3,2)").expect("well-formed");
    assert_eq!(m.instrs, [Instr::Push(3.0), Instr::Push(2.0), Instr::Max]);
    assert_eq!(eval_expr(&m, 0.0), 3.0);

    let n = parse("min(3,2)").expect("well-formed");
    assert_eq!(n.instrs, [Instr::Push(3.0), Instr::Push(2.0), Instr::Min]);
    assert_eq!(eval_expr(&n, 0.0), 2.0);
}

/// `step(edge,x) = x < edge ? 0 : 1` on both sides of the edge, INCLUDING `x == edge ⇒ 1.0` (not
/// `<=`) — the non-commutative operand order (`edge` deeper, `x` on top) is the risky part.
#[test]
fn parse_step_piecewise() {
    let p = parse("step(2, x)").expect("well-formed");
    assert_eq!(eval_expr(&p, 1.0), 0.0); // x < edge
    assert_eq!(eval_expr(&p, 2.0), 1.0); // x == edge ⇒ 1.0, not 0.0
    assert_eq!(eval_expr(&p, 3.0), 1.0); // x > edge
}

/// `mix(a,b,t) = (1−t)·a + t·b`: the oracle point plus both endpoints (`t=0 ⇒ a`, `t=1 ⇒ b`).
#[test]
fn parse_mix_lerp_oracle() {
    assert_eq!(eval_expr(&parse("mix(0,10,0.25)").unwrap(), 0.0), 2.5);
    assert_eq!(eval_expr(&parse("mix(5,9,0)").unwrap(), 0.0), 5.0);
    assert_eq!(eval_expr(&parse("mix(5,9,1)").unwrap(), 0.0), 9.0);
}

/// `clamp(x,lo,hi)` below/in/above the range, AND the `lo > hi ⇒ hi` panic-free convention (never
/// `f32::clamp`, which panics on that input — Core Principle 3).
#[test]
fn parse_clamp_bounds() {
    assert_eq!(eval_expr(&parse("clamp(-1,0,10)").unwrap(), 0.0), 0.0); // below
    assert_eq!(eval_expr(&parse("clamp(5,0,10)").unwrap(), 0.0), 5.0); // in range
    assert_eq!(eval_expr(&parse("clamp(15,0,10)").unwrap(), 0.0), 10.0); // above
    assert_eq!(eval_expr(&parse("clamp(5,10,0)").unwrap(), 0.0), 0.0); // lo>hi ⇒ hi, no panic
}

/// A right-nested `mix` chain (nesting in the THIRD argument, so the first two operands of each
/// level stay resident while the next level's own 3 operands stack on top): entering a level at
/// depth `d0`, its own transient adds 3, so a chain of `k` nested calls reaches `T(k) = 2k+1`
/// (`T(1) = 3` for a single leaf-only `mix`; each further nesting level costs +2, not +3, because
/// two of its three operands are the already-counted `a`,`b` before the next level's `t` recurses).
/// `MAX_STACK = 16` ⇒ `k=7` proves depth 15 (fits), `k=8` proves depth 17 (rejects as `TooDeep`).
#[test]
fn parse_ternary_depth() {
    let nest = |k: usize| -> String {
        let mut s = "1".to_string();
        for _ in 0..k {
            s = format!("mix(1,2,{s})");
        }
        s
    };
    let ok = parse(&nest(7)).expect("depth 15 fits inside MAX_STACK");
    assert_eq!(ok.depth, 15);
    assert!(ok.depth <= MAX_STACK);
    assert_eq!(parse(&nest(8)), Err(ExprError::TooDeep));
}

/// Wrong argument count on the P1 binary functions rejects with the DEDICATED `ArityMismatch`
/// variant (Tiger, 2026-07-17) — distinct from `error_fn_without_parens`'s `Err(Syntax)` pin for
/// `sin x` (a missing '(' is genuinely malformed, not a count mismatch).
#[test]
fn error_fn_wrong_arity() {
    assert_eq!(parse("max(1)"), Err(ExprError::ArityMismatch)); // too few
    assert_eq!(parse("max(1,2,3)"), Err(ExprError::ArityMismatch)); // too many
    assert_eq!(parse("sin x"), Err(ExprError::Syntax)); // unaffected: missing '(', not an arity count
}

/// Same arity-check logic, exercised at arity 3 — the P1 loop handles it with zero new parser code
/// (the RFC's "pay the arg-list cost once" thesis, demonstrated for the ternary functions too).
#[test]
fn error_ternary_wrong_arity() {
    assert_eq!(parse("mix(1,2)"), Err(ExprError::ArityMismatch)); // too few
    assert_eq!(parse("clamp(1,2,3,4)"), Err(ExprError::ArityMismatch)); // too many
}

/// The riskiest geometry (Core Principle 1, PRINCIPLES §8): if `Mix`/`Clamp` were mis-classified
/// as unary (need ≥ 1) instead of ternary (need ≥ 3) in `validate_program`, a 2-operand stream
/// would incorrectly pass — this is the untrusted-wire twin of `parse_ternary_depth` above.
#[test]
fn validate_program_rejects_ternary_arity_underflow() {
    assert_eq!(
        validate_program(&[Instr::Push(1.0), Instr::Push(2.0), Instr::Mix]),
        None
    );
    assert_eq!(
        validate_program(&[
            Instr::Push(1.0),
            Instr::Push(2.0),
            Instr::Push(3.0),
            Instr::Mix
        ]),
        Some(3)
    );
}

// ── (a3) select parse fixtures (expr-select-function) ───────────────────────────────────────────────

/// `select(edge,x,a,b) = if x<edge {a} else {b}` — postfix pinned exactly (args parse left to right:
/// `<edge> <x> <a> <b> Select`), evaluated on both sides of the edge AND at `x == edge` (⇒ `b`,
/// matching `step`'s existing `x == edge ⇒ 1.0` convention: the edge belongs to the "not less than"
/// side, so `select` mirrors it exactly rather than diverging).
#[test]
fn parse_select_exact_postfix() {
    let p = parse("select(2, x, 10, 20)").expect("well-formed");
    assert_eq!(
        p.instrs,
        [
            Instr::Push(2.0),
            Instr::LoadVar,
            Instr::Push(10.0),
            Instr::Push(20.0),
            Instr::Select,
        ]
    );
    assert_eq!(p.depth, 4);
    assert_eq!(eval_expr(&p, 1.0), 10.0); // x < edge ⇒ a
    assert_eq!(eval_expr(&p, 2.0), 20.0); // x == edge ⇒ b, not a
    assert_eq!(eval_expr(&p, 3.0), 20.0); // x > edge ⇒ b
}

/// Oracle test: `select(edge,x,a,b)` is the exact collapse of the `mix(a,b,step(edge,x))` idiom it
/// replaces — bit-for-bit at several tuples, not just "looks right" independently (RFC Implementation
/// Plan step 6).
#[test]
fn select_equals_mix_of_step() {
    let cases: &[(f32, f32, f32, f32)] = &[
        (2.0, 1.0, 10.0, 20.0),
        (2.0, 2.0, 10.0, 20.0),
        (2.0, 3.0, 10.0, 20.0),
        (-5.0, -5.0, 0.0, 100.0),
        (0.0, -0.001, -1.0, 1.0),
    ];
    for &(edge, x, a, b) in cases {
        let select_src = format!("select({edge}, {x}, {a}, {b})");
        let mix_src = format!("mix({a}, {b}, step({edge}, {x}))");
        let sv = eval_expr(&parse(&select_src).unwrap(), 0.0);
        let mv = eval_expr(&parse(&mix_src).unwrap(), 0.0);
        assert_eq!(
            sv.to_bits(),
            mv.to_bits(),
            "select{cases:?} vs mix-of-step diverged at ({edge},{x},{a},{b}): {sv} != {mv}"
        );
    }
}

/// The `d(k) = 3k+1` nesting-depth derivation (RFC Architecture), reproduced as a FACT pin: each level
/// nests in the fourth (last) argument, so a chain of `k` nested `select`s reaches proven depth `3k+1`.
/// `k=5` ⇒ depth 16, exactly at `MAX_STACK`; `k=6` ⇒ depth 19, rejects `TooDeep`.
#[test]
fn parse_select_nesting_depth() {
    let nest = |k: usize| -> String {
        let mut s = "1".to_string();
        for _ in 0..k {
            s = format!("select(1,2,3,{s})");
        }
        s
    };
    let ok = parse(&nest(5)).expect("depth 16 fits exactly inside MAX_STACK");
    assert_eq!(ok.depth, 16);
    assert!(ok.depth <= MAX_STACK);
    assert_eq!(parse(&nest(6)), Err(ExprError::TooDeep));
}

/// The domain-safety FACT pin (RFC Architecture): `select` discards a non-finite UNTAKEN branch, so a
/// piecewise expression whose inactive region is non-finite somewhere it's never selected still passes
/// `finite_over` — while the `mix`-based equivalent of the SAME expression fails it (IEEE-754
/// `0*inf=NaN` poisons through the arithmetic blend regardless of which side was "selected"). The two
/// assertions side by side are the proof this is a deliberate precision gain, not an accidental hole.
#[test]
fn select_discards_nonfinite_untaken_branch() {
    // Over [1, 10], 1/s is finite everywhere (s never crosses 0) — the domain straddles the select
    // side that is actually chosen (s >= 0 ⇒ always the `b` = 0 branch here since edge = 0).
    let select_p = parse("select(0, s, 1/s, 0)").expect("well-formed");
    assert!(finite_over(&select_p, 1.0, 10.0, 257));

    // The direct mix(a,b,step(edge,x)) equivalent of the SAME expression: a=1/s, b=0, edge=0, x=s.
    // Domain [-4,4] at N=257 puts s=0 EXACTLY on sample index 128 (step = 8/256 = 1/32, same grid-
    // alignment discipline as `domain_pole_on_grid_is_caught`) — the pole is actually sampled, not
    // merely nearby. At s=0: step(0,0)=1 (s==edge ⇒ 1.0) selects b=0, but the discarded side still
    // gets multiplied by (1-t)=0, and 0*inf=NaN poisons the sampled y regardless of selection.
    let mix_p = parse("mix(1/s, 0, step(0, s))").expect("well-formed");
    assert!(!finite_over(&mix_p, -4.0, 4.0, 257));
    // The select equivalent over the SAME straddling domain still passes — at s=0 (s==edge ⇒ b, same
    // convention as step) the untaken 1/s branch is computed but never arithmetically combined.
    let select_straddle = parse("select(0, s, 1/s, 0)").expect("well-formed");
    assert!(finite_over(&select_straddle, -4.0, 4.0, 257));
}

/// Wrong argument count rejects with `ArityMismatch`, same discipline as every other multi-arg fn.
#[test]
fn error_select_wrong_arity() {
    assert_eq!(parse("select(1,2,3)"), Err(ExprError::ArityMismatch)); // too few
    assert_eq!(parse("select(1,2,3,4,5)"), Err(ExprError::ArityMismatch)); // too many
}

/// The riskiest geometry (untrusted-wire twin of `parse_select_nesting_depth`): a 3-operand stream
/// must be rejected as underflow (need ≥ 4), not mis-classified as some cheaper arity.
#[test]
fn validate_program_rejects_select_arity_underflow() {
    assert_eq!(
        validate_program(&[
            Instr::Push(1.0),
            Instr::Push(2.0),
            Instr::Push(3.0),
            Instr::Select
        ]),
        None
    );
    assert_eq!(
        validate_program(&[
            Instr::Push(1.0),
            Instr::Push(2.0),
            Instr::Push(3.0),
            Instr::Push(4.0),
            Instr::Select
        ]),
        Some(4)
    );
}

// ── (b) precedence pins ───────────────────────────────────────────────────────────────────────────

/// Unary minus sits BELOW '^': -x² = -(x²), never (−x)².
#[test]
fn precedence_unary_minus_below_pow() {
    let p = parse("-x^2").expect("well-formed");
    assert_eq!(eval_expr(&p, 3.0), -9.0);
}

/// '^' is right-associative: 2^3^2 = 2^(3^2) = 2^9 = 512, not (2^3)^2 = 64.
#[test]
fn precedence_pow_right_assoc() {
    let p = parse("2^3^2").expect("well-formed");
    assert_eq!(eval_expr(&p, 0.0), 512.0);
}

/// Implicit multiplication has '*' precedence, left-assoc: 1/2x = (1/2)·x, not 1/(2x).
#[test]
fn precedence_implicit_mult_is_star() {
    let p = parse("1/2x").expect("well-formed");
    assert_eq!(eval_expr(&p, 4.0), 2.0);
}

/// A number directly before '(' multiplies implicitly: 2(x+1) at x = 2 is 6.
#[test]
fn precedence_implicit_before_paren() {
    let p = parse("2(x+1)").expect("well-formed");
    assert_eq!(eval_expr(&p, 2.0), 6.0);
}

/// `cos(2t)` compiles to the IDENTICAL program as `cos(2*t)` — implicit ≡ explicit '*'.
#[test]
fn implicit_mult_compiles_identically() {
    assert_eq!(parse("cos(2t)").unwrap(), parse("cos(2*t)").unwrap());
}

/// The OQ2 `sign` convention: sign(0) = 0 (not ±1), sign(−3) = −1, and exp(0) = 1.
#[test]
fn fn_pins_sign_zero_and_exp() {
    assert_eq!(eval_expr(&parse("sign(0)").unwrap(), 0.0), 0.0);
    assert_eq!(eval_expr(&parse("sign(0-3)").unwrap(), 0.0), -1.0);
    assert_eq!(eval_expr(&parse("exp(0)").unwrap(), 0.0), 1.0);
}

// ── (c) error pins ────────────────────────────────────────────────────────────────────────────────

#[test]
fn error_unknown_identifier() {
    assert_eq!(parse("foo(x)"), Err(ExprError::UnknownIdent));
}

#[test]
fn error_unbalanced_parens() {
    assert_eq!(parse("((x"), Err(ExprError::Syntax));
}

#[test]
fn error_dangling_operator() {
    assert_eq!(parse("x^2 +"), Err(ExprError::Syntax));
}

/// An expression names ONE variable — 'x + t' is meaningless in a single-variable grammar (OQ4).
#[test]
fn error_mixed_spelling() {
    assert_eq!(parse("x + t"), Err(ExprError::MixedSpelling));
}

/// (MAX_TOKENS/2 + 1) numbers + as many '+' = MAX_TOKENS + 1 tokens — one past the cap.
#[test]
fn error_too_many_tokens() {
    let n = MAX_TOKENS / 2; // 1 + 2n tokens: n copies of "+1" plus the leading "1"
    let src = format!("1{}", "+1".repeat(n)); // 1 + 2n = MAX_TOKENS + 1 tokens
    assert_eq!(parse(&src), Err(ExprError::TooManyTokens));
    // one "+1" fewer (MAX_TOKENS - 1 tokens) parses fine
    let ok = format!("1{}", "+1".repeat(n - 1));
    assert!(parse(&ok).is_ok());
}

/// Right-assoc '^' towers grow the stack one per operand: 17 twos ⇒ proven depth 17 > 16. (33 tokens,
/// so the depth cap — not the token cap — is what fires.)
#[test]
fn error_stack_too_deep() {
    let src = format!("2{}", "^2".repeat(16)); // 2^2^…^2, 17 operands
    assert_eq!(parse(&src), Err(ExprError::TooDeep));
    // one shorter (depth 16) is exactly at the cap ⇒ fine
    let ok = format!("2{}", "^2".repeat(15));
    assert!(parse(&ok).is_ok());
}

/// > MAX_CHARS rejects before tokenizing.
#[test]
fn error_source_too_long() {
    assert_eq!(parse(&"1".repeat(MAX_CHARS + 1)), Err(ExprError::TooLong));
}

/// A fn name must be followed by a parenthesized argument.
#[test]
fn error_fn_without_parens() {
    assert_eq!(parse("sin x"), Err(ExprError::Syntax));
}

/// A VAR followed by a NUMBER is NOT implicit multiplication (the 'x2' ambiguity) — dangling token.
#[test]
fn error_var_number_not_implicit() {
    assert_eq!(parse("x 2"), Err(ExprError::Syntax));
}

/// Numbers are digits[.digits]: a trailing or leading bare dot is malformed, and empty input has no atom.
#[test]
fn error_malformed_numbers_and_empty() {
    assert_eq!(parse("5."), Err(ExprError::Syntax));
    assert_eq!(parse(".5"), Err(ExprError::Syntax));
    assert_eq!(parse(""), Err(ExprError::Syntax));
}

/// The MAX_TOKENS cap makes > MAX_INSTRS instrs UNREACHABLE (worst emit ratio is the var-var implicit
/// chain: MAX_TOKENS vars → 2·MAX_TOKENS − 1 instrs, one under the 2/1 instrs-per-token cap ratio), so
/// `TooManyInstrs` is a defense-in-depth belt with no firing fixture — pinned here at the boundary
/// instead: the worst legal chain stays inside the cap.
#[test]
fn worst_implicit_chain_stays_inside_instr_cap() {
    let src = "x ".repeat(MAX_TOKENS); // MAX_TOKENS vars → MAX_TOKENS LoadVar + (MAX_TOKENS-1) implicit Mul
    let p = parse(src.trim_end()).expect("well-formed");
    assert_eq!(p.instrs.len(), 2 * MAX_TOKENS - 1);
    assert!(p.instrs.len() <= MAX_INSTRS);
}

// ── (d) determinism ───────────────────────────────────────────────────────────────────────────────

/// The same (program, v) produces bit-identical f32 — the §11 determinism pin the FACT gates rely on.
#[test]
fn eval_is_bit_deterministic() {
    let p = parse("sin(t)*(exp(cos(t)) - 2*cos(4t) - sin(t/12)^5)").unwrap();
    let a = eval_expr(&p, 1.2345);
    let b = eval_expr(&p, 1.2345);
    assert_eq!(a.to_bits(), b.to_bits());
}

// ── (e) domain pins — the honest residual (OQ1) ──────────────────────────────────────────────────

/// A pole ON the sampling grid is caught: over [0, 4] at N = 257 the grid step is 4/256 = 1/64, so
/// x = 2 lands exactly on sample 128 ⇒ 1/(x−2) evaluates to ∞ there ⇒ finite_over says NO.
#[test]
fn domain_pole_on_grid_is_caught() {
    let p = parse("1/(x-2)").unwrap();
    assert!(!finite_over(&p, 0.0, 4.0, 257));
}

/// A pole strictly BETWEEN grid points ESCAPES the sampler — the documented residual, demonstrated.
/// (The RFC's illustrative constant 2.0000001 f32-rounds to exactly 2.0 — ON the grid, caught — so
/// this pin uses 2.000001, whose nearest f32 ≈ 2.00000095 sits strictly between samples 2.0 and
/// 2.015625; the nearest sample evaluates to ≈ −1.05e6, large but finite.)
#[test]
fn domain_pole_between_samples_escapes() {
    let p = parse("1/(x - 2.000001)").unwrap();
    assert!(finite_over(&p, 0.0, 4.0, 257));
}

/// One sweep, two facts: span_over returns the extrema the shaped-`s` cull widening reads — for the
/// rainbow over [−6, 6] that is exactly (0, 9) (endpoints and apex all land on the 257-point grid).
#[test]
fn domain_span_extrema() {
    let p = parse("9 - 0.25*x^2").unwrap();
    assert_eq!(span_over(&p, -6.0, 6.0, 257), Some((0.0, 9.0)));
}

/// sqrt goes NaN below zero — a domain failure the sampler catches over a range crossing it.
#[test]
fn domain_sqrt_negative_caught() {
    let p = parse("sqrt(x)").unwrap();
    assert!(!finite_over(&p, -1.0, 1.0, 257));
    assert!(finite_over(&p, 0.0, 4.0, 257));
}

// ── (f) the random-start swerve idiom ─────────────────────────────────────────────────────────────

/// The beat-lang `swerve_at_random` composition: hold at `k`, then ONE linear move to `k2`, with the
/// START time picked by a sin-sum of a per-object `seed`. `seed` inlines as a LITERAL, so the whole
/// noise term is constant in `t` — it shifts the ramp RIGIDLY rather than bending it. That is the
/// load-bearing claim, and the four guarantees below are what a re-tune must not break. Its own
/// fixture (k=0/k2=1 over t∈[0,1]), never the deployed beat's numbers.
fn swerve(seed: i32, first: f32, last: f32, width: f32) -> String {
    format!(
        "mix(0,1,clamp((t-clamp(0.5*({first}+{last})+0.2*({last}-{first})\
         *(sin(1.7*{seed})+sin(4.3*{seed})+sin(2.5*{seed})),{first},{last}))/{width},0,1))"
    )
}

#[test]
fn swerve_holds_then_moves_linearly_for_every_seed() {
    let (first, last, width) = (0.2f32, 0.7f32, 0.2f32);
    for seed in 0..12 {
        let p = parse(&swerve(seed, first, last, width)).expect("well-formed");
        assert!(p.depth <= MAX_STACK);
        // never leaves [k, k2] — the outer clamp, read through the O10 domain sweep
        assert_eq!(span_over(&p, 0.0, 1.0, 257), Some((0.0, 1.0)), "seed {seed}");

        let (mut start, mut arrive, mut prev) = (None, None, f32::NEG_INFINITY);
        for i in 0..=4000 {
            let t = i as f32 / 4000.0;
            let y = eval_expr(&p, t);
            assert!(y >= prev - 1e-4, "seed {seed}: lateral went BACKWARDS at t={t}");
            prev = y;
            if start.is_none() && y > 1e-3 { start = Some(t) }
            if arrive.is_none() && y >= 1.0 - 1e-3 { arrive = Some(t) }
        }
        let (s0, s1) = (start.expect("must move"), arrive.expect("must arrive"));

        // (1) held for the whole guaranteed hold window, (2) arrived inside the guaranteed one
        assert!(s0 >= first, "seed {seed}: moved at {s0}, before first={first}");
        assert!(s1 <= last + width, "seed {seed}: arrived at {s1}, past {}", last + width);
        // (3) the ramp is the SAME duration at every seed — proof the noise shifts, never bends
        assert!((s1 - s0 - width).abs() < 2e-3, "seed {seed}: ramp {} != {width}", s1 - s0);
        // (4) and it is a straight line between the two ends
        for i in 0..=500 {
            let t = s0 + (s1 - s0) * i as f32 / 500.0;
            let line = (t - s0) / (s1 - s0);
            assert!((eval_expr(&p, t) - line).abs() < 5e-3, "seed {seed}: ramp bent at t={t}");
        }
    }
}

// ── (f) beat-lang-expr-simplification.md — parseability of the compiler's new emitted shapes ───────
// The TS-side compiler package (`packages/beat-lang`) now emits implicit multiplication (`2t`, never
// `t2`) and distributed/collected forms it never emitted before this RFC. OQ2 waived a Rust-side
// VALUE differential against the TS codec twin — it did NOT waive parseability, and nothing in the
// TS package's own test suite exercises the REAL `expr.rs` parser (Non-functional requirement:
// "every emitted expression parses in expr.rs"). Each string below is copied verbatim from a passing
// `packages/beat-lang` test assertion (`expr-simplify.test.ts`), not invented here.
#[test]
fn beat_lang_expr_simplification_emitted_shapes_parse() {
    let emitted = [
        "2t-10",                                        // linear(0,2,t-5) distributed+collected
        "0.1*(t-5)",                                     // a fractional coefficient stays explicit
        "5*(sin(t)+cos(t)+sqrt(t)+abs(t)+exp(t))",       // a growth case, gate keeps the baseline
        "2*t-10",                                        // distribute() alone, before implicit-mult print
        "select(s-1,s,1,2)",                              // a call's own args, no redundant parens
        "-x^2",                                           // unary minus over a whole power
        "2^3^2",                                          // right-associative '^'
        "1/2*x",                                          // shared-precedence left-assoc chain
        "t-(t-1)",                                         // right child of '-' needs parens (real expr.rs input uses ONE variable spelling — s/t/x mixed in the printer's own precedence unit test is a printer-only fixture, not a legal expr.rs string)
        "2*pi",                                           // pi stays symbolic, never folded
        "(-2)^2",                                         // a negative num as the base of '^'
    ];
    for src in emitted {
        assert_eq!(parse(src).map(|_| ()), Ok(()), "expected {src:?} to parse");
    }
}
