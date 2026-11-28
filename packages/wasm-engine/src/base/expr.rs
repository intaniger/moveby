//! Hand-rolled equation engine — the second pure leaf of the isolated curve-engine family (spring.rs =
//! parametric springs/LFO, expr.rs = authored equations; scenery-shape-equation Design §8). A shape
//! expression (`"y = 16*sin(t)^3"`) is COMPILED ONCE at construction by the recursive-descent parser
//! below into a postfix `ExprProgram`, then evaluated per frame by a fixed-stack loop — O(instrs),
//! zero allocation, no recursion, f32 native (the polyline-decoder craft grain). Zero dependencies:
//! `xprs` was evaluated and DECLINED (it would be the crate's first runtime library deps — RFC Design §3).
//!
//! The risky math lives behind this pure `cargo test` seam (Core Principle 1 / PRINCIPLES §8, BLOCKING);
//! its FACT pins are `tests/expr_test.rs`. Grammar (RFC §2 — OQ2/OQ3/OQ4 resolved 2026-07-03):
//!
//! ```text
//! input  := [ 'y' '=' ] expr                     leading "y =" accepted and stripped (OQ4 ①)
//! expr   := term (('+' | '-') term)*
//! term   := factor (('*' | '/') factor | IMPLICIT factor)*    implicit multiplication ≡ explicit '*'
//! factor := ['-'] power                                       unary minus, below '^' ⇒ -x^2 = -(x^2)
//! power  := atom ('^' factor)?                                right-assoc ⇒ 2^3^2 = 2^9 = 512
//! atom   := number | VAR | 'pi' | fn '(' arglist ')' | '(' expr ')'
//! arglist:= expr (',' expr)*                                  sized per-fn by FnKind::arity() (expr-multiarg-functions)
//! VAR    := 'x' | 't' | 's'          parse is context-free: it RECORDS the spelling used (OQ4 ②) and
//!                                    rejects a MIXED-spelling expression; O10 (the scenery and text
//!                                    schemas) matches the
//!                                    recorded spelling against the declared source (t-track ⇒ 't',
//!                                    position ⇒ 's'; 'x' is sourceless in v1 — the reserved coupling).
//! fn     := 'sin' | 'cos' | 'sqrt' | 'abs' | 'exp' | 'sign'        unary (OQ2; sign(0) = 0)
//!         | 'max' | 'min' | 'step'                                binary (expr-multiarg-functions)
//!         | 'mix' | 'clamp'                                       ternary (expr-multiarg-functions)
//!         | 'select'                                               quaternary (expr-select-function):
//!                                                                   select(edge,x,a,b) = if x<edge {a} else {b}
//! IMPLICIT: a number / ')' / VAR directly followed by VAR, an identifier, or '(' ⇒ 3x, 2t, 2(x+1),
//!           cos(2t); precedence identical to '*' (left-assoc): 1/2x = (1/2)·x. A VAR followed by a
//!           NUMBER ('x2') is deliberately NOT implicit — it is a dangling-token syntax error.
//! ```
//!
//! Bounds (OQ3, all fail-loud at parse — the bounded-config discipline): source ≤ 8192 chars, ≤ 2048
//! tokens, ≤ 4096 instrs, eval stack depth ≤ 16. The depth is PROVEN at compile (a linear scan over the
//! postfix), so `eval_expr` runs on a fixed `[f32; MAX_STACK]` — the indexing can never overflow.
//! chars/tokens/instrs were re-scaled 32× 2026-08-03 (Tiger) to remove the authoring-time budget
//! pressure SYNTHESIS_RULES.md §13 documented (piecewise shapes forced to algebraically compress
//! repeated sub-terms to fit); the 4/1 chars-per-token and 2/1 instrs-per-token ratios are preserved
//! from the original OQ3 numbers, so which cap fires first for a given expression shape is unchanged.
//! `MAX_STACK` is untouched — depth tracks nesting, not length, and it is the one cap with a per-frame
//! cost (the fixed eval-stack array) rather than a one-time parse-time cost.

use std::f32::consts as math;

/// Eval-stack capacity — the OQ3 depth cap. `parse` rejects a program whose proven max depth exceeds
/// it, so `eval_expr`'s fixed array is sufficient BY CONSTRUCTION (no runtime growth, no heap).
pub const MAX_STACK: usize = 16;
/// Source-length cap (chars), checked before tokenizing (OQ3; 32× 2026-08-03).
pub const MAX_CHARS: usize = 8192;
/// Token cap, checked during tokenizing (OQ3; 32× 2026-08-03).
pub const MAX_TOKENS: usize = 2048;
/// Compiled-instruction cap, checked after parsing (OQ3; 32× 2026-08-03) — also the bound-before-alloc
/// ceiling `config_wire::decode` checks against an UNTRUSTED wire program before allocating its buffer.
pub const MAX_INSTRS: usize = 4096;

/// One postfix instruction. `Push`/`LoadVar` grow the stack; the six unary ops rewrite the top; the
/// binary ops (arithmetic `Add..Pow` plus `Max`/`Min`/`Step`) pop one and rewrite the new top; the
/// ternary ops (`Mix`/`Clamp`) pop two and rewrite the new top; `Select` (quaternary, expr-select-
/// function) pops three and rewrites the new top. `Pow` is `f32::powf`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Instr {
    Push(f32),
    LoadVar,
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Neg,
    Sin,
    Cos,
    Sqrt,
    Abs,
    Exp,
    Sign,
    Max,
    Min,
    Step,
    Mix,
    Clamp,
    Select,
}

/// The variable spelling an expression used — `parse` records it (OQ4 ②: context-free), the O10
/// validator matches it against the binding's declared source. `None` on the program ⇒ a constant
/// expression (legal with any source).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VarSpelling {
    X,
    T,
    S,
}

/// A compiled expression: postfix `instrs` + the proven max stack `depth` (≤ MAX_STACK) + the recorded
/// variable `spelling`. Compiled once at construction; immutable; evaluated per frame by `eval_expr`.
/// `pub` fields: the `tests/` idiom (the parse-fixture pins assert the exact instr sequence).
#[derive(Clone, Debug, PartialEq)]
pub struct ExprProgram {
    pub instrs: Vec<Instr>,
    pub depth: usize,
    pub spelling: Option<VarSpelling>,
}

/// Why a source string was rejected (fail-loud at parse — Core Principle 3). A pure Rust error so the
/// caps and grammar are `cargo test` seams; the decode boundary maps any variant to its failing JS key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExprError {
    /// source longer than MAX_CHARS
    TooLong,
    /// more than MAX_TOKENS tokens
    TooManyTokens,
    /// compiled to more than MAX_INSTRS instructions
    TooManyInstrs,
    /// proven eval-stack depth exceeds MAX_STACK
    TooDeep,
    /// malformed input: unexpected/dangling token, unbalanced parens, a bad number, a fn without '(…)'
    Syntax,
    /// a fn call's argument count does not match its FnKind::arity() (too few or too many commas)
    ArityMismatch,
    /// an identifier outside the grammar's closed set (fn names, 'pi', the three variable spellings)
    UnknownIdent,
    /// two different variable spellings in one expression ('x + t') — each expr names ONE variable (OQ4)
    MixedSpelling,
}

/// One lexical token (internal). `Ident`-class tokens are resolved to `Var`/`Pi`/`Fn` in the tokenizer,
/// so the parser never sees a raw name — an unknown identifier is rejected before parsing starts.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Token {
    Number(f32),
    Var(VarSpelling),
    Pi,
    Fn(FnKind),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
    Comma,
}

/// The v1 unary set (OQ2: butterfly/damped-wave need `exp`, squircle needs `sign`) plus the
/// multi-arg GLSL-parity set added by expr-multiarg-functions: `max`/`min`/`step` (binary),
/// `mix`/`clamp` (ternary); plus `select` (quaternary, expr-select-function) — a native CPU-side
/// conditional, additive to `step`/`mix`. `tan`/`ln` stay OUT (pole factory — undefined/±∞ near
/// their poles).
#[derive(Clone, Copy, Debug, PartialEq)]
enum FnKind {
    Sin,
    Cos,
    Sqrt,
    Abs,
    Exp,
    Sign,
    Max,
    Min,
    Step,
    Mix,
    Clamp,
    Select,
}

impl FnKind {
    /// The postfix instruction this function compiles to.
    fn instr(self) -> Instr {
        match self {
            FnKind::Sin => Instr::Sin,
            FnKind::Cos => Instr::Cos,
            FnKind::Sqrt => Instr::Sqrt,
            FnKind::Abs => Instr::Abs,
            FnKind::Exp => Instr::Exp,
            FnKind::Sign => Instr::Sign,
            FnKind::Max => Instr::Max,
            FnKind::Min => Instr::Min,
            FnKind::Step => Instr::Step,
            FnKind::Mix => Instr::Mix,
            FnKind::Clamp => Instr::Clamp,
            FnKind::Select => Instr::Select,
        }
    }

    /// The exact argument count this function's call must supply — enforced structurally by the
    /// `atom` Fn branch's comma-separated arg-list loop (expr-multiarg-functions Decision).
    fn arity(self) -> usize {
        match self {
            FnKind::Sin | FnKind::Cos | FnKind::Sqrt | FnKind::Abs | FnKind::Exp | FnKind::Sign => {
                1
            }
            FnKind::Max | FnKind::Min | FnKind::Step => 2,
            FnKind::Mix | FnKind::Clamp => 3,
            FnKind::Select => 4,
        }
    }
}

/// Strip an optional leading `y =` (OQ4 ①: Tiger's stated input shape is accepted and stripped).
/// String-level and unambiguous: 'y' is NOT in the variable set, so a bare leading `y` not followed
/// by '=' falls through unchanged and the tokenizer rejects it as an unknown identifier.
fn strip_y_prefix(src: &str) -> &str {
    let trimmed = src.trim_start();
    if let Some(rest) = trimmed.strip_prefix('y')
        && let Some(body) = rest.trim_start().strip_prefix('=')
    {
        return body;
    }
    src
}

/// Lex the source into tokens (caps: MAX_CHARS on the AUTHORED string, MAX_TOKENS during the scan).
/// ASCII grammar — any other byte is a Syntax error. Numbers are `digits['.' digits]` (no scientific
/// notation, no leading '.'); a literal that parses non-finite (overflows f32) is rejected fail-loud —
/// a `Push(inf)` constant would garble silently past the domain sampler.
fn tokenize(src: &str) -> Result<Vec<Token>, ExprError> {
    let bytes = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        match c {
            b' ' | b'\t' | b'\n' | b'\r' => {
                i += 1;
                continue;
            }
            b'+' => tokens.push(Token::Plus),
            b'-' => tokens.push(Token::Minus),
            b'*' => tokens.push(Token::Star),
            b'/' => tokens.push(Token::Slash),
            b'^' => tokens.push(Token::Caret),
            b'(' => tokens.push(Token::LParen),
            b')' => tokens.push(Token::RParen),
            b',' => tokens.push(Token::Comma),
            b'0'..=b'9' => {
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'.' {
                    i += 1;
                    // a digit is REQUIRED after the dot ("5." is malformed, not "5")
                    if i >= bytes.len() || !bytes[i].is_ascii_digit() {
                        return Err(ExprError::Syntax);
                    }
                    while i < bytes.len() && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                // digits[.digits] always parses; only an OVERFLOW to ±inf can make it non-finite.
                let value: f32 = src[start..i].parse().map_err(|_| ExprError::Syntax)?;
                if !value.is_finite() {
                    return Err(ExprError::Syntax);
                }
                tokens.push(Token::Number(value));
                if tokens.len() > MAX_TOKENS {
                    return Err(ExprError::TooManyTokens);
                }
                continue; // i already advanced past the literal
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                tokens.push(match &src[start..i] {
                    "x" => Token::Var(VarSpelling::X),
                    "t" => Token::Var(VarSpelling::T),
                    "s" => Token::Var(VarSpelling::S),
                    "pi" => Token::Pi,
                    "sin" => Token::Fn(FnKind::Sin),
                    "cos" => Token::Fn(FnKind::Cos),
                    "sqrt" => Token::Fn(FnKind::Sqrt),
                    "abs" => Token::Fn(FnKind::Abs),
                    "exp" => Token::Fn(FnKind::Exp),
                    "sign" => Token::Fn(FnKind::Sign),
                    "max" => Token::Fn(FnKind::Max),
                    "min" => Token::Fn(FnKind::Min),
                    "step" => Token::Fn(FnKind::Step),
                    "mix" => Token::Fn(FnKind::Mix),
                    "clamp" => Token::Fn(FnKind::Clamp),
                    "select" => Token::Fn(FnKind::Select),
                    _ => return Err(ExprError::UnknownIdent),
                });
                if tokens.len() > MAX_TOKENS {
                    return Err(ExprError::TooManyTokens);
                }
                continue; // i already advanced past the identifier
            }
            _ => return Err(ExprError::Syntax),
        }
        i += 1;
        if tokens.len() > MAX_TOKENS {
            return Err(ExprError::TooManyTokens);
        }
    }
    Ok(tokens)
}

/// The recursive-descent parser. Each grammar rule is one method; precedence is encoded in which
/// method calls which (expr → term → factor → power → atom), and postfix comes out FOR FREE: a rule
/// emits its operands' instructions by recursing first, then appends its own operator.
struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    out: Vec<Instr>,
    spelling: Option<VarSpelling>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<Token> {
        let token = self.peek();
        self.pos += 1;
        token
    }

    /// expr := term (('+' | '-') term)*
    fn expr(&mut self) -> Result<(), ExprError> {
        self.term()?;
        while let Some(op @ (Token::Plus | Token::Minus)) = self.peek() {
            self.pos += 1;
            self.term()?;
            self.out.push(if op == Token::Plus {
                Instr::Add
            } else {
                Instr::Sub
            });
        }
        Ok(())
    }

    /// term := factor (('*' | '/') factor | IMPLICIT factor)* — implicit multiplication triggers when
    /// the NEXT token could only start a new atom (VAR / fn / pi / '('), and compiles to the same
    /// `Mul` at the same left-assoc precedence: 1/2x = (1/2)·x.
    fn term(&mut self) -> Result<(), ExprError> {
        self.factor()?;
        loop {
            match self.peek() {
                Some(op @ (Token::Star | Token::Slash)) => {
                    self.pos += 1;
                    self.factor()?;
                    self.out.push(if op == Token::Star {
                        Instr::Mul
                    } else {
                        Instr::Div
                    });
                }
                Some(Token::Var(_) | Token::Fn(_) | Token::Pi | Token::LParen) => {
                    self.factor()?;
                    self.out.push(Instr::Mul);
                }
                _ => return Ok(()),
            }
        }
    }

    /// factor := ['-'] power — unary minus sits BELOW '^', so -x^2 = -(x^2).
    fn factor(&mut self) -> Result<(), ExprError> {
        if self.peek() == Some(Token::Minus) {
            self.pos += 1;
            self.power()?;
            self.out.push(Instr::Neg);
        } else {
            self.power()?;
        }
        Ok(())
    }

    /// power := atom ('^' factor)? — the exponent recurses through `factor`, which makes '^'
    /// right-associative (2^3^2 = 2^(3^2)) and admits a signed exponent (2^-3).
    fn power(&mut self) -> Result<(), ExprError> {
        self.atom()?;
        if self.peek() == Some(Token::Caret) {
            self.pos += 1;
            self.factor()?;
            self.out.push(Instr::Pow);
        }
        Ok(())
    }

    /// atom := number | VAR | 'pi' | fn '(' expr ')' | '(' expr ')'
    fn atom(&mut self) -> Result<(), ExprError> {
        match self.bump() {
            Some(Token::Number(value)) => self.out.push(Instr::Push(value)),
            Some(Token::Pi) => self.out.push(Instr::Push(math::PI)),
            Some(Token::Var(spelling)) => {
                // Record the ONE spelling this expression uses (OQ4 ②); a second, different spelling
                // is rejected here — mixed variables have no meaning in a single-variable grammar.
                match self.spelling {
                    None => self.spelling = Some(spelling),
                    Some(prev) if prev != spelling => return Err(ExprError::MixedSpelling),
                    Some(_) => {}
                }
                self.out.push(Instr::LoadVar);
            }
            Some(Token::Fn(kind)) => {
                if self.bump() != Some(Token::LParen) {
                    return Err(ExprError::Syntax); // fn without '(' — unrelated to arity
                }
                self.expr()?; // first argument
                for _ in 1..kind.arity() {
                    // arity-1 more, comma-separated
                    if self.bump() != Some(Token::Comma) {
                        return Err(ExprError::ArityMismatch); // too FEW args
                    }
                    self.expr()?;
                }
                match self.bump() {
                    Some(Token::RParen) => {}
                    Some(Token::Comma) => return Err(ExprError::ArityMismatch), // too MANY args
                    _ => return Err(ExprError::Syntax), // truly malformed / dangling
                }
                self.out.push(kind.instr());
            }
            Some(Token::LParen) => {
                self.expr()?;
                if self.bump() != Some(Token::RParen) {
                    return Err(ExprError::Syntax);
                }
            }
            _ => return Err(ExprError::Syntax),
        }
        Ok(())
    }
}

/// The proven max eval-stack depth of a postfix program — a linear scan: `Push`/`LoadVar` grow the
/// stack by 1, binary ops shrink it by 1, ternary ops shrink it by 2, unary ops rewrite in place.
/// This is the compile-time proof that lets `eval_expr` run on a fixed array (RFC §2). Exhaustive
/// (no `_` wildcard, expr-multiarg-functions Decision) — a future `Instr` variant is a COMPILE ERROR
/// here, not a silent mis-proof (this fn is `parse`'s own output, always well-formed by construction;
/// `validate_program` below is the untrusted-wire twin that must classify the SAME arity per variant).
fn stack_depth(instrs: &[Instr]) -> usize {
    let mut depth = 0usize;
    let mut max = 0usize;
    for instr in instrs {
        match instr {
            Instr::Push(_) | Instr::LoadVar => {
                depth += 1;
                max = max.max(depth);
            }
            Instr::Add
            | Instr::Sub
            | Instr::Mul
            | Instr::Div
            | Instr::Pow
            | Instr::Max
            | Instr::Min
            | Instr::Step => depth -= 1,
            Instr::Mix | Instr::Clamp => depth -= 2,
            Instr::Select => depth -= 3,
            Instr::Neg
            | Instr::Sin
            | Instr::Cos
            | Instr::Sqrt
            | Instr::Abs
            | Instr::Exp
            | Instr::Sign => {}
        }
    }
    max
}

/// Compile a source string into an `ExprProgram` (RFC §2): strip the optional `y =`, tokenize under
/// the char/token caps, recursive-descent to postfix, then prove the instr and depth caps. Fail-loud
/// on every malformed input (Core Principle 3) — the decode boundary maps the error to its JS key,
/// the O10 validator matches the recorded `spelling` against the binding's declared source.
pub fn parse(src: &str) -> Result<ExprProgram, ExprError> {
    if src.chars().count() > MAX_CHARS {
        return Err(ExprError::TooLong);
    }
    let tokens = tokenize(strip_y_prefix(src))?;
    let mut parser = Parser {
        tokens: &tokens,
        pos: 0,
        out: Vec::new(),
        spelling: None,
    };
    parser.expr()?;
    if parser.pos != tokens.len() {
        return Err(ExprError::Syntax); // dangling tokens after a complete expr ("x^2 +", "x 2")
    }
    if parser.out.len() > MAX_INSTRS {
        return Err(ExprError::TooManyInstrs);
    }
    let depth = stack_depth(&parser.out);
    if depth > MAX_STACK {
        return Err(ExprError::TooDeep);
    }
    Ok(ExprProgram {
        instrs: parser.out,
        depth,
        spelling: parser.spelling,
    })
}

/// Re-prove an EXTERNALLY-SUPPLIED postfix program is stack-valid, returning its proven max eval-stack
/// depth (`≤ MAX_STACK`) or `None` if malformed. `parse` proves this BY CONSTRUCTION for its own output;
/// this is the check for a program arriving from an UNTRUSTED wire (`config_wire` decodes the compiled
/// `ExprProgram` directly, never re-parsing a source string), so that `eval_expr`'s fixed-array indexing
/// and its `top -= 1` pops can never overflow / underflow at per-frame eval on a hostile blob
/// (Core Principle 3 / PRINCIPLES §7 — fail-loud instead of a per-frame panic). It rejects: more than
/// `MAX_INSTRS` instructions; a binary op with fewer than 2 live operands; a unary op with none; a max
/// depth past `MAX_STACK`; or a stream that does not end with EXACTLY one live result.
pub fn validate_program(instrs: &[Instr]) -> Option<usize> {
    if instrs.len() > MAX_INSTRS {
        return None;
    }
    let mut depth: usize = 0;
    let mut max: usize = 0;
    for instr in instrs {
        match instr {
            // `Push`/`LoadVar` write `stack[top]` then `top += 1` ⇒ grow by 1.
            Instr::Push(_) | Instr::LoadVar => {
                depth += 1;
                max = max.max(depth);
                if max > MAX_STACK {
                    return None; // the next write would index past `[f32; MAX_STACK]`
                }
            }
            // The binary ops do `top -= 1; stack[top - 1] op= stack[top]` ⇒ need ≥ 2 live.
            Instr::Add
            | Instr::Sub
            | Instr::Mul
            | Instr::Div
            | Instr::Pow
            | Instr::Max
            | Instr::Min
            | Instr::Step => {
                if depth < 2 {
                    return None;
                }
                depth -= 1;
            }
            // The ternary ops read 3 operands then `top -= 2; stack[top - 1] = f(a,b,c)` ⇒ need ≥ 3 live.
            Instr::Mix | Instr::Clamp => {
                if depth < 3 {
                    return None;
                }
                depth -= 2;
            }
            // Select reads 4 operands then `top -= 3; stack[top - 1] = f(edge,x,a,b)` ⇒ need ≥ 4 live.
            Instr::Select => {
                if depth < 4 {
                    return None;
                }
                depth -= 3;
            }
            // The six unary ops rewrite `stack[top - 1]` in place ⇒ need ≥ 1 live.
            Instr::Neg
            | Instr::Sin
            | Instr::Cos
            | Instr::Sqrt
            | Instr::Abs
            | Instr::Exp
            | Instr::Sign => {
                if depth < 1 {
                    return None;
                }
            }
        }
    }
    // A well-formed single-value expression leaves exactly one result (`eval_expr` returns `stack[0]`).
    (depth == 1).then_some(max)
}

/// Evaluate a compiled program at variable value `v` — the per-frame seam. One loop over the postfix
/// on a fixed `[f32; MAX_STACK]` stack: O(instrs), zero allocation, no recursion, f32 native. The
/// depth proof at `parse` guarantees `top` never exceeds MAX_STACK, so the indexing cannot overflow.
/// Deterministic: the same `(program, v)` produces the same bits (PRINCIPLES §11).
pub fn eval_expr(program: &ExprProgram, v: f32) -> f32 {
    let mut stack = [0.0f32; MAX_STACK];
    let mut top = 0usize; // count of live slots; the top value is stack[top - 1]
    for instr in &program.instrs {
        match *instr {
            Instr::Push(value) => {
                stack[top] = value;
                top += 1;
            }
            Instr::LoadVar => {
                stack[top] = v;
                top += 1;
            }
            Instr::Add => {
                top -= 1;
                stack[top - 1] += stack[top];
            }
            Instr::Sub => {
                top -= 1;
                stack[top - 1] -= stack[top];
            }
            Instr::Mul => {
                top -= 1;
                stack[top - 1] *= stack[top];
            }
            Instr::Div => {
                top -= 1;
                stack[top - 1] /= stack[top];
            }
            Instr::Pow => {
                top -= 1;
                stack[top - 1] = stack[top - 1].powf(stack[top]);
            }
            Instr::Neg => stack[top - 1] = -stack[top - 1],
            Instr::Sin => stack[top - 1] = stack[top - 1].sin(),
            Instr::Cos => stack[top - 1] = stack[top - 1].cos(),
            Instr::Sqrt => stack[top - 1] = stack[top - 1].sqrt(),
            Instr::Abs => stack[top - 1] = stack[top - 1].abs(),
            Instr::Exp => stack[top - 1] = stack[top - 1].exp(),
            // sign(0) = 0 by the OQ2 convention (dissolves the cos/|cos| 0/0 pole in the squircle);
            // f32::signum alone gives ±1 at ±0. NaN propagates (caught by the domain sampler).
            Instr::Sign => {
                let value = stack[top - 1];
                stack[top - 1] = if value == 0.0 { 0.0 } else { value.signum() };
            }
            Instr::Max => {
                top -= 1;
                stack[top - 1] = stack[top - 1].max(stack[top]);
            }
            Instr::Min => {
                top -= 1;
                stack[top - 1] = stack[top - 1].min(stack[top]);
            }
            // step(edge,x): postfix emits <edge> <x> Step, so `edge` is deeper, `x` is on top.
            Instr::Step => {
                top -= 1;
                let x = stack[top];
                let edge = stack[top - 1];
                stack[top - 1] = if x < edge { 0.0 } else { 1.0 };
            }
            // mix(a,b,t): postfix emits <a> <b> <t> Mix — read all three BEFORE shrinking, then
            // write into `a`'s slot (expr-multiarg-functions Design — the ternary index diagram).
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
                // panic-free: f32::clamp PANICS when lo > hi (runtime expr values, unvalidatable at
                // parse). Convention: lo > hi ⇒ hi. Deterministic (§11), fail-loud discipline (CP3).
                stack[top - 1] = x.max(lo).min(hi);
            }
            // select(edge,x,a,b): postfix emits <edge> <x> <a> <b> Select — read all four BEFORE
            // shrinking, then write into `edge`'s slot (expr-select-function Design — the quaternary
            // index diagram, one slot deeper than Mix/Clamp's). A genuine CPU-side `if`, not GLSL's
            // branchless composition — no warp-divergence concern off the render path (§16).
            Instr::Select => {
                let b = stack[top - 1];
                let a = stack[top - 2];
                let x = stack[top - 3];
                let edge = stack[top - 4];
                top -= 3;
                stack[top - 1] = if x < edge { a } else { b };
            }
        }
    }
    stack[0]
}

/// The value span of `f` over `n` evenly-spaced points of `[lo, hi]` (endpoints inclusive), or `None`
/// if ANY sampled value is non-finite — ONE sweep, TWO facts (RFC §4/§5): the O10 domain-safety check
/// (`finite_over`) and the shaped-`s` cull-widening bound (`max |f(vᵢ) − anchor|` reads the extrema).
/// Honest residual (OQ1, pinned in tests): a pole strictly BETWEEN grid points escapes this sampler —
/// the dev-build `debug_assert` at the emit is the tripwire; release accepts the documented residual.
/// `n ≥ 2` (the callers pass the OQ3 constants 257 / 1025).
pub fn span_over(program: &ExprProgram, lo: f32, hi: f32, n: usize) -> Option<(f32, f32)> {
    debug_assert!(n >= 2, "span_over needs both endpoints");
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for i in 0..n {
        let v = lo + (hi - lo) * (i as f32 / (n - 1) as f32);
        let y = eval_expr(program, v);
        if !y.is_finite() {
            return None;
        }
        min = min.min(y);
        max = max.max(y);
    }
    Some((min, max))
}

/// True iff `f` is finite at every sampled point of `[lo, hi]` — the O10 per-source domain check
/// (`t`: exactly `[t0, t1]`, N = 257; `position`: `[0, track_length]`, N = 1025 — OQ1/OQ3).
pub fn finite_over(program: &ExprProgram, lo: f32, hi: f32, n: usize) -> bool {
    span_over(program, lo, hi, n).is_some()
}
