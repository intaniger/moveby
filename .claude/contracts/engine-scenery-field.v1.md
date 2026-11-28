# Engine Client Contract — Scenery: Field Input API (v1)

| | |
|---|---|
| **Contract** | `engine-scenery-field` |
| **Version** | `1.1.0-draft` — **AMENDED 2026-06-23** (`scenery-atlas-cells.md`, additive in place, **OQ1=(a) resolved 2026-07-05**): a field span may **optionally** source its ground from a **cell (or `cellSpan` multi-cell block) of the shared atlas** — tiled by shader **`fract()`** into the ½-texel-inset sub-rect — **beside** the existing `texture_id` registered-`REPEAT`-tile path (which stays **byte-identical**). So multiple ground types **no longer *require* multiple texture files** (the registry becomes one option, not the only way). ⚠ An atlas sub-rect **cannot hardware-`REPEAT`** in WebGL-1 (§4), so atlas-cell ground is **`NEAREST` / no-mips** — **trading away this contract's shipped far-ground mip anti-shimmer**. Whether the *recommended* scene adopts it (full one-atlas / one-sampler / one-bind unification, dropping the registry) **vs** keeps the mipmapped `texture_id` tiles is the amender RFC's **lead OQ1 — Tiger's visual call**. This amendment **binds under OQ1 (a)/(b′)** (atlas-cell ground as the default, or as a non-default capability) and **REVERTS — is discarded before T3 — under OQ1 (b)** (field out of scope, mips kept; only the objects `1.2.0` change lands), so the field contract never carries an unbuilt, un-recommended mode. New **E5** (atlas-cell block fits the grid) + **guarantee 9**. Binds at T3 of `scenery-atlas-cells.md`. _Prior — **1.0.0-draft revised 2026-06-12 (construction-time model)**: field declarations + polyline/elevation move into the `new Engine(config)` constructor (Tiger's call — supersedes the `scenery_add_field` builder + its DECLARING→RENDERING lifecycle); 2026-06-11 colour→tiling texture; 2026-06-12 OQ resolutions (auto-width `Infinity` · mipmapped `NEAREST` mag + `LINEAR_MIPMAP_LINEAR` min · multi-texture via per-field `texture_id`). **The "serde config object" framing is itself stale — serde was removed by `engineconfig-decoder` `529e462`; the config is now decoded by the hand-rolled `decode.rs` (js-sys).** Binds at T3 of `roadside-field.md`; frozen at that RFC's `approved`._ |
| **Role** | What an OpenAPI/Swagger document is to an HTTP API, this is to the WASM engine: the **client-side reference** `apps/web/app/page.tsx` codes against. The 2026-06-12 model means it now documents the **engine constructor** — field declarations ride in its config — not just a field-add call. *Scope note:* the constructor (polyline/elevation) is **engine-wide infrastructure** that `roadside-objects` / `text-rendering` will reuse; it lives here because the field declarations motivated it. If reuse pressure grows, split the constructor into an `engine-construction.v*.md` and have this contract own only the `fields[]` member — flagged, not done. |
| **Server analog** | a `wasm.Engine` instance (the wasm-bindgen class — `packages/wasm-engine`) |
| **Client** | `apps/web/app/page.tsx` (the only production client today) |
| **Owner RFC** | `.claude/tasks/roadside-field.md` (§§2–4 carry the geometry + texture design; **K = 3**: F1 construction-config constructor · F2 emit · F3 texture + render) |
| **Sequencing** | implemented **after `zero-copy-vertex-upload` is approved** (Tiger, 2026-06-10) — landed both layers (`fe81149`+`4950d58`). F1 **adds two Rust deps** — `serde` (+derive) + `serde-wasm-bindgen` — for this config boundary **only** (a one-time, cold construction path; the per-frame upload + texture paths stay raw — §6.6) |

All engine facts cited below were verified against the live tree on **2026-06-12** (depth-test
`da340ad` + hills `9416c1d` landed; zero-copy both layers committed `fe81149`+`4950d58`;
`cargo test` 46/46). Anchors cite the worktree at verification time and carry their nearest
symbol; re-verify at pickup (`feedback_renumber_grep_all_refs`).

---

## 1. Scope

**In scope (v1):** the **engine construction config** — building the engine from its **polyline**
(+ optional **elevation**) **and** declaring **textured ground field** spans, both as members of
**one config object passed to `new Engine(config)`** — plus the one query (`track_length`). A field
is geometry of **zero vertical extent**: it lies in the ground plane at the road-crown height,
**surfaced with a tiling ground texture** (the JS-owned, JS-bound image — §4). **Multiple ground
textures** are selectable per span via `texture_id` (grass / dirt / paddy — §4; no longer reserved).
**No trees, no vertical objects** (Tiger's explicit constraint — billboards are
`roadside-objects.md`); **no per-span colour** — the field's appearance is the texture itself (a
per-span tint multiply is reserved — §9).

**Since v1.1** (`scenery-atlas-cells.md`, additive, **OQ1=(a) resolved 2026-07-05**): a span may **optionally** source
its ground from a **cell (or `cellSpan` multi-cell block) of the shared atlas** — tiled by shader
`fract()` into the inset sub-rect, **`NEAREST` / no-mips** — **instead of** a registered `texture_id`
`REPEAT` tile, so multiple ground types **no longer require multiple files**. A `texture_id` span is
**unchanged, byte-identical** (mipmapped `REPEAT` tile). The cost — atlas-cell ground gives up the
far-ground mip anti-shimmer (an atlas sub-rect cannot hardware-`REPEAT`, §4) — and whether the
recommended scene adopts it is the amender's **lead OQ1** (Tiger's visual call); the contract just adds
the option.

**Out of scope (reserved — §9):** billboards, assets, atlases, scatter (`scenery_add_asset` /
`scenery_add_span` / `scenery_span_add_asset` / `scenery_finalize` — the `roadside-objects.md` §3
family), banding / row striping, per-span ground-elevation offsets, **post-construction span
mutation** (the engine is immutable once built — a v2 setter would lift this), collision, animation.

---

## 2. Lifecycle — construction-time, then immutable

The 2026-06-12 model **collapses the old DECLARING→RENDERING state machine.** The engine is built
**complete and immutable** from one config object; there is no builder, no `finalize`, no
declarations-close window.

```
   const engine = new wasm.Engine(config)
               │  fail-loud: THROWS JsError — no engine on a bad config
               │   • structural  — serde: missing/mistyped config keys
               │   • domain      — E1–E4: field-span validation (§5)
               │  atomic: any error yields NO engine (no partial state)
               ▼
   ┌────────────────────────────────────┐
   │  RENDERING — the engine is COMPLETE │   track_length()  legal (pure query)
   │  and IMMUTABLE                      │   render(engine, t)  each frame
   └────────────────────────────────────┘
```

- **No builder, no `finalize`, no declarations-close.** Fields are **construction parameters**,
  validated once at `new`, immutable thereafter. The old `DECLARING` phase, the **E5 "declarations
  closed"** error, and the "first frame closes declarations" renderer rule are **all gone** — there
  is no mutation window to close, so the failure modes they guarded cannot occur.
- **Static sizing falls out for free.** Because the fields are known at construction — *exactly when*
  the road's `max_floats` is computed (`lib.rs:140`) — the field GL store **and** the reused
  `field_vbuf` are both sized at `new()`. This is **true parity** with the road's zero-copy seam
  (`fill_and_view`), with **no cold-path reservation** — it dissolves the "the field can't reserve at
  construction" caveat the post-construction model carried.
- **Atomic construction.** Any error (structural or domain) throws and yields **no engine** — there
  is no partially-built state to leak.
- **Immutable after `new`.** A post-construction span setter (re-introducing a growable store) is a
  **reserved v2 extension** (§9) — lifting an immutability restriction is additive, never breaking.

---

## 3. Operations

### 3.1 `track_length`

| | |
|---|---|
| operationId | `track_length` |
| Kind | **query** — pure `&self`, mutates nothing (CQS, Core Principle 2 row) |
| TypeScript | `track_length(): number` |
| Rust | `pub fn track_length(&self) -> f32` |
| Returns | total **horizontal arc length** of the loaded track, in metres — the upper bound of every field-span `end` |
| Throws | never — a constructed `Engine` always has a closed samples table |
| Since | v1 |

**Semantics.** The samples table's explicit closing endpoint —
`self.samples[self.samples.len() - 1].arc_length` (the expression `emit_into` uses as `track_end`,
`lib.rs:266`). The **arc-length ruler** (horizontal centreline distance, Foundations §4), *not*
`surface_length` (the slant/dash ruler). **Constant for the engine's lifetime** (the table is built
once) — cacheable. With the construction-time model the **common whole-track case no longer needs
it** (use the `end: null` sentinel, §3.2); it remains for finite sub-spans declared by position math.

```js
const trackLength = engine.track_length();   // e.g. ≈ 27 000 for the deployed polyline
```

### 3.2 the constructor — `new Engine(config)`

| | |
|---|---|
| operationId | `new` (the `#[wasm_bindgen(constructor)]`) |
| Kind | **factory** — builds the engine or **throws** `JsError` (fail-loud, §5); replaces the old `from_polyline` static **and** the `scenery_add_field` builder |
| TypeScript | `new (config: EngineConfig)` |
| Rust (JS boundary) | `#[wasm_bindgen(constructor)] pub fn new(config: JsValue) -> Result<Engine, JsError>` — `serde_wasm_bindgen::from_value(config)` → delegates to the Rust-native core builder |
| Rust (core, test seam) | `pub fn from_parts(encoded: &str, elevation: Option<&str>, fields: Vec<FieldSpan>) -> Result<Engine, JsError>` — **plain impl, NOT wasm-bindgen-exported**, so the native `cargo test` suites build engines without a JS runtime (serde never enters the test path) |
| Since | v1 |

**Config members** (the `EngineConfig` object — §4 schema)

| name | type | required | description |
|---|---|---|---|
| `polyline` | `string` | **yes** | Google-encoded polyline (the geometry). Empty / <2-point ⇒ throws (no engine on a bad track) |
| `elevation` | `string \| null` | no (`null`) | encoded elevation channel; `null`/absent ⇒ today's flat road |
| `fields` | `FieldSpan[]` | no (`[]`) | the textured-ground declarations; absent/`[]` ⇒ road only (byte-identical baseline, §6.1) |

**`FieldSpan` member** (one ground span — §4 schema)

| name | type | units | domain | description |
|---|---|---|---|---|
| `start` | `number` | m | `0 ≤ start < end` | where the span begins (arc-length ruler, §3.1) |
| `end` | `number \| null` | m | `start < end ≤ track_length()`, **or `null`** | where it ends — **half-open `[start, end)`**. **`null` (or absent) = "to track end"**, resolved by the constructor *after* it decodes the polyline (solves the can't-call-`track_length()`-before-the-engine-exists problem) |
| `side` | `Side` | — | `Left \| Right \| Both` | which side(s), in driving direction |
| `width` | `number` | m | `> 0`, finite **or `Infinity`** | lateral extent **outward from the road edge** (`TRACK_HALF_WIDTH = 4.0`, `track.rs:17`). `Infinity` = **auto-width** (over-extend, GPU-clip to the screen edge, capped to the depth window — RFC §3). On a sharp **climbing** bend the auto-width edge folds and can leave horizon-line gaps; **F3's per-frame horizon backstop** (ground base-coat below `horizon_ndc_y()`, sky overpainted only above) covers them — no sky wedge shows (RFC §3 step 7b) |
| `texture_id` | `number` | — | `≥ 0` (default `0`) | **which bound ground texture** surfaces this span (grass / dirt / paddy — §4). An opaque index into the renderer's JS texture registry; absent ⇒ `0`. The `id → texture` mapping is a **renderer setup obligation**, not validated here (like the POT rule). Used when `sprite` is **absent** (the file path). |
| `sprite` | `number \| null` | — | `0 ≤ sprite < cols*rows`, or absent | **(v1.1)** the **shared-atlas cell index** for this span's ground tile. **Present ⇒ atlas-cell mode** (the span samples the shared atlas, `fract()`-tiled into the cell's inset sub-rect, `NEAREST`/no-mips — §4); **absent ⇒ `texture_id` file mode** (unchanged). The two are **mutually exclusive** per span. |
| `cellSpan` | `[number, number]` | — | each `≥ 1`, block fits the grid (E5); default `[1, 1]` | **(v1.1)** the multi-cell block size for `sprite` (the objects' `cellSpan` twin) — the ground tile spans an `sc × sr` block, UV = the block's outer rect, outer edges inset only (§4). Ignored when `sprite` is absent. |

`NaN` in any numeric parameter → throws. The span carries **no colour** — its surface is the bound
ground texture (§4).

**Construction semantics** (the order the constructor runs)

1. **Decode** `polyline` (+`elevation`) → the samples table; **empty ⇒ throw** (`lib.rs:135-139`).
2. **Resolve** each field's `end: null` → `track_length()` (now known).
3. **Validate** the fields **E1–E4** in table order (§5), **atomic** — any failure throws, no engine.
4. **Store** fields sorted by `start`; **size** the road `vbuf` *and* the `field_vbuf` + GL stores —
   all static, all at construction (§2).

**Field semantics** (unchanged by the model flip)

- Paints ground at `y = sample(s).center.y` — the **flat-shoulder proxy** (the engine renders no
  true terrain; RFC standing OQ).
- **Surfaced with the span's `texture_id` ground texture** (§4), **world-tiled** in the **road frame**
  (every `FIELD_TILE_M = 8` m along both **`surface_length`** — the slant/longitudinal ruler — and
  lateral; OQ-C) and **perspective-correct** — foreshortens toward the
  horizon exactly like the centre-line dash, via the same `(u·scale, v·scale) ÷ scale` recovery
  under `w = 1` (RFC §4; `webgl.ts:88-90`).
- **Inner edge re-emits the road's edge corners** (`TrackPoint::edge(±1)`, `track.rs:89`) —
  watertight, no crack (§6.4).
- **Same-side overlap is rejected** (`Both` = Left ∧ Right): two spans on the same ground z-fight at
  equal depth. Use abutting half-open ranges.
- Span boundaries **cut exactly**, even across a merged straight quad (`sample(boundary)` —
  merge-safe, `feedback_merge_in_data_not_renderer`).

```js
// whole-track grass apron, both sides, ground to the screen edge (texture_id 0 — §7):
new wasm.Engine({ polyline: atob(POLYLINE), elevation: atob(ELEVATION),
                  fields: [{ start: 0, end: null, side: Side.Both, width: Infinity, textureId: 0 }] });

// mixed ground: grass 0–2 km, then dirt on the right for the next km:
new wasm.Engine({ polyline: atob(POLYLINE),
                  fields: [{ start: 0,    end: 2000, side: Side.Both,  width: Infinity, textureId: 0 },
                           { start: 2000, end: 3000, side: Side.Right, width: 80,       textureId: 1 }] });
```

---

## 4. Schemas

```ts
// generated by wasm-bindgen — the client-visible shape
export enum Side { Left = 0, Right = 1, Both = 2 }

// hand-authored TS interface for the config (the constructor takes it; serde reads it Rust-side)
export interface FieldSpan {
  start: number;
  end: number | null;          // null / omitted = to track end
  side: Side;
  width: number;               // Infinity = auto-width
  textureId?: number;          // default 0 — registered ground-texture file (used when `sprite` is ABSENT)
  // ── v1.1 (scenery-atlas-cells.md, OQ1=(a) resolved 2026-07-05) — optional shared-atlas-cell ground, instead of a texture_id file ──
  sprite?: number | null;      // shared-atlas cell index ⇒ atlas-cell mode (fract-tiled, NEAREST/no-mips); absent ⇒ texture_id file mode
  cellSpan?: [number, number]; // v1.1 — block size for `sprite`, default [1,1] (the objects' cellSpan twin); ignored if `sprite` absent
}
export interface EngineConfig {
  polyline: string;
  elevation?: string | null;
  fields?: FieldSpan[];        // default [] — road only
}

export class Engine {
  constructor(config: EngineConfig);          // throws JsError per §5
  // ... existing: update, position, depth_bounds, vertex_buffer, max_draw_bytes, fill_and_view ...
  track_length(): number;
}
```

```rust
#[wasm_bindgen]
#[derive(Clone, Copy, PartialEq)]
pub enum Side { Left, Right, Both }   // dep-free unit enum → TS numeric enum (0/1/2)

/// Deserialized from the JS config object — serde-wasm-bindgen, the JS-only boundary.
/// `rename_all = "camelCase"` maps `textureId` → `texture_id`. `side` deserializes from the
/// numeric Side value (`#[serde(try_from = "u8")]` or a u8 field mapped to Side — impl detail).
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EngineConfig {
    polyline: String,
    #[serde(default)] elevation: Option<String>,
    #[serde(default)] fields: Vec<FieldSpan>,
}

// (serde derives shown are STALE — serde was removed by engineconfig-decoder `529e462`; decoded by the
//  hand-rolled decode.rs. `sprite` via opt_u32_or_none, `cell_span` via opt_u32_array::<2> default [1,1].)
pub struct FieldSpan {
    start:      f32,
    end:        Option<f32>,               // None = to track end
    side:       Side,
    width:      f32,                       // f32::INFINITY = auto-width
    texture_id: u32,                       // 0 = the first registered ground texture (file mode)
    // v1.1 (scenery-atlas-cells.md, OQ1=(a) resolved 2026-07-05) — optional shared-atlas-cell ground:
    sprite:     Option<u16>,               // Some ⇒ atlas-cell mode (fract-tiled, NEAREST/no-mips); None ⇒ texture_id file
    cell_span:  [u32; 2],                  // block size for `sprite`; absent ⇒ [1, 1]
}
// Engine gains: field_spans: Vec<FieldSpan> (kept sorted by start), built once in `from_parts`.
// No colour field: the surface is the bound ground texture; the per-vertex UV (Appendix A) is
// derived from the corner's (s, lateral), not stored per span.
```

**Texture model.** The field is surfaced by **ground textures the client owns and binds**
(`gl.texImage2D` — WASM never touches pixels), exactly as the billboard atlas is JS-owned
(`roadside-objects.md` §3; the H1 JS-only pipeline `.claude/research/texture-delivery-pipeline-20260611.md`).
**Multiple textures** are addressed by `texture_id`: the renderer holds a small **registry**
(`id → WebGLTexture`, each its own POT `REPEAT` tile), and the field pass **buckets spans by
`texture_id`** — one bind + one `drawArrays` **per in-view ground texture** (an atlas can't help:
WebGL 1 wrap modes apply to the whole texture, so a sub-rect cannot `REPEAT` — Foundations §12; and
`fract()`-faking tears at the mip seams we adopt). A single-texture client is just the `N = 1` case
(one bind, one draw). Each texture is **opaque** — sampled `RGB`, written with **alpha = 1.0**; no
sRGB conversion in v1.

> **Client obligation — each ground texture MUST be power-of-two (POT).** World tiling needs
> `gl.REPEAT`, and **WebGL 1 forbids `REPEAT` (or mipmaps) on a non-power-of-two texture**: an NPOT
> tile is *texture-incomplete* and samples **solid black with NO error raised** — a silent all-black
> field, not a thrown `JsError`. Source assets (`flat-road-texture.png`, 1254² NPOT, etc.) are
> **resized to POT at build time** (they *tile*, so a 256²–512² tile is ample); the client uploads
> each with `REPEAT` + `NEAREST` mag + `LINEAR_MIPMAP_LINEAR` min + `generateMipmap` (RFC Decision 3
> / §4; OQ-B). This **cannot** be a config error row (textures are bound JS-side, never crossing this
> API) — it is a **setup contract on `RoadRenderer`** (§7, Appendix A). A declared `texture_id` with
> **no registered texture** is likewise a renderer-setup bug (that bucket binds nothing / is skipped),
> not a config-validation error.

**Atlas-cell ground (v1.1, `scenery-atlas-cells.md`, OQ1=(a) resolved 2026-07-05).** A span with `sprite` set sources its
ground from a **cell (or `cellSpan` block) of the shared atlas** — the *same* sheet the objects sample —
instead of a registered `REPEAT` tile. The texture-model clause above ("an atlas can't help: a sub-rect
cannot `REPEAT` … and `fract()`-faking tears at the mip seams **we adopt**") is **exactly** what this mode
revisits: it tiles by **shader `fract()`** into the cell's ½-texel-inset sub-rect (UV = the block's outer
rect, outer edges inset only — the objects' v1.2 §4 rule), and it **drops the mips** (`NEAREST` / no-mips),
which is *why* the `fract` seam-tear (a mip-LOD artifact, Foundations §12) **cannot occur** here. The
unavoidable cost: WebGL-1 has **no per-texture sampler objects**, so sharing one atlas means **one
sampler** — the atlas-cell ground gives up the v1.0 `LINEAR_MIPMAP_LINEAR` far-ground anti-shimmer. That
trade is the amender's **lead OQ1** (Tiger's visual call); a `texture_id` span keeps mips + `REPEAT`
unchanged, so a scene may mix both (two binds — the bucket loop already does this). UV/tiling math:
```glsl
vec2 worldUV = v_uvScaled / v_scale;                         // perspective-correct world-tile coord (unchanged ÷scale)
vec2 cellUV  = mix(vec2(u0,v0), vec2(u1,v1), fract(worldUV)); // tile WITHIN the inset sub-rect, not the whole texture
gl_FragColor = vec4(texture2D(u_atlas, cellUV).rgb, 1.0);     // opaque ground, NEAREST/no-mips
```

---

## 5. Errors (fail-loud — Core Principle 3)

Every error **throws a `JsError` at `new Engine(...)`**, never deferred to render time; construction
is **atomic** (no engine on any error). Two layers:

**Structural (serde, at deserialize).** A missing required key (`polyline`), a wrong type, or an
unknown key (`deny_unknown_fields`) → `serde_wasm_bindgen` throws before any domain logic runs. This
**replaces hand-rolled "missing/garbled input" checks** — the typed config boundary is the check.

**Domain (E1–E4, at field validation).** Run in **table order** per field; the first failure throws.

| # | condition | message shape |
|---|---|---|
| E1 | `start < 0`, `start ≥ end`, or `NaN` range | `field span: invalid range [{start}, {end})` |
| E2 | `end > track_length()` (after `null`→track-end resolution) | `field span: end {end} exceeds track length {length}` |
| E3 | `width ≤ 0` or `NaN` (`Infinity` is **valid**) | `field span: width must be > 0 m (got {width})` |
| E4 | same-side overlap (`Both` = Left ∧ Right) | `field span: [{start}, {end}) overlaps [{a}, {b}) on {side}` |
| E5 | **(v1.1)** `sprite` set and its `cellSpan` block overflows the shared-atlas grid (`col0 + cellSpan[0] > cols`, `row0 + cellSpan[1] > rows`, `sprite ≥ cols*rows`, or a `cellSpan` component `< 1`) | `field span: cellSpan block out of atlas grid` |

*(The old **E5** "declarations closed" is **retired** — the construction-time model has no post-first-frame
window, so it cannot occur (the 2026-06-11 colour-range error retired with the texture pivot). **v1.1
reuses the E5 number** for the atlas-cell block check above — the objects' O7 twin, validated only when a
span sets `sprite`.)*

**`side` has no domain row by design:** its validity is the TS `Side` type; serde deserializes it
from the numeric value, and an out-of-range raw number hits the serde/enum boundary (build-time
call site — `feedback_build_time_input_not_untrusted`). `texture_id` has no domain row either (its
validity is the renderer's registry — §4). These are **programming errors** (bad literals at the
build-time call site), not runtime data errors — the client's response is the existing
catch-log-bail around construction (`page.tsx:28-31`), not recovery logic.

---

## 6. Behavioural guarantees (what the client may rely on)

1. **Byte-identical baseline.** `fields: []` (or absent) ⇒ the road's vertex bytes and pixels are
   byte-for-byte today's; the field pass emits nothing and its draw is skipped.
2. **Determinism + immutability** (Core Principle 13). Field output is a pure function of
   `(track, spans, player position)` — no time, no randomness, no iteration-order dependence — and
   the spans are **fixed at construction** (no mutation path), so the function's inputs never change
   mid-run. Regression-testable behind a pure `&self` seam, like `vertex_buffer`.
3. **Depth / occlusion** (Foundations §9 RFC hook). The field writes
   `gl_Position.z = depthNdc(a_scale)` with `w = 1` — exactly the road's contract
   (`webgl.ts:49-57`, `consts.rs:75-77`). A field strip behind a crest is occluded per-pixel.
   Depth-window honesty (RFC §3): **outer** corners are kept at `cz ≥ NEAR_PLANE` *by construction*
   and capped at the far bound under auto-width; **inner** corners inherit the road's own corner
   contract (`cz ≥ CULL_MIN_CZ`; a corner nearer than `NEAR_PLANE` clamps to `z = −1` via
   `depth_ndc`'s backstop — identical to the road on the same bend, benign because road and field
   never overlap on screen). Multi-texture buckets are **order-free** — opaque + depth-tested, the
   per-pixel sort handles any draw order.
4. **Watertight inner edge — at shared strip rows.** Where a field row coincides with a road quad
   boundary (the common case), the inner corners are the road's own edge corners: identical inputs
   through identical pure functions ⇒ identical `(ndc_x, ndc_y, scale)` floats; no crack, no
   overdraw. At a **span-cut row** (a boundary the road has no vertex at), exact f32 coincidence is
   not guaranteed — a sub-pixel T-junction is possible; the implementation either accepts it
   (documented) or places the cut inner corner on the **screen-space lerp** of the two projected
   road corners (RFC §2).
5. **Flat-shoulder elevation proxy.** Painted ground = road-crown height at the same `s`. On a
   hillside the apron may not match "true" terrain (**none exists** — the engine has no off-road
   elevation) — **accepted v1 semantics (OQ-F resolved 2026-06-12)**; a per-span ground-offset is
   reserved (§9).
6. **Dependencies — scoped.** The construction-config boundary **adds `serde` + `serde-wasm-bindgen`**
   (Tiger, 2026-06-12, lifting the prior no-serde rule). This is **scoped to the cold construction
   path** — the config is parsed **once at `new()`**, never per frame; the **per-frame upload + the
   texture path stay raw** (`texImage2D`, no image lib; `Float32Array::view`, no copy). The engine
   *core* (`from_parts`) is dep-free Rust — serde lives only at the JS edge. No npm additions.
7. **Below the horizon is ground; above it is sky.** An `s`-range with no field span draws no
   field, but F3's per-frame base coat fills everything below `horizon_ndc_y()` with the ground
   colour and overpaints sky only above it — so an undeclared gap reads as flat (untextured)
   ground near the road, sky only past the horizon line, never a sky gash mid-ground. Partial
   *texturing* is intentional; the ground/sky split is horizon-correct.
8. **World-anchored, perspective-correct texture.** The tiling is anchored in world space
   (`s`, lateral) — a tile **does not slide as the player advances** (the dash's world-anchoring,
   `consts.rs:23-25`) and **foreshortens toward the horizon** (the `÷ scale` recovery, RFC §4). The
   UV varyings stay **affine under `w = 1`**, so they neither perturb depth nor re-break the stripe
   isoline (`feedback_dash_stripe_projection`). **Provided** each texture meets the §4 POT obligation
   (else solid black, no error — a setup bug, not a span error).
9. **Atlas-cell ground — additive, the file path unchanged** (v1.1, `scenery-atlas-cells.md`, **pending
   OQ1**). A span with `sprite` set samples the **shared atlas** cell/block, `fract()`-tiled into the
   ½-texel-inset sub-rect (§4), `NEAREST`/no-mips; a span **without** `sprite` keeps its `texture_id`
   registered `REPEAT` tile **byte-for-byte** (guarantee 1 unaffected — the shipped path does not move).
   So multiple ground types **no longer require multiple files**. The trade — atlas-cell ground gives up
   the v1.0 far-ground mip anti-shimmer, because one shared atlas means **one sampler** in WebGL-1 (§4) —
   is the amender's **lead OQ1** (Tiger's visual call); a scene may **mix** file spans and atlas-cell
   spans (the per-source bucket loop binds each). *(This whole guarantee binds under OQ1 (a)/(b′); under
   OQ1 (b) the v1.1 amendment reverts — field unchanged.)* **E5** rejects an atlas-cell block overflowing
   the grid.
   The POT obligation (guarantee 8) does **not** apply to an atlas-cell span (no `REPEAT`, no mips ⇒
   NPOT-legal, like the objects atlas).

---

## 7. Reference client — the `page.tsx` call site

What `apps/web/app/page.tsx` becomes once F1 lands (today it builds at `page.tsx:19-26` via
`from_polyline`, then loops). The whole config is one object inside the existing `try { … } catch`:

```tsx
let engine;
try {
  engine = new wasm.Engine({
    polyline:  atob(POLYLINE),
    elevation: atob(ELEVATION),
    fields: [
      // whole deployed road, both sides, ground to the screen edge — grass (texture_id 0)
      { start: 0, end: null, side: wasm.Side.Both, width: Infinity, textureId: 0 },
    ],
  });
} catch (e) {
  console.error("Failed to build engine / scenery:", e);
  return; // fail-loud: a bad config never starts the render loop
}
```

**Texture setup — register each ground texture** (JS-owned pixels; the H1 pipeline). One POT tile per
`texture_id`, uploaded once with `REPEAT` + mips before the first field draw:

```js
// RoadRenderer.setFieldTexture(id, bitmap) — one POT tile per texture_id (registry id → tex):
const blob   = await (await fetch(grassUrl)).blob();           // POT, build-resized from the source
const bitmap = await createImageBitmap(blob, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
const tex    = gl.createTexture();
gl.bindTexture(gl.TEXTURE_2D, tex);
gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, bitmap);  // opaque RGB — WASM never sees pixels
gl.generateMipmap(gl.TEXTURE_2D);                                          // OQ-B: build the mip stack (legal — POT)
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);              // tiling — REQUIRES POT (else black, §4)
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR); // OQ-B: mip-smoothed far → no shimmer
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);              // retro-crisp up close
// renderer stores tex at registry[id]; repeat per ground type (grass=0, dirt=1, …)
```

`RoadRenderer.render(engine, timestamp)` stays the single render entry — the field pass rides inside
it (RFC §4), **looping the registry**: bind `registry[id]` → draw that id's bucket.

---

## Appendix A. Renderer-facing surface (informative — owned by the field RFC's F2/F3, not part of the client contract)

For completeness of the seam; **non-normative**. Zero-copy landed both layers (`fe81149`+`4950d58`),
so the field seam mirrors the road's shipped shape — **and, under the construction-time model,
mirrors it *completely*** (the field store reserves at `new()`, no cold-path catch-up):

```rust
pub const FIELD_FLOATS_PER_VERTEX: usize = 5;     // [ndc_x, ndc_y, scale, uScaled, vScaled]
                                                  // uScaled = (lateral/FIELD_TILE_M)·scale,
                                                  // vScaled = ((surface_s − tile_anchor)/FIELD_TILE_M)·scale  (surface_length ruler — road frame, OQ-C)
                                                  // — both AFFINE under w=1; fragment ÷ scale recovers
                                                  // the perspective-correct UV (the dash trick, RFC §4).
pub fn field_buffer(&self) -> Vec<f32>;           // pure &self emit — the cargo-test byte-identical seam
pub fn fill_field_and_view(&mut self)             // PRODUCTION: refill a reused field scratch (reserved at
    -> js_sys::Float32Array;                      // new() — fields are construction-known) → zero-copy view
pub fn field_draw_ranges(&self) -> Vec<u32>;      // per-texture_id [id, start, count, …] — the bucket seam
                                                  // the renderer loops to bind+draw one tile per id
pub fn max_field_draw_bytes(&self) -> usize;      // sized from the construction fields (max_draw_bytes
                                                  // pattern, lib.rs:176) — static, no declarations-close needed
```

- **Sizing bound (track-derived, NOT the stale uniform `321`).** Per side, field quads ≤
  `max_window_quads(samples) + 2·field_spans.len()` (the window's road-strip count + each span's two
  boundary cuts; bucketed by texture but summed across buckets). Reuse the same densest-window sweep
  zero-copy added (`max_window_floats`, `lib.rs:61-74`) — the uniform `⌈VIEW_DISTANCE/SEGMENT⌉ = 321`
  **under-sizes** dense `from_polyline` tracks (deployed peaks **327**, `lib.rs:58`).
- **JS side:** pre-allocate the field store once at `max_field_draw_bytes()`, then per frame
  `bufferSubData(0, engine.fill_field_and_view())` — the landed road pattern (`webgl.ts:263-275`).
- **A second, tiny GLSL program** — vertex = pass-through + `depthNdc(a_scale)` (`w = 1`, identical
  to the road); fragment = `texture2D(u_field, vec2(v_uScaled, v_vScaled) / v_scale).rgb` at α = 1
  (the `÷ scale` recovery, `webgl.ts:88-90`) — **zero branches, zero `discard`**, opaque. Its own
  VBO + `uniform sampler2D u_field`; the renderer loops `field_draw_ranges()`, binding each id's POT
  tile then issuing that bucket's `drawArrays` (Foundations §10: primitives, not draw calls, are the
  cost knob — a handful of ground textures is a handful of draws).

---

## 9. Versioning & reserved extensions

- **v1 is additive-only at the render layer.** Absence of `fields` reproduces today's behaviour
  exactly (guarantee 6.1). *(The construction API itself is a breaking change vs the old
  `from_polyline` static — but it has one build-time client, updated in lockstep at F1.)*
- **v1.1 (`scenery-atlas-cells.md`, OQ1=(a) resolved 2026-07-05)** added the optional **atlas-cell ground source** (a
  span's `sprite` + `cellSpan`, `fract()`-tiled from the shared atlas) **beside** `texture_id` + **E5** +
  **guarantee 9** — additive (absent `sprite` ⇒ v1.0 `texture_id` byte-for-byte). Whether it becomes the
  *recommended* default (full one-atlas unification, dropping the file registry) vs the mipmapped tiles
  stay is the amender's **lead OQ1** (the far-ground-shimmer trade): this amendment **binds under (a)/(b′)** and **reverts under (b)** (field out of scope).
  **Fully removing `texture_id` / the file registry** (a breaking `…v2`) is the amender's reserved OQ3 — not
  done; the registry stays.
- **Reserved operation names** (the `roadside-objects.md` §3 billboard family — not in v1):
  `scenery_add_asset`, `scenery_add_span`, `scenery_span_add_asset`, `scenery_finalize`.
- **Reserved field extensions:** **per-span tint multiply** (`texture × tint` — restores per-span
  colour *on top of* the texture, a one-`vec3` addition); per-span ground-elevation offset;
  auto-width screen margin; **post-construction span mutation** (a setter re-introducing a growable
  store — lifts §2 immutability, additive). *Per-span **texture selection** is **no longer reserved**
  — it shipped in v1 as `texture_id` (§3.2/§4).* Banding / row striping is **superseded** by the
  texture; a tint-band would layer on the reserved tint.
- A breaking change bumps the file (`…v2.md`); the old version stays for calibration.

---

## References

| Topic | Source |
|---|---|
| Owner RFC: geometry + texture design, phases F1–F3 | `.claude/tasks/roadside-field.md` §§2–4 |
| **v1.1 amender:** atlas-cell ground (drop the multiple-files requirement) + the `fract`-tile / one-sampler trade (OQ1) | `.claude/tasks/scenery-atlas-cells.md`; `ENGINE_FOUNDATIONS.md` §12 |
| The billboard sibling (reserved §9 family; ground-occluder consumer) | `.claude/tasks/roadside-objects.md` |
| Road-relative `(s, lateral)` frame | `ENGINE_FOUNDATIONS.md` §4; `track.rs:89` (`TrackPoint::edge`) |
| Seam contract: fail-loud `Result` constructor | `ENGINE_FOUNDATIONS.md` §6; `lib.rs:129-149` (`from_polyline -> Result`, the body that moves into `from_parts`) |
| Depth hook: `a_scale`, `w=1`, the depth window | `ENGINE_FOUNDATIONS.md` §9; `consts.rs:75-77` (`depth_ndc`); `webgl.ts:49-57` |
| **Perspective-correct UV under `w=1`** — the `s·scale ÷ scale` recovery the field reuses for tiling | `.claude/tasks/merge-straight-quads.md` §"interpolate `(s/cz, 1/cz)`, divide"; `webgl.ts:88-90`; `consts.rs:23-25` (the world-anchor) |
| **Texture pipeline** (H1 JS-only: raw asset → `texImage2D`; POT/`REPEAT`/mips; build-resize) | `ENGINE_FOUNDATIONS.md` §12; `.claude/research/texture-delivery-pipeline-20260611.md`; `.claude/resources/grass-texture.webp` (512² POT) + `flat-road-texture.png` (1254² source) |
| Upload seam this implementation adopts (both layers landed `fe81149`+`4950d58`) | `.claude/tasks/zero-copy-vertex-upload.md` |
| serde across the wasm-bindgen boundary | `serde-wasm-bindgen` (the added dep — config boundary only, §6.6) |
| Naming rules the API follows | `.claude/DO_AND_DONTS.md` (full-word identifiers, domain verbs) |
| Live-tree facts cited (verified 2026-06-12, worktree — churn caveat above) | `lib.rs:266` (`track_end`), `lib.rs:176` (`max_draw_bytes`), `lib.rs:140` (`max_floats` at construction), `lib.rs:58/61-74` (densest-window sizing), `track.rs:17` (`TRACK_HALF_WIDTH`), `webgl.ts:237-244` (clear + depth state) |
