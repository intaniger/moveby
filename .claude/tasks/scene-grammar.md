# Task: scene-grammar — the `.moveby` scene: ride plus `camera`, `asset` and `object`, lowered to plain ride

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board). -->

> **Paths (decision 54).** `packages/` and `.claude/tasks/` are this repository's (moveby). `apps/`, `docs/`
> and the other `.claude/` files are in `~/works/interactive-resume`, unless a line says otherwise. The
> decision list is `~/works/interactive-resume/docs/engine-library/10-decisions.md`.

## Summary

Tiger decided that a scene is ride plus an `object` form (decision 12), written in `.moveby` files with
moveby's own grammar over ride; ride's grammar does not change (decision 23). The camera, each asset and each
object have one block of `name = value` pairs (decision 24). An asset gives an atlas cell its size,
`asset tree = cell(17) { width = 2, height = 3 }`. A sprite object places an asset by name, and a sign
stays inline as `text("HELLO")` (decision 30). This RFC builds that front end: a Langium grammar that reuses ride's
expression rule, the checks, the lowering of each property to one ride function, and three outputs: the
lowered ride text, `track.d.ts` with `interface SceneState`, and the track sections that declare the
scene (STATE, and the placed entries of SCENERY and TEXT). Compiling the lowered ride to `scene.wasm` is
not in this RFC: it needs ride's many-export change, and `scene-wasm-handoff` does it. The cost: two
grammars that must parse each value the same way. The test plan pins that.

---

## Context

**The decided spelling** ([05-the-language.md](~/works/interactive-resume/docs/engine-library/05-the-language.md)):

```
state { position, time }

let ramp x a b = clamp((x - a) / (b - a), 0, 1)

camera { x = 0, y = 2 }

asset tree = cell(17) { width = 2, height = 3 }

object tree_1 = tree {
  x = 12, y = 0, z = 20, yaw = 0, pitch = 0, roll = 0,
  scale = 1 + 0.2 sin(7.854 time)
}

object hello = text("HELLO") {
  x = 0, y = 6, z = 50, yaw = 0, alpha = 1,
  height = 3 ramp(position, 20, 35)
}
```

**What the build makes** (checked on 2026-11-27 with a session prototype, `lower3.mjs` and
`scene5.ride`; not committed):

```
  asset tree = cell(17) { width = 2, height = 3 }
     ──lower──►  let tree_width = 2   let tree_height = 3     note: tree is atlas cell 17
  object tree_1 = tree { x = 12, …, scale = 1 + 0.2 sin(7.854 time) }
     ──lower──►  let tree_1_x = 12 … let tree_1_scale = 1 + 0.2 sin(7.854 time)
                 note: tree_1 places asset tree
  camera { … }  ──lower──►  let camera_x = 0   let camera_y = 2
```

ride compiled the lowered file and gave, in `f32`: `tree_scale` = 1, 1.2000000476837158,
0.800000011920929 at time 0, 0.2, 0.6; `hello_heightM` = 0, 1.5, 3 at position 0, 27.5, 40 (05-the-language.md, "What the build makes"). That run
also checked `camera_z`, a property that decision 25 later removed. It used the one-block form from
before decision 30, so its names were `tree_scale` and `tree_worldW`. Decision 30 changes the names, not
the expressions. Decision 38 renames `hello_heightM` to `hello_height`.

**ride today** (`~/works/ride`, version 0.1.0, Langium ~4.3.0):

- `grammar Ride` (`src/ride.langium:35`) has the rules `Program`, `Declaration`, `StateDecl`,
  `StateField`, `ImportDecl`, `FunDecl`, `Param`, `Expression` (`:37-66`) and the terminals `NUMBER`,
  `ID`, `STRING` (`:112-114`).
- A program needs `let main = …` (`src/compile.ts:116, 141-147`). Every keyword is reserved:
  `state { then }` fails to parse. Juxtaposition is multiplication: `cell 17` is a product, so the kind
  is written as a call.
- `/** … */` comments on `state` fields are kept by the parser, so they can flow into `track.d.ts`.

**What the engine takes** (`lib-world-objects`): an asset gets 2 values each frame (`width`, `height`), a
placed object 7 (`x, y, z, yaw, pitch, roll, scale`), a placed label 6 (`x, y, z, yaw, height, alpha`). The camera takes
2 (`x`, `y`): its offsets from the route at the state's `position`, with the road's heading
(`lib-route-camera`; decisions 25–27).

**Foundations.** This RFC writes no engine sector. The values it names feed §1/§2 (the world points the
camera projects) through `lib-world-objects`.

---

## Decision

1. **One Langium grammar, `Moveby`, that imports ride's grammar file** and reuses its `StateDecl`,
   `FunDecl` and `Expression` rules. It adds `CameraBlock`, `AssetDecl` and `ObjectDecl`. ride's grammar does not
   change.

   ```
   entry Scene:  (state=StateDecl)? (lets+=FunDecl | cameras+=CameraBlock | assets+=AssetDecl | objects+=ObjectDecl)*;
   CameraBlock:  'camera' '{' props+=Prop (',' props+=Prop)* '}';
   AssetDecl:    'asset' name=ID '=' kind=ID '(' arg=NUMBER ')' '{' props+=Prop (',' props+=Prop)* '}';
   ObjectDecl:   'object' name=ID '=' (asset=[AssetDecl:ID] | kind=ID '(' arg=STRING ')') '{' props+=Prop (',' props+=Prop)* '}';
   Prop:         name=ID '=' value=Expression;
   ```

2. **Only `asset`, `object` and `camera` become keywords.** The kind is an `ID` followed by `(`. The
   checker accepts `cell` with a number in an asset, and `text` with a string in an object. So `cell` and
   `text` stay usable as state fields or function names. An object's asset is a cross-reference, so an
   editor can jump to it.
3. **The checks**, each with a stable code:
   - `SCENE_CAMERA`: no camera block, or more than one.
   - `SCENE_KIND`: an asset kind other than `cell(<integer>)`, or an object kind other than
     `text("<text>")`.
   - `SCENE_ASSET`: an object names no declared asset, an asset leaves out `width` or `height`, or a
     constant `width` or `height` is ≤ 0 (decision 30; today's `contract.rs:731` rule), or `cols` or `rows`
     is not a whole number ≥ 1 (decision 41).
   - `SCENE_PROPERTY`: a property name the block does not have (for example `width` in an object), or the
     same name twice in one block, or a property left out of an object or a sign (decision 39: every
     property is required).
   - `SCENE_NAME`: a lowered name (`<asset>_<property>`, `<object>_<property>` or `camera_<property>`)
     that equals a `let` or another lowered name, or an asset and an object with one name.
   - `SCENE_POSITION`: `state { … }` has no field named `position`. The camera's place along the route is
     that field (decision 26), so every scene must declare it.
4. **Lowering.** Each asset or object property becomes `let <name>_<property> = <its expression text>`; the camera's
   become `let camera_<property> = …`. The expression is printed from its syntax tree, not copied as
   text, so ride's precedence holds by construction.
5. **Outputs** (a pure function of the source; no file system in the core):
   - the lowered ride text;
   - `track.d.ts` with `export interface SceneState { … }`, one `number` field per `state` field, in
     order, with its `/** … */` comment;
   - the STATE section (the field names, in order), the assets, and the placed entries of SCENERY and TEXT
     version 2 (`lib-world-objects`). Each asset lists its cell and the function names of its `width` and
     `height`. Each placed entry lists its asset (or its text) and the function name of each value.

---

## Architecture / Design

### Options considered

| Option | Cost | Verdict |
|---|---|---|
| **A Langium grammar that imports ride's rules (chosen)** | a cross-package grammar import; both grammars share one `Expression` rule | one parse of each value; drift is impossible for the values |
| A copy of ride's expression grammar inside moveby's | none at first | the two copies drift: one text, two values (05-the-language.md, "Cost") |
| A text pre-pass that cuts the blocks and hands each value to ride's parser | no grammar work | error positions and editor support are lost; commas inside calls need care |
| Add `object` and `camera` to ride's grammar | ride's grammar changes | rejected by decision 23 |
| The size in each object (decision 24's one-block form) | none | one cell's size repeats in each object, and two trees of one cell can drift apart; rejected by decision 30 |
| `cell` and `text` as keywords | simpler parse | a scene could not name a state field `text`; ride's tested keyword rule shows the cost |

### The values a block may name

| Block | Properties (all required, decision 39) |
|---|---|
| `camera` | `x` (to the side, along the road's right vector), `y` (height above the route's surface) — decisions 25, 27 |
| `asset … = cell(n)` | `width`, `height`: metres before `scale`, ride expressions (decision 30); `cols`, `rows`: fixed whole numbers, default 1 (decision 41) |
| `object … = <asset>` | `x`, `y`, `z`, `yaw`, `pitch`, `roll`, `scale` |
| `object … = text("…")` | `x`, `y`, `z`, `yaw`, `height`, `alpha` |

---

## Implementation Plan

### Phase 1 — the grammar and the parser

1. Create `packages/moveby-scene` (decision 54). Add the `Moveby` grammar, importing ride's.
2. Parse tests: the Quick Start scene above; a scene whose `state` has only `position`; `state { text, cell }` (the kind
   words stay free); one asset placed by two objects; a value with a call and a comma inside a block (`clamp(a, 0, 1)`).
3. **Test gate (objective):** `vitest` green; the grammar generates with no Langium warning.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:1`.

### Phase 2 — the checks

1. Implement the six checks with their codes and source positions.
2. One test for each code, and one for each rule inside `SCENE_PROPERTY`.
3. **Test gate (objective):** `vitest` green.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:2`.

### Phase 3 — lowering, checked by ride

1. Lower to plain ride. Print each expression from its tree.
2. Test with ride's own compiler and runtime: for each property, compile the lowered file plus
   `let main = <property>()` and evaluate it at the states in the Context table. The results must equal
   the table bit for bit.
3. A precedence test: `y = -x^2`, `y = 2x^2`, `y = 1/2x` lower and evaluate to ride's values
   (05-the-language.md, the precedence table).
4. **Test gate (objective):** `vitest` green.
5. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:3`.

### Phase 4 — the outputs

1. `track.d.ts`: golden test for the Quick Start scene, with doc comments.
2. The STATE section and the version 2 placed entries: a golden byte test, and a round trip through the
   engine's `decode` (via a `cargo test` fixture written by this phase).
3. **Test gate (objective):** `vitest` and the `cargo test` round trip green; `tsc --noEmit` accepts a
   file that imports the generated `track.d.ts`.
4. **Comprehension gate (subjective):** the AI asks one unpredictable ≤3-line question. Tiger must answer
   it correctly to reach `verified:4`.

---

## Requirements

### Functional

- [ ] The Quick Start scene parses, checks, lowers and gives the Context values.
- [ ] Each error has a code and a source position.
- [ ] The outputs are a pure function of the source text.

### Non-functional

- [ ] ride's repository is not changed by this RFC.
- [ ] No value is ever copied as text from source to output; each is printed from its tree.

---

## Non-goals

- **`scene.wasm`.** It needs ride to export many functions (`ride-many-exports`, on ride's board).
  `scene-wasm-handoff` compiles it.
- **The CLI and `--watch`.** `moveby-build` adds them.
- **Editor support** (a VS Code extension). Langium makes it possible later.
- **Following a curved road** from a scene. A later RFC can export the route as ride functions.

---

## Open Questions

*None.* The compiler lives in this repository, as `packages/moveby-scene` (F2, decision 54). The sign's
`height` (decision 38). Every property is required (decision 39). A property may read another (decision
40). `cols` and `rows`, default 1 (decision 41).

---

## Constraints

- **ride's grammar does not change** (decision 23).
- **One word per meaning** (`feedback_one_word_per_meaning.md`): no synonym for a property, and one
  spelling for each form.
- **An API name must not echo the caller's idiom** (`feedback_api_name_must_not_echo_caller_idiom.md`):
  check generated names (`SceneState`) against the page code that uses them.
- **A translator rebuilds trees** (05-the-language.md): never copy beat or engine expression text.

---

## Sub-tasks

**ST1 — the lowered name check.** Build the set of `let` names first. Then add each lowered name. A name
that is already in the set gives `SCENE_NAME` at the property's position, with both positions in the
message.

---

## References

| Topic | File / URL |
|-------|-----------|
| Decisions 7, 12, 23–27 | `docs/engine-library/10-decisions.md` |
| The scene and its lowering | `docs/engine-library/05-the-language.md` |
| ride's grammar | `~/works/ride/src/ride.langium:35-114` |
| ride's `main` rule | `~/works/ride/src/compile.ts:116, 141-147` |
| The record the engine takes | `.claude/tasks/lib-world-objects.md`; `.claude/tasks/lib-route-camera.md` |
| The track sections | `.claude/tasks/lib-tagged-track.md` (STATE tag 6) |
