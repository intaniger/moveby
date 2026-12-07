# Task: Light sources — `light()` objects, beams, glows, and an ambient colour for dusk and night

<!-- Scheduling state (status · priority · phase · deps · writes): the board, .claude/tasks/_library-extraction.md. This doc is prose only. -->

## Status — latest (2026-12-07)

**State.** `implemented`. Tiger's executive order of 2026-12-07 was the T3 and the T4, with a standing T5 deferral. All five phases passed their test gates. The comprehension questions D94–D98 are owed. Nothing is committed. T8 is Tiger's to ask for.

**The final gate.**

- The root `bun run test` is green: 876 Rust (292 × 3) and 365 bun. `test:wasm`: 80. Clippy: 0 in the three flavors. `check-types` is green.
- `cargo test --test light_test`: 22 of 22 (6 ambient, 7 lamp, 5 beam, 4 glow).
- The four goldens equal the base. No bless.
- The `.d.ts` of `dist/` and `dist-core/` gained `fill_lights()`, `lights_ptr()`, `light_count()`, `max_glow_draw_bytes()`, `fill_glow_and_view()`, `Rows.lighting()` and `Rows.light(beam)`. The tooling `.d.ts` is identical to the base.
- The smoke prints `lit: ok`. Its page lists every layer, so every lit program compiles and links in Chrome. Its pixels match a TypeScript mirror of `lightAt` within 2 of 255: the road in the middle of a 400 m straight, the ground, a card, a label, and a beam's middle, fading edge and outside. The glow adds its colour, and the road hides a buried one. One mutation (a glow with no depth) turned it red.

**Measured.**

| | base | now |
|---|---:|---:|
| ship core `.wasm` | 144 065 B | 151 039 B with asset-image merged (+4.8 %) |
| `index.js` | 95 628 B | 117 642 B |
| `index.js`, gzip | 25 957 B | 31 415 B |

The pack test allows 151 692 B for the `.wasm`. 653 B are left, with asset-image merged. With 8 lights the `paired` p99 is 1.193 ms, and the limit is 8.33 ms. The light loop costs 0.078 ms of GPU at p50. The table is in `.claude/research/light-cost-20261207.md`.

**Where the build differs from the plan.**

1. The light layer seats after `from_parts`, in a private `Engine::install_lighting`. `from_parts` keeps its signature, and its 25 call sites in `tests/` are unchanged. `EngineConfig` gained no field.
2. `Engine::layers()` reports the tag 6 for the light. 6 is no `SectionTag`: the track file has no section for it.
3. The test `lit-sources` pins the base shader files as SHA-256 hashes, not as files. A shallow clone cannot read commit `4c08bea`.
4. The glow quads keep the scene's order. The plan said far to near. They add their colour, so the order does not change the sum.
5. The engine also drops a light whose sphere is off the sides, the top or the bottom of the screen. A lamp beside another leg of a turning road would else take a slot.
6. An ordered insert sorts the lights. The library's sort added 11 KB to the `.wasm`.
7. A beam with `cone = 0` never enters the lit set. A beam with a cone under 0.0156 rad (0.9°) gets dimmer as it narrows, because `k` has a cap of 8192 for `mediump`.
8. New code `LIGHTING_CAPACITY`: a scene with more than 16 383 lights. One draw cannot index more halos.

---

## Summary

moveby draws every pixel at its full texture colour. A scene cannot have a night, a street lamp or a
headlight. This RFC adds light to the `.moveby` scene. A new object kind, `light()`, shines on the
road, the ground, the objects and the text. A light can be a lamp (all directions) or a beam (a
cone), and it can show a visible glow. Six new `out` fields set the ambient colour and the sky
colour, so a ride can go from day to night, and a starry night keeps its sky. The fragment shader
does the light maths, because a straight road is one quad and has no vertex near a lamp. The
accepted costs: more GPU work for each pixel of a lit scene, a limit on how many lights shine at
once (8 by default, a setting), no shadows, no surface angle, a headlight that is right only on a
straight road (the road words are a later row), and a lamp behind a near tree that still shows its
halo. A scene with no light compiles the same shaders and draws the same frames as today.

---

## Context

### What exists today

The engine is unlit, on purpose. `ENGINE_FOUNDATIONS.md` says it: "the lighting ones deliberately
unused: this engine is unlit". This RFC reverses that sentence. Each pass writes its own colour:

| Pass | The colour it writes |
|---|---|
| road | `u_asphalt`, with the divider colour over it (`road.frag.glsl`) |
| field | the ground texel (`field.frag.glsl`, `field-atlas.frag.glsl`) |
| scenery | the sprite texel (`scenery.frag.glsl`) |
| text | the label's `u_color` (`text.frag.glsl`) |
| backdrop, sky | the page's sky colour, the sky image, white clouds |

A scene can fake a night only with dark art. It cannot change the light during the ride.
`launch-night` shows the gap: its fireworks and its comet fly over a road that never changes colour.

### The owner's answers (2026-12-07)

| Question | Answer |
|---|---|
| Which pictures must it make? | All four: dusk and night · lamps and glows on the world · headlights and beams · the lamp itself glows |
| Where does a developer declare a light? | In the `.moveby` scene |
| What do the lights fall on? | Road, ground, objects and text |
| Which plan goes first, this one or `road-frame-values`? | This one: lights with `x, y, z` only; the road words on `light()` are a later row |
| What does the ambient colour do to the sky? | The sky has its own `sky_r, sky_g, sky_b`; an absent one follows its `ambient_*` |
| How does a glow mix with the cards? | Glows draw after the cards and before the text |

### Three facts that shape the design

**1. A straight road is one quad.** `integrate_track` gives a straight one sample, so the road draws
it as one quad (ENGINE_FOUNDATIONS §5). A lamp in the middle of a straight has no vertex near it:

```
 top view, one 200 m straight

   vertex ●───────────────────────────────────────────────● vertex
          │                      ☼ lamp                    │
   vertex ●───────────────────────────────────────────────● vertex
          0 m                  100 m                     200 m

   light per vertex:   all four corners are dark  →  the whole quad is dark
   light per fragment: each pixel measures its own distance to the lamp  →  a pool
```

**2. The fragment can recover its own position, in every pass.** All passes keep `w = 1`, so a plain
varying is wrong across a deep quad. The engine already has the fix: send `value · scale`, then
divide by `scale` in the fragment (the dash, the UVs). The same form gives the position in **camera
space**: metres right, up and ahead of the eye.

```
   the vertex shader has      ndc.x · aspect = scale · right
                              ndc.y          = scale · up
                              cameraDepth    = scale · ahead

   example: a point 3 m right, 2 m below the eye, 20 m ahead
     scale     = 0.267949 / 20            = 0.0133975
     varying   = (0.0401924, −0.0267949, 0.267949)
     ÷ scale   = (3, −2, 20)              ← the position, exact
```

Text has no world position in its buffer, because Rust projects it. It does have `ndc` and `scale`.
So text uses the same form, and no vertex buffer changes in any pass.

**3. The fragment stage has small guaranteed limits.** OpenGL ES 2.0 guarantees 16 uniform vectors in
a fragment shader, and only a constant index into a uniform array (ES 2.0 Programming Guide, pp.
220–221). It guarantees 8 varying vectors (p. 91). It does not guarantee `highp` in the fragment
stage (p. 221).

---

## Decision

**A scene declares its lights as objects, and its ambient colour as `out` fields. The page lists a
new layer, `lighting()`. The fragment shader of each world pass multiplies its colour by the light at
that pixel.**

```
// A street lamp: no aim, so it shines in all directions.
object lamp = light() {
    x = 4, y = 5, z = 50,
    radius = 12,
    color_r = 1, color_g = 0.8, color_b = 0.5,
    glow = 2
}

// A lighthouse: yaw, pitch and cone make it a beam.
object tower = light() {
    x = -30, y = 14, z = 160,
    radius = 80,
    color_r = 1, color_g = 1, color_b = 0.9,
    glow = 12,
    yaw = time, pitch = 0.1, cone = 0.2
}

// Dusk: the ambient colour follows the ride. The scene writes no sky colour,
// so the sky follows the ambient colour.
out field ambient_r = interpolate position: 0 .. 200 -> 1 .. 0.10
out field ambient_g = interpolate position: 0 .. 200 -> 1 .. 0.12
out field ambient_b = interpolate position: 0 .. 200 -> 1 .. 0.25

// A starry night keeps its sky: the sky colour stays 1, the road goes dark.
out field ambient_r = 0.10
out field ambient_g = 0.10
out field ambient_b = 0.15
out field sky_r = 1
out field sky_g = 1
out field sky_b = 1
```

```ts
createScene(canvas, track, [backdrop(), road(), field({ … }), scenery({ … }), lighting(), text({ … })]);
```

### The properties

| Property | Meaning | Rule |
|---|---|---|
| `x, y, z` | the place, in world metres | finite |
| `radius` | how far the light reaches, in metres | ≥ 0. `0` lights nothing |
| `color_r, color_g, color_b` | the colour, and the brightness | each 0 to 1, as `text` |
| `glow` | the radius of the visible halo, in metres | ≥ 0. `0` shows no halo |
| `yaw, pitch` | the aim of a beam, in radians (decision 115) | finite |
| `cone` | the angle from the aim to the edge of the beam, in radians | 0 to π |

- **The names decide lamp or beam.** A `light()` with none of `yaw, pitch, cone` is a lamp. A
  `light()` with all three is a beam. One or two of them is `SCENE_PROPERTY`. This is the rule of
  `road-frame-values`: the property names carry the meaning, with no new kind and no mode flag.
- **The aim turns as an image turns.** `yaw = 0` aims along `+Z`, and `yaw = +π/2` aims along `+X`.
  A positive `pitch` aims **down**, because a positive `pitch` tips an image's facing down
  (`emit_card`, `layers/scenery.rs`).
  `aim = (sin yaw · cos pitch, −sin pitch, cos yaw · cos pitch)`.
- **There is no brightness property.** A darker colour is a dimmer light. A flicker is the colour
  times a function of `time`. The cost: one light cannot add more than 1 to a colour channel.
- **`radius` and `glow` are independent.** `radius = 0, glow = 2` is a halo that lights nothing.
- **A glow needs a large number.** The camera is very wide (`CAMERA_DEPTH` = 0.268). On a canvas 720
  pixels high, a glow of 2 m at a distance of 20 m has a radius of 9.6 pixels. A glow of 0.6 m has 2.9.
- **`ambient_r, ambient_g, ambient_b`** are each 0 to 1. An absent one is 1. This is the rule of
  `camera_x`: an absent field leaves its default.
- **`sky_r, sky_g, sky_b`** are each 0 to 1. An absent one follows its `ambient_*` leaf: the gather
  feeds it, so the engine holds no default rule. A dusk writes no sky fields, because its sky follows
  the dusk. A starry night writes 1, 1, 1. Cost: three more optional names, and three more slots in
  the light slice.

### The light at one pixel

```
  light  = ambient + Σ color · reach² · edge²
  pixel  = surface colour × light                     (GL clamps the result at 1)

  reach  = max(0, 1 − (distance / radius)²)
  edge   = 1 for a lamp
         = clamp((cos θ − cos cone) / (cos(0.8 · cone) − cos cone), 0, 1) for a beam
  θ      = the angle between the aim and the direction from the light to the pixel
```

The lamp above, with `y = 5` and `radius = 12`:

| Ground point | distance² | reach² | asphalt 0.43, ambient 0.1, red channel |
|---|---|---|---|
| under the lamp | 25 | (1 − 25/144)² = 0.683 | 0.43 × 0.783 = 0.337 |
| the centreline, 4 m to the side | 41 | (1 − 41/144)² = 0.512 | 0.43 × 0.612 = 0.263 |
| the centreline, 10 m further | 141 | (1 − 141/144)² = 0.0004 | 0.43 × 0.100 = 0.043 |

`reach²` is RTR 4e Eq. 5.16 (p. 114). It reaches 0 at `radius` with no hard edge, and it has no
infinity at distance 0. `edge²` is the Frostbite form of RTR 4e Eq. 5.18 (p. 115). The inner 80 % of
the cone has full brightness.

### The other choices this plan makes

1. **`lighting()` is a listed layer.** Listed ⇔ declared, as for every layer. A scene with a light, an
   ambient field or a sky field and no `lighting()` is `LAYER_UNLISTED`. `lighting()` over a scene
   with none of them, or over an engine with no scene module, is `LAYER_MISSING`. Cost: one more word
   in the page.
2. **The limit is a setting: `lighting({ maxLights: 8 })`.** The shader compiles for
   `N = min(lights in the scene, maxLights, what the device holds)`. One light takes 3 uniform
   vectors. The binding reads `MAX_FRAGMENT_UNIFORM_VECTORS` and keeps 4 vectors for the pass itself.
   A device at the guaranteed 16 draws 4 lights. Cost: such a device shows fewer far lights than a
   better one. A refusal would lose instead, because a weak device is not the author's fault.
3. **The nearest lights win.** Rust drops each light whose sphere cannot touch the view. It sorts the
   rest by depth `cz`, and equal depths keep the scene's order. The shader takes the first `N`. Cost:
   with more than `N` lights in view, a far pool appears in one frame. A street lamp every 30 m puts 7
   in the default 200 m view, so 8 holds one row of them.
4. **Every glow draws.** A glow is a sprite, not a shader loop. `maxLights` does not limit it. Forty
   lamps show forty glows, and the nearest 8 light the ground.
5. **No surface angle (`n · l`).** RTR 4e gives the form with no angle as Eq. 5.5 (p. 107) and calls
   it one of the two usual structures (p. 109). The cards are flat. With `n · l`, a lamp beside a tree
   would leave the tree black, because the light is in the plane of the card. Cost: a lamp behind a
   sign lights its front.
6. **An object lights itself.** A `light()` at the place of the comet lights the comet's own sprite,
   because the distance is near 0. So no `emissive` property is needed. Cost: a bright object in a
   dark scene needs two objects, an `image` and a `light`.
7. **Lights do not reach the sky.** The sky takes its own colour: `sky_r, sky_g, sky_b` on the sky
   colour, the sky image and the clouds. An absent one follows its `ambient_*`, so a dusk needs no
   sky fields, and a starry night writes 1, 1, 1. Nothing changes a day image into a night image
   during the ride: a scene has one sky image.
8. **The plain ground colour gets no pool.** `backdrop({ ground })` is a clear, not geometry. The
   ambient colour dims it, but a lamp shows there only when the page lists `field()`.

---

## Architecture / Design

### The data flow

```
 scene.wasm out[] ──gather──► the value block
                              [camera 2][scenery …][text …][ambient 3][sky 3][light record 11 × L]
                                                            └── new, at the end ─────────────────┘
                                    │ commit_value_block: check_values
                                    ▼
            layers/light.rs (Rust)  reads Core only
              fill_lights:  world → camera space · drop · sort by cz
                            ambient·sky[6] · place+1/radius[4×L] · colour+k[4×L] · aim+m[4×L]
              emit_glow:    one quad per light with glow > 0
                                    │ views over WASM memory (the CameraViews form)
                                    ▼
            scene.ts        uniform4fv into each lit program
                            (u_ambient for the world passes, u_sky for the sky passes); the glow
                            quads draw after the scenery pass and before the text pass
                                    ▼
            *.frag.glsl     gl_FragColor.rgb *= lightAt(v_viewScaled / v_scale)
```

- The light slice is last in the block, so no existing offset moves.
- `k` and `m` hold the cone: `edge = clamp(cos θ · k + m, 0, 1)`. A lamp has `k = 0, m = 1`. One
  shader path serves both kinds, with no branch.
- A slot with no light holds zeros, and adds zero.
- A light with `radius = 0` never enters the lit set. Its `1 / radius` would be infinite, and the
  pixel at its place would be NaN. It can still show its glow.
- `values` and `staging` both start with an ambient of 1 and a sky of 1. Without this, a `draw()`
  before the first frame of the scene is black.
- The wire format does not change. The rows come from the scene module, through `Rows`.

### The lit shaders: one source, two compiles

Each world shader gets short `#ifdef LIGHTS` blocks, in the vertex file and in the fragment file. A
lit scene puts `#define LIGHTS N` in front of **both** sources, and `light.glsl` in front of the
fragment source. An unlit scene compiles the files as they are. The preprocessor removes the blocks,
so the compiled code is today's code. The binding looks up and sets the new uniforms only for a lit
scene, so an unlit scene makes today's GL calls.

```glsl
// light.glsl — in front of each lit fragment shader. LP is highp where the device has it, else mediump.
uniform LP vec4 u_ambient;
#if LIGHTS > 0
uniform LP vec4 u_lightPlace[LIGHTS];  // xyz: camera space (m), w: 1 / radius
uniform LP vec4 u_lightColor[LIGHTS];  // rgb, w: k
uniform LP vec4 u_lightAim[LIGHTS];    // xyz: unit aim in camera space, w: m
#endif

LP vec3 lightAt(LP vec3 view) {
  LP vec3 sum = u_ambient.rgb;
#if LIGHTS > 0
  for (int i = 0; i < LIGHTS; i++) {
    // In units of the radius. The clamp keeps a far pixel's square inside mediump; its reach is 0 anyway.
    LP vec3 d = clamp((view - u_lightPlace[i].xyz) * u_lightPlace[i].w, -2.0, 2.0);
    LP float dd = dot(d, d);
    LP float reach = max(1.0 - dd, 0.0);
    LP float cosine = dot(d, u_lightAim[i].xyz) * inversesqrt(max(dd, 1e-4));
    LP float edge = clamp(cosine * u_lightColor[i].w + u_lightAim[i].w, 0.0, 1.0);
    sum += u_lightColor[i].rgb * (reach * reach * edge * edge);
  }
#endif
  return sum;
}
```

- **The clamp is load-bearing on a `mediump` device.** `mediump` guarantees a range of 2¹⁴ = 16 384
  (GLSL ES 1.00 §4.5.2). A pixel 200 m away has a square of 40 000. After the clamp the largest
  square sum is 12.
- **Camera space keeps the numbers small.** A world position 3 km along a road loses metres in
  `mediump`. A position measured from the eye is at most the view distance ahead.
- **The new uniforms are in the fragment stage only.** A uniform in both stages with two precisions
  does not link, and no headless test sees it (`feedback_glsl_cross_stage_uniform_precision`). So
  the varying carries `cameraDepth`, and the fragment does not read `u_cameraDepth`.
- **The sky passes take `u_sky`, and not `light.glsl`.** `backdrop.frag.glsl` and `sky.frag.glsl`
  hold their own one-uniform `#ifdef LIGHTS` block: no light arrays, no `lightAt`, so the sky program
  spends none of the light uniform budget. The sky image and the clouds multiply by `u_sky.rgb`. The
  two clears are CPU-side: the binding multiplies the page's sky colour by the sky value and the
  page's ground colour by the ambient value, before each `clearColor`.
- **The budgets hold.** The road uses 8 attributes, the guaranteed floor, and adds none. Its varyings
  are 7 floats and one `vec3`. One more `vec3` gives 13 floats, at most 5 packed vectors of 8.

### The options for the light maths

| Option | Verdict |
|---|---|
| **Light in the fragment shader, one loop over N lights** | **Chosen.** Correct on one large quad, the same code in all passes, no vertex buffer change. Cost: GPU work for each pixel × N, and the limit N. |
| Light in the vertex shader | Lost. A straight is one quad (fact 1). It needs a finer road mesh, which undoes the merge of ENGINE_FOUNDATIONS §5. |
| One more draw of the world for each light, added on top | Lost. No limit on lights, but each light draws the road and the field again. The blended cards also need a correct order for each extra draw. |
| Light a whole card or label with one colour, computed in Rust | Lost. It is cheap for text (its per-label colour exists). But a wide sign near a lamp then has one flat brightness, and the road still needs the fragment form. That is two light models. |
| Only the ambient colour, and glow sprites in the atlas | Lost against the owner's answer. It needs no light maths, but nothing lights the road. |

### The options for the syntax

| Option | Verdict |
|---|---|
| **One kind, `light()`. The aim properties make it a beam** | **Chosen.** One word. A lamp writes no idle lines. Cost: two property lists for one kind. |
| `light()` with every property on every light | Lost. Each lamp writes `yaw = 0, pitch = 0, cone = 3.14159`. |
| Two kinds, `lamp()` and `beam()` | Lost. Two words for one thing, and a third word when a page talks about both. |

No option needs a language change. A kind is any call name with zero or more arguments
(`CallKind` in `moveby-lang.langium`).

### The glow

A glow is a round, soft sprite that faces the camera. The shader draws the shape, so it needs no
atlas. It adds its colour to the picture (`blendFunc(ONE, ONE)`). It tests depth and does not write
it, so a hill hides it. The ambient colour does not dim it. Rust drops it when its depth is under
`NEAR_PLANE` or past the view distance. Its brightness falls to 0 as its depth falls below its own
radius, so the camera passes a lamp with no white flash.

The cards do not write depth (`depthMask(false)`). So the depth test cannot order a glow against a
card. The glow pass draws after the cards and before the text: in `scene.ts`'s fixed draw order it
stands between the scenery pass and the text pass. The fault needs a card exactly between the
camera and the lamp. Cost: a lamp behind a near tree still shows its halo, and it can look as if it
stands in front of the tree.

### The headlight, and the road words

This plan ships lights with `x, y, z` only. A headlight rides with the camera. On a curved road the
scene does not know where the camera is in the world. It knows only `position`. On a straight road
from the origin it knows: the camera is at `(0, y, position)`. So an `x, y, z` headlight is right
there, and wrong on any curve. With the road words of `road-frame-values` a headlight is simple:

```
object headlight = light() {
    s = position, lateral = 0, elevation = 0.8,
    radius = 60,
    color_r = 1, color_g = 1, color_b = 0.9,
    glow = 0,
    heading = 0, pitch = 0.04, cone = 0.35
}
```

The road words on `light()` — `s, lateral, elevation` for the place, `heading` for the aim — were
this plan's Phase 5. The owner's answer moved them out: they are a later row, after
`road-frame-values`, and the headlight-on-a-curve requirement moved with them.

---

## Implementation Plan

Five phases. Before the first edit, record the base: test counts, golden digests, `.d.ts` hashes, and
the `.wasm` and `index.js` sizes.

Three gates hold in **every** phase, and the phase text does not repeat them:

- `bun run test` is green, and `cargo clippy` gives 0 warnings in the three flavors.
- `lib-baseline-gate` and both GL goldens (`scene-gl-calls`, `scene-gl-60-frames`) pass with **no
  bless**.
- The `.d.ts` diff of `dist/` and `dist-core/` holds the exports that the phase names, and nothing
  else.

No headless test compiles GLSL. So each shader phase also runs
`bun run packages/moveby/scripts/smoke.mts`. It draws the **packed** workspace build in a separate
Chrome. Phase 1 adds a third page to it, which reads pixels and prints `lit: ok`. (The site's `check`
cannot prove this plan: the site installs the npm version.)

### Phase 1 — the ambient colour: dusk

1. Engine: new `layers/light.rs` with the 6 slots (3 ambient, 3 sky), `value_len` and `check_values`.
   `Rows` gains `lighting()`. `Engine` gains `fill_lights()` and `lights_ptr()`. `CLAUDE.md` §10
   gains the `light` surface row.
2. `scene-module.ts`: the field check accepts the six `ambient_*` and `sky_*` names, in a list of
   their own. The gather sends them to the light slice at the end of the block, and feeds an absent
   `sky_*` from its `ambient_*` leaf. They do **not** join `CAMERA_FIELDS`: its length is
   `CAMERA_SLOTS`, and a longer list would move every record.
3. `scene.ts`: `lighting({ maxLights })`, its listed ⇔ declared check, and the code `LIGHTING_MAX`
   for a `maxLights` that is not a whole number above 0.
4. `light.glsl` with `LIGHTS 0`, and the `#ifdef` blocks in the five world fragment shaders.
   `backdrop.frag.glsl` and `sky.frag.glsl` get their own one-uniform `#ifdef LIGHTS` block, `u_sky`:
   the sky image and the clouds take the sky colour, and no light arrays are declared. The two
   clears are CPU-side: the sky clear takes the sky colour, the ground clear the ambient colour.
5. **Test gate:** `cargo test --test light_test ambient` (the default is 1 before the first commit; a
   value outside 0 to 1 is refused with its index, on all six slots). `bun test lighting` (the layer
   rules; an absent `sky_*` follows its `ambient_*` leaf, a written one stands alone).
   `bun test lit-sources`: each `.vert.glsl` and `.frag.glsl` file, with its `#ifdef LIGHTS` blocks and comments removed,
   equals the base file. `smoke.mts` prints `lit: ok`: a white road under an ambient of 0.2 reads
   51 ± 1, and a sky of 1 under the same ambient keeps its full colour.
6. **Comprehension gate:** a scene declares only `ambient_r = 0.5`. What colour are a white road and
   the sky, and which line gives the sky its green channel?

### Phase 2 — lamps

1. Engine: the 11-float light record and its checks, `Rows.light(beam)`, and the camera-space
   transform, the drop and the sort in `fill_lights`.
2. `scene-module.ts`: the kind `light` with the lamp list of 8 properties.
3. The vertex shaders write `v_viewScaled`. `text.vert.glsl` gains `u_aspect` and `u_cameraDepth`.
   All of these lines are inside `#ifdef LIGHTS`. `light.glsl` gets its loop, without the cone lines.
4. The binding computes `N`, makes the views once, and uploads them to each lit program.
5. **Test gate:** `cargo test --test light_test lamp`:
   - a lamp on a turned road has the right camera-space place;
   - a lamp 5 m behind the camera with `radius = 12` stays in the set, and one 13 m behind leaves it;
   - equal depths keep the scene's order;
   - a lamp with `radius = 0` is not in the set, and every float sent to the shader is finite.

   `bun test lighting` proves that a device with 16 uniform vectors gets `N = 4`, and that the block's
   old offsets do not move. `smoke.mts` prints
   `lit: ok`: the pixels at two road points and one card match a TypeScript mirror of `lightAt` within
   2 of 255. One of the road points is in the middle of a 200 m straight.
6. **Comprehension gate:** the lamp at `y = 5` has `radius = 4`. What does the road under it look
   like, and which line of `lightAt` decides it?

### Phase 3 — beams

1. `scene-module.ts`: the second list, with `yaw, pitch, cone`. A part of the three is
   `SCENE_PROPERTY`, and the message names both lists.
   `moveby build` runs the same check, so a `moveby-build` test pins the fault with its `file:line`.
2. Engine: the aim in camera space, and `k` and `m` from `cone`. `light.glsl` gets its cone lines.
3. **Test gate:** `cargo test --test light_test beam`: `yaw = π/2` aims along `+X`, a positive `pitch`
   aims down, and `cone = 0` lights nothing and gives no NaN. The lamp tests stay green. `smoke.mts`
   prints `lit: ok`: one pixel inside the cone and one outside match the mirror.
4. **Comprehension gate:** which values of `k` and `m` does a lamp send, and what is `edge` for a
   pixel directly behind it?

### Phase 4 — the glow

1. Engine: `emit_glow` through `zero_copy_pass!`. New `passes/glow.ts` and
   `glow.{vert,frag}.glsl`. The pass draws after the cards and before the text: in `scene.ts`'s
   fixed draw order it stands between the scenery pass and the text pass.
2. **Test gate:** `cargo test --test light_test glow`: `glow = 0` emits no quad, 40 lights emit 40
   quads, and a glow whose depth is half its radius has half its brightness. `bun test lighting`: the
   pass restores `depthMask(true)` and turns `BLEND` off, and the GL log shows the glow pass between
   the scenery pass and the text pass. `smoke.mts` prints `lit: ok`: the glow's
   centre is brighter than the same pixel with `glow = 0`.
3. **Comprehension gate:** a scene has 40 lamps and `maxLights` is 8. How many glows draw, how many
   pools draw, and why do the two numbers differ?

### Phase 5 — the cost, and the documents

1. Run the frame bench (`.claude/research/frame-bench-20261202/bench.mts --pkg packages/moveby`, the
   workspace build; the `gpu` and `paired` measures) on one scene: unlit, then lit with 0, 1 and 8
   lights. The bench knows only the six playground scenes and their layers, so this step adds the lit
   scene and `lighting()` to it. Record the result in `.claude/research/`.
2. `packages/moveby/README.md`: the kind, the light fields, the ambient and sky fields, the layer
   and the limit. ENGINE_FOUNDATIONS §17: the "This project" part. Correct its "this engine is
   unlit" sentence.
3. **Test gate:** the `paired` p99 with 8 lights is under 8.33 ms at 1280 × 720 on the M1 Max. The
   `--alloc` forbid list exits 0 on the lit scene. `bun test packages/moveby` is green.
4. **Comprehension gate:** which of the four runs shows the cost of the light loop alone, and which
   two numbers do you subtract?

---

## Requirements

### Functional

- [x] One scene can go from day to night with `position`.
- [x] A lamp in the middle of a straight makes a pool on the road, on the field, on a card and on a
      label.
- [x] A beam lights only its cone, and its aim can turn with `time`.
- [x] A starry night keeps its sky: `sky_r, sky_g, sky_b` hold the sky while the ambient colour
      darkens the road, and an absent `sky_*` follows its `ambient_*`.
- [x] A glow shows with `radius = 0`, and a hill hides it.
- [x] A glow draws after the cards and before the text.
- [x] A `light()` with one or two of `yaw, pitch, cone` is refused, at build and at load.
- [x] A value out of range is `SCENE_VALUE` with its leaf path, and the frame changes nothing.
- [x] `lighting()` follows the listed ⇔ declared rule in both directions.

### Non-functional

- [x] A scene with no light gives the same compiled shaders, GL calls and vertex bytes as the base.
- [x] The lit frame is a pure function of the track, the position and the values. No clock enters it.
- [x] A lit frame allocates nothing new on the JavaScript heap, except the glow pass's one view.
- [x] The growth of the core `.wasm` (base 144 065 B) and of `index.js` (base 95 628 B) is recorded.

---

## Non-goals

- **No shadows.** A light shines through a hill and through a sign. A shadow needs a draw of the
  world from each light.
- **No sun direction.** With no surface angle, a sun is one colour on everything. That is the ambient
  colour.
- **No road words on `light()`.** `s, lateral, elevation` and `heading` come with a later row, after
  `road-frame-values`. A headlight with `x, y, z` is right only on a straight road from the origin.
- **No fixed lamps in `road.json`.** The owner chose the scene as the one home. Forty street lamps are
  forty objects, or one file moved forty times.
- **No light on the plain ground colour.** A page lists `field()` to see a pool beside the road.
- **No `emissive` property.** A light at the object's own place does that job.
- **No bloom, no fog, no tone mapping.** Each one needs a second render target or its own plan.
- **No phone measurement.** The bench runs on the M1 Max only. The cost on a phone is unknown until
  somebody measures it. `maxLights` is the control for it.
- **No site change.** The site installs the npm version. Its page and its sample are a later row, as
  `site-radians` was.
- **No publish.** Publishing is the owner's act.

---

## Open Questions

None.

---

## Constraints

- **Raw WASM and raw WebGL, no library. One crate. No layer reads another layer** (`CLAUDE.md` §10,
  commitments 1 and 4). `layers/light.rs` reads `Core` only. The binding joins light and surface.
- **No `if/else` in GLSL** (`feedback_shader_branching`). `#ifdef` runs in the compiler, not on the
  GPU. The loop has a constant count.
- **Every layer is optional** (`feedback_composable_means_every_layer_optional`).
- **A bad frame value is refused and never clamped** (decisions 36 and 60).
- **Never bless a golden here** (`CLAUDE.md` §10). This plan says "byte-identical" for an unlit scene.
- **An engine limit is a setting** (`feedback_engine_limit_is_a_setting`). `maxLights` is on the page
  side, because the page owns the GPU budget.
- **Views over WASM memory check for growth** (`CameraViews`, `utils.ts`).

---

## References

| Topic | Source | Tier |
|-------|--------|------|
| The sum over lights, with and without `n · l` | Real-Time Rendering 4e, Eq. 5.5 p. 107, Eq. 5.6 p. 109 | 1 |
| Distance falloff that ends at a radius | Real-Time Rendering 4e, pp. 111–114; Eq. 5.16 p. 114 | 1 |
| The cone of a spotlight | Real-Time Rendering 4e, pp. 114–115, Eq. 5.18 | 1 |
| 16 fragment uniform vectors, constant index, optional `highp` | OpenGL ES 2.0 Programming Guide, pp. 220–221 | 1 |
| 8 varying vectors; the packing rules | OpenGL ES 2.0 Programming Guide, p. 91, pp. 94–95 | 1 |
| The range of `mediump` | Khronos GLSL ES 1.00 §4.5.2 | 2 |
| One quad per straight; `w = 1`; blended cards | `ENGINE_FOUNDATIONS.md` §5, §1–§2, §13 | 3 |
| Light sources (the card for this plan) | `ENGINE_FOUNDATIONS.md` §17 | 3 |
| The value block and the rows | `engine.rs` (`install_layers`, `check_value_block`), `rows.rs`, `scene-module.ts` (`gatherMap`) | 3 |
| The property names carry the meaning | `.claude/tasks/road-frame-values.md` | 3 |
| The frame cost today: GPU 0.26 ms p50, 0.95 ms p99 (M1 Max) | `.claude/research/frame-bench-20261202/README.md` | 3 |
