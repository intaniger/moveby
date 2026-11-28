# Engine library extraction — the map

> **Split into small documents (2026-11-27):** [`docs/engine-library/`](../../docs/engine-library/README.md).
> Read those first. This file stays as the dated research record. The one list of decisions is now
> [`docs/engine-library/10-decisions.md`](../../docs/engine-library/10-decisions.md). Do not add decisions here.

**Date:** 2026-11-27 · **Kind:** research (orientation). This is not an RFC. It has no board row and it
proposes no plan. It exists so that Tiger and Claude can plan the extraction together from one shared
picture.

**The question (Tiger, 2026-11-27):** separate `packages/engine-binding` and `packages/wasm-engine`, with
the language (beat-lang, whose successor work is in `~/works/ride/`), into an independent library. Rewrite
parts so that a human developer has the best experience. First understand the architecture, the coupling,
the inputs and outputs, and the dependencies.

**Decisions Tiger has taken (2026-11-27):**

- **Speed zones and stops are not in the extracted library.** (`SpeedZone`, `RideStop`, `speedLimitAt`,
  `stopStep`, and the RoadProject half that carries them.) They stay with the apps.
- **The goal includes simplification.** Tiger: "there are very much layers in the system. Our goal is to
  make it simplified as well." §9 counts the layers.
- **Split the engine by layer, composable at the developer level, WASM included.** Tiger: "separates
  but composable at developer's level. Which meant to WASM engine as well." §10 maps it.
- **The studio is a quick preview, friendly to beat-lang. It must not be a bottleneck or an obstacle to
  authoring.** So the studio leaves the authoring path. §11 maps what this changes.
- **G1 — the road is a separate file. The language describes scenery and text only.**
- **G4 — the studio panels are read-only. The studio MUST take beat-lang input as the primary and only
  source of truth.** §11.5 lists what these two decisions imply.
- **H1 — lanes and fields go in the road file. H3 — the `.beat` file and the road file are two separate
  inputs, given side by side** (the `.beat` does not name its road). **H2** (atlas grid + font) is a
  library-design topic, to be discussed on its own.
- **The scene uses ride's syntax.** Tiger: "It should be rely on @~/works/ride/ syntax, not an old one in
  this repo." ride as it compiles today needs one `main`, has no strings, and cannot group properties into
  an object. So F1 stays open. The Quick Start Artifact names each gap.
- **The host owns the whole state record.** Tiger: "@~/works/ride/ is now accepting `state` which is
  arbitary and the new library extracted should be work on shifted paradigm as well." So the library keeps
  no clock, speed or position. Each frame, the page passes the keys that the scene's `state { … }` declares.
  This settles F5's position owner. Still open: which key the camera reads.
- **The scene is ride plus an `object` form.** Tiger: "ride plus object". Each property in an object block
  is a ride expression, and the build lowers each one to one ride function. Still open: whether `object`
  goes inside ride's grammar or into a scene layer over ride.
- **F1 = ③, one wasm module per scene.** M1, one engine `.wasm` with every layer. API (i), one scene from
  a list of layers. S4, both route forms. (Tiger, 2026-11-27, in one question round.) The build writes
  `track.bin`, `scene.wasm` and `track.d.ts`. Still open: how `scene.wasm` hands its numbers to the engine,
  and whether `scene.wasm` travels inside `track.bin`.
- **Every layer is optional, the road too.** Tiger: "the road layers DOES NOT always required." The core
  (route, camera, state) is not a layer and is always there. A page can list `scenery()` alone. Still open:
  whether a scene can run with no road file at all.
- **The state schema is a typed contract.** Tiger: "The concept is correct, but the important of state
  schema is not." He chose a new typed record each frame. The build writes `track.d.ts` with
  `interface SceneState`, and the page calls `scene.draw({ … })` with it. The accepted cost is one object
  per frame. The gain is that no value goes stale.

---

## 1. The pipeline today

Read this diagram first. Every coupling in §4 is a seam on it.

```
 AUTHORING  (build time: Node, or the studio in a browser)
 ─────────────────────────────────────────────────────────
  apps/resume/beats/*.beat                                   (text)
        │
        ▼
  packages/beat-lang · beatToRoadObjects()                   Langium compiler, npm workspace
        │  CompiledObject[]        ← TS objects. A shape is an EXPR *string*, already simplified.
        ▼
  beat-lang/compile.mjs  ── adds a HARD-CODED GPS road ──►   RoadProject JSON on stdout
        │                                                     { version, clips[lat,lng,elev], objects }
        ▼
  apps/studio  (import panel → zustand store → editor)
        │
        ├──► speed zones + stops ── studio lib/speed.ts ─────────►  scroll-ride (SpeedZone, RideStop)
        │    (also resume scripts/generate-ride-config.ts)           "never enters the engine" (speed.ts:2)
        ▼
  apps/studio/lib/adapter.ts · roadProjectToEngineConfig()   encodes polyline + elevation strings,
        │  EngineConfig            ← plain JS object. Typed ONLY here, in the app.
        ▼
  WASM  new Engine(config: any)            [studio flavor]  decode.rs walks the object with js-sys,
        │                                                    expr::parse compiles each EXPR string
        ▼
  WASM  encode_config_bytes(config: any)   [studio flavor]
        │  Uint8Array              ← X2 wire format v4. It carries the engine's own expr bytecode.
        ▼
  apps/resume/src/routes/home.bin · …/deployment-service/track.bin     (committed binary files)


 RUNTIME  (apps/resume in a browser, every frame)
 ────────────────────────────────────────────────
  .bin  ── inlined into page JS at Vite build time (binBytes plugin) ──┐
                                                                       ▼
                                      Engine.from_config_bytes(bytes)  [core flavor]
  packages/scroll-ride                                                 │
  pure fns: wheel px → speed → s  ── set_paused(false)                  │
  (the APP owns state + rAF loop)     set_velocity(0)   ─────────────► │  position is "seek-owned"
                                      seek(s)                          │
                                                                       ▼
                                      engine-binding · SceneRenderer.render(ts)
                                        engine.update(dt)              (advances `time` only, because v = 0)
                                        engine.fill_*_and_view()  ──►  Float32Array VIEW into WASM memory
                                                                       (zero copy, valid until next fill)
                                                                       │
                                                                       ▼
                                      5 passes: road · field · sky · scenery · text  ──►  WebGL draw
                                      (each pass hand-syncs its vertex stride with consts.rs)
```

**The seam kinds:** text → TS objects → JSON → untyped JS object → bytes → `f32` views. Only the last two
seams are owned by the engine. Every seam above `new Engine(...)` is owned by an *app* or by beat-lang.

---

## 2. The parts

Sizes are `wc -l` line counts (§8 says how each number was measured).

| Part | Where | Size | Input | Output | Runtime deps | Callers |
|------|-------|------|-------|--------|--------------|---------|
| **wasm-engine** | `packages/wasm-engine` (Rust, edition 2024) | 8 336 src · 12 826 test lines | studio flavor: JS object (`any`) or bytes · core flavor: bytes only | `Engine` handle; per-frame `Float32Array` views; scalar getters; `Uint8Array` (studio `encode_config_bytes`) | `wasm-bindgen`, `js-sys`. No other crate. | engine-binding (types), studio, resume (`loadEngine.ts:10`) |
| **engine-binding** | `packages/engine-binding` (TS + GLSL) | 1 465 TS · 495 GLSL | an `Engine` + a `<canvas>`; JS-owned image bitmaps for atlases | WebGL draw calls | `@repo/wasm-engine`; **`react: "latest"`** (only for `client.ts`) | studio (`Preview.tsx`), resume (`EngineCanvas.svelte`) |
| **scroll-ride** | `packages/scroll-ride` (TS) | 1 086 src · 2 083 test lines | wheel px, dt, speed zones, stops, anchors | next speed / position / transport state | none | studio, resume (10+ files) |
| **beat-lang** | `packages/beat-lang` (Langium, own npm workspace) | 3 322 language src (grammar 1 013) + CLI + VS Code extension | `.beat` text + a file resolver | `CompiledObject[]` + diagnostics; CLI wraps them in a RoadProject | `langium`, `vscode-languageserver-types` | `compile.mjs` / `watch.mjs` CLI; tests. No app imports it. |
| **studio "config SDK"** | `apps/studio/lib/{adapter,objects,clip,elevation,fields,lanes,font,errors}.ts` | 811 | RoadProject parts (GPS clips, objects, spans, font) | `EngineConfig` JS object; error code → English message | `@googlemaps/polyline-codec` | studio only |
| **ride** | `~/works/ride` (separate git repo) | ~1 700 (compiler 465, grammar 114, runtime 868) | `.ride` text | a TS `Bytecode` object. Nothing delivers it to the runtime yet. | `langium`; runtime has no deps | none outside ride |

### 2.1 The engine's JS surface (from the generated `dist/wasm_engine.d.ts`)

```
class Engine                         ── 30 methods
  construct   new Engine(config: any)            studio flavor only
              static from_config_bytes(Uint8Array)
  drive       update(dt) · seek(m) · set_paused(b) · set_velocity(mps) · set_aspect(r)
  read        position() · time() · velocity() · track_length() · aspect()
  per-frame   fill_and_view() · fill_field_and_view() · fill_scenery_and_view() · fill_text_and_view()
  GL helpers  camera_basis() · camera_depth() · depth_bounds() · near_plane() · dash_anchor()
              horizon_ndc_y() · sky_parallax() · *_draw_ranges() · max_*_draw_bytes()
enum Side, enum DividerPattern
function encode_config_bytes(config: any): Uint8Array           studio flavor only
```

The GL-helper group exists only for the binding. An app calls the "construct", "drive" and "read" groups.

### 2.2 Inside the engine (module dependency, Rust `use` lines)

```
                     lib.rs  (re-exports only)
                        │
                     engine.rs  1 791  ── the projection/emit core, the JS surface
        ┌──────┬────────┼─────────┬──────────┬──────────┬─────────┐
        ▼      ▼        ▼         ▼          ▼          ▼         ▼
   camera  geometry  track    polyline   spring      expr     config_wire 1 428
     124     335      537       258        340        695        │  (X2 bytes ⇄ EngineConfig)
        \      |      /          |          |          ▲         │
         consts 267 · vec 28 · macros 156   |          │         ▼
                                            └──► contract.rs 1 298 ◄── decode.rs 709 [studio only]
                                                 (config types + validators)    (js-sys Reflect walk)
```

`contract.rs` is the hub: `engine`, `spring`, `config_wire`, `decode`, `geometry` and `track` all read its
types. `expr.rs` has two roles: a string parser (studio only, dead-code-eliminated from core) and the
per-frame evaluator (both flavors).

---

## 3. The language — the least settled part

Three expression languages exist today. A fourth is designed but not built.

| # | Language | Where | State | Precedence of `-x^2` · `2t^2` |
|---|----------|-------|-------|-------------------------------|
| 1 | beat `EXPR(...)` + `.beat` scene syntax | `packages/beat-lang` | ships; feeds the resume corpus | `-(x^2)` · `2·(t^2)` |
| 2 | the engine's equation strings | `wasm-engine/src/expr.rs:10-30` | ships; beat-lang *emits* these strings | `-(x^2)` · `2·(t^2)` |
| 3 | ride | `~/works/ride/src/ride.langium` | compiler + runtime green (107 tests per `docs/09-roadmap.md`); **no delivery path**; grammar redesign in progress | `(-x)^2` · `(2t)^2` |
| 4 | beat-successor sketch language (D1–D19) | `docs/beat-successor/` (untracked) | syntax decided by sketch; a prototype evaluator only | not decided; the prototype parser gives `(-x)^2` · `(2t)^2` (`README.md:253`) |

So the successor prototype already sides with ride. A migration from beat or engine strings would change
the value of some expressions unless the translator rebuilds each one as a tree (`ride/experiments/
beats-to-ride/translate.mjs` does this).

**Fact checked for this map:** ride's grammar today has `state { … }`, `let`, `if/then/else`. It has none
of the successor forms: no `map … with`, no `object`, no `input { position, time }`, no `initial`. So
"beat-lang is now in ride" is a direction, not yet code. The successor record states this directly:
aspect A (purpose and boundary) is **open** (`docs/beat-successor/README.md:52`), and its owed list ends
with "What happens to beat-lang and to ride" (`README.md:317`).

**Why it couples so widely.** The X2 wire format serializes the engine's own expression bytecode
(`config_wire.rs:56` imports `expr::Instr`). So a change of expression language touches `expr.rs`,
`contract.rs` (`ShapeBinding.program`), `decode.rs`, `config_wire.rs` (`WIRE_VERSION = 4`,
`config_wire.rs:83`), the two committed `.bin` files, and beat-lang's emitter. The successor design also
drops springs (aspect D), which `spring.rs` (340 lines) and the `Keyframe`/`Preset` contract types implement.

---

## 4. Coupling, ranked by extraction cost

Highest cost first. Each row names the evidence.

| # | Coupling | Evidence | Why it hurts a library user |
|---|----------|----------|-----------------------------|
| a | **`EngineConfig` is spelled three times, and JS sees `any`.** Rust is the truth. Studio restates it in TS. beat-lang restates it again as a "named twin". beat-lang also restates studio's `RoadObject` types, so two contract types are twinned, not one. | `contract.rs:129` · `apps/studio/lib/adapter.ts:22` + `objects.ts` · `beat-to-road-objects.ts:1224,1257` (no production caller; only a test proves it equal to studio's) · `beat-to-road-objects.ts:4,75-135` ("restated here"). `.d.ts`: `constructor(config: any)` | A user has no type for the input. A typo fails at run time, as an error code. |
| b | **The language boundary** (§3). | `config_wire.rs:56,83`; `expr.rs`; `spring.rs` | Unsettled. Every other decision that touches config or wire format waits on it. |
| c | **Vertex strides and shader math are hand-synced** between Rust and the passes. | `consts.rs:225` `FLOATS_PER_VERTEX = 12` ⇄ `passes/road.ts:32` "MUST match Rust consts.rs" | Not a user problem today, because both sides ship together. It becomes one if engine and binding ever version apart. |
| d | **The consumer must configure its bundler** for three things: raw `.glsl` imports, `wasm-pack --target bundler` output, and TS source exports. | studio `next.config.js:3,17` (`transpilePackages`, `asset/source`) + its own `glsl.d.ts`; resume `vite.config.ts:75` (`wasm()`, `glslRaw()`) | Every new host repeats this. It is the first wall a user meets. |
| e | **The ship build needs nightly Rust** + `-Z build-std` + `rust-src`. | `wasm-engine/package.json` `build:full` | A user must not need this. The library must ship prebuilt `.wasm`. |
| f | **Position has two owners.** The engine integrates `position += velocity·dt` (`engine.rs:385-392`). Both apps bypass it with the same three-call ritual. | `Preview.tsx:251-253`, `EngineCanvas.svelte:624-626` (`set_paused(false); set_velocity(0); seek(s)`) | The "right" way to drive the engine lives in app comments, not in the API. |
| g | **The host loop is written twice.** Load wasm → construct → `SceneRenderer` → decode 3–4 atlases with exact `createImageBitmap` options → rAF → scroll-ride step → seek → render. | `Preview.tsx` (373 lines), `EngineCanvas.svelte` (821 lines) | The smallest working program is long, and it is not in the library. |
| h | **Error codes leave the engine; their messages live in studio.** | `apps/studio/lib/errors.ts:4` `ENGINE_ERRORS` | A library user gets `"O10"`-style codes with no table. |
| i | **Asset metadata lives in studio.** Atlas grids (`ATLAS`, `FIELDS_ATLAS`), the BMFont → glyph table loader, field texture id `0`. | `objects.ts:166`, `fields.ts:43`, `font.ts:40,62`, `Preview.tsx:171` | The engine validates atlas cells, but the user cannot learn the expected atlas shape from the library. |
| j | **Product names and app data in the library.** Feature `studio` / export `./core`. The renderer's clear colours are the resume's grass mean and sky blue. beat-lang's CLI hard-codes a GPS road near Bangkok. | `Cargo.toml [features]`; `webgl.ts:148,175`; `compile.mjs:59,142` | A user inherits this site's look and route. |
| k | **The spec lives in this repo's `.claude/`.** Six contracts (`.claude/contracts/engine-*.v1.md`, `beat-lang-grammar.v1.md`). Source comments name contracts and RFCs throughout; 7 source files cite `Tiger` or a `.claude/` path directly. | `grep -l` (§8) | Outside this repo those references point nowhere. |
| l | **The Rust public surface is test-shaped.** `Engine` fields are `#[wasm_bindgen(skip)] pub` so `tests/` can read them; `test_ext` is a `pub mod`. | `engine.rs:39-150`, `lib.rs:63,93` | No cost for an npm package. A real cost if the crate is also published for Rust users. |
| m | **React is a hard dependency of the binding**, for one 32-line hook that imports the *studio* flavor. Resume (Svelte) does not use it. | `engine-binding/package.json:13`, `client.ts:14` | A Svelte or vanilla user installs React for nothing. |

**Loose coupling (good news).** `scroll-ride` has no dependencies and no DOM code; its own header says all
stateful and DOM code stays in the consumer (`ride.ts:21`). The engine's Rust core has only the
wasm-bindgen family as dependencies. The core flavor is already a clean "bytes in, `f32` views out" module.

---

## 5. Toolchains in play

```
monorepo        bun 1.3 + turbo            apps/*, engine-binding, scroll-ride, wasm-engine scripts
wasm-engine     cargo stable (test)  +  nightly + build-std (ship)  +  wasm-pack (bundler target)
beat-lang       npm workspaces (own package-lock), Langium 4, vitest
ride            npm, Node ≥ 22, Langium 4.3, vitest; runtime = cargo, zero deps
```

One library repo would have to choose one JS package manager, or keep two.

---

## 6. What a new user meets today — the shortest path to one road on screen

1. Add `@repo/wasm-engine` and `@repo/engine-binding` (workspace-only; both `private`).
2. Configure the bundler: a wasm plugin, a raw-text rule for `.glsl`, TS transpilation of the binding (§4 d).
3. Get a config. Either hand-write an untyped `EngineConfig` (polyline + elevation strings, encoded with
   Google's polyline codec and the studio's elevation codec), or run the studio and export a `.bin`.
4. `await import(".../core")`, then `Engine.from_config_bytes(bytes)`.
5. `new SceneRenderer(canvas, engine)`; decode each atlas with `premultiplyAlpha: "none"`,
   `colorSpaceConversion: "none"`; call the four `set*Atlas` methods.
6. Write a rAF loop. Do the three-call seek ritual (§4 f). Call `renderer.render(ts)`.
7. On an error, read a code, then look for its meaning in the studio source.

Steps 2, 3, 6 and 7 are where the developer experience is lost.

---

## 7. Decisions owed — Tiger's, not Claude's

Five forks. Each names its cost. None is resolved here.

**F1 · The language boundary** (the successor's aspect A). Narrowed by G1 (2026-11-27): the language
describes **scenery and text only**. The road, lanes and fields are not language. Still open: how the
language reaches the engine. Three shapes:

| Shape | What it means | Cost |
|-------|---------------|------|
| ① Front end only | ride / the successor compiles *down to* today's config: keyframes, springs, EXPR strings. Engine unchanged. | Two expression languages stay, with different precedence (§3). The successor drops springs, so lowering may not be exact. |
| ② Engine links `ride-runtime` | The Rust bytecode evaluator becomes a crate the engine depends on. Evaluation stays inside WASM, on the one per-frame seam. | Conflicts with ride's `wasm-backend` plan, which retires `runtime/`. Needs the bytecode wire format that does not exist yet. Wire version bump. `expr.rs` retires. |
| ③ One wasm module per program, called from JS | ride's `wasm-backend` direction (option B). | A second per-frame data path beside the engine's buffers (Core Principle 1). Its call cost is **not measured**: it depends on the wiring (one call per property, one batch per frame, or a wasm-to-wasm import). The successor record already asks: "the engine must call a module each frame under wasm option B. Which gives way?" (`docs/beat-successor/README.md` §8). |

**Cross-cutting warning:** ride's `wasm-backend` RFC is `proposed` and waits for T3
(`~/works/ride/.claude/tasks/_index.md`). If it is approved first, it moves ride toward ③ before F1 is
decided.

**F2 · Repo shape.** The library goes *into* `~/works/ride`, or into a new repo with ride as one package,
or ride stays separate and the library depends on a published ride. Cost of "into ride": ride's README and
CLAUDE.md say "This is not an animation system and not a renderer", so its identity and its write-set
legend change. ride uses npm + Node 22; the monorepo uses bun.

**F3 · Scope.** Engine core + binding are certain. Open: scroll-ride (pure, zero-dep, used by both apps);
the studio config SDK (811 lines — without it a user hand-writes an untyped config); beat-lang (keep,
replace, or freeze); the React hook. Decided: speed zones and stops stay out (see the top of this file).
Still open: the rest of scroll-ride (the scroll → speed model, transport, anchors, departure).

**F4 · Artifact shape.** Prebuilt `.wasm` (the nightly build stays inside the library's CI); new names for
the `studio`/`core` flavors; `--target bundler` (needs a consumer wasm plugin) or `--target web` (explicit
`init()`, no plugin); GLSL inlined at library build time; npm only, or npm + crates.io (crates.io makes
§4 l matter).

**F5 · Who owns the host loop and the position.** The library ships primitives only (today), or a thin host
on top (mount a canvas, load assets, one per-frame call). Inside this fork: one owner for position
(the engine's integrator or the seek ritual, §4 f), and whether the clear colours become config.

**Out of scope until F1–F4 settle:** compatibility of the committed `.bin` files (wire v4) across the move.

---

## 8. How each number was measured (2026-11-27)

| Number | Method |
|--------|--------|
| line counts | `wc -l` on the named files |
| 358 Rust tests | count of `#[test]` + `#[wasm_bindgen_test]` attributes in `wasm-engine/src` + `tests/` (a grep, not a test run) |
| scroll-ride 144 tests | count of lines matching `^\s*(test\|it)\(` in `tests/ride.test.mts` (grep) |
| ride 107 tests | quoted from `~/works/ride/docs/09-roadmap.md` (their measurement, 2026-10-04); not re-run |
| 7 files cite `Tiger` / `.claude/` | `grep -rl "Tiger\|\.claude/"` over `wasm-engine/src`, `engine-binding/src`, `scroll-ride/src` |
| JS surface | read from the generated `dist/wasm_engine.d.ts` and `dist-core/wasm_engine.d.ts` (built 2026-08-23; not rebuilt) |
| commits since 2026-06-01 | `git log --since=2026-06-01 --oneline -- <path> \| wc -l`: wasm-engine 73 · engine-binding 30 · scroll-ride 7 · beat-lang 7 |
| ride grammar has no successor forms | `grep` of `src/ride.langium` for `map`, `with`, `object`, `input`, `initial` — no grammar rule matched |
| `aggregateToEngineConfig` has no production caller | `grep` over `apps/` + `packages/`: only `test/beat-to-engine-config.test.ts` and `vitest.config.ts` |

---

## 9. The layers, counted

**One scene passes through 12 representations from source to pixels.** Each arrow below is code that
someone maintains.

```
 #   representation                    owner                    file / kind
 ──  ────────────────────────────────  ───────────────────────  ─────────────────────────────
 1   .beat text                        author                   apps/resume/beats/*.beat
 2   Langium AST                       beat-lang                in memory
 3   CompiledObject[]                  beat-lang                in memory (TS objects)
 4   RoadProject JSON                  beat-lang CLI → studio   file (+ hard-coded GPS road)
 5   studio store                      apps/studio              in memory (zustand)
 6   EngineConfig JS object            apps/studio adapter.ts   in memory (untyped to WASM)
 7   EngineConfig Rust structs         wasm (studio flavor)     in memory, validated
 8   X2 bytes                          wasm encoder             file (.bin, committed)
 9   EngineConfig Rust structs again   wasm (core flavor)       in memory, validated again
 10  Engine state                      wasm                     track samples, triggers
 11  Float32Array views                wasm → binding           per frame
 12  GL draw                           engine-binding           pixels
```

Layers 1–8 are authoring. Layers 8–12 run in the shipped page.

**One hard fact about the authoring half:** the only producer of a shipped `.bin` is the studio's Export
button (`apps/studio/components/ExportPanel.tsx:127`). No command goes from `.beat` to `.bin` without a
person in a browser GUI.

### Trace A — one shape expression

```
 .beat source ─► Langium AST ─► expr-ir tree ─► simplify ─► printExpr ─► "16*sin(t)^3"   (beat-lang, TS)
                                                                             │  a STRING, inside JSON,
                                                                             │  inside the studio store,
                                                                             ▼  inside EngineConfig
                                 expr::parse ─► postfix ExprProgram  (expr.rs:471, studio flavor, Rust)
                                                     │
                                                     ▼
                                 X2 opcodes in .bin  (config_wire.rs:730)
                                                     │
                                                     ▼
                                 ExprProgram again ─► eval_expr per frame  (expr.rs:574)
```

The expression is **parsed twice, by two parsers in two languages**, with **one print to text between
them**. The two parsers must agree on precedence; §3 shows that ride does not agree with them.

### Trace B — one road

```
 lat/lng/elev points  ─► Google polyline string (1e-5°) + elevation string   (studio clip.ts:147)
                              │  inside EngineConfig, then inside X2 bytes
                              ▼
 polyline::decode ─► (lat, lng) f64 ─► local metres ─► xz_to_segments ─► TrackSegment[]
 (polyline.rs:42)                                       (polyline.rs:143)
```

The road is encoded into a **text codec, inside a binary format**, and decoded in Rust. The engine works in
metres; GPS degrees exist only because the studio authors on a map.

### Where the layers come from

| Layers | Reason they exist | Needed by a library user? |
|--------|-------------------|---------------------------|
| 2–3 | Langium compiler internals | no (internal to the compiler) |
| 4–5 | the studio is the editor, and its file format is the hand-off | no, if the compiler emits the engine input directly |
| 6–7 | the studio flavor accepts a live JS object, for edit-every-keystroke | only for a live editor |
| 7 + 9 | the same structs are built by two paths: JS object (studio) and bytes (core) | one path in would remove one of them; the cost is that a live editor must then produce bytes itself |
| 8 | ship bytes, not JS, to the page | yes (small, fast load) |
| 10–12 | the engine and the renderer | yes |

---

## 10. Per-layer split — "separate, but composable by the developer"

**Tiger's direction (2026-11-27):** split the engine the way `packages/engine-binding/src/passes/` is split,
and make the layers composable at the developer's level. This applies to the WASM engine too.

### 10.1 What the code already shows

```
                 CORE  ── every layer needs it
   config  road: polyline + elevation + lanes  ─►  samples: Vec<TrackPoint>
           (lanes are track data: half_width, divider per sample — track.rs:65-79)
   state   position · time · velocity · paused · aspect
   queries sample(s) · camera_at · visible_window · depth_bounds · camera_basis
           horizon_ndc_y (reads samples + edges, engine.rs:497) · sky_parallax (engine.rs:544)
                 │
     ┌───────────┼─────────────┬──────────────────┬──────────────────┐
    road        field         scenery            text               sky
    emit_into   emit_field_*  emit_scenery_into  emit_text_into     JS only — no Rust state;
    (601)       (1083,1169)   (1232)             (1603)             reads aspect + sky_parallax
                own atlas     own atlas,         own atlas + font
                              time triggers      │
                              └─── both use spring.rs + expr.rs (the F1 seam) ───┘
```

**Measured, in `engine.rs`:** the field, scenery and text emit code read only core state (`samples`,
`position`, `time`, `camera_at`, `visible_window`) plus their own fields. Scenery and text have **no code
reference to each other**; the word appears only in comments. `resolve_prop` (1493) and
`resolve_text_prop` (1567) are twins over the shared spring/expr functions.

So the layers are already independent **in behaviour**. They are coupled **by file layout**: each layer is
spread across the same seven places.

| Layer | config + validator | wire section | state + emit | JS methods on `Engine` | JS pass + GLSL | error codes |
|-------|--------------------|--------------|--------------|------------------------|----------------|-------------|
| road + lanes | `contract.rs` LaneSpan, `track.rs` | `config_wire.rs` polyline, lanes | `engine.rs` emit_into | fill_and_view, max_draw_bytes, dash_anchor | road.ts + 2 | ELEV_MISMATCH, TRACK_EMPTY, lane codes |
| field | `contract.rs` FieldSpan, E1–E5 | fields, fields_atlas | emit_field_* | fill_field_and_view, field_*_ranges, max_field_draw_bytes | field.ts + 3 | E1–E5 |
| scenery | `contract.rs` SceneryConfig, O1–O10 | scenery | set_scenery, emit_scenery_into, time triggers | fill_scenery_and_view, max_scenery_draw_bytes, near_plane | scenary.ts + 2 | O-codes |
| text | `contract.rs` TextConfig, FontConfig | text | set_text, emit_text_into | fill_text_and_view, text_draw_ranges, max_text_draw_bytes | text.ts + 2 | T-codes |
| sky | — | — | — | (sky_parallax is a core query) | sky.ts + 2 | — |

(`scenary.ts` is misspelled — PRINCIPLES §18. A split is the natural moment to rename it.)

### 10.2 What blocks the split today

1. **One struct holds every layer's state.** `Engine` has 30 fields in four groups (`engine.rs:37-160`).
   One function, `from_parts` (`engine.rs:762`), validates and wires every layer.
2. **The wire format is positional.** `encode` writes a fixed sequence: road, lanes, scenery flag, fields,
   fields atlas, text flag (`config_wire.rs:170-197`). One global `WIRE_VERSION` covers all of it. A layer
   cannot be added or left out without a version bump for every layer.
3. **The renderer has a background policy between the passes.** `SceneRenderer.render` clears to ground,
   draws road and field, then paints sky-blue above the horizon with a scissor, then sky, scenery, text
   (`webgl.ts:99-194`). The sky pass needs `groundRows` from that policy. The draw order is hard-coded.

### 10.3 The three axes (each one is a separate decision)

**Axis 1 — source separation.** Needed under every option below.
- A `Core` struct (track + camera + clock) and one struct per layer: `RoadLayer`, `FieldLayer`,
  `SceneryLayer`, `TextLayer`. Each struct keeps its **whole impl in one file**. This follows the settled
  rule (`feedback_whole_impl_one_file_over_by_concern_split.md`): the rule forbids scattering *one*
  struct's impl, and this split makes *new* structs instead.
- As modules in one crate, or as crates in a workspace. Crates make the compiler enforce the boundary:
  a layer crate cannot reach another layer's private items.
- Tagged wire sections: `[tag][length][payload]`, one per layer, each with its own version.
  **Cost:** both committed `.bin` files break. Today only the studio Export button makes a `.bin`
  (§9), so a format change needs a headless encoder (S1/S2) or a manual re-export.

**Axis 2 — shipping the `.wasm`.**

| Option | What the developer does | Cost |
|--------|-------------------------|------|
| M1 · one `.wasm` with every layer | composes at run time | unused layers ship (§10.4 gives the size) |
| M2 · Cargo features → one `.wasm` per chosen set | picks a prebuilt build, or builds one | 8 prebuilt sets (road + any of field/scenery/text), or the developer needs nightly Rust |
| M3 · one `.wasm` per layer | loads only what it uses | each module has its **own linear memory**: no shared zero-copy view, the core code (track, camera) compiles into every module, and core state crosses modules through JS each frame (Core Principle 1). Size not measured. |

**Axis 3 — the developer's API.**
- (i) One engine builds the layers that the `.bin` declares. The developer lists the JS passes.
- (ii) Each layer is its own exported handle, built from `&Core`. The developer composes both halves.

### 10.4 Measurement — each layer's share of the shipped core `.wasm`

Built on 2026-11-27 with the ship recipe (nightly, `-Cpanic=immediate-abort`, build-std, core flavor), then
wasm-bindgen 0.2.125 `--keep-debug` and wasm-opt v117 `-Os -g`. Without names the result is
**144,469 B, byte-for-byte the size of the shipped `dist-core` file**, so the named copy has the same code.
Bytes are grouped by function-name pattern (twiggy). This is **raw** size, not brotli.

| Group | Raw bytes | Share |
|-------|-----------|-------|
| construction (`from_config_bytes`, every layer inlined into one function) | 41,164 | 28.5% |
| Rust runtime (allocator, libm, generic sort, glue) | 31,564 | 21.8% |
| text | 19,537 | 13.5% |
| scenery | 14,969 | 10.4% |
| road + lanes | 10,763 | 7.4% |
| field | 10,588 | 7.3% |
| animation (spring + expr + their wire readers) | 7,255 | 5.0% |
| core (track, camera, clock, wire reader) | 6,251 | 4.3% |
| other | 2,387 | 1.7% |

**Reading:** field + scenery + text + animation are **at least 52 KB raw (≈ 36%)**. This is a lower
bound, because their construction code is inside the 41 KB blob and cannot be split by name. Each layer
also carries its own monomorphized stable-sort copies (≈ 3–6 KB per sorted type), and these are counted in
that layer's row. The exact per-layer numbers need a feature-gated build, which is Axis 1's first step.

### 10.5 Invariants the library must keep (not the developer)

- **Draw order is a correctness rule.** Ground clear → road → field → sky overpaint → sky → scenery →
  text. The blended passes depend on it. If list order = draw order, the rule falls on the developer.
  Alternative: each pass declares a slot, and the composer sorts.
- **A view stays valid only if no layer allocates during `fill`.** Today every buffer is sized at
  construction. A layer added later could grow WASM memory and detach a view that another pass took
  earlier in the same frame. Rule: "sized at construction; `fill` never allocates".
- **GL state contract.** Scenery, text and sky restore `BLEND`, `depthMask` and `SCISSOR_TEST`
  (`scenary.ts:197-215`, `text.ts:185-211`, `sky.ts:77-99`). Road and field change none of these.
  **Gap:** every pass calls `enableVertexAttribArray` and no pass disables it. A different pass order may
  leave an enabled attribute that points at another pass's buffer. **Not verified** — test it before
  calling the passes order-free.
- **Fail loud on a mismatch.** A `.bin` section whose layer is not in the build is an error code, never a
  silent skip (Core Principle 3).

### 10.6 Safety gate for any split

Before the first edit, record the `fill_*` output for `home.bin` and `track.bin` over a sweep of positions
at HEAD. Every later step must reproduce it byte for byte (Core Principle 13). The only allowed change is
the wire format itself, which is re-checked by decoding to equal `EngineConfig` values.

---

## 11. The studio as a preview — what moves out of it

**Tiger's decision (2026-11-27):** "studio should act as a quick preview and beat-lang friendly. It is not to
be a bottleneck or obstacle to authoring."

### 11.1 The authoring loop today

```
 edit .beat ─► watch.mjs ─► RoadProject JSON on disk ─► (person) studio file input ─► loadProject ─► preview
               (watch.mjs:1-30)                         ExportPanel.tsx:171, 255     store.ts:278
 the road:  paste a polyline string + an elevation string into the studio (ImportPanel.tsx:17-58),
            or take the GPS clip hard-coded in compile.mjs:59,142
 the .bin:  only the studio Export button (ExportPanel.tsx:127)
```

A person stands in the loop twice: once to load each compile into the studio, and once to export each `.bin`.

### 11.2 The loop after the decision

```
 source (.beat / successor)  ─► compiler CLI, watch mode  ─► track.bin  ─► apps/resume  (bytes only)
        ▲    (headless; no person)                            │
        │                                                     └─► studio PREVIEW: reloads on save,
        └──────────────── edit ──────────────────────────────────   shows diagnostics, scrub + transport
```

The library path becomes: source → AST → IR → bytes → engine → views → GL. That is 7 representations
instead of the 12 in §9. Gone: RoadProject JSON, the studio store, the `EngineConfig` JS object, and the
second build of the Rust structs (the JS-object path, `decode.rs`).

### 11.3 What the studio owns today that authoring still needs

The beat grammar covers objects and signs only (`beat.langium:339, 543`). It has no form for these:

| Data | Owner today | Where it can go |
|------|-------------|-----------------|
| the road (GPS clips, trim, cut, rebase) | `apps/studio/lib/clip.ts`, `ImportPanel.tsx` | a form in the language, or a data file that the source imports |
| elevation | `apps/studio/lib/elevation.ts` | with the road |
| lane spans | `LanesPanel.tsx`, `lib/lanes.ts` | the language, or the road file |
| field spans + field atlas grid | `FieldsPanel.tsx`, `lib/fields.ts:43` | the language, or a layer config file |
| sprite atlas grid | `lib/objects.ts:166` | the scenery layer's config |
| font glyph table | `lib/font.ts:40,62` + `public/minecraft_fnt.json` | the text layer's config |
| error code → message | `lib/errors.ts:4` | the library (each layer owns its codes) |
| `.bin` export | `ExportPanel.tsx:127` | the compiler CLI |

### 11.4 Forks this decision opens

- **G1 · Where the road is written.** **Decided: a separate file.** Still open: GPS degrees or metres
  (S4 in §9).
- **G2 · Where the encoder lives.** The compiler must write bytes with no person in the loop.
  (a) A TypeScript encoder in the compiler: a second codec beside the Rust decoder, held equal by
  round-trip tests per layer. (b) The compiler calls the Rust encoder compiled to WASM, in a tooling build
  that keeps `decode.rs` out of the shipped engine. (c) The compiler writes JSON, and a Rust CLI encodes it.
- **G3 · How the studio previews.** (a) It watches the compiled `.bin` and reloads. It needs only the
  bytes path, and diagnostics stay in the terminal. (b) It runs the compiler in the browser and shows
  diagnostics beside the preview. beat-lang already has a resolver seam for "a future browser editor with
  no disk at all" (`compile.mjs`, the `BeatCompileOptions` comment).
- **G4 · The studio's edit panels.** **Decided: read-only.** The studio MUST take beat-lang input as the
  primary and only source of truth.

This decision also gives direction to the successor's open aspect B: "The success test is the
edit-to-see loop" (`docs/beat-successor/README.md:53`).

### 11.5 What G1 and G4 imply

**The input set becomes two kinds of file, and nothing else is authored:**

```
 scene.beat  ──(scenery + text only; places things by s, in metres along the road)
      │ names? ──► road file  (road + elevation; lanes? fields?)          ← G1
      ▼
 compiler CLI ─► track.bin ─► apps/resume
      │
      └──► studio: opens the .beat (+ its road file), compiles, previews.
                   Panels show the compiled result, read-only. Timeline + transport stay
                   interactive (they control playback, not content).
```

- **The current grammar already fits G1.** It has objects and signs only (`beat.langium:339, 536-544`).
  It refers to the road only through `s`. The one piece of road inside beat-lang is the GPS clip
  hard-coded in `compile.mjs:59,142`; that becomes the road file.
- **The RoadProject format stops being a source.** `serializeProject` / `parseProject`
  (`apps/studio/lib/project.ts`) and the JSON import in `ExportPanel.tsx:171` have no authoring role left.
- **G4 narrows G3.** The studio's input must be the `.beat` source, not a JSON or a `.bin`. Two shapes
  remain: (a) compile in the browser (Langium runs there; file access needs the File System Access API
  or a server); (b) the studio's own local server reads the files from disk, compiles, and pushes each
  result to the page. The studio is an internal tool (`project_apps_roles.md`), so it runs locally.
- **The existing road data can be recovered.** Today the roads exist only inside `home.bin`,
  `track.bin` and studio project files. `config_wire::decode` returns the polyline, elevation, lanes and
  fields from a `.bin`, so a one-time extraction can write the first road files.

**Still open from G1 and G4:**
- **H1 · Where lanes and fields go.** **Decided: the road file.**
- **H2 · Where the sprite atlas grid and the font go.** A beat file names a sprite by cell index
  (`CellRef`, `beat.langium:536`), but the grid (8 × 8, 1024 px) is a studio constant
  (`apps/studio/lib/objects.ts:166`). The font is `apps/studio/public/minecraft_fnt.json`. With beat as
  the only truth, the compiler must reach both without the studio.
- **H3 · How the source finds its road.** **Decided: two files, given side by side.**
