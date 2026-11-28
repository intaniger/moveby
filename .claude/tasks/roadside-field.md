# Task: Roadside Field — Textured Ground Alongside the Road

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_index.md (the board). RFC lifecycle FSM: CLAUDE.md § "SDLC & RFC Lifecycle". -->

> **Status — pre-flight re-verified 2026-06-13 (origin: 2026-06-11 split).** **This file is the
> renamed `roadside-scenery.md`** (Tiger's split, 2026-06-11): the old RFC carried two separable
> features — this **field** (flat textured ground) and the vertical **objects** (billboards), which
> moved to **`roadside-objects.md`**. The split realizes the old *lifecycle-home* Open Question's
> recommended option (a) (`feedback_split_coupled_rfc_dissolves_blocker`): the field's blocker set is
> disjoint from the billboard set, so it proceeds alone.
>
> **Take-off readiness (2026-06-13).** Both `evolves` prerequisites are now **`approved`** — **hills**
> (`9416c1d` → settled `ccdbbf3`/`0f487c8`) and **`zero-copy-vertex-upload`** (settled; both layers
> `fe81149`+`4950d58`); **slope-ramp** (the hills follow-on, soft-hills `VerticalProfile` refactor
> `dfb62d5`) is approved too. The engine is depth-tested (`LEQUAL`), `VIEW_DISTANCE = 160`,
> **`cargo test` 52/52** (2026-06-13). `OQ = ∅`. ⇒ **CLEARED for T3 — awaiting only Tiger's explicit
> `approve`**, plus a clean runway (two pre-flight items: uncommitted working-tree residue in F1's own
> files `lib.rs`/`page.tsx`, and the absent F3 texture asset `.claude/resources/grass-texture.webp` —
> see the take-off report). The *first implementable scenery slice*. **Re-read `consts.rs` /
> `webgl.ts` / `lib.rs` at F1 start — the tree moved through zero-copy / hills / slope-ramp /
> build-flags, so every code line-ref below is point-in-time** (Convention §, lines 42–44).

> **⚠ T-3 settle amendment (2026-06-18) — `width` removed.** At the F3 M_review settle (force-land B,
> Tiger) the per-span width knob was reversed out: **`FieldSpan` has no `width` field**; **auto-width ∞
> is the only mode** (`λ_out = min(λ_near, λ_cap)` — depth-window + near-clip, no per-span bound). The
> error model is now **E1/E2/E4** (E3 "width ≤ 0 / NaN" dropped). The `width` / `Infinity` / E3 prose
> below is **superseded design history** (the RFC records the journey); the shipped contract is
> width-free. See diff-plan `reviews/roadside-field-f3-worktree-diff-plan-20260618.md` §①.B.

## Handoff — for the next agent (2026-06-11, post-split)

> Orientation for whoever picks this up next. The body below is **current**: the field's surface was
> pivoted **solid colour → tiling ground texture** (Tiger, 2026-06-11), that pivot is reconciled
> across this file + the contract, and the **split** (also Tiger, 2026-06-11) made the field its own
> RFC — the *lifecycle-home* Open Question is **resolved**, K = 3 phases (F1–F3 below).

**State.** `proposed`, **plan-complete: `OQ = ∅`** — all nine Open Questions resolved 2026-06-12
(below). The T3 guard (`OQ = ∅`) is satisfied; **T3 now awaits ONLY Tiger's explicit `approve`** — the
prerequisite landings are done. Deps + scheduling live on the board (`.claude/tasks/_index.md`, the
SoT) and the Status banner above; the load-bearing pair is **hills** (the graded `center.y` this
paints on) + **`zero-copy-vertex-upload`** (the upload seam F3 adopts), **both `approved` 2026-06-13**.

**Next, in order:**
1. **Settle the last T3-gating Open Question** (Tiger's call): **shoulder-elevation proxy** — the only
   one left. *Settled 2026-06-12 (this session): auto-width = `Infinity` · minification = Option B
   (mipmapped) · contract home = `.claude/contracts/` blessed · input encoding = serde config object ·
   multi-texture = per-span `texture_id` · UV = **road-frame · `surface_length` · `FIELD_TILE_M = 8`** ·
   **construction-time model** — fields + polyline move into `new Engine(config)` (Decision 2 / F1).*
2. **Implement (its own session, after zero-copy approval):** F1 input API → F2 emit → F3 texture +
   render pass, per §§1–7 + the contract. The field **pioneers the opaque `texImage2D` path** (the
   H1 JS-only pipeline, research-backed — `texture-delivery-pipeline-20260611`); the
   perspective-correct tiling reuses the dash's `÷ scale` recovery under `w = 1` (§4). Re-read
   `consts.rs` / `webgl.ts` / `lib.rs` + the settling hills / zero-copy reviews at start — the tree
   moves.

**Convention.** Code line-refs are **point-in-time** (the tree moved through zero-copy + hills;
re-verify on pickup — e.g. `sample()` is `lib.rs:388` here vs `lib.rs:276` in Foundations §4). Bare
**§N** = this RFC's own Architecture / Design subsection; **Foundations §N** = the engine card.

## Summary

The road runs through empty space: everything beside the ribbon is the clear colour — sky blue
(`webgl.ts:237`) — so the "ground" beside the road is literally *sky* today. This task paints a
**grass-textured field** alongside the road: per window strip, a quad from the road edge outward,
lying **in** the ground plane (`y = sample(s).center.y`, the flat-shoulder proxy), with **zero
vertical extent** — **no tree, no billboard, no vertical object** (Tiger's explicit constraint; the
billboard half of the old RFC lives in `roadside-objects.md`). The surface is a **tiling ground
texture** (Tiger's call, 2026-06-11 — a solid colour read as too flat): one JS-owned grass tile,
world-anchored and **perspective-correct** via the dash's proven `·scale ÷ scale` recovery under
`w = 1` (§4). **F3 also delivers a horizon ground/sky backstop** — the renderer paints ground below
the per-frame horizon and sky above — resolving the inside-bend sky slivers the depth-capped apron
alone cannot cover (§3, F3 step 7b).

Input crosses the WASM↔JS seam through a **dedicated OpenAPI-style contract**
(`.claude/contracts/engine-scenery-field.v1.md` — what a Swagger spec is to an HTTP client, this is
to `page.tsx`): the field declarations are the `fields[]` member of the **`EngineConfig` object
passed to `new Engine(config)`** (construction-time, immutable — Decision 2; serde-typed both sides),
fail-loud at construction. The **texture** never crosses the seam —
JS owns it end-to-end (`texImage2D`; the research-backed H1 pipeline), making this RFC the
**texture-path pioneer for the opaque case**: `roadside-objects`' ST0 spike layers alpha-cutout +
atlas-rects on the path proven here.

Beyond its own looks, the field is **load-bearing for the objects RFC**: the depth buffer occludes
only against *rendered* geometry, so the opaque, auto-width, depth-writing field is the ground that
hides a behind-crest sprite (`roadside-objects.md` §5). Field first, objects on top.

---

## Context

### What exists — and what is genuinely new

The engine today draws exactly one thing: the road ribbon. There is **no texture code anywhere**
(`grep -ri 'texImage2D\|createTexture\|sampler2D' packages/` → zero hits), no second draw pass.
Everything the field needs is new *additive* code; nothing existing is rewritten — the road already
writes depth (`webgl.ts:57`). The pieces it builds on:

| Building block | Where | How the field uses it |
|---|---|---|
| `(s, lateral)` road-relative model — `worldPos = C(s) + N(s)·lateral` | Foundations §4; `TrackPoint::edge` already does `center ± right·TRACK_HALF_WIDTH` (`track.rs:89`) | a **field** is the whole lateral band beyond the edge — the same frame, a larger `lateral` |
| `sample(s)` → interpolated `TrackPoint` (incl. real `center.y` — hills landed) | `lib.rs:388` | the apron lies at the **graded** `y` (flat-shoulder proxy) and span cuts are sampled exactly |
| `Camera::project(world) -> Option<(ndc_x, ndc_y, scale)>` | `camera.rs:69`; Foundations §1–§2 | project each field corner exactly as a road corner — same camera, same frame |
| Quad = 6 explicit verts, non-indexed `drawArrays` | Foundations §5; `lib.rs:42,289-295`, `webgl.ts:311` | a field strip is one more quad, same winding, in a **second** buffer + draw call |
| WASM-emits / JS-uploads-binds-draws seam | Foundations §6 | WASM emits field verts + tiling-texture UVs; JS uploads, binds the ground texture, draws |
| **Depth test enabled** (`LEQUAL`), `gl_Position.z = depthNdc(a_scale)`, `w=1` (`webgl.ts:243-244,49-57`) | Foundations §9 (rewritten post-D2) | the field writes depth like the road — it rides crests, is occluded behind them, and **is the occluder** for `roadside-objects`' sprites |
| The dash's perspective-correct `s` varying — `v_sScaled / v_scale` | `webgl.ts:31,41,88-90`; `merge-straight-quads.md` §"interpolate `(s/cz, 1/cz)`, divide"; anchor: `consts.rs:23-25` | the tiling UV reuses this recovery **verbatim** (§4) — the field's one new varying rides a proven idiom |

**Textures are the `texture` sector — Foundations §12** (authored 2026-06-11). Texture claims cite
the card; the page-cited book layer (RTR 4e Ch. 6, *WebGL PG* Ch. 5, *ES 2.0 PG* Ch. 9) lives there,
not here. The precise API call sequence is **research-backed** (`texture-delivery-pipeline-20260611`:
H1 JS-only confirmed, the `createImageBitmap`-options contract) — what **F3** still owns is
*measurement* (decode / `texImage2D` / first-draw `ms`) and the POT resize verification, not the
call shape.

### Why this ships after hills and zero-copy

- **hills `approved`** — the field paints ground at `sample(s).center.y`, **real integrated
  elevation since hills landed** (`9416c1d`: lerped at `lib.rs:341`, inherited by `edge` at
  `track.rs:92`); riding a crest and being depth-occluded behind it (F3's visual gate) only mean
  something on graded ground. FSM-wise hills is `in-review`, so the dep means its **approval** (T9),
  not its existence in the tree.
- **`zero-copy-vertex-upload` `approved`** (Tiger's sequencing call, 2026-06-10) — the field's
  buffer path **adopts the landed zero-copy seam** (pre-allocated store + per-frame `bufferSubData`
  over a reused-buffer view, mirroring `fill_and_view`, `lib.rs:213` / `webgl.ts:273`).

### Current state (re-read before implementing — the tree moves)

`cargo test` in `packages/wasm-engine` is green — **52/52** (2026-06-13 verify; was 46/46 on
2026-06-11). Since authoring, the prerequisite/adjacent work all **landed and is now `approved`**:
**depth-test** (`da340ad`), **hills** (`9416c1d` → settled `ccdbbf3`/`0f487c8`), **slope-ramp**
(soft-hills `VerticalProfile` refactor — `dfb62d5`/`196c506`), and **`zero-copy-vertex-upload`**
(both layers `fe81149`+`4950d58`, settled). `VIEW_DISTANCE` is still **160**. The `TrackPoint` public
surface F2 builds on (`center.y` · `surface_length` · `tangent_x/z` · `edge(sign)`) is unchanged by
the soft-hills refactor (verified 2026-06-13). **Uncommitted working-tree residue** sits in F1's own
files at pre-flight (a velocity dev-toggle flip in `lib.rs`, a polyline/elevation swap in `page.tsx`,
plus the build-flags `Cargo.toml`/`next.config.js` changes) — clear the runway before F1. Per
CLAUDE.md "re-read after Tiger edits", re-confirm `consts.rs` / `webgl.ts` / `lib.rs` at F1 start.

---

## Decision

1. **The field is its own RFC — the first scenery slice (split 2026-06-11).** Tiger's first slice
   (2026-06-10), split out of `roadside-scenery.md` per the old lifecycle-home Open Question's
   option (a): flat textured ground, zero vertical objects, **K = 3 phases**, shipped as its own
   session after `zero-copy-vertex-upload` lands. The billboard half is `roadside-objects.md`.
2. **Input via the construction-config constructor (the OpenAPI-style contract).** Field declarations
   + the polyline/elevation move **into `new Engine(config)`** as members of one **serde config
   object** (`EngineConfig { polyline, elevation, fields }` — Tiger, 2026-06-12, superseding the
   post-construction `scenery_add_field` builder + its lifecycle): construction-time, **immutable**,
   fail-loud `JsError` (structural serde + domain **E1–E4**, no E5 — there is no first-frame close).
   The serde boundary is **JS-only** — the `#[wasm_bindgen(constructor)]` deserializes then delegates
   to a Rust-native core builder (`from_parts`) the `cargo test` suites call dep-free. Normative spec:
   `.claude/contracts/engine-scenery-field.v1.md` (this RFC is its *lifecycle home*; binds at T3). No
   per-span colour — the surface is the texture (Decision 3); per-span **`texture_id`** selects which
   ground texture (multi-texture, OQ-G resolved).
3. **v1 texture bundle — one JS-owned POT ground tile, `REPEAT` + `NEAREST`, the H1 pipeline.**
   The grass tile is fetched + decoded + uploaded entirely in JS (`createImageBitmap` with
   `premultiplyAlpha:'none', colorSpaceConversion:'none'` → `texImage2D` — research-backed,
   `texture-delivery-pipeline-20260611`; WASM never sees pixels). World tiling needs `gl.REPEAT`,
   which **WebGL 1 forbids on NPOT** (Foundations §12 — the ES 2.0 NPOT rule: legal only with
   `CLAMP_TO_EDGE` + non-mipmapped, so `REPEAT` forces POT); an NPOT tile samples solid **black, no
   error**. The 1254² source (`flat-road-texture.png`) is **build-resized to a small POT tile**
   (256²–512² — it tiles, so it shrinks freely; a VRAM + network win over the 1.7 MB original).
   `NEAREST` **mag** (crunchy retro look up close) + `LINEAR_MIPMAP_LINEAR` **min** + `generateMipmap`
   (mip-filtered far — kills the distant shimmer; **Tiger's OQ-B call, 2026-06-12**; the +⅓ VRAM ≈
   256 KiB on the 512² tile is negligible; low-hazard because the field is opaque). One texture, one
   bind, one draw for all spans.
4. **Perspective-correct world-tiled UV — the dash's `÷ scale` recovery, verbatim.** The texture
   tiles every `FIELD_TILE_M` metres in the road frame `(s, lateral)`, and the UV varyings ride the
   engine's proven perspective-correct idiom: carry `u·scale` / `v·scale` (affine under `w = 1`),
   divide by `v_scale` in the fragment (§4; `webgl.ts:88-90`). A raw affine UV would **not
   foreshorten** — the exact warp Tiger rejected for the dash.
5. **Occlusion: inherited — D2 decided (2026-06-09), shipped (`da340ad`).** The engine is
   depth-tested; the field writes `depthNdc(a_scale)` with `w = 1` exactly like the road, so it
   rides crests and is occluded behind them per-pixel — and it is itself the **ground occluder**
   `roadside-objects`' off-edge sprites need (their §5). Per the Foundations §9 RFC hook the pass
   (1) emits a correct `a_scale = CAMERA_DEPTH/cz` per vertex, (2) keeps `w = 1`, (3) keeps geometry
   inside the `[NEAR_PLANE, NEAR_PLANE + VIEW_DISTANCE]` `cz` window — the lateral near-clip (§3)
   exists exactly for (3).

---

## Architecture / Design

### 1. The concept — ground where sky is today

```
  SCREEN (today → with the field):          ░ sky (clear colour)   ▒ field   ▓ road

     ░░░░░░░░░░░░░░░░░░░░░░░░░           ░░░░░░░░░░░░░░░░░░░░░░░░░
     ░░░░░░░░░░▄▓▓▄░░░░░░░░░░           ░░░░░░░░░▒▄▓▓▄▒░░░░░░░░░   ← far: field wedge narrows
     ░░░░░░░▟▓▓▓▓▓▓▓▙░░░░░░░    ──►     ░▒▒▒▒▒▒▟▓▓▓▓▓▓▓▙▒▒▒▒▒▒░     with the road (perspective)
     ░░░░▟▓▓▓▓ road ▓▓▓▙░░░░           ▒▒▒▒▒▟▓▓▓▓ road ▓▓▓▙▒▒▒▒▒   ← near: ground fills the
     ░░▟▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▙░░           ▒▒▟▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▙▒▒▒     screen sides
```

Per window strip, a quad from the road edge outward, lying **in** the ground plane
(`y = sample(s).center.y`, the flat-shoulder proxy — Open Questions), zero vertical extent, surfaced
with the tiling grass texture (§4). The texture pivot (2026-06-11) changed **only** the per-vertex
payload (UV in, colour out) and the fragment shader — the geometry (§2–§3) is unchanged from the
colour-field design.

### 2. Geometry — one trapezoid per (strip × side × overlapping span)

The field rides the *same* breakpoint pair-walk as the road (`partition_point` window, near→far):

```
  TOP VIEW (XZ).  One window strip [b, t] — the road quad and its left-field neighbour:

    outer_b ●────────────────● outer_t      outer_* = edge_* + R̂(s)·λ_out   (λ_out, depth-clipped)
            │   FIELD (left)  │
     edge_b ●────────────────● edge_t       edge_*  = TrackPoint::edge(−1)  ← the road's OWN corners:
            │      ROAD       │               the field's inner edge re-emits the road-edge positions
            ●────────────────●               ⇒ identical (ndc_x, ndc_y, scale) ⇒ watertight, no crack
```

- **Inner corners** = `edge(±1)` (`track.rs:89`) — the exact `Vec3` the road quad projected, through
  the same `Camera::project` ⇒ bit-identical screen positions. No T-junction, no overlap.
- **Outer corners** = `center + right(s)·(TRACK_HALF_WIDTH + λ)·sign`, `y = center.y` (the
  flat-shoulder proxy — the ground stays level with the road crown; Open Questions).
- **Span-boundary cuts are exact, even across a merged straight.** A strip that straddles a span
  boundary is cut at `sample(boundary)` (`lib.rs:388`), not snapped to strip granularity — a merged
  100 m straight quad must not smear one span's surface over its neighbour
  (`feedback_merge_in_data_not_renderer`: the cut lives in the data producer). **Caveat (cut rows
  only):** the cut inner corner is *not* a road vertex, so f32 coincidence with the road's screen
  edge is not guaranteed (lerped-heading drift ~5×10⁻⁵ m at 0.5 m steps) — a sub-pixel T-junction.
  Either accept-and-document, or place the cut inner corner on the **screen-space lerp** of the two
  projected road corners (exactly on the rasterized edge). Watertightness is bit-exact only at
  **shared strip rows** (the contract's guarantee 6.4 is scoped accordingly).

### 3. The lateral clip — 1-D *linear* solves (derive before code)

Define the **outward direction** `D̂ = sign·R̂(s)` (`sign = ±1` for right/left; `R̂` the track-right
unit at that sample — exactly unit, `y = 0`, `track.rs:82-83`). Every camera-frame coordinate of the
outer corner is **linear in λ** (the lateral extension): `corner(λ) = E + D̂·λ` with `E` the
road-edge corner, so

```
   cz(λ) = cz(E) + λ·dot(D̂, f̂cam)          (forward component — linear in λ)
   cx(λ) = cx(E) + λ·dot(D̂, r̂cam)          (right component   — linear in λ)
   sign identity: dot(R̂(s₀+Δs), f̂cam) = −sin(κ·Δs)  — the bend's INSIDE is where dot(D̂,f̂cam) < 0
```

The emit clamps `λ_out = min(λ_near, λ_cap)` per corner row, branches below. *(The
camera-frame dots need `Camera::right()` — currently **private** (`camera.rs:50`, "the only caller
is `project()`") — so F2 exposes it `pub(crate)` and updates that comment: a small, declared
engine delta.)*

1. **Near clip (required, not cosmetic).** Keep `cz(λ) ≥ NEAR_PLANE`. Concrete numbers: on the
   sustained `κ = −0.02` bend (R = 50 m — the FACT-B-era curve), the turn centre sits only **50 m**
   laterally inside the bend. A 64 m-wide inside field *contains* it (4 + 64 = 68 m > 50 m) and
   physically wraps behind the camera: at the nearest strip (`Δs = 0.25`),
   `dot(D̂, f̂cam) ≈ −sin(|κ|·Δs) ≈ −0.005`, the inside edge corner itself sits at
   `cz(E) ≈ 0.25 − 4·0.005 ≈ 0.23`, so `cz(64) ≈ 0.23 − 64·0.005 ≈ −0.09` — **behind the camera
   plane**. Without the clip, the all-or-nothing quad cull (`lib.rs:234-250`) drops the whole
   nearest quad → a bottom-of-screen hole that flashes with the bend
   (`feedback_merge_quad_cull_flash`'s blast-radius lesson) — and corners that *survive* the cull
   with `cz ∈ (CULL_MIN_CZ, NEAR_PLANE)` are worse: `scale = CAMERA_DEPTH/cz` explodes (up to
   ~2 680) and smears a giant quad across the screen. With the clip:
   `λ_near = (cz(E) − NEAR_PLANE) / (−dot(D̂, f̂cam))` when the dot is negative (`+∞` otherwise).
   **Degenerate branch:** when `cz(E) < NEAR_PLANE` already — the road's own inside-edge corner on
   a bend (the 0.23 above), which the road legitimately emits under its `CULL_MIN_CZ` contract —
   `λ_near < 0`: clamp to 0 and drop the row's outward extension (a naive solve emits a quad folded
   back across the road). So the **outer** corners stay at `cz ≥ NEAR_PLANE` *by construction*
   (capping their `scale ≤ SCALE_NEAR`), while the **inner** corners inherit the road's own corner
   contract (`cz ≥ CULL_MIN_CZ`, `depth_ndc`'s `[−1,1]` clamp as backstop, `consts.rs:75-77`) —
   identical to the road's behaviour on the same bend, benign because road and field are
   screen-disjoint.
2. **Auto-width (`width = ∞`) — over-extend, let the GPU clip (no crossing solve).** An earlier
   draft solved `|ndc_x(λ)| = 1 + ε` for the exact screen-edge λ; an advisor pass showed that solve
   is **dead weight** for opaque ground. Instead extend λ to a **cap** and let clip-space clipping
   (`w = 1` ⇒ the GPU clips at `|ndc_x| ≤ 1`) trim the off-screen part **before rasterization** —
   genuinely free, unlike the post-shader `discard`. It yields the same pixels because: **(a)** at
   the **near** rows the road edge already projects to `ndc_x ≈ CAMERA_DEPTH·4/0.25 ≈ 4.3` (far
   off-screen), so even `λ ≈ 0` fills them; **(b)** at **mid/far** rows, over-extending overshoots
   the edge and the GPU trims it to exactly `±1` — the very pixels the solve would have produced.
   The cap is the largest extension that keeps the outer corner **inside the depth window** (so it
   never z-fights at the far plane, Foundations §9): `λ_far` with
   `cz(λ_far) = NEAR_PLANE + VIEW_DISTANCE` (finite when `dot(D̂,f̂cam) > 0`), and an **absolute cap**
   for `dot ≈ 0` (a straight: `cz` is constant in λ, so cap at the lateral extent that fills the far
   row, `cx ≈ cz/CAMERA_DEPTH ≈ 600 m`). So `λ_cap = min(λ_far, λ_abs)`, and the emit is
   `λ_out = min(λ_near, λ_cap)` per corner row — still a 4-corner quad (a trapezoid in
   `(s, λ)`).

> **Two inherent sky gaps on sharp bends — RESOLVED by F3's horizon backstop (2026-06-14).** Lateral
> extension runs out of valid ground in two places that *neither* the cap nor the deleted exact solve
> can fill — the geometry is genuinely absent, not mis-clipped: **(i)** **inside** a sharp bend at the
> near rows, `λ_near < 0` drops the field to zero width (the inward ground is behind the camera);
> **(ii)** at the far rows the apron's outer edge **folds** (its lateral vanishing point falls *inside*
> the screen), so a vertical screen column crosses the field in *disjoint* pieces — thin sky slivers
> between them. The field provably **cannot** close these: the opening rows are depth-cap-bound, and
> extending past the cap reinstates the horizon z-fight. **The fix is a background backstop, not a
> field change** (F3 step 7b): the renderer fills ground below the per-frame horizon and sky above, so
> every gap — all of them below the horizon — reads as ground. Trigger was the deployed route at
> player `s ≈ 649` (a climbing bend); a grid coverage test confirmed all 29 sliver pixels sit below
> the backstop's horizon line (`ndc_y ≈ 0.0244`). *(Supersedes the former "v1 accepts; near-band-floor
> Open Question" disposition.)*

### 4. The textured record + pass — the field's first interpolated varying

The colour field was perspective-*trivial* (flat per quad — no varying to mis-interpolate). A
**texture** introduces the field's first interpolated UV, and under this engine's `w = 1` trick
**every varying interpolates affinely in screen space, not perspective-correctly** — the exact
hazard the dash hit (`feedback_dash_stripe_projection`, `merge-straight-quads.md`). A raw
`v = s/TILE_M` interpolated affinely would **not foreshorten**: tiles would space evenly down the
screen instead of compressing toward the horizon, worst across a **merged straight quad** (one
field quad can span 100 m of `s`, §2). Tiger already rejected that warp for the dash — the field
reuses the dash's fix *verbatim*.

*The fix (mirror `webgl.ts:88-90`).* For a quantity `f` affine in eye space, both `f/cz` and `1/cz`
are affine in screen space, so interpolate both linearly (which `w = 1` does) and divide. The field
already carries `scale = CAMERA_DEPTH/cz ∝ 1/cz` (its depth channel) — so carry `u·scale` and
`v·scale` (∝ `u/cz`, `v/cz`) and divide in the fragment:

```glsl
// FRAGMENT (field pass) — recover perspective-correct UV, then tile.
precision mediump float;
uniform sampler2D u_field;
varying float v_uScaled;  // (lateral / FIELD_TILE_M) · scale        — affine under w=1
varying float v_vScaled;  // ((s − tile_anchor)/FIELD_TILE_M) · scale — affine under w=1
varying float v_scale;    // CAMERA_DEPTH / cz                       — affine under w=1
void main() {
    vec2 uv = vec2(v_uScaled, v_vScaled) / v_scale;  // ÷ scale ⇒ perspective-correct (u, v)
    gl_FragColor = texture2D(u_field, uv);           // gl.REPEAT tiles it; opaque RGB, α = 1
}
```

**Record: `[ndc_x, ndc_y, scale, uScaled, vScaled]` — `FIELD_FLOATS_PER_VERTEX = 5`**, one *fewer*
than the colour field's 6: `scale` is shared (depth source **and** the `÷` divisor), so three colour
floats give way to two scaled-UV floats. Vertex shader = the road's pass-through + `depthNdc(a_scale)`,
`w = 1`, forwarding the three varyings. **Zero branches, zero `discard`**, opaque. Own buffer, own
tiny GLSL program, one extra `drawArrays` after the road (Foundations §10).

*World-tiled UV — a pure fn of the corner (road frame, OQ-C resolved).* `u = lateral / FIELD_TILE_M`
(lateral = signed road-right distance from the centreline, so the two sides tile continuously),
`v = (surface_s − tile_anchor) / FIELD_TILE_M` — **the longitudinal ruler is `surface_length`** (the
slant, exactly the dash's Scope-A ruler; arc-length would squish tiles on a climb — flag F2).
`FIELD_TILE_M = 8.0` (a new `consts.rs` knob, ≈ 8 m/tile; **square tiles** — one knob both axes) sets
texel density. Because UV is
computed per corner from that corner's `(s, lateral)`, it is **continuous across strips by
construction** and `cargo test`-able: assert `vScaled / scale` recovers `v` at corners of *differing*
depth (the dash's FACT-A discipline — the proof that the divide, not affine luck, foreshortens it).

*The tile anchor — why it is REQUIRED (mirror `dash_anchor`, `consts.rs:23-25`).* `s` reaches
~27 000 m on the deployed track. `vScaled = (s/FIELD_TILE_M)·scale` at an inner road-edge corner
(`scale` up to ~2 680 on a sharp bend) would be ~9 × 10⁶ — far past `mediump`'s ~65 504 ceiling, so the
tiling shatters. `tile_anchor = ⌊player.surface_length / FIELD_TILE_M⌋ · FIELD_TILE_M` (exactly `dash_anchor`'s input) keeps `(surface_s − tile_anchor)`
inside the view window (~160 m) so `vScaled` stays small; and because it is a **whole number of
tiles**, subtracting it shifts `v` by an integer ⇒ `REPEAT`'s wrap phase is unchanged ⇒ the grass
stays **world-anchored** (does not slide as the player drives). Lateral `u` needs no anchor (bounded
geometry). Precision rides the dash's proven `mediump`; the lateral product is a spike-verify backstop
(F2/F3 gates).

*Texture setup (renderer).* POT image, `gl.REPEAT` wrap, `gl.NEAREST` **mag** + `gl.LINEAR_MIPMAP_LINEAR`
**min** + `gl.generateMipmap` (retro-crisp up close, mip-smoothed far — OQ-B, 2026-06-12).
**`REPEAT` requires POT** — an NPOT texture samples solid **black, no error** (contract §4); the 1254²
source (`flat-road-texture.png`, NPOT) is build-resized to a small POT tile (256²–512² — it tiles, so
it shrinks freely, a VRAM + network win over the 1.7 MB original). One bind, one draw for the whole
field. (Contrast with the billboards: a sprite quad's corners sit at ~equal `cz`, so *their* atlas
UVs interpolate correctly without the divide — `roadside-objects.md` §4. Don't skip the recovery
here; don't import it there.)

### 5. Input API — the construction-config sketch

The **normative spec** — the `EngineConfig`/`FieldSpan` schema, the error model (structural serde +
domain E1–E4), the texture obligation, the reference `page.tsx` call site — is the dedicated
OpenAPI-style contract **`.claude/contracts/engine-scenery-field.v1.md`** (this RFC is its lifecycle
home; binds at T3). The RFC only sketches the shape — **one config object at construction**:

```js
const engine = new wasm.Engine({                  // throws JsError on a bad config (serde + E1–E4)
  polyline:  atob(POLYLINE), elevation: atob(ELEVATION),
  fields: [{ start: 0, end: null,                 // null = whole track (resolved after decode)
             side: wasm.Side.Both, textureId: 0 }],
});                                                // no colour — the surface is the bound texture (§4)
```

The field needs **neither** asset records **nor** the billboard atlas (those are
`roadside-objects.md` §3); it needs the client to **register + bind each POT ground texture by
`texture_id`** (contract §7 carries the reference snippet).

### 6. Cost — per frame and resident

**Per frame (honest bound).** `2·(321 + B)` field quads, where 321 = the road's strip bound
(`⌈VIEW_DISTANCE/SEGMENT_LENGTH⌉ + 1 = ⌈160/0.5⌉ + 1`) and **`B` = span boundaries inside the view
window** (each boundary cuts one strip per side — `B` is set by the *config* spans, which is why
the contract sizes the store from the construction-time fields — built complete, no first-frame
close; the impl bound is **track-derived** `max_window_quads + 2·spans`, not the uniform 321 below,
which under-sizes dense tracks — Appendix A). At `B = 1`:
2·322 = 644 quads ≈ 3 864 verts × **5 floats** × 4 B ≈ **77 KB/frame** (the textured stride is one
float *lighter* than the colour field's 6 — §4 "Record"); 100 abutting 1.6 m spans would roughly
double it — the bound is declaration-dependent, not fixed. Upload rides the landed zero-copy seam
(both layers: pre-allocated store + `bufferSubData`, AND a reused-buffer `Float32Array::view`
mirroring `fill_and_view`, `lib.rs:213` / `webgl.ts:273` — zero per-frame GPU realloc, zero
steady-state allocation). Fragment cost = plain opaque coverage with working early-z **plus one
cache-friendly tiled texture fetch** — the cheapest fill case in the scenery family (no `discard`,
early-z intact — contrast `roadside-objects.md` §6; a distant-minification shimmer is the one new
fill concern — Open Questions).

**Resident (VRAM).**

| Store | Size | Notes |
|---|---|---|
| **Field ground texture (512² POT, mipmapped — OQ-B)** | **768 KiB base + ⅓ mips = 1.0 MiB** (RGB8; ~1.33 MiB if the driver pads RGB→RGBA8) | one shared **opaque** tile; the real `grass-texture.webp` is 512², 43.5 KB on the wire — VRAM is decode-size, format-independent (research C6) |
| Field verts (per-frame window) | transient, ~77 KB upload | rides the zero-copy pre-allocated store — not a second resident copy beyond the GL store |
| Depth buffer | **0 extra** | engine default since D2 (`getContext("webgl")` allocates one; the field only *writes* it) |

### 7. Determinism + tests

Field emit is a pure function of `(samples, spans, position)` (Core Principle 13), exposed as a
`&self` seam like `vertex_buffer` — the λ-clip (near-clip + cap), span cuts, overlap validation,
watertight-inner-edge property, and the UV recovery are all `cargo test`-able with no GL context
(the gates in F1–F3 below).

**v1 ships a tiling ground texture.** One grass texture, tiled world-anchored + perspective-correct.
Per-span *texture selection* and a per-span *tint multiply* are reserved (contract §9).
Banding/row striping is **largely superseded** — the tile carries arbitrary ground detail a flat
colour never could; a future tint-band would ride the reserved tint and, like the dash, must stay
in-shader (`mod(s, period)`) to survive a merged straight — Open Questions.

---

## Implementation Plan — K = 3 phases

Prereqs: **hills `approved`** + **`zero-copy-vertex-upload` `approved`** (the board owns scheduling).
Its own dedicated session.

### F1 — Construction-config constructor (the input API)
1. Move construction into `#[wasm_bindgen(constructor)] pub fn new(config: JsValue) -> Result<Engine,
   JsError>`: deserialize the serde `EngineConfig { polyline, elevation, fields }`
   (`serde_wasm_bindgen` — the **JS-only** boundary) → delegate to a **Rust-native core builder**
   `from_parts(encoded, elevation, fields)` (plain impl — the dep-free `cargo test` seam). **Retire**
   the `from_polyline` static; **demote** `Engine::new()` (MOCK demo) to a Rust-only `Engine::demo()`
   helper. Resolve each field's `end: null` → `track_length()`; validate fields **E1–E4** (table
   order, atomic — no E5); store sorted `FieldSpan`s (incl. `texture_id`); size road `vbuf` +
   `field_vbuf` at construction. **Add `serde` + `serde-wasm-bindgen`** (config boundary only). Update
   tests (`Engine::new()`→`demo()`, `from_polyline`→`from_parts`) + `page.tsx` (`new wasm.Engine({…})`).
2. **Test gate (objective):** `cargo test` — every domain error **E1/E2/E4** fires
   (range / end>track / same-side overlap) in table order; a **structural** error (missing
   `polyline`) throws; a bad polyline throws (**no engine**); `end: null` resolves to the table's
   closing endpoint; a rejected config yields **no engine** (atomic); **zero fields ⇒ road bytes
   byte-identical** to `demo()`/today.
3. **Comprehension gate:** one unpredictable ≤3-line question, e.g. *"The constructor takes a
   `JsValue` config but the `cargo test` suites call `from_parts` directly — why can't the tests go
   through the `#[wasm_bindgen(constructor)]`, and which dependency does that split keep out of the
   test path?"*

### F2 — Field emit (geometry + the UV record)
4. Per §2–§4: per window strip × side × overlapping span, emit a ground trapezoid — inner edge =
   `TrackPoint::edge(±1)` (watertight at shared strip rows), outer edge λ-clipped
   (`λ_out = min(λ_near, λ_cap)` — §3 near-clip + depth-window cap incl. the `λ_near < 0`
   inside-bend row-drop; **no screen-edge crossing solve**), corners through `Camera::project`,
   record **`[ndc_x, ndc_y, scale, uScaled, vScaled]`** — the perspective-correct UV
   (`uScaled = (lateral/FIELD_TILE_M)·scale`, `vScaled = ((s − tile_anchor)/FIELD_TILE_M)·scale`,
   §4); span-boundary cuts via `sample()`. New const `FIELD_TILE_M`; `tile_anchor` from the player
   `s` per frame (whole-tile floor, mirroring `dash_anchor`). Engine delta: expose `Camera::right()`
   `pub(crate)` (+ update its stale "only caller" comment, `camera.rs:50`).
5. **Test gate (objective):** emit is deterministic (byte-stable across runs); the inner field
   corners at shared strip rows equal the road edge corners' `(ndc_x, ndc_y, scale)` floats exactly;
   **the UV is perspective-correct — and the test must exercise INTERPOLATION, not a corner
   tautology.** At a corner `vScaled/scale = v` holds *by construction* (multiply-then-divide),
   foreshortening or not — so the gate **interpolates** `(uScaled, vScaled, scale)` linearly at an
   *intermediate* screen row (the affine NDC-y average of two differing-depth corners of a
   *merged-straight* field quad — mimicking the `w = 1` rasterizer), divides to recover `(u, v)`,
   and asserts it **equals the analytic perspective-correct UV** at that world point **and differs
   from the naive affine-`v` average** (the worked check: `v = 2.458`, not the affine `4.125` warp).
   On the `κ = −0.02` demo bend with `width ≥ 64 m` every emitted **outer** corner stays in the
   depth window (`NEAR_PLANE ≤ cz ≤ NEAR_PLANE + VIEW_DISTANCE`) and no λ is negative (the
   `λ_near < 0` inside-bend row-drop fires); on a straight the auto-width outer corner reaches
   `|ndc_x| ≥ 1` at both near and far rows (the screen fills before GPU clip).
6. **Comprehension gate:** e.g. *"Why is the near-plane clip a 1-D linear solve in λ, and on which
   bend side does its degenerate branch fire?"*

### F3 — Texture + render pass (the texture-path pioneer)
7. Second GLSL program (vertex pass-through + `depthNdc(a_scale)`, `w = 1`; fragment =
   `texture2D(u_field, vec2(v_uScaled, v_vScaled)/v_scale)`, one `sampler2D`). Renderer loads the
   **POT** grass tile (build-resized from `flat-road-texture.png`) via the H1 pipeline
   (`createImageBitmap` → `texImage2D`, `REPEAT` + `NEAREST` — contract §7's snippet) and binds it
   before the field draw. Upload via the landed zero-copy seam (pre-allocated store sized by
   `max_field_draw_bytes()` + per-frame `bufferSubData` over a reused-buffer view, mirroring
   `fill_and_view`); one extra draw after the road. `page.tsx` declares the reference whole-track
   span (contract §7). Measure the research plan's legs (decode / `texImage2D` / first-draw `ms`).
7b. **Horizon ground/sky backstop (folded into F3 scope, 2026-06-14 — resolves §3's two sky gaps).**
   The apron is depth-capped and *folds* on the inside of a sharp bend, leaving thin sky slivers it
   provably cannot close (§3). Add `Engine::horizon_ndc_y()` — the highest projected `ndc_y` of the
   road ribbon (centre + both edges) over the visible window (per-frame: the far end on a climb, the
   crest on a crest). The renderer frames the scene in two coats: **clear the whole canvas to the
   ground colour** (the grass-tile mean) + reset depth, draw road + field, then **overpaint sky above
   the horizon row** (a colour-only scissored clear, covering the inside-bend overshoot). By
   construction: ground below the horizon (every sliver → grass), sky above. No new GLSL — one engine
   call + two `gl.clear`s.
8. **Test gate (objective):** `bun test` GL-spy — one texture bind + one extra `drawArrays`, store
   allocated once at `max_field_draw_bytes()`. Visual: the grass tiles **world-anchored +
   foreshortened** (does not slide as you drive, compresses toward the horizon), both sides, rides
   a crest, is depth-occluded behind it, no crack at the road edge; the texture is **not black**
   (the `REPEAT`-needs-POT check); **no sky slivers on the inside of a sharp bend + a clean horizon
   line** (the backstop, 7b); road pixels byte-identical with zero spans.
9. **Comprehension gate:** e.g. *"The field stores `vScaled = v·scale`, not `v`, and the fragment
   divides by `v_scale`. Under `w = 1`, why does that divide foreshorten the tiling when passing
   raw `v` would not — and which shipped engine feature is it lifted from?"*

---

## Requirements

### Functional
- [ ] A *field* — **textured ground (a tiling grass texture)**, **zero vertical objects** — renders
      alongside the road per the contract (`.claude/contracts/engine-scenery-field.v1.md`): per-span
      side/width (incl. `Infinity` auto-width), watertight at the road edge, depth-occluded behind
      crests.
- [ ] The ground texture is **JS-owned** (fetch → `createImageBitmap` → `texImage2D`; WASM never
      sees pixels) and **tiles world-anchored + perspective-correct** (the `÷ scale` recovery).
- [ ] Every contract-§5 error — **structural** (serde: missing/mistyped config key) + **domain**
      (E1–E4) — throws at `new Engine(...)`; construction is atomic (no engine on any error).
- [ ] **Zero spans ⇒ road bytes byte-identical** (contract guarantee 6.1).

### Non-functional
- [ ] **No new JS/npm libraries.** **Rust deps: `serde` + `serde-wasm-bindgen` added for the
      construction-config boundary ONLY** (Tiger, 2026-06-12 — a cold, one-time parse at `new()`; the
      per-frame upload + texture paths stay raw, the engine core `from_parts` is dep-free; contract
      §6.6). Otherwise raw WebGL + raw WASM (Core Principle 1).
- [ ] No **per-frame** allocation beyond the reused field window (the zero-copy seam — pre-allocated
      store, `bufferSubData`, reused-buffer view).
- [ ] Field vertex `(x, z, y)` are **absolute world-space** before projection
      (`feedback_vertex_z_absolute.md`).
- [ ] The road's render path is **untouched** (purely additive second program/buffer/draw).
- [ ] One texture bind / one extra draw call for the whole field (Foundations §10).
- [ ] `cargo test` stays green; the λ-clip solves, span cuts, watertight edge, and the UV recovery
      are tested behind a pure-fn seam (Principle 1 / §8 of PRINCIPLES.md).

---

## Non-goals

- **Vertical objects — trees, houses, billboards, scatter** — the other half of the 2026-06-11
  split: `roadside-objects.md`. The field neither designs nor builds them; it is their future
  ground occluder (Decision 5).
- **True terrain** — the flat-shoulder proxy stands in for off-road ground; the engine renders no
  heightfield (Open Questions).
- **Banding / row striping** — largely superseded by the texture (§7); a tint-band is a reserved
  contract extension.
- **Per-span tint multiply** — reserved (contract §9). *(Per-span texture **selection** shipped in
  v1 as `texture_id` — OQ-G resolved 2026-06-12; no longer a non-goal.)*
- **Post-construction span mutation** — the engine is **immutable after `new`** (no declaring window
  — construction-time model, Decision 2); a v2 setter would lift it (reserved, contract §9).
- **Anisotropic filtering** — v1 ships `NEAREST` mag + trilinear mips (OQ-B resolved); a grazing
  ground plane can still over-blur in the far distance (trilinear picks the mip by the longest
  pixel-footprint axis), whose fix is the `EXT_texture_filter_anisotropic` extension — a reserved F3
  follow-up if the horizon reads too soft, not a v1 goal.

---

## Open Questions

- ~~**ST-F's lifecycle home.**~~ **RESOLVED — the 2026-06-11 split.** The field is this RFC (the
  renamed original file, own board row, K = 3); the billboards are `roadside-objects.md`. Option (a)
  of the old fork, exactly as recommended (`feedback_split_coupled_rfc_dissolves_blocker`; the
  `slope-ramp`-vs-`hills` precedent). The contract's binding clause now names this RFC.
- ~~**Off-road / shoulder elevation (field half).**~~ ✅ **RESOLVED — flat-shoulder proxy (Tiger,
  2026-06-12).** The field paints ground at `y = sample(s).center.y` (road-crown height). A per-span
  ground-offset was **rejected for v1**: it's the first step toward a *roadside-elevation channel the
  engine doesn't have* — there is no "true ground" to be wrong against (the proxy *is* the engine's
  entire off-road elevation knowledge) — and it defers free (reserved §9). **Zero code** — it's
  already the baseline (`outer.y = row.center.y`); the deployed route is gentle enough that
  flat-and-level reads correctly. (The objects' half lives in `roadside-objects.md`.)
- ~~**Input encoding.**~~ ✅ **RESOLVED — serde config object (Tiger, 2026-06-12).** *Not* positional:
  the field declarations are the `fields[]` member of the **`EngineConfig` object** passed to
  `new Engine(config)` (camelCase keys, typed both sides via `serde` + a hand-authored TS interface —
  the same object literal a `serde-wasm-bindgen` struct reads). This **lifts the no-serde constraint**
  for the construction boundary — justified because it is a **cold, one-time parse** (the per-frame +
  texture paths stay raw; §Constraints). Folded into the **construction-time model** (Decision 2 / F1
  / contract §3.2–§5). Supersedes the old "4 positional scalars vs struct" axis entirely.
- **Field banding / row striping — largely SUPERSEDED by the texture.** A tiling texture carries
  arbitrary ground detail a per-strip flat colour never could, so the banding motivation mostly
  evaporates. A residual *colour* band atop the texture would ride the reserved per-span tint (contract
  §9) and, like the dash, must be **in-shader** (`mod(s, period)` via the `vScaled` channel already
  present) to survive a merged straight (`feedback_merge_in_data_not_renderer`) — deferred.
- ~~**Field texture-reference model.**~~ ✅ **RESOLVED — multiple textures (Tiger, 2026-06-12).**
  Per-span **`texture_id`** (grass / dirt / paddy), an opaque index into a JS renderer **registry**
  (`id → POT REPEAT tile`); the emit **buckets** spans by id, the renderer loops **one bind + one
  draw per in-view ground texture** (WebGL 1 can't `REPEAT` an atlas sub-rect — Foundations §12; a
  WebGL-2 array texture is the one-draw alternative, **rejected** as a whole-engine context upgrade
  for a handful of types). Single-texture = the **`N = 1`** case (one bind, one draw). texture_id
  rides the config (F1), buckets in emit (F2), loops in render (F3) — **built into K = 3**, no extra
  phase; order-free (opaque + depth-tested). Contract §3.2/§4/§9 (no longer reserved).
- ~~**Field minification — `NEAREST`-no-mips vs `LINEAR`+mips.**~~ ✅ **RESOLVED — Option B (Tiger,
  2026-06-12): `NEAREST` mag + `LINEAR_MIPMAP_LINEAR` min + `generateMipmap`.** Crisp retro look up
  close, mip-filtered far — kills the shimmer a tiled high-frequency ground aliases into at the
  horizon. The +⅓ VRAM is **~256 KiB** on the confirmed 512² tile (`grass-texture.webp`, 43.5 KB on
  the wire) — negligible (Tiger: "just nothing"). Low-hazard because the field is **opaque** (none of
  the atlas bundle's premultiply / fringe / alpha-coverage reasons to reject mips apply), and
  `generateMipmap` is legal by construction (the tile is already POT for `REPEAT`). Per Foundations
  §16 mips are also a *perf* win (texel:pixel + texture-cache locality). Folded into Decision 3 / §4 /
  §6 / Non-goals + contract §4/§7. *Residual far-distance softening on the grazing ground plane (mips
  pick the level by the longest pixel-footprint axis → over-blur the short axis) is the reserved
  anisotropic-filtering F3 follow-up — see Non-goals.*
- ~~**UV space + tile size.**~~ ✅ **RESOLVED — road frame · `surface_length` · `FIELD_TILE_M = 8`
  (Tiger, 2026-06-12).** Tile in the **road frame** `(surface_s, lateral)` — both coords are already
  per-corner, and crucially it needs **one anchor, not two**: `lateral` is bounded (no anchor), only
  the longitudinal `surface_length` grows (anchored *exactly* by the existing `dash_anchor`). World-XZ
  was **rejected** — it needs a **new 2-D anchor** (worldX/Z carry the absolute ~10⁴ m position, which
  overflows `mediump` even at close corners) and the grass appears to **rotate** against a curving
  road. The `v` ruler is **`surface_length`** (slant) so tiles stay square on hills — arc-length would
  squish them (flag F2). **`FIELD_TILE_M = 8 m`, square tiles**, tuned by eye in the F3 spike. Folded
  into §4.
- ~~**Auto-width default.**~~ ✅ **RESOLVED — `Infinity` (Tiger, 2026-06-12).** The full-ground
  "alongside the screen" look, no per-track width to hand-tune; cost stays bounded by the depth-window
  cap (§3.2 `λ_cap`). The engine doesn't actually fork on this — the `λ_near`/`λ_cap` machinery ships
  for *any* width (the inside-bend wrap fires at finite 64 m too; diff-plan §3 note 1) — only the
  reference client's literal changes, and contract §7 already uses `Infinity`.
- ~~**Contract home.**~~ ✅ **RESOLVED — `.claude/contracts/` blessed (Tiger, 2026-06-12).** The
  new-joiner directory stays (first file: the field contract); siblings `research/` · `reviews/` ·
  `tasks/` set the precedent. No file move, no citing-doc repoint.

---

## Constraints

- **Raw WASM + raw WebGL, zero libraries** (Core Principle 1; `feedback_architecture_performance_goal.md`).
  No Three.js; no new `serde` Rust deps.
- **Geometry is produced in Rust → WASM; JS only uploads / binds / draws** (Foundations Orientation,
  §6). The ground-texture *image* is the one exception JS owns end-to-end — WASM never sees pixels —
  but spans, λ-clip geometry, and field vertices are all WASM.
- **The field texture MUST be POT.** The field *tiles*, so it needs `gl.REPEAT`, which **WebGL 1
  forbids on NPOT** (Foundations §12 — the ES 2.0 NPOT rule: legal only with `CLAMP_TO_EDGE` +
  non-mipmapped, so `REPEAT` forces POT) — an NPOT field texture samples solid **black, no error**
  (contract §4). The 1254² source is build-resized to a small POT tile.
- **Deterministic by construction** (Core Principle 13). Field emit is a pure function of
  `(samples, spans, position)` — no time, no iteration-order dependence; regression-testable.
- **Vertex `x,y,z` absolute world-space** before projection (`feedback_vertex_z_absolute.md`).
- **No `if/else` *color* branch in GLSL** (`feedback_shader_branching.md`). The field pass is
  branchless outright — zero branches, zero `discard` (§4).
- **A correctness claim is a hypothesis until reproduced** (`feedback_verify_review_finding_before_fixing.md`).
  The `w=1`-keeps-depth-and-affine-varyings claim was since **verified in production** by
  `depth-test` (`da340ad`: depth on + stripe intact; Foundations §9). The obligation transfers to
  this RFC's own new claims — the λ-clip linear solves, the watertight inner edge, **the
  perspective-correct UV (`vScaled/scale` foreshortens — the divide, not affine luck)** — which the
  F2/F3 gates reproduce numerically before reliance.
- **ASCII for spatial explanations; derive before code** (`feedback_ascii_visualization.md`,
  `feedback_line_by_line_understanding.md`).
- **Backward compatibility.** No field spans ⇒ no field — the road renders byte-for-byte as today
  (contract guarantee 6.1).
- **Re-read after Tiger edits.** Confirm `consts.rs` / `webgl.ts` / `lib.rs` and the landed `hills`
  state at implementation start.

---

## References

| Topic | File / URL |
|-------|-----------|
| **The field input contract — the OpenAPI-style client reference (this RFC = its lifecycle home)** | `.claude/contracts/engine-scenery-field.v1.md` |
| **The objects — split sibling (consumes this field as ground occluder + texture-path pioneer)** | `.claude/tasks/roadside-objects.md` |
| Upload seam this RFC adopts (lands first — Tiger 2026-06-10) | `.claude/tasks/zero-copy-vertex-upload.md` |
| Depth-test conversion (D2) — the shipped engine default | `.claude/tasks/depth-test.md`; `da340ad` |
| Road-relative `(s, lateral)` model — the field's frame | `ENGINE_FOUNDATIONS.md` §4; `packages/wasm-engine/src/track.rs` (`edge`) |
| Real-3D projection (`Camera::project`), M/V/P chain | `ENGINE_FOUNDATIONS.md` §1–§2; `packages/wasm-engine/src/camera.rs` |
| Quad-strip mesh, non-indexed `drawArrays`, 6 verts/quad | `ENGINE_FOUNDATIONS.md` §5; `packages/wasm-engine/src/lib.rs` (`vertex_buffer`) |
| WASM-emits / JS-uploads seam | `ENGINE_FOUNDATIONS.md` §6 |
| GLSL ES 1.00 limits, branchless shader, `sampler2D` | `ENGINE_FOUNDATIONS.md` §7; `memory/feedback_shader_branching.md` |
| Depth hook: `a_scale`, `w=1`, the depth window | `ENGINE_FOUNDATIONS.md` §9; `packages/wasm-engine/src/consts.rs:75-77` (`depth_ndc`) |
| Rasterization / batching — one bind, one draw | `ENGINE_FOUNDATIONS.md` §10 |
| Optimization method (ms-not-FPS profile gate) · GPU early-z · mipmap-as-perf | `ENGINE_FOUNDATIONS.md` §14, §16 |
| **Texturing — Foundations §12** (the `texture` sector; NPOT/`REPEAT` rule, minification) | `ENGINE_FOUNDATIONS.md` §12 — the page-cited book layer lives there |
| **Texture delivery pipeline — the H1 JS-only contract** (raw asset → `texImage2D`; `createImageBitmap` options; build-time re-encode; measurement plan) | `.claude/research/texture-delivery-pipeline-20260611.md`; source asset `.claude/resources/flat-road-texture.png` |
| Hills — elevation provider (the graded `center.y` this paints on) | `.claude/tasks/hills.md` |
| **Perspective-correct UV under `w=1`** — the dash's `f·scale ÷ scale` recovery the tiling reuses (§4) | `.claude/tasks/merge-straight-quads.md` §"interpolate `(s/cz, 1/cz)`, divide"; `packages/engine-binding/src/webgl.ts:88-90` (the dash); `packages/wasm-engine/src/consts.rs:23-25` (the world-anchor) |
| `w=1` / affine varyings (why the stripe fix survives a manual `z`) | `memory/feedback_dash_stripe_projection.md`, `memory/feedback_quad_diagonal_artifact.md` |
| Merge-safe span cuts (cut in the data producer, not the renderer) | `memory/feedback_merge_in_data_not_renderer.md` |
| The split that produced this RFC (blocker-set dissolve) | `memory/feedback_split_coupled_rfc_dissolves_blocker.md` |
| Proof-not-screenshot discipline for the UV/λ claims | `memory/feedback_verify_review_finding_before_fixing.md` |
| Vertex position absolute world-space | `memory/feedback_vertex_z_absolute.md` |
| Deterministic-by-construction | `memory/project_*` (Core Principle 13; `PRINCIPLES.md §11`) |
