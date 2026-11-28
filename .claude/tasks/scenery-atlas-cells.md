# Task: Scenery Atlas — Multi-Cell Sprites & Unified Atlas (drop the field's texture-file registry)

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). Row added there for this RFC. -->

## Summary

> Two atlas changes, one theme — **a sprite is a region of cells, not a single cell**:
> **(1) Multi-cell sprites** — a scenery sprite (and a field ground texture) may span a **rectangular
> block of atlas cells** (`cellSpan: [cols, rows]`, default `[1, 1]` = today, byte-identical), so a
> fine grid can hold a small cone in one cell *and* a tall tree / wide gantry / detailed ground tile in
> a `2×2`/`2×4` block — without bloating every cell or a non-uniform grid. **(2) Drop the field's
> multiple-texture-files requirement** — the field's per-`texture_id` registry of separate POT `REPEAT`
> tiles becomes an **optional** alternative to sourcing ground from a **cell of the one shared atlas**
> (tiled by shader `fract()`), so multiple ground types no longer *require* multiple files. **Output is
> this RFC + additive contract amendments only — no engine code.** The amendments are additive: objects
> → `engine-scenery-objects.v1` `1.2.0-draft` (multi-cell, `[1,1]` baseline byte-identical); field →
> `engine-scenery-field.v1` `1.1.0-draft` (atlas-cell mode *beside* `texture_id`, the shipped REPEAT-tile
> path unchanged). **The whole field half hinges on one visual call (OQ1, Tiger's):** an atlas sub-rect
> **cannot hardware-`REPEAT`** in WebGL-1, so ground-in-an-atlas tiles by `fract()`, which forces
> **NEAREST / no-mips** — trading away the field's shipped far-ground mip anti-shimmer. If that shimmer
> is acceptable, the field+objects collapse onto **one atlas, one sampler, one bind** (the full
> unification); if not, the directive applies to **objects only** and the field keeps its REPEAT tiles.

---

## Status — IMPLEMENTED (T7), 2026-07-05

**T3 accepted + T4 begin under executive order + T5 waiver (Tiger, 2026-07-05); K = 3 — P1/P2 engine built continuously, P3 studio field-config added 2026-07-05.** OQs resolved (via `/explain-to-me`, 2026-07-05):

- **OQ1 = (a)** — full unification: field ground samples the SHARED atlas (`fract`-tiled, NEAREST/no-mips), trading away the far-ground mip anti-shimmer. Tiger's visual call, made.
- **OQ2 = (a)** — `cellSpan: [cols, rows]` (rides the `sprite` cell as the block origin; `[1, 1]` byte-identical).
- **OQ3 = remove `texture_id`** — a **committed future breaking `engine-scenery-field.v2`**; THIS RFC lands **additive** (`sprite` beside `texture_id`) to pave it. Overrides the RFC's original "keep additive forever" recommendation.

**Built (both phases gated):** P1 objects `cellSpan` + O7 (`grid_cell_uv` block generalization; `opt_u32_array` decode). P2 field atlas-cell ground (`FieldSpan.sprite`/`cell_span`; cross-member E5; split `emit_field_into` + `field_atlas_draw_ranges`; `field-atlas.frag.glsl` fract-tile; FieldPass 2nd program + shared-atlas wiring). **P3** studio field-config section (`apps/studio`): a direct FieldsPanel → `store.fieldSpans` → `adapter fields[]` (`lib/fields.ts`, the `lanes` twin); no atlas-only-`scenery` manufacture (advisor — it would validate green yet render nothing). **Gates:** engine — `cargo test` + `wasm-pack test --node` + clippy clean + `.d.ts` proven + `bun test` 119; studio P3 — `tsc` 0 errors + `bun test` 126 pass. The two contract amendments **bind here** (P1+P2 committed `d845f37`).

**Two implementation deltas for in-review ratification** — **D-P2-a:** atlas-cell ground binds the *same* `WebGLTexture` the SceneryPass owns (the OQ1=a payoff is one VRAM copy + upload, **not** one draw — the passes stay separate programs; revert target = FieldPass uploads its own NEAREST copy). **D-P2-b:** E5 also rejects a `sprite`-set field span when **no scenery atlas exists** (§5 had drafted E5 as block-fit only — a real gap).

**Debt `D` (T5-deferred comprehension, cleared before T9):** D-P1 (`grid_cell_uv(5, [2,2])` on a 4×4/256px grid — why texel 128 is deliberately NOT one of the 4 returned UV values), D-P2-c (why atlas-cell spans emit byte-identical stride-5 verts to file spans). → in-review (T8).

_Below this line: the original plan prose (OQ reasoning + phases), retained as the design rationale._

---

## Context

Today the engine has **two separate texture worlds**, verified against the contracts at HEAD:

- **Objects** (`engine-scenery-objects.v1` `1.1.0-draft`): **one** JS-owned grid atlas; a `Sprite` is a
  **single cell** (`sprite: u16` = one cell index, §4), its UV the cell's ½-texel-inset rect; `NEAREST`
  + `CLAMP_TO_EDGE` + **no mips** (NPOT-legal), alpha-blended. One bind, one draw.
- **Field** (`engine-scenery-field.v1` `1.0.0-draft`): **multiple separate texture files** — a registry
  `id → WebGLTexture`, each a **POT `REPEAT` tile**, addressed per-span by `texture_id` (grass=0,
  dirt=1, paddy=2). One bind + `drawArrays` **per in-view ground texture**. Mipmapped
  (`LINEAR_MIPMAP_LINEAR`) for far-ground anti-shimmer.

The field contract already names *why* it uses separate files (§4): **"an atlas can't help: WebGL 1 wrap
modes apply to the whole texture, so a sub-rect cannot `REPEAT` … and `fract()`-faking tears at the mip
seams we adopt."** That sentence is the whole crux of this RFC — it is true, and it is the cost of
unification, so the RFC is built around confronting it rather than around it.

Two limits motivate the change:
1. **A uniform grid wastes or starves.** Object sprites differ wildly in needed resolution (a cone vs a
   tall tree vs a road-spanning gantry). A fine grid starves the big ones; a coarse grid wastes texels on
   the small ones. **Multi-cell** lets one fine grid serve both — a big sprite claims a block.
2. **"Multiple ground types ⇒ multiple files" is a registry the scene can't escape.** A scene with grass
   + dirt + paddy binds three textures and issues three field draws (§4). If ground lived in the shared
   atlas as cells, the whole scene (ground + sprites) could be **one bind, one-or-two draws** (Foundations
   §10: primitives, not binds, are the cost knob) — *if* the tiling problem above can be solved.

This RFC is the **plan + the contract amendments**; per the directive it ships **no engine code** (the
Implementation Plan is the build order for after `accepted`). The amendment precedent is
`lane-divider-type.md` → `engine-lanes.v1` `1.1.0-draft` and `scenery-object-rotation.md` →
`engine-scenery-objects.v1` `1.1.0-draft`: a new RFC amends an existing (approved/in-review) contract
**additively in place**, binding at the new RFC's T3.

---

## Decision

**(1) Multi-cell sprites — additive, both atlases.** A `Sprite` gains an optional **`cellSpan: [cols,
rows]`** (default `[1, 1]`). The sprite occupies the rectangular block of cells starting at its `sprite`
cell index and spanning `cellSpan`; its UV is the **block's outer rect**, ½-texel inset **on the outer
edges only** (interior cell boundaries are *not* inset — the image is continuous across them). `[1, 1]`
collapses to today's single-cell UV **byte-for-byte**. Amends `engine-scenery-objects.v1` → `1.2.0-draft`.

**(2) Field atlas-cell ground — additive, gated on OQ1.** A field span gains an **optional** way to
source its ground from a **cell (or multi-cell block) of the shared atlas** instead of a registered
`REPEAT`-tile file, tiled by **shader `fract()`** into the (inset) sub-rect. This is added **beside**
`texture_id` — a `texture_id` span is **unchanged, byte-identical** (mipmapped REPEAT tile). So multiple
ground types **no longer require multiple files**; the registry becomes one *option*, not the only way.
Amends `engine-scenery-field.v1` → `1.1.0-draft`. **Whether the *recommended* scene drops the files —
collapsing field+objects onto one atlas / one sampler / one bind — hinges on OQ1**, the single visual
call: an atlas sub-rect cannot hardware-`REPEAT`, so atlas-cell ground is **NEAREST / no-mips**, trading
away the field's shipped far-ground mip anti-shimmer. If acceptable → full unification; if not → the
field keeps REPEAT tiles and **(2) applies to objects only** (which already are one atlas).

**Output = this RFC + the two additive contract amendments. No engine code** (the directive's "drop a
code"); the build is post-`accepted`.

---

## Architecture / Design

### 1. Multi-cell UV — the block's outer rect, outer edges inset only

A `Sprite` is `{ sprite, worldSize, cellSpan: [sc, sr] }` (`cellSpan` default `[1, 1]`). The block's
top-left cell is `(col0, row0) = (sprite % cols, sprite / cols)`; it covers `[col0, col0+sc) × [row0,
row0+sr)`. The UV is the **outer rectangle** of that block, inset half a texel **only at the four outer
edges** — never at the interior cell joins the sprite spans:

```
   cols=4, rows=4 atlas; a 2×2 sprite at sprite index 5 = (col0,row0)=(1,1), cellSpan=[2,2]:

        col 0     1     2     3                  u0 = (col0·cellPx + ½)/pxW   ← OUTER edge, inset
       ┌─────┬─────┬─────┬─────┐                 u1 = ((col0+sc)·cellPx − ½)/pxW ← OUTER edge, inset
   row0│     │     │     │     │                 (v0,v1 analogous from row0, sr, pxH)
       ├─────┼━━━━━┿━━━━━┿─────┤  ← u0/v0 (inset)
      1│     ┃ 5   ╎ 6   ┃     │                 the INTERIOR join (the ╎ between cells 5|6 and
       ├─────╂╴╴╴╴╴┼╴╴╴╴╴┨─────┤                 9|10, and the ··· between 5|9) is NOT inset —
      2│     ┃ 9   ╎10   ┃     │                 the texels flow continuously across it. Insetting
       ├─────┸━━━━━┿━━━━━┹─────┤  ← u1/v1 (inset) it would stripe a seam into the middle of the sprite.
      3│     │     │     │     │
       └─────┴─────┴─────┴─────┘
```

So the only change to the UV formula (contract §4) is generalizing the single-cell `(col+1)` to
`(col0 + sc)` / `(row0 + sr)`; with `sc = sr = 1` it is **literally today's expression** ⇒ byte-identical
(guarantee). Validation adds one rule (**O7**): the block must fit the grid (`col0 + sc ≤ cols`,
`row0 + sr ≤ rows`, `sc, sr ≥ 1`). `worldSize` is still the per-sprite semantic metres (now naturally
larger for a multi-cell sprite). The emit is otherwise untouched — a multi-cell sprite is **one quad**
with a bigger UV rect (no extra verts, no extra draw).

> **Why this is the whole multi-cell change.** The atlas, the sampler, the blend, the projection, the
> `÷scale` perspective-UV — all unchanged. A sprite spanning a block is "the same quad, sampling a wider
> region of the same texture." This is the cheapest possible realization (Core Principle 1).

### 2. The field crux — an atlas sub-rect cannot hardware-`REPEAT`

The field tiles ground by feeding the fragment a **large world-tile UV** — `(lateral/FIELD_TILE_M,
surface_s/FIELD_TILE_M)` (contract Appendix A) — and letting `gl.REPEAT` wrap it over `[0,1]`. `REPEAT`
wraps the **whole texture**; there is no per-sub-rect repeat in WebGL-1. To tile a *cell* of an atlas,
the fragment must **`fract()`-fake** it:

```glsl
   // field ground from an atlas cell sub-rect [u0,u1]×[v0,v1] (½-texel inset), tiled in-shader:
   vec2 worldUV = v_uvScaled / v_scale;                  // ÷scale: the perspective-correct world-tile coord (unchanged)
   vec2 cellUV  = mix(vec2(u0,v0), vec2(u1,v1), fract(worldUV));   // tile WITHIN the cell, not the whole texture
   gl_FragColor = vec4(texture2D(u_atlas, cellUV).rgb, 1.0);
```

This **works** — but only cleanly under **NEAREST / no-mips**. With `LINEAR_MIPMAP_LINEAR` (what the
field ships), at a tile seam `fract` jumps `1 → 0`; the GPU's `dFdx`/`dFdy` across that jump is enormous,
selecting a **coarse mip** that samples a blurry/neighbour texel — the **seam tear** the field §4 warns
about (Foundations §12: mip-level selection is a 2×2-quad finite difference). `NEAREST` has no LOD
selection, so no tear — just a crisp tile edge (correct).

### 3. The forced consequence — one shared atlas means one sampler

WebGL-1 has **no sampler objects**: filtering / wrap / mip state is **per-`WebGLTexture`**. So the moment
field ground and object sprites share **one** atlas texture, they share **one** sampler. Objects need
`NEAREST` / `CLAMP_TO_EDGE` / no-mips (their alpha cutout, §8 of the objects contract). The field, on the
shared atlas, must adopt the **same** — i.e. **give up `LINEAR_MIPMAP` far-ground anti-shimmer**. There
is no "field mips + object crisp" on one texture. This is the unavoidable cost of "one shared atlas," and
it is **OQ1** — a visual judgment only Tiger can make (does far-ground `NEAREST` shimmer read as
acceptable retro pixelation, or as a regression?).

```
   FULL UNIFICATION (OQ1 = accept shimmer)          DIRECTIVE = OBJECTS ONLY (OQ1 = keep field mips)

   one atlas, one sampler (NEAREST/CLAMP/no-mips)    objects: one atlas, multi-cell (this RFC)
     ├─ object sprite cells  (sample direct)         field:   keeps its REPEAT-tile files + mips
     ├─ multi-cell sprite blocks                              (UNCHANGED — no atlas-cell ground)
     └─ ground cells (fract-tiled sub-rect)          ⇒ "drop multiple texture FILES" is realized
   ⇒ field+objects = ONE bind, drop the registry        for SPRITES; ground stays multi-file
```

### 4. Additive, so the contract is correct under any OQ1 branch (the hedge)

The field amendment **adds** atlas-cell ground as an *optional* source **beside** `texture_id`; it does
**not** remove the registry. A `texture_id` span stays a mipmapped `REPEAT`-tile bind, **byte-identical**
to today (the field already binds per-source and buckets — mixing a `texture_id` span and an atlas-cell
span in one scene is just two binds, which the field's draw-bucket loop already does). So:

- **"Drop the multiple-files *requirement*"** is satisfied *by construction* — multiple ground types can
  now live as cells of one atlas, so files are no longer *required*. The capability to use files remains
  (additive), the *requirement* is gone.
- The RFC is **correct under any OQ1 branch** (OQ1): (a) atlas-cell ground **binds as the default**,
  registry falls away; (b′) it **binds as a non-default capability**, mipmapped files stay the default;
  (b) the field amendment **reverts entirely** (objects → `1.2.0` only) — no orphaned, unbuilt mode left
  in the contract. Nothing shipped regresses silently in any branch. *(Objects multi-cell lands in all
  three — it is OQ1-independent.)*

### 5. The unification payoff (only under OQ1 = a)

One atlas holding ground cells + object sprite cells ⇒ the whole scene is **one texture bind**. The field
pass and the object pass both sample it; ground tiles via `fract`, sprites sample direct, multi-cell
sprites sample a block. Draw-call count drops toward one-per-blend-state (Foundations §10). The
per-`texture_id` registry, the multi-file fetch/upload, and the build-time POT-resize discipline for N
ground files all **dissolve** into one sheet. This is the prize the directive is reaching for; OQ1 is the
gate.

---

## Implementation Plan

**K = 3.** P1 (objects multi-cell) + P2 (field atlas-cell ground, OQ1=(a)) are the engine build; **P3**
(studio field-config section, `apps/studio`) was added **2026-07-05** on Tiger's request — the direct
FieldsPanel that surfaces field spans incl. the atlas-cell ground. (The original "no code now" directive was
superseded by the executive-order build.)

### Phase 1 — Multi-cell sprites (objects atlas) · always

1. `engine-scenery-objects` `Sprite` gains `cellSpan: [u32; 2]` (default `[1, 1]`); decode via the
   `opt_*`-with-default precedent (a `[u32;2]` default `[1,1]` — the `dividerColor` `opt_f32_array` twin).
2. Generalize the grid→UV compute to the **block outer rect**, ½-texel inset **outer edges only** (§1);
   `[1,1]` is byte-identical to today's single-cell rect.
3. Validation **O7**: `col0 + cellSpan[0] ≤ cols ∧ row0 + cellSpan[1] ≤ rows ∧ cellSpan ≥ [1,1]`.
4. **Test gate (objective):** `cargo test` —
   (a) `cellspan_1x1_is_byte_identical_to_single_cell_uv` (the baseline);
   (b) `multicell_uv_insets_only_outer_edges` (a 2×2 block's interior join is **not** inset — assert the
   inner UV is the exact cell boundary, the outer four are inset ½ texel);
   (c) O7 fail-loud (a block overflowing the grid throws).
5. **Comprehension gate:** AI asks one unpredictable ≤3-line question; Tiger answers to reach `verified:1`.

### Phase 2 — Field atlas-cell ground mode · conditional on OQ1 (= accept NEAREST/no-mips)

1. `engine-scenery-field` field span gains an optional atlas-cell ground source (a `sprite` cell index +
   `cellSpan`, the objects twin) **beside** `texture_id`; a `texture_id` span is unchanged.
2. The field fragment gains the `fract()`-tile-into-sub-rect path (§2) for atlas-cell spans; `texture_id`
   spans keep the straight `÷scale` REPEAT sample. Branchless per the GLSL rule (Foundations §7) — the
   two paths are separate spans/draws, not an in-shader `if`.
3. Sampler: atlas-cell ground binds the shared `NEAREST`/`CLAMP`/no-mips atlas (§3).
4. **Test gate (objective):** `cargo test` + a GL-spy —
   (a) `texture_id_span_is_byte_identical` (the shipped path untouched);
   (b) the atlas-cell UV tiles within the inset sub-rect (the `fract` math mirror — a Rust unit on the
   fragment formula, the `Double`-stripe precedent);
   (c) a GL-spy that an atlas-cell ground span binds the shared atlas with `NEAREST`/no-mips.
5. **Comprehension gate:** AI asks one unpredictable ≤3-line question; Tiger answers → `verified:2` →
   `finish` (T7). *(If OQ1 = keep field mips, Phase 2 is dropped, K = 1.)*

### Phase 3 — Studio field-configuration section (`apps/studio`) · added 2026-07-05 (Tiger's request)

A direct **FieldsPanel** (mirroring `LanesPanel`) that authors engine `FieldSpan`s — the studio-side surface
for the P2 field capability. Chosen over `roadforge-segments`' terrain-range model (Tiger, `/explain-to-me`
fork). `roadside-field` is `approved`/frozen, so this lands here (the live field RFC that added atlas-cell ground).

1. `lib/fields.ts` — `FieldSpanObject` (author + `id`) + `FieldSpanOut` (= contract `FieldSpan`) +
   `buildFieldSpans` (strip `id`; mode `textureId` XOR `sprite`+`cellSpan`; `width null → Infinity`; `end null`
   = to-track-end). The `LaneSpanObject` / `buildLaneSpans` twin.
2. `store.ts` — `fieldSpans` + add/update/remove/select, threaded through `partialize` / `equality` /
   `loadProject` (undo-tracked, the lane twin).
3. `adapter.ts` — `EngineConfig.fields`; a 5th `roadProjectToEngineConfig` param (defaulted ⇒ existing callers
   green). **Does NOT manufacture an atlas-only `scenery`** to dodge E5: the shared atlas wires to the FieldPass
   only via a SceneryPass (≥ 1 sprite object), so a fabricated scenery would validate green yet render nothing
   (advisor #1). The panel hints the ≥1-object need; the engine's E5 surfaces loudly otherwise.
4. `FieldsPanel.tsx` (start / end|auto / side / width|auto / mode: file→`textureId` · atlas-cell→`sprite`+
   `cellSpan`) + list; mounted in `page.tsx`; `project.ts` + Export/Import carry `fieldSpans` (additive,
   absent ⇒ `[]`).
5. **Test gate (objective):** `tsc --noEmit` clean + `bun test` — `fields.test.mts` (`buildFieldSpans` file /
   atlas-cell / width→Infinity / adapter-thread / no-manufacture-scenery) + the full studio suite (no
   regression). **DONE 2026-07-05: tsc 0 errors + bun 126 pass / 0 fail.**
6. **Comprehension gate (T5-deferred → `D`):** AI poses the ≤3-line Q, books it into `D` (cleared at in-review).

---

## Requirements

### Functional

- [ ] A sprite may span a `cellSpan` block of cells; UV = the block's outer rect, inset outer edges only.
- [ ] `cellSpan` default `[1, 1]` ⇒ today's single-cell sprite, **byte-identical**.
- [ ] O7 rejects a block that overflows the grid, fail-loud at `new Engine`.
- [ ] A field span may **optionally** source ground from a shared-atlas cell/block (fract-tiled), **beside**
      the unchanged `texture_id` file path — so multiple ground types no longer *require* multiple files.
- [ ] Under OQ1 = accept-shimmer, the recommended scene puts ground + sprites in one atlas (one bind).

### Non-functional

- [ ] **Additive / byte-identical baselines** — `cellSpan [1,1]` and `texture_id` spans reproduce today
      exactly; absent scenery/fields ⇒ today's road.
- [ ] **No engine code in this deliverable** — RFC + the two contract amendments only (the directive).
- [ ] **One bind / fewer draws** under unification (Foundations §10); multi-cell adds no verts/draws.
- [ ] **No new libraries; raw WebGL** (Core Principle 1); the `fract`-tile path is GLSL ES 1.00, branchless
      (Foundations §7).
- [ ] **No shipped regression without Tiger's eyes** — the field's mip anti-shimmer is traded only if OQ1
      = accept (the menu makes "keep mips" first-class).

---

## Non-goals

- **Writing engine code** — output is the RFC + the additive amendments (the directive: "drop a code →
  output as an RFC"). The build follows `accepted`.
- **Texture arrays / `TEXTURE_2D_ARRAY`** — a clean per-layer-sampler answer to the shared-sampler
  problem, but **WebGL-2 only** (this engine is WebGL-1, Foundations §7). Reserved.
- **Per-cell rotation/flip within a multi-cell block**, non-rectangular sprite regions, runtime atlas
  repacking — v1 is an axis-aligned rectangular block of contiguous cells.
- **Removing `texture_id` / the field registry** — kept (additive); dropping it is a later breaking v2 if
  the unified scene proves it dead.
- **Keeping field mips *and* the shared atlas** — physically impossible in WebGL-1 (one sampler per
  texture, §3); the field-own-single-ground-atlas-with-manual-LOD middle path is reserved (OQ1 option c).
- **Multiple atlases / per-object `atlasId`** — still the objects contract's reserved §9 extension;
  this RFC unifies *downward* (one sheet), not toward many.

---

## Open Questions

- **OQ1 — does the field accept NEAREST / no-mips far-ground shimmer? (the one decision everything hinges
  on — Tiger's visual call).** An atlas sub-rect cannot hardware-`REPEAT` (§2), so atlas-cell ground tiles
  by `fract`, which forces `NEAREST`/no-mips (§3) — **trading away the field's shipped far-ground mip
  anti-shimmer**. It is a **three-way disposition of the field amendment** — the objects → `1.2.0`
  multi-cell change lands **regardless** (OQ1-independent); only the *field* `1.1.0` amendment's fate
  hinges here, so name its fate per branch rather than leaving it "available regardless":
  - **(a) Accept the shimmer → field `1.1.0` binds as the recommended default; full unification.** One
    shared atlas, one sampler (NEAREST/CLAMP/no-mips), ground cells `fract`-tiled, sprites + multi-cell on
    top, one bind; the file registry falls away in the recommended scene.
  - **(b) Keep mips, field out of scope → the field `1.1.0` amendment REVERTS** (only objects → `1.2.0`
    lands); the directive applies to **objects only**. **First-class, no-regression outcome** — the shipped
    far-ground anti-shimmer is preserved, ground stays multi-file, and the field contract carries **no**
    unbuilt, un-recommended mode.
  - **(b′) Keep mips as the *default*, expose atlas-cell ground as a non-default capability → field
    `1.1.0` binds, recommendation unchanged.** A scene may opt a span into atlas-cell ground (mixing with
    `texture_id` mip-tile spans); the default stays mipmapped files — the capability ships without forcing
    the shimmer on the recommended scene.
  - **(c) [reserved] Field gets its own single ground atlas with manual-LOD / inter-cell padding** to keep
    mips while consolidating N ground files → 1 — more shader complexity (manual `textureLod`-style mip
    control isn't in GLSL ES 1.00 without `EXT_shader_texture_lod`); reserved unless (a)/(b)/(b′) all fail.

  *No pre-tilt: weigh that **ground fills the far field to the horizon** while object sprites are small and
  mostly near/mid-field — so NEAREST/no-mips aliasing **on ground** is a materially larger, noisier surface
  than the sprite shimmer the scene already tolerates, not the same order of artifact. The shipped feature
  this trades away (the field's far-ground anti-shimmer) is exactly that far-field surface — so **(b)/(b′)
  are the honest default-suspects**; (a) is a real visual judgment Tiger eyeballs, not a foregone win.*
- **OQ2 — multi-cell shape: `cellSpan: [cols, rows]` vs an explicit cell-rect `{col, row, cols, rows}`?**
  Recommend **`cellSpan`** — it rides the existing `sprite` cell-index as the block origin (additive,
  `[1,1]` byte-identical), no new origin field. Confirm.
- **OQ3 — eventually remove `texture_id`?** If OQ1 = (a) and the unified scene proves the registry dead,
  is dropping `texture_id` a future breaking `engine-scenery-field.v2`, or does it stay forever (additive)?
  Recommend **keep (additive)** until a real scene retires it — no rush, no breakage.

---

## Constraints

- **Additive amendments, byte-identical baselines** — `cellSpan [1,1]` and `texture_id` spans reproduce
  today exactly; verify, don't assert (the multi-cell UV inset is a FACT test, the `texture_id` path a
  byte-identical pin) ([[feedback-verify-review-finding-before-fixing]]).
- **Inset outer edges only** (the advisor catch) — a multi-cell sprite's interior cell joins must **not**
  be inset, or every multi-cell sprite gets internal seam-stripes. The UV is the block's *outer* rect.
- **One sampler per texture in WebGL-1** (§3 / Foundations §12) — "one shared atlas" forces one filtering/
  wrap/mip state; do not claim field-mips-and-shared-atlas (physically impossible). State the trade.
- **`fract`-tiling needs NEAREST/no-mips** (§2 / Foundations §12) — the mip-seam tear is real; the field's
  own §4 documents it. Don't ship atlas-cell ground on a mipmapped sampler.
- **Raw WebGL, branchless GLSL** (Core Principle 1; Foundations §7; [[feedback-shader-branching]]) — the
  two field paths are separate spans/draws, not an in-fragment `if`.
- **Derive UV/stride from the grid + strides, never hardcode** (board C3) — the block UV is computed from
  `(sprite, cellSpan, cols, rows, pxWidth, pxHeight)`.
- **No engine code in this deliverable** — the directive is RFC + amendments; the build is post-`accepted`.

---

## Sub-tasks

The normative schema, error rows, and renderer surface live in the **amended contracts**
(`engine-scenery-objects.v1` `1.2.0-draft` §4/§5/AppA — `cellSpan` + O7 + the block-UV;
`engine-scenery-field.v1` `1.1.0-draft` §4/§5/AppA — the atlas-cell ground mode + the `fract`-tile note +
the OQ1-gated sampler). Phases 1–2 above are the build order; the code sketches there are the reference.

**Decode helper** (objects + field): an `opt_u32_array::<2>(obj, key, [1, 1])` — the `opt_f32_array`
(`dividerColor`) twin for an integer pair. The only new primitive; the rest reuses `req_u32` / `opt_array`
/ `decode_each`.

---

## References

| Topic | File / URL |
|-------|-----------|
| **Amended contract — objects** (`cellSpan`, O7, block-UV) → `1.2.0-draft` | `.claude/contracts/engine-scenery-objects.v1.md` §4/§5/AppA |
| **Amended contract — field** (atlas-cell ground mode, `fract`-tile, OQ1 sampler) → `1.1.0-draft` | `.claude/contracts/engine-scenery-field.v1.md` §4/§5/AppA |
| The objects RFC this extends (single-cell sprite model) | `.claude/tasks/roadside-objects.md` §1/§3 |
| The field RFC this extends (multi-file `texture_id` registry) | `.claude/tasks/roadside-field.md` |
| Texturing — atlas grid, the ½-texel inset, NPOT/`REPEAT` rule, mip-selection-by-2×2-quad | `ENGINE_FOUNDATIONS.md` §12 |
| One bind / primitives-not-binds cost knob (the unification payoff) | `ENGINE_FOUNDATIONS.md` §10 |
| GLSL ES 1.00 + branchless (the `fract`-tile fragment) | `ENGINE_FOUNDATIONS.md` §7; `memory/feedback_shader_branching.md` |
| Texture pipeline (H1 JS-only) + the sample atlas | `.claude/research/texture-delivery-pipeline-20260611.md`; `.claude/resources/objects-sprite.webp` |
| Amendment precedent (new RFC amends an existing contract additively, binds at T3) | `.claude/tasks/lane-divider-type.md`; `.claude/tasks/scenery-object-rotation.md` |
| Verify-not-assert (the UV inset + the byte-identical pins) | `memory/feedback_verify_review_finding_before_fixing.md` |
