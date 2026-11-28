# Task: Roadside Objects — Textured Billboards (roadside + overhead; JS-authored object list)

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). RFC lifecycle FSM: CLAUDE.md § "SDLC & RFC Lifecycle". -->

> **Status (2026-06-11).** **Split out of `roadside-scenery.md`** (Tiger's call, 2026-06-11): that
> RFC carried two separable features — the flat **field** (textured ground) and the vertical
> **objects** (billboards). The field kept the original file, renamed **`roadside-field.md`**; this
> file is the objects half. The split realizes the old RFC's own *lifecycle-home* Open Question,
> option (a) — `feedback_split_coupled_rfc_dissolves_blocker`: the field's blocker set
> ({zero-copy approved}) is disjoint from this RFC's ({hills approved, texture spike}).
> Engine state: depth-test (`da340ad`) and hills (`9416c1d`) landed (both `in-review`);
> `VIEW_DISTANCE = 160` (`consts.rs:15`). Re-read `consts.rs` / `webgl.ts` / `lib.rs` at
> implementation start.

> **Update (2026-06-23) — multi-cell sprites + unified atlas (owned by `scenery-atlas-cells.md`).** A new
> RFC amends this RFC's contract (`engine-scenery-objects.v1` → `1.2.0-draft`): a `Sprite` gains an
> optional **`cellSpan: [cols, rows]`** (default `[1, 1]`) so a sprite may span a rectangular **block of
> atlas cells** (UV = the block's *outer* rect, ½-texel inset on the **outer edges only** — interior cell
> joins stay continuous). That RFC also proposes sourcing the **field's** ground from the *same* shared
> atlas (dropping the field's multiple-texture-files requirement), gated on its OQ1 (a NEAREST/no-mips
> far-ground-shimmer trade). **This RFC's single-cell model is unchanged at `cellSpan [1, 1]`**
> (byte-identical); multi-cell is the additive extension, owned there — this RFC's §1/§3 sprite =
> grid-index design and its K=6 phases are untouched. See `scenery-atlas-cells.md` + the contract's
> v1.2 §4/O7/guarantee 11.

**Convention.** Code line-refs are **point-in-time** (the tree moved through zero-copy + hills;
re-verify on pickup — e.g. `sample()` is `lib.rs:388` here vs `lib.rs:276` in Foundations §4). Bare
**§N** = this RFC's own Architecture / Design subsection; **Foundations §N** = the engine card.

## Summary

The road runs through empty space. This task populates it with **objects** — trees, signs, houses,
gantries — rendered as **fixed-orientation textured billboards** (quad + sprite, each facing
**down-road**, never the camera; Decision 1), the retro-racer idiom (OutRun / Jake Gordon): minimal
time-per-frame and memory, no meshes, no lighting, no graphics library (Core Principle 1). Objects ride
the road-relative model (`worldPos = C(s) + N(s)·lateral`, Foundations §4) and **sit on the
hills-graded surface** (`sample(s).center.y + elevation`) — the load-bearing reason this ships **after
`hills.md`** (without elevation there is no crest to occlude, and a flat-road object needs no new
visibility machinery). **One uniform record** covers everything: a roadside object (`lateral` offset,
on the ground) and an **overhead gantry** (`lateral 0`, lifted to a clearance, a wide sprite) are the
same primitive — "overhead" is a convention, not a separate type (§1b).

**Input is a JS-authored explicit object list, registered at construction** (§3; resolves OQ3 →
construction config). The client predefines the placement — a tree line, a village, a gantry,
generated however it likes — and passes it as the `scenery` member of `new Engine(config)`: a **grid
atlas + per-sprite world-size manifest** and a flat **list of individual objects**
`{ s, lateral, elevation?, scale?, sprite }`. WASM does **no scatter** (placement is the client's; the
engine stays a pure function of the fixed list — Core Principle 13). The **atlas image** is JS-owned
(`gl.texImage2D`) — WASM never touches pixels. Per frame WASM culls the list to the view window and
emits billboard quads. *(This supersedes the original WASM scene-type scatter / `SceneSpan` design —
§2/§3 and the contract `engine-scenery-objects.v1.md`.)*

**The one genuinely hard question (Tiger's): how is an object behind a hill occluded?** Painter's
order against the road ribbon *cannot* do it — the ribbon is ~8 m wide and the engine renders no
terrain, so a roadside sprite beyond a crest projects to side pixels with nothing to overpaint it
(§5). Two honest options were framed evenly in §5 — **(B) a CPU horizon clip** (Jake's `maxy`) vs
**(A) a shared depth buffer** — and the fork was raised as **board decision D2: DECIDED 2026-06-09
(depth-tested) and since SHIPPED** (`da340ad`, the `depth-test` RFC). The depth buffer is the engine
default, occlusion is **per-pixel and automatic** (a tree-top correctly peeks over a crest), and
this RFC's only remaining obligation is the Foundations §9 RFC hook: write a correct
`a_scale = CAMERA_DEPTH/cz` per vertex, keep `w = 1`, stay inside the depth window. **Option B was
never built**; §5 stays as the decision record.

**The first scenery slice moved out (split, 2026-06-11).** Tiger's first slice — the *field*:
textured ground, zero vertical objects — now lives in **`roadside-field.md`** (its own RFC, contract
`engine-scenery-field.v1.md`, own board row; it ships first, after `zero-copy-vertex-upload` is
approved). The field stays load-bearing *here* twice: **(1)** it is the **ground occluder** for
off-edge sprites — without rendered ground, a behind-crest object leaks (§5 scope note); **(2)** it
**pioneers the opaque `texImage2D` path** (the H1 JS-only pipeline) that ST0 layers alpha-blend +
atlas-rects on. This RFC begins at **ST0**.

---

## Context

### What exists — and what is genuinely new

The engine today draws exactly one thing: the road ribbon. There is **no texture code anywhere**
(`grep -ri 'texImage2D\|createTexture\|sampler2D' packages/` → zero hits — until `roadside-field`
lands its ground tile), no second draw pass, no object model. Everything this RFC needs is new
*additive* code; nothing existing is rewritten — the road already writes depth (`webgl.ts:57`), so
even the occlusion machinery costs the objects zero road edits. The pieces it builds on:

| Building block | Where | How objects use it |
|---|---|---|
| `(s, lateral)` road-relative model — `worldPos = C(s) + N(s)·lateral` | Foundations §4; `TrackPoint::edge` already does `center ± right·TRACK_HALF_WIDTH` (`track.rs:89`) | an object is a `(s, lateral)` placement — beside the road, or `lateral 0` over it |
| `sample(s)` → interpolated `TrackPoint` (incl. real `center.y` — hills landed) | `lib.rs:388` | placement reads `C(s)` and the **graded** `y` to stand the sprite on the road surface |
| `Camera::project(world) -> Option<(ndc_x, ndc_y, scale)>` | `camera.rs:69`; Foundations §1–§2 | project each billboard corner exactly as a road corner — same camera, same frame |
| Quad = 6 explicit verts, non-indexed `drawArrays` | Foundations §5; `lib.rs:42,289-295`, `webgl.ts:311` | a billboard is one more quad, same winding, in a **second** buffer + draw call |
| WASM-emits / JS-uploads-binds-draws seam | Foundations §6 | WASM emits billboard verts + atlas UVs; JS uploads, binds the atlas, draws |
| **Depth test enabled** (`LEQUAL`), `gl_Position.z = depthNdc(a_scale)`, `w=1` (`webgl.ts:243-244,49-57`) | Foundations §9 (rewritten post-D2) | occlusion is **automatic, per-pixel** — the sprite pass **tests** the same depth as the road, writing none of its own (`depthMask(false)`, blend §4; §5 resolved) |
| **The field pass** — opaque, depth-writing, auto-width ground | `roadside-field.md` (split sibling; contract `engine-scenery-field.v1.md`) | the **ground occluder** behind crests (§5 scope note) + the proven opaque `texImage2D` path ST0 layers blend on |

**Textures are the `texture` sector — Foundations §12** (authored 2026-06-11; **§13** owns
billboards/alpha-blend). Texture and sprite claims cite the cards; the page-cited book layer
(RTR 4e Ch. 6 / 13.5–13.6 / 5.5–6.6, *WebGL PG* Ch. 5, *ES 2.0 PG* Ch. 9) lives in the cards, not
here. The precise API call sequence is **research-backed** (`texture-delivery-pipeline-20260611`:
H1 JS-only confirmed, the `createImageBitmap`-options contract in §3) — what the **Phase-0 spike
(ST0)** still owns is *measurement* (decode / `texImage2D` / first-draw `ms`) and the blend layer,
not the call shape.

### Why this ships after hills — the dependency is real, not bureaucratic

```
 SIDE VIEW (Y up, s ≈ forward).  Object O is a roadside tree at arc-length s_O, beyond a crest.

   Y↑                          crest (road surface rises here)
    │                         ╱▔▔▔╲
    │                        ╱      ╲          🌲 O  ← base sits on the ground at y(s_O);
    │   ●cam ──────────────╱          ╲▁▁▁▁▁▁▁▁│     should be HIDDEN behind the crest
    │                     road surface y(s)     (most of it), top may peek over.
    └─────────────────────────────────────────────────────────► s
```

If the road is flat (`y≡0`, pre-hills), there is no crest, nothing occludes anything, and the
"object behind a hill" problem does not exist — objects just paint over the asphalt far→near and it
looks right. **Hills is what creates both the visual payoff (a road that climbs through scenery) and
the hard occlusion question.** Concretely, placement reads `sample(s).center.y` — **real integrated
elevation since hills landed** (`9416c1d`: lerped at `lib.rs:341`, inherited by `edge` at
`track.rs:92`). FSM-wise hills is `in-review`, so `Depends-on: hills` now means its **approval**
(T9), not its existence in the tree.

### Current state (re-read before implementing — the tree moves)

`cargo test` in `packages/wasm-engine` is green — **46/46** (2026-06-11 verify; the 2026-06-10 audit
was **44/44**, before the depth-test + hills tests landed — see below).
Since authoring: **depth-test** (`da340ad`) and **hills** (`9416c1d`) landed (both `in-review`),
`VIEW_DISTANCE` is **160** (`consts.rs:15`), dash is `1/3` (`DASH_FULL_PERIOD = 4` — the `// 12.0`
trailing comments in `consts.rs:25` / the GLSL mirror are stale), and `slope-ramp` is in-review
touching `track.rs`/`polyline.rs` concurrently. Per CLAUDE.md "re-read after Tiger edits", confirm
`consts.rs` / `webgl.ts` / `lib.rs` and the pending review settles at implementation start —
plus the state of **`roadside-field`** (whose ground texture + contract this RFC composes with).

---

## Decision

1. **Geometry = fixed-orientation textured billboards**, not meshes. Every object is one quad **facing
   down-road** — horizontal axis = the road normal `N(s)` (across-road), face along the tangent `T(s)`,
   up = world up; it does **not** face the camera (Tiger, 2026-06-16 — superseding the original
   camera-facing/axial design), so the 4 corners are camera-independent (no `Camera::right()` needed).
   **One uniform record** `{ s, lateral, elevation?, scale?, sprite }` (signed `lateral`) covers all
   objects: a **roadside object** is `lateral` offset + on the ground; an **overhead sign** is
   `lateral 0` + lifted to a clearance + a wide sprite (road-spanning = the sprite's world size).
   "Overhead" is a **convention, not a type** — there is no `Placement` enum (§1b). The fixed-facing
   cost (edge-on as you draw level) and payoff (the "sign facing oncoming traffic" look) are named in
   §1. True building meshes are deferred (Non-goals; the flat-card tradeoff, Core Principle 1).
2. **Input is a JS-authored explicit object list at construction (no WASM scatter).** The client
   predefines placement and passes the `scenery` member of `new Engine(config)` — a grid atlas +
   per-sprite world-size manifest + a flat list of objects (§3). WASM does no scatter and owns no PRNG;
   it validates, sorts by `s`, and emits. The atlas image is JS-uploaded — WASM never sees pixels (§3).
   *(Resolves OQ3 → construction config; supersedes the WASM scene-type scatter.)*
3. **Render = a second textured pass** with its own GLSL program (`sampler2D` atlas, alpha blend),
   drawn **last in the frame — after the road *and* the field's horizon sky-overpaint** (§5 render
   order: the overpaint is a colour-only clear of the band above the horizon, so objects drawn before
   it would be erased — tree-tops over a crest, and an *entire* overhead sign). One bind + `drawArrays`
   **per in-view atlas** (bucket by atlas, as the field does; one shared atlas ⇒ one draw — OQ5).
   **v1 texture bundle (§12's hook
   declarations):** POT atlas · `NEAREST` mag + min · **no mipmaps** · UV rects authored against the
   unflipped upload (v = 0 at the image's top row) · no premultiply — both now **research-backed**
   (`texture-delivery-pipeline-20260611`): `UNPACK_FLIP_Y_WEBGL` is *ignored* for an `ImageBitmap`
   source, and `premultiplyAlpha:'none'` sets non-premultiply at decode time —
   with nothing interpolating alpha, the black-fringe, mip-bleed, and alpha-coverage hazards
   (§12/§13) cannot occur, and `NEAREST` magnification *is* the retro look. The `LINEAR`/mipmap
   path re-opens all of them — Open Questions (atlas fork).
4. **Occlusion (Tiger's question): RESOLVED — D2 decided (2026-06-09) and SHIPPED (`da340ad`).** The
   engine is depth-tested (`LEQUAL`; depth from the existing `scale` channel via `depthNdc`; `w=1`
   kept — the stripe survived in production, closing the §5 verification debt). The sprite pass **tests**
   the same depth as the road but writes none of its own (`depthMask(false)`, blend §4); per-fragment occlusion (a tree-top peeking over a crest) is
   automatic **over rendered ground — the field (`roadside-field.md`) is the occluder for off-edge
   sprites; groundless spans leak (§5 scope note, Open Questions)**. **Option B is retired unbuilt**;
   §5 is kept as the decision record. Per the
   Foundations §9 RFC hook, every scenery pass must (1) emit a correct `a_scale = CAMERA_DEPTH/cz`
   per vertex, (2) keep `w = 1`, (3) keep geometry inside the `[NEAR_PLANE, NEAR_PLANE +
   VIEW_DISTANCE]` `cz` window — the field RFC's lateral near-clip (`roadside-field.md` §3) exists
   exactly for (3).
5. **The field is a sibling RFC, not a phase (split 2026-06-11).** Tiger's first slice — textured
   ground, zero vertical objects — was split into **`roadside-field.md`** (+ its contract
   `engine-scenery-field.v1.md`), realizing the old lifecycle-home Open Question's recommended
   option (a). It ships **first** (blocked only on `zero-copy-vertex-upload`'s approval); this RFC
   builds **on** it — ST0 layers alpha-blend on its proven opaque `texImage2D` path, ST4 verifies
   occlusion against its depth-writing ground, ST5 composes scene + field declarations in one
   `page.tsx`.

---

## Architecture / Design

### 1. A fixed quad on the `(s, lateral)` frame, facing down-road

An object is `{ s, lateral, elevation?, scale?, sprite }` — the **same record for every object** (§1b;
signed `lateral`). Its world base is the road-relative point **with the hills-graded `y`**:

```
   base = C(s) + N(s)·lateral          (Foundations §4; N(s) = right(s) = (cos θ, −sin θ); lateral SIGNED)
   base.y = sample(s).center.y + elevation   (flat-shoulder proxy + optional lift; elevation default 0)
   lateral: any sign/magnitude — beside the road (±), or 0 = over it (an overhead gantry)
```

**The card is fixed in the road frame — it does not face the camera** (Decision 1; chosen 2026-06-16,
superseding the original camera-facing/axial design). Its horizontal axis is the road normal `N(s)`
(across-road), its vertical axis world up, so its flat face points along the road tangent `T(s)` — "a
roadside sign facing oncoming traffic." Nothing reads the camera: orientation is baked from the sample
at `s`, so the 4 world corners are a pure function of `(s, lateral, w, h)` and the sample table (only
`Camera::project` runs per frame) — *simpler* than camera-facing, and it **retires the `Camera::right()`
exposure** the earlier draft (and Foundations §13) called for, for the object pass:

```
   w = asset.world_size.x · scale ,  h = asset.world_size.y · scale       (metres)
   R = N(s) = right(s) = (cos θ, −sin θ)  (unit, in XZ — ACROSS-road)   U = (0, 1, 0)  (world up)
   the face points along T(s) (DOWN-road); double-sided, no `cullFace` (Foundations §15)

      top_left ●─────────────● top_right        top_*    = base ± R·(w/2) + U·h
               │   sprite     │                 bottom_* = base ± R·(w/2)
               │  (atlas UV)  │                 anchored at bottom-centre = base
   bottom_left ●─────────────● bottom_right      ⇒ all 4 corners share the object's s
                      ● base = C(s)+N(s)·lateral, y = road surface
```

Each of the 4 corners is projected by the **same `Camera::project`** the road uses (Architecture B,
Foundations §1–§2) — there is no separate camera, no separate projection math. Emit 6 verts (same
winding as the road), each carrying `(ndc_x, ndc_y, u, v, scale)` — the `scale` channel doubles as
the depth source (`depthNdc(a_scale)`, exactly like the road). The sprite
UVs are **computed from the sprite's grid index** (the grid cell's corner UVs, half-texel-inset —
§3 / contract §4), not hand-authored. This reuse is the whole point: an object is "the road's
projection, applied to a different quad with a texture."

> **Fixed-facing tradeoff (Core Principle 1 — name it).** A fixed card is *exactly* face-on only on a
> straight; on a bend it faces its own local `T(s_obj)`, so you see it angled by the heading difference
> to your view. As you draw level it swings **edge-on** (a thin vertical sliver), then culls as you pass
> (`cz < 0`). That edge-on pass is the price of a constant facing — camera-facing never goes edge-on but
> is not constant (Tiger chose constant, 2026-06-16). A tree tolerates it better than a head-on sign;
> v1 accepts it for all assets.

> **Why billboards, not meshes (Core Principle 1 — name the tradeoff).** A tree card is the easy case
> — roughly radially symmetric, so off-axis (on a bend, or edge-on as you pass) it still reads as a
> tree. A **house / store** card is a *compromise*:
> seen straight-on it is convincing, but as you drive past it stays a flat card — no side wall. This
> is the accepted retro look (OutRun shipped exactly this) and keeps time/frame + memory minimal.
> True building meshes (walls, a roof, maybe flat-shaded) are a separate, much heavier future axis
> (Non-goals). v1 = billboards.

### 1b. One record — overhead is a convention, not a separate type

There is **no `Placement` enum and no "two kinds."** Every object is the same
`{ s, lateral, elevation, scale, sprite }`, built into the same down-road quad of §1 — same frame
`{ R = N(s), U = world-up }`, same `base ± R·(w/2) [+ U·h]` corners, same `Camera::project`, same
textured-blend pass. The two *looks* fall out of **values, not types**:

| look | lateral | elevation | sprite |
|---|---|---|---|
| **roadside object** | `±L` (beside the road) | `0` (on the ground) | normal |
| **overhead gantry** | `0` (centred over the road) | `clearance` (you drive under it) | wide (road-spanning) |

A gantry's road-spanning width comes from its **sprite's world size** (a wide cell), not a type flag —
so an overhead sign is literally a roadside card centred on the road and lifted:

```
 SIDE (Y up, s →): pass UNDER the panel       FRONT (looking down-road, ∥ T):
                   ┌─────────┐                   ┌──────────────────────────┐
   🪧 roadside     │ OVERHEAD │ bottom at         │       OVERHEAD sign       │ spans the
   │ (on ground)   └─────────┘ + elevation        └──────────────────────────┘ road, up high
 ──┴────────────────────┴──────── surface            ╎                      ╎
    cam ●─→                                      🪧  ╎         road         ╎  🪧  roadside,
                                                ─────┴──────────────────────┴─────  on ground
```

Depth is **free**: `cz = dot(ray, forward)` is height-independent (`forward.y = 0`, `camera.rs`), so a
lifted gantry sits in the *same* depth window as a ground object at its `s` — it is occluded behind a
crest per-pixel (depth test), no new machinery (Foundations §9). `elevation` defaults 0 (signed —
a negative value drops toward true off-road ground on a hillside); a gantry sets it to a clearance
(`OVERHEAD_CLEARANCE_M ≈ 5.5 m`, a `consts.rs` default the object may override). A *wide* gantry's two
side corners spread in `cz` on a bend, so its UVs ride the field's `·scale ÷ scale` perspective recovery
(§4, OQ7 = always `÷scale`) — no foreshorten error, on a straight or a bend.

### 2. Placement is JS-authored — no WASM scatter

The engine does **not** generate placements. The client builds the object list in JS — by hand, or
with a local scatter helper (a `forest(s0, s1, spacing, sprite)` loop, a village placer, whatever) —
and registers it whole at construction (§3). WASM only **validates, sorts by `s`** (so the per-frame
window is a binary-search slice, like the road), and emits.

This **moves the scatter out of WASM** (the original deterministic-PRNG + `SceneKind` generators —
superseded 2026-06-16). The tradeoff was weighed and accepted: placement data is **input, like the
polyline** — JS authoring it does *not* violate "WASM produces the geometry" (WASM still produces every
vertex). Determinism (Core Principle 13) holds **at the engine boundary** — output is a pure function
of track + the fixed list, and the `cargo test` seam is the *emit* (the riskier projection/billboard
geometry, not placement arithmetic). Reproducible scatter, if wanted, is the client's job (it seeds its
own generator). The cost — an explicit list is bulkier than a few span-generators — is a one-time,
in-memory JS→WASM transfer at construction (no wire cost if JS generates locally), packable as a flat
array.

### 3. Structured input — the `scenery` config member (normative spec: the contract)

Input is the `scenery` member of `new Engine(config)` (construction-time, immutable — the field's
model; resolves OQ3). The **normative schema, errors, and guarantees live in the contract**
`.claude/contracts/engine-scenery-objects.v1.md`; this is the shape:

```ts
scenery: {
  atlas:   { cols, rows, pxWidth, pxHeight },        // one grid sheet; a sprite is a grid INDEX, UV computed (½-texel inset)
  sprites: [ { sprite, worldSize: [w_m, h_m] } ],    // per used grid index: its world metres (the grid can't give this)
  objects: [ { s, lateral, elevationM?, scale?, sprite } ],   // the explicit list (signed lateral; sprite = grid index)
}
```

- **Sprite = grid index.** The atlas is a uniform `cols × rows` grid; a sprite is its cell index, and
  the UV rect is **computed** from the index (half-texel-inset so neighbour cells don't bleed —
  contract §4), never hand-authored. `worldSize` (metres) is the one per-sprite datum the grid can't
  give. *(Drops the old `Asset { id, uv[4] }` — the index is identity, the grid gives UV.)*
- **One flat object list.** No `SceneSpan`/`SceneKind`/scatter, no `Placement` enum, no builder calls —
  just objects. Overhead = an object at `lateral 0` + `elevationM` + a wide sprite.
- **Atlas image is JS-owned** (`createImageBitmap` → `texImage2D`, RGBA, `CLAMP_TO_EDGE` + `NEAREST` +
  no mips ⇒ NPOT-legal; the H1 pipeline, `texture-delivery-pipeline-20260611`). WASM never sees pixels.
- **serde at the construction boundary only** (the field already added it; the per-frame + texture
  paths stay raw). Fail-loud `JsError` on a bad config (contract §5). The **field's** ground config is
  a sibling `fields[]` member of the same `EngineConfig` (`roadside-field.md`); ST5 composes both.

### 4. The textured render pass — a second program, alpha **blend**

A new GLSL program (the road's program is untouched — the pass is purely additive). GLSL ES 1.00 (Foundations §7):
`attribute`/`varying`/`gl_FragColor`, `precision`, a `uniform sampler2D`.

```glsl
// VERTEX (object pass) — projection identical to the road; forwards perspective UV (÷scale, like the field).
attribute vec2  a_ndc;        // pre-projected (Arch B: Rust did Camera::project)
attribute vec2  a_uvScaled;   // atlas UV · scale for this corner (the perspective-recovery payload)
attribute float a_scale;      // CAMERA_DEPTH / cz — feeds depth AND the UV divide
varying   vec2  v_uvScaled;
varying   float v_scale;
void main() {
    // same depthNdc + u_scaleNear/u_scaleFar as the road's shader (webgl.ts:49-57); w stays 1
    gl_Position = vec4(a_ndc, depthNdc(a_scale), 1.0);
    v_uvScaled = a_uvScaled;
    v_scale    = a_scale;
}
```
```glsl
// FRAGMENT (object pass) — recover perspective UV (÷scale), sample; the texel's alpha drives the blend (see note).
precision mediump float;
uniform sampler2D u_atlas;
varying vec2  v_uvScaled;
varying float v_scale;
void main() {
    vec2 uv = v_uvScaled / v_scale;            // undo the ·scale → perspective-correct UV (the field's trick)
    gl_FragColor = texture2D(u_atlas, uv);     // straight RGBA — no discard, no branch
}
```

> **Sprite UVs use the field's `·scale ÷ scale` perspective recovery (OQ7 — always `÷scale`).** Each
> corner carries `uScaled = u·scale`, `vScaled = v·scale` (the grid cell's ½-texel-inset UV — §3 — times
> that corner's `scale = CAMERA_DEPTH/cz`); the fragment divides by the interpolated `v_scale` to
> reconstruct the perspective-correct UV. It is **correct everywhere**: it *degrades to flat* when the 4
> corners sit at ~equal `cz` (every tree/sign, any gantry on a straight), and on a **bend** it keeps a
> **wide** overhead panel's texture from warping (its side corners spread in `cz`). This is the **same
> proven shader the field and the road's dash already ship** (`roadside-field.md` §4) at **no extra
> stride** — the `scale` channel was already carried for `depthNdc`. One ST3 check: `mediump` precision
> on the fine atlas UVs through the divide (`highp` on `v_scale` if it shimmers).

> **Why blend, not a `discard` cutout (OQ4).** The atlas has a real anti-aliased fringe — ≈45k texels
> (4.3%) at partial alpha (`.claude/resources/objects-sprite.webp`, measured). A hard `if (t.a < 0.5)
> discard` would re-harden that fringe into a staircase **and** make it crawl as a sprite scales while
> you drive (the 0.5 line lands on different texels each frame). **Blend** (`gl.enable(BLEND)`,
> `blendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)`, output the texel unmodified) keeps the artist's soft
> edge and is **natively branchless** — it *satisfies* `feedback_shader_branching` outright, with no
> `discard` carve-out. The two costs that normally favour cutout don't bite here: **occlusion** is kept
> (the depth **test** stays on; opaque road/hills already wrote depth — only the pass's *own* depth
> **write** goes off, via `depthMask(false)`, so transparent margins don't punch holes), and the
> **back-to-front order** is cheap — the view window is forward-only (`[position+NEAR, +VIEW_DISTANCE]`),
> so reverse-s (the *reverse* of the field's near→far walk) gives it for free, exact on a straight; on a
> bend, where s-order and view-depth diverge, a **`cz = dot(ray, forward)` sort** of the small window is the
> order-correct fallback (ST3 chooses) — keyed on `cz`, the *same* depth metric the buffer uses, not Euclidean
> camera distance (which can disagree at large lateral offset); "order-correct for non-interpenetrating
> sprites," which flat down-road cards are. And
> because the pass no longer `discard`s, **early-z is kept** (Foundations §16): fragments behind a crest
> are rejected *before* shading — the inverse of the old cutout plan's fill cost (§6). Cutout `discard`
> is **reserved** (the crisp-retro alternative), not built.

JS per frame, **last — after the field's horizon sky-overpaint (§5 render order)**, with `BLEND` on +
`depthMask(false)` and objects drawn **back-to-front** (far→near, §4 note): bind each in-view
atlas and issue its `drawArrays` (bucket by atlas, as the field's `field_draw_ranges` does — one bind
+ draw per in-view atlas; a single shared atlas collapses to one draw, OQ5). **Restore `depthMask(true)`
+ disable `BLEND` after the pass** — the **depth write-mask also gates `gl.clear(DEPTH_BUFFER_BIT)`** (GL ES
2.0 §4.2.3: a clear writes only the buffers the write-masks enable), so a leftover `depthMask(false)` makes
the *next* frame's depth-clear (`webgl.ts:384`) a **no-op** → stale depth accumulates → the scene corrupts
from **frame 2 on**. `depthMask(true)` is the **load-bearing** restore (a leftover `BLEND`-enable is *harmless*:
the opaque road/field fragments output alpha 1.0, so `SRC_ALPHA·src + (1−SRC_ALPHA)·dst = 1·src + 0·dst = src`
— pixel-identical; we restore both for hygiene). It is **caught only by a scenery-*present*, multi-frame check**
(a GL-spy restore assertion, or a frame-2 depth assertion) — the `scenery`-absent baseline (guarantee 6.1)
*cannot* catch it, because with scenery absent the pass never runs and `depthMask` is never touched. The Foundations §10 cost
knob is primitives-per-batch, and one atlas per scene-type keeps each batch a single bind.

### 5. Occlusion — decision record

**D2 decided 2026-06-09, shipped `da340ad`.** The engine is depth-tested (`LEQUAL`,
`webgl.ts:243-244`); the road writes `depthNdc(a_scale)` with `w=1`; clear is `COLOR|DEPTH`
(`webgl.ts:238`). Per-pixel occlusion (a tree-top peeking over a crest) is automatic and free.

This RFC's obligation is the **§9 RFC hook**: (1) emit correct `a_scale = CAMERA_DEPTH/cz` per
vertex, (2) keep `w = 1`, (3) keep geometry inside the `[NEAR_PLANE, NEAR_PLANE + VIEW_DISTANCE]`
`cz` window.

Two options were considered before D2:
- **Option A (depth buffer):** GPU per-pixel occlusion. **This is what shipped.** A tree-top
  correctly peeks over a crest; occlusion against the opaque road/field is free (depth test).
  Sprite-vs-sprite is *compositing*, not occlusion — handled by the back-to-front blend order (§4).
- **Option B (CPU horizon clip):** Walk the view window near→far, accumulate `horizon = max(road_ndc_y)`,
  cull sprites whose tops fall at/below horizon. Whole-sprite granularity — no partial occlusion.
  The authentic retro look (OutRun / Jake Gordon). **Never built; retired.**

**Scope of "automatic" — the ground-occluder prerequisite.** The depth test occludes only against
**rendered** geometry; the engine draws no terrain, and the ribbon is 4 m half-width
(`track.rs:17`). A billboard at `lateral = L` behind a crest is laterally covered by the ribbon's
depth only when `L/4 ≤ cz_obj/cz_crest` (necessary, not sufficient — vertical coverage must hold
too). Concretely, 20 m past an 80 m crest (ratio 1.25): an edge-hugging tree (`L ≈ 4–5`) is
covered; a forest spread (`L` up to 10, §2 defaults) partly leaks; a village setback (`L = 12–24`)
**always leaks** — the sprite body draws into side pixels holding only the cleared far-plane depth.
**The occluder for off-edge objects is the field (`roadside-field.md`):** opaque, auto-width,
depth-writing ground (contract guarantee 6.3) that rises over the crest and writes the nearer depth
those pixels need. On spans with **no field declared**, ground is sky (contract guarantee 6.7) and a
behind-crest object leaks — see Open Questions (*groundless spans*).

**Render order — the object pass draws LAST, after the field's horizon backstop.** The field (F3)
ends the frame with a **colour-only scissored clear of the whole band above the horizon row**
(`webgl.ts` render(): clear-ground → road → field → **sky-overpaint**, `webgl.ts:455-466`). Because
that overpaint is colour-only (it leaves depth intact), the object pass must run **after** it — else
every object pixel above the horizon is wiped: a tree-top peeking over a crest (the headline feature)
and, since an overhead sign sits wholly above the horizon, **the entire gantry**. Drawing objects last
is safe: depth still holds, so behind-crest objects depth-reject against the field's ground while
above-horizon tops draw onto the fresh sky. Frame order:
**clear-ground → road → field → sky-overpaint → objects.**

**Overhead-sign occlusion differs from a roadside object.** A gantry's **central span** sits over the
ribbon, so the road's own rising depth occludes it behind a crest — **no field needed** there; its
**wings** extend past the ribbon and depend on the field like a roadside object; and its **elevated
body above the crest silhouette** draws against sky (handled by the render order above, not the
field). So a behind-crest gantry is hidden where road/field cover it and peeks where it rises above —
verified at ST4.

### 6. Time-per-frame overhead (current baseline ≈ 0.5 ms/frame)

The headline risk is **overdraw, not object count** — but blend's overdraw is the *gentler* kind. Because
the pass no longer `discard`s, **early-z stays on** (Foundations §16): a sprite fragment behind a crest
is rejected by the opaque depth *before* shading. What remains is per-fragment **blend** (a read-modify-
write on the framebuffer) over *visible* coverage, plus overdraw where visible sprites overlap — with
`depthMask(false)`, transparent layers don't depth-reject each other, so every overlapping visible layer
shades (that is what makes the blend correct). (The field — `roadside-field.md` §6 — is still the
cheapest fill case: opaque, blend-free.)

| Cost | Estimate | Notes |
|---|---|---|
| WASM scatter | **—** | none — placement is JS-authored (§2) |
| WASM per-frame: cull + project | ~`N_visible · 4` corner projections; ~10 FLOP each | negligible |
| Vertex upload (zero-copy `bufferSubData` over a reused store — the landed seam) | `N_visible · 6 · stride`; ~tens of KB | ~0.05–0.2 ms; **eliminable** by a static bake later |
| Draw call | **1 per in-view atlas** | one bind each; one shared atlas ⇒ one draw |
| **Fragment / fill (overdraw)** | **the variable that matters** | early-z **kept** (no `discard`, §16) ⇒ behind-crest fragments rejected pre-shading; cost = per-fragment blend × *visible* coverage × overlap, **not** sprite count |

**Bottom line:** projection + upload + one draw ≈ +0.1–0.3 ms for a few hundred sprites → ~0.7 ms
total. A dense screen-filling forest is fill/overdraw-bound. Mitigations (§13/§15): a distance-fade
LOD is now **natural** — the pass already draws back-to-front, so a blended alpha-fade adds no new sort
(§15) — plus screen-size cull, keep quad geometry tight to the sprite, prefer fewer large sprites over many
tiny overlapping ones. (Numbers are order-of-magnitude — profile to confirm, §14.)

### 7. VRAM / WASM memory

**Texture-dominated** — everything else is sub-MB:

| Store | Size | Notes |
|---|---|---|
| **Atlas texture (dominant)** | 512² RGBA8 = **1 MB** · 1024² = **4 MB** · 2048² = **16 MB** (+ ~33 % if mipmapped) | one per scene-type; **the budget driver.** A retro 256–512 px sheet keeps a scene ≤ a few MB. |
| Field ground texture | 256² RGB8 = **192 KB** · 512² = **768 KB** | owned by `roadside-field.md` (§6 there) — listed for the whole-scene budget picture |
| Object instances (WASM heap) | `N_total · ~20 B` (`s, lateral, elevation, scale, sprite`) | 5 000 objects ≈ **100 KB** — negligible |
| Object verts, static-baked in VRAM | `N_total · 6 · stride · 4 B` | 5 000 · 6 · 5 fl · 4 B ≈ **0.6 MB** (stride 5: `[ndc_x, ndc_y, scale, uScaled, vScaled]` — the field's literal order) |
| Object verts, per-frame dynamic | transient, `N_visible` only | tens of KB, not resident |
| Depth buffer (engine default) | **0 extra** | `getContext("webgl")` allocates one by default (`depth: true`); A only *uses* it |

**Bottom line:** choose atlas resolution to the VRAM budget; instances and vertices are sub-MB. The
WASM heap cost is trivial.

---

## Implementation Plan — prerequisite sub-task DAG

```
   hills (approved) ───── prereq ─────┐   (ST0 verifies "occluded behind a crest" —
                                      │    a crest needs hills, so this is a TRUE edge)
   roadside-field.md ───── soft ──────┤   FIELD (split 2026-06-11): lands FIRST — own RFC +
   (the opaque texImage2D path ST0    │   contract, blocked only on zero-copy approval. Pioneers
    layers blend on + the ground      │   the opaque texImage2D path, and is the ground occluder
    occluder ST4 verifies against)    │   ST4 needs — a design dependency, not a build lock.
                                      ▼
        ┌─────────────────────────────────────────────┐
        │ ST0  Texture spike (Phase-0)                 │
        │  the alpha-blend + atlas-rect LAYER on the   │
        │  field's proven opaque texImage2D path:      │
        │  ONE sprite over the road                    │
        └──────────┬───────────────────────────────────┘
                   │
    ┌──────────────┴───────┐
    ▼                      ▼
   ┌────────────────────────────────────┐   ┌───────────────────────────────────┐
   │ ST1 Object model (no scatter)       │   │ ST2 Grid atlas + sprites manifest  │
   │  Object{s,lateral,elev,scale,spr};  │   │  per-sprite worldSize; grid UV     │
   │  validate; sort by s                │   │  computed; JS texImage2D (§3 seam) │
   └───────────────┬─────────────────────┘   └────────────────┬──────────────────┘
                   │                                          │
        ┌──────────▼──────────────────────────────────────────▼─────────┐
        │ ST3 Billboard emit + textured pass                              │
        │  project corners (Camera::project); UVs; 2nd program; 1 draw    │
        └───────────┬─────────────────────────────────────────────────────┘
                    │
        ┌───────────▼──────────────────────────────┐
        │ ST4 Occlusion — depth test + verify       │
        │  sprite tests depthNdc; depthMask off     │
        │  verify sprite-behind-crest is occluded   │
        │  (occluder = the field, roadside-field.md)│
        └───────────┬──────────────────────────────┘
                    │
        ┌───────────▼─────────────────────────────────────────────────────┐
        │ ST5 Real scene end-to-end — page.tsx wires a forest/village atlas │
        │  + scene script (+ field spans per the field contract) onto the   │
        │  deployed polyline; renders correctly                             │
        └────────────────────────────────────────────────────────────────────┘
```

### ST0 — Texture spike (Phase-0) · prereq: hills · *(layers on `roadside-field`'s proven `texImage2D` path)*
1. Minimal spike — **the alpha-blend + atlas-rect layer on top of the field's already-proven
   `texImage2D` path** (`roadside-field.md` lands the opaque tiling-ground case first; ST0 adds only
   what the *sprite* needs): upload a 1-sprite atlas (`texImage2D`), render **one** alpha-blended
   billboard over the road at a fixed `(s, lateral)`. Verify the texture path against Foundations
   §12 (its hook: verify in the spike, don't assert).
2. **Test gate (objective):** the spike sprite renders with transparent texels cut out, and is
   correctly depth-occluded when placed behind a crest.
3. **Comprehension gate:** AI asks one ≤3-line question, e.g. *"With `w=1`, which `gl_Position`
   component carries depth to the buffer, and why doesn't writing it re-break the stripe isoline?"*

### ST1 — Object model + validation (Rust only) · prereq: ST0
4. `Object { s, lateral, elevation, scale, sprite }` (one record — no `Placement` enum, §1b); the
   `SceneryConfig` serde structs (`atlas`, `sprites`, `objects`); `from_parts` validates (contract
   O1–O5) and **sorts the objects by `s`** (no scatter, no PRNG). New const `OVERHEAD_CLEARANCE_M`
   (the gantry default a config object may override).
5. **Test gate:** a bad config throws the right `JsError` per O1–O5 (atlas dims; sprite-index range /
   duplicate / bad size; undeclared sprite; `s` out of range; `scale ≤ 0`); a valid config builds an
   engine whose objects are `s`-sorted; the emit (ST3) is byte-identical across runs for a fixed list.
6. **Comprehension gate:** e.g. *"Why does the engine sort objects by `s` at construction, and what
   per-frame operation does that sort make cheap?"* (→ binary-search the view window, like the road.)

### ST2 — Grid atlas + sprites manifest (the §3 seam) · prereq: ST0
7. Rust: the `atlas` grid + `sprites[]` (per-index `worldSize`) from the config; the grid→UV compute
   (½-texel inset, contract §4). JS: load the atlas image, `createTexture` + `texImage2D` (RGBA) +
   `CLAMP_TO_EDGE` / `NEAREST` / no-mips, store the texture handle in `RoadRenderer` (`setSceneryAtlas`).
8. **Test gate:** the grid→UV compute returns the right inset rect for a cell index; an
   out-of-grid / undeclared `sprite` throws (O2/O3); JS uploads a test atlas with no GL error.
9. **Comprehension gate:** e.g. *"A sprite is a grid index — where does its UV rect come from, where
    does its world size come from, and why does the UV need a half-texel inset?"*

### ST3 — Billboard emit + textured render pass · prereq: ST1, ST2
10. `Engine::scenery_vertex_buffer()` — cull the s-sorted objects to `[w_lo, w_hi]`, build each fixed
    down-road quad (§1; `base.y = ground + elevation`, width = `sprite.worldSize × scale`), the UV
    from the grid index (§3) **× each corner's `scale`** (the `÷scale` recovery — §4), project the 4
    corners via `Camera::project`, emit `[ndc_x, ndc_y, scale, uScaled, vScaled]` (×6 — stride 5, the field's
    literal order; `scale` at index 2 feeds `depthNdc` **and** the fragment UV divide, §4/ST4). New GLSL program
    (§4); JS uploads + binds each in-view atlas + a `drawArrays` per atlas — with `BLEND` + `depthMask(false)`,
    **back-to-front** — **last in the frame, after the field's horizon sky-overpaint** (§5 render order).
11. **Test gate:** a hand-placed sprite renders at the correct screen position and size at several
    player positions; the sprite tracks the road as the camera moves; transparent texels show the background through (blend, soft fringe preserved);
    flat baseline (no scenery) is byte-identical to today.
12. **Comprehension gate:** e.g. *"The billboard's horizontal axis is the road's `N(s)` and its face
    points along `T(s)` — it never reads the camera. Why does that make the 4 world corners
    camera-independent, and what happens to the card's on-screen width as you draw level with it?"*

### ST4 — Occlusion: depth test + verification (D2 shipped) · prereq: ST3 (+ a field span as the crest occluder — §5 scope note; the field RFC must have landed)
13. The sprite pass's vertex shader writes `gl_Position.z = depthNdc(a_scale)`, `w = 1` — identical
    to the road (`webgl.ts:49-57`) — but runs `depthMask(false)` (it **tests** against the opaque depth,
    writes none of its own) and draws **back-to-front** (far→near, the blend order — §4); **no CPU
    horizon clip**. Verification renders the
    field under the demo crest — the depth an off-edge sprite tests against is the FIELD's (§5
    scope note; `roadside-field.md`). Confirm the §9 hook: correct per-corner `a_scale`, `w = 1`,
    geometry inside the depth window.
14. **Test gate:** a sprite placed beyond a demo crest (covering field span declared) is hidden —
    **per-pixel**: a tall sprite's
    top correctly peeks over the crest; a sprite on open flat road always draws; object-vs-object
    overlap composites correctly via the back-to-front blend order; an **overhead sign** behind a crest has its
    central span hidden by the road and its top **surviving the sky-overpaint** (it draws last — §5
    render order), not erased.
15. **Comprehension gate:** e.g. *"Why does the road need no rework for sprites to be occluded by a
    hill, and which single per-vertex channel carries the information that makes that true?"*

### ST5 — Real scene end-to-end · prereq: ST4
16. `page.tsx`: load a forest (and a village) atlas image, declare a scene script + a few overhead-sign
    placements over the deployed polyline's `s`-range (`engine.track_length()`, per the field
    contract), wire it through the engine construction / scenery API (exact binding per OQ3) —
    composing with the field spans `roadside-field` already wired.
17. **Test gate:** the deployed road renders with correctly-placed, correctly-occluded scenery; the
    no-scenery baseline is byte-identical to today; frame time stays within budget (profile §6).

---

## Requirements

### Functional
- [ ] **Objects are a JS-authored explicit list** (`{ s, lateral, elevation?, scale?, sprite }`),
      registered in the `scenery` config at construction; WASM does **no scatter** — it validates,
      sorts by `s`, and emits. One uniform record (no `Placement` enum; overhead = `lateral 0` +
      `elevation` + a wide sprite).
- [ ] Each object renders as a **fixed down-road-facing textured billboard** (horizontal axis `N(s)`,
      face along `T(s)`) at `C(s) + N(s)·lateral` (signed `lateral`), `y = sample(s).center.y +
      elevation` (default 0 = on the graded surface; a positive `elevation` lifts it — gantries).
- [ ] The **atlas** is a JS-owned grid sheet; WASM consumes only the grid dims + per-sprite world size
      (a sprite is a grid index, UV computed) and never touches pixels.
- [ ] The structured input is the `scenery` config of §3 (grid atlas + sprites + objects), serde-typed
      at the construction boundary, fail-loud (contract §5).
- [ ] An object behind a hill is **occluded** — per-pixel, by the engine depth buffer (D2 shipped;
      the sprite pass writes `depthNdc(a_scale)` like the road), verified over a declared field
      span (the ground occluder — `roadside-field.md`).
- [ ] A real imported road renders with a forest/village scene; the no-scenery baseline is unchanged.

### Non-functional
- [ ] **No new JS/npm libraries; no `rand`** (no WASM scatter). `serde` + `serde-wasm-bindgen` are
      reused at the **construction boundary only** (the field already added them; the per-frame +
      texture paths stay raw). Raw WebGL + raw WASM otherwise (Core Principle 1).
- [ ] No **per-frame** allocation beyond the object vertex window (objects are validated + sorted
      once at construction; post `zero-copy-vertex-upload`, the window is a reused buffer — zero
      steady-state allocation).
- [ ] Object vertex `(x, z, y)` are **absolute world-space** before projection
      (`feedback_vertex_z_absolute.md` — extends to objects).
- [ ] The road's render path is **untouched** (purely additive second program/buffer/draw — true
      under the shipped depth default too: the road already writes depth, `webgl.ts:57`).
- [ ] One texture bind / one extra draw call per scene atlas (Foundations §10 — primitives, not
      draw-calls, are the cost knob).
- [ ] `cargo test` stays green; config validation + placement + the depth/`a_scale` emit are tested
      behind a pure-fn seam (Principle 1 / §8 of PRINCIPLES.md).

---

## Non-goals

- **True building meshes** (walls/roof, a 3-D box you can pass) — v1 is billboards; meshes are a
  separate heavy axis (lighting, normals, far more geometry). The house/store flat-card tradeoff is
  accepted (§1).
- **Per-sprite lighting / shadows / day-night** — flat textured sprites only.
- **Animated / collidable objects** — scenery is static decoration; collision stays the deferred
  Foundations §11 concern (`abs(lateral) ≤ roadHalfWidth` is unaffected — **roadside** objects live
  outside the road edge; **overhead** signs sit over the road but are elevated above the vehicle).
- **Off-road terrain rendering** — only the road ribbon (and the sibling field pass) is drawn;
  objects approximate ground height by the road surface (Open Questions).
- **The field / textured ground** — split to `roadside-field.md` (2026-06-11); this RFC neither
  designs nor builds it, only composes with it (ST4 occluder, ST5 declarations).
- **Static VRAM bake of object verts** — per-frame upload (the landed zero-copy `bufferSubData` seam)
  first; a `static-track-buffer`-style bake is the natural follow-up once placement is proven.
- **LOD / mipmapped distance fade** — a perf mitigation (§6), not v1 scope; revisit if fill-bound.
- **WASM-side scatter / scene-type generators** — placement is JS-authored (§2); a `SceneKind`
  generator in WASM is a reserved extension, not v1.

---

## Open Questions

- ~~**ST-F's lifecycle home.**~~ **RESOLVED — the 2026-06-11 split.** The field is its own RFC
  (`roadside-field.md`, the renamed original file) with its own board row + contract; this file is
  the billboard half. Option (a) of the old fork, exactly as recommended
  (`feedback_split_coupled_rfc_dissolves_blocker`; the `slope-ramp`-vs-`hills` precedent).
- ~~**Occlusion: Option B (v1) vs Option A (D2)?**~~ **RESOLVED** — D2 decided 2026-06-09
  (depth-tested), shipped `da340ad`. Option B retired unbuilt; §5 kept as the decision record.
  This RFC's obligation reduces to the Foundations §9 hook (correct `a_scale`, `w=1`, stay in the
  depth window).
- ~~**Groundless spans: object occlusion without a field.**~~ ✅ **RESOLVED — (a) accept + document
  (Tiger, 2026-06-16).** The depth buffer hides a behind-crest object only where rendered geometry
  wrote nearer depth (§5); the **field** is that occluder. **The whole-track `width: Infinity` field
  is the recommended *default scene*** — a convention (the reference client declares it; `fields: []`
  still means a bare road, so the field's byte-identical baseline is preserved). Ground is therefore
  painted everywhere in the normal path and a behind-crest object cannot leak; a leak now requires
  *deliberately* leaving a field gap under scenery over a crest — a knowing build-time act, which the
  project trusts (`feedback_build_time_input_not_untrusted`). **(b)** construction-time field-coverage
  enforcement and **(c)** a CPU horizon clip are **reserved**, not built.
- ~~**Off-road / shoulder elevation (object half).**~~ ✅ **RESOLVED — flat-shoulder proxy default +
  an above-ground `elevation` knob (Tiger, 2026-06-16).** One rule: **`base.y = sample(s).center.y +
  elevation`**, `elevation` default **0** (the accepted flat-shoulder proxy — the object sits on the
  road-crown ground, riding hills). A **positive** `elevation` lifts it off the ground (raised signs,
  hanging objects), **unifying the vertical axis with the overhead sign** (whose `clearance` *is* an
  elevation). Exposed as an optional per-object **`elevation`** (default 0); a gantry sets it to a clearance
  (`OVERHEAD_CLEARANCE_M`). **Signed** (a negative value drops toward true off-road ground on a
  hillside — the correction this OQ originally mused). A `[min,max]` jittered range is a trivial later
  extension. (The field's half lives in `roadside-field.md`.)
- ~~**Wide-object UV (flat vs `÷scale`).**~~ ✅ **RESOLVED — always `÷scale` (Tiger, 2026-06-17; mirror
  the field).** Each corner carries `uScaled = u·scale`, `vScaled = v·scale`; the fragment divides by the
  interpolated `scale` to reconstruct the perspective-correct UV (§4). **Correct everywhere** — it
  *degrades to flat* when the 4 corners sit at equal `cz` (every tree/sign, any gantry on a straight),
  and on a bend it keeps a wide gantry's texture from warping. Chosen over flat-v1 because it is the
  **same proven shader the field + road-dash already ship**, at **no extra stride** (`scale` was already
  carried for depth) — so "always correct" costs ~nothing. ST3 verifies one thing: `mediump` precision on
  the fine atlas UVs through the divide (`highp` on `v_scale` if needed). *(The old "clearance"/"width"
  forks were resolved by the redesign: clearance = `elevation`; width = `worldSize`.)* **Last open OQ →
  `OQ = ∅`.**
- ~~**Input encoding — builder calls vs packed arrays.**~~ ✅ **RESOLVED — construction config, flat
  object list (Tiger, 2026-06-16; = OQ3).** Objects ride the `scenery` member of `new Engine(config)`
  (serde, immutable — the field's model), as a flat JS-authored `objects[]` list. No builder calls, no
  packed-array fallback, no WASM scatter (§2/§3). Contract `engine-scenery-objects.v1.md` is the spec.
- ~~**Alpha: cutout `discard` vs blend.**~~ ✅ **RESOLVED — alpha *blend* (Tiger, 2026-06-17;
  reverses the 2026-06-16 `discard` call after inspecting the atlas).** The sprite sheet
  (`.claude/resources/objects-sprite.webp`) has a real anti-aliased fringe — **≈45k texels (4.3%) at
  partial alpha** (measured). A `0.5` cutout re-hardens that fringe into a staircase *and* makes it
  crawl frame-to-frame as a sprite scales while driving; blend keeps the soft edge and is **natively
  branchless** (it satisfies `feedback_shader_branching` with no `discard` carve-out). The two costs
  that normally favour cutout don't bite: **occlusion is kept** — the depth **test** stays on and the
  opaque road/hills already wrote depth; only the pass's own depth **write** is suppressed
  (`depthMask(false)`, so transparent margins don't punch holes) — and the **back-to-front order is
  cheap**: the forward-only window makes reverse-s (the reverse of the near→far walk) a zero-cost
  approximation, exact on a straight (a `cz = dot(ray, forward)` sort of the small window — keyed on the
  buffer's own depth metric, not Euclidean distance — is the order-correct-on-bends fallback, ST3). Bonus: no `discard` ⇒ **early-z kept** (§16) — behind-crest fragments reject before
  shading (the *opposite* of cutout's fill cost). **Cutout `discard` (crisp-retro) is reserved**, not built.
- ~~**Atlas resolution / count — and the filtering fork.**~~ ✅ **RESOLVED — `NEAREST` + no mips
  (Tiger, 2026-06-16): simplest.** Crisp retro look, **hazard-free by construction**: the §12/§13 traps
  — black fringe, atlas mip-bleed, alpha-coverage collapse — are all `LINEAR`/mip averaging artifacts, so
  `NEAREST` + no-mips removes them *regardless of blend-vs-cutout* (blend composites correctly via straight
  alpha — `premultiplyAlpha:'none'` + `SRC_ALPHA` over). NPOT-legal (`CLAMP_TO_EDGE`). Accepted cost:
  far-distance minification shimmer — blend's edge-smoothing win is **near-field** (a separate reopen of
  this OQ, mips + `LINEAR`, would buy distance AA). `LINEAR`/mipmapped is **reserved** behind those three
  named fixes (+⅓ VRAM, POT). The field legitimately differs (it *does* mipmap) because it is **opaque** —
  the averaging traps are `LINEAR`/mip-only.
  **Atlas count** (one shared vs one-per-scene-type) is a **code-neutral authoring call** — the emit
  buckets by atlas either way; not an engine decision.
- ~~**Should scenery get its own board sector?**~~ ✅ **RESOLVED — yes, a `scenery` sector (Tiger,
  2026-06-16).** The object-model / billboard-emit concern gets its own sector (distinct
  from `texture`, the GL-atlas sector Foundations §12 declares), so two RFCs touching scenery
  (`roadside-objects` + `text-rendering`'s billboards) collide there. **Lands at the scheduling board
  update** (when `roadside-objects` is accepted) — alongside the **`texture` sector**, which Foundations
  §12 declares but the board legend still lacks (a field-era gap to formalize in the same pass).
  Argues for a `scenery.rs` module home (the diff-plan module-placement flag).

---

## Constraints

- **Raw WASM + raw WebGL, zero libraries** (Core Principle 1; `feedback_architecture_performance_goal.md`).
  No Three.js / sprite library; no `rand` (no WASM scatter). `serde` is reused at the construction
  boundary only (the field added it; per-frame + texture paths stay raw).
- **Geometry is produced in Rust → WASM; JS only uploads / binds / draws** (Foundations Orientation,
  §6). The atlas *image* is the one exception JS owns end-to-end — WASM never sees pixels — but
  the billboard vertices are WASM (placement is JS-authored — §2).
- **Textures are JS-owned; the atlas is a grid sheet, NPOT-legal.** Same H1 JS-only pipeline as the
  field's ground tile (§3; `texture-delivery-pipeline-20260611`). Sub-rect sampling with
  `CLAMP_TO_EDGE` + `NEAREST` + no mips means **no POT mandate** (unlike the field's `REPEAT` tile);
  UV is computed from the grid index with a half-texel inset (contract §4).
- **Deterministic by construction** (Core Principle 13). The engine's emit is a pure function of
  `(track, the fixed object list)` — no time, no iteration-order dependence; regression-testable.
  Placement is JS-authored (§2), so scatter reproducibility (if wanted) is the client's concern.
- **Vertex `x,y,z` absolute world-space** before projection (`feedback_vertex_z_absolute.md`).
- **No `if/else` *color* branch in GLSL** (`feedback_shader_branching.md`). The object pass uses **alpha
  blend** — natively branchless (`gl_FragColor = texel`; the fixed-function blender composites), so **no
  carve-out is needed** (§4). The reserved cutout `discard` would be the exception, but it isn't built.
- **A correctness claim is a hypothesis until reproduced** (`feedback_verify_review_finding_before_fixing.md`).
  The `w=1`-keeps-depth-and-affine-varyings claim was since **verified in production** by
  `depth-test` (`da340ad`: depth on + stripe intact; Foundations §9). The obligation transfers to
  ST0–ST4's own new claims — the blend pass's depth-test-without-write occlusion (+ back-to-front order), the behind-crest occlusion over
  a field span — which the test gates reproduce before reliance.
- **ASCII for spatial explanations; derive before code** (`feedback_ascii_visualization.md`,
  `feedback_line_by_line_understanding.md`).
- **Backward compatibility.** No scene script ⇒ no objects — the road (and any declared field)
  renders byte-for-byte as without this RFC.
- **Re-read after Tiger edits.** Confirm `consts.rs` / `webgl.ts` / `lib.rs`, the landed `hills`
  state, and `roadside-field`'s progress at implementation start.

---

## References

| Topic | File / URL |
|-------|-----------|
| **The field — split sibling (ground occluder + opaque-texture pioneer)** | `.claude/tasks/roadside-field.md`; contract `.claude/contracts/engine-scenery-field.v1.md` |
| Depth-test conversion (D2) — the shipped engine default | `.claude/tasks/depth-test.md`; `da340ad` |
| Road-relative `(s, lateral)` model — object placement frame | `ENGINE_FOUNDATIONS.md` §4; `packages/wasm-engine/src/track.rs` (`edge`) |
| Real-3D projection (`Camera::project`), M/V/P chain | `ENGINE_FOUNDATIONS.md` §1–§2; `packages/wasm-engine/src/camera.rs` |
| Quad-strip mesh, non-indexed `drawArrays`, 6 verts/quad | `ENGINE_FOUNDATIONS.md` §5; `packages/wasm-engine/src/lib.rs` (`vertex_buffer`) |
| WASM-emits / JS-uploads seam | `ENGINE_FOUNDATIONS.md` §6 |
| GLSL ES 1.00 limits, branchless shader, `sampler2D` | `ENGINE_FOUNDATIONS.md` §7; `memory/feedback_shader_branching.md` |
| **Depth / painter's order — the occlusion question's home** | `ENGINE_FOUNDATIONS.md` §9 (ES 2.0 PG Ch. 11, p. 245) |
| Rasterization / batching / one-atlas-one-bind | `ENGINE_FOUNDATIONS.md` §10 |
| Optimization method (ms-not-FPS profile gate) · culling/LOD fill mitigations · GPU early-z & overdraw | `ENGINE_FOUNDATIONS.md` §14, §15, §16 |
| **Texturing + billboards — Foundations §12–§13** (the `texture` sector; ST0 verifies per §12's hook) | `ENGINE_FOUNDATIONS.md` §12, §13 — the page-cited book layer lives there |
| **Texture delivery pipeline — the H1 JS-only contract backing §3** (raw asset → `texImage2D`; `createImageBitmap` options; build-time WebP; ST0 measurement plan) | `.claude/research/texture-delivery-pipeline-20260611.md` |
| Hills — elevation provider + the behind-crest premise | `.claude/tasks/hills.md` |
| Painter's-order RFCs D2 already mooted (historical) | `.claude/tasks/project-in-shader.md`, `.claude/tasks/static-track-buffer.md` |
| `w=1` / affine varyings (why the stripe fix survives a manual `z`) | `memory/feedback_dash_stripe_projection.md`, `memory/feedback_quad_diagonal_artifact.md` |
| The split that produced this RFC (blocker-set dissolve) | `memory/feedback_split_coupled_rfc_dissolves_blocker.md` |
| Proof-not-screenshot for the depth/`w=1` claim | `memory/feedback_verify_review_finding_before_fixing.md` |
| Jake Gordon racer (sprites + `maxy` clip = Option B's ancestor) | `https://jakesgordon.com/writing/javascript-racer-v4-final/`; `memory/reference_jake_gordon_racer.md` |
| Vertex position absolute world-space | `memory/feedback_vertex_z_absolute.md` |
| Deterministic-by-construction | `memory/project_*` (Core Principle 13; `PRINCIPLES.md §11`) |
