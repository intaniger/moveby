# Task: Text Rendering — Bitmap Glyph Billboards

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). RFC lifecycle FSM: CLAUDE.md § "SDLC & RFC Lifecycle". -->

## Summary

The engine can draw a road, a textured roadside field, and (in-review) roadside objects, but it
cannot draw **text** — a hard requirement for an interactive *resume* (names, titles, captions on
signs, milestones). This task adds 3D-positioned text: a string becomes a **row of glyph quads**
rendered from a **pre-baked bitmap glyph atlas** (AngelCode/BMFont: a PNG + a `.fnt` JSON of
per-glyph rectangles), projected by the *same* `Camera::project` the road uses, so text scales,
recedes with depth, and rotates as a billboard on the curved road.

The chosen face is a **Minecraft pixel font** (`smooth:0`, a verified **hard mask** — see §3),
deliberately matching the application's existing **retro pixel-art aesthetic** (the scenery sprite
atlas is `NEAREST`-sampled pixel art). Crispness under *arbitrary* scale/rotation — the property an
MSDF distance field buys — is **explicitly not the goal here**; *authored texel steps* + the retro
look + a **tiny file** (a measured **2.4 KB** atlas) are. This is the **text-specialized sibling of
the scenery pair** (`roadside-field.md` + `roadside-objects.md` — the 2026-06-11 split of
`roadside-scenery.md`): same billboard frame, same `texImage2D` texture path (Foundations **§12/§13**),
same per-pixel depth occlusion — the *new* parts are the **bitmap font format**, the **glyph-layout
math**, the **road anchor** + a **scenery-style animation channel** (distance-driven spring / keyframe /
shape — §9), and the **WASM-vs-JS data path**, which are this RFC's subject.

**The four questions this RFC answers** (Tiger's brief):

1. **Most efficient font format for WebGL (size + decode), given a known charset and a retro look?**
   → **Pre-baked bitmap (AngelCode/BMFont) glyph atlas** (PNG + `.fnt` JSON). For a *fixed,
   build-time* charset rendered in a *retro pixel aesthetic*, bitmap wins on all three axes that
   matter here: **(a) file size** — a measured **2.4 KB** atlas (256² RGBA, binary alpha), an order
   below an MSDF PNG (33–87 KB) and ~3× below even a WOFF2 subset (~6–8 KB); **(b) zero runtime
   work** — a PNG decode + a small JSON parse, *no* per-glyph distance-field math, *no* font
   parser/shaper/generator; **(c) aesthetic coherence** — a hard-mask pixel font sampled `NEAREST`
   is consistent with the app's pixel-art scenery, where MSDF's anti-aliased edges would clash.
   This is exactly the **carve-out that *both* the prior MSDF analysis and the cross-check named**
   (§ Context) — *"if a label is a deliberate retro pixel-display treatment… a pre-baked
   bitmap/hard-mask atlas at the target size with NEAREST sampling is the right answer for that one
   style."* The asset confirms it: a `face:"Minecraft"`, `smooth:0` font with **verified binary
   alpha** (§3). *Hinges on a fixed charset and the retro intent — both explicit (Open Questions).*
2. **Resource contract (the WOFF/TTF).** The WOFF/TTF is a **build-time** input, not a runtime
   asset: an offline BMFont bake turns it into `atlas.png` + `font.fnt`; the page ships only those
   two (§3). The demo asset (`apps/web/public/minecraft_atlas.png` + `minecraft_fnt.json`) already
   exists in tree.
3. **Scale / z-varying / rotation (billboard on curved road).** Each glyph corner is projected by
   `Camera::project` (Foundations §1–§2): **scale** = a per-label factor (px→metre); **z-varying** =
   the perspective divide (screen extent ∝ `1/cz`); **rotation** = the billboard frame — a road label
   is a roadside-object sign (track `N(s)`, the scenery frame, no flip, camera-independent). At native
   scale bitmap shows the *authored* texels (the feature); **minification is the lossy case** (§6) — the
   tradeoff accepted in choosing bitmap over MSDF.
4. **Pass data through WASM (I) vs bypass via JS↔JS (II)?** → **(I) through WASM** — but *not*
   because "crossing is expensive." The cited Mozilla article shows the **call** is now cheap; it
   never measures the **data copy**, which is the real axis (§7). The resolution: glyph **layout is
   static** (bake once at construction, like scenery's scatter), only **projection is per-frame** and
   must stay **single-sourced in Rust** (`Camera::project` — Core Principle 2; never re-implemented in
   JS to drift). The per-frame copy is ≈ **120 B/glyph** (the reused scenery 5-float stride) —
   acceptable, not vanishing — and rides the *already-shipped* zero-copy view seam.

**Render position & animation (road-only, 2026-07-05 re-plan).** A label is **anchored to the road** —
`(s, lateral)` + an `elevationM` lift, like a roadside object; it recedes as you drive. Its geometric
properties may **animate the way a scenery object does** (`engine-scenery-objects.v1` guarantees 12–13):
a **distance-driven** spring / keyframe / equation-shape on `heightM` / `lateral` / `elevationM` / `s`,
reusing the engine's shipped closed-form evaluators — a **pure function of `player_s`** (scrub-exact,
FACT-gated). *(The 1.0.0 camera anchor + the detach-to-windshield `fall` are **removed** — road-only now;
the fall's motion is subsumed by the animation channel. Contract `engine-text.v1` §8 has the frozen set.)*
The anchor + animation are **§9**; the full construction schema is the contract **`engine-text.v1.md`**.

**Tradeoffs accepted:** (1) bitmap text **aliases/shimmers when minified or seen obliquely** in 3D
perspective (the case MSDF was built to solve) — mitigated by distance-fade + near placement,
accepted as the retro aesthetic for the rest (§6). (2) 3D-canvas text is **not
accessible/selectable** (invisible to screen readers / ATS / text-search) — an explicit non-goal for
a resume; accessible text stays a DOM concern (Non-goals, Open Questions).

---

## Context

### Why bitmap, not MSDF — the decision and where it came from

This RFC originally decided **MSDF** (pre-baked multi-channel signed-distance field), and an
independent cross-check (`research-font-delivery-pipeline.chatgpt.md`) **agreed** — *for the general
case*. **Both, however, explicitly carved out the retro-pixel case** as the one place bitmap is
right. The cross-check, verbatim:

> *"if a label is meant to be an exact **retro pixel-display** treatment rather than a scalable
> outline font… a dedicated pre-baked **bitmap or hard-mask atlas** at the target size with
> **`NEAREST`** sampling can be the right answer for **that one style**, because the requirement has
> changed from scale-invariant crispness to deliberate texel preservation."*

Tiger's decision (2026-06-20) is to take that carve-out as **this** engine's text path, on two
grounds that are precisely the carve-out's logic:

- **Font design fit.** The application's look is **retro pixel-art** — the roadside scenery is a
  `NEAREST`-sampled sprite atlas. A `smooth:0` Minecraft pixel font is *coherent* with that; an
  anti-aliased MSDF face would read as foreign. The requirement here is **deliberate texel
  preservation**, not scale-invariant smoothness.
- **File size.** The provided atlas is a measured **2,413 bytes** (256² RGBA, binary alpha). That is
  an *order of magnitude* below an MSDF atlas PNG (the cross-check measured 33 KB at 256², 87 KB at
  512²) and ~3× below even a subsetted WOFF2 (~6–8 KB). Bitmap wins the wire-size axis the prior MSDF
  decision had *conceded* (the cross-check's **C5**: MSDF is *bigger* on the wire for a fixed Latin
  subset).

So the reframing is clean: **the carve-out is promoted to the main path.** The MSDF rationale isn't
wrong in general — it's the wrong tool for *this* aesthetic and *this* size budget. What the
cross-check verified about MSDF (sharp corners via median-of-3; LINEAR sampling; derivatives for AA)
is now **moot here** — there is no distance field. What it verified that **still applies**: the
**through-WASM choice** (single-sourced projection, §7) and the **fixed-charset hinge** (Open
Questions). The cross-check's **C4** copy correction (96 B/glyph) updates to **120 B/glyph** with this
engine's actual 5-float perspective-correct stride (§7).

### What exists — the substrate text builds on (verified against the committed tree)

Unlike when this RFC was first authored, the texture/billboard capability is **established and
shipped**, and the engine has been **decomposed into modules**. Re-verified against HEAD (only
`test_ext.rs` differs from the committed tree):

| Building block | Where (live tree) | How text uses it |
|---|---|---|
| `Camera::project(world) -> Option<(ndc_x, ndc_y, scale)>` | `camera.rs:79` (**already `pub`**); Foundations §1–§2 | project each glyph-quad corner exactly as a scenery corner — same camera, same divide, **single source** |
| The scenery **animation evaluators** (`spring.rs`/`expr.rs`) | `spring.rs:136` `eval_chain` (spring+keyframe), `expr.rs:462` `eval_expr` (shape) — pure `(spec, scalar) → f32`, no `SceneryObject` | text's distance-driven spring/keyframe/shape (§9) call them **as-is**; the weld to fork is `resolve_prop` (`engine.rs:1303`). Road labels use the *track* `N(s)`, **not** `Camera::right` (camera anchor removed) |
| The **scenery sprite pass** (the template) | `engine.rs:471` `emit_scenery_into`; `passes.ts:348` `SceneryPass`; `scenery.{vert,frag}.glsl` | text is a *parallel* pass with the same 5-float stride + projection + depth map; it **writes new** the layout, the UV source, and the blend fragment shader |
| Quad emit helper + zero-copy seam | `macros.rs:77` `push_quad!`, `macros.rs:15` `zero_copy_pass!`; `engine.rs` `set_scenery`/`fill_scenery_and_view` | text emits 6 verts/glyph via `push_quad!` and uploads via the shipped reused-`vbuf` + `bufferSubData` view seam |
| Atlas loader (`texImage2D`, **NEAREST/CLAMP/straight-alpha**) | `passes.ts:412` `setSceneryAtlas`; `page.tsx` `loadTextureInto` (`premultiplyAlpha:'none'`, `colorSpaceConversion:'none'`) | the font atlas loads through the **identical** path — text's sampler is sampler-identical to scenery (no LINEAR divergence) |
| Construction-time serde config + validator | `contract.rs` `SceneryConfig` / `validate_scenery` / `SceneryError` | `TextConfig` mirrors it: atlas + glyph table + labels, validated at `from_parts`, stored inert |
| GLSL ES 1.00, depth test (D2 shipped), `push_quad!` winding | Foundations §7/§9/§13 | the text program is GLSL ES 1.00; occlusion is automatic per-pixel; same winding |

**The texture path is *not* a blocker.** `roadside-field` F3 shipped the opaque `texImage2D` path;
`roadside-objects` shipped the alpha sprite pass (committed `8322874`/`3b6cf2f`). The board's
`text-rendering` row note *"⛔ BLOCKED: texture path not established"* is **stale** — to be corrected
when this RFC is scheduled. The only live caveat: `roadside-objects` is `in-review`, so the surface
text mirrors can shift at its settle — a soft W3-style reconcile, not a hard gate.

### Current state (re-read before implementing — the tree moves)

`cargo test` in `packages/wasm-engine` is green (84/84 at the field settle). Per CLAUDE.md "re-read
after Tiger edits", confirm `consts.rs` / `passes.ts` / `engine.rs` / `camera.rs` / `contract.rs` and
the `roadside-objects` settle state at implementation start — its module surface is the one text
parallels.

---

## Decision

1. **Format = pre-baked bitmap (AngelCode/BMFont) atlas.** Glyphs are baked **offline** from a
   WOFF/TTF into a single `atlas.png` (a **hard mask** — verified binary alpha, §3) + a `font.fnt`
   JSON of per-glyph pixel rectangles + advance/offset metrics. Runtime ships only those two; the
   **WOFF/TTF is a build-time input**. Chosen over **MSDF** (anti-aliased smoothness clashes with the
   retro pixel-art look; 14–36× larger PNG; distance-field math the aesthetic doesn't want), over
   **canvas-2D** (rasterize-on-change, blurs when transformed), and over **vector tessellation**
   (~185 k tris/paragraph — Core Principle 1). Realizes the retro-pixel **carve-out** both the MSDF
   analysis and the cross-check named (§ Context).
2. **Geometry = a row of glyph billboards on the road anchor.** A string lays out (in WASM, once at
   construction) to per-glyph local quads via the **pixel-space** BMFont metrics (`x,y,width,height`
   atlas rect → UV; `xoffset,yoffset` placement; `xadvance` cursor; `lineHeight`/`base` for the line
   box), scaled px→metre by a per-label `height_m`. Each label is **anchored to the road**
   (`base = C(s)+N(s)·lateral`, `base.y = ground + elevationM` — the roadside-object model): the scenery
   sprite frame verbatim (track `N(s)`, world-up, no facing flip, no orientation choice). It projects
   through the single `Camera::project`. Its geometry may **animate** (§9) — a distance-driven
   scenery-style spring / keyframe / shape on `heightM`/`lateral`/`elevationM`/`s`. §1, §6, §9.
3. **Render = a textured alpha-blend pass** — its own GLSL ES 1.00 program: a **mipmapped `gl.ALPHA`**
   atlas (`NEAREST` mag / `LINEAR_MIPMAP_LINEAR` min) sampled as **coverage**, **alpha-blended** and
   **tinted by a `u_color` per-label uniform**, with a far distance-fade — *branchless, no `discard`*.
   Blend (not cutout) is what lets the mipmapped coverage anti-alias the receding tail (§6). Drawn in the
   transparent group with scenery (`depthMask(false)`, back-to-front). One atlas bind = one draw. §5.
4. **Data path = through WASM (I).** Glyph **layout** runs once at construction (static, like
   scenery's scatter); per-frame WASM only **projects** (single-sourced `Camera::project`) and emits
   the visible glyph window via the **shipped zero-copy view seam** (reused `vbuf` +
   `bufferSubData`). Justified by single-sourced projection + a simple seam (the copy is ≈ 120 B/glyph
   — acceptable, not vanishing), not the (now-cheap) call axis — §7. JS owns only the atlas **pixels**
   (`texImage2D`), exactly like scenery.
5. **Occlusion.** Inherit the depth-tested engine (**D2 shipped**, `da340ad`). A road label is
   **depth-tested** — its blended (`depthMask(false)`) pass is occluded by hills/scenery per-pixel,
   automatically, and draws back-to-front in the transparent group with scenery — exactly like a
   scenery sprite. §8.

---

## Architecture / Design

### 1. A text label is a row of glyph quads on a billboard frame

A `TextLabel` is **road-anchored**: `s, lateral, elevationM`, a `height_m`, a `color`, the string, and
optional **animation** (§9 — a distance-driven scenery-style spring / keyframe / shape). **This section
derives the per-glyph quad math**; §9 supplies the **base point** `C(s)+N(s)·lateral` and the billboard
axis `R = N(s)`, and the animation that resolves the placement properties before this math runs. Layout
walks the string left to right with a pen cursor **in atlas pixels**, placing each glyph's quad from its
`.fnt` record, then scales px → metre by `height_m`. The label *origin* rides the road-relative model
(Foundations §4); each glyph quad is offset from it along the billboard's horizontal axis:

```
   SIDE-ON (one label "AB", road anchor).  base = C(s) + N(s)·lateral,  y = sample(s).center.y

        U=(0,1,0)                       R = track normal N(s)  (the scenery sprite frame, verbatim)
          ↑   ┌──────┐ ┌──────┐           no facing flip, no orientation choice — backface cull is OFF,
   height │   │  A   │ │  B   │           so the approaching driver reads it (u0 lands screen-left)
       _m │   │      │ │      │
   ───────┴───┴──────┴─┴──────┴───  ← baseline   (● base = label anchor at the baseline)
              └─ pen advances xadvance → ─┘
```

**BMFont metrics → world quad** (px-space, y-down, top-left origin — the `.fnt` convention):

```
   mpp = height_m / lineHeight                 // metres per atlas pixel (one line = height_m tall)
   for each glyph c, with pen.x in px:
     UV rect:   u0 = c.x / scaleW              v0 = c.y / scaleH          // top-left origin,
                u1 = (c.x + c.width) / scaleW  v1 = (c.y + c.height)/scaleH  //  v0 = top (unflipped, matches scenery)
     px box:    x_px ∈ [pen.x + c.xoffset,  pen.x + c.xoffset + c.width]
                y_px ∈ [c.yoffset,          c.yoffset + c.height]         // measured DOWN from line top
     world corner(x_px, y_px) =
         base                                   // C(s)+N(s)·lateral, y = center.y(+elevation)
         + R · (x_px · mpp)                      // horizontal along the billboard axis
         + U · ((base_line - y_px) · mpp)        // vertical: (base_line - y_px) = px above baseline
     project: Camera::project(corner) -> (ndc_x, ndc_y, scale)            // Foundations §1–§2
     emit:    [ndc_x, ndc_y, scale, u·scale, v·scale] ×6                  // 5-float perspective-correct stride
     pen.x += c.xadvance
```

`base_line` = `common.base` (px from line top to baseline). `xoffset`/`yoffset` may be negative
(they are placement deltas). Fully-transparent glyphs (space — `id 32`, a blank rect with
`xadvance 5`) advance the pen but **emit no quad**. No kerning table here (`kernings: []`), so the
cursor is pure `xadvance` accumulation; the layout fn keeps an optional kerning hook for faces that
have one.

This is the **point of reuse**: text is "the road's projection, applied to glyph quads with a bitmap
texture." No separate camera, no separate projection — Core Principle 2's single source.

### 2. Why bitmap — and why *not* MSDF here

The full technique space (sourced: CSS-Tricks survey, Red Blob Games guide — References), judged
**for a fixed charset in a retro pixel aesthetic**:

| Technique | Native-scale look | Under arbitrary scale/oblique | Verts | Wire size | Runtime decode | Verdict (this engine) |
|---|---|---|---|---|---|---|
| DOM overlay | n/a | n/a | — | — | — | **out** — not a billboard; can't occlude/transform |
| Canvas-2D texture | sharp | **blurs** | 6/label | medium | rasterize-on-change | **out** — blurs the moment it rotates |
| **Bitmap glyph atlas** ✅ | **authored texels** (the look) | pixelated/aliased (accepted) | 6/glyph | **smallest (2.4 KB)** | **trivial** | **chosen** — retro fit + size + zero work |
| SDF (1-channel) | soft | yes, rounded corners | 6/glyph | small | trivial | over-engineered for a pixel look; rounds corners |
| MSDF (3-channel) | **anti-aliased** (clashes) | **sharp** | 6/glyph | 33–87 KB | trivial | **out here** — smoothness foreign to pixel-art; 14–36× larger |
| Vector tessellation | sharp | best | ~185 k tris/¶ | tiny | heavy | **out** — Core Principle 1 (time + memory) |

The MSDF column is **objectively better at one thing** — staying crisp under arbitrary magnification
and oblique foreshortening — and that is precisely the property this engine **does not want**: the
art direction is *deliberate texel preservation*, not scale-invariant smoothness. So the axis flips:
MSDF's strength is bitmap's intentional aesthetic, and on the axes that *do* matter here (size,
runtime work, look-coherence) bitmap wins.

**"Generate in WASM" stays rejected, more decisively.** Shipping the WOFF and having WASM parse
outlines + raster a glyph atlas at load would re-introduce a TrueType parser + a WOFF2/Brotli decoder
(or a larger raw TTF) — against the "no Rust deps, zero libraries" stance (Core Principle 1) — to
recompute, every load, a **2.4 KB** static asset the build already produced. The charset is **known at
build time** (a resume renders a fixed set of strings); there is no dynamic-text case to serve. So
"WASM computes best" points the other way: the best use of WASM is the *layout + projection* hot path
(§7), not regenerating a static atlas.

### 3. Resource contract — build-time WOFF in, runtime atlas + `.fnt` out

```
  BUILD TIME (offline, once — not shipped to the browser):
     resume.woff / .ttf ──►  BMFont bake (Hiero / fontbm / msdf-atlas-gen --type hardmask,
                              complete charset)  ──►  atlas.png (hard mask)  +  font.fnt (JSON)

  RUNTIME (shipped):
     atlas.png   — binary-alpha hard mask, one PNG       (JS owns the pixels: gl.texImage2D)
     font.fnt    — per-glyph rects + advance metadata     (parsed by JS; metrics handed to WASM)
```

**The asset, verified.** The demo files are already in tree
(`apps/web/public/minecraft_atlas.png` + `minecraft_fnt.json`). The PNG is **256×256 RGBA, 2,413
bytes**, and its alpha channel was decoded and histogrammed: **alpha ∈ {0, 255} only** (94.2%
transparent, 5.8% opaque, **0.00% intermediate**), every opaque texel pure **white**. That is a true
**hard mask** — its binary alpha keeps edges crisp up close (no AA fringe to reconstruct; the mipmap
chain then manufactures the coverage the blend AAs at distance — §5/§6), and the white channel lets
`u_color` tint per label (§5).

**`font.fnt` schema** (the AngelCode/BMFont JSON shape — the actual `minecraft_fnt.json` fields):

```jsonc
{
  "chars": [
    { "id": 65, "x": 29, "y": 31, "width": 11, "height": 14,        // atlas pixel rect
      "xoffset": -1, "yoffset": -1, "xadvance": 10, "page": 0 }      // placement + cursor (px)
    /* … one per glyph in the charset … */
  ],
  "common": { "lineHeight": 17, "base": 12, "scaleW": 256, "scaleH": 256, "pages": 1 },
  "info":   { "face": "Minecraft", "size": -16, "smooth": 0, "padding": [1,1,1,1], "spacing": [1,1] },
  "kernings": []                                                     // empty for this face
}
```

**Crossing the seam — a serde `text` config member (consistent with `fields`/`scenery`).** Serde is
**already in the tree** (field F1 added `serde` + `serde-wasm-bindgen` for the construction config, and
scenery uses it), so text uses the **same construction-time serde config** as the scenery pair — *not*
the dep-free builder calls an earlier draft proposed (that rationale, *avoiding* a serde dep, is moot
now). JS parses the `.fnt` into a **thin engine-owned glyph record** (so the engine isn't coupled to the
BMFont schema) and passes it as the `text` member of `new Engine(config)`:

```js
// once, at construction — JS transforms the .fnt into the thin record (contract engine-text.v1 §7):
const font = { scaleW, scaleH, lineHeight, base,
               glyphs: fnt.chars.map(c => ({ id: c.id, u0: c.x/scaleW, v0: c.y/scaleH, /* … */ })) };
new wasm.Engine({ polyline, elevation, fields, scenery,
                  text: { font, labels: [ /* road labels (+ optional §9 animation); see the contract */ ] } });
// JS owns the image — the inherited NEAREST/CLAMP/straight-alpha loader (setSceneryAtlas pattern):
const bitmap = await createImageBitmap(blob, { premultiplyAlpha: "none", colorSpaceConversion: "none" });
gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, bitmap);   // WASM never sees pixels
```

The full `text` schema — font + the road label + the animation channel — is the contract
**`engine-text.v1.md` §4**. The `.fnt`'s `pages: ["_0.png"]` page name is ignored — JS loads
`minecraft_atlas.png` directly. The raw JSON (~25 KB) **never crosses the WASM seam** (JS → thin record)
and **gzips to a few KB**; a build step may trim it (drop unused chars / the empty `kernings`).

### 4. Size, quantified (per `feedback_quantify_before_microoptimizing`)

Bitmap wins both axes — *wire bytes* (the download) and *decoded VRAM* (`W×H×4` residency):

| Scheme | Wire bytes | Decoded VRAM | Runtime font-work | Look |
|---|---|---|---|---|
| **Bitmap 256² (this asset)** ✅ | **2.4 KB PNG (measured)** | **64 KB** (`gl.ALPHA` — chosen, Tiger) | **none** | retro texel ✅ |
| MSDF 256² | ~33 KB PNG | 256 KB | none | anti-aliased (clashes) |
| MSDF 512² | ~87 KB PNG | 1.0 MB | none | anti-aliased |
| WOFF2 subset (comparator) | ~6–8 KB | browser-managed | decode + parse + raster | depends |

The atlas is **the smallest on the wire** — an order below MSDF, ~3× below even a WOFF2 subset — *and*
zero runtime work *and* the right look. The decoded VRAM is **~64 KB**: the glyph data is a 1-channel
mask, so it uploads as **`gl.ALPHA`** (chosen 2026-06-20 — Tiger; the shader reads `.a`, colour comes from
`u_color`), a quarter of the 256 KB an RGBA8 atlas would cost. The size
question **closes decisively for bitmap**, reversing the prior MSDF decision's conceded wire-size
loss (cross-check **C5**).

### 5. The bitmap render pass — mipmapped `gl.ALPHA`, alpha-blend, GLSL ES 1.00

A new program (the road's is untouched), parallel to the scenery pass. The **vertex shader is the
scenery vertex shader** (pass-through NDC + `depthNdc(scale)` for the depth test + perspective-correct
UV carry); only the **fragment shader is new** — and it is *simpler* than scenery's, with no MSDF
machinery at all:

```glsl
// VERTEX (text) — identical to scenery.vert.glsl (Arch B: Rust already did Camera::project).
attribute float a_ndcX, a_ndcY, a_scale, a_uScaled, a_vScaled;
uniform   float u_scaleNear, u_scaleFar;
varying   float v_scale, v_uScaled, v_vScaled;
float depthNdc(float scale) {                                   // = scenery/road depth map (Foundations §9)
    return clamp(-1.0 + 2.0 * (u_scaleNear - scale) / (u_scaleNear - u_scaleFar), -1.0, 1.0);
}
void main() {
    gl_Position = vec4(a_ndcX, a_ndcY, depthNdc(a_scale), 1.0);  // w = 1 (affine varyings preserved; depth WRITTEN)
    v_scale = a_scale; v_uScaled = a_uScaled; v_vScaled = a_vScaled;
}
```
```glsl
// FRAGMENT (text) — gl.ALPHA coverage → alpha-blend, tinted by u_color, with a far distance-fade. BRANCHLESS.
precision mediump float;
uniform sampler2D u_atlas;      // gl.ALPHA, mipmapped (NEAREST mag / LINEAR_MIPMAP_LINEAR min)
uniform vec3      u_color;      // per-label tint (atlas glyphs carry no colour)
uniform float     u_scaleFar;   // far edge of the depth window — for the fade
varying float     v_scale, v_uScaled, v_vScaled;
void main() {
    vec2  uv   = vec2(v_uScaled, v_vScaled) / v_scale;            // perspective-correct (oblique signs)
    float cov  = texture2D(u_atlas, uv).a;                        // coverage; mipmaps AA the receding tail
    float fade = smoothstep(u_scaleFar, u_scaleFar * 3.0, v_scale);  // 0 far → 1 near: kill the tiny tail
    gl_FragColor = vec4(u_color, cov * fade);                     // straight-alpha OVER — no discard
}
```

- **`gl.ALPHA` + mipmaps**, **`NEAREST` mag** (crunchy up close) / **`LINEAR_MIPMAP_LINEAR` min** (clean
  far), **`CLAMP_TO_EDGE`**, straight alpha. The 256² atlas is POT, so `generateMipmap` is legal; a
  coverage mask mipmaps correctly (unlike MSDF). The field texture already uses this exact min/mag pair.
- **Alpha-blend, not `discard`** (the minification choice — §6). The mipmapped coverage gives correct AA
  at every scale; a `discard` threshold would instead **collapse** thin strokes down the mip chain. So:
  `BLEND` on (`SRC_ALPHA, ONE_MINUS_SRC_ALPHA`), **`depthMask(false)`**, drawn **back-to-front** with
  scenery (both s-sorted ⇒ cheap). Binary level-0 alpha keeps edges crunchy up close; mipmaps soften only
  the far tail.
- **Branchless** — `gl_FragColor = vec4(u_color, coverage * fade)`, no `discard`, no `if` at all
  (`feedback_shader_branching.md`). No `median3`/`fwidth`.
- **White-mask tint.** Glyphs carry no colour (the atlas is a 1-channel `gl.ALPHA` coverage mask), so
  `gl_FragColor = vec4(u_color, coverage·fade)` colours a label by a single uniform — one atlas, any text
  colour, no per-glyph colour data.

### 6. Scale, z-varying, rotation — the three transforms, and the minification tradeoff (point 3)

| Transform | Mechanism | Bitmap behaviour |
|---|---|---|
| **Scale** (`height_m`, per label) | px→metre factor in layout (§1); projection then divides by depth | at/near native scale the **authored texels** show (the retro look); magnified, blocky-by-design |
| **z-varying** (label nearer/farther) | `Camera::project`: screen extent ∝ `CAMERA_DEPTH/cz` (Foundations §2) | **minification is the lossy case** — distant text shrinks below its texel resolution → shimmer/dropout, worse under `NEAREST` |
| **Rotation** (billboard on curved road) | road anchor: track `R=N(s)` (the scenery frame, no flip, camera-independent) | perspective-correct UV (`÷scale`) keeps the oblique sign's mapping artifact-free; mipmaps tame the glancing-angle alias |

> **Minification — solved with mipmaps + blend (the chosen v1).** Distant/foreshortened text is where a
> `NEAREST`-only bitmap aliases (the 0/1 mask crosses many texels per screen pixel; thin strokes drop
> out). The fix is the textbook one — **mipmaps** — and because `gl.ALPHA` is a 1-channel **coverage**
> mask (not an MSDF distance field), mipmaps are *correct* here. Paired with **alpha-blend** (not
> `discard`, which would **collapse** thin strokes down the chain), the mipmapped coverage anti-aliases at
> every scale. `NEAREST` **mag** keeps the texels crunchy up close; `LINEAR_MIPMAP_LINEAR` **min** keeps
> the far tail clean; a **light distance-fade** retires the tiny unreadable extreme (where the atlas's 1px
> gutters would begin to bleed). The 256² atlas is already POT, so `generateMipmap` is legal as-is.
> (Reuses the field's exact min/mag pair + scenery's blend pass.) ST0 probes a small/distant/oblique label
> to set the fade threshold — *legibility*, not a `screenPxRange` gate (there is no distance field).

### 7. Data path — through WASM (I) vs JS↔JS bypass (II) (point 4)

**The cited Mozilla 2018 article measures the wrong axis for *this* decision.** Its finding: the
boundary **call** is now cheap (a monomorphic JS→WASM call beats many JS→JS calls). But it covers
**only call overhead, not data marshalling** — it never measures copying an array across the seam.
That copy is the real axis: the sibling [Interface Types (2019)](https://hacks.mozilla.org/2019/08/webassembly-interface-types/)
article names it — handing a typed array to a JS/Web API "create[s] a new GC object and cop[ies]
values from its linear memory." The project already measured its instance: `render-hotpath-simd`
flags the ~44 KB/frame `.slice()` copy of the road vertex buffer.

```
  (I) THROUGH WASM                                  (II) JS↔JS BYPASS
  ─────────────────                                 ──────────────────
  layout (once, construct) ─ WASM                   layout (once)            ─ JS
  project (per frame)      ─ WASM  Camera::project   project (per frame)      ─ JS  (re-implements project!)
  emit vertex window       ─ WASM → view → JS        build vertex window      ─ JS
  upload + bind atlas + draw ─ JS                    upload + bind atlas + draw ─ JS
```

- **(II) looks like it wins** (no WASM→JS copy) but must **re-implement `Camera::project` in JS** —
  duplicating the engine's single source (Core Principle 2). A drift hazard (road and text could
  disagree) that throws away determinism / `cargo test` coverage.
- **(I) wins on single-sourcing + a simple seam — the copy is *acceptable*, not *vanishing*.** At the
  §5 layout (6 verts × 5 floats × 4 B = **120 B/glyph** — this engine's perspective-correct stride,
  not the MSDF version's 96 B/glyph), a 70-glyph label is **≈ 8.4 KB/frame** — a minority of the
  road's 44 KB precedent. Acceptable because text volume is small and layout runs **once** at
  construction; the deciding reason is **single-sourced projection**.

**Resolution: (I) through WASM**, reason = single-sourced projection + acceptable volume / simple
seam. **Adopt the *shipped* zero-copy seam from day one — "view, don't duplicate":** reuse the
scenery seam (reused `vbuf` + `Float32Array::view` + `bufferSubData`, the `zero_copy_pass!` macro),
so there is no per-frame `.slice()` GC copy; the only unavoidable copy is the driver upload toward
WebGL. **Endgame** (a distinct further step): a label at fixed `s` has **static world-space glyph
quads** (only the camera moves), so text also composes with **`project-in-shader`** + a
**static-track-buffer**-style pin to drop the per-frame emit entirely — beyond v1.

### 8. Occlusion & time/frame

**Occlusion** — text inherits the depth-tested engine (**D2 shipped**, `da340ad`). A road label **blends**
with `depthMask(false)` (like a scenery sprite): the depth **test** stays on (hills/scenery occlude it
per-pixel), but it writes **no** depth — so it joins the **transparent group** and draws **back-to-front
with scenery** (both are s-sorted ⇒ the order is cheap). So the global order is **road → field → {scenery +
text} back-to-front**. All pass-placement, not new machinery (§9 details the anchor + animation).

**Time/frame** (baseline ≈ 0.5 ms): layout 0/frame (construct-time); per-frame project + emit ≈
`N_visible_glyphs · 4` corner projections (tens of glyphs → ≲ 0.02 ms); one draw call per atlas; fill
is the only real cost and text covers little screen → negligible. Text adds **≈ +0.05–0.1 ms** — well
within budget (profile to confirm). **Animated** labels re-emit **per frame** (their resolved property
values move — §9) — still tens of glyphs, negligible; layout stays construct-time.

### 9. Anchor & animation — the road anchor + the scenery-style animation channel (2026-07-05 re-plan)

Text is **road-anchored only**. §1's per-glyph quad math is the whole geometry; §9 adds the **animation
channel** — a road label's properties may animate exactly the way a scenery object's do
(`engine-scenery-objects.v1` guarantees 12–13), reusing the engine's shipped closed-form evaluators, a
**pure function of `player_s`**. The full construction schema is the contract **`engine-text.v1.md` §4 + §8**.

**Road anchor — the roadside-object model.** `base = C(s) + N(s)·lateral`, `base.y =
sample(s).center.y + elevationM`; the elevation lifts the label onto a "board" so it *seems attached*.
The quad is the **scenery sprite frame verbatim**: `R = N(s)` (track normal), `U = (0,1,0)` (world up),
same UV winding. **No facing flip, no mirror care, no orientation choice** — backface culling is off, so
the approaching driver reads the glyph row correctly (`u0` lands screen-left). **Camera-independent** —
it uses the *track* frame, **not** `Camera::right`; the sign foreshortens and angles on a bend.
Static world quads when un-animated (only the camera moves); an animated label re-emits per frame (below).
Depth-tested, recedes as you drive — the scenery-object emit, sprite → glyph row.

**Animation — the frozen scenery-style set (Tiger 2026-07-05).** A road label's geometry may animate
through the **same shipped, closed-form vocabulary as a scenery object**, restricted to this subset —
reusing the engine's existing pure evaluators, **no text-specific animation path**:

- **Channels:** **spring** (`from → to`, released by an approach-distance trigger), **keyframe chain**
  (a sequence of targets carrying `(value, velocity)` for C¹ momentum — the same `eval_chain`), and
  **shape** (an equation `y = f(t | position)` compiled by `expr.rs`). **No oscillation** (the idle LFO
  is cut).
- **Properties:** `heightM` (≈ scenery `scale`), `lateral`, `elevationM`, `s` (travel). **No `color`**
  animation; **no rotation** (a road label has none — it is locked to `N(s)`).
- **Shape ⇒ the positional trio** `{s, lateral, elevationM}` only (never `heightM`, mirroring scenery
  which never shapes `scale`); **single-channel per prop** (a shaped prop can't also spring — scenery
  O10). **Two shaped props on one `t` track = a parametric path** (`lateral = t` + `elevationM = f(t)`
  arcs a label along an authored curve as you approach).
- **Driver: `distance` ONLY.** Every property is a **pure function of `player_s`** — the whole scene is
  fully determined at every position, **scrub-exact both directions**, **FACT-testable** (emit at a fixed
  `s`, assert the resolved values). It needs **no per-label trigger store** and **no wall clock** (the
  scenery `arm/reconcile` time machinery is not replicated). `time`, `oscillation`, `rotation`, and
  animated `color` stay **reserved** (Non-goals), additive later.

```
   road label "AB" springing its heightM on approach (distance-driven — a pure fn of player_s):

     player_s << s         heightM = from (small)       - a distant sign, unread
     player_s -> s         heightM springs from -> to   - grows: eval_chain(spec, player_s - s)
     player_s >= settle    heightM = to (held)          - legible, held; no wall-clock, scrub-exact
```

**Animated `s` — fixed anchor, render moves.** Like scenery, an animated `s` springs the *rendered* road
position while the **authored `s` stays the cull / sort / driver anchor** (`d = player_s − anchor_s`); the
visible window just **widens by the max `s`-displacement** (`s_reach`) so a label whose render moved it
into view isn't dropped. Animated `lateral` feeds the `cz` back-to-front sort; animated `elevationM` /
`heightM` move only corner offsets — the depth test, blend, and grid UV are untouched.

**Reuse (signatures verified 2026-07-05).** `eval_chain` (`spring.rs:136`, spring + keyframe) and
`eval_expr` (`expr.rs:462`, shape) are pure `(spec, driver) → f32` with no `SceneryObject` dependency —
text calls them **as-is**. The one welded piece to fork is `resolve_prop` (`engine.rs:1303` — a distance
branch + a shape branch, **no trigger store**); the emit injection point already exists (`emit_label`
takes `base: Vec3`). `eval_oscillation` is not called (oscillation cut); the `time` half of the scenery
weld (`self.scenery_triggers`, `arm/reconcile`) is not replicated (distance-only).

---

## Implementation Plan — sub-task DAG (2026-07-05 re-plan, K = 5)

> **NOTAM — read the worktree first.** Road text (layout · emit · blend pass · atlas) **and** the
> now-removed camera anchor + fall are **already shipped** (`ff2affd`+). P1 is a **subtraction**; P2–P4
> **add** the distance-driven scenery-style animation; P5 is the scene. Re-verify `engine.rs` /
> `contract.rs` / `decode.rs` / `passes/text.ts` + the `roadside-objects` settle before each phase.

```
   road-text base (layout · emit · blend pass · atlas) — SHIPPED, the substrate
        │
        ▼
   P1  Road-only cleanup + the §8 cz-sort fix
        DELETE the shipped camera-anchor + fall code; add the fold-discriminating road-label cz-sort test
        │
        ▼
   P2  Animation model — schema + decode + validate
        TextAnimation (spring/keyframe) + TextShape (shape), restricted to the frozen set; stored inert
        │
        ▼
   P3  Spring/keyframe emit (distance-driven)
        forked resolve_prop (distance branch, NO trigger store) + s_reach cull-widen; FACT-pinned
        │
        ▼
   P4  Shape channel
        ShapeBinding/ShapeParam (reuse expr.rs) + shape branch + parametric pair; FACT-pinned
        │
        ▼
   P5  page.tsx scene end-to-end (animated résumé labels; byte-identical no-anim baseline; visual)
```

### P1 — Road-only cleanup + the §8 cz-sort fix · prereq: the shipped road-text base
1. **Delete the camera anchor + fall** from the shipped code: `TextLabel::Camera` + `FallModifier`
   (`contract.rs`), `camera_anchor` + the camera-HUD draw group + the fall `lerp` (`engine.rs::emit_text_into`),
   their decode (`decode.rs`) + `validate_text` rows (the old T7/T8), and the camera branch in
   `passes/text.ts`. `TextLabel` collapses to the one `RoadLabel` struct (contract `engine-text.v1` §4).
   `Camera::right` reverts to private (text no longer needs it).
2. **Fold in the forwarded §8 cz-sort fix** (`adjustable-lanes` track-C Fix 8): the road-label back-to-front
   `cz`-sort in `emit_text_into` is pinned only on the straight (`text_test.rs`), so a `/simplify` to
   reverse-s passes yet inverts the blend on a κ-bend. Add the **fold-discriminating** pin (the scenery
   twin's `scenery_test.rs` pattern — a divergent pair where cz-order ≠ s-order).
3. **Test gate:** road text renders byte-identical to before the removal (the shipped road labels); the
   camera/fall paths are gone (no dead code, no `#[allow(dead_code)]`); cargo + bun green; clippy clean; the
   new cz-sort test **discriminates** (fails under reverse-s).

### P2 — Animation model: schema + decode + validate · prereq: P1
4. Add the animation spec to `RoadLabel` (contract `engine-text.v1` §8): a `TextAnimation` (per-property
   `PropertyAnimation` — spring/keyframe — on `heightM`/`lateral`/`elevationM`/`s`) + a `TextShape`
   (`ShapeBinding` on the positional trio `{s, lateral, elevationM}` + one shared `ShapeParam` `t` track).
   **Reuse the scenery spec structs** (`PropertyAnimation`, `Keyframe`, `ShapeParam`, `ShapeBinding`) —
   **distance-driver only** (no `Driver::Time` path exercised). Decode on the hand-rolled `decode.rs` (the
   `scenery` `animate`/`shape` precedent); validate `TEXT_ANIM` (finite `from`, response > 0, keyframes 1..8
   strictly ascending) + `TEXT_SHAPE` (O10 analog — spelling / single-channel / `t`-pairing / domain-sampled
   finiteness). Stored **inert** at `set_text` (like scenery at `set_scenery`).
5. **Test gate:** a spec round-trips (decode → struct); each validation rule throws its code; `animate`/`shape`
   absent ⇒ byte-identical (the constant path unchanged).

### P3 — Spring/keyframe emit (distance-driven) · prereq: P2
6. **Fork `resolve_prop` for text** (`engine.rs`) — a `&self` fn `(label, PropKind, konst) -> f32`:
   `animate.get(kind)` ⇒ `eval_chain(spec, self.position − anchor_s)` (distance branch only — **no trigger
   store**, no `self.time`), else `konst`. Precompute `chain_boundaries` once at `set_text` (the scenery
   `set_scenery` grain). In `emit_text_into`'s road loop, resolve `heightM`/`lateral`/`elevationM`/`s`
   **before** building `base`/`mpp` (the injection point `emit_label(base: Vec3)` already exists). Animated
   `s`: authored `s` stays the cull/sort/driver anchor; **widen the cull window by `s_reach`** (`spring.rs`).
7. **Test gate (FACT):** emit at fixed `player_s` (before / mid-spring / settled) and assert the resolved
   `heightM`/`lateral`/`elevationM`/`s` numerically — same `s` → byte-identical, no wall-clock. A label whose
   animated `s` moves it into the widened window is emitted. No-animate baseline byte-identical.

### P4 — Shape channel · prereq: P2, P3
8. **Reuse `expr.rs`** — compile each `ShapeBinding.expr` at decode (the string never enters the engine).
   Add the **shape branch** to the text `resolve_prop`: if `shape.get(kind)` is Some, resolve the shared `t`
   once per label per frame (`resolve_shape_t`, distance / `position` source — **no time-`t`**), then
   `eval_expr(program, v)`. Single-channel guard (shaped ⇒ not also sprung). Validate the domain-sampled
   finiteness (`TEXT_SHAPE`).
9. **Test gate (FACT):** a shaped `elevationM = f(position)` label + a **parametric pair** (`lateral = t`,
   `elevationM = g(t)` on one `t`) emit the authored curve at fixed `player_s`; the memoized `t` is read once;
   domain non-finiteness throws.

### P5 — page.tsx scene end-to-end · prereq: P4
10. `page.tsx`: declare résumé labels using the animation — e.g. a sign that **springs its `heightM`** on
    approach, and a label that **arcs** via a shape parametric pair. Byte-identical no-animation baseline.
11. **Test gate (VISUAL — Tiger's eyes, deferred):** the deployed road shows the animated labels reading
    correctly, occluded, scrub-exact; frame time within budget (profile — `/big-o-analysis` after P3/P4).

---

## Requirements

### Functional
- [ ] A string renders as a row of **bitmap glyph billboards**, projected by the **same
      `Camera::project`** the road uses, **road-anchored** (`C(s)+N(s)·lateral` + `elevationM`, §9).
- [ ] Text shows the **authored texels** at native scale; minified/oblique text stays **legible**
      (distance-faded past the threshold), not necessarily AA-crisp (the accepted tradeoff).
- [ ] Road labels are **roadside-object billboards** (track `N(s)`, the scenery frame, no facing flip).
      Their geometry may **animate** (§9) — a **distance-driven** scenery-style spring / keyframe / shape
      on `heightM`/`lateral`/`elevationM`/`s`, a **pure function of `player_s`** (deterministic, FACT-tested).
- [ ] The runtime assets are **`atlas.png` (hard mask) + `font.fnt`**, produced offline from the
      WOFF/TTF; the page never ships or parses the WOFF.
- [ ] The atlas image is uploaded by **JS** (`texImage2D`); WASM consumes only glyph metrics + UVs and
      **never touches pixels**.
- [ ] Glyph **layout** (advance/placement) runs in WASM, **once at construction**, deterministically.
- [ ] A real imported road renders resume labels; the no-labels baseline is byte-identical.

### Non-functional
- [ ] **No new JS/npm libraries; no new Rust deps.** Raw WebGL + raw WASM (Core Principle 1). The font
      tooling (the BMFont baker) is a **build-time** dev tool, not a runtime/library dep.
- [ ] No **per-frame** allocation: emit into the **reused buffer + `Float32Array` view** (the shipped
      zero-copy seam / `zero_copy_pass!`), not a fresh per-frame `Vec`; layout is construct-time.
- [ ] Glyph-corner `x,y,z` are **absolute world-space** before projection (`feedback_vertex_z_absolute.md`).
- [ ] The road's render path is **untouched** (purely additive pass; **no `projection` touch** — road
      labels use the track frame `N(s)`, not `Camera::right`).
- [ ] One texture bind / one extra draw call per atlas (Foundations §10/§14 — primitives, not
      draw-calls, are the cost knob).
- [ ] The atlas is **`gl.ALPHA` + mipmaps**: **`NEAREST` mag** (crunchy near) / **`LINEAR_MIPMAP_LINEAR`
      min** (clean far), **`CLAMP_TO_EDGE`**, straight alpha — the field's filter pair on a coverage mask.
- [ ] The fragment shader is **fully branchless** — `gl_FragColor = vec4(u_color, coverage·fade)`, no
      `discard`, no `if` (`feedback_shader_branching.md`). No `median3`/`fwidth`/`pxRange`.
- [ ] `cargo test` stays green; layout + projection are tested behind a pure-fn seam (Principle 1 / §8).

---

## Non-goals

- **Scale-invariant / anti-aliased crispness (MSDF, SDF, vector).** Explicitly *not* a goal — the art
  direction is deliberate texel preservation (§2). If a future label needs scale-invariant crispness
  (a non-pixel headline face), MSDF re-enters as a *second* font path, not a replacement.
- **Accessibility / selectable / searchable text.** 3D-canvas glyphs are invisible to screen readers,
  ATS résumé parsers, and browser text-search — a real cost for a *resume*. v1 scopes to **3D
  world-positioned decorative/headline text**; an accessible DOM-overlay layer is a separate axis
  (Open Questions).
- **Runtime SDF/MSDF/font generation in WASM.** Rejected for a known charset (§2). If text becomes
  dynamic, the first re-entry is **browser-canvas rasterization** (`FontFace` + `OffscreenCanvas`),
  *not* WASM generation (Open Questions).
- **Complex text shaping** (bidi, Arabic/Indic joining, ligatures). v1 = Latin, left-to-right,
  `xadvance` + an optional pair-kerning hook (this face has none). HarfBuzz is a heavy dep — out.
- **Per-glyph color / emoji / variable fonts.** Color *per label* is a `u_color` uniform; per-glyph
  color fonts are out.
- **Rich text / wrapping / paragraph layout.** v1 = single-line labels (or pre-split lines).
- **Mipmapped atlas** in v1 — `NEAREST` + distance-fade first; POT-padded mipmaps are a later
  minification spike *only if* shimmer proves unacceptable (§6).
- **Wall-clock / time animation, oscillation, rotation, animated `color`.** The §9 animation is
  **distance-driven only** (spring / keyframe / shape, a pure function of `player_s`) — so it needs no wall
  clock and no per-label trigger store. The scenery `time` driver, the idle **oscillation** LFO, **rotation**
  (a road label has none), and animated **`color`** are all **out (reserved)** — additive later.
- **Static VRAM bake of glyph verts** — per-frame `DYNAMIC_DRAW` (via the zero-copy view seam) first;
  the `project-in-shader` + static-pin zero-copy endgame (§7) is the natural follow-up. (**Animated** labels
  are inherently per-frame dynamic — their resolved properties move — so they never bake.)

---

## Open Questions

- ~~**Camera anchor + the fall modifier.**~~ **REMOVED 2026-07-05 (Tiger — T10 re-plan).** The camera /
  view-frame anchor and the detach-to-windshield `fall` are cut; text is **road-only**. The fall's motion is
  subsumed by the §9 animation channel (an `s`/`elevationM` keyframe in road space), not a bespoke lifecycle.
  (The prior 2026-06-20 resolutions — NDC `x,y`, `z` size knob, `player_s ≥ s` trigger — are moot.)
- ~~**Animation set (channels / properties / driver).**~~ **RESOLVED 2026-07-05 (Tiger).** Mirror
  `engine-scenery-objects.v1`, restricted to: **spring + keyframe + shape** channels, **distance-driven
  only**, on **`heightM`/`lateral`/`elevationM`/`s`** — **no oscillation, no rotation, no animated `color`,
  no `time`**. Shape drives the positional trio only; single-channel per prop. Folded into §9 + contract §8.
- ~~**Charset known at build time? (the format hinge.)**~~ **RESOLVED 2026-06-20 → fixed/known (Tiger).**
  The charset is **fixed at build time**, so the bitmap "bake once" hinge holds (§2). Tiger bakes the
  **complete charset** (the whole font, full printable ASCII) offline with
  **[fontbm](https://github.com/vladimirgamalyan/fontbm)** (a BMFont-compatible hard-mask generator) —
  *not* a per-résumé-string subset (simpler: no string-scanning build step; full-ASCII over the ~70 used
  glyphs costs nothing at 2.4 KB). The **dynamic-charset fallback** (browser-canvas raster / runtime
  gen) is **dropped to reserved** (Non-goals) — not built. "Let's not do a complex thing" (Tiger).
- ~~**Minification mitigation.**~~ **RESOLVED 2026-06-20 → mipmapped blend (Tiger).** `gl.ALPHA` +
  `generateMipmap`, **`NEAREST` mag / `LINEAR_MIPMAP_LINEAR` min**, **alpha-blend** (not `discard` —
  a coverage mask mipmaps correctly, no thin-stroke collapse) + a **light distance-fade** on the far tail.
  The textbook fix; reuses the field's filter pair + scenery's blend pass. Folded through §5/§6/§8 + the
  contract. ST0 sets the fade threshold.
- ~~**Atlas upload format.**~~ **RESOLVED 2026-06-20 → `gl.ALPHA` (Tiger).** The glyph data is a
  1-channel mask, so upload as `gl.ALPHA` (~**64 KB** VRAM, ¼ of RGBA) — the shader reads `.a` for the
  mask, colour comes from `u_color`. (The loader diverges from scenery's RGBA by one enum.)
- ~~**Production charset.**~~ **RESOLVED 2026-06-20 → whole charset OK (Tiger).** Per OQ3 the
  **complete** charset is baked (fontbm), *not* a per-string subset — so "production charset" collapses to
  an **optional `.fnt` minify** (drop the empty `kernings` / whitespace); shipping the whole `.fnt` is fine
  (a few KB gzipped, loaded once). *(Metrics-**format** — JSON vs binary/protobuf — is the **Metrics
  format / seam encoding** OQ below.)*
- ~~**Board sector for text.**~~ **RESOLVED 2026-06-20 → own `text` sector (Tiger).** Added to the board
  legend (§1) — text is a distinct additive surface (own program / buffer / emit), so text-rendering does
  **not** phantom-collide with roadside-objects' `scenery`.
- ~~**Metrics format / seam encoding.**~~ **RESOLVED 2026-06-20 → JSON for v1 (Tiger); protobuf = a
  dedicated RFC.** v1 ships the **serde `text` config** (JSON parsed in JS → thin record →
  `serde_wasm_bindgen`), consistent with `fields`/`scenery` — native parse, zero deps, right for a
  one-time cold load. A binary/**protobuf** asset format (and any "unify all assets as one binary" play)
  is **deferred to its own RFC**, where the decoder-dependency cost (protobuf-js / prost) is weighed
  against the dep-free `encoded-elevation` varint precedent. Out of scope here.
- ~~**Extract a shared `billboard-texture` base?**~~ **RESOLVED 2026-06-20 → defer; v1 cross-references
  (don't factor).** Text and `roadside-objects` both build a roadside billboard (track `N(s)`) + atlas
  upload + a blend pass, but the divergence is small (`gl.ALPHA` + mipmaps vs RGBA) — v1 keeps them as
  separate additive passes and cross-references; a shared base RFC waits for a *third* consumer (the same
  call as the scenery contracts' deferred `engine-construction.v*`). Not a T3 gate.
- **Accessible-text layer — PARKED (Tiger 2026-06-20: not now, maybe later).** A parallel DOM-overlay
  mirror of the labels (for ATS/screen readers) is a real *résumé* product question, but **out of scope**
  for v1 and this RFC. Logged for a future pass; does **not** gate T3.
- ~~**Road-oriented: facing + scope.**~~ **RESOLVED 2026-06-20 → no orientation axis; road = the scenery
  frame, no flip (Tiger).** A road label *is* a roadside-object billboard (`R = N(s)`, world-up, same UV
  winding); there is no `cameraFacing`/`roadOriented` choice and **no facing flip** — backface culling is
  off, so the approaching driver reads it correctly (`u0` lands screen-left). With the camera anchor removed
  (2026-07-05), `Camera::right` is **not exposed** (road labels use `N(s)`). Folded through §1/§9/Decision 2/P1.

---

## Constraints

- **Raw WASM + raw WebGL, zero libraries** (Core Principle 1; `feedback_architecture_performance_goal.md`).
  No text/sprite library; no `serde`/`rand`/font-parser Rust deps. The BMFont baker is build-time only.
- **Geometry produced in Rust → WASM; JS only uploads / binds / draws** (Foundations §6). The atlas
  *image* is the one thing JS owns end-to-end — WASM never sees pixels — like scenery.
- **Single-sourced projection** (Core Principle 2). Text projects via `Camera::project`; **never**
  re-implement the divide in JS (the §7 (II) drift hazard).
- **Deterministic by construction** (Core Principle 13). Layout is a pure function of (text, metrics,
  height); **the animation is a pure function of `player_s`** (distance-driven, no wall-clock, no trigger
  store) — regression-testable, FACT-gated (§9, P3/P4).
- **Vertex `x,y,z` absolute world-space** before projection (`feedback_vertex_z_absolute.md`).
- **No `if/else` *color* branch in GLSL** (`feedback_shader_branching.md`). The text fragment is **fully
  branchless** — a coverage blend, no `discard`, no `median3`.
- **A correctness claim is a hypothesis until reproduced** (`feedback_verify_review_finding_before_fixing.md`).
  The asset's binary alpha was reproduced (decoded, histogrammed — §3) before relying on the coverage blend;
  the minification look gets the ST0 spike before reliance.
- **Quantify before micro-optimizing** (`feedback_quantify_before_microoptimizing.md`). The size answer
  (§4) is a *measured number* (2.4 KB), not an argument — and it closes.
- **ASCII for spatial explanations; derive before code** (`feedback_ascii_visualization.md`,
  `feedback_line_by_line_understanding.md`).
- **Backward compatibility.** No labels ⇒ no text ⇒ the road renders byte-for-byte as today.
- **Re-read after Tiger edits.** Confirm `consts.rs` / `passes.ts` / `engine.rs` / `camera.rs` /
  `contract.rs` and the `roadside-objects` settle state at implementation start.

---

## References

| Topic | File / URL |
|-------|-----------|
| **The construction contract — font + the road label + the animation channel** | `.claude/contracts/engine-text.v1.md` |
| **The render-position + animation requirement (this revision's source)** | `.claude/resources/_requirements-text-rendering.md` |
| **Animation model — the §9 frozen set** (spring/keyframe/shape, distance-only; the evaluators text reuses) | `engine-scenery-objects.v1.md` §8; `.claude/tasks/scenery-object-animation.md` · `scenery-shape-equation.md` · `scenery-animation-keyframes.md` |
| **Determinism = pure function of `s`** (the animation's precedent: `TrackPoint.offset(s)`; scenery guar. 2) | `.claude/tasks/camera-turn-in.md` |
| Road-relative `(s, lateral)` frame — label placement | `ENGINE_FOUNDATIONS.md` §4; `packages/wasm-engine/src/track.rs` (`edge`) |
| Real-3D projection (`Camera::project`), M/V/P chain, the divide | `ENGINE_FOUNDATIONS.md` §1–§2; `packages/wasm-engine/src/camera.rs` |
| Quad-strip mesh, non-indexed `drawArrays`, 6 verts/quad, `push_quad!` | `ENGINE_FOUNDATIONS.md` §5; `packages/wasm-engine/src/macros.rs` |
| WASM-emits / JS-uploads seam; the zero-copy view (`zero_copy_pass!`) | `ENGINE_FOUNDATIONS.md` §6 |
| GLSL ES 1.00 limits, branchless shader, `sampler2D` | `ENGINE_FOUNDATIONS.md` §7/§13; `memory/feedback_shader_branching.md` |
| Depth test (D2 shipped) — per-pixel occlusion; `w=1` keeps the affine UV | `ENGINE_FOUNDATIONS.md` §9 |
| **Texturing — Foundations §12** (`NEAREST` magnification = the retro feature; atlas hazards; NPOT/`CLAMP`) | `ENGINE_FOUNDATIONS.md` §12 (carries the *WebGL PG* Ch. 5 / *ES 2.0 PG* Ch. 9 page-cites) |
| **Sprites & billboards — Foundations §13** (axial billboard; alpha-blend = back-to-front, depth-test on / write off) | `ENGINE_FOUNDATIONS.md` §13 |
| Rasterization / batching / one-atlas-one-bind; the profile method | `ENGINE_FOUNDATIONS.md` §10/§14 |
| **Sibling RFCs — billboard frame, texture path, occlusion (D2 shipped), the scenery pass template** | `.claude/tasks/roadside-objects.md` §1/§4/§5; `.claude/tasks/roadside-field.md` (opaque-`texImage2D` pioneer) |
| **The scenery substrate text parallels (live tree)** | `engine.rs:471` `emit_scenery_into`; `passes.ts:348` `SceneryPass` / `:412` `setSceneryAtlas`; `scenery.{vert,frag}.glsl`; `contract.rs` `SceneryConfig` |
| **AngelCode BMFont format** — the `.fnt` schema (chars/common/info/kernings) | `https://www.angelcode.com/products/bmfont/doc/file_format.html` |
| BMFont bakers (build-time, dev tools) | Hiero; `fontbm`; `msdf-atlas-gen --type hardmask` |
| **WASM↔JS call cost (point 4, call axis)** — calls now cheap; monomorphic beats JS-JS | `https://hacks.mozilla.org/2018/10/calls-between-javascript-and-webassembly-are-finally-fast-%f0%9f%8e%89/` |
| **WASM↔JS data marshalling (point 4, the real axis)** — linear memory = ArrayBuffer; copy into GC objects | `https://hacks.mozilla.org/2019/08/webassembly-interface-types/` |
| The per-frame WASM→JS copy this engine already had (~44 KB/frame) → zero-copy seam | `.claude/tasks/render-hotpath-simd.md`; `zero-copy-vertex-upload` (approved) |
| Zero-copy endgame — static glyph quads + shader projection | `.claude/tasks/project-in-shader.md`, `.claude/tasks/static-track-buffer.md` |
| **Cross-check research** — recommended MSDF *but named the retro-pixel carve-out this RFC now takes*; corrects §4 size, §7 copy | `.claude/research/research-font-delivery-pipeline.chatgpt.md` |
| Bitmap/SDF/MSDF technique survey (the tradeoff space) | `https://css-tricks.com/techniques-for-rendering-text-with-webgl/`; `https://www.redblobgames.com/articles/sdf-fonts/` |
| Vertex position absolute world-space | `memory/feedback_vertex_z_absolute.md` |
| Quantify-before-micro-optimizing (the §4 size number) | `memory/feedback_quantify_before_microoptimizing.md` |
| Deterministic-by-construction layout | `memory/project_*` (Core Principle 13; `PRINCIPLES.md §11`) |
