# Engine Client Contract — Text: Labels Input API (v1)

| | |
|---|---|
| **Contract** | `engine-text` |
| **Version** | `1.1.0-draft` — **REVISED 2026-07-05** (Tiger): **`CameraLabel` and the `fall` modifier are REMOVED**. Text is now **one anchor type — `RoadLabel`** (the roadside-object billboard; the `anchor` union collapses), and its animation is **reframed to mirror `engine-scenery-objects.v1`** (guarantees 12–13) — a **limited subset RESOLVED 2026-07-05** (§8): **spring + keyframe + shape, `distance`-driven only, on `heightM`/`lateral`/`elevationM`/`s`** (no oscillation / rotation / `color` / `time`), **bundled into the `text-rendering` re-plan**. The bespoke camera-anchor + fall lifecycle is **dissolved into that shared vocabulary** (a camera-attach transition + a `y` keyframe) rather than living beside it. _Prior — **1.0.0-draft**, authored 2026-06-20 from `.claude/resources/_requirements-text-rendering.md` (Tiger's render-position + animation brief): bitmap glyph billboards (the **MSDF → bitmap** decision) with two anchor types (road / camera) + a fall modifier._ This is an **in-place `1.1.0-draft` revision**, not a `…v2.md` bump: §9's file-bump rule governs a **frozen** contract, and this one is a **draft** — never frozen at `approved` — so it revises in place (the `engine-scenery-objects.v1` amendment precedent). Binds at **T3 of `text-rendering.md`**. Still a **draft — Tiger reviews**. |
| **Role** | What an OpenAPI/Swagger doc is to an HTTP API, this is to the WASM engine — the **client reference** `apps/web/app/page.tsx` codes against to declare **text labels** and bind their JS-owned **glyph atlas**. |
| **Server analog** | a `wasm.Engine` instance (`packages/wasm-engine`) |
| **Client** | `apps/web/app/page.tsx` |
| **Owner RFC** | `.claude/tasks/text-rendering.md` (§§1–9. The 1.0.0 **K = 7** plan was ST0 spike · ST1 font+seam · ST2 layout · ST3 road-anchored pass · ST4 camera-anchored · ST5 fall · ST6 scene; **1.1.0 drops ST4 + ST5** (camera + fall removed) and adds a **§8 animation phase, pending requirement engineering** — the RFC + task board are reconciled **separately** from this contract edit, see the hand-off note.) |
| **Depends on** | **`engine-scenery-field.v1.md`** (the shared `EngineConfig` envelope + the `new Engine(config)` constructor mechanics: serde boundary, `from_parts`, atomic fail-loud) and **`engine-scenery-objects.v1.md`** (the billboard + JS-owned atlas + zero-copy seam text **parallels**). Implementable now — the texture path is **shipped** (field F3 opaque `texImage2D` + the scenery sprite pass, committed `8322874`/`3b6cf2f`). |
| **Shared-envelope note** | Three contracts now describe members of one `EngineConfig` (`fields[]` · `scenery` · here `text`). The constructor envelope should factor into an **`engine-construction.v*.md`** all three reference (the field contract's §7 / objects §"Shared-envelope" flagged this). Flagged, not done. |

Engine facts verified against the working tree at HEAD (`8322874`; only `test_ext.rs` differs): `Camera::project`
is `pub`, returns `Option<(ndc_x, ndc_y, scale)>` (`camera.rs:82`); `Camera::pos`/`forward` are `pub`
fields, `Camera::right()` is **private** (`camera.rs:63`); `CAMERA_DEPTH = 1/tan(75°) ≈ 0.267949`
(`consts.rs:66`); the scenery seam text mirrors (`emit_scenery_into`, `fill_scenery_and_view`,
`max_scenery_draw_bytes`, `set_scenery`) is in `engine.rs`; `push_quad!`/`zero_copy_pass!` in `macros.rs`.
Re-verify at pickup (`feedback_renumber_grep_all_refs`).

> **1.1.0 addendum (2026-07-05, verified against the current tree).** Text rendering is **implemented on
> disk**, not a draft-only contract: `engine.rs` `set_text` / `emit_text_into` / `emit_label`, `contract.rs`
> `TextConfig` + `validate_text`, layout `geometry.rs::layout`, the `zero_copy_pass!`-generated text seam,
> and `packages/engine-binding/src/passes/text.ts` + `shaders/text.{vert,frag}.glsl`. The 1.1.0 removal of
> `CameraLabel` + `fall` therefore **deletes shipped code** (the `TextLabel::Camera` arm + `FallModifier` in
> `contract.rs`, `camera_anchor` + the camera-HUD draw group + the fall `lerp` in `emit_text_into`, their
> decode/validate paths, and the camera branch in `passes/text.ts`) — a code change tracked separately from
> this contract edit (see the code-ripple note in the session hand-off). `Camera::right` / `CAMERA_DEPTH`
> above are consequently **no longer text concerns**. The compact binary wire path already rejects `text`
> (`config_wire.rs` W4); animated text over the wire is a later, separate concern.

---

## 1. Scope

**In scope (v1):** declaring **text labels** as the `text` member of the construction config, plus binding
the JS-owned **glyph atlas** (a bitmap BMFont sheet — a hard mask, §4). A label is a **row of glyph
billboards** — one textured quad per glyph, **alpha-blended** from a mipmapped `gl.ALPHA` atlas (`NEAREST`
mag / `LINEAR_MIPMAP_LINEAR` min — coverage AA's the receding tail; `text-rendering.md` §5). **One anchor
type** — a **road label** — plus an **animation channel modelled on `engine-scenery-objects.v1`** (§8):

- **road anchor** (the only anchor) — positioned at `(s, lateral)` on the track with an `elevationM` lift,
  exactly like a roadside object (`engine-scenery-objects.v1`): the label *seems attached to a board* and
  recedes as you drive. Depth-tested, blended `depthMask(false)` like a scenery sprite — the
  **roadside-object billboard** (track `N(s)`, world-up; **no facing flip, no orientation choice** —
  backface culling is off, so the approaching driver reads it correctly).
- **animation** (§8) — a road label's geometric properties (`heightM`, `lateral`, `elevationM`, `s`, and —
  text-only — `color`) may animate through the **same shipped vocabulary as a scenery object** (closed-form
  springs, keyframe chains, idle oscillation, equation-shaped curves; guarantees 12–13 of
  `engine-scenery-objects.v1`). The **exact limited subset** text exposes is **still to be
  requirement-engineered** (§8, Open Question) — this revision reframes text onto the shared channel and
  **removes** the bespoke `camera` anchor + `fall` modifier that the shared channel subsumes.

**Out of scope (reserved — §9):** MSDF / anti-aliased / vector text (the retro-pixel decision —
`text-rendering.md` §2); runtime font/atlas generation; complex shaping (bidi, joining, ligatures) —
v1 is Latin LTR `xadvance` + an optional pair-kerning hook (this face has none); rich text / wrapping /
paragraph layout; per-glyph colour (colour is **per label**, a `u_color` uniform); a `discard` cutout variant;
multiple atlases (v1 is one sheet); accessibility (DOM concern); post-construction mutation; static VRAM
bake of glyph verts. A **camera / view-frame anchor** and the **detach-to-windshield `fall` lifecycle** were
in scope in 1.0.0 but are **removed** in 1.1.0 — road-only now; the fall is subsumed by the §8 animation
channel (a camera-attach transition + a `y` keyframe in the scenery vocabulary).

---

## 2. Lifecycle — construction-time, immutable (shared with field/scenery)

Identical to `engine-scenery-field.v1` §2 / `engine-scenery-objects.v1` §2: built **complete and
immutable** from one `new wasm.Engine(config)`; **no builder, no mutation window**. The **font table and
the label list are JS-authored** and passed in the config; at construction WASM **validates** them,
**sorts road labels by `s`** (so the per-frame visible window is a binary-search slice, like the road/
scenery), and **sizes the GL store** — all at `new()`, full parity with the road/field/scenery zero-copy
seam. Construction is **atomic**: any error throws `JsError`, no engine.

> **No layout per frame.** Glyph **layout** (string → local glyph quads, §4 *Layout*) runs **once at
> construction**, deterministically (the scenery scatter's analog). Per frame the engine only **places +
> projects** the visible labels and emits the vertex window — for **animated** labels the *placement* is
> per-frame (it resolves each animated property from the scenery-style spec, §8), but the *layout* is not.

---

## 3. Operations

Text adds **no new operation** — it extends the **shared constructor** (`engine-scenery-field.v1` §3.2)
with a `text` config member, and reuses `track_length()`. The atlas is bound JS-side, never crossing this
API (§4).

**Construction order** (extends the field's / scenery's):
1. Decode `polyline` (+`elevation`) → samples; resolve field `null` ends.
2. Validate `fields` (E1–E4), `scenery` (O1–O5), then **`text`** (T1–T7, §5), in table order, **atomic**.
3. **Lay out** each label's glyph quads (once); **sort road labels by `s`**; store the font table.
4. Size road / field / scenery / **text** GL stores; build complete.

---

## 4. Schemas

```ts
// ── Font: the BMFont sheet, transformed JS-side into a thin engine-owned record ──────────────
export interface GlyphRecord {                 // one glyph, derived from the .fnt `chars[]` entry
  id: number;                                  // codepoint (the `id` field)
  u0: number; v0: number; u1: number; v1: number;   // atlas UV rect, 0..1 (x/scaleW, y/scaleH, …); v0 = top (unflipped)
  xoffset: number; yoffset: number;            // placement offset from the pen, in atlas px (may be negative)
  width: number; height: number;               // glyph quad size, atlas px
  xadvance: number;                            // pen step after this glyph, atlas px
}
export interface FontConfig {
  scaleW: number; scaleH: number;              // atlas dimensions, px (BMFont `common.scaleW/H`)
  lineHeight: number; base: number;            // line box / baseline, px (BMFont `common.lineHeight/base`)
  glyphs: GlyphRecord[];
}

// ── Label: ONE kind — the road-anchored glyph billboard (the `anchor`/`fall` union is GONE, 1.1.0) ──
export interface RoadLabel {
  s: number;                                   // arc-length along the road (0 ≤ s ≤ track_length)
  lateral: number;                             // SIGNED metres from centreline (− left, + right; 0 = over the road)
  elevationM?: number;                         // default 0 — lift above the shoulder ground (the "attached to a board" gap)
  heightM: number;                             // label line height in metres (px→metre scale; > 0)
  color: [number, number, number];            // RGB 0..1 — the per-label tint (atlas glyphs are white)
  text: string;                                // codepoints in the font (T6); NO orient — the roadside-object billboard (scenery frame R=N(s), no flip)
  // animate?: TextAnimation;                  // §8 — RESERVED: the scenery-style animation set (spring/keyframe/oscillation/shape), limited subset pending requirement engineering
}
export type TextLabel = RoadLabel;             // one kind (was RoadLabel | CameraLabel); alias kept for call-site stability

export interface TextConfig { font: FontConfig; labels: TextLabel[]; }

// EngineConfig (shared) gains one optional member:
export interface EngineConfig {
  polyline: string; elevation?: string | null;
  fields?: FieldSpan[]; scenery?: SceneryConfig;
  text?: TextConfig;                           // absent ⇒ no text (byte-identical baseline, §6.1)
}
```

```rust
#[derive(serde::Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GlyphRecord {
    id: u32, u0: f32, v0: f32, u1: f32, v1: f32,
    xoffset: f32, yoffset: f32, width: f32, height: f32, xadvance: f32,
}

#[derive(serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontConfig { scale_w: f32, scale_h: f32, line_height: f32, base: f32, glyphs: Vec<GlyphRecord> }

// 1.1.0: the `#[serde(tag = "anchor")]` union collapses to ONE struct — a road label. NO Camera variant,
// NO `FallModifier`. `deny_unknown_fields` is legal again (a plain struct, not an internally-tagged enum),
// so a stray key throws — the field/scenery decode convention.
// (Live tree: `text` decodes via the hand-rolled `decode.rs`, the `scenery` precedent — NOT serde; the derive
//  shown here is the schema of record. The removal deletes the enum's `Camera` arm + `FallModifier` from
//  `contract.rs` and their decode/validate/emit paths — see §8 and the code-ripple note.)
#[derive(serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoadLabel {
    s: f32, lateral: f32, #[serde(default)] elevation_m: f32, height_m: f32,
    color: [f32; 3], text: String,   // no orient: the roadside-object billboard (scenery frame, no flip)
    // animate: Option<TextAnimation>,   // §8 — RESERVED: scenery-style animation, limited set pending requirement engineering
}

#[derive(serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextConfig { font: FontConfig, labels: Vec<RoadLabel> }
// EngineConfig gains: #[serde(default)] text: Option<TextConfig>
```

**Layout (the px→metre model — `text-rendering.md` §1).** Each label lays out **once** at construction:
walk the string, pen cursor in atlas px, place each glyph's quad from its `GlyphRecord`, scale px→metre by
`mpp = heightM / lineHeight`. UV rect is the glyph's `(u0,v0,u1,v1)`. Vertical: a glyph spans
`[yoffset, yoffset+height]` px **down** from the line top, and `(base − y_px)` px above the baseline; the
baseline is the label's vertical origin. Blank glyphs (space) advance the pen, emit no quad. No kerning
table here (`kernings: []`) — pure `xadvance` accumulation; an optional pair-kern hook is reserved.

**Atlas (JS-owned, never crosses this API).** One bitmap sheet — the **hard mask** PNG
(`apps/web/public/minecraft_atlas.png`: 256², binary alpha {0,255}, white glyphs). Uploaded by the client
via the scenery loader pattern, but **`gl.ALPHA`** (1-channel coverage, ¼ VRAM ≈ 64 KB) + **mipmaps**:
straight alpha, `CLAMP_TO_EDGE`, **`NEAREST` mag** (crunchy up close) / **`LINEAR_MIPMAP_LINEAR` min**
(clean, shimmer-free far — a coverage mask mipmaps correctly, unlike MSDF). The 256² atlas is POT, so
`generateMipmap` is legal. The fragment samples `.a` as **coverage** and **alpha-blends** it tinted by
`u_color` (`gl_FragColor = vec4(u_color, coverage * fade)`), with a far distance-fade (§5).

### Camera anchor & fall — REMOVED (1.1.0, 2026-07-05)

The 1.0.0 **camera / view-frame anchor** (`x,y` NDC + `z` depth, always-on-top windshield HUD) and the
**`fall` modifier** (a road label detaches → attaches to the camera front → `y`-lerps down the glass) are
**removed**. Text is **road-anchored only**. The motion the fall expressed — a camera-attach transition
plus a `y` tween — is exactly a first-class case of the scenery-style animation channel (§8), so it is
**subsumed** there (an `s`/anchor transition + a `y` keyframe in the scenery vocabulary) rather than
hardcoded here, once §8's limited set is requirement-engineered. Consequence: text no longer needs the
`Camera::right` exposure the camera anchor required — a road label uses the **track** frame `N(s)`.

---

## 5. Errors (fail-loud — Core Principle 3)

Every error **throws `JsError` at `new Engine(...)`**, atomic, never deferred. **Structural** (missing
`font`, wrong type, unknown key) throws first. **Domain (T1–T7)** in table order. All are build-time author
errors (`feedback_build_time_input_not_untrusted`) — caught loud, no runtime recovery.

| # | condition | message shape |
|---|---|---|
| T1 | `font`: `scaleW/scaleH/lineHeight ≤ 0`, or `base < 0`, or `NaN` | `text font: scaleW/scaleH/lineHeight > 0, base ≥ 0` |
| T2 | a `glyphs[]` entry: a `u/v` outside `[0,1]`, `u0 ≥ u1` / `v0 ≥ v1`, `width/height < 0`, or `NaN` | `text glyph {id}: UV out of [0,1] / bad rect / NaN` |
| T3 | a duplicate glyph `id` | `text glyph: duplicate id {id}` |
| T4 | a label `heightM ≤ 0`/`NaN`; or `color` outside `[0,1]`/`NaN` | `text label {i}: heightM > 0, color in [0,1]` |
| T5 | a label: `s < 0`, `> track_length()`, or `NaN`; `lateral`/`elevationM` `NaN` | `text label {i}: s {s} out of [0, {len}] / NaN` |
| T6 | a label's `text` contains a **codepoint with no glyph** in the font | `text label {i}: codepoint {cp} not in font` |
| T7 | `text.labels` is empty **and** `text.font` is present (an empty label set with a font is a likely mistake) — **WARN, not throw** (advisory; an empty set is legal = byte-identical baseline) | *(no throw; §6.1 holds)* |
| — | *(animation-validation errors land with §8's animation phase: a `TEXT_ANIM` analogue [spring/keyframe — finite `from`, response > 0, keyframes 1..8 strictly ascending] + a `TEXT_SHAPE` analogue [O10 — spelling / single-channel / `t`-pairing / domain]; **no `SCENERY_OSC` analogue** — oscillation is cut)* | |

*(T7 is intentionally non-fatal — `text` absent and `text` present-but-empty both reproduce the baseline
6.1; the row documents the no-op, it does not gate.)*

---

## 6. Behavioural guarantees (what the client may rely on)

1. **Byte-identical baseline.** `text` absent (or `labels: []`) ⇒ road + field + scenery bytes/pixels are
   byte-for-byte today's; the text pass emits nothing and its draws are skipped (the pass is gated on
   `max_text_draw_bytes() > 0`, the scenery-parity pattern — no text ⇒ no program compiled).
2. **Determinism + immutability** (Core Principle 13). The engine's output is a pure function of
   `(track, font, labels, player_s)` — **no wall-clock, no randomness, no iteration-order dependence** — so
   at any player position the whole scene is fully determined and **`cargo test`-able** (emit at a fixed `s`,
   assert the vertex window). The font + labels are **fixed at construction** (no mutation path). **Animation
   (§8) inherits the scenery determinism split verbatim** (`engine-scenery-objects.v1` guarantee 2): a
   **distance**-driven property stays pure in `player_s` (scrub-exact); a **time**-driven or **oscillation**
   property additionally depends on the runtime `self.time` / arm-history — the one carve-out, FACT-gated
   given that history. Which of these text exposes is §8's requirement-engineering call.
3. **Single-sourced projection** (Core Principle 2). A road label projects through the *one* `Camera::project`
   from `C(s)+N(s)·lateral` — **no second projection / perspective-divide in JS or a duplicated path in Rust**;
   the engine never re-implements the divide. (With the camera anchor removed, text needs **no `Camera::right`
   exposure** — that was the camera-anchor's only consumer; road labels use the track frame `N(s)`.)
4. **Depth / occlusion.** A road label is **depth-tested** but **writes no depth**
   (`gl_Position.z = depthNdc(a_scale)`, `w=1`; `depthMask(false)` — like a scenery sprite), so it is
   occluded by hills/scenery per-pixel and draws **back-to-front** within the transparent group (s-sorted,
   cheap) — identical to a scenery object. (No always-on-top HUD path any more — the camera anchor is gone.)
5. **Alpha-blend, white-mask tint** (`text-rendering.md` §5). `gl.ALPHA` + mipmaps (`NEAREST` mag /
   `LINEAR_MIPMAP_LINEAR` min), straight alpha, `CLAMP_TO_EDGE`. The fragment reads `.a` as **coverage**
   and blends it tinted by `u_color`: `gl_FragColor = vec4(u_color, texture2D(u_atlas, uv).a * fade)` —
   **branchless, no `discard`** (binary level-0 alpha keeps edges crunchy up close; the mipmapped coverage
   AA's the far tail). No `median3`/`fwidth`.
6. **Render order.** `road → field → {scenery + text} back-to-front`. Road-anchored text and scenery are
   **both** blended with `depthMask(false)`, so they share the one transparent group and draw
   **back-to-front** together (each is s-sorted ⇒ the order is cheap — Foundations §13). Like scenery, the
   text pass draws **after the field's horizon sky-overpaint** so glyphs over a crest survive it (the
   scenery-objects §6.4 hazard). (The former dead-last always-on-top camera pass is removed.)
7. **Road anchor = the scenery-object model** (`engine-scenery-objects.v1` §6.7). `base = C(s) + N(s)·lateral`,
   `base.y = sample(s).center.y + elevationM` (default 0 = on the ground; positive lifts it onto a "board").
   The quad is a **vertical roadside-object billboard** — the scenery sprite frame **verbatim**: horizontal
   axis = the **track normal `N(s)`**, vertical = world-up `(0,1,0)`, same UV winding. **No facing flip, no
   mirror care** — backface culling is off, so the approaching driver reads the glyph row correctly (`u0`
   lands screen-left). **Camera-independent** — it uses the *track* frame, **not** `Camera::right`; the
   sign foreshortens and angles on a bend. UV is perspective-correct (`÷scale`), so the sign seen obliquely
   shows no diagonal artifact.
8. **Animation = the scenery-object model — FROZEN set, lands with the text-rendering re-plan** (§8;
   `engine-scenery-objects.v1` guarantees 12–13). **No `animate` field ships in 1.1.0**, so *today* a label
   is its constant (byte-identical baseline, 6.1) — the only thing this guarantee lets a client rely on now.
   The **resolved set** (Tiger 2026-07-05): **spring + keyframe + shape** channels, **`distance`-driven
   only**, on **`heightM` / `lateral` / `elevationM` / `s`** — **no oscillation, no rotation, no animated
   `color`, no `time` driver** (§8). Because it is distance-only it stays a **pure function of `player_s`**
   (§6.2 intact, no trigger store), **reusing** the engine's pure evaluators (`eval_chain` / `eval_expr`),
   not a text-specific path. It lands via the re-planned `text-rendering.md`'s **animation phase**, bumping
   the contract to **1.2.0**.
9. **Camera anchor + fall — removed, subsumed by §8** (1.1.0, 2026-07-05). The 1.0.0 windshield HUD and the
   detach-to-camera `fall` lifecycle are gone. The fall's motion — a road → camera-attach transition plus a
   `y` tween — is a **first-class case of the §8 animation channel** (an `s`/anchor transition + a `y`
   keyframe in the scenery vocabulary), so it will be **expressed there** if the requirement-engineered set
   admits it, not re-implemented as a bespoke lifecycle. The `Camera::right` exposure the anchor required is
   **no longer needed** (6.3).

---

## 7. Reference client — the `page.tsx` call site

The font table is parsed **JS-side** from the `.fnt` into the thin engine record; labels are explicit:

```tsx
// JS parses the BMFont .fnt → the thin engine record (engine isn't coupled to the .fnt schema):
const fnt  = await (await fetch("/minecraft_fnt.json")).json();
const font = {
  scaleW: fnt.common.scaleW, scaleH: fnt.common.scaleH,
  lineHeight: fnt.common.lineHeight, base: fnt.common.base,
  glyphs: fnt.chars.map((c) => ({
    id: c.id,
    u0: c.x / fnt.common.scaleW,           v0: c.y / fnt.common.scaleH,
    u1: (c.x + c.width) / fnt.common.scaleW, v1: (c.y + c.height) / fnt.common.scaleH,
    xoffset: c.xoffset, yoffset: c.yoffset, width: c.width, height: c.height, xadvance: c.xadvance,
  })),
};

let engine;
try {
  engine = new wasm.Engine({
    polyline: atob(POLYLINE), elevation: atob(ELEVATION),
    fields:  [{ start: 0, end: null, side: wasm.Side.Both, width: Infinity, textureId: 0 }],
    text: {
      font,
      labels: [
        // a road sign on a board (lifted); §8 animation would attach here once its set is defined:
        { s: 300, lateral: 6, elevationM: 3, heightM: 2.5, color: [1, 1, 1], text: "TIGER" },
        // another board-sign along the road (the same roadside-object billboard):
        { s: 800, lateral: 0, elevationM: 0.1, heightM: 1.5, color: [1, 0.9, 0.2], text: "SLOW" },
        // a label over the road, lifted onto a gantry:
        { s: 1200, lateral: 0, elevationM: 5.5, heightM: 2, color: [1, 1, 1], text: "INTERACTIVE RESUME" },
      ],
    },
  });
} catch (e) {
  console.error("Failed to build engine / text:", e);
  return;                                            // fail-loud: a bad config never starts the loop
}
```

**Atlas setup — bind the one glyph sheet** (JS-owned RGBA hard mask; identical to `setSceneryAtlas`):

```js
// RoadRenderer.setTextAtlas(bitmap):
const blob   = await (await fetch("/minecraft_atlas.png")).blob();
const bitmap = await createImageBitmap(blob, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
const tex    = gl.createTexture();
gl.bindTexture(gl.TEXTURE_2D, tex);
gl.texImage2D(gl.TEXTURE_2D, 0, gl.ALPHA, gl.ALPHA, gl.UNSIGNED_BYTE, bitmap);  // ALPHA: 1-ch coverage, ¼ VRAM (≈64 KB); shader reads .a, colour from u_color
gl.generateMipmap(gl.TEXTURE_2D);                                              // 256² POT → legal; a coverage mask mipmaps correctly
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);           // glyph rects → no REPEAT
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR); // clean, shimmer-free far
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);              // crunchy up close
```

`RoadRenderer.render(engine, timestamp)` stays the single entry — the text pass rides inside it: the
**road-anchored** blend pass in the transparent group (back-to-front with scenery, 6.6).

---

## 8. Animation — mirrors `engine-scenery-objects.v1` (limited set — RESOLVED 2026-07-05, bundled into the text-rendering re-plan)

**Status: the set is FROZEN** (Tiger's rulings, 2026-07-05). Text animates the way a scenery object does,
reusing `engine-scenery-objects.v1`'s **shipped, closed-form** evaluators (guarantees 12–13) — restricted to
the subset below. It is **bundled into the re-planned `text-rendering.md`** (not a separate RFC); the schema
+ a contract version bump (**→ 1.2.0**) land as that RFC's **animation phase** is implemented.

**The frozen set:**

| axis | IN | OUT (reserved — §9) |
|---|---|---|
| **channels** | **spring** (approach-triggered `from → to`) · **keyframe chain** (`(value,velocity)` momentum) · **shape** (`y = f(t \| position)` equation / parametric) | **oscillation** — the idle LFO; cut (it was text's only *forced* wall-clock) |
| **properties** | **`heightM`** (≈ scenery `scale`) · **`lateral`** · **`elevationM`** · **`s`** (travel) | **`color`** (cut) · **rotation** (N/A — a road label is locked to the scenery frame `N(s)`, no yaw/pitch/roll) |
| **driver** | **`distance` ONLY** — every property a pure fn of `player_s` | **`time`** (cut — no wall clock) |

- **shape ⇒ the positional trio only.** Like scenery, `shape` drives `{s, lateral, elevationM}` (never
  `scale`), so **`heightM` is spring/keyframe only**. **Single-channel per prop** (a shaped prop can't also
  spring — the scenery O10 rule). **Two shaped props on one `t` track = a parametric path** (`lateral = t` +
  `elevationM = f(t)` arcs a label along an authored curve as you approach) — via the pure `expr.rs::eval_expr`.
- **Distance-only is the determinism win.** With oscillation + the `time` driver out, text animation is a
  **pure function of `player_s`** — scrub-exact, **§6.2 determinism fully intact**, and it needs **no
  per-label trigger store** and **no wall-clock carve-out** (the scenery `arm/reconcile` machinery is not
  replicated). `time`, `oscillation`, `rotation`, and animated `color` stay **reserved** (§9), additive later.
- **The fall does not return.** The 1.0.0 fall attached to the **camera** anchor (removed) — with no
  windshield to attach to, it can't be reconstructed. The nearest road-only echo is a keyframe on
  `elevationM`/`s` (the sign drops/slides in road space); whether to author one is content, not schema.

**Reuse verdict (signatures reproduced against the live engine, 2026-07-05).** The two IN-channel evaluators
— `eval_chain` (`spring.rs:136`, spring + keyframe) and `eval_expr` (`expr.rs:462`, shape) — are **pure
scalar functions** `(spec, driver_scalar) → f32` with **no `SceneryObject` dependency**; text calls them
**as-is**. Distance-only means the scenery weld's `time` half (`self.scenery_triggers`,
`arm/reconcile_time_triggers` `engine.rs:808`/`:846`) is **not needed**, and `eval_oscillation` is **not
called**. The remaining work is a **forked `resolve_prop`** (distance branch + shape branch, no trigger
store) decoupled from `&SceneryObject` (`engine.rs:1303`), plus the model fields + decode + validate + the
`s_reach` cull widening (`spring.rs:176`) for an animated `s`. The emit injection point already exists —
`emit_label` takes `base: Vec3` as a computed argument.

**Where it lands.** The animation schema (a text `TextAnimation`/`TextShape` mirroring scenery's
`SceneryAnimation`/`SceneryShape`, restricted to the frozen set) + the emit integration are the **animation
phase of the re-planned `text-rendering.md`**; the contract bumps to **1.2.0** at that phase's T3. Until then
`text` carries no animation field — a label is its constant (byte-identical baseline, 6.1).

---

## Appendix A. Renderer-facing surface (informative — RFC ST3 + the §8 animation phase, not the client contract)

Non-normative; mirrors the scenery seam. Internal, not client-facing:

```rust
pub const TEXT_FLOATS_PER_VERTEX: usize = 5;   // [ndc_x, ndc_y, scale, uScaled, vScaled] — the scenery layout, verbatim
struct GlyphQuad { /* local, em/px → metre: corner offsets + UV rect */ }       // built once at construction (layout)
struct Label { /* road placement (s, lateral, elevationM, heightM), color, [§8 animation specs], laid-out GlyphQuads */ }

pub fn text_buffer(&self) -> Vec<f32>;          // pure &self emit — cargo-test byte-identical seam (the FACT seam)
pub fn fill_text_and_view(&mut self) -> js_sys::Float32Array;   // PRODUCTION zero-copy view (reused scratch)
pub fn max_text_draw_bytes(&self) -> usize;     // sized from the glyph count at construction
pub fn fill_text_buffer(&mut self) -> usize;    // cargo-test twin (refill the reused vbuf, return float count)
// (one draw group now — the road-anchored blend pass; the camera-anchored group is removed with the anchor)
```

- **Place + emit (per visible label):** `base = C(s)+N(s)·lateral`, `base.y = sample(s).center.y +
  elevationM`; `R = N(s)` (track normal — the scenery sprite frame, no flip), `U = (0,1,0)`. Then per glyph:
  corner `= base + R·(penX+gx)·mpp + U·((base_line−gy)·mpp)`; `Camera::project`; emit
  `[ndc_x, ndc_y, scale, u·scale, v·scale]` ×6 via `push_quad!`. `mpp = heightM/lineHeight`. **Animated
  properties** (§8) resolve into `s`/`lateral`/`elevationM`/`heightM`/`color` *before* projection — the
  scenery `resolve_prop` pattern, feeding `emit_label`'s already-computed `base: Vec3` argument — so
  animation moves the values corners project to, **not** the vertex layout or the object count.
- **Program:** vertex = the scenery vertex shader verbatim (pass-through NDC + `depthNdc(a_scale)`, `w=1`);
  fragment = `gl_FragColor = vec4(u_color, texture2D(u_atlas, v_uv/v_scale).a * fade);` (coverage blend +
  far distance-fade — branchless, no `discard`). The (single, road-anchored) pass: `BLEND` on,
  `depthMask(false)`, back-to-front within the transparent group.
- **Sizing:** `max_text_floats = Σ visible-glyph-cap · 6 · 5`; road labels s-sorted → binary-search window.
  JS pre-allocs at `max_text_draw_bytes()`, then per frame `bufferSubData(0, fill_text_and_view())`.

---

## 9. Versioning & reserved extensions

- **Additive-only** — absent `text` reproduces today exactly (6.1); absent an animation spec, a label is
  its constant (6.1).
- **Reserved (post-T3):** within the **§8 animation set** — now **RESOLVED** (spring + keyframe + shape,
  distance-only, on `heightM`/`lateral`/`elevationM`/`s`) and **bundled into the `text-rendering` re-plan** —
  the cut axes stay out (additive later): **oscillation, rotation, the `time` driver, animated `color`**;
  plus MSDF/AA/vector text (a *second* font path, not a replacement);
  runtime font/atlas generation; multiple atlases (`atlases[]` + per-label `atlasId`); pair-kerning;
  rich text / wrapping / multi-line; per-glyph colour; a **`discard` cutout variant** + **coverage-preserving
  mips** (v1 blends a plain mip chain + a far distance-fade, accepting minor gutter-bleed at tiny sizes);
  static VRAM bake; post-construction mutation; accessibility DOM-overlay mirror.
- **Removed in 1.1.0** (not merely reserved): the **camera / view-frame anchor** and the **`fall` modifier** —
  road-only now; the fall's motion is subsumed by §8.
- A breaking change bumps the file (`…v2.md`); the old version stays for calibration.

---

## References

| Topic | Source |
|---|---|
| Owner RFC: format, layout, render pass, road anchor | `.claude/tasks/text-rendering.md` §§1–9 |
| **Animation model** (spring/keyframe/oscillation/shape) — the §8 template + per-channel cost | `engine-scenery-objects.v1.md` §6 guar. 12–13; `.claude/tasks/scenery-object-animation.md` · `scenery-idle-oscillation.md` · `scenery-shape-equation.md` · `scenery-animation-keyframes.md` |
| The requirement this contract realizes (render position + animation brief) | `.claude/resources/_requirements-text-rendering.md` |
| **Shared constructor + envelope** (serde boundary, `from_parts`, atomicity, `EngineConfig`) | `.claude/contracts/engine-scenery-field.v1.md` §2/§3.2/§4/§5 |
| **The billboard + atlas + zero-copy seam text parallels** (NEAREST/CLAMP loader, draw order, sizing) | `.claude/contracts/engine-scenery-objects.v1.md` §4/§6/§7/Appendix A |
| Road-relative `(s, lateral)` frame; `Camera::project` (the single projection source) | `ENGINE_FOUNDATIONS.md` §4, §1–§2; `camera.rs:82` |
| Camera basis (`right()` was the camera anchor's only consumer — **not needed** after 1.1.0; road labels use `N(s)`) | `packages/wasm-engine/src/camera.rs:34-69` |
| Depth hook (`a_scale`, `w=1`, `depthNdc`); render order (sky-overpaint) | `ENGINE_FOUNDATIONS.md` §9; `engine-scenery-objects.v1.md` §6.4 |
| Texturing — atlas / NPOT-`CLAMP` / `NEAREST` magnification = the retro feature | `ENGINE_FOUNDATIONS.md` §12 |
| Sprites & billboards — alpha-blend (back-to-front; depth-test on, write off) | `ENGINE_FOUNDATIONS.md` §13 |
| Determinism split (distance pure-in-`s` vs time/oscillation wall-clock carve-out) — §8 inherits it | `engine-scenery-objects.v1.md` guarantee 2/12; `.claude/tasks/camera-turn-in.md` |
| Zero-copy upload seam text mirrors | `.claude/tasks/zero-copy-vertex-upload.md`; `engine.rs` (`fill_scenery_and_view`) |
| Build-time input ⇒ ADVISORY decode failures; branchless fragment (coverage blend, no `discard`) | `memory/feedback_build_time_input_not_untrusted.md`; `memory/feedback_shader_branching.md` |
