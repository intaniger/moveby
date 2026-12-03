# Task: road-asphalt — the page sets the asphalt colour of the road layer

<!-- Scheduling state (status · priority · phase · deps · writes): the board,
     .claude/tasks/_library-extraction.md (CLAUDE.md §10). This repository has no _index.md. -->

<!-- Authorship register: ASD-STE100 for the plan prose (CLAUDE.md §5). Identifiers, paths and
     file:line citations stay exact. -->

## Status — latest (2026-12-03)

Phase 1 is built and its test gate is green. The change is committed on branch `rfc/road-asphalt` and pushed. It is not merged.
Review is not open. Below this section, every `file:line` citation describes the base commit,
`bd0cb6a`.

- **What shipped.** The files of Implementation Plan steps 1 to 5. The build of `packages/moveby` holds
  the option. The package version stays `0.21.1-ywc`. Its packed tarball does not hold the option.
- **Test gate.** `scene-gl`: 21 pass. Root `bun test`: 290 pass, 0 fail (base 287, plus the 3 new
  tests). `bun run check-types`: the base error only. `packages/wasm-engine`: no diff, and both
  `.d.ts` files are equal to the base. Smoke: `vite: ok`, `plain: ok`.
- **Goldens.** Each of the two files gained one `setup` line. No frame line changed.
- **Departure 1.** The check in the first sketch used `asphalt.every` alone. `every` skips a hole, so
  `new Array(3)` and `[0.5, , 0.5]` passed it. The build reads `Array.from(asphalt)` first.
- **Departure 2.** The bad-colour test has more cases than step 4 listed first: a negative part, four
  parts, three holes and a `Float32Array`. Seven mutants of the new code each turn a test red.
- **Departure 3.** Only one comment of `webgl-buffer-upload.test.mts` was false. The other one
  describes the sky layer only, and it stays.
- **Pixels, off-record check.** A scratch page drew the base build and the new build in Chrome, 9
  positions, 800 × 600, with Dashed, Solid and Double spans. With `road()`, 0 pixels differ. With
  `road({ asphalt: [0, 0, 1] })`, no pixel stays at the old grey. The GPU was an Apple M1 Max. Its
  fragment `mediump` has 23 bits, so a 16-bit `mediump` device is not measured. With blue asphalt, 96
  pixels of the white Dashed span that were grey read `(1, 1, 255)`: the faint edge of a divider.
- **Public type.** The `road` member of `Layer` now needs `asphalt`. A page that writes the layer by
  hand, `{ kind: "road" }`, now fails to type-check, and `createScene` throws `ROAD_ASPHALT`.

---

## Summary

The road surface is always grey. The colour is a literal in the fragment shader, and no page can
change it. This plan gives the road layer one option: `road({ asphalt: [r, g, b] })`. The colour goes
to the shader as one uniform, set once when the scene is made. When a page leaves the option out, the
road keeps today's grey. A plain asphalt pixel stays the same 8-bit value (Architecture, Fork 2). The cost: one colour for
the whole road. A track cannot carry the colour, and the colour cannot change per lane span or per
frame.

---

## Context

This section describes the base commit, `bd0cb6a`.

**Where the grey comes from.** The road fragment shader starts every pixel at a fixed grey. Then it
paints the divider over that grey:

```
road.frag.glsl
  :31  gl_FragColor = vec4(0.43, 0.43, 0.43, 1.0);         ← the asphalt. A literal.
  :76  gl_FragColor = mix(gl_FragColor, vec4(v_color, 1.0),  ← the divider, over the asphalt.
                          lineOn * band * interior);
```

The divider colour already has a home. Each lane span carries it in the track file
(`dividerColor`, `decode.rs:325`). It reaches the shader as a per-quad vertex attribute (`a_color`,
`passes/road.ts:24-27`). The asphalt has no such home.

**How a page sets the other colours today.** The page names its layers in `createScene`. The
`backdrop()` layer takes two colours, as layer options:

```
page                          scene.ts                             GL
─────────────────────────     ────────────────────────────────     ─────────────────────────
backdrop({ ground, sky })  →  Layer { kind: "backdrop", ground,  →  BackdropPass(gl, ground, sky)
                                      sky }   (:40-45)              clearColor(ground[0], …)
road()                     →  Layer { kind: "road" }  (:48-51)  →  RoadPass(gl, engine)
                                                                    (no colour input)
```

`Rgb` is the type of these colours (`passes/backdrop.ts:11`, re-exported by `scene.ts:20`).

**Why a vertex attribute is not available.** The road vertex has 12 floats. They bind as 8
attributes: 6 single floats, and the two `vec3`s `a_divider` and `a_color`
(`passes/road.ts:22-27`). 8 is the WebGL-1 floor of `MAX_VERTEX_ATTRIBS`. A ninth attribute can fail on
a device at that floor.

**How the road pass sets a constant today.** The `RoadPass` constructor sets three uniforms once:
`u_scaleNear`, `u_scaleFar` and `u_cameraDepth` (`passes/road.ts:140-147`). A uniform keeps its value
on its program until the next call that sets it. So the frame does not set these three again.

---

## Decision

Add one option to the road layer: `road({ asphalt?: Rgb })`. The default is `[0.43, 0.43, 0.43]`,
today's grey. `createScene` checks the colour before it touches the canvas. A bad colour throws a
`MovebyError` with the new code `ROAD_ASPHALT`. The road pass sets a new uniform `u_asphalt` once, in its
constructor. The fragment shader reads `u_asphalt` where it now reads the literal.

The shader stays GLSL ES 1.00: a `uniform`, `gl_FragColor`, no `in`/`out`. This plan adds no branch to
the fragment shader (`ENGINE_FOUNDATIONS.md` §7, RFC hook). The engine (Rust) does not change.

**The cost.** One colour holds for the whole road. A track file cannot carry it. A lane span cannot
change it. The scene module cannot animate it.

---

## Architecture

### Fork 1 — where the colour lives

| Option | What it needs | Verdict |
|---|---|---|
| **A. A page option of the road layer**, `road({ asphalt })` | `scene.ts`, `passes/road.ts`, `road.frag.glsl`. No engine change, no wire change. | **Chosen.** It follows `backdrop({ ground, sky })`. |
| B. One colour for the whole track, in `road.json` | A new field in `road.schema.json`, the reader, the encoder, the wire (a new section or a new field in LANES), the engine decode, and a getter across the WASM seam. | Rejected. It costs five surfaces (`build`, `decode`, `sample-table`, `caller`, `shader`) for one colour. A page can already give one colour with option A. |
| C. A colour for each lane span, beside `dividerColor` | All of B, plus a ninth vertex attribute or a repack of the 12-float vertex. | Rejected. The vertex is at the 8-attribute floor (`passes/road.ts:26-27`). A repack changes the `vram-buffer` and `shader` contract for every road quad. |

Option A does not close B or C. A later plan can add a track colour. It would then decide which colour
wins.

### Fork 2 — the default

The default is `[0.43, 0.43, 0.43]`. `backdrop()` uses a neutral default (black and white, decision 33).
The road does not follow that rule here. The reason: `road()` with no argument must draw what it draws
today. A neutral default would change every page that exists.

**Proof that the default draws the same pixel.** Today the shader writes the literal `0.43`. After this
plan it writes the uniform value `0.43`. Both are `mediump` floats in the fragment stage. The colour
buffer stores 8 bits per channel:

```
0.43 × 255 = 109.65          → stored as 110
mediump relative error ≤ 2^-10 ≈ 0.00098
  error in 255 units ≤ 109.65 × 0.00098 ≈ 0.11
  distance from 109.65 to the nearest rounding edge (109.5) = 0.15 > 0.11
```

So both forms store 110 on a plain asphalt pixel, where the divider coverage
`lineOn * band * interior` is 0. The proof stops there. On the anti-aliased edge of a divider the
coverage is a fraction, and `mix` (`:76`) can land near a rounding edge. If the compiler keeps the
literal at a higher precision than the uniform, such a pixel can differ by 1 in 255. The core of a
stripe (coverage 1) takes `v_color` only, so it does not change. On an Apple M1 Max, with 23-bit
`mediump`, no pixel differs (Status). A 16-bit `mediump` device is not measured.

### Fork 3 — the name

The name is `asphalt`. It names the thing that has the colour, like `ground` and `sky` of `backdrop()`.
The name `color` is rejected: the same road already has `dividerColor`, and `road({ color })` reads as
either one.

### Fork 4 — the GL form

The colour is a `uniform vec3 u_asphalt`, set once in the `RoadPass` constructor, beside
`u_cameraDepth`. The colour is constant for the life of the scene. So the frame does not set it. The
call is `uniform3f` with three numbers by index, as `backdrop.ts:28-29` does with `clearColor`. A
`Float32Array` with `uniform3fv` is rejected. The array stores 0.43 as the nearest `f32`,
0.4300000071525574, so the GL log would show that number and not the value the page gave.

The uniform must always be set. GL sets every active uniform to zero at link time (OpenGL ES 2.0
specification §2.10.4). A road pass that forgot the call would draw a black road, with no error.

### Fork 5 — the check

`createScene` checks the colour. The check passes when `asphalt` is an array of three parts, and each
part is a `number` from 0 to 1. Any other value throws `ROAD_ASPHALT`. The check runs beside
`checkImages`, before `getContext` (`scene.ts:341-343`). So a refused list leaves no GL state.

`backdrop()` has no such check. This plan does not copy that gap. GL clamps a colour part to [0, 1] when
it writes the pixel. So a part of 1.2 draws as 1.0, and `NaN` draws a colour that the specification does
not define. Both are silent. A silent wrong colour breaks fail-loud (`PRINCIPLES.md` §7, a BLOCKING
principle). The divider colour already has this check (`LANE_COLOR`, `passes/road.ts:45`).

**The cost.** The two layers with colours now act differently on a bad value: `backdrop()` clamps, and
`road()` throws. Non-goals names the backdrop check.

---

## Implementation Plan

K = 1. The whole change is one testable result.

### Phase 1 — `road({ asphalt })`, from the option to the pixel

0. **Record the base** before the first edit: the root `bun test` count, `bun run check-types` (one
   error at base, `packages/moveby-build/src/scene.ts(173,37)`, atlas-pack Status), and
   `git diff --stat packages/wasm-engine` (empty).
1. `road.frag.glsl`: declare `uniform vec3 u_asphalt;` with a comment. Replace the literal at `:31`
   with `gl_FragColor = vec4(u_asphalt, 1.0);`.
2. `passes/road.ts`: add the code `ROAD_ASPHALT` to `ROAD_ERRORS`, with the message "The asphalt
   colour needs three parts, each from 0 to 1." Add `u_asphalt` to `uni`. The
   constructor takes `asphalt: Rgb` and calls `gl.uniform3f(this.uni.u_asphalt, asphalt[0],
   asphalt[1], asphalt[2])` after `u_cameraDepth`.
3. `scene.ts`: the `Layer` member becomes `{ kind: "road"; asphalt: Rgb }`. `road()` takes
   `{ asphalt?: Rgb } = {}`, with the default `[0.43, 0.43, 0.43]`. Add `checkAsphalt(listed)` and call
   it after `checkImages`. The constructor passes `listed.road.asphalt` to `RoadPass`.
4. Tests, in `packages/engine-binding/tests/`:
   - `scene-gl.test.mts`, new tests:
     `road() sets the default asphalt once, at construction` — the setup holds one
     `uniform3f(program<road.vert+road.frag>.u_asphalt, 0.43, 0.43, 0.43)`, and no frame holds a
     `u_asphalt` call.
     `road({ asphalt }) sets that colour` — `[0.2, 0.3, 0.4]` appears in that call.
     `refuses a bad asphalt colour before any GL call` — `[1.2, 0, 0]`, `[0, -0.1, 0]`,
     `[NaN, 0, 0]`, `[0, 0]`, `[0, 0, 0, 0]`, `["0.5", 0, 0]`, `new Array(3)`, `null` and a
     `Float32Array` each throw a `MovebyError` with the code `ROAD_ASPHALT`, and the canvas is asked
     for no context.
   - `errors.test.mts`: add `ROAD_ASPHALT` to `NOT_FROM_THE_ENGINE`.
   - `webgl-buffer-upload.test.mts:85`: correct the comment that says no pass calls `uniform3f`
     (`PRINCIPLES.md` §21).
5. Bless the two GL goldens once, with `GL_GOLDEN_BLESS=1 bun test scene-gl`. The diff must be exactly
   one added line in the `setup` of each file: the `u_asphalt` call of step 4. Every `frame`, `first`
   and frame digest stays equal. Any other line in the diff is a defect, not a bless. Correct the
   comment at `scene-gl.test.mts:257-261`: after this bless, the 60-frame golden no longer comes from
   the base of `frame-static-memory`, and this rewrite changed the setup, not the frames
   (`PRINCIPLES.md` §21).
6. **Test gate (objective).** All of these, in order:
   - `bun test packages/engine-binding/tests/scene-gl.test.mts` — the three new tests pass, and
     `GL golden: every layer` and the 60-frame test pass against the blessed goldens.
   - `bun test` at the root — the base count plus the new tests, 0 fail.
   - `bun run check-types` — no error that the base did not have.
   - `git diff --stat packages/wasm-engine` — empty. So the Rust tests, the `lib-baseline-gate`
     goldens and `dist/wasm_engine.d.ts` do not change.
   - `bun run --cwd packages/moveby build`, then `bun run packages/moveby/scripts/smoke.mts` — prints
     `vite: ok` and `plain: ok`. This is the one gate that compiles and links the changed shader in a
     real WebGL context. The bun tests use a recorder and do not compile GLSL.
7. **Comprehension gate (subjective).** Deferred by the owner's order (R3). It is D72 on the board:
   "You delete the `gl.uniform3f` line of `passes/road.ts`. What colour are a plain road pixel and the
   core of a white Solid stripe? Does `createScene` report an error, and why does the bad-colour test
   stay green?"

---

## Requirements

### Functional

- [x] `road()` with no argument sets `u_asphalt` to `(0.43, 0.43, 0.43)` once, at construction.
- [x] `road({ asphalt: [r, g, b] })` sets `u_asphalt` to `(r, g, b)` once, at construction.
- [x] The fragment shader starts each road pixel at `u_asphalt`. The divider still paints over it.
- [x] A colour that is not three numbers from 0 to 1 throws `ROAD_ASPHALT` from `createScene`. No GL
      call happens before the throw.
- [x] `ERROR_MESSAGES.ROAD_ASPHALT` holds the message.

### Non-functional

- [x] The frame makes no new GL call. Every frame log of both GL goldens stays equal.
- [x] The frame allocates nothing new (the `frame-static-memory` rule). The colour is read once, in
      the constructor.
- [x] No Rust file changes. The `lib-baseline-gate` goldens stay unblessed.
- [x] The fragment shader stays branchless GLSL ES 1.00.

---

## Non-goals

- **A colour in the track file (Fork 1, B), or for each lane span (Fork 1, C).** Each needs the wire,
  the decode and the build. C also needs a ninth vertex attribute. Write a new plan if a track must
  carry its own colour.
- **A colour that changes after `createScene`.** No setter, and no colour from the scene module. The
  scene is made once with its options (construction-time config). A change means a new scene.
- **A check on `backdrop()` colours.** The gap is real, and Fork 5 names it. A fix changes what a page
  that passes a bad backdrop colour sees today. That is a separate behaviour change for its own plan.
- **Texture, alpha or shading on the asphalt.** The road stays one flat, opaque colour.
- **The site.** `apps/site` installs `@i7r.tech/moveby` from npm at one exact version. It can show the
  option only after a publish. The `site` surface is also held (board).
- **A pixel test of a custom colour in a real browser.** The smoke samples three pixels. It does not
  pin one of them to the asphalt. The recorder tests prove the uniform call. Step 6 proves that the
  shader compiles and links.

---

## Open Questions

*None.* Each fork is closed in Architecture, with its cost. The owner can reverse any of them at T3.

---

## Constraints

- Raw WebGL, no graphics library (`CLAUDE.md` §10, commitment 1).
- GLSL ES 1.00 only, and no `if`/`else` in a fragment shader (`ENGINE_FOUNDATIONS.md` §7;
  `.claude/DO_AND_DONTS.md`).
- The frame allocates no JS memory (`frame-static-memory`; `.claude/tasks/frame-static-memory.md`).
- Every check of `createScene` runs before `getContext` (`scene.ts`, the comment at "The checks").
- Fail loud at the boundary (`PRINCIPLES.md` §7).
- Never bless a golden to hide a change. Each bless names the exact expected diff (`CLAUDE.md` §10, the
  test-command rules).
- When a change makes a comment false, correct the comment (`PRINCIPLES.md` §21).

---

## Sub-tasks

The shape of the change, for the trace at the phase boundary. The build may differ in comments only.

```glsl
// road.frag.glsl
uniform vec3 u_asphalt; // the road surface colour, RGB 0..1. Set once by passes/road.ts.
…
void main() {
  gl_FragColor = vec4(u_asphalt, 1.0); // the asphalt
```

```ts
// passes/road.ts — the constructor, after u_cameraDepth
gl.uniform3f(this.uni.u_asphalt, asphalt[0], asphalt[1], asphalt[2]);
```

```ts
// scene.ts
export function road({ asphalt = [0.43, 0.43, 0.43] }: { asphalt?: Rgb } = {}): Layer {
  return { kind: "road", asphalt };
}

/// The asphalt colour: three numbers, each from 0 to 1. GL clamps a part out of range when it
/// writes the pixel, so a bad colour would draw wrong with no error.
function checkAsphalt(listed: Listed): void {
  const layer = listed.road;
  if (!layer) return;
  const asphalt: unknown = layer.asphalt;
  const ok = Array.isArray(asphalt) && asphalt.length === 3
    // Array.from first: `every` skips a hole, so an array with a missing part would pass.
    && Array.from(asphalt).every((part) => typeof part === "number" && part >= 0 && part <= 1);
  if (!ok) {
    throw new MovebyError("ROAD_ASPHALT", `${ROAD_ERRORS.ROAD_ASPHALT} (road({ asphalt }))`);
  }
}
```

`NaN >= 0` is `false`, so the range test refuses `NaN`. `typeof` refuses `"0.5"`, which `>=` alone would
accept by coercion.

---

## References

| Topic | Tier | Source |
|---|---|---|
| `uniform` is a per-draw constant; storage qualifiers of GLSL ES 1.00 | 1 | WebGL Programming Guide, Ch. 6, pp. 217–219 (via `ENGINE_FOUNDATIONS.md` §7) |
| Active uniforms are zero after link | 2 | OpenGL ES 2.0 specification, §2.10.4 |
| `mediump` relative precision 2^-10 | 2 | GLSL ES 1.00 specification, §4.5.2 |
| A compile or link fault throws, so the smoke fails on a bad shader | 3 | `packages/engine-binding/src/utils.ts:154`, `:211-212` |
| WebGL-1 `MAX_VERTEX_ATTRIBS` floor of 8 | 3 | `passes/road.ts:26-27`; `ENGINE_FOUNDATIONS.md` §7 |
| A uniform set once in the constructor persists | 3 | `passes/road.ts:140-147` (`u_scaleNear`, `u_scaleFar`, `u_cameraDepth`) |
| The page-option precedent for colours | 3 | `scene.ts:40-45` (`backdrop`), `passes/backdrop.ts:24-30` |
| The divider colour check | 3 | `passes/road.ts:45` (`LANE_COLOR`), `decode.rs:325` |
| The GL goldens and their bless | 3 | `packages/engine-binding/tests/scene-gl.test.mts:71-75`, `:257-327` |
| The error-code test | 3 | `packages/engine-binding/tests/errors.test.mts` (`NOT_FROM_THE_ENGINE`) |
