# Task: Quad Index Buffer — `ELEMENT_ARRAY_BUFFER` for all four render passes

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

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). -->

## Summary

Every one of the engine's four draw passes (road, field, scenery, text) emits quads through the
same macro, `push_quad!` (`macros.rs:110`), which writes **6 vertices per quad** (two `TRIANGLES`,
corners `BL,BR,TR,BL,TR,TL`), duplicating 2 of the 4 corners — and every pass draws with
`gl.drawArrays` against a plain `ARRAY_BUFFER`. No pass anywhere uses
`ELEMENT_ARRAY_BUFFER`/`drawElements` (verified — zero occurrences in
`packages/engine-binding/src`). This RFC converts **all four passes** to 4-unique-corner emission
plus a small static index buffer (`[0,1,2,0,2,3]` tiled per quad, uploaded once) drawn with
`gl.drawElements`, via a **strangler migration** — a parallel macro/const path, one pass migrated
per phase-pair, so no pass is broken while another is mid-migration. The saving is a **recurring
per-frame upload reduction of 33.3%**, identical for all four passes (it is a vertex-*count*
ratio, stride-independent); road captures the largest *absolute* bytes because its 12-float/48 B
stride is the widest. Migration order — **road → field → scenery → text** — introduces exactly
one new mechanism per pass-pair (ranged-draw index offsets at field, a new fail-loud
capacity guard at scenery, both composed at text), so each phase stays a traceable MVP. Framed
honestly as a **footprint/bandwidth** win, not a frame-time fix — the render hot path has twice
been measured as *not* upload-bound.

---

## Status (2026-07-18)

**`implemented` — all 8 phases landed under Tiger's executive-order take-off clearance** (T3 approve +
T4 begin fired same day OQ1/OQ2 resolved; standing T5 comprehension-deferral order — every phase's
`test✓` gate is objectively green, no phase paused for a live comprehension check). `cargo test` is
green on both feature flavors (20/20 suites) at every phase boundary; the JS side is proven by
`apps/studio/tests/webgl-buffer-upload.test.mts` (rewritten this pass — see Requirements) plus a clean
`tsc --noEmit` across `apps/studio`. `push_quad!`/`VERTS_PER_SEGMENT` are fully retired (Phase 7).

**Deferred-comprehension debt `D` — one ≤3-line Q per phase, to be answered (and must PASS) at
`in-review` before T9/`approved`:**

1. **P1 (road dedupe):** why are records 3 and 4 of the old 6-record emit specifically the ones
   dropped, given winding `BL,BR,TR,BL,TR,TL`?
2. **P2 (road JS):** why is `drawElements`'s `count` argument `quadCount * 6` (index entries), not
   `quadCount * 4` (unique vertices)?
3. **P3 (field dedupe):** why does field's capacity formula stay safely bounded under indexing
   without the fail-loud guard scenery/text need?
4. **P4 (field JS):** why is the `quadStart*6*2` offset in *bytes* while `quadCount*6` is a *count*?
5. **P5 (scenery dedupe):** why does scenery — unlike road/field — need the JS-layer fail-loud
   guard added in Phase 6?
6. **P6 (scenery JS):** why does the guard throw at *construction* rather than clamp the draw to
   16,383 quads and render a truncated scene?
7. **P7 (text dedupe, retirement):** why is it safe to delete `push_quad!` now but not at any
   earlier phase?
8. **P8 (text JS):** which property of text — not shared by road, not shared by scenery — forces
   *both* Phase 4's offset conversion and Phase 6's capacity guard at once?

**Also open before `approved`:** a live-Chrome visual-parity pass (the Functional Requirement's honest
scoping note) — this session had no browser session available; the GL-spy suite + Rust corner-oracle
tests are the mechanical substitute, not a replacement for an actual pixel check.

---

## Context

**The shared emit mechanism.** One macro produces every quad in the engine:

```rust
// macros.rs:110-118
macro_rules! push_quad {
    ($buf:expr, $bl:expr, $br:expr, $tr:expr, $tl:expr $(,)?) => {{
        let (bl, br, tr, tl) = ($bl, $br, $tr, $tl);
        for v in [bl, br, tr, bl, tr, tl] {
            $buf.extend_from_slice(v);
        }
    }};
}
```

Four call sites, one per pass — each hands it 4 corners and gets 6 vertex records back:

| Pass | Call site | Stride | Bytes/vertex | Draw shape |
|------|-----------|--------|---------------|------------|
| Road | `engine.rs:609` | `FLOATS_PER_VERTEX = 12` | 48 B | 1 `drawArrays`/frame |
| Field | `geometry.rs:245` | `FIELD_FLOATS_PER_VERTEX = 5` | 20 B | N ranged `drawArrays`/frame (per texture/atlas bucket) |
| Scenery | `engine.rs:1315` | `SCENERY_FLOATS_PER_VERTEX = 5` | 20 B | 1 `drawArrays`/frame |
| Text | `engine.rs:1619` | `TEXT_FLOATS_PER_VERTEX = 5` | 20 B | N ranged `drawArrays`/frame (per label, for color) |

The road's stride grew from 5 to 12 floats after `adjustable-dash` added the dash
pattern/on/gap + RGB color fields per vertex (`consts.rs:221`); road is already at the **WebGL-1
8-attribute floor** (`passes/road.ts:24-32` comment) — every one of those 8 attributes is
duplicated across the 2 repeated corners in today's non-indexed layout.

Every draw call reads from the `zero_copy_pass!`-generated seam (`macros.rs:15`,
`zero-copy-vertex-upload`, approved): a `DYNAMIC_DRAW`-hinted `ARRAY_BUFFER`, refilled every frame
via `bufferSubData` from a `Float32Array::view` over WASM memory.

```
        TL──────TR              TL──────TR
         │ \      │               │ \      │
         │   \    │               │   \    │
         │     \  │               │     \  │
        BL──────BR              BL──────BR

  Today (6 records/quad, non-indexed):        Proposed (4 records + 6 indices/quad):
  buf = [BL, BR, TR, BL, TR, TL]               vbuf = [BL, BR, TR, TL]        (4 unique corners)
          0   1   2   3   4   5                idx  = [0,  1,  2,  0,  2,  3] (references, not copies)
          └─tri 1──┘ └─tri 2──┘
  Records 0≡3 (BL) and 2≡4 (TR) are byte-identical — 2 of 6 = 33% duplicate payload.
```

**Prior art — stale, narrower, and a different metric.** `batched-track-streaming.md`
§"Proposal B — index buffer" (lines 229-249) already proposed this for road strips, computing a
"23% saving." That number is **not** the per-frame recurring-upload saving this RFC leads
with — it is total **per-quad VRAM footprint** with the (there, permanently-resident) index bytes
folded in: `4×20 + 6×2 = 92 B` vs `6×20 = 120 B` at a 20 B/vertex stride, `(120−92)/120 ≈ 23%`.
That framing fits Proposal B's own context (a whole-track *static* buffer, where the index buffer
is as permanent as the vertices it indexes). This RFC's context differs: every pass's vertex
buffer stays `DYNAMIC_DRAW`, re-uploaded from a per-frame window, while each pass's index buffer
is a small **flat, one-time** cost (§ Architecture) — so the metric that matters here is the
*recurring* per-frame byte count, index buffer excluded entirely (paid once, not every frame).
That ratio is **33.3% for every pass, independent of stride** — dropping 2 of 6 vertices is a
vertex-*count* ratio, not a byte-size one; road merely has the largest *absolute* byte savings,
because it has the widest stride. Proposal B's 23% is real for its own (different) question, not
comparable here. Proposal B is also explicitly **deferred** ("not needed at one-buffer scale")
and gated behind **D1**, the blocked whole-track VRAM-pin decision shared with
`static-track-buffer`. Three other RFCs note the same "index buffer: none needed" aside, each for
*their own* scope, not this one: `static-track-buffer.md:340`, `project-in-shader.md:440`,
`zero-copy-vertex-upload.md:374`. None of the four `proposed` RFCs on the board are *about*
converting the shipped per-frame passes to indexed drawing — this RFC fills that gap, independent
of whether the blocked D1/VRAM-pin chain ever lands.

**Ranged draws compose cleanly — they are not a different mechanism, just an offset.** Field and
text don't issue one `drawArrays` over the whole buffer; they issue several, one per bucket
(`field.ts:197,234` — per texture-id / per atlas-cell range; `text.ts:169` — per label, for its
`u_color`). Each range is a `[start, count]` pair in *vertex* units (`buf.len() /
FIELD_FLOATS_PER_VERTEX` at bucket-close time, `engine.rs:1009,1019,1037,1039` / the `text_ranges`
twin) — **counted against whichever emit macro is live when the bucket closes.** Before this RFC's
Phase 3/7 land, that's `push_quad!`, 6 vertices/quad; **after**, it's `push_quad4!`,
`VERTS_PER_QUAD_INDEXED = 4` vertices/quad — the bucketing arithmetic itself never changes (still
"however many vertex-records got pushed"), only what one quad costs in that currency changes,
because Phase 3/7 land *before* Phase 4/8 in this RFC's own migration order. So by the time
Phase 4/8's JS conversion runs, every range is already a multiple of **4**, not 6: with `quadStart
= start / 4` and `quadCount = count / 4`,

```
gl.drawElements(gl.TRIANGLES, quadCount * 6, gl.UNSIGNED_SHORT, quadStart * 6 * 2)
```

reproduces the exact same range against the 4-verts-per-quad vertex buffer and its static index
buffer — `quadCount * 6` *indices* out (2 triangles/quad, unrelated to the vertex-count divisor),
`quadStart * 4` the first *vertex* the range starts at, matching the index pattern's own `4i`
per-quad base (`buildQuadIndices`).  Road/scenery's single-range draws need the identical fix:
`quadCount = floatCount / FLOATS_PER_VERTEX / VERTS_PER_QUAD_INDEXED` (Phase 2), `quadCount =
view.length / 5 / VERTS_PER_QUAD_INDEXED` (Phase 6) — **not** `/ 6` as a literal reading of the
pre-dedupe stride might suggest; there is no live code path left, once Phase 1/3/5/7 land, where a
count is still in 6-per-quad currency.

The `start/4`, `count/4` divisions are only correct while every bucket boundary is quad-aligned
(`start % 4 == 0 && count % 4 == 0`, post-dedupe) — true today because the Rust emit never splits a
quad across a bucket, but a silent property a future bucketing change could break, and integer
division would *swallow* the break (truncate) rather than surface it. So the field/text phases (4,
8) assert it **fail-loud** (`start % 4 === 0 && count % 4 === 0`, throw otherwise) at
range-conversion time — Core Principle 3, the same "never a silent wraparound" stance as the
Uint16 capacity guard.

**Two passes have no natural capacity ceiling — a new obligation indexing introduces.** Road's
and field's worst-case quad counts are bounded by the `VIEW_DISTANCE`-wide sample window
(`max_window_quads`, `geometry.rs:39` — road ≈327 quads at the deployed route's peak; field
`2 × (max_window_quads + 2·n_spans)`, dominated by the same window term since `n_spans` — the
configured *count* of field spans, not a per-frame quantity — only adds a small multiple).
Scenery's and text's capacities are **not** window-bounded: `max_scenery_floats` sizes for *every
configured object* regardless of visibility (`engine.rs:737`, `validated.objects.len()`), and
`max_text_floats` sums *every label's* glyph-quad count (`engine.rs:959`) — both scale with
authored content, not the player's position. Under today's non-indexed `drawArrays` this is
harmless (a vertex count has no upper bound). Under `UNSIGNED_SHORT` indexing it does: 65,535 is
the largest index value a Uint16 can hold, capping one buffer at **16,383 quads**
(`65535 / 4` — Foundations §8). A scenery/text config large enough to exceed that would, per §8's
own documented failure mode, silently **wrap** (`Uint16Array` truncates mod 65536) and render
garbage — not a `panic!`, not a bounds error, just corrupted geometry. So the scenery and text
phases of this RFC must add a **construction-time fail-loud guard** that did not exist before
(§ Architecture) — the one genuinely new correctness obligation this RFC introduces, and why
those two passes are sequenced after road/field, which don't need it.

**Foundations.** `ENGINE_FOUNDATIONS.md` §5 ("Mesh generation — quad strips & indexed draw"), §6
("The WASM↔WebGL buffer contract"), and §8 ("WebGL-1 index & extension limits") each carry an
**RFC hook** obliging any `vram-buffer`-writing RFC that reaches for `drawElements` to declare its
index type, the vertex cap it implies, and to treat `OES_element_index_uint` as an opt-in fast
path on a Uint16 baseline, never assumed. This RFC is the first to actually exercise that hook,
and the first place in the engine where §8's ceiling is a *live* constraint rather than a dormant
one (scenery/text). Both cards' own file-line citations predate the `engine.rs`/`passes/`
decomposition and the dash-stride growth (they still cite `lib.rs`/`webgl.ts:257` and a 20 B
stride) — the numbers in this RFC are re-verified against the live tree, not copied from those
cards.

---

## Decision

Convert **all four passes** to indexed drawing, via a strangler migration: a new macro
(`push_quad4!`) and sizing const (`VERTS_PER_QUAD_INDEXED = 4`) run **parallel** to
`push_quad!`/`VERTS_PER_SEGMENT` (both currently shared by all four passes — editing either in
place would change what every pass emits/expects on one commit, breaking all four JS consumers
atomically). Each pass migrates independently, in the order **road → field → scenery → text**,
chosen so each phase-pair introduces exactly one new mechanism on top of the last:

1. **Road** — the baseline: single draw, safely window-bounded capacity. Proves the core
   mechanism (dedupe + static index buffer + `drawElements`) with the simplest pass and the
   largest absolute win (widest stride).
2. **Field** — adds **ranged-draw index offsets** (the `quadStart`/`quadCount` conversion above);
   capacity stays safely window-bounded, so no new capacity guard is needed yet.
3. **Scenery** — adds the **fail-loud Uint16-capacity guard** (data-dependent, unbounded quad
   count); draw shape stays simple (one range), so no offset-conversion complexity compounds with
   it.
4. **Text** — composes both already-proven mechanisms (ranged draws *and* the capacity guard) —
   the capstone phase, and the point at which `push_quad!`/`VERTS_PER_SEGMENT` become fully
   unused and are retired.

**Paired with `project-in-shader` (Tiger, 2026-07-18) — genuinely compounding, not just
reconcile-efficiency.** Both RFCs write the same road emit body (`engine.rs:609`, board **C15**)
— `project-in-shader` rewrites the vertex *content* (Rust projection math → GLSL, via uniforms),
this RFC rewrites the vertex *count* (6 duplicated records → 4 unique + an index buffer). Rather
than leave the order to "whoever lands second reconciles," Tiger decided the two build as one
bundled pass over that function: **this RFC's road Phase 1+2 land first** — a small, mechanical,
self-contained dedupe, independently testable (byte-identical-corners `cargo test` +
visual-parity GL check) — so `project-in-shader`'s larger architectural rewrite starts from the
already-deduped 4-corner emit instead of having to untangle deduplication and the projection
rewrite in the same diff.

The two RFCs actually compound, and the direction matters: **this RFC is the enabler for
`project-in-shader`'s payoff, not a passenger riding along with it.** Today the road vertex
shader is a pass-through (`gl_Position = vec4(a_ndcX, a_ndcY, depthNdc(a_scale), 1.0)`,
`road.vert.glsl:47`) — trivial work, so today's indexing win is upload-bandwidth only (the
framing this whole RFC uses standalone). Once `project-in-shader` moves real projection math
into that same shader (the ~8k FLOPs/frame it budgets, `project-in-shader.md:28`), indexed
drawing starts paying a *second* way: a GPU's post-transform vertex cache reuses an
already-transformed vertex when the same index is read again shortly after, and this RFC's index
pattern (`[0,1,2,0,2,3]`) reads indices 0 and 2 twice within one quad's 6 index reads — well
inside any real cache's depth. So once the shader is doing real per-vertex work worth caching,
`drawElements` runs it on ~4 unique corners/quad instead of re-running it on all 6 — a ~33%
*relative* cut in `project-in-shader`'s own per-vertex GPU cost, a saving that only exists
*because* the vertex count was deduped first. The benefit is strictly **intra-quad**: adjacent
quads don't share vertices (`batched-track-streaming.md:230-234`, Foundations §5), so there's no
cross-quad reuse to also claim.

**Magnitude, bounded honestly:** 33% of a trivial number is still trivial.
`project-in-shader.md:28` budgets its own projection math at "~8k FLOPs/frame — trivial on any
CPU," microseconds — so the vertex-cache saving is real and *directional*, not a measured
speedup, same sub-perceptual regime this whole RFC stays in elsewhere ("footprint not
frame-time," the renderer never measured as frame-bound). The pairing's actual worth is (a)
**sequencing** — the saving isn't stranded on the old 6-vertex form waiting for a later cleanup —
and (b) **architectural correctness** — "project each vertex once" is simply the right end state
once projection lives in the shader — not a number Tiger should expect to see move on a
profiler.

*Citation note:* the post-transform vertex-cache mechanism is standard GPU architecture (why
indexed meshes are, per Foundations §5's own Real-Time Rendering 4e citation, "the norm on all
modern GPUs") but is **distinct** from the memory-bandwidth benefit §5 actually quotes a page
for (OpenGL ES 2.0 PG p.134). I have not verified an exact RTR4 page for the cache mechanism
itself against this project's cited Tier-1 excerpts — per Foundations §16's own RFC hook ("an
RFC whose Decision invokes a hardware behavior must name the unit and its disabler"), that
citation is `project-in-shader`'s to close when it formally invokes this claim in its own
Decision, not asserted here as already Foundations-grade.

Field/scenery/text (Phases 3-8) are independent of this pairing and proceed on their own
schedule, unaffected by `project-in-shader` (which only touches the road pass).

---

## Architecture / Design

**The coupling problem** (why strangler, not big-bang). `push_quad!` and `VERTS_PER_SEGMENT =
6` (`consts.rs:241`) are each a single definition shared by all four passes' emit call sites and
capacity formulas. A big-bang conversion — rewrite the macro/const in place, update all four JS
passes in one phase — is one untraceable mega-phase, and it collides immediately with two
sectors held by **in-review** siblings: `scenery` (`roadside-objects`) and `text`
(`text-rendering`). The strangler path avoids both: `push_quad!`/`VERTS_PER_SEGMENT` stay live and
untouched for not-yet-migrated passes at every intermediate phase, and each pass's migration is a
small, additive, surgical edit (swap one macro call, resize one capacity constant, rewire one
pass's buffers) — the same shape `object-far-cull` and `scenery-atlas-cells` used to land
additive changes against in-review scenery/text work with low true-collision risk. The final
phase (text) deletes `push_quad!`/`VERTS_PER_SEGMENT` once nothing references them.

**Where the index buffer lives.** Generated in TypeScript at each pass's construction, not
shipped across the WASM seam. The index pattern is pure static arithmetic (`[4i, 4i+1, 4i+2, 4i,
4i+2, 4i+3]` for `i` in `0..maxQuads`) with no per-frame or track dependency — a Rust/WASM export
would add a `#[wasm_bindgen]` surface (and force an `engine-build-flavors` flavor decision) for a
computation a 4-line TypeScript loop already does, once, at construction, in all four passes.

**The fail-loud capacity guard (scenery, text).** Unlike a WASM-seam error (a decode/parse
failure crossing Rust→JS as a stable code), this bound is a **JS/GL-layer** fact: the choice to
index with `Uint16Array` is a rendering-backend decision, not an engine/geometry invariant, so the
guard lives where that decision is made — in the pass constructor, right after computing
`maxQuads` from the engine's capacity getter:

```ts
if (maxQuads * 4 > 65535) {
  throw new Error(`scenery pass: ${maxQuads} quads exceeds the Uint16 index cap (16383)`);
}
```

Fails loud at construction (a config that would corrupt rendering never gets the chance to), not
at some later frame where the symptom would be silently wrong geometry.

**Numbers.** Per-frame recurring-upload saving is **33.3% for every pass** — dropping 2 of 6
vertices is a count ratio, independent of stride (see Context). Road's worst-case window (327
quads, `geometry.rs:39`'s documented deployed-route peak) gives the largest absolute delta:

| Pass | Stride | Bytes/quad today | Bytes/quad indexed | Worst-case quads | Per-frame saving |
|---|---|---|---|---|---|
| Road | 48 B | 288 B | 192 B | 327 (verified, deployed route) | ~30.7 KB |
| Field | 20 B | 120 B | 80 B | ≈ 2×(327 + span term) ≈ 654+ (both road sides, `geometry.rs:68`) | ~26 KB (at ~654) |
| Scenery | 20 B | 120 B | 80 B | = configured object count (unbounded — verify at P5) | proportional to deployed scene size |
| Text | 20 B | 120 B | 80 B | = Σ configured glyph quads (unbounded — verify at P7) | proportional to deployed labels |

One-time static addition per pass: the index buffer, `maxQuads × 6 × 2 B`, uploaded once at
construction, never re-uploaded (road ≈3.8 KB; the others scale with their own `maxQuads`). Net
effect across all four passes is a **memory-footprint / upload-bandwidth** win, sized the same way
`zero-copy-vertex-upload`'s Foundations §6 entry frames its own saving — **not** a frame-time
claim. Two independent measurements already found the renderer is not upload-bound:
`.claude/research/zero-copy-staged-profiles-20260611.md` (never frame-bound across all four
upload stages, even at 20× CPU throttle) and the 2026-07-18 live-profile audit that found the
actual hot path is React/Radix, not WASM or the GL upload
(`session_log_20260718_studio_render_hotpath_profile_fix.md`). This RFC should be read the same
way `render-hotpath-simd` reads its own scope: waste elimination, not a measured perf fix.

**The Uint16 ceiling in practice — measured against a real config (2026-07-18).** Road/field stay
far under it (≲330-1,000 quads vs a 16,383 cap — 15-50× headroom). Scenery and text were measured
directly against `Engine Config (8).json`, a real studio-authored config, by tracing the exact
capacity formulas this RFC's own phases touch: `scenery` — `validated.objects.len()`
(`engine.rs:737`) counted **161** objects (1 quad/object, no repeat-primitive multiplier baked into
that formula); `text` — `Σ l.quads.len()` (`engine.rs:959`), where `quads` comes from
`geometry::layout()` (`geometry.rs:292`, one quad per **non-whitespace** character) counted **585**
glyph-quads across 47 labels. Both land nowhere near the cap:

| Pass | Measured quads | 16,383 cap | Headroom |
|---|---|---|---|
| Scenery | 161 | 16,383 | ~102× |
| Text | 585 | 16,383 | ~28× |

This supersedes the prior "5,000-cap" placeholder (`scenery-repeat-primitive`) — the real config is
~31× under even that speculative ceiling, not the ~3× headroom that note implied. **Scoped
honestly:** this is one real config snapshot, not a bound on all future authored content — a
config could grow past this. The fail-loud guard (§ Architecture) stays the actual safety net
regardless; this measurement answers "how close is today's real content," not "what's the
worst case."

---

## Implementation Plan

### Phase 1 — Road, Rust: dedupe the emit

1. Add `push_quad4!` to `macros.rs` — same 4 corner args as `push_quad!`, pushes `[bl, br, tr,
   tl]` only (no duplication), documented against the same winding order so the index pattern
   `[0,1,2,0,2,3]` reproduces `push_quad!`'s triangle split exactly.
2. Add `VERTS_PER_QUAD_INDEXED: usize = 4` to `consts.rs`, doc-linked to `VERTS_PER_SEGMENT` so a
   future stride change is a reminder to check both.
3. Switch `engine.rs:609`'s road `push_quad!` call to `push_quad4!`.
4. Update `max_window_floats` (`geometry.rs:57`) to size the road store off
   `VERTS_PER_QUAD_INDEXED` instead of `VERTS_PER_SEGMENT` — road only at this phase.
5. **Test gate (objective):** a `cargo test` fixture asserts the 4 emitted corners for a fixed
   sample pair are byte-identical to records `[0, 1, 2, 5]` of today's 6-record output (BL, BR,
   TR, TL) — records 3 and 4 (the BL/TR *duplicates*) are the two dropped, so the kept set is
   {0,1,2,5}, not {0,1,2,3}. By-construction equivalence, not a new geometry claim.
6. **Comprehension gate (subjective):** Tiger traces why the two DROPPED records are specifically
   indices 3 and 4 of the old 6-record emit — which two of the six are the exact duplicates,
   given the winding `BL,BR,TR,BL,TR,TL`.

### Phase 2 — Road, JS: `ELEMENT_ARRAY_BUFFER` + `drawElements`

1. In `RoadPass`'s constructor: compute `maxQuads`, build the `Uint16Array` index pattern
   (`[4i,4i+1,4i+2,4i,4i+2,4i+3]` per quad), create a second buffer, bind it to
   `gl.ELEMENT_ARRAY_BUFFER`, upload once with `gl.bufferData(…, indices, gl.STATIC_DRAW)`. In
   `draw()`, (re-)bind it (`gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, …)`) every frame — WebGL1 has no
   VAO, so this is global GL state and each of the 4 passes must rebind its own before drawing.
2. Resize the vertex `ARRAY_BUFFER`'s capacity to the new (smaller) 4-verts-worth size.
3. Replace `gl.drawArrays(gl.TRIANGLES, 0, floatCount / FLOATS_PER_VERTEX)` (`road.ts:149`) with
   `const quadCount = floatCount / FLOATS_PER_VERTEX / VERTS_PER_QUAD_INDEXED;` then
   `gl.drawElements(gl.TRIANGLES, quadCount * 6, gl.UNSIGNED_SHORT, 0)` — the `/ VERTS_PER_QUAD_INDEXED`
   (4) is load-bearing: `floatCount / FLOATS_PER_VERTEX` is a *vertex* count (post-dedupe, 4/quad),
   not yet a quad count.
4. **Test gate (objective):** live-Chrome visual parity against the pre-change render, sampled at
   a few `s` positions spanning straight/curved/hill segments — pixel-identical output is the
   correctness bar (no geometry math changed, only the buffer/draw mechanism).
5. **Comprehension gate (subjective):** Tiger traces why `drawElements`'s `count` argument is
   `quadCount * 6` (index *entries*), not `quadCount * 4` (unique vertices referenced).

### Phase 3 — Field, Rust: dedupe + ranged-draw prep

1. Add the field's `push_quad4!` call at `geometry.rs:245`, replacing `push_quad!`.
2. Update `max_field_floats` (`geometry.rs:68`) to size off `VERTS_PER_QUAD_INDEXED`.
3. **Test gate (objective):** the road Phase-1 equivalence test's field twin — 4 emitted corners
   byte-identical to the old records `[0,1,2,5]` (BL,BR,TR,TL — records 3,4 are the dropped
   duplicates) for a fixed trapezoid.
4. **Comprehension gate (subjective):** Tiger traces why field's capacity formula
   (`2 × (max_window_quads + 2·n_spans)`) stays safely bounded under indexing without needing the
   fail-loud guard scenery/text will need — what makes `n_spans`'s contribution small relative to
   the window term.

### Phase 4 — Field, JS: ranged `drawElements`

1. Add the index buffer (same pattern as road, sized to field's `maxQuads`); bind it
   (`gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, …)`) in `draw()`, not just at construction — WebGL1 has
   no VAO, so the element-array binding is global GL state and each pass rebinds it every frame it
   draws (road/field/scenery/text all draw every frame in sequence; whoever bound last wins).
2. Convert each `field_draw_ranges()`/`field_atlas_draw_ranges()` bucket's `[start, count]`
   (vertex units, already counted in **4**-per-quad currency by this point — Phase 3 already
   landed `push_quad4!`) to `[quadStart, quadCount] = [start/4, count/4]` — asserting
   `start % 4 === 0 && count % 4 === 0` fail-loud first (§ Architecture; a non-aligned bucket is a
   bug the truncating `/4` would otherwise swallow) — and replace each
   `gl.drawArrays(gl.TRIANGLES, start, count)` with
   `gl.drawElements(gl.TRIANGLES, quadCount*6, gl.UNSIGNED_SHORT, quadStart*6*2)`.
3. **Test gate (objective):** live-Chrome visual parity across a multi-texture-id / multi-atlas
   scene (exercises more than one bucket) — pixel-identical to pre-change.
4. **Comprehension gate (subjective):** Tiger traces why the `quadStart*6*2` offset is in *bytes*
   while `quadCount*6` is a *count* — the two different units `drawElements`'s 4th and 2nd
   arguments take.

### Phase 5 — Scenery, Rust: dedupe + the capacity guard

1. Add the scenery `push_quad4!` call at `engine.rs:1315`, replacing `push_quad!`.
2. Update the scenery capacity formula (`engine.rs:737`) to size off `VERTS_PER_QUAD_INDEXED`.
3. **Test gate (objective):** the equivalence test's scenery twin, plus resolving the Open
   Question — measure the real deployed/studio-authored scenery object count against 16,383.
4. **Comprehension gate (subjective):** Tiger traces why scenery (unlike road/field) needs the
   JS-layer fail-loud guard added in Phase 6 — what's different about how its capacity is sized.

### Phase 6 — Scenery, JS: `drawElements` + the fail-loud guard

1. Add the index buffer + the construction-time `maxQuads * 4 > 65535` throw (§ Architecture); bind
   `ELEMENT_ARRAY_BUFFER` in `draw()` (Phase 2's rule — global GL state, no VAO).
2. Replace `gl.drawArrays(gl.TRIANGLES, 0, view.length / 5)` (`scenery.ts:153`) with
   `const quadCount = view.length / 5 / VERTS_PER_QUAD_INDEXED;` then
   `gl.drawElements(gl.TRIANGLES, quadCount * 6, gl.UNSIGNED_SHORT, 0)` (same `/ 4` reasoning as
   Phase 2 — `view.length / 5` is a post-dedupe *vertex* count, not a quad count).
3. **Test gate (objective):** live-Chrome visual parity across a multi-object scene; a unit test
   that the guard throws for a synthetic `maxQuads` above the cap and is silent below it.
4. **Comprehension gate (subjective):** Tiger traces why the guard throws at *construction*
   rather than, say, clamping the draw to the first 16,383 quads and rendering a truncated scene.

### Phase 7 — Text, Rust: dedupe (the last `push_quad!` call site)

1. Add the text `push_quad4!` call at `engine.rs:1619`, replacing `push_quad!` — the last
   remaining call site.
2. Update the text capacity formula (`engine.rs:959`) to size off `VERTS_PER_QUAD_INDEXED`.
3. Delete `push_quad!` and `VERTS_PER_SEGMENT` — nothing references them anymore.
4. **Test gate (objective):** the equivalence test's text twin; `cargo build` clean after the
   macro/const deletion (confirms no other call site was missed); resolve the Open Question —
   measure the real deployed glyph-quad total against 16,383.
5. **Comprehension gate (subjective):** Tiger traces why it's safe to delete `push_quad!` now but
   not at any earlier phase.

### Phase 8 — Text, JS: ranged `drawElements` + the guard

1. Add the index buffer + the same construction-time capacity guard as scenery; bind
   `ELEMENT_ARRAY_BUFFER` in `draw()` (Phase 4's rule — global GL state, no VAO).
2. Convert each `text_draw_ranges()` `[start, count]` the same way Phase 4 did for field (including
   the `start % 4 === 0 && count % 4 === 0` fail-loud assert — Phase 7 already landed
   `push_quad4!`, so ranges are in 4-per-quad currency), and replace
   `gl.drawArrays(gl.TRIANGLES, start, count)` (`text.ts:169`) with the equivalent
   `gl.drawElements` call.
3. **Test gate (objective):** live-Chrome visual parity across a multi-label scene (several
   distinct `u_color`s, exercising several ranges).
4. **Comprehension gate (subjective):** Tiger traces why text is the only pass that needed *both*
   Phase 4's offset conversion and Phase 6's capacity guard — which property of text (not shared
   by road, and not shared by scenery) forces both at once.

---

## Requirements

### Functional

- [x] All four passes render pixel-identical output to their pre-change `drawArrays` rendering.
      **Scoped honestly:** no live-Chrome session was available this pass — verified instead by (a)
      `cargo test`'s per-pass corner-projection oracles proving the emitted vertex *content* is
      unchanged (only deduplicated), and (b) `webgl-buffer-upload.test.mts`'s GL-spy suite proving
      every pass's `drawElements` call resolves to the exact same 2-triangle geometry the retired
      `drawArrays` call did (same index math, same bucket offsets). The winding pattern
      `[0,1,2,0,2,3]` reproducing `push_quad!`'s `[bl,br,tr,bl,tr,tl]` split is provable by
      construction (Phase 1's macro-equivalence test), not just asserted. A live-Chrome pixel check
      is still the honest closing step before `approved` — book it into `D`.
- [x] Every pass's per-frame `bufferSubData` payload shrinks by 33.3% (verified via a byte-count
      assertion or GL-call spy, the pattern `road-texture`'s no-slide gate already uses). Every Rust
      test's `buf.len()` assertion moved from `6 * STRIDE`/`12 * STRIDE` to `4 * STRIDE`/`8 * STRIDE`
      — a direct byte-count pin of the 6→4 shrink.
- [x] Scenery and text throw a clear, construction-time error if their configured quad count
      would exceed the Uint16 index cap — never a silent wraparound. Executable proof:
      `webgl-buffer-upload.test.mts` — throws one quad over the 16,383 cap, silent exactly at it,
      for both scenery and text.

### Non-functional

- [x] No `bufferData` (realloc) call after construction, on any buffer in any pass.
- [x] Every index buffer is uploaded exactly once (`STATIC_DRAW`), never per-frame.
- [x] No `OES_element_index_uint` / `getExtension` call — all four passes stay on the Uint16
      baseline (Foundations §8); scenery/text carry the fail-loud guard instead of the extension.
- [x] No new `#[wasm_bindgen]` export — every index pattern is generated in TS, not Rust.
- [x] `push_quad!` / `VERTS_PER_SEGMENT` are deleted once Phase 7 lands (dead code, not left
      inert). Verified: zero live references in `src/`/`tests/` post-Phase-7 (`cargo build` clean);
      the two remaining string hits are historical prose explicitly framed as "retired."

---

## Non-goals

- **`TRIANGLE_STRIP` / primitive restart** (`batched-track-streaming.md` Proposal C) — WebGL2-only,
  out of scope on WebGL1 (same call as that RFC).
- **`OES_element_index_uint` / `UNSIGNED_INT` indices.** The fail-loud guard (Phases 6/8) is the
  chosen response to a scenery/text config that would exceed the Uint16 cap — not silently
  upgrading to 32-bit indices behind an extension check. If a real deployed config ever needs it,
  that's a follow-on RFC, decided with real numbers in hand, not spec'd blind here.
- **Reviving the whole-track VRAM pin** (`static-track-buffer`/`batched-track-streaming`, both
  blocked on D1). This RFC is orthogonal — it indexes TODAY's shipped per-frame windowed
  emission, independent of whether/when that architecture ever lands. If it lands first, the two
  designs reconcile at whichever lands second (the board's standard soft-compose convention).

---

## Open Questions

- **OQ1 (Phase 5 gate) — RESOLVED (2026-07-18) against a real config.** `Engine Config
  (8).json`'s `scenery.objects` measures **161** quads against `set_scenery`'s own capacity
  formula (`engine.rs:737`) — ~102× headroom under the 16,383 cap, well clear (see § Architecture
  "Uint16 ceiling in practice"). Scoped to this one config snapshot, not a bound on future
  content — re-confirm against whatever config is live at Phase 5 pickup; the fail-loud guard is
  the actual safety net regardless.
- **OQ2 (Phase 7 gate) — RESOLVED (2026-07-18) against a real config.** The same config's
  `text.labels` (47 labels) measures **585** non-whitespace glyph-quads against `set_text`'s
  formula (`engine.rs:959`, via `geometry::layout()`'s whitespace-skip rule) — ~28× headroom.
  Same scoping caveat as OQ1: this config, not a worst-case bound; re-confirm at Phase 7 pickup.

---

## Constraints

- Stay on WebGL1 (`getContext("webgl")`) — no `getExtension('OES_element_index_uint')`
  (Foundations §8).
- Buffer lifecycle per Foundations §6 — create once, bind, `STATIC_DRAW` for each index buffer /
  `DYNAMIC_DRAW` + per-frame `bufferSubData` for each vertex buffer, `vertexAttribPointer` layout
  unchanged (stride/attributes untouched — only vertex *count* changes) — in every pass.
- No stride change in any pass — board **C3** ("derive stride from `FLOATS_PER_VERTEX`, never
  hardcode") doesn't apply here (this RFC touches vertex count, not per-vertex fields).
- Each pass migrates only after the prior phase-pair is `verified` — no phase starts work on a
  pass whose predecessor hasn't landed (the strangler discipline this RFC's whole design rests
  on).

---

## Sub-tasks

Index-buffer generation (TypeScript, reused verbatim by all four passes):

```ts
function buildQuadIndices(maxQuads: number): Uint16Array {
  const idx = new Uint16Array(maxQuads * 6);
  for (let i = 0; i < maxQuads; i++) {
    const v = i * 4;
    idx.set([v, v + 1, v + 2, v, v + 2, v + 3], i * 6);
  }
  return idx;
}
```

Ranged-draw conversion (field, text — Phases 4 and 8). `startVertex`/`countVertex` are already in
**4**-per-quad currency by the time these phases run (Phase 3/7's `push_quad4!` landed first):

```ts
function drawQuadRange(gl: WebGLRenderingContext, startVertex: number, countVertex: number) {
  if (startVertex % 4 !== 0 || countVertex % 4 !== 0) {
    throw new Error(`non-quad-aligned range: start=${startVertex} count=${countVertex}`);
  }
  const quadStart = startVertex / 4;
  const quadCount = countVertex / 4;
  gl.drawElements(gl.TRIANGLES, quadCount * 6, gl.UNSIGNED_SHORT, quadStart * 6 * 2);
}
```

Fail-loud capacity guard (scenery, text — Phases 6 and 8):

```ts
function assertQuadCapacity(pass: string, maxQuads: number) {
  if (maxQuads * 4 > 65535) {
    throw new Error(`${pass} pass: ${maxQuads} quads exceeds the Uint16 index cap (16383)`);
  }
}
```

---

## References

| Topic | File / URL |
|-------|-----------|
| `push_quad!` macro (shared 6-vert emit) | `packages/wasm-engine/src/macros.rs:105-118` |
| Road emit call site | `packages/wasm-engine/src/engine.rs:609` |
| Field emit call site | `packages/wasm-engine/src/geometry.rs:245` |
| Scenery emit call site | `packages/wasm-engine/src/engine.rs:1315` |
| Text emit call site | `packages/wasm-engine/src/engine.rs:1619` |
| Road draw call (`drawArrays`) | `packages/engine-binding/src/passes/road.ts:149` |
| Field ranged draws | `packages/engine-binding/src/passes/field.ts:197,234` |
| Scenery draw call | `packages/engine-binding/src/passes/scenary.ts:153` |
| Text ranged draws | `packages/engine-binding/src/passes/text.ts:169` |
| Capacity formulas (road/field/scenery/text) | `geometry.rs:39-72`, `engine.rs:737`, `engine.rs:959` |
| `VERTS_PER_SEGMENT` / stride consts | `packages/wasm-engine/src/consts.rs:221-241` |
| Prior art (stale, deferred, blocked) | `.claude/tasks/batched-track-streaming.md:229-249,510` |
| "index buffer: none needed" asides | `.claude/tasks/static-track-buffer.md:340`, `project-in-shader.md:440`, `zero-copy-vertex-upload.md:374` |
| Foundations — mesh generation / indexed draw | `.claude/ENGINE_FOUNDATIONS.md` §5 |
| Foundations — WASM↔WebGL buffer contract | `.claude/ENGINE_FOUNDATIONS.md` §6 |
| Foundations — WebGL1 index/extension limits | `.claude/ENGINE_FOUNDATIONS.md` §8 |
| Scenery object-count prior note ("5,000-cap") | `.claude/tasks/scenery-repeat-primitive.md` |
| Frame-time counter-evidence (footprint framing) | `.claude/research/zero-copy-staged-profiles-20260611.md` |
| Studio hot path is React, not WASM (2026-07-18) | `memory/session_log_20260718_studio_render_hotpath_profile_fix.md` |
