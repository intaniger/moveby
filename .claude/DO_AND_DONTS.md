# Do and Don'ts — Interactive Resume Project

Craft rules extracted from `CLAUDE.md` (`## Code of Conduct`). They feed the **Self-Review Policy** and the **Code Review** workflow — this file is the calibration baseline for what counts as a deliberate idiom *here*. Read before writing or reviewing code.

## GLSL

### No `if/else` in fragment shaders — use `step()` / `mix()`

GPU fragments run in warps (~32 at a time). When fragments in the same warp take different branches, the GPU executes all branches sequentially and masks results — warp divergence hurts throughput.

**Do:**
```glsl
// Select between two values without branching:
mix(colorA, colorB, step(edge, x))

// Per-region masking pattern:
float inGrass  = step(outerEdge, dist);
float inRumble = step(innerEdge, dist) * (1.0 - inGrass);
float inRoad   = 1.0 - inGrass - inRumble;
vec3 color = inGrass * grassColor + inRumble * rumbleColor + inRoad * roadColor;
```

**Don't:**
```glsl
if (dist > outerEdge) {
  gl_FragColor = grassColor;
} else if (dist > innerEdge) {
  gl_FragColor = rumbleColor;
} else {
  gl_FragColor = roadColor;
}
```

Reference: https://www.peterstefek.me/shader-branch.html

---

## Rust

### Prefer struct methods over free functions on raw structs

An operation *on* a type belongs *on* the type. Make it an `impl` method, not a free `fn foo_v3(a, b)`. The method form reads as subject·verb·object (`q.dot(forward)`), keeps the type's logic self-contained in its own module (e.g. `vec.rs`), and lets call sites chain. A free function re-states the type in its name (`dot_v3`) and scatters that type's behaviour across whichever module happens to consume it.

**Do:**
```rust
// vec.rs — behaviour lives with the data
impl Vec3 {
    pub fn dot(self, operand: Vec3) -> f32 {
        self.x * operand.x + self.y * operand.y + self.z * operand.z
    }
}

// call site
let cz = q.dot(cam.forward);
```

**Don't:**
```rust
fn dot_v3(a: Vec3, b: Vec3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

let cz = dot_v3(q, cam.forward);
```

When extracting a struct into its own module, mark the struct **and its fields** `pub` (or `pub(crate)`) — a parent module cannot see a child module's private items. Reference: `vec.rs` extraction in `session_log_20260605_curved_road_poc.md` §9.

### Decompose a large module by extracting the non-impl leaves — keep the whole `impl` in one file

When a module outgrows tracing (the 1336-line `lib.rs`), split it by pulling out the **non-impl leaves** — pure free fns → `geometry.rs`, types + validators → `contract.rs`, consts → `consts.rs`, the test-only API → a `test_ext.rs` trait — and keep the struct's **whole inherent `impl` in ONE file** (`engine.rs`). `lib.rs` becomes a thin manifest: `mod` decls + a flat `pub use`, zero definitions.

Do **not** split one `impl` *by concern* across files (`emit.rs` + `buffer.rs` + `construct.rs`). The visibility mechanism just above is exactly why: a parent can't see a child module's private items, so fragmenting an impl forces `pub(crate)` on every internal the fragments share — a scattered impl *and* a widened surface, strictly worse than one cohesive file. [[feedback-whole-impl-one-file-over-by-concern-split]]

### Name functions after their precise domain operation, not a lifecycle role or generic verb

Four rules that follow from this:

1. **Use the domain verb, not a generic one.** When a precise verb exists (`integrate`), it wins over `compute`, `build`, `get`, or `process`.
2. **Don't describe lifecycle.** `precompute_*` says *when* it runs, not *what* it does. Names should describe the operation, not the caller's schedule.
3. **Don't understate the return value.** A function that returns position *and* heading should not be named `arc_position`.
4. **Related functions form a coherent family — same verb, different scope.** `integrate_arc` (one segment) and `integrate_track` (whole track) share the same verb so the relationship is self-documenting.

**Do:**
```rust
fn integrate_arc(...)   -> (f32, f32, f32)    { ... } // one arc
fn integrate_track(...) -> Vec<TrackPoint>   { ... } // whole track — same verb, wider scope
```

**Don't:**
```rust
fn precompute_track(...) -> Vec<TrackPoint> { ... } // lifecycle role, not operation
fn compute_track(...)    -> Vec<TrackPoint> { ... } // generic verb
fn arc_position(...)     -> (f32, f32, f32)  { ... } // understates return (also gives θ)
```

### Import `std::f32::consts` as `math`

Use the aliased import everywhere — not inline qualified paths.

**Do:**
```rust
use std::f32::consts as math;
let arc_len = r * math::FRAC_PI_2;
```

**Don't:**
```rust
let arc_len = r * std::f32::consts::FRAC_PI_2;
```

### No single-letter names for struct fields

Self-documenting names are required even when a single letter is a well-known domain convention.

**Do:**
```rust
pub arc_length: f32, // meters along centerline from track start
```

**Don't:**
```rust
pub s: f32, // arc-length
```

`s` is standard differential geometry notation, but it is opaque cold. The field name must be self-explanatory without knowing the convention.

### Spell identifiers correctly; no underscore on a read field

A typo in a name ossifies: every later reference must copy it, and a grep for the correct spelling silently misses them. A leading `_` advertises "unused" — never put one on a field that is read or serialized. Core Principle 3 §7 (PRINCIPLES.md §18).

**Do:**
```rust
pub enum SegmentKind { Straight, Arc }   // spelled right the first time
pub heading: f32,                        // read by right_x()/right_z() ⇒ no leading _
```

**Don't:**
```rust
pub enum SegmentKind { Stright, Arc }    // typo now copied into every match arm
pub _heading: f32,                       // the underscore lies — heading is read
```

### Don't store derived data — use methods

A field always computable from another field stores no new information and creates a consistency surface. Compute on demand via an `impl` method instead.

**Do:**
```rust
impl TrackPoint {
    pub fn right_x(&self) -> f32 {  self.heading.cos() }
    pub fn right_z(&self) -> f32 { -self.heading.sin() }
}
```

**Don't:**
```rust
pub struct TrackPoint {
    pub heading: f32,
    pub right: Vec2, // always (cos θ, −sin θ) — redundant with heading
}
```

**Caveat — a per-frame read makes the stored value load-bearing memoization, not a smell.** This rule targets a *consistency surface*, not any computed value. When the value is read on the **per-frame hot path** — even by a dev-only `debug_assert` — keep it a field **computed once at construction**. Deriving the `max_*` vertex-store bounds to methods made the per-frame `fill_*` assert recompute an **O(n·log n)** `max_window_quads` sweep every frame, ×2 passes, in dev → a visible FPS regression (applied, then reverted). The stored field is the memoization the assert depends on; never call a per-frame recompute "negligible" without measuring it. [[feedback-per-frame-dev-assert-recompute]]

### Don't store a constant as a field

A field that never varies across instances is not a field — it is a constant. Remove it; reference the constant directly at call sites. Add it back to the struct only when it genuinely varies.

**Do:**
```rust
pub const TRACK_HALF_WIDTH: f32 = 4.0;
// call site:
x: point.center.x + point.right_x() * TRACK_HALF_WIDTH,
```

**Don't:**
```rust
pub struct TrackPoint {
    pub half_width: f32, // always 4.0 — not a per-instance value
}
```

### Type names describe what the type IS, not the role it plays

A type name should work cold — a reader who has never seen the codebase should understand what the type represents. Names that describe a type's role in a process (`Sample`, `Entry`, `Record`, `Item`) are not self-explanatory.

**Do:**
```rust
pub struct TrackPoint { ... }  // a point on the track with its local geometry
```

**Don't:**
```rust
pub struct TrackSample { ... }  // "sample" reads as "example", not a domain term
```

### Drop return values that no caller uses

If every call site ignores a return value with `_`, remove it from the return type. A consistently-dropped value is dead output: it costs a return slot, clutters every destructure, and misleads readers into thinking it matters.

**Do:**
```rust
pub fn project(&self, world: Vec3) -> Option<(f32, f32, f32)> {
    // returns (ndc_x, ndc_y, scale) — depth dropped; no caller needed it
}
```

**Don't:**
```rust
pub fn project(&self, world: Vec3) -> Option<(f32, f32, f32, f32)> {
    // returns (ndc_x, ndc_y, scale, depth) — depth always _ at call sites
}
```

### Inline a single-use thin wrapper — don't widen the public API for it

A `pub` method whose body just delegates to another, called from **one** site and exercised by **no** test
(`Camera::project_quad` wrapping `project`), belongs **inlined** — it only widens the type's API surface. This
is **not** a "minimize `pub`" rule: §4 data-selectors (`edge`, `right_x`) are deliberately public, and the
`tests/` integration crates are **separate crates** that need real `pub` (not `pub(crate)`) for cross-crate
reach — both stay. Narrow it to *single-use + no test + pure delegate* (wasm-batch `T2`).

### Name intermediate values in multi-step derivations

When a constant is derived from another through a non-obvious formula, use a named intermediate. Keeps the derivation chain traceable line by line — required by the trace-every-line principle.

**Do:**
```rust
const TAN_75_DEG: f32 = 3.7320508; // 2 + √3
pub const CAMERA_DEPTH: f32 = 1.0 / TAN_75_DEG;
```

**Don't:**
```rust
pub const CAMERA_DEPTH: f32 = 0.2679491924;
```

### A macro may carry mechanical N-fold codegen — never hidden logic

Core Principle 2 vetoes obscured *control flow*, not *codegen*. When N methods are identical modulo one name — the per-pass zero-copy triple `{max_*_draw_bytes, fill_*_and_view, refill_*}` — a declarative `macro_rules!` whose expansion is obvious and read-once is acceptable, even preferred over a hand-rolled helper, **provided** each invocation keeps its per-instance distinctness (each pass's own bound-justification comment — the macro DRYs the *mechanism*, not the three *whys*) and carries `#[track_caller]` so a generated `assert` names the failing instance. The veto is against hidden branching, not boilerplate codegen.

**wasm-bindgen tail (#3707):** a macro *invocation inside* a `#[wasm_bindgen] impl` is rejected ("macros in impls aren't supported"). The escape: a macro that **expands to a whole `#[wasm_bindgen] impl Engine {…}`**, invoked at **module level** (these landed in a new `macros.rs`; `projects!` in `camera.rs`). Prove the surface held afterward — see the seam rule below. [[feedback-macro-expands-to-wasm-bindgen-impl]]

---

## WASM ↔ JS / WebGL seam

### Default the per-frame vertex upload to zero-copy

The per-frame WASM→GPU upload is the seam (Foundations §6). Returning a `Vec<f32>` makes wasm-bindgen
`.slice()` a **new `Float32Array` out of WASM memory every frame** (an external, `ExternalPointerTable`
allocation), and `bufferData` per frame **re-creates the GPU store**. Reuse one WASM buffer, hand JS a
**view** over it, and write the store **in place**. Measured outcome: this is a **memory-footprint** win
(categorically removes ~≤2.3 MB/s of per-frame allocation ⇒ ~5–10× fewer major GCs); its **time-per-frame
delta is below the perceptual floor**, so justify it on footprint, *not* a frame-time number
(`.claude/research/zero-copy-staged-profiles-20260611.md`).

**Do:**
```rust
// lib.rs — reuse ONE buffer; hand JS a zero-copy view (no per-frame Vec, no copy out of WASM).
pub fn fill_and_view(&mut self) -> js_sys::Float32Array {
    self.refill();                                    // clear + emit into the reused self.vbuf
    // SAFETY: view aliases WASM memory; valid only while memory does not GROW. Two guards:
    //  (1) vbuf is pre-sized to the track's TRUE worst case ⇒ refill never reallocates (ptr stable);
    //  (2) taken AFTER refill, consumed by bufferSubData on the very next line — no WASM call between.
    unsafe { js_sys::Float32Array::view(&self.vbuf) }
}
pub fn vertex_buffer(&self) -> Vec<f32> { let mut b = Vec::new(); self.emit_into(&mut b); b } // KEEP: cargo-test seam
```
```ts
// webgl.ts — the GPU store is created ONCE, then written in place each frame.
if (!this.storeAllocated) {
  gl.bufferData(gl.ARRAY_BUFFER, engine.max_draw_bytes(), gl.DYNAMIC_DRAW); // null data, once
  this.storeAllocated = true;
}
gl.bufferSubData(gl.ARRAY_BUFFER, 0, engine.fill_and_view()); // in place — no realloc, no copy out
```

**Don't:**
```rust
pub fn vertex_buffer(&self) -> Vec<f32> { /* fresh Vec/frame */ } // wasm-bindgen COPIES it out → EPT churn → GC
```
```ts
const verts = engine.vertex_buffer();                    // a NEW Float32Array copied out of WASM every frame
gl.bufferData(gl.ARRAY_BUFFER, verts, gl.DYNAMIC_DRAW);  // re-creates (orphans) the GPU store every frame
```

Two load-bearing invariants when you copy this pattern: **(1)** size the reused buffer to the producer's
**true** worst case (track-derived, e.g. `max_window_floats`), **not** a uniform `⌈range/step⌉` estimate — a
dense producer (one segment per GPS edge) exceeds the naive bound and forces a realloc that dangles the view
(this was a real bug); **(2)** the view is invalidated by any WASM memory **grow**, so never hold it across a
WASM call that could allocate — take it after the refill, upload it immediately. Keep `vertex_buffer()` as the
pure `&self -> Vec<f32>` **cargo-test seam** (Core Principle 1); the production path reuses the same
`emit_into` body, so the two are byte-identical by construction.

### Speak short, stable codes across the seam; never call `console` from WASM

The WASM→JS return value is the engine's only host channel. When the engine must signal a failure, send a
**short stable code** (`"ELEV_MISMATCH"`) across the seam and let the JS binding translate it to prose — the
shipped `.wasm` carries no English and no `format!`. **Never** call `console.*` from Rust/WASM: logging is not
the seam's contract; surface state through the typed return (`Result` / `Option` / a code) and let the caller
present it. (Settled by the hills T-3 / encoded-elevation reviews.) See [[feedback-wasm-seam-error-codes]].

**Do:**
```rust
// lib.rs — fail across the seam with a stable code; JS owns the message (no prose / format! in the .wasm).
return Err(JsError::new("ELEV_MISMATCH"));
```
```ts
// page.tsx — the binding maps the code to a human message.
const ENGINE_ERRORS: Record<string, string> = { ELEV_MISMATCH: "Elevation channel does not match…" };
```

**Don't:**
```rust
web_sys::console::error_1(&"elevation mismatch".into());        // WASM does not log — not the seam's contract
return Err(JsError::new(&format!("mismatch: {a} vs {b}")));     // English prose bloats the shipped .wasm
```

### After refactoring `#[wasm_bindgen]`-exported code, PROVE the `.d.ts` is byte-identical — don't assert it

A refactor that claims to be surface-neutral — a verbatim block-move (the ~1300-line `lib.rs` → `engine.rs`
decomposition) or a macro-ization of exported methods (the `zero_copy_pass!` triple) — must **prove** it, not
assert it. Rebuild the wasm target in both trees (`wasm-pack build --release --target bundler`) and diff
`dist/wasm_engine.d.ts`: the exported **signatures must be byte-identical** (a non-breaking added JSDoc /
doc-comment is the only allowed delta). This is the Core-Principle-2 discharge for a move too large to trace
line-by-line — "verbatim, surface unchanged" *demonstrated*. A native-only `cargo test` green does **not** cover
the seam; the `.d.ts` only regenerates on a wasm build.

---

## Code Review

The full procedure — the `M_review` FSM, the process playbook, the per-principle checklist — lives in
`.claude/CODE_REVIEW.md`; the **headline disciplines** (reproduce-before-fixing · a clean result is the honest
result · fix a defect you already shipped) are in `CLAUDE.md`'s **Self-Review Policy**. The rules below are
**neither** — they are the *deltas* that **recurred across settled reviews** (`.claude/reviews/_index.md`, the
calibration tape) and aren't captured upstream. Each links the `feedback_*.md` carrying its full reasoning.

### Reproduce a finding before you DROP it — not only before you fix it

CLAUDE.md already makes a correctness claim a hypothesis until reproduced *before a fix*. The settled delta:
**the same bar gates a DROP.** An analytic magnitude-dismissal ("negligible / no interaction / YAGNI") that
justifies dropping a finding — or that *scopes* a verification — must bound the **worst case with a number
first**: an L²-scaling term explodes at the **max** edge, not the mean (slope-ramp: a "sub-cm" drop was really
**−3.857 m**, and that fix's own verification then missed a **−84.84 m** surface drift). Measure the extreme —
and measure even the candidate you're about to call "fine." See [[feedback-measure-before-dropping-a-finding]],
[[feedback-bound-all-inputs-in-a-magnitude-claim]] (the drop-side companion to [[feedback-verify-review-finding-before-fixing]]).

### Dropping a finding is often the honest call — and harvest only a genuine delta

Drop a finding when reproduction **refutes** it, its cited book passage **doesn't apply** (wasm-batch's `lerp`
Humble-Object mis-cite), its target is **already covered** (a test that exists), or only a **redundant-correct /
near-tautological assert** would remain (slope-ramp's real-route C¹ assert) — emitting a no-op diff dressed as
work is the manufactured-thoroughness anti-pattern (`CODE_REVIEW.md` Part V). Same restraint at the **②-harvest**:
most findings map to a rule **already written down — log "no delta"** (`I.2e`); write a new `feedback_*.md` only
for a generalizable lesson (wasm-batch: 6 of 7 → no-delta). And when one track "missed" a finding, first ask
whether it was a **scope** miss, not a calibration gap — don't harvest a rule for a scope difference.

### At settle, re-derive against the LIVE tree; verify scheduling claims against git, not the board

The reviewed commit is usually behind `HEAD` by the time you settle. A finding whose target a **later** in-flight
RFC overwrote is **re-derived against live code** (not applied as-staked, not deferred) — a *superseded target* is
**not** a *co-resident* finding. And before a disposition turns on "RFC X is in-review / holds a lock / has a
pending settle," **verify it against git ancestry + the `reviews/` artifacts** — the board (`_index.md`) can lag
(a whole defer-fork was once built on a depth-test that had already landed 17 commits back). And re-verify
**once more at apply**: a reconciled fix can have gone **stale or moot** before it lands — wasm-batch dropped 2
fixes at apply (targets already covered) rather than commit a no-op. See
[[feedback-rederive-superseded-finding-against-live-code]], [[feedback-verify-scheduling-claim-against-git]].

### Provenance-tag each finding CHANGESET vs co-resident; fix only the changeset's

The review reads whole files, and the engine's files are shared by several in-flight RFCs. Tag every finding at
write-time — **CHANGESET** (introduced by this change) or **co-resident → owning-RFC** (pre-existing, surfaced by
the whole-file read) — and fix only the changeset's. A co-resident "fix" **double-owns** the finding and
**pre-empts** the owning RFC's reconcile (hills + zero-copy each surfaced velocity / `// 12.0` / shader-comment
items owned by other RFCs — tagged, not fixed).

### A finding's unit is (location × disposition), not one-per-principle

Two violations sharing the **same lines** with **one mutually-exclusive fix** are **one finding with options
A/B**, not two — splitting them manufactures thoroughness and forces a fake either/or onto the reader. See
[[feedback-dont-oversplit-colocated-findings]].

### Persist the diff plan to a file and present it BEFORE touching the tree

Before applying any fix set (a review settle or a planned change), write the consolidated diff to
`.claude/reviews/<subject>-diff-plan-<date>.md` as a grouped **①-source-fix / ②-calibration-harvest** plan and
present it for review **first** — never apply silently. The applied (uncommitted) tree is the T9 trace; at Ship,
① and ② become two commits (feature + review-harvest). See [[feedback-diff-plan-always-to-file]].

### Rate a LIVE defect BLOCKING; a correct-today gap is ADVISORY + a mutation-killed tripwire

What you rate a finding turns on **whether the defect manifests in the code that ships today** — the
BLOCKING-vs-ADVISORY discriminator `CODE_REVIEW.md` §8 leaves implicit:

- **Manifests now** (a real drift / panic / garble) → **BLOCKING** (slope-ramp's dropped `½·r·u²` was a live
  **−3.857 m** elevation drift).
- **Correct today; the risk is a future regression** → **ADVISORY**, and the fix is a **regression tripwire**,
  not a code change. Make the tripwire **mutation-killed** — defeating the property it guards must red
  **exactly** that new test (hills' near-clip cull `Fix 4`; zero-copy `#12`'s depth-clamp gap, where
  `max_emitted_scale 1.34 > SCALE_NEAR` yet the `.clamp` holds ⇒ a gap, not a defect).
- **Sub-case — input can't occur:** a §7 decode "untrusted input" that is **build-time-baked +
  developer-verified** (no runtime user can supply it) → **ADVISORY**; the finding can be entirely real, only
  the severity recalibrates. See [[feedback-build-time-input-not-untrusted]].

### The track-T is Tiger's — companion it, never author it

Tiger's independent track-T is **his**. Companion it by presenting **grounding in chat** + capturing his
dispositions (`AskUserQuestion`, neutral options) — **never pre-author a findings table** (it is a second
track-C that anchors his independent read), and **never reconcile / settle / voice-over** until he declares it
complete (the `t` event). A track-T marked `IN PROGRESS` / `verdict: pending` is `¬T`: its inputs (severities,
dispositions) **don't exist yet**, so there is nothing to bucket. See [[feedback-companion-track-t-is-chat-grounding]],
[[feedback-no-settle-before-track-t-finished]].

### Calibrate to THIS CLAUDE.md — and don't pretend a cleanup can keep an idiom it dissolves

Apply each principle's review-check with its intrinsic `[BLOCKING]`/`[ADVISORY]` tag — the **book owns
severity**, though a **project gate** may move the *disposition* either way (build-time input lowers it;
slope-ramp `T-1` *raised* a §20/§25 ADVISORY to a project BLOCKING — record which, never let a gate masquerade
as a book violation). But **calibrate what counts as a deliberate idiom to this CLAUDE.md** — **never** import `AUTHOR_PROFILE.md`'s
other-repo "idioms" list (it describes the Go controller + Rust codemod, not this renderer). **Don't flag settled
idioms:** the `tests/`-crate `pub` / `#[wasm_bindgen(skip)] pub` for cross-crate test reach, a blessed
dev-tuning toggle (a parked alternate value ≠ §21 dead code), `depth_bounds(&self)`. The settled delta: when a
cleanup (a DRY hoist, a rename) would **dissolve the construct a deliberately-kept idiom lives in**, it is an
**either/or, not "preserve + flag"** — surface the fork (take the cleanup → the idiom moves/changes form; or drop
the cleanup → the idiom stays), with a default. See [[feedback-dry-extraction-vs-preserved-idiom]].

### Twin/parallel symmetry — DRY the scaffolding, RELOCATE the bodies, never collapse the twins

When code is **deliberately parallel** — the field↔scenery render passes, the two character-identical vertex
shaders, the `FIELD_FLOATS_PER_VERTEX`/`SCENERY_FLOATS_PER_VERTEX` strides kept deliberately separate in
`consts.rs` ("a future change to one stride can't silently shift the other") — the twin boundary protects the parallel **bodies and strides**,
*not* the scaffolding around them. "It crosses the field↔scenery parallelism" is therefore **not one verdict**;
split it three ways:

- **Scaffolding around the twins DRYs freely** — a per-attribute bind primitive (`bindFloatAttr`), the
  construction setup. Sharing a primitive/setup can't silently shift one twin's behaviour: clean keep.
- **Merging the parallel bodies/strides is a decline** — it asserts the twins identical *forever*. When their
  only cost is inline **clutter**, the fix is **relocation, not collapse**: the six look-alike shaders moved to
  `engine-binding/src/shaders/*.glsl` (raw-imported), kept as *distinct* files, leaving `webgl.ts` pure GL
  orchestration — duplication-as-clutter gone, twins still two files.
- **The strongest symmetry is structural** — sibling pass classes (`RoadPass`/`FieldPass`/`SceneryPass`,
  one file each in `passes/`) driven by an orchestrator (`SceneRenderer` in `webgl.ts`): parallel *by
  construction*, each free to diverge. Encapsulated parallelism preserves the boundary better than parallel
  inline blocks *and* removes the duplication — prefer it to either a merge or hand-synced copies.

This refines the rule above ([[feedback-dry-extraction-vs-preserved-idiom]]): the cleanup-vs-idiom fork is real,
and for a *parallel-twin* idiom the resolution is "share scaffolding · relocate bodies · encapsulate" — never collapse.

### A decline heuristic is a prior, not an absolute veto — re-test it against the standard

Two heuristics that read as automatic Tiger-declines both **passed** at the roadside-objects court; don't
pre-weight them as auto-declines:

- **"Zero crate precedent" and "traceability density" are not vetoes.** A standard, behaviorally-identical
  combinator (`.map(…).transpose()?` for `Option<Result>→Result<Option>`, zero prior uses in the crate) is fine
  and *establishes* precedent rather than being blocked by its absence; a parameterized test helper is fine once
  `#[track_caller]` restores the fired-scenario report. A standard construct + a neutralized trace cost beats
  "we've never done it here."
- **A declined DRY flips with site count.** The `push_quad` winding was ruled "Nothing" at 2 sites
  (field-settle T-7), then **extracted** at 3 (objects). The prior "no" was a cost/benefit at N sites, not a
  permanent veto — re-evaluate when a new instance appears. (The twin rule above still held: only the
  stride-agnostic *winding* centralized; the whole-function `emit_into`↔`emit_scenery_into` merge stayed declined.)

---

## Workflow

### "Eliminate X for now" means full removal, no stubs

Remove every trace: the variable, its consumers, comments, shader attributes, TypeScript types, layout comments, stride constants, doc comments. Do not leave commented-out code or placeholder values.

### Real-curve build order

Build the curved-road renderer in this order — each step is independently testable before the next begins:

1. Straight segment projection (baseline — done)
2. Replace z-only segments with sampled circular-arc centerline (`TrackPoint` table)
3. Render projected left/right edges from `C(s) ± N(s) * width`
4. Store vehicle as `{ s, lateral, speed }` in road-relative coordinates
5. Add `CurvatureRamp` segments (clothoid-style κ transitions)
6. Add roadside objects as `{ s, lateral }` track-relative positions
7. Splines only if a track editor is needed

Do not reach for clothoids until circular arcs render correctly. Do not reach for splines until there is a concrete need for artist-authored curves.

### Ask before deciding module placement

Module organisation is a design decision. When it is unclear which module a function, type, or constant belongs in, ask Tiger before writing code. Don't assume "it's a util" or "it goes in X" — the right home often depends on context a rule can't capture.

### Probe an uncertain-shape refactor with an off-record apply-spike

When a refactor's **shape** is uncertain (which modules, whether to split an impl), don't argue it on paper —
**apply it off-record** in a throwaway worktree, uncommitted, with the test gates as the oracle, to "see how it
goes." Re-shape freely; the design may evolve mid-spike (the field decomposition's by-concern split was built,
then collapsed to whole-impl-in-one-file). Surface the design **axis** first so the spike answers a stated question.

**The spike is the gates-green *reference implementation*, not the diff to apply.** At settle, re-derive against
the **live** tree: a spike built on a stale base (the 937-line field-only `lib.rs`) does not "apply green" onto a
tree a later RFC has moved (the 1336-line combined `lib.rs`, objects merged into the same `impl` blocks) —
force-landing it is a **hand re-derivation of the combined tree**, not "apply the green spike." Keep crate-wide
`cargo fmt` churn out of the on-record commit. [[feedback-offrecord-apply-spike-as-design-probe]]

### Profile a memory/GC optimization by GC frequency, not heap size

A per-frame allocation that lands in an **external** typed array (the WASM→JS `Float32Array`) lives in V8's
`ExternalPointerTable`, **off-heap** — `jsHeapSizeUsed` (the DevTools "JS Heap" line) is **blind** to it, so a
flat heap graph is **not** evidence the optimization worked. Judge it by **GC frequency** (`MajorGC` per 1 000
frames; external-pressure GC). And before quoting any **time-per-frame** number from a capture: (1) it is taken
at `cpuThrottling: N` — every CPU duration is **~N× native**; (2) a **free-driving** capture cannot separate
per-frame cost from **route terrain** (quad count varies with position), so a frame-time claim needs a **fixed
camera path or position-stamped frames**. Absent that, claim **footprint** and **explicitly flag** frame-time as
confounded — never assert a stage effect a free capture can't isolate. Worked example with all the flags:
`.claude/research/zero-copy-staged-profiles-20260611.md` ([[feedback-quantify-before-microoptimizing]],
[[feedback-optimization-rfc-profile-gate]]).

### Measure each build flag on THIS target — a convention can be actively wrong

A "smaller / faster" Cargo / wasm-pack flag is a hypothesis, not a default. Measured on this WASM target
(`build-flags-diff-plan`): `strip = true` **broke the build** (drops `target_features` → wasm-opt MVP-reject),
`opt-level = "z"` made the binary **bigger**, `lto` is ~null (re-tested 2026-06-21: fat LTO +84 br), and
`codegen-units = 1` was the only safe rustc lever (~−1%). Run the N builds before adopting a flag; received
wisdom can regress size or break the toolchain.

**Measure by the SHIPPED compression, not a convenient one — the metric flips the verdict.** The shipped
`.wasm` is **brotli**-precompressed (`apps/resume`), so brotli is the size that matters; raw and gzip can
disagree with it. The 2026-06-13 sweep used **gzip** and concluded "`wasm-opt` level = noise"; re-measured by
**brotli** on the 3×-larger post-serde binary (2026-06-21), wasm-pack's default `-O` (≡ `-Os` here) is **−352 B
beaten by `-O2`** — `-O2` ships a *larger raw* module that brotli compresses better, while `-Oz` wins raw but
*loses* brotli. So: pick the level by brotli, and name the raw↔brotli tradeoff (here +1.3 % raw for −0.8 %
wire). Also — strip metadata *post*-`wasm-opt` (`--strip-debug`/`--strip-producers`), never via cargo `strip`
(pre-`wasm-opt` → MVP-reject); `--strip-target-features` relocates that same trap (output can't be
re-optimized) for ~0.3 %, declined. See [[feedback-quantify-before-microoptimizing]].

### Prefer the LSP tool over grep for code-symbol navigation

The `LSP` tool (rust-analyzer for `.rs`, typescript-language-server for `.ts/.tsx/.js/.jsx/.mts/.cts/.mjs/.cjs`) is a **deferred** tool — not loaded by default. When a task will involve navigating code *by symbol*, `ToolSearch` its schema early (`select:LSP`) and prefer it over text search for:

- **go-to-definition / find-references** of a symbol (e.g. tracing `Camera::project` callers across files) — scope-aware and exact, beats grepping a name that also matches strings/comments.
- **hover** (a symbol's type + doc comment), **documentSymbol** (file outline), **workspaceSymbol** (find a definition by name), **incoming/outgoingCalls** (call hierarchy).

Type errors/warnings (**diagnostics**) are pushed into context automatically after each edit by the LSP plugin layer — they are *not* a tool operation. They are a fast first signal only; `cargo test`/`clippy` and `tsc` remain the authoritative gates (Core Principle 3 §1).

**grep/glob stays the right tool — do NOT swap these for LSP:**
- Free-text / string-literal / comment sweeps, and **cross-document `.md` reference** chasing — LSP indexes only the code crate, so a section-renumber's all-files reference sweep ([[feedback-renumber-grep-all-refs]]) must use grep.
- **Hunting a misspelled identifier** (§7 / PRINCIPLES.md §18): LSP resolves the *correct* symbol; a typo'd variant is a *different* symbol it won't surface — grep for the correct spelling is the tool, which is exactly why the typo is dangerous.
- File enumeration for review scope (`git ls-files <pkg> | grep '\.rs$'`).

**Project setup (in place; activates on a Claude Code restart + workspace-trust accept):**
- *Rust* — this repo has **no root `Cargo.toml`**, so rust-analyzer can't auto-discover the nested crate and drops to detached-file mode (only `documentSymbol` works; hover/go-to-def/find-refs return empty). The local `wasm-engine-lsp@skills-dir` plugin (`.claude/skills/wasm-engine-lsp/`) injects `initializationOptions.linkedProjects = ["packages/wasm-engine/Cargo.toml"]`; `.claude/settings.json` disables the official `rust-analyzer-lsp` **for this project only** to avoid double `.rs` registration. Needs `rustup component add rust-analyzer` (RA on `PATH`). Verified: relying on the ratoml `rust-analyzer.toml` does *not* work — `linkedProjects` is only honored via `initializationOptions`.
- *TypeScript* — `typescript-lsp@claude-plugins-official` (enabled in `~/.claude/settings.json`); needs `npm install -g typescript-language-server typescript`.
