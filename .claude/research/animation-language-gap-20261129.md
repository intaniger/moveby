# Research — the animation code in `wasm-engine`, and what ride lacks to replace it (2026-11-29)

> **Purpose.** Tiger will remove the animation code from `packages/wasm-engine` and re-engineer it as the
> `moveby` language, which is built on `~/works/ride`. This document lists the code to remove, states what
> that code does today, and names each feature that the engine has and the language does not have yet.
> It feeds three rows on `_library-extraction.md`: `scene-grammar`, `scene-wasm-handoff`, and the cleanup
> that has no row yet (§4 of the board, "Work with no row yet").
>
> **Method.** Read: every animation file in `packages/wasm-engine/src`, the two layer consumers, the
> binding, `beat.langium`'s contract, `src/ride.langium`, ride's handbook, ride's `wasm-backend` plan, and
> the owner's notes on the beats→ride study of 2026-10-25. Ran: (1) a census of the compiled corpus
> `apps/resume/beats/ride.json` (2026-08-23); (2) the owner's `experiments/beats-to-ride/translate.mjs` on
> 18 beat files, from a scratch copy, so nothing was written in `~/works/ride`; (3) 17 probes through
> ride's own `compileSource` and `evaluate`; (4) one `rustc` program for the engine's NaN rule.
> Dates: all runs on 2026-11-29. **Code read at moveby `063e3a5`** (branch `rfc/lib-split-by-owner`);
> `main` has since moved (`lib-world-objects` Phases 1–3), so the §3 line numbers drift — names and
> rules are stable; re-grep a line before relying on it.
>
> **Limits.** The census counts what the compiler produced, not what the author meant. The ride runtime
> was read, not changed. Nothing here is a decision: §9 lists the decisions and their costs.

---

## In short

1. The animation code is 1,714 lines that do only animation (`anim/` 1,018 + `base/expr.rs` 696). The
   scenery and text layers hold the consumers (§3.2), and `engine.rs` and `core.rs` hold the arm clock
   (§3.3).
2. The expression part is already a match. ride has the same 12 builtins as `expr.rs`, with the same
   definitions. `if` replaces `select` and `CASE`. Named functions replace `FUN`.
3. The distance spring is a pure function of `position`. It is expressible as about 12 ride functions,
   and the owner's oracle already checked that against the engine.
4. Five things block a port of the corpus today: **many outputs**, **a delivery path**, **the time
   driver** (17 channels), **route functions** (105 channels that move along the road), and **a home for
   the spring functions**.
5. Three things change behaviour silently: **units disappear**, **validation moves from load time to the
   frame**, and **three expression forms read differently** (`-x^2`, `2x^2`, `1/2x`).
6. The translator stops on exactly one cause across the corpus: a time-driven channel (4 beat files).

---

## 1. The words in this document

| Word | Meaning here | Example |
|------|--------------|---------|
| channel | one animated (object, property) pair | `sprite48_s1566.scale` |
| spring | the damped chase of a target, in closed form | `SPRING(to 15m) OVER 5m` |
| oscillator | a periodic offset added to the base value | `OSCILLATE(sine, amp=1m, period=1.5sec)` |
| shape | a property computed by an equation | `EXPR(clamp(15 - 25t, -25, 15))` |
| driver | the variable a spring or a `t` track follows: `position` or `time` | `OVER 5m` is `position`; `OVER 3 sec` is `time` |
| `t` track | the one parameter track an object shares by its shape channels | `RANGE 0 .. 8.6` |
| arm | the moment a time-driven channel starts: `position − s ≥ at` | `arm()` in `layers/scenery.rs` |
| road file | the binary track the engine loads | `track.bin` |
| beat | one `BEAT` block of a `.beat` file | `BEAT systemArchitecture …` |
| scene | one `.moveby` file | — |
| corpus | the 20 `.beat` files and their compiled output | `ride.json`, 275 objects |

---

## 2. How animation flows today

```
 TODAY  (packages/wasm-engine)

 .beat ──beat-lang──► JSON { animate, oscillate, shape: { expr: "…" } }
                          │
                          │  decode.rs  (studio flavor)  ── expr::parse ──► ExprProgram
                          ▼
                  anim/schema.rs  (the types)
                          │
                          │  anim/wire.rs  ──► the SCENERY and TEXT sections of the road file
                          ▼
             SceneryLayer::new / TextLayer::new        ONCE, at load
               ├─ chain_boundaries      the spring's carried momentum
               ├─ s_reach, span_over    how far an object can leave its anchor (for the cull)
               └─ validate: O8, O9, O10, T7, T8
                          │
   EACH FRAME  update(dt) ─► core.advance ─► arm()        the ONE piece of animation state
               seek(m)    ─► core.seek    ─► reconcile()
               emit()     ─► resolve_prop() ─► eval_chain │ eval_oscillation │ eval_expr
                                                    └──────► vertices
```

```
 TARGET  (decided on the board: scene-grammar, scene-wasm-handoff)

 scene.moveby ──lower──► plain ride:  let <object>_<property> = <expression of state>
              ──ride backend──► scene.wasm:  one export per property, and fill(…)
 page: scene.draw({ position, time }) ─► fill ─► one copy ─► engine value store ─► vertices
```

The two drawings differ in one load-bearing way. Today the engine owns the clock, the arm slots and the
evaluator. In the target the page owns the state and the module is a pure function of it.

---

## 3. The code to remove

Paths are in `packages/wasm-engine/src/` unless a line says otherwise. Lines were read on 2026-11-29.

### 3.1 The animation owner — `anim/` (1,018 lines) and `base/expr.rs` (696 lines)

| File | Lines | Holds |
|------|-------|-------|
| `anim.rs` | 7 | the module root |
| `anim/schema.rs` | 410 | `Driver` 16–24 · `Preset` 26–34 · `KEYFRAMES_MAX = 8` 39 · `Keyframe` 44–51 · `PropertyAnimation` 59–84 · `SceneryAnimation` (7 slots) 89–98 · `PropKind` 105–126 · `Waveform` 161–168 · `Oscillation` 173–183 · `SceneryOscillation` (6 slots) 188–213 · `ShapeVar` 225–231 · `ShapeParam` 245–259 · `ShapeBinding` 265–269 · `SceneryShape` 274–294 · `TextPropKind` 299–314 · `TextAnimation` 319–349 · `TextShape` 354–373 · `anim_bad` 382–409 |
| `anim/spring.rs` | 342 | `GAMMA_U = 4`, `SETTLE_EPS = 1e-4`, `CRITICAL_BAND = 1e-3` 19–29 · the preset `(k, c)` table 34–41 · `zeta` 45–48 · `eval_segment` 57–92 · `active_segment` 99–102 · `chain_boundaries` 112–131 · `eval_chain` 140–172 · `s_reach` 185–201 · `eval_oscillation` 208–218 · 3 unit tests 220–342 |
| `anim/wire.rs` | 259 | `write_prop_anim` 22–53 · `write_program` 58–67 · the opcode tables 69–120 · `read_prop_anim` 122–175 · `read_binding` 177–187 · `read_program` 194–216 · `read_instr` 218–243 |
| `base/expr.rs` | 696 | the caps 48–55 (`MAX_STACK 16`, `MAX_CHARS 8192`, `MAX_TOKENS 2048`, `MAX_INSTRS 4096`) · `Instr` (20 opcodes) 61–83 · `ExprError` 107–125 · `FnKind` 150–197 · `tokenize` 216–298 · `Parser` 303–429 · `parse` 472–499 · `validate_program` 509–569 · `eval_expr` 575–668 · `span_over` 676–690 · `finite_over` 694–696 |

### 3.2 The consumers

| File | Lines | Holds |
|------|-------|-------|
| `layers/scenery.rs` | 609 | `triggers` 39 · `max_s_displacement` 44 · `PropTriggers` (8 arm slots) 52–97 · the precompute in `new` 122–175 · `arm` 200–229 · `reconcile` 236–274 · the cull margin 306–308 · the resolve calls in `emit` 331–410 · `resolve_shape_t` 531–552 · `resolve_prop` 559–608 |
| `layers/scenery/schema.rs` | 340 | `SceneryObject.{animate, oscillate, shape}` 59–71 · `SceneryError::{Anim, Osc, Shape}` 95–106 and their codes 122–124 · O8 206–213 · O9 218–235 · O10 238–244 · `osc_bad` 267–269 · `shape_bad` 281–339 |
| `layers/scenery/wire.rs` | 361 | the header bits 62–64 · `write_animate` 111–124 · `write_oscillate` 132–153 · `write_shape` 155–175 · the read side 254–268 and 285–353 |
| `layers/text.rs` | 400 | `animate` and `shape` on `LaidLabel` 37–41 · `max_s_displacement` 69–73 · the precompute 102–151 · `resolve_text_shape_t` 272– · `resolve_text_prop` 292– |
| `layers/text/schema.rs` | 272 | `RoadLabel.{animate, shape}` 68–70 · `TextError::{Anim, Shape}` 92–93 · `text_shape_bad` 118– · T7 247–257 · T8 258–263 |
| `layers/text/wire.rs` | 305 | `write_text_animate` 92– · `write_text_shape` 112– · `read_text_animate` 218– · `read_text_shape` 231– |

### 3.3 The clock and the arm state

| File | Lines | Holds |
|------|-------|-------|
| `engine.rs` | 204–212 | `update(dt)`: `core.advance`, then `scenery.arm`. Returns early when paused. |
| `engine.rs` | 218–221 | `time()`, the wall-clock getter. The studio readout reads it too. |
| `engine.rs` | 225–229 | `seek(m)`: `core.seek`, then `scenery.reconcile`. |
| `core.rs` | 17–22, 86–89, 92–95 | the `time` accumulator · `advance` adds `dt` even at speed 0 · `seek` does not move `time` |

### 3.4 Decoders, wire, exports

| File | Lines | Holds |
|------|-------|-------|
| `decode.rs` (studio flavor) | 150–196 | `opt_driver`, `opt_preset`, `opt_waveform` |
| `decode.rs` | 321–404 | `Keyframe::decode`, `PropertyAnimation::decode` (the legacy `{from, to, at}` desugar is here) |
| `decode.rs` | 405–513 | `SceneryAnimation`, `Oscillation`, `SceneryOscillation`, `ShapeBinding` (calls `expr::parse`, 474), `ShapeParam`, `SceneryShape` |
| `decode.rs` | 530–540, 613–672 | the three fields on `SceneryObject`; `TextAnimation`, `TextShape`, the two fields on `RoadLabel` |
| `config_wire.rs` | 33–49, 129–136, 224–225 | the module note; the calls into the two layer codecs |
| `lib.rs` | 48, 77–81, 102 | `mod anim`; the re-exports of the anim types and of `expr`, `chain_boundaries`, `eval_chain`, `eval_oscillation`, `s_reach` |
| `base/wire.rs` | 27 | `WireError::BadProgram` |
| `base/consts.rs` | 83 | one comment that names `s`/`lateral` animation |

### 3.5 The binding

The binding holds no animation logic. The shaders take world-space corners and camera uniforms. Only
message strings name animation:

- `packages/engine-binding/src/errors.ts:13–29` — the `expr` message and `WIRE_PROGRAM`.
- `packages/engine-binding/src/passes/scenery.ts:32–50` — `SCENERY_ANIM`, `SCENERY_OSC`, `SCENERY_SHAPE`.
- `packages/engine-binding/src/passes/text.ts:42–43` — `TEXT_ANIM`, `TEXT_SHAPE`.

### 3.6 Tests

| File | Tests | What it pins |
|------|-------|--------------|
| `tests/spring_test.rs` | 17 | the closed form, the presets, the settle snap, the chain carry, `s_reach` |
| `tests/expr_test.rs` | 45 | the grammar, the precedence, the 12 builtins, the caps, the stack proof |
| `tests/shape_test.rs` | 18 | the shape channel, the `t` track, the cull widening |
| `tests/scenery_test.rs` | 50 | 22 of them name an animation concept (by a keyword count) |
| `tests/text_test.rs` | 32 | 15 of them name an animation concept (by a keyword count) |
| `tests/config_wire_test.rs` | 49 | the anim and shape codecs |
| `tests/baseline_test.rs` | 6 | the golden digests of `track.bin`, which holds springs, oscillators, time channels and sweeps (`lib-baseline-gate.md:143–146`) |

### 3.7 Outside this repository

- The contracts: `~/works/interactive-resume/.claude/contracts/engine-scenery-objects.v1.md`, `engine-text.v1.md` §8, `beat-lang-grammar.v1.md`.
- The RFCs that built the features: `scenery-object-animation`, `scenery-animation-keyframes`, `scenery-idle-oscillation`, `scenery-shape-equation`, `expr-multiarg-functions`, `expr-select-function`, `text-rendering` §8.
- `packages/beat-lang` in interactive-resume: the compiler that writes `animate`, `oscillate` and `shape` into the JSON.
- The spring research: `.claude/research/spring-animation-declarative-state-based-20260625.md`.

---

## 4. What the engine's animation does today

A plan that deletes the code must say what carries each behaviour forward. This is the list.

| # | Behaviour | Where |
|---|-----------|-------|
| B1 | A spring is a pure function of its driver. The preset sets only the damping ratio ζ. `responseDistance` (m) or `responseDuration` (s) sets the scale. The value is settled after about one response length (`GAMMA_U = 4`). Within `1e-4` of the target it returns the target exactly. | `spring.rs:19–29`, `140–172` |
| B2 | A chain of up to 8 keyframes carries value and velocity across each boundary. The value is C¹. | `spring.rs:112–131` |
| B3 | Two drivers. `Distance` reads `position − s_anchor`. `Time` arms when that distance reaches `at`, then reads `time − τ`. | `scenery.rs:200–229`, `559–608` |
| B4 | After a seek, a time channel un-arms before its trigger, arms at the current clock when the seek crosses in, and keeps its clock inside the region. | `scenery.rs:236–274` |
| B5 | An oscillator is a pure function of `time`: sine or triangle, amplitude, period, phase. It adds to the spring value or the constant. | `spring.rs:208–218` |
| B6 | A shape computes `y = f(v)` from the `t` track or from `position`. The `t` track sweeps linearly from `at` over `over`, then holds or loops. One object has one `t` track, read by all its shape channels. | `scenery.rs:531–552` |
| B7 | Composition: a shape excludes a spring and an oscillator on the same property. A spring and an oscillator add. | `scenery/schema.rs:313–321`, `scenery.rs:604–607` |
| B8 | Load-time validation, with a stable code per rule: finite numbers, strictly ascending keyframes, a positive response, a positive period, the `t` track paired, and a finite result at 257 or 1,025 samples of the domain. | `anim/schema.rs:382–409`, `scenery/schema.rs:206–244`, `281–339`, `expr.rs:676–696` |
| B9 | The cull window widens by the farthest an object can render from its anchor: 512 samples for a spring, the domain grid for a shape. | `spring.rs:185–201`, `scenery.rs:135–175` |
| B10 | The animatable properties: 7 for a sprite (`rotationDeg`, `pitchDeg`, `rollDeg`, `scale`, `lateral`, `elevationM`, `s`) and 4 for a label (`heightM`, `lateral`, `elevationM`, `s`). | `anim/schema.rs:105–126`, `299–314` |
| B11 | The same frame gives the same bytes. The spring is evaluated in closed form and is never stepped. | `PRINCIPLES.md` §11; the spring research §5.4 |

---

## 5. The requirement, measured

### 5.1 The compiled corpus

`~/works/interactive-resume/apps/resume/beats/ride.json`, compiled on 2026-08-23. 275 objects: 193 sprites
and 82 signs. 584 channels.

| Kind | Count | Detail |
|------|-------|--------|
| springs | 317 | 306 on `position`, **11 on `time`** · 258 with one keyframe, 57 with two, 2 with three |
| oscillators | 11 | all sine · 1 with a phase · 2 composed with a spring · **0 triangle** |
| shapes | 256 | 185 read `t`, 71 read `position` |
| `t` tracks | 96 | 90 on `position`, **6 on `time`** · **0 loops** |

By property:

| Property | Springs | Oscillators | Shapes | Total | Frame |
|----------|---------|-------------|--------|-------|-------|
| `elevationM` | 98 | 6 | 87 | 191 | road |
| `scale` | 111 | 1 | 0 | 112 | own |
| `s` | 14 | 0 | 91 | 105 | road |
| `lateral` | 22 | 3 | 78 | 103 | road |
| `heightM` | 62 | 0 | 0 | 62 | own |
| `rollDeg` | 7 | 1 | 0 | 8 | own |
| `pitchDeg` | 2 | 0 | 0 | 2 | own |
| `rotationDeg` | 1 | 0 | 0 | 1 | own, plus the road heading |

"road" means the value is a place relative to the road at the object's `s`: it needs `C(s)` and `N(s)`.
"own" means the value needs no route. 399 of 584 channels (68 %) are road values. This matters in §7 G9.

Other counts from the same file:

- Presets: default (gentle) 160, `noWobble` 58, `wobbly` 55, `stiff` 43, explicit `gentle` 1.
- `responseDistance`: 0.5 m to 80 m. 5 m is used 151 times. `responseDuration`: 0.3 s to 3 s.
- Builtins in the compiled shape expressions: `sin` 57, `max` 50, `select` 48, `min` 43, `exp` 28, `cos` 20,
  `abs` 20, `mix` 14, `sqrt` 13, `clamp` 12, `step` 6, `sign` 1.
- Names in the same expressions: `t` 102, `s` 70, `pi` 18, `x` 0. Length 7 to 397 characters, mean 42.

### 5.2 The source

From the 16 numbered beat files. Comment lines are included.

| Form | Lines | Note |
|------|-------|------|
| `AT <object> ± offset` | 166 | the trigger names another object's place |
| `AT <number>` | 67 | |
| `CASE WHEN` | 12 | all in `8.beat-viii` |
| `OVER n sec` | 24 | 23 active, in `3`, `8`, `14`, `19`. One is a comment in `14`. |
| `SPRING( … ) + OSCILLATE( … )` | 2 | both in `18.architecture` |
| `LOOP` | 0 | the one text hit is a comment in `algorithm.beat` |
| `IMPORT BEAT … ANCHOR` | 19 | all in `ride.beat`. One more is a comment. |

`lib/fn.beat` holds the 8 shared `FUN`s. The beat files take them by `IMPORT { … } FROM "./lib/fn.beat"`.

### 5.3 The translator on every beat file

`translate.mjs` builds one ride program per beat file: `state { ch, s, anchor[, time] }`, a `ch` dispatch
in `main`, one zero-arity function per channel, and the spring written as ride functions.

| Result | Files |
|--------|-------|
| compiles in ride | 13: `1`, `2`, `4`, `5`, `6`, `7`, `9`, `10`, `12`, `13`, `15`, `18`, `algorithm` |
| stops on a time-driven channel | 4: `3.beat-iii`, `8.beat-viii`, `14.beat-xiv`, `19.impact`. `full.beat` stops the same way. |

The 13 programs hold 413 channels, 13,875 instructions and 673 functions. Each program carries its own
copy of the spring functions. The only rename was `from` → `from_`, a parameter of `s_to_t` in
`lib/fn.beat`: `from` is a ride keyword.

### 5.4 Probes through ride's own compiler and evaluator

| # | Program | Result |
|---|---------|--------|
| P1 | `let a = 12` then `let main = a` | error: "`a` is a function, so it cannot be used as a value" |
| P1b | `let main = a()` | 12 |
| P2 | `let main = 2 pi` | error: "unknown name `pi`" |
| P2b | `let main = 3.141592653589793` | 3.1415927410125732, the nearest `f32` |
| P3 | `let min = 1` | error: "`min` takes 2 argument(s), got 0" |
| P3b | `state { from }` | parse error at `from` |
| P3c | `state { text, cell }`, `text cell` | 12 — the kind words stay free |
| P4 | `let main = 1e6` | error: "unknown name `e6`" |
| P5 | `-x^2`, `2x^2`, `1/2x` at x = 3 | 9, 36, 0.1667. The engine reads −9, 18, 1.5 (`05-the-language.md`). |
| P6 | `max(sqrt(0-1), 1)`, `clamp(sqrt(0-1), 0, 1)` | NaN, NaN |
| P7 | `if x < 1 then 5 else sqrt(0-1)` at x = 0 | 5. `if` does not evaluate the other arm. |
| P8 | `let track = clamp((position - 5) / 3, 0, 1)`, then `sin(track() 6.2831855)` at position 6.5 | −8.7e-8. A function reads a zero-arity function. |
| P9 | `if 1 < 2 < 3` | parse error |
| P10 | `let main = x`, `let other = 2 x` | the program compiles; the evaluator returns one number, from `main` |
| P11 | `import { spring } from "./lib/fn.ride"`, then `spring(x)` | error: "unknown function `spring`" |

Two more runs:

- The NaN rule. `f32::NAN.max(1.0)` prints `1` under `rustc`, and the engine's `clamp` form prints `0`
  (`expr.rs:620–652`). ride prints NaN (P6), and ride's `wasm-backend` plan decides "NaN in, NaN out".
- The oscillator without a phase fold. `1.5 sin(6.2831855 ((time + 0.2) / 0.8))` against the engine's
  fold-first form: difference 0 at 10 s and 100 s, 1.2e-7 at 1,000 s, 8.9e-6 at 10,000 s, on one sample
  each. The bound is about one ULP of the phase argument: 0.00049 rad at 1,000 s and 0.0078 rad at
  10,000 s, that is at most 0.8 % of the amplitude.

---

## 6. What already matches

| The engine | ride today | Evidence |
|------------|------------|----------|
| `+ − * / ^`, unary minus, parentheses, implicit multiplication | the same forms | `ride.langium:84–106` |
| `sin cos sqrt abs sign exp max min step mix clamp select` | the same 12, with the same definitions | `runtime/src/eval.rs:149–219` against `expr.rs:575–668` |
| `select(edge, x, a, b)` and `CASE WHEN` | `if … then … else`, and `else` is mandatory | `ride.langium:76` |
| `FUN` with parameters, and a local `CONST` | `let f a b = …`, and `let c = … in …` | `ride.langium:60–73` |
| the variables `s`, `t` | any `state` field, with any name | `ride.langium:45` |
| one `t` track shared by several channels | a zero-arity `let` that other functions call | the translator's `<object>_t` |
| a pure, deterministic result in `f32` | the same rule | `CLAUDE.md` §10 commitment 7 |
| the reserved coupling to another property's value (`ShapeVar`'s reserved `Prop` variant, `anim/schema.rs:222–224`) | a property may read another property (decision 40) | `10-decisions.md` row 40 |

---

## 7. What is missing or different

"Blocks" means the corpus cannot be ported until it is closed. "Feature" means a capability the corpus
does not use today. "Changes" means the port compiles and gives another result.

### 7.1 Blocks

| # | The engine today | ride today | Corpus | Status |
|---|------------------|------------|--------|--------|
| **G1** | one value per (object, property), 584 channels, each read in the same frame | one number per program. A second function compiles, and no host path calls it (P10). | every channel | Decided (decisions 42, 57: one export per property, and `fill`). **Not built.** `wasm-backend` exports `main` only. `ride-many-exports` has no plan file on ride's board (`_index.md` has one row). |
| **G2** | the engine loads a road file and runs | the compiler emits a TypeScript object. `runtime/` has no `#[wasm_bindgen]` surface. `npm run build:wasm` exports nothing (`README.md` Status). | every channel | `wasm-backend` is `proposed` and uncommitted. On the interpreter path the ceilings are `MAX_CODE 4096` and `MAX_FUNCS 256` per program (`verify.rs:29–37`). The 13 translated programs hold 13,875 instructions and 673 functions. The wasm path has no such caps (`wasm-backend.md` Constraints 3). |
| **G3** | a time channel arms at `d ≥ at`, then runs on the wall clock. `arm` on `update`, `reconcile` on `seek`, 8 arm slots per object. | a pure function of `{ position, time }` cannot know when the player first came near. `lib-route-camera` removes `update` and `seek`, which are the only callers of `arm` and `reconcile`. | **17 channels** in 4 beat files: 11 springs (0.3 s to 3 s) and 6 `t` tracks (1.7 s, 8.6 s). The translator stops on this and only this. | **No decision.** §9 A1. |
| **G9** | `s`, `lateral` and `elevationM` are values of the road frame. The engine samples `C(s)`, `N(s)` and the heading for the object. | the decided scene has `x, y, z, yaw, pitch, roll, scale`. ride is first-order and returns one number, so an expression cannot call a route query and receive a point. | **105 channels animate `s`** (the object travels along the road). **294** animate `lateral` or `elevationM` at a fixed place. | Decision 51 covers one object that rides the road, by state fields. "Export the route as ride functions" is a **non-goal** of `scene-grammar`, with no RFC. §9 A2. |

### 7.2 Costs, not blockers

| # | The engine today | ride today | Corpus | Note |
|---|------------------|------------|--------|------|
| **G6** | the spring is engine code | the spring is about 12 ride functions (`translate.mjs` 238–281), checked by the owner's oracle against verbatim engine copies | 317 springs | The functions have no home. `import` parses and is not followed (P11). ride's roadmap lists multi-file `import` as item 4. There is no prelude. Each scene copies the functions and `lib/fn.beat`. §9 A3. |
| **G7** | `AT calendar - 15m` reads another object's place | a zero-arity `let` is a function: write `calendar_s() - 15` (P1, P1b). `from`, `then`, `in`, `state`, `import`, `let`, `if`, `else` are keywords (P3b), and a builtin name cannot be a `let` name (P3). | 166 source lines | It works. It reads as a call, and the number has one home only if the author makes one. |
| **G4** | `LOOP` wraps `u` with `rem_euclid`. The oscillator folds its phase with `rem_euclid`. Triangle needs the fraction part. | no `floor`, no `mod`, no fraction. | LOOP 0 · triangle 0 · 11 sine oscillators | A sine oscillator is expressible without the fold, with the drift in §5.4. §9 A4. |
| **G5** | `pi` is a literal | no `pi` (P2). | 18 expressions | Write `3.141592653589793`, which is the nearest `f32`, or a library function `pi()`. |
| **G14** | `IMPORT BEAT n FROM "x.beat" ANCHOR 400m` re-bases a whole beat. Two beats may use one `LET` name. | one namespace per file. Lowered names that collide give `SCENE_NAME`. | 19 imports in `ride.beat` | Scene composition is outside `scene-grammar`. On a curved road an anchor is not a translation of `x, y, z`. |
| **G15** | a number has no exponent form (`expr.rs:213–214`) | `1e6` reads as `1 * e6` (P4) | none | ride's roadmap item 5. No change from today. |

### 7.3 Changes the result

| # | The engine today | After the port | Corpus | Note |
|---|------------------|----------------|--------|------|
| **G8** | `m`, `sec` and `deg` are checked by the grammar for each property. The unit of `OVER` selects the driver. | one number type, no units (`05-the-language.md`: "No strings, no records and no units") | all 584 channels | A metre written where a second belongs compiles, and runs. |
| **G10** | load-time validation (B8), with a code per rule. `finite_over` samples the whole track. `lib/fn.beat` caps `spiral_radius` at 80 **because** of that sampler. | a value that is not finite throws `SCENE_VALUE` at the frame (decision 36). The compiler checks names and shapes only. | the sampler rejected a real scene once | A pole between two samples, or far from the object, shows when the player reaches it. §9 A5. |
| **G12** | `-x^2` is `-(x^2)`, `2x^2` is `2·(x^2)`, `1/2x` is `(1/2)·x` | ride gives `(-x)^2`, `(2x)^2`, `1/(2x)` (P5) | every migrated expression | A translator must rebuild each expression as a tree. `translate.mjs` does. |
| **G11** | `max`, `min` and `clamp` ignore a NaN operand (Rust `f32::max`) | NaN in, NaN out (P6; decided in `wasm-backend`) | 0 by a text match (`max(sqrt(`, `min(sqrt(`, `clamp(sqrt(`); 13 expressions contain `sqrt` | Low impact today. It is a rule difference to record. |
| **G13** | the goldens of `lib-baseline-gate` cover `track.bin` with its springs, oscillators and time channels | the frames change. `Math.sin` rounds from `f64`; the engine computes `f32::sin`. `anchor` as an input costs about 2 ULP, and 2.7e-4 through a 1 m spring (the owner's measurement, 2026-10-25). No simplifier: 2.4e-4 on one cancellation. | `track.bin`: 193 objects, 82 labels | The gate must be re-based in a plan that says so. It must not be blessed. |

### 7.4 A cost with no number yet

`fill` calls every lowered function every frame. At `track.bin`'s size that is 1,843 values (193 × 7 and
82 × 6), plus the assets and the camera. Today `resolve_prop` runs only for the objects in the visible
window. `scene-handoff-spike` measures the hand-off, not this. **Not measured.**

---

## 8. What dissolves

These engine rules have no counterpart because the language has no such shape.

| Engine rule | Why it goes away |
|-------------|------------------|
| O10 single-channel: a shaped property refuses a spring and an oscillator | one property is one expression |
| one `t` track per object, and the silent collision of two `EXPR` cues (`feedback_scenery_shape_one_t_track_per_object.md`) | the author names one track function, or two |
| `KEYFRAMES_MAX = 8` as a structural cap | there are no keyframes. A chain is nested `if`. |
| the legacy `{from, to, at}` desugar (`decode.rs:366–378`) | gone with the JSON shape |
| the `(k, c)` table and the preset names as engine types | constants of the spring functions |
| `s_reach` and the `span_over` cull widening | a placed object is culled by `cz` on its resolved world value (`lib-world-objects`) |
| O8, O9 and the numeric part of O10 | literals are finite by the grammar. The domain check moves (G10). |

Two things stay, outside the language: a size of 0 hides the card (decision 36), and the module must be
the one the build made (`scene-wasm-handoff` Decision 3).

One gap in the documents: `ENGINE_FOUNDATIONS.md` has no card for animation. Its Orientation routes
§1–§16, and none of them covers the spring, the expression engine or the arm clock. The spring research
exists, with no card. An RFC that deletes the code has no RFC hook to cite (`CLAUDE.md` §6.3).

---

## 9. Decisions the owner owes

Each row is a fork. The costs are stated. No option is chosen here.

### A1. The time driver (G3). 17 channels.

| Option | What it keeps | Cost |
|--------|---------------|------|
| (a) drop the time driver. Rewrite the 17 channels on `position`, or as free functions of `time` that start at scene start. | a pure module. No state in the library. | 4 beats change when the vehicle stops. `8.beat-viii`'s 8.6 s choreography and `19.impact`'s finale are built on "start when the player arrives". |
| (b) the library keeps the arm slots and passes them as state fields | the engine's behaviour, exactly | the library owns state again (decision 8 says it owns none). The record grows by one field per time channel. `seek` needs a definition again. |
| (c) a stateful primitive in the language | one form for the author | ride carries no state between calls, by design. It needs an RFC in ride and a new proof obligation. |

### A2. Road values in a world-coordinate scene (G9). 399 channels.

| Option | What it keeps | Cost |
|--------|---------------|------|
| (a) the build lowers road-frame properties (`s`, `lateral`, `elevation`) to `x, y, z` with the route. A static place folds to numbers. | the author writes what the corpus writes | the scene grammar gains three properties per object. `scene-grammar` changes before T3. |
| (b) the route is exported as ride functions (`route_x(s)`, `route_y(s)`, `route_z(s)`, `route_yaw(s)`), and the author writes world expressions | the decided grammar unchanged | 105 `s` channels need it at run time. It is a non-goal of `scene-grammar` today. The 294 fixed-place channels need the route's directions as numbers the author must get somewhere. |
| (c) the host passes route values as state fields (decision 51) | no new RFC | one field set per object that rides the road. It does not cover a scene with many. |

### A3. Where the spring functions live (G6). 317 springs.

| Option | Cost |
|--------|------|
| (a) a prelude that `moveby build` injects | names the author did not write. A scene can shadow one by accident. |
| (b) `import` resolution in ride (roadmap item 4: a resolver callback, reject file cycles) | an RFC in ride. |
| (c) each scene copies the functions | about 12 functions per file. `lib/fn.beat` was written to remove this duplication. |

With it: do the functions carry the critical and the over-damped branches? The four presets are all
under-damped (ζ = 0.639, 0.447, 0.690, 0.997), and the owner's library carries one branch.

### A4. `floor`, `mod` and `pi` (G4, G5)

| Option | Cost |
|--------|------|
| add them to ride | a change to ride's grammar and instruction set. Decision 23 keeps moveby from changing it; ride's own plan may. |
| leave them out | `LOOP` and the triangle wave stay inexpressible. The corpus uses neither. The sine oscillator drifts by at most one ULP of its phase argument: below 0.05 % of the amplitude up to 1,000 s, and below 0.8 % up to 10,000 s (§5.4). |

### A5. A build-time domain check (G10)

| Option | Cost |
|--------|------|
| the build samples every property over `[0, track_length]` and reports the first non-finite value with its position | build time grows with objects × samples. A time-driven expression has no bounded domain to sample. |
| accept `SCENE_VALUE` at the frame | an author sees a pole when the player reaches it, not at build. |

### A6. Confirm the external row (G1, G2)

`ride-many-exports` is a row on this board with no plan file on ride's board. `wasm-backend` exports
`main` only and waits for T3. The order of the two is open: amend `wasm-backend`, or write a second plan.

### A7. The cleanup needs a row

The board lists the deletion under "Work with no row yet": the road-frame path, the springs, `expr.rs`,
`decode.rs`, `seek`, `update` and `time`. That row must also re-base `lib-baseline-gate` (G13), delete
the three dedicated test files, and correct `ENGINE_FOUNDATIONS.md` (§8).

---

## 10. What this changes on the board

| Row | What this document adds |
|-----|-------------------------|
| `scene-grammar` (proposed, ready for T3) | its properties cover the 185 world channels. It has no form for a road value (A2), and it does not say where the spring functions live (A3). |
| `scene-wasm-handoff` (proposed, ready for T3) | depends on A6. Its Phase 1 differential test uses `track.bin`'s size; §7.4 says what is not measured. |
| `ride-many-exports` (external) | has no plan file in ride (A6). |
| `lib-baseline-gate` (implemented) | its goldens hold animated content (G13). |
| the cleanup (no row) | A7. |

---

## Sources

**Tier 3 — code, read on 2026-11-29.**

- `packages/wasm-engine/src/`: `anim.rs`, `anim/{schema,spring,wire}.rs`, `base/expr.rs`, `base/wire.rs`,
  `base/consts.rs`, `layers/scenery.rs`, `layers/scenery/{schema,wire}.rs`, `layers/text.rs`,
  `layers/text/{schema,wire}.rs`, `engine.rs`, `core.rs`, `decode.rs`, `config_wire.rs`, `lib.rs`.
- `packages/engine-binding/src/`: `errors.ts`, `passes/scenery.ts`, `passes/text.ts`.
- `~/works/ride/src/ride.langium`, `src/index.ts`, `src/evaluate.ts`, `runtime/src/op.rs`,
  `runtime/src/eval.rs`, `runtime/src/verify.rs:29–37`, `README.md`, `docs/02-language.md`,
  `docs/04-bytecode.md`, `docs/09-roadmap.md`, `.claude/tasks/_index.md`, `.claude/tasks/wasm-backend.md`.
- `~/works/ride/experiments/beats-to-ride/translate.mjs`.

**Tier 3 — project documents.**

- `.claude/tasks/_library-extraction.md`, `scene-grammar.md`, `scene-wasm-handoff.md`,
  `lib-world-objects.md`, `lib-baseline-gate.md`.
- `~/works/interactive-resume/docs/engine-library/05-the-language.md`, `10-decisions.md` (rows 7–13, 36,
  38–42, 51, 54–57).
- `~/works/interactive-resume/.claude/contracts/beat-lang-grammar.v1.md`.
- `.claude/research/spring-animation-declarative-state-based-20260625.md` (the ζ table in §2.2; §5.4).
- `.claude/ENGINE_FOUNDATIONS.md` (the Orientation, lines 38–80).

**Tier 3 — the owner's notes, uncommitted in `~/works/ride/.claude/memory/`.**

- `session_log_20261025_beats_to_ride.md` (§5: the precision costs, the missing `pi`, `floor`, `mod`).
- `feedback_ride_is_the_core_syntax.md`, `session_log_20261127_scene_syntax_review.md`.

**Measurements, 2026-11-29.** The census of `ride.json`; the translator on 18 files (Node 24.11); 17
probes P1–P11 through `out/src/index.js` (built 2026-11-27); the oscillator comparison; `rustc` on one
file. The scripts are not kept. §5 holds every input and result.
