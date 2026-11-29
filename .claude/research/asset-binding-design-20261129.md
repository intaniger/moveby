# Research — binding assets from TypeScript to `scene.moveby` (2026-11-29)

> **Purpose.** Tiger removes two forms from the `scene.moveby` sketch: `camera { … }` and
> `asset tree = cell(17) { … }`. moveby keeps the calculation of each object property, in the `object`
> form, whose values are ride. Assets move to TypeScript: the page declares them with one function from
> `@i7r/moveby`, and `scene.moveby` binds them by name — the way a CSS class binds to HTML.
>
> **The requirements, Tiger's words.** "let an asset programmable and dynamic at runtime" ·
> "separation of concerns" · "give an ease of mind to developer … Eliminates an approach that require
> developer to do 'more' thing when an object being added. For instance, they have to add script to
> `scene.moveby` and add a new record in TypeScript side." · one asset serves many objects; an object
> belongs to one asset; a rare case may want an object to switch assets over time, and the design must
> leave a workaround.
>
> **Method.** Read the Quick Start sketch (2026-11-28 state), `scene-grammar.md`, `lib-world-objects.md`,
> `scene-wasm-handoff.md`, `moveby-build.md`, `lib-package.md`, decisions 24, 30, 32, 41, 46, 55, and the
> shipped `packages/engine-binding/src/scene.ts`. Nothing is built and no RFC is edited. §9 holds the
> three forks; Tiger's answers fold in when they come.

---

## In short

1. The binding is **by name, declared in the scene**. `assets { tree, grove }` states the names;
   `object tree_1 = tree { … }` binds one; the page hands `asset("tree", { … })` to `loadTrack`. The
   build checks every binding against the block; `loadTrack` checks the records against it. Both fail
   loud (`SCENE_ASSET`). This is the CSS model with one deliberate difference: HTML fails soft on an
   unknown class; moveby fails loud.
2. The two inputs become symmetric, and the scene declares both: `state { position, time }` for the
   per-frame numbers, `assets { tree, grove }` for the looks it binds. The page fills both. The track
   records both schemas: STATE lists the field names, the ASSETS list records the declared names. Tiger
   proposed the block on 2026-11-29.
3. The ergonomics rule holds: **TypeScript never lists objects. It lists looks.** Adding an object is one
   block in the scene. Adding a look is one line in TypeScript. No fact lives in two places.
4. The scene file becomes portable across looks: the same scene with a different asset list is a reskin,
   the way the same HTML re-skins under a different stylesheet.
5. The rare asset switch needs no feature: two objects that share their place through named functions,
   one hidden by `scale = 0` (legal, decision 36). A TS-side cell swap covers the same-look case.
6. **Fork 1, decided:** the camera has **no form**. Two optional ride functions, `camera_x` and `camera_y`, under the scene's existing `<name>_<property>` joining rule; absent names take the defaults (decisions 25–27); one build rule catches a `camera_`-prefixed typo.
7. Decided in the answers to Forks 2 and 3: an asset's size is numbers on the record, mutable between frames; `atlas.json` stays as decisions 46 and 55 have it, and the cell check runs at load against the grid the track already carries.
8. **Fork 5, decided:** `text("HELLO")` stays inline — the one string and the one call in the grammar, justified as per-object content, like `x = 12`. The sign's colour is the new open item (§9, Fork 6).

---

## 1. The words in this document

| Word | Meaning here |
|------|--------------|
| asset | one look the page declares: an atlas cell block, a size, a name |
| record | the object `asset()` returns; mutable between frames |
| placed entry | one object's static row in the track's SCENERY section |
| bind | the name in an `object` block resolving to one asset record |
| the scene | one `scene.moveby` file |
| the page | the TypeScript program that owns state, assets and the canvas |
| reskin | the same scene drawn with a different asset list |

---

## 2. The analogy, and where it breaks on purpose

| CSS / HTML | moveby |
|------------|--------|
| `.tree { … }` in a stylesheet | `asset("tree", { cell: 17, width: 2, height: 3 })` on the page |
| `<i class="tree">` in the markup | `object tree_1 = tree { x = …, scale = … }` in the scene |
| an inline `style` | the object block's property expressions |
| two elements share one class | many objects place one asset (decision 30, unchanged) |
| swap the stylesheet, keep the markup | give `loadTrack` a different asset list: a reskin |
| toggle a class at run time | mutate the record on the page between frames |
| an unknown class is silently unstyled | **an unknown name stops the load and says the name.** |

The last row is the one deviation, and it is deliberate (Core Principle 3). HTML can afford a silent
no-op; a renderer that drops an object in silence garbles the picture instead.

---

## 3. The shape after

The scene file holds only calculations. No camera form, no asset form.

```
// scene.moveby — decided shapes
state { position, time }
assets { tree, grove }        // the names this scene binds; the page supplies the records

let ramp x a b = clamp((x - a) / (b - a), 0, 1)

let camera_x = 0                          // optional; absent means the default
let camera_y = 2

object tree_1 = tree {
  x = 12, y = 0, z = 20, yaw = 0, pitch = 0, roll = 0,
  scale = 1 + 0.2 sin(7.854 time)
}

object hello = text("HELLO") {
  x = 0, y = 6, z = 50, yaw = 0, alpha = 1,
  height = 3 ramp(position, 20, 35)
}
```

The page declares the looks and hands them in with the track:

```ts
import { loadTrack, asset } from "@i7r/moveby";

const track = await loadTrack(trackBytes, sceneBytes, {
  assets: [
    asset("tree", { cell: 17, width: 2, height: 3 }),
    asset("grove", { cell: 24, width: 6, height: 4, cols: 2, rows: 2 }),
  ],
});
```

`asset()` is the one function. Its record:

```ts
interface Asset {
  readonly name: string;
  cell: number;        // the atlas cell at the block's top-left
  cols: number;        // the block's span, default 1 (decision 41's defaults move here)
  rows: number;
  width: number;       // metres; mutable between frames
  height: number;
}
```

`text("HELLO")` stays an object kind in the scene. A sign has no asset. The font stays with the
`text()` layer, where the image already lives.

### Two schemas, declared by the scene; filled by the page

```
 the scene declares            the page supplies                the track records          the check
   state { position, time }     draw({ position, time })         STATE: the field names     each draw (STATE_FIELD)
   assets { tree, grove }       loadTrack(…, { assets })         the ASSETS name list       once at load (SCENE_ASSET)
```

Both schemas live at the top of the scene file, so the file says on its first two lines what a page must
supply. State flows through `scene.wasm`. Assets never do: ride has no records, so an expression cannot
read one. Assets flow beside the scene, straight to the engine's card build, which joins each object's
seven numbers to its asset's cell and size — the join today's emit already makes (`world_size · scale`).

---

## 4. How the binding resolves

### The shape: declared in the scene, resolved at load

1. The scene declares the names it binds, at the top, the way it declares its state fields:

   ```
   assets { tree, grove }
   ```

   At most one block, before the first `object` (the one-`state` precedent). Names only — no cell, no
   size, no span: the data stays on the page.
2. The binding slot stays a plain identifier, and the build can now check it: every `object`'s kind must
   be in the declared set — else `SCENE_ASSET`, with `file:line`. The block is demanded exactly when an
   object binds an asset; a scene of only signs needs none. Two more build checks: no duplicate name in
   the block, and a declared name must not collide with a `let` or an `object` name (`SCENE_NAME`).
3. The build records the declared names in the track, beside the SCENERY placed entries (which keep the
   name each object binds). The block lowers to nothing — names, like `state` fields, add no ride
   function.
4. `loadTrack(track, scene, { assets })` checks, before any frame:
   - every declared name has a record — else `SCENE_ASSET`, naming the name (the `LAYER_UNLISTED`
     precedent). The page cannot forget one;
   - records for names the scene did not declare are ignored — the state-keys precedent (decision 9: the
     TypeScript type rejects them in page code, and a runtime check would allocate each frame);
   - no two records share a name — else `SCENE_ASSET` with both (the `LAYER_DUPLICATE` precedent);
   - every record's numbers are finite, and its size is not below 0 — else `SCENE_VALUE` (decision 36;
     `lib-world-objects` already tests an asset size of −1);
   - every record's cell fits the sprite grid the track carries — else `SCENE_ASSET`, naming the asset
     and the cell.
5. The library resolves each declared name to its record once, at load. The card build reads the record
   each frame, so a page-side mutation takes effect at the next `draw()`. Mutating during a draw is
   read-as-found; the contract says changes land on the next frame.
6. The sprite grid stays where decisions 46 and 55 put it: in `atlas.json`, baked into the SCENERY
   section of the track by the build, exactly as the engine's wire carries it today. `scenery()` keeps
   only the image, as shipped. `atlas.json` keeps the sprite grid, the field tiles and the font.

An asset declared but never bound is legal, like an unused CSS class — the page still supplies its
record, because the scene declared it. No diagnostic.

### The build's blind spot — closed by the block

An earlier draft of this document passed the page's TypeScript module to the build as a validation
input, because the build could not see the names. The block makes that unnecessary: the scene itself
declares the names, so `moveby build` checks every binding with no TypeScript input, and its command
line stays three files. What the tools still cannot see is the records' data — only the studio needs
that, to draw (Fork 4).

### The two shapes that lose

| Shape | Why it loses |
|-------|--------------|
| **Early binding**: the build reads the records and bakes cells into the track | The asset stops at build time. No runtime change, no reskin — objective 1 fails. |
| **Data in the scene header**: `asset tree = cell(17) { width = 2, height = 3 }`, the Quick Start's rejected form | The look's data belongs to the page, which can change it at run time. The scene declares the name only — the same schema/data split as `state`. |

---

## 5. The ergonomics ledger

The invariant: **one fact, one home; adding a thing touches one place.**

| The developer does | Places touched | Where |
|--------------------|----------------|-------|
| adds one more object of a declared look | 1 | one `object` block in the scene |
| adds a new look | 2 — honest | one name in `assets { … }` (scene) and one `asset(…)` record (page). The scene declares, the page fills — the same split as a state field. |
| changes how objects move | 1 | the scene's expressions |
| changes a look at run time | 1 | the record on the page |
| reskins the whole scene | 1 | swaps the asset list; the scene keeps its declarations and objects |
| renames a look | 2, then the build finds the rest | the declaration and the record; every stale binding fails the build with `file:line` |

The TypeScript side still never mirrors the scene's objects. It holds one record for each declared
name — a small, shared vocabulary of looks — and grows only when the scene declares a new one.

The price: a name lives in two places, the declaration and the record, so a typo on either side is an
error rather than a silent miss. The build catches the binding side with `file:line`; the load catches
the record side. The payoff is the same one the state schema bought: read the top of the file, know
everything the page must supply.

---

## 6. The rare case: one object, two assets over time

The cardinality stays: an object belongs to one asset. Two workarounds cover the rare case, with no new
machinery.

**Workaround A — two objects, one place, one switch.** The place lives in named functions, so it has one
home; the switch lives in one function too:

```
let spot_x   = 12
let spot_z   = 20
let summer   = season() < 0.5          // the page owns `season` as a state field

object tree_green  = tree      { x = spot_x(), y = 0, z = spot_z(), …,
                                 scale = if summer() then 1 else 0 }
object tree_snow   = tree_snow { x = spot_x(), y = 0, z = spot_z(), …,
                                 scale = if summer() then 0 else 1 }
```

`scale = 0` hides a card legally (decision 36). The cost: two cards and two sets of values each frame,
and two `object` blocks where the author thinks of one.

**Workaround B — swap the sprite under the asset.** When the two looks share a size, the page mutates
`tree.cell = 24` at the switch. Zero scene changes, zero extra cards. The cost: the two looks must share
the block span, and the switch is page logic, not scene logic.

**Considered and rejected: an asset reference as a per-frame value.** Ride computes numbers, so
`asset_id` could be one. It makes an object's kind dynamic, which breaks the fixed per-object export
list, the load-time checks, and the card build, to save what Workaround A already does. The cost is not
worth one rare case.

---

## 7. What this changes

| Where | Change |
|-------|--------|
| `scene-grammar.md` (proposed) | `CameraBlock` and the `asset` data form leave; `assets { … }` returns as a name-only schema block. `ObjectDecl`'s target is a declared name or the inline `text("…")` call; there is no camera kind. Build checks: `SCENE_ASSET` (a kind not in the block, a duplicate name in the block), `SCENE_NAME` (collisions, and the `camera_` prefix rule), `SCENE_PROPERTY`, `SCENE_POSITION`. Two moveby keywords: `object`, `assets`. |
| decision 24 | amended: the `object` block is the one block form. A block's kind is an asset name, `text("…")`, or `camera`. The camera and asset forms leave moveby. |
| decision 30 | mostly survives: one look, declared once, before any object uses it; an object sizes only by `scale`. The declaration moves to TypeScript, and its size becomes numbers (Fork 2, answered (a)); "the asset's size can be an expression" dies. |
| decision 41 | survives with a new home: `cols` and `rows` default to 1 in `asset()`. |
| decisions 46, 55 | unchanged (Fork 3, answered (b)): `atlas.json` keeps the sprite grid, the field tiles and the font, and the build bakes the grid into the track. |
| `lib-world-objects.md` (**in flight** — Phase 2 merged in `cc13c69`, Phase 3 begun) | the per-asset table leaves the SCENERY section: its cell and span move to the page record, the grid stays; placed entries carry the declared **name**, not the `u16` index; O12 and O13 move from `validate_scenery` to `loadTrack`. **Collision to schedule:** `cc13c69` built `SceneryAsset` (cell, span) and the `u16` join into the track. Folding this design reworks the SCENERY wire section and the checks — do it before the wire hardens further. |
| `scene-wasm-handoff.md` (proposed) | the track records the declared asset names. `loadTrack(track, scene, { assets })` checks the records against that list — every declared name has a record, undeclared extras are ignored — plus `SCENE_VALUE` and the cell check. The fill carries object properties and the camera offsets only. |
| `moveby-build.md` (proposed) | the inputs stay three files. The build validates every binding against the scene's own `assets { … }` block — no TypeScript input — and never bakes a record. |
| `lib-layer-composer.md` (implemented, awaiting T8) | `loadTrack` gains an options argument. The six layer factories and the passes stay as shipped. |
| the studio | it can no longer preview a scenery scene from two files. It needs the page's asset module as a third input. On a local server (G3) it can load a TypeScript module, at the cost of a TS loader, or take a JSON manifest the module exports (Fork 4). |
| the Quick Start sketch | the scene example, the lowering picture, the studio section, "Decided so far" rows 2, 3, 21, 24, 25 and the three-input picture change. |

Not touched: decision 34 (yaw clockwise), 35 (signs get yaw), 36 (fail loud), 38 (the sign's `height`),
39 (every property required), 40 (a property may read another), the fill choice (42), the card join
(`world_size · scale`).

---

## 8. Consequences worth naming

1. **The track is no longer self-contained for scenery.** A track whose SCENERY section has entries, plus
   no asset list, stops at `loadTrack`. That is the same shape as a field track without its atlas today,
   and it is loud, so it holds.
2. **The studio's "scene file is the only source of truth" sentence becomes false.** The scene is the
   only source of truth for placements and motion; the page is the source of truth for looks.
3. **A page in plain JavaScript** gets no type help for asset names. The load check covers it, the same
   way `STATE_FIELD` covers an untyped state record.
4. **Assets are data, not a layer.** They go to `loadTrack`, which owns the track-to-page checks, not to
   `createScene`, which owns the GPU. The alternative — an `assets()` entry in the layer list — would
   make a data list look like a draw stage.
5. **`repeat` objects** (the road-frame corpus's stamped ranges) are not covered by placed entries today;
   this design does not change that.

---

## 9. The forks — answers of 2026-11-29

### The assets block. **Decided, 2026-11-29 — Tiger's proposal.**

Tiger added the block himself: declare the names at the top, `assets { tree, building, … }`, and bind
them below, `object <name> = tree { … }`. It is the `state` schema pattern applied to looks, and it
changes three things:

- **The build checks bindings with no TypeScript.** The earlier draft (kept as history in git-less form
  here: §4's "blind spot" note) passed the page's module to the build for names. The block supersedes
  it: the scene declares the names, so a dangling binding fails at the build with `file:line`, and the
  build's command line stays three files.
- **`loadTrack` can demand a record for every declared name.** The page cannot forget one; extras are
  ignored, the state-keys precedent.
- **The ledger's "adds a new look" row becomes 2 places** (declare + record), and `assets` becomes the
  second moveby keyword, after `object`. Both costs accepted with the proposal.

Fork 4 narrows to the studio: the build needs no TypeScript any more; only the studio needs the records'
data, to draw.

### Fork 1 — the camera. **Decided (a), 2026-11-29: no form.**

The object-form design (`object camera = camera { … }`, fixed name, kind binds to the route) was
rejected in review: "It seems magic, extraordinary, and not generic." The decided shape is two optional
ride functions under the scene's existing name-joining rule — the same `<name>_<property>` rule every
object's lowering already uses. The camera is a virtual object with no block:

```
let camera_x = 0
let camera_y = 2
```

- Absent names take the defaults (0, the camera height; decisions 25–27). Present names become two
  exports, checked at load like every export.
- One build rule closes the typo hole: a function name prefixed `camera_` must be `camera_x` or
  `camera_y`, else a `SCENE_NAME`-style diagnostic. Without it, `camer_x` would compile and the camera
  would silently fall back to the default.
- Each is a ride expression and may read `state`: `let camera_x = 3 sin(0.1 time)` leans into a curve.

Costs, accepted with the decision: two names live by a prefix convention, and the guard for the prefix
is one more build check. (c) state fields was rejected: a static camera would make the page pass two
numbers per frame, and a dynamic one puts JavaScript in the per-frame path, against the one-fill choice
(decision 42).

### Fork 5 — the sign's kind. **Decided (a), 2026-11-29: keep the inline call.**

After the assets moved to the page, `text("HELLO")` is the one string and the one call left in the
grammar — the same "extraordinary" family Tiger named in the camera. Decided to keep it. The string is
per-object content, like `x = 12` is; a one-off sign — the corpus's common case, 82 signs, essentially
all one-off — costs one place. ride's grammar stays untouched; moveby's grammar keeps exactly one string
and one call.

Costs, accepted with the decision: the call is the one exception to an otherwise all-names grammar, and
it leaves the sign's colour without a home — Fork 6. ((b) page records — full uniformity, runtime-mutable
text — lost on its ergonomics cost: every sign would cost two places. (c) both forms lost on
one-word-per-meaning.)

### Fork 6 — the sign's colour. **Open.**

`scene-grammar`'s property list for a sign (`x, y, z, yaw, alpha, height`) has no colour, but the TEXT
section carries one, and the corpus sets it (163 `SIGN` lines, colours like `(1, 0, 0)`). Options:

| Option | Cost |
|--------|------|
| three per-object properties (`red`, `green`, `blue`), each a ride expression | three exports per sign for a value that is almost always static |
| one packed number (`tint = 16711680`), exact in `f32` below 2²⁴ | unreadable at the call site |
| stay out of the scene for now: every sign draws its default colour; add a form when a scene needs colour | the corpus's coloured signs lose their colours in a port |

### Fork 2 — answered (a).

An asset's `width` and `height` are numbers on the record, mutable between frames; size animation is the
object's `scale` expression. Decision 30's "the asset's size can be an expression" dies. The
2-per-asset value slots of `lib-world-objects` survive, filled from the records each frame.

### Fork 3 — answered (b).

`atlas.json` stays as decisions 46 and 55 have it. The sprite grid reaches the library through the
track's SCENERY section, so `loadTrack` checks each asset's cell against the grid at load, beside the
name check. `scenery()` keeps only the image, as shipped.

### Fork 4 — the tools' view of TypeScript. **Narrowed to the studio.**

The assets block (above) removed the build's need for TypeScript: bindings are checked against
`assets { … }`. What no tool can see without reading the page's module is the records' **data**, and
only the studio needs that, to draw. Open question for the studio design: a TypeScript loader in Node
(`jiti`, `tsx`), or a `moveby assets` command that lowers the module to a JSON manifest.

---

## 10. Sources

**Tier 3 — read on 2026-11-29.**

- The Quick Start sketch (Tiger's attachment; the 2026-11-28 state): the scene example, the lowering
  picture, the studio section, "Decided so far" rows 2, 3, 21, 25, 30, and the three-input picture.
- `.claude/tasks/`: `scene-grammar.md`, `lib-world-objects.md`, `scene-wasm-handoff.md`,
  `moveby-build.md`, `lib-package.md`, `_library-extraction.md`.
- `~/works/interactive-resume/docs/engine-library/10-decisions.md`, rows 24, 30, 32, 41, 46, 55.
- `packages/engine-binding/src/scene.ts` (the shipped `Layer` union, the six factories,
  `SCENE_ERRORS`, the listed ⇔ declared check).
- `.claude/research/animation-language-gap-20261129.md` (the corpus census this design must carry).
- `.claude/research/spring-animation-declarative-state-based-20260625.md` (why asset motion stays out of
  TypeScript: the closed form lives in the scene).
- Tiger's answers to Forks 1–3, this chat, 2026-11-29. Tiger's answers to Forks 1 (re-opened) and 5,
  and his three review points (validation, the camera, the sign), the same chat, later that day.
- Tiger's `assets { … }` block proposal, the same chat.

**Tree state.** Engine citations in §7 name files, not lines. Code was read at moveby `063e3a5`
(branch `rfc/lib-split-by-owner`); `main` has since reached `66c43b4` (`lib-world-objects` Phases 1–3,
`SceneryAsset` merged). The design's decision citations hold; any engine `file:line` must be re-grepped
before it is relied on. `packages/engine-binding/src/scene.ts` is unchanged at `66c43b4`.
