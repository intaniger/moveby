---
reviewer: tiger
subject: roadside-objects-simplify
date: 2026-06-17
status: DONE — Tiger's independent simplification pass complete (companion-grounded)
verdict: SIMPLIFY-AND-APPLY 9 changes (tsrp-1 wins the fork → dry-2 dropped; dry-1-merge REVERSED → replaced by glsl-1 relocate); apply gated by diff-plan-before-apply
paired_with: roadside-objects-simplify-20260617-claude.md
---

## Track-T report — roadside-objects simplification (Tiger, independent)

**Scope** — the `roadside-objects` ST3–ST5 changeset:
`packages/wasm-engine/src/lib.rs` (scenery emit + zero-copy seam + types),
`packages/engine-binding/src/webgl.ts` (the scenery render pass),
`packages/wasm-engine/tests/scenery_test.rs`,
`apps/web/app/page.tsx` (atlas/texture wiring). Build/config excluded.
Lens: does this fit *this* renderer — what can be removed or named without costing correctness or a
deliberate idiom.

**Method note (companion-grounded).** Claude read all four files independently and presented the
grounding (what each candidate *is* + the axis it turns on) in chat; Tiger's dispositions were captured
via neutral AskUserQuestion options. Calibration held: no-library, zero-copy seam, `tests/`-pub seams,
÷scale UV, fail-loud `code()` enums, EARNED cz-sort, determinism, field↔scenery twin symmetry, and
`lib.rs:49`'s deliberately-separate FIELD/SCENERY strides.

**Scope deltas vs the file list:** none.

---

## A. Independent findings (Tiger's own pass)

The independent pass **converged with track-C** — it reached the same 10 candidates and surfaced none
that track-C missed. track-C was read *as part of grounding*, so this is a confirming pass, not a blind
replication; the value of this track is the dispositions in §B (where they split from track-C's
keep/judgment bucketing).

**One new direction track-C missed (`glsl-1`, Tiger-originated):** track-C framed the two
character-identical vertex shaders as a *merge-or-keep* binary (its `dry-1`). Tiger reframed the axis —
the real defect is `webgl.ts` clutter (six large GLSL strings inline), a *separation-of-concerns*
problem, not a duplication one. The fix keeps the two shader bodies **distinct** (twin symmetry intact)
and relocates *all* GLSL out of `webgl.ts`. This supersedes `dry-1` (see §B).

**Two more Tiger-originated directions, surfaced by adjudication, that track-C missed:**
- **`quad-1`** — track-C declared the Rust emit "untouched / genuinely-different shapes." True for the
  *whole functions*, but it missed the one genuine shared sub-primitive: the 2-triangle winding
  `corners[0,1,2,0,2,3]`, identical across all three emits. Extracted as `push_quad` (§B).
- **`pass-1`** — track-C's `dry-3` saw the constructor setup duplication and proposed a *helper*. Tiger
  reframed to the structural fix: three sibling pass *classes* + a `SceneRenderer` orchestrator. This is
  the strongest expression of the field↔scenery twin symmetry (sibling classes, parallel by
  construction, each free to diverge) — see §C.1.

Two micro-observations were probed and **deliberately left alone** (net-neutral, same call as track-C's
"emit geometry untouched"):

| # | Location (`file:line`) | Probed | Net simpler? | Disposition |
|---|---|---|---|---|
| T-1 | `lib.rs:1230` `emit_scenery_into` | per-frame `sprites.iter().find(sp == obj.sprite)` re-lookup inside the emit loop | No — N_sprites is tiny; precomputing a join index adds state for no real win, and the `else continue` fail-loud backstop (§3) is correct as-is | leave as-is |
| T-2 | `lib.rs:1218`/`:1240` | `base.y` (cz-sort) and `base_y` (corner build) both recompute `lp.center.y + obj.elevation_m` | No — two distinct purposes (depth key vs foot point), comment already explains; folding them couples unrelated concerns | leave as-is |

Clean regions confirmed minimal (track-C's `emit-geometry` / `validation-uv` lenses): the Rust emit
geometry, λ-clip, cz-sort, `grid_cell_uv`, and the O1–O5 validator — nothing to remove.

---

## B. Reconcile agenda — track-C's 10 candidates (Tiger's disposition)

| track-C id | track-C bucket | Tiger agrees? | Tiger's disposition | Reconcile note |
|---|---|---|---|---|
| `tsrp-1`  | keep        | yes | **ACCEPT — realized within `pass-1`** | The shared `bindFloatAttr` free fn each pass class's `draw()` calls (still serves all three passes; the scope-consent into road is now the road→`RoadPass` extraction itself). |
| `tsrp-2`  | keep        | yes | **ACCEPT — realized within `pass-1`** | The named floats-per-vertex draw-count const lives in `SceneryPass.draw()`. |
| `wiring-1`| keep        | yes | **ACCEPT + APPLY** | `loadTextureInto` helper; the note **must** name the blend constraint specifically (`premultiplyAlpha:'none' ⇒ straight alpha for the SRC_ALPHA/ONE_MINUS_SRC_ALPHA consumer`). |
| `tests-2` | keep        | yes | **ACCEPT + APPLY** | One `const MOCK_ATLAS` at all 5 sites — closes the line-21↔line-63 fixture/pin coupling (the hazard, not just the lines). |
| `wiring-2`| keep        | yes | **ACCEPT + APPLY** | Block-comment hoist (the preferred variant, not delete-only). Cosmetic. |
| `dry-1`   | judgment    | **REVERSED** — declined the merge | **DECLINE (merge) → replaced by `glsl-1`** | Keep the two vertex-shader consts **distinct** (twin symmetry preserved — the merge would assert them identical forever). The real issue is `webgl.ts` clutter, addressed by relocation, not by collapsing the twins. |
| `glsl-1`  | **Tiger-originated** (supersedes `dry-1`) | yes | **ACCEPT + APPLY** | Relocate **all six** shader source strings (road/field/scenery × vert/frag) out of `webgl.ts` into dedicated **`.glsl`** files, **raw-imported**; `webgl.ts` becomes pure GL orchestration. Scope-consent granted for the shipped road strings. Separation-of-concerns, NOT DRY — the two identical vertex shaders stay two distinct files. **Build-config tail (settle must resolve against live code):** `*.glsl` raw import needs a bundler raw-loader (Next turbopack `?raw` / webpack) + an ambient `declare module '*.glsl…'` `.d.ts`; verify how `engine-binding` is bundled by `apps/web` before applying. |
| `dry-2`   | judgment    | n/a | **SUBSUMED by `pass-1`** | The bind sequence lives in each pass class's `draw()` — no cross-pass coupling, no shared `STRIDE` asserting field ≡ scenery. (Was already moot via the `tsrp-1` fork; `pass-1` dissolves it structurally.) |
| `dry-3`   | judgment    | **REFRAMED** — see `pass-1` | **SUPERSEDED by `pass-1`** | Tiger's "what-if": don't extract a `setupTexturedPass` *helper* — make each pass a class whose constructor *is* its setup. The class subsumes the helper. |
| `pass-1`  | **Tiger-originated** (reframes `dry-3`) | yes | **ACCEPT + APPLY** (folded into this settle) | Decompose `webgl.ts` into three sibling private pass classes — `RoadPass` / `FieldPass` / `SceneryPass`, each owning `{program, buffer, loc, texture(s)}` + `setup(gl, engine, bounds)` / `setTexture()` / `draw()` — and rename `RoadRenderer` → **`SceneRenderer`**, a pure-delegation orchestrator owning `gl` + `engine` + the three passes. **Subsumes `dry-2`, `dry-3`; absorbs `tsrp-1` (shared `bindFloatAttr`), `tsrp-2` (named draw-count); composes with `glsl-1` (each pass imports its own `.glsl`).** **Two hard constraints:** (a) the orchestrator keeps the load-bearing per-frame order — clear→road→field→**sky overpaint**→scenery (scenery draws *after* the overpaint, depthMask off) + the horizon computation; pass `draw()`s are orchestrator-driven units, NOT autonomous. (b) The rename reaches `apps/web/app/page.tsx` (`import { RoadRenderer }` + `new RoadRenderer(...)`). |
| `tests-1` | judgment    | yes — **diverges from track-C** (it flagged this as Tiger's personal veto axis) | **ACCEPT + APPLY** | Parameterized helper for the two crest proofs; **`#[track_caller]` mandatory** (preserves the fired-scenario report). Both `#[test]` fns stay, each keeping its scenario doc-comment. |
| `api-1`   | judgment    | yes — **diverges from track-C** (zero crate precedent) | **ACCEPT + APPLY** | `.map(…).transpose()?` in `from_parts`. Establishes the first `transpose` precedent in the crate; behaviorally byte-identical (validate-before-construct, fail-loud `?`, `code()` mapping all preserved). |
| `quad-1`  | **Tiger-originated** (track-C left the Rust emit "untouched") | yes | **ACCEPT + APPLY** | Extract `push_quad(corners, mk_vertex)` — the 2-triangle winding `corners[0,1,2,0,2,3]` repeated in **all three** emits (`emit_into`, `emit_scenery_into`, `emit_field_trapezoid`). Each call site keeps its own payload closure (the per-pass difference, distinct strides per `lib.rs:49`); only the winding order centralizes. **Whole-function merge of `emit_into`↔`emit_scenery_into` stays declined** — genuinely-different producers (strips front-to-back / 6-pt cull / dash+offset vs objects back-to-front / 4-pt cull / atlas-UV). **Reverses the field-settle T-7 "Nothing"** now that the same winding spans 3 sites, not 2. |

**Forks / reframes resolved:**
- `tsrp-1` ⊕ `dry-2` → both now land *inside* `pass-1` (shared `bindFloatAttr`; per-pass `draw()`).
- `dry-1`-merge **reversed** → **`glsl-1`** relocate (twins kept distinct).
- `dry-3` **reframed** → **`pass-1`**: pass *classes*, not a setup *helper*; `RoadRenderer`→`SceneRenderer`
  orchestrator, full 3-sibling symmetry, folded into THIS settle.

**Net — grouped into 3 work-streams** (NOT a flat candidate list — grouping prevents the diff-plan from
double-touching the same method; the Rust candidates that touch `engine.rs`/`geometry.rs` are one stream):

**Work-stream A — TS render (`webgl.ts` + `page.tsx`):**
| Change-unit | Subsumes / notes |
|---|---|
| **`pass-1`** — `SceneRenderer` + `RoadPass`/`FieldPass`/`SceneryPass` | absorbs `tsrp-1`, `tsrp-2`, `dry-2`, `dry-3`; renames the public class (→ `page.tsx`) |
| `glsl-1` — six shaders → `.glsl` raw-import | composes with `pass-1`; build-config tail |
| `wiring-1` — `loadTextureInto` loader DRY | keep the blend-constraint note |
| `wiring-2` — hoist the fragmented tree comment | cosmetic |

**Work-stream B — `engine.rs` cleanup (Rust; the LOC-reduction stream, all touching the same methods):**
| Change-unit | Subsumes / notes |
|---|---|
| `zc-1` **`zero_copy_pass!` macro** — generate the `{max_*_draw_bytes, fill_*_and_view, refill_*}` triple per pass | Tiger chose the macro over the lighter `view_within` helper. **Constraints:** `#[track_caller]` on the generated assert; **each invocation keeps its distinct per-pass bound-justification comment** (road = clear+refill never reallocs · field = `dense_track_field_view_fits_the_field_store` · scenery = `set_scenery` sized + cull only DROPS) — the macro DRYs the *mechanism*, not the three *whys* (§C.1). Field's variant also threads `field_ranges`. |
| `zc-2` **comment-consolidation** | one canonical zero-copy explanation + terse twin-pointers, per-pass why kept (the real LOC: ~272 comment lines @ 38%) |
| `quad-1` — `push_quad` winding helper | 3 emit sites; whole-fn `emit_into`↔`emit_scenery_into` merge still declined |
| `api-1` — `.map(…).transpose()?` in `from_parts` | first `transpose` in crate |
| ~~`derive-1/2/3` — `max_*` field → method~~ **❌ DROPPED (applied then REVERTED — dev FPS regression)** | The per-frame `fill_*` `debug_assert` reads the bound, so deriving made it recompute the O(n·log n) `max_window_quads` sweep every frame ×2 in dev → FPS tanked. The 3 stored fields stay (load-bearing memoization). See §C.4 (the calibration is reversed). |
| `val-1` — `resolve_and_check_field` extraction + `collect::<Result<Vec<_>,_>>` | **field validator only** (`contract.rs`): names + tests the per-span unit, splits E1/E2 (per-span) from E4 (pairwise, stays imperative). `validate_scenery` has **no transform** ⇒ left as-is (`collect` doesn't apply; `try_for_each` would be a lateral non-win — Tiger's "go" was on the field side). Field code is shipped ⇒ same cross-RFC note as `derive-2/3`. |

**Work-stream C — tests (`scenery_test.rs`):**
| Change-unit | Subsumes / notes |
|---|---|
| `tests-2` — one `MOCK_ATLAS` const | closes the fixture↔pin coupling |
| `tests-1` — parameterize the two crest proofs | `#[track_caller]` mandatory |

> **Live-layout note (W3):** the field-settle decomposition landed, so stream B targets the split modules —
> `engine.rs` (the whole `impl Engine`: emit + `from_parts` + the zero-copy seam + `max_*` getters/`set_scenery`),
> `geometry.rs` (`push_quad`, `max_window_floats`/`max_field_floats`) — not the old monolithic `lib.rs`.
> `engine.rs` is **722 lines (~400 code + 272 comment)**; stream B's saving is comment-dominated. The diff-plan
> re-derives against this live tree (also absorbing the in-flight objects-rebase).

---

## C. Calibration captured (disagreements worth teaching the next review)

Tiger accepted **every** track-C judgment-call, splitting from the report's hedging in two
generalizable ways. Both are settle-time candidates for a `CODE_REVIEW.md` Part IV / `feedback_*.md`
entry:

1. **The twin boundary protects the parallel *source bodies* — the orchestration scaffolding around
   them is fair game for DRY; clutter is fixed by relocation, not by collapsing the twins.** The line
   runs between two kinds of duplication:
   - **Declared-parallel source that must stay able to diverge** — the two identical *vertex-shader
     bodies* (`dry-1`) and the FIELD/SCENERY *strides* (`lib.rs:49`, hence `dry-2`). Tiger keeps these
     **distinct**: `dry-1`-merge was *reversed*, and when the cost was inline clutter he chose to
     **relocate** the GLSL (`glsl-1`) rather than merge it. The merge is declined precisely *because* it
     asserts the twins identical forever.
   - **Mechanical scaffolding around the source** — the per-attribute bind *primitive* (`tsrp-1`, shared
     across all three passes incl. road) and the construction *setup* boilerplate (`dry-3`, `vs`
     threaded). These DRY freely; sharing them can't silently shift one twin's behaviour.

   Calibration for the next review: don't treat "it crosses the field↔scenery parallelism" as one
   verdict. Sharing a *primitive/setup* is a clean keep; merging the *parallel bodies/strides* is a
   decline — and inline clutter is answered by moving code out, not by collapsing the twins.
   **And the strongest form of the symmetry is structural:** `pass-1` makes field + scenery (+ road)
   *sibling classes* under an orchestrator — parallel by construction, each self-contained and free to
   diverge. That preserves the twin boundary better than parallel inline blocks while removing the
   duplication; the boundary wants *encapsulated parallelism*, not collapse.

2. **"Zero crate precedent" is not a veto, and `#[track_caller]` discharges the traceability cost.**
   track-C framed `api-1` (`transpose`, 0 precedent) and `tests-1` (the "personal veto axis") as the two
   most likely Tiger declines. Both accepted. A standard, well-understood, behaviorally-identical
   combinator (`transpose`) is fine and *establishes* precedent rather than being blocked by its
   absence; and a parameterized test helper is fine once `#[track_caller]` restores the fired-scenario
   report. Calibration for the next review: don't pre-weight "no precedent" or "traceability density" as
   an automatic Tiger-decline — they pass when the construct is standard and the trace cost is
   neutralized.

3. **A shared primitive's worth scales with its site count — a "Nothing" at 2 sites can flip to "extract"
   at 3.** `push_quad` (the `quad-1` winding) was ruled **"Nothing"** in the field-settle (T-7) when it
   spanned road + field. The same primitive now recurs in the scenery emit too; at three sites Tiger
   reversed to extract. Calibration: re-evaluate a previously-declined DRY when a new instance appears —
   the prior "no" was a cost/benefit at N sites, not a permanent veto. (Note the boundary held: only the
   stride-agnostic *winding* was extracted; the whole-function `emit_into`↔`emit_scenery_into` merge
   stays declined — consistent with §C.1's "scaffolding DRYs, parallel bodies stay distinct".)

4. **❌ REVERSED ON EMPIRICAL EVIDENCE — a "computed-once" memoization read on a PER-FRAME hot path is
   load-bearing, NOT a derived-field smell. "Don't call a recompute negligible without measuring."**
   The original ruling here was: derive all three `max_*` scalars (`max_floats`/`max_field_floats`/
   `max_scenery_floats`) to methods, on the theory that a pure-fn-of-immutable-state field is a derived-field
   smell (Core Principle 4) and the only deref cost is a "negligible" dev-`debug_assert` recompute. **Tiger
   applied it and the dev FPS tanked — reverted.** Root cause: the per-frame `fill_*_and_view` `debug_assert`
   reads the bound, so `max_floats()`/`max_field_floats()` recompute `max_window_quads` (an **O(n·log n)**
   densest-window sweep over the whole sample table) **every frame, ×2 passes, in dev builds**. The stored
   field — computed ONCE at construction, read O(1) per frame — is the load-bearing memoization the
   per-frame assert depends on. **Corrected calibration:** "no derived fields" does NOT apply when the value
   is read on a per-frame path (even a dev-only `debug_assert`); and a per-frame recompute is NEVER
   "negligible" by assertion — measure it (cousin of `feedback_verify_review_finding_before_fixing` /
   `feedback_measure_before_dropping_a_finding`). The advisor and I both under-weighted the dev-assert cost;
   the empirical FPS test is ground truth. (`derive-1/2/3` is **dropped** from the change-set; the 3 fields
   stay. The §C.5 macro can still DRY the getter/fill/refill triple over the *fields*.)

5. **The traceability veto targets obscured *logic*, not mechanical *codegen* of identical boilerplate —
   a macro is fair game for the latter.** All session Tiger held the trace-every-line line (reversed the
   `dry-1` shader merge, kept `push_quad` to just the winding, kept the three SAFETY *whys* distinct). Yet
   for the zero-copy triplication — three methods identical modulo a field name — he chose a
   `zero_copy_pass!` **macro** over the lighter `view_within` helper. Calibration: Core Principle 2 is
   about tracing *meaning*; a declarative macro whose expansion is obvious and read-once does not obscure
   meaning, so it's acceptable (even preferred) for purely-mechanical N-fold boilerplate — *provided* it
   carries the per-instance distinctness (each invocation keeps its own bound-justification comment;
   `#[track_caller]` so the assert names the failing pass). The veto is against hidden control flow, not
   against codegen.
   **At apply — wasm-bindgen#3707 (NEW technical calibration).** The getters/fills are `#[wasm_bindgen]`-exported,
   and a macro *invocation INSIDE* a `#[wasm_bindgen] impl` is rejected ("macros in impls aren't supported").
   The escape: a macro that *EXPANDS TO* a whole `#[wasm_bindgen] impl Engine {…}`, invoked at MODULE level.
   `push_quad`/`projects!` landed as macros too (`projects!` → `camera.rs`; all three relocated to a new
   `macros.rs`). `.d.ts` byte-identical, verified by rebuild.

---

## Verdict (Tiger)

**SIMPLIFY-AND-APPLY — 3 work-streams** (§B: A — TS render · B — `engine.rs` cleanup · C — tests). The headline is `pass-1`: a structural `webgl.ts`
refactor into a `SceneRenderer` orchestrator + three sibling pass classes (absorbs `tsrp-1/2`, `dry-2/3`).
Stream **B** is the `engine.rs` LOC cleanup Tiger asked for: a `zero_copy_pass!` **macro** +
comment-consolidation + `quad-1` + `api-1` + `derive-1/2/3` — all touching the same methods, one stream so
the diff-plan never double-touches. `dry-1`-merge reversed → `glsl-1`; `dry-3`-helper reframed → `pass-1`.

**`derive-2/3` re-route RESOLVED.** Tiger ruled **derive all three** `max_*` scalars (symmetry; §C.4). The
two field-settle derives (`max_floats`/`max_field_floats`) were to be handed to the field-settle RFC — but
`roadside-field` is now terminal (board catch-up 2026-06-19), so all three fold into **work-stream B** (this
settle), which already owns `engine.rs` via the W3 rebase. The "don't edit in-review code" rationale that
routed them away dissolved when field-settle shipped.

Apply gated by **diff-plan-before-apply** (`feedback_diff_plan_always_to_file`): no tree edit until the
consolidated diff is persisted and re-derived against live code.

**Honest scope flag (`pass-1`).** This is no longer a "simplify roadside-objects' additions" diff — it
reorganizes the shipped road pass and renames a public class (`page.tsx`). To keep Core Principle 2
(trace every line) and one-phase-one-MVP intact, the diff-plan MUST decompose `pass-1` into ordered,
independently-traceable steps (e.g. extract `RoadPass` → `FieldPass` → `SceneryPass` → rename
`RoadRenderer`→`SceneRenderer` + repoint `page.tsx`), each gate-green, **not** one mega-diff. The
load-bearing per-frame order (clear→road→field→sky→scenery) is the regression risk to pin.

**Honest scope flag (work-stream B).** This grew from "simplify roadside-objects" into a Rust LOC-cleanup
of `engine.rs` (722 lines, comment-dominated). It does **NOT** split the `Engine` impl — the
`zero_copy_pass!` macro + any assoc-helpers stay in `engine.rs`; `push_quad` is a `geometry.rs` leaf (like
`emit_field_trapezoid`). Carry into the diff-plan: the macro preserves each pass's distinct
bound-justification + `#[track_caller]` (§C.5); `derive-1/2/3` keep the twin symmetry (§C.4); and the
zero-copy SAFETY invariant (`buf` never reallocates ⇒ the `Float32Array::view` is pointer-stable) must
survive macro-ization byte-for-byte — pin it with the existing dense-route + byte-identical tests.

## Next (on-record)

1. **Reconcile vs track-C** (`roadside-objects-simplify-20260617-claude.md`) — ✅ **DONE** (M_review
   "court", 2026-06-19): bucketed per CODE_REVIEW.md I.2c (0 defects, 0 false-positives, 0 severity
   conflicts; `api-1` was the lone track-C dissent → Tiger ruled accept; the only-Tiger set exposed a
   track-C **lens-gap**). Output → `roadside-objects-simplify-diff-plan-20260619.md`.
2. **Settle diff-plan** ✅ **EMITTED** → `.claude/reviews/roadside-objects-simplify-diff-plan-20260619.md`
   — the **3 work-streams** (§B) grouped ①-fixes / ②-calibration, apply order C→B→A, gates + prereqs +
   the five §C calibrations + the lens-gap harvest. **Presented before apply; nothing in the tree.**
   Prerequisites before drafting the affected diffs:
   - **`pass-1`** (stream A) — decompose into the ordered, individually gate-green steps named in the
     scope flag above (`RoadPass`→`FieldPass`→`SceneryPass`→`SceneRenderer` rename + `page.tsx` repoint);
     pin the clear→road→field→sky→scenery order as the regression to verify each step. Sequence `glsl-1`
     with it (each pass imports its own `.glsl`).
   - **`glsl-1`** (stream A) — confirm against live code how `engine-binding` is bundled by `apps/web` and
     whether `*.glsl` raw import + the ambient `declare module` resolve under the current Next config; if a
     raw-loader must be added, that build-config change is part of the plan.
   - **work-stream B (`engine.rs` cleanup)** — exemplar-first: land **one** `zero_copy_pass!` invocation
     (the road twin) + its expansion-equivalence check (the byte-identical + dense-route tests stay green)
     for Tiger's approval BEFORE sweeping field/scenery; sequence `quad-1`/`api-1`/`derive-1/2/3` after,
     against the live (rebased) `engine.rs`. Do NOT touch the tree before the diff-plan.
3. **Register** both this file and the track-C report in `.claude/reviews/_index.md`.
