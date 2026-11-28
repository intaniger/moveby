# Simplification Review — `roadside-objects` (track-C)

**Date** 2026-06-17 · **Subject** the `roadside-objects` ST3–ST5 implementation (Rust emit + zero-copy
seam + types, the `webgl.ts` scenery pass, `scenery_test.rs`, the `page.tsx` wiring) · **Goal** simplify
as much as possible without losing correctness or a deliberate project idiom.

**Method** track-C code-review workflow (`wf_5c7ca6ab-bd2`, 18 agents): 7 simplification lenses →
adversarial per-candidate verify (net-simpler? correct? idiom-safe? — default reject) → ranked synthesis.
**Lenses clean (0 candidates):** `emit-geometry`, `validation-uv` (probed, already minimal).
**Counts:** 10 candidates · **5 keep · 5 judgment-call · 0 reject.**

> Calibration enforced (NOT simplified away): no-library, the zero-copy seam, the `tests/`-pub seams, the
> ÷scale UV, the fail-loud `code()` enums, the EARNED cz-sort, determinism, the field↔scenery twin symmetry.

---

## Executive summary

The `roadside-objects` implementation is **not near-minimal — but it is not sloppy either**. There are
real, low-risk DRY wins (zero rejected candidates), and every remaining tradeoff is a deliberate
field↔scenery *twin-symmetry* call, not a defect. The highest-leverage clean wins are the two TypeScript
binder/draw-count cleanups in the render passes (`tsrp-1`, `tsrp-2`) and the page-wiring DRY (`wiring-1`),
which together remove ~30 lines and one real drift hazard with no idiom cost. The single best
*hazard*-removal — outranking its line count — is the test-fixture const (`tests-2`), which kills a silent
fixture↔pin copy-coupling in the emit-pin test. Everything heavier (the four `dry-*` / `tests-1`
extractions) is a genuine simplification that crosses the explicitly-named field/scenery twin boundary, so
each is handed to Tiger.

A through-line ties several entries together: **`lib.rs:49` deliberately keeps `FIELD_FLOATS_PER_VERTEX`
and `SCENERY_FLOATS_PER_VERTEX` as separate constants "so a future change to one stride cannot silently
shift the other."** That one fact is why `tsrp-2` (stays function-local, respects the twins) is a clean
keep, while `dry-2`'s stride-collapse (asserts field≡scenery in one place) is a judgment-call — same
principle, opposite verdicts, right reason.

---

## Recommended simplifications (keep)

Ranked by leverage ÷ risk, weighting hazard-removal above raw line count.

### 1. `tsrp-1` — Hoist the 1-float attribute binder into one module helper
**Location:** `webgl.ts` — `render()` / `renderField()` / `renderScenery()` bind closures (scenery block ~699–710).

**Current → proposed:** Each of the three passes re-declares a byte-identical `bind(loc, fieldIndex)` closure (`if (loc<0) return; enableVertexAttribArray; vertexAttribPointer(loc,1,FLOAT,false,STRIDE,fieldIndex*4)`) plus its own `const FLOAT=4`. → One module-level `function bindFloatAttr(gl, loc, stride, fieldIndex)` next to the existing `compileShader`/`createProgram` helpers; each pass calls it five times with its own `STRIDE`.

**Removes:** ~20 lines net and one repeated concept (the attribute-pointer prelude) named once instead of thrice. This is book Principle 8 (DRY), which the calibration endorses.

**Risk:** low — *but carries an out-of-scope blast radius:* a one-caller DRY helper is pointless, so this necessarily edits the already-shipped road `render()` and `renderField()`, beyond this session's scenery diff. Mechanically trivial; a **scope-consent item** for Tiger given the review's "simplify roadside-objects" framing. Idiom #8 is *preserved* (all three passes call one helper — symmetry maintained, not collapsed): this hoists a primitive shared by all three passes including road, not the divergent emit geometry.

**Diff sketch:**
```ts
/** Bind a single 1-float vertex attribute. Skips locations the GLSL compiler optimised away (-1). */
function bindFloatAttr(gl: WebGLRenderingContext, loc: number, stride: number, fieldIndex: number): void {
  if (loc < 0) return;
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(loc, 1, gl.FLOAT, false, stride, fieldIndex * 4); // *4 = f32 size
}
// renderScenery(): STRIDE = 5*4; bindFloatAttr(gl, this.sceneryLoc.a_ndcX, STRIDE, 0) … a_vScaled …4
```
Preserve the `loc<0` guard and the `*4` byte offset verbatim; keep a one-line comment on the helper so the `*4` provenance is not lost.

> **Note — interaction with `dry-2`:** these are the *same* duplication at two altitudes. `tsrp-1` extracts the per-attribute primitive (clean, symmetry-preserving). `dry-2` (below, a judgment-call) collapses the *whole 5-call sequence* for field+scenery only. If `tsrp-1` lands first, `dry-2`'s marginal saving shrinks well below its standalone ~14 lines — see `dry-2`.

### 2. `tsrp-2` — Name the floats-per-vertex in the draw-count divisor
**Location:** `webgl.ts::renderScenery` — `gl.drawArrays(gl.TRIANGLES, 0, view.length / 5)` (~line 720).

**Current → proposed:** A bare `5` divisor at the draw call (the local `STRIDE = 5*FLOAT` is a *byte* stride, unusable for the float-count divide), while the road `render()` already names `FLOATS_PER_VERTEX = 5` and divides by it. → Function-local `const SCENERY_FLOATS_PER_VERTEX = 5`; `STRIDE = SCENERY_FLOATS_PER_VERTEX * FLOAT`; `view.length / SCENERY_FLOATS_PER_VERTEX`.

**Removes:** Two unexplained bare `5`s collapsed to one named source-of-truth; aligns the scenery pass with `render()`'s naming for line-by-line tracing (Core Principle 2).

**Risk:** low. Keep the const **function-local, not a module export** — a module-level constant would over-reach and erode the file-local field/scenery symmetry; function-local mirrors `render()`. This respects the `lib.rs:49` separate-twins design (see through-line above).

**Diff sketch:**
```ts
const FLOAT = 4;
const SCENERY_FLOATS_PER_VERTEX = 5; // [ndc_x, ndc_y, scale, uScaled, vScaled]
const STRIDE = SCENERY_FLOATS_PER_VERTEX * FLOAT; // 20 bytes
…
gl.drawArrays(gl.TRIANGLES, 0, view.length / SCENERY_FLOATS_PER_VERTEX);
```
Optional follow-up for full symmetry (out of scope; hand to Tiger): give `renderField()` the same local const.

### 3. `wiring-1` — DRY the two texture-loader blocks into one in-effect helper
**Location:** `apps/web/app/page.tsx` — the two `fetch→createImageBitmap→set` blocks (~lines 104–135).

**Current → proposed:** Two structurally-identical 5-step pipelines differ only in (url, error-label, apply-step); the `{premultiplyAlpha:'none', colorSpaceConversion:'none'}` options and the `cancelled`-guard + `.catch` are duplicated verbatim and can silently drift. → One in-effect `loadTextureInto(url, label, apply)` closing over `cancelled` and `renderer`; the `apply` closure absorbs the genuine signature mismatch (`setFieldTexture(0, b)` vs `setSceneryAtlas(b)`).

**Removes:** ~16 lines of boilerplate → a ~6-line helper + 2 call lines; removes the real drift hazard between two copies of the guard+catch.

**Risk:** low — **conditional on one safeguard.** `premultiplyAlpha:'none'` is load-bearing *asymmetrically*: nearly inert for opaque grass, but required for the scenery atlas's straight-alpha OVER composite (`renderScenery` uses `blendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)`; premultiplied would darken the anti-aliased fringe). The merge collapses that option to a single site, so the helper note **must name the blend constraint specifically** (`premultiplyAlpha:'none' ⇒ straight alpha for the SRC_ALPHA/ONE_MINUS_SRC_ALPHA consumer`), not a generic "why none." With that note, this is textbook DRY.

**Diff sketch:**
```ts
let cancelled = false;
// One texture-loader pipeline. 'none' upload is LOAD-BEARING: premultiplyAlpha:'none' keeps STRAIGHT
// alpha, required by the scenery blend pass (blendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA) — premultiplied
// would darken the anti-aliased atlas fringe). `cancelled` guards a StrictMode unmount-after-resolve.
const loadTextureInto = (url: string, label: string, apply: (b: ImageBitmap) => void) =>
  fetch(url).then((r) => r.blob())
    .then((blob) => createImageBitmap(blob, { premultiplyAlpha: "none", colorSpaceConversion: "none" }))
    .then((bitmap) => { if (!cancelled) apply(bitmap); })
    .catch((err) => console.error(label, err));
loadTextureInto("/grass-texture.webp", "Failed to load field texture:", (b) => renderer.setFieldTexture(0, b));
loadTextureInto("/objects-sprite.webp", "Failed to load scenery atlas:", (b) => renderer.setSceneryAtlas(b));
```

### 4. `tests-2` — Name the shared mock atlas once instead of five times
**Location:** `tests/scenery_test.rs` — the `2×2 / 64²` `AtlasGrid` literal at lines 21, 63, 94, 269, 333.

**Current → proposed:** `AtlasGrid { cols:2, rows:2, px_width:64, px_height:64 }` is hand-written verbatim at five sites. → One `const MOCK_ATLAS: AtlasGrid = …` (primitives → const-constructible) referenced at all five.

**Removes (hazard, not just lines):** Four re-spellings collapse to one — **and it kills a real latent coupling bug.** The emit-pin test (28–74) builds its engine from `one_object_scenery(...)` (atlas = line 21) but computes its *expected* UV at line 63 from a *separate* inline literal. The assertion passes only because the two literals happen to be byte-identical; if line 21's atlas ever changed (e.g. `cols:4`), the engine would emit cell-1 UVs for the new grid while line 63 still expects the old grid → the pin silently diverges from the fixture it is supposed to pin. Sharing one const makes line 63 derive-from-source.

**Risk:** low — pure test-only refactor; coverage is *strengthened*. Matches the file's own `const STRIDE`/`const POLYLINE` convention.

**Diff sketch:**
```rust
// The mock atlas the scenery fixtures share: a 2×2 / 64² sheet ⇒ 32-texel cells.
const MOCK_ATLAS: AtlasGrid = AtlasGrid { cols: 2, rows: 2, px_width: 64, px_height: 64 };
// line 21 / 94 / 333: atlas: MOCK_ATLAS,
// line 63:  grid_cell_uv(1, &MOCK_ATLAS)   ← now the SAME atlas the fixture emitted from
// line 269: let atlas = MOCK_ATLAS;        ← keep the binding (reused at line 296)
```

### 5. `wiring-2` — Collapse the 5×-duplicated tree comment fragment
**Location:** `apps/web/app/page.tsx` — scenery config `objects[]` comments (lines 75–81).

**Current → proposed:** Lines 75–79 repeat the identical truncated fragment `// trees line the shoulder, alternating sides (lateral > 4 m` verbatim; the sentence's real continuation dangles on lines 80–81 (`road half-width ⇒ … occludes them via the field's ground (ST4)`) trailing *different* objects. → Hoist the whole sentence into one block comment above the `s=60` cluster; leave the object lines uncommented (placement values untouched).

**Removes:** Four duplicate comment lines and the noise of a sentence fractured across trailing comments. No idiom touched, no gate, no coverage.

**Risk:** low (cosmetic). Ranked last among keeps: no hazard, lowest leverage.

**Diff sketch:**
```ts
// Trees line the shoulder, alternating sides (lateral > 4 m road half-width ⇒
// they sit on the grass field, so a crest occludes them via the field's ground (ST4)).
{ s: 60, lateral: -8, sprite: 0 },
{ s: 61, lateral: -8, sprite: 0 }, // …62,63,64 unchanged
{ s: 100, lateral: 8, sprite: 8 },
{ s: 150, lateral: -8, sprite: 0 },
```
(Lighter alternative if Tiger wants minimal churn: delete only the 4 verbatim dupes on 76–79, leaving 75/80/81 — but the sentence's continuation then still dangles. The hoist is preferred.)

---

## Judgment calls (Tiger decides)

Each is a genuine simplification whose only cost is crossing the deliberate field↔scenery twin boundary or trading line-by-line traceability for concision. Presented neutrally.

### `dry-1` — One shared vertex-shader source for the field + scenery programs
**Location:** `webgl.ts` — `FIELD_VERTEX_SHADER_SRC` (116–143) + `SCENERY_VERTEX_SHADER_SRC` (171–198).

The two GLSL bodies are **character-for-character identical** (verified comment-stripped): same five attributes, same `u_scaleNear`/`u_scaleFar`, same `depthNdc()`, same `w=1` `main()`. They diverge only in doc comments. Each is referenced once at its `createProgram` call (377 / 416), each paired with its own *distinct* fragment shader (`u_field` vs `u_atlas`). Merging into one `UV_VERTEX_SHADER_SRC` deletes ~28 lines and one hand-synced shader; each program still links independently, so determinism and the two GL programs are untouched. It even *improves* the `depthNdc`↔Rust sync surface (3 hand-kept copies → 2).

**The trade:** this touches the explicitly-named field↔scenery parallelism. The code itself documents the identity on purpose (line 165 "Same vertex layout as the field", line 185 "IDENTICAL to the road/field depthNdc") — so the open question is *intent*: did Tiger author each program as a self-contained `{vertex, fragment}` unit so they can diverge cleanly later, or is it incidental copy-paste? **Two adjuncts are mandatory if accepted:** (a) a "EDITS HERE AFFECT BOTH" warning on the shared const; (b) *relocate* (don't drop) the per-pass attribute semantics that genuinely differ in meaning — `a_uScaled` is `(lateral/FIELD_TILE_M)·scale` for the field but `atlas u · scale` for scenery — onto the two fragment shaders or the Rust emit sites.

### `dry-2` — Extract the 5-float UV-layout bind helper (field + scenery only)
**Location:** `webgl.ts::renderField` (645–663) + `renderScenery` (699–710).

The two bind blocks are character-identical modulo `fieldLoc`/`sceneryLoc`. A private `bindUVLayout(loc)` running the five binds collapses them; the divergent draw loops (field buckets `field_draw_ranges()` per texture vs scenery's single blended `drawArrays`) stay separate.

**The trade (and its relationship to `tsrp-1`):** this is the *same duplication as `tsrp-1`, one altitude up.* If `tsrp-1` lands, the inner closure is already gone, so `dry-2`'s marginal saving is **much smaller than its standalone ~14 lines** — it then only removes the second copy of the five-call *sequence*. Conversely, if Tiger takes `dry-2`, `tsrp-1`'s helper would have *only road as a caller* (its own verdict notes a one-caller DRY helper is pointless) — **so the road pass is the deciding factor in this fork.** Separately, `dry-2`'s shared `STRIDE = 5*FLOAT` asserts field-stride ≡ scenery-stride in one TS place — exactly what `lib.rs:49` refuses to do on the Rust side ("so a future change to one stride cannot silently shift the other"). Tiger can decline, or have the helper take `stride`/the index list as a parameter (idiom #8's closure-by-difference) to keep the two passes able to diverge.

### `dry-3` — A `setupTexturedPass` helper for the two construction-time program/store blocks
**Location:** `webgl.ts` — constructor field block (374–407) + scenery block (413–447).

The two `if (engine.max_*_draw_bytes() > 0)` blocks are near-twins: `createProgram`, the identical 5-attribute lookup, `useProgram`, two depth uniforms from the shared `bounds`, sampler→unit 0, `createBuffer`+`bindBuffer`+`bufferData(maxBytes, DYNAMIC_DRAW)`. They differ only in (vertex+fragment shader, sampler name, byte getter, destination fields). The road block (359–368) is correctly excluded (no program, no sampler). Extracting one helper removes ~36 lines and one concept; the divergent draw loops are left intact.

**Corrected signature (one flaw in the candidate):** the proposal omitted the vertex shader, presupposing `dry-1` had landed — it would not compile against today's tree. Thread `vs` as a parameter so `dry-3` **stands alone today**; if `dry-1` also lands, both `vs` args collapse to one constant. **Sequencing note for batching:** `dry-3` is independent of `dry-1` with this fix, but they compose — order/batch accordingly.

**The trade:** medium-risk because the discipline is to extract *only* the setup and never let it creep into folding the divergent draw loops. It crosses the named twin boundary — Tiger's to bless.

### `tests-1` — Hoist the two crest-occlusion proofs into one parameterized helper
**Location:** `tests/scenery_test.rs` — `behind_crest_billboard_…` (124–183) + `overhead_sign_behind_crest_…` (364–423).

Both tests spell out the same ~50-line skeleton (analytic `road_y`, `center`/`cam`, base/top `project`, the `while s<20` occluder search, the `while s<=60` horizon sweep, the four asserts). The only genuine differences are three scenario params: crest slope (0.2 vs 0.5), base lift (0.0 vs `OVERHEAD_CLEARANCE_M`), billboard height (9.0 vs 8.0) — verified arithmetically faithful (peak = slope·20, so no 4th param). A `fn assert_base_occluded_and_top_peeks(slope, base_lift, height)` collapses the body; **both `#[test]` fns stay** (named, individually runnable, each keeping its scenario doc-comment). The suite already uses this idiom (`one_object_scenery`).

**The trade:** a failing assert now panics inside the helper, costing the Core-Principle-2 "trace which scenario fired" step — *fully neutralizable with `#[track_caller]`* so the panic reports the call site. Minor narrative loss when the two `.expect`/assert strings unify. With `#[track_caller]` + Tiger accepting the string unification, this is effectively a clean keep — but the traceability axis is one Tiger personally vetoes on, so it is his call.

### `api-1` — Collapse the `Option<Result>` scenery rebind into `.map(…).transpose()?`
**Location:** `packages/wasm-engine/src/lib.rs::from_parts` (~1034–1037).

The 4-line `match scenery { Some(s) => Some(validate_scenery(…)?), None => None }` exists solely to thread `?` through the Option. → `scenery.map(|s| validate_scenery(s, track_length).map_err(|e| JsError::new(e.code()))).transpose()?` — the textbook `Option<Result>→Result<Option>` collapse, behaviorally byte-identical (validate-before-construct ordering, fail-loud `?`, and the `code()` error mapping all preserved). Removes 3 lines and the explicit two-arm concept.

**The trade — purely traceability-vs-concision:** `.transpose()` is a denser combinator with **zero precedent in the crate** (`grep -c transpose lib.rs` = 0), on a project whose #1 commit gate is line-by-line traceability. No correctness, determinism, zero-copy, or idiom dimension is at stake — if the explicit arms read more clearly to Tiger, keeping the match is equally valid. Nothing forces the change.

---

## Considered and rejected

No candidate was rejected outright — every one describes the tree accurately and is a genuine, correctness-preserving simplification. The table records the areas confirmed *clean / minimal* (probed, nothing to remove) and the sub-options declined within accepted candidates.

| Candidate / area probed | Disposition · why |
|---|---|
| Road `render()` `bindAttr` (a_sScaled/a_offset layout) | **Left as-is** — genuinely different layout (indices 2/3); merging into `bindUVLayout` would be the over-reach idiom #8 forbids. Correctly excluded by `dry-2`/`dry-3`. |
| Road constructor block (359–368) | **Left as-is** — not a twin: no program compile, no sampler. Correctly excluded by `dry-3`. |
| `tsrp-2` module-level shared stride constant | **Sub-option rejected** — a module export over-reaches and erodes file-local twin symmetry; function-local matches `render()`. Kept function-local. |
| `tests-2` `fn mock_atlas()` over `const` | **Sub-option declined** — `AtlasGrid` is const-constructible (all primitives); the fn fallback is unnecessary. |
| Object **placement values** (`s`/`lateral`/`sprite`/`elevationM`) in page.tsx | **Untouched** — calibrated tunable content, not simplifiable code. |
| Rust emit geometry (ground trapezoid + λ-clip + buckets vs billboard + cz-sort + atlas) | **Untouched** — the genuinely-different shapes idiom #8 protects; no merge proposed. |
| `wiring-2` delete-only-dupes variant | **Lighter alt noted, not preferred** — leaves the sentence continuation dangling on s=100/s=150; the block-comment hoist is cleaner. |
