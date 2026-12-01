# Guide — how the moveby library takes its values from moveby-lang (2026-12-01)

> **For whom.** An agent that works on this repository's Stage C and Stage D rows (`_library-extraction.md`
> §1): `scene-grammar`, `scene-handoff-spike`, `scene-wasm-handoff`, `moveby-build`, `lib-package`. Read
> this before you plan or re-plan one of them.
>
> **Purpose.** Stage C was planned when the language could not deliver itself. On 2026-12-01 the language's
> `wasm-backend` plan reached `implemented`. A compiled scene is now one self-describing WebAssembly module.
> It computes every value of one frame in one call, into its own memory. This guide states what that module
> gives, what the engine takes, how to join the two, and which decisions are still Tiger's.
>
> **Method.** Read the four Stage C RFCs, `lib-world-objects.md`, the asset-binding research, decisions
> 8–61, the engine's value block (`engine.rs`, `layers/scenery.rs`, `layers/text.rs`), and the language's
> `src/wasm.ts`, `src/compile.ts`, `src/index.ts`, `README.md`, `docs/02-language.md` and its plans. Ran
> four probes through the language's built compiler (Node 22.23.5) and timed the resume corpus. §11 holds
> the numbers.
>
> **Pinned.** moveby `main` at `138a995`, no change since the first version of this guide. moveby-lang
> (`~/works/ride`) at HEAD `67cce81`, plus the uncommitted `modules` build in its working tree. `out/` was
> built at 18:03. `src/wasm.ts` changed again at 18:07, because the language's `modules` verification
> stage is still running. Probes A and B (§11) gave the same output on a scratch build of the 18:07 source.
> A line number in `src/wasm.ts` can still move. The function names are stable.
>
> **Limits.** This guide changes no RFC, no board row and no code. It names forks and does not choose
> them (§10). The integration that §7 and §8 describe is a proposal for `scene-wasm-handoff`'s re-plan.
> It is not built.
>
> **Revised 2026-12-01, evening.** Three language plans landed after the first version.
> `inputs-rename` (`410cfa3`): `state` is now `dynamic`, and `static input` is now `using`.
> `nested-inputs` (`7ae59ae`): inputs can be groups (`camera { x, y }`), every object kind is a call
> (`image(moveby.asset.tree)`), `$kind` is a number, and the host table is version 2. `modules`
> (`verified:5`, **not committed**): `import`, `move … as … with { … }`, and a file resolver. This
> revision rewrites every section for those changes. It adds Fork F8, a defect in the language's package
> layout (§10, `lib-package`), and a gather timing (§11).

---

## In short

1. **"ride" is now moveby-lang.** The repository is still `~/works/ride`. The package is `moveby-lang`. The
   grammar is `src/moveby-lang.langium`. Every Stage C RFC still says "ride".
2. **The language already has the scene forms.** `dynamic { … }`, `using { … }`, `out field`,
   `object <name> = <call>(…) { … }`, `WHEN`, `delta` and `interpolate` are built and tested. A scene is a
   plain moveby-lang program. No second grammar and no lowering step are necessary.
3. **One module per scene, with four exports:** `$memory`, `$init`, `$fill`, `$reset`. No imports. No
   export per value. A custom section `moveby.host` (version 2) names every value and every object.
4. **One frame = one `$fill(position, time)` call.** The values land in `out[]`, in `$memory`, one `f32`
   per value. This is decision 42's option (2) and decision 57's `fill`, already built.
5. **Every kind is a call, and the language gives it no meaning.** `image(moveby.asset.tree)` and
   `text("HELLO")` are only tags with arguments. moveby decides which call names it accepts (Fork F8). Key a
   kind by its `name`. Never key it by its `id`: the `id` is the name's index in this program's sorted list
   of kind names, so a new name moves it.
6. **An asset is now a kind argument.** Its value is a number in module memory. Read it once, after
   `$init`, at the word that the host table names (§7 step 5).
7. **The two orders differ.** `out[]` follows the source text. The engine's value block follows
   `[camera 2][asset sizes 2·A][objects 7·O][labels 6·L]`. So the library builds a gather map once, at load.
8. **The engine side is built, except its JS entry.** `set_value_block` is Rust-only (`engine.rs:500`).
9. **The whole resume corpus works at frame rate.** One module of 694 KB, 2,697 values, `$fill` plus the
   gather in about 40 µs median on Node (§11).
10. **The language's built package does not load by its name.** Fix it on the language's board before
    `moveby-build` depends on it (§10, `lib-package`).
11. **Eight forks are Tiger's** (§10). The largest: where the placed rows come from (F3), how an asset
    value is bound (F2), and which call names moveby accepts (F8).

---

## 1. The words in this guide

| Word | Meaning here |
|------|--------------|
| moveby-lang | the language in `~/works/ride`. The Stage C RFCs call it "ride". |
| the library | this repository: the engine (`packages/wasm-engine`) and the binding (`packages/engine-binding`) |
| the module | the `.wasm` file that `toWasm` makes from one scene. The RFCs call it `scene.wasm`. |
| dynamic input | a value the page gives every frame (`position`, `time`). It was "state". |
| using input | a value the page gives once, at load. It was "static input". |
| input path | the dotted name of one input leaf: `time`, or `moveby.asset.tree` inside groups |
| host table | the custom section `moveby.host` in the module (`hostTableOf`, `src/wasm.ts:319`) |
| leaf | one output value: an `out field`, or one property of an `object`. It has one slot in `out[]`. |
| leaf path | a leaf's name: `camera_y`, `tree_1.scale`, or `a.board.z` for an object that a `move … as a` brings |
| kind | an object's call: a `name` and its arguments, for example `image(moveby.asset.tree)` |
| kind argument | one argument of a kind: a literal (number or string), or a using input |
| `out[]` | the module's output array in `$memory`, one `f32` per leaf, in leaf order |
| value block | the engine's one `Vec<f32>` per frame (`engine.rs:53–60`, decision 59) |
| gather map | an `Int32Array`, built once at load, that names the `out[]` slot of each value block slot |
| placed object | an object that the engine draws from 7 values in the world frame (`lib-world-objects`) |
| placed label | a sign that the engine draws from 6 values in the world frame |
| asset | one look: an atlas cell block and a size. The page declares it (asset-binding research). |

---

## 2. What changed after Stage C was planned

| The Stage C plan assumes | The fact on 2026-12-01 | Source |
|--------------------------|------------------------|--------|
| moveby needs its own Langium grammar that imports ride's rules, plus `camera`, `asset` and `object` forms (`scene-grammar` Decision 1) | the language has `object`, `out field`, `dynamic`, `using`, `WHEN` and `delta`. Every kind is a call. A kind argument is a literal or a using input. | `~/works/ride/docs/02-language.md` §02 |
| a scene must lower to `let <object>_<property>` functions, and needs `let main` | no `main`. Each output is a leaf. The leaf path is `object.property`. An `ID` cannot hold a dot, so a leaf path cannot collide with a user name. | `docs/02-language.md` §02 |
| a scene is one file | a scene can be many files: `import` brings functions, and `move "<path>" as <name> with { … }` brings a whole file's outputs. The bytecode is one flat program. **Not committed** (`modules`, `verified:5`). | `docs/02-language.md` §02 "`import` and `move`" |
| ride's grammar does not change (decision 23) | the language changed a lot, by its own plans: `state-to-outputs`, `delta`, `interpolate`, `wasm-backend`, `inputs-rename`, `nested-inputs`, `modules` | `~/works/ride/.claude/tasks/_index.md` |
| the module exports one function per value, each with one `f32` parameter per STATE field (`scene-wasm-handoff` Decision 2) | four exports only. `$fill` takes the dynamic inputs. `out[]` holds the values. | `toWasm`, the export section (`src/wasm.ts:1559`) |
| `sin` and `cos` are imports from the host's `Math` (`scene-handoff-spike` Context) | the module has no imports. `sin`, `cos`, `exp`, `pow` and `%` are inside the module, and they define those functions for the language. | `~/works/ride/README.md` §"A host of the WebAssembly module" |
| time-driven animation needs a host-kept arm time per channel (decision 52) | `WHEN <condition> { … delta time … }` measures time from the rising edge, inside the language | `docs/02-language.md` §02 `delta`; Fork F1 |
| the camera is a `camera { x, y }` block, then `let camera_x` (asset-binding research, Fork 1) | a `let` is a function, not an output. Only `out field camera_x` reaches `out[]`. The language can also take the camera as a dynamic group, `dynamic { camera { x, y } }`. | §6; Fork F6 |
| an asset is a scene form, or a bare kind name (asset-binding research) | an asset is a kind argument: `image(moveby.asset.tree)`. The language's own examples use the group `moveby.asset`. | `nested-inputs.md` "The kinds"; Fork F2 |

**Decision rows that the built language has overtaken.** These rows in `10-decisions.md` still read as
binding, and the Stage C RFCs cite them as Constraints. Each needs Tiger's amendment. Until then, do not
plan against their old wording, and do not delete it.
- 23: "ride's grammar does not change". The scene forms are now in the language itself.
- 24 and 30: the `camera` and `asset` forms in the scene. The asset-binding research of 2026-11-29 moved
  assets to the page. The language now binds an asset as a kind argument from a `using` input.
- 52: the host keeps arm times. `delta` is the alternative (Fork F1).
- 57: "`fill` beside the per-function exports". `$fill` exists, and the per-function exports do not.

The 2026-11-29 animation gap list and its review of 2026-11-30 hold the full feature comparison against
beat-lang. Do not repeat it here. Read
`~/works/ride/.claude/docs/animation-language-gap-20261129-review.md` (local to that machine, not
committed). The review and the corpus port use the old spellings `state` and `static input`.

**What is coming in the language.** `retire-runtime` (`proposed`) deletes the Rust crate `runtime/` and
ports its verifier to TypeScript. The verifier then runs before `toWasm`. `evaluate` stays the reference
(its OQ2). So the oracle of §9 stays. `toWasm` can refuse more programs, for example a repeated input path.
`~/works/ride/README.md` §Status still describes the Rust runtime ("exports nothing"). That plan rewrites
it. Until then, trust `README.md` §"A host of the WebAssembly module".

---

## 3. The picture

```
 BUILD TIME  (Node ≥ 22 — moveby build)

   scene.moveby ─compileSource(text, uri, { resolve })─► { bytecode, manifest } ─schema check─► toWasm ─► scene.wasm
   + the files it    ~/works/ride src/index.ts:221          manifest: kinds, dynamic,    this library's   src/wasm.ts:1055
     moves/imports   resolve reads each named file          using, outputs + file:line   rules (§7)

 LOAD TIME  (browser — loadTrack)

   track bytes ──► Engine.from_config_bytes ──► value block sized (engine.rs:445)
   scene.wasm  ──► WebAssembly.compile (async) ──► customSections("moveby.host") ──► decodeHostTable
               ──► instantiate ──► $init(using values) ──► read each kind argument from memory
               ──► check the host table against the track and the engine's kinds
               ──► build the gather map + a Float32Array view of $memory

 FRAME TIME  (browser — scene.draw(dynamic), every frame, no allocation)

   dynamic ─► $fill(position, time) ─► out[] in $memory ─gather─► staging block ─► engine: check + copy
                                                                                    │
        engine.seek(position) ◄─────────────────────────────────────────────────────┤
        engine.set_camera_offset(out[camera_x], out[camera_y]) ◄────────────────────┤
        the passes draw (lib-layer-composer order) ◄────────────────────────────────┘
```

The page owns the inputs, as decision 8 says. The module is a function of the inputs, plus one snapshot
table for `delta` (§4.3). The engine owns no clock on this path.

---

## 4. The module contract

**The contract has one home:** `~/works/ride/README.md` §"A host of the WebAssembly module". Read it
first. It is short, and the language keeps it current. This section adds only what a moveby agent needs
beside it. The module cannot enforce the contract, because it never traps. The library must keep it.

### 4.1 Exports and memory

| Export | Signature | Call it |
|--------|-----------|---------|
| `$memory` | one memory, minimum = maximum, so it never grows (`toWasm`, the memory section, `src/wasm.ts:1539`) | make one `Float32Array` view at load. It stays valid. |
| `$init` | `(…using: f32) → ()` | once, after instantiate, with the using leaves in host-table order. If you do not, every using input reads as 0. |
| `$fill` | `(…dynamic: f32) → ()` | once per frame, with the dynamic leaves in host-table order |
| `$reset` | `() → ()` | to drop every `delta` snapshot (§4.3) |

A group flattens. `dynamic { position, camera { x, y } }` gives `$fill` three arguments, in the order
`position, camera.x, camera.y`. The host table lists those paths.

The memory layout (`src/wasm.ts`, the header comment):

```
 byte 0             in[0 .. W)     dynamic inputs, then using inputs, then delta snapshot slots
 byte outOffset     out[0 .. L)    one f32 per leaf, in leaf order      ◄── the library reads this
 after out[]        module-private: last[], on[], given[] (computed kind arguments),
                    the memo, the math tables
```

**`out[]` is read-only for the host.** It is also the module's cache: `$fill` skips a leaf whose inputs
did not change, and the leaf keeps its old value in `out[]`. A write there changes later frames with no
error. The same rule holds for the words that a kind argument names (§7 step 5).

**Stack.** `toWasm` refuses a program whose costliest call path is over half the stack that Node gives a
module. That bound is measured on Node only. The language's README warns that JavaScriptCore (Safari) can
have a smaller stack, so a frame can still trap there. Fork F7 owns that measurement.

### 4.2 The host table

`decodeHostTable` (`src/wasm.ts:437`) gives this record (`HostTable`, `src/wasm.ts:282`). Its version is
`HOST_VERSION = 2` (`:254`). A reader rejects any other version.

| Field | Holds | The library uses it to |
|-------|-------|------------------------|
| `dynamic` | the dynamic input paths, in `$fill` order | read `scene.draw(…)` by path; check `position` exists |
| `using` | the using input paths, in `$init` order | bind the page's load-time values (Fork F2) |
| `outOffset` | the byte offset of `out[]` | place the `out[]` view |
| `leaves` | each leaf path, in `out[]` order | build the gather map; name a bad value |
| `objects` | per object: `name`, `firstLeaf`, `leafCount`, `kind` | find each object's leaves and its kind |
| `kind` | `{ type: 'call', name, id, args }`. Each argument is `{ kind: 'literal', value }` (a number or a string) or `{ kind: 'using', slot, path }` | tell a placed object from a placed label (Fork F8); find the asset |
| `blocks` | each `delta` block: its file index and snapshot slots | debug readouts only |
| `debug`, `countsOffset` | a debug build with counters | never ship one |

**Find an object's leaves by `firstLeaf` and `leafCount`.** Do not split a leaf path at its first dot. A
`move … as a` gives the object name `a.board`, so its leaf path is `a.board.z`. The language's own loader
strips `name + "."` from each leaf path (`initInstance`, `src/wasm.ts`).

**The module carries its own description.** The library needs no `Bytecode` and no manifest at load. The
manifest (`Manifest`, `src/compile.ts:258`) adds `kinds` and the `file:line` of each output and each
`delta` block. In a scene of many files, `at` names the file that declares the output. Use the manifest
at build time, for diagnostics.

### 4.3 Values and their rules

- Every value is `f32`. A dynamic value passes through the WebAssembly `f32` parameter, so the module
  rounds it.
- **NaN goes through.** `max`, `min` and `clamp` give NaN for a NaN input. A NaN `WHEN` condition counts
  as true (`docs/02-language.md` §02). The engine's `check_value_block` catches a NaN as `SCENE_VALUE`.
- **Angles.** The engine reads `yaw`, `pitch` and `roll` in degrees (decision 60). `sin` and `cos` take
  radians. The language has `pi` and `tau`.
- **`delta` is the one state the module keeps.** `WHEN position > 40 { tree_1.yaw = interpolate delta
  time: 0..2 -> 0..90 [gentle] }` starts a clock at the first frame where the condition holds. A frame
  where it does not hold drops the snapshot. A seek that jumps over the trigger turns the block on with
  `delta = 0` at that frame. A seek back before the trigger turns it off. The 2026-11-30 oracle reproduced
  the engine's `arm` and `reconcile` clock with this form, within its tolerance. `$reset` drops every
  snapshot, so the next frame that holds is a rising edge.

---

## 5. What the engine takes

The engine part of Stage B is built (`lib-world-objects` and `lib-route-camera`, both `implemented`).
Nothing in this section changed since the first version of the guide.

| Engine fact | Where |
|-------------|-------|
| one value block: `[camera 2][asset width, height × A][object x, y, z, yaw, pitch, roll, scale × O][label x, y, z, yaw, height, alpha × L]` | `engine.rs:53–60`, sized once by `install_layers` `:445–458` |
| the block's length | `value_block_len()` `:491` |
| the entry: all or nothing. A wrong length or a bad value writes nothing. It returns the bad index, or the expected length. | `set_value_block` `:500–507` |
| **the entry has no JS export.** It sits in the plain `impl Engine` block (`:374–537`), not in the `#[wasm_bindgen]` block (`:109–372`). | `scene-wasm-handoff` owns the JS entry (decision 58) |
| the rules: every value finite; asset size ≥ 0; `scale` ≥ 0; label `height` ≥ 0; `alpha` in 0..1 | `layers/scenery.rs:568–598`, `layers/text.rs:196–223` |
| a placed object's static row: its asset index and `rotation_origin` | `layers/scenery/schema.rs:79–100` |
| an asset's static row: `cell`, `cell_span`. No size. | `layers/scenery/schema.rs:79–85` |
| a placed label's static row: `text`, `color` | `layers/text/schema.rs:79–86` |
| the camera seat: `set_camera_offset(x, y)`. A non-finite value keeps the old seat. | `engine.rs:145` |
| the playhead: `seek(meters)` | `engine.rs:245` |
| **no code reads the block's two camera slots.** The camera takes its seat from `set_camera_offset`. | `grep` of `values[0]` in `src/`: no hit. Fork F6. |

**The zero-copy pattern exists.** The passes give JS a `Float32Array` view into Rust memory
(`js_sys::Float32Array::view`, `macros.rs:64`). Use the same pattern for the value entry. A
`#[wasm_bindgen]` function that takes a slice makes the generated glue allocate in Rust memory on every
call: `from_config_bytes(bytes: &[u8])` goes through `passArray8ToWasm0(bytes, wasm.__wbindgen_malloc)`
(`packages/wasm-engine/dist/wasm_engine_bg.js:167`, `:565–570`). A `&[f32]` entry gets the same glue
for `f32`. That breaks the "no allocation per frame" requirement of `scene-wasm-handoff`. The shape that
keeps it: the engine gives JS a view of a staging block, sized at construction. JS writes the frame into
the view. Then one call checks the staging block and copies it into the live block.

**A malloc inside WebAssembly memory is invisible to the GL spy and to a JS GC count.** A test that
proves "no allocation per frame" must also read the generated glue of the entry, or count calls of
`__wbindgen_malloc`.

---

## 6. From the language's forms to the engine

| In the scene | In the host table | In the engine | Status |
|--------------|-------------------|---------------|--------|
| `dynamic { position, time }` | `dynamic` | the arguments of `$fill`; `position` also goes to `seek` | built |
| `using { moveby { asset { tree } } }` and `object tree_1 = image(moveby.asset.tree) { … }` | `kind: { name: 'image', args: [{ kind: 'using', slot, path: 'moveby.asset.tree' }] }` | a placed object, 7 values. The argument's value names the asset. | the call name is Fork F8. The asset binding is Fork F2. |
| `object hello = text("HELLO") { … }` | `kind: { name: 'text', args: [{ kind: 'literal', value: 'HELLO' }] }` | a placed label, 6 values | built in both halves. The call name is Fork F8. |
| `out field camera_x`, `out field camera_y` | two leaves | `set_camera_offset`. If a field is absent, use the default seat. | Fork F6 |
| any other `out field` | a leaf | nothing. A helper value. | the library ignores it, or rejects it (Fork F6) |
| `move "./part.moveby" as a with { … }` | objects named `a.<name>`, leaves `a.<name>.<property>` | the same placed rows, one per object | **not committed** (`modules`) |
| an asset's `width`, `height` | — (not in the module) | the asset slots of the block, from the page's `asset()` record | asset-binding Fork 2 (a) |
| `rotation_origin`, the sign's `color` | — | the static rows | no home yet (Fork F4) |

**A scene in today's language that fits the engine.** It compiles at the pinned tree, with no warning,
into a module of 26,051 bytes:

```moveby
dynamic { position, time }
using { moveby { asset { tree } } }

let ramp a b = clamp((position - a) / (b - a), 0, 1)

out field camera_x = 0
out field camera_y = 2

object tree_1 = image(moveby.asset.tree) {
    x = 12, y = 0, z = 20, yaw = 0, pitch = 0, roll = 0,
    scale = 1 + 0.2 sin(7.854 time)
}

object hello = text("HELLO") {
    x = 0, y = 6, z = 50, yaw = 0, alpha = 0,
    height = 3 ramp(20, 35)
}

WHEN position > 20 { hello.alpha = 1 }
WHEN position > 40 { tree_1.yaw = interpolate delta time: 0..2 -> 0..90 [gentle] }
```

Its host table: `dynamic` = `position, time`; `using` = `moveby.asset.tree`; `kinds` = `image` (id 0),
`text` (id 1). `$init` takes 1 argument and `$fill` takes 2. Its leaves, in `out[]` order: `camera_x,
camera_y, tree_1.x … tree_1.scale, hello.x, hello.y, hello.z, hello.yaw, hello.alpha, hello.height`. The
engine wants `height` before `alpha`. So even this small scene needs the gather map. With
`moveby.asset.tree` bound to 7, `$args` of `tree_1` is `[7]`. The module gives `tree_1.scale` = 1,
1.2000000476837158 at `time` 0, 0.2, and `hello.height` = 0, 1.5, 3 at `position` 0, 27.5, 45. These are
the values in `scene-grammar`'s Context.

---

## 7. The load step

Do these in order. Each check fails loud (Core Principle 3). The codes reuse the names that
`scene-grammar` and `scene-wasm-handoff` already reserve.

1. **Compile the module asynchronously.** Use `WebAssembly.compile(bytes)`, then
   `WebAssembly.Module.customSections(module, "moveby.host")`, then `WebAssembly.instantiate(module, {})`.
   Do not use the language's `loadWasm`: it calls `new WebAssembly.Module(bytes)`, which compiles
   synchronously (`loadWasm`, `src/wasm.ts:2342`). Browsers limit synchronous compiles of large modules on
   the main thread. Check the current limit of each target browser before you depend on it. The corpus
   module is 694 KB.
2. **Read the host table** with `decodeHostTable`. A wrong version is `LoadError`. Map it to the
   library's own code.
3. **Check the dynamic inputs.** `position` must be in `dynamic` (`SCENE_POSITION`).
4. **Check each object against the engine's schema.** Key the kind by `name`. Never by `id`. The call
   names below are placeholders until Fork F8.
   - The placed-object call (`image` in the language's examples): its leaves must be exactly `x, y, z,
     yaw, pitch, roll, scale`, in any order. Else `SCENE_PROPERTY`, with the leaf path.
   - The label call (`text`), with a string as its first argument: its leaves must be exactly `x, y, z,
     yaw, height, alpha`. Else `SCENE_PROPERTY`. The rule for more arguments waits for Fork F4.
   - Any other call name, or a wrong number or type of arguments: `SCENE_KIND`. The language checks
     neither the name nor the count. Its handbook says that moveby checks both from the manifest.
   - The language already rejects a duplicate property, a name collision, and a kind argument that is not
     a using leaf. Do not check these again.
   - Find each object's leaves by `firstLeaf` and `leafCount`. An object name can hold dots (§4.2).
5. **Bind the using inputs, then read each kind argument.** Call `$init` with one number per `using`
   path, in host-table order (Fork F2 says where each number comes from). Then read each argument of
   each kind once:
   - `{ kind: 'literal', value }`: the value itself, for example `image(17)` or `text("HELLO")`.
   - `{ kind: 'using', slot }`: the `f32` at byte `4·slot` of `$memory`. **Do not look the value up in
     your own list of using values.** In a scene of many files, `slot` can name a word past `in[]`: a
     value that `$init` computed for a `with` expression (`given[]`). Its `path` is then the moved file's
     own name for the input, not a root path.

   Under F2 (a) or (b), the value of the placed-object call's argument must be an integer index into the
   page's assets. Else `SCENE_ASSET`. Fork F2 decides the rule.
6. **Tie the module to the track.** The number of placed objects and labels, and their order, must equal
   the engine's static rows. Fork F3 decides if this is a check (the track carries the rows) or a
   construction (the library derives the rows from the host table and the kind arguments).
7. **Build the gather map** once: for each block slot, the `out[]` index, or −1 for an asset slot that
   the page record fills. Keep the map's inverse too, so a bad block index names its leaf path
   (`SCENE_VALUE: tree_1.scale is -0.5`).
8. **Make the views** once: `Float32Array($memory.buffer, outOffset, leaves.length)` and the engine's
   staging view (§5).

**At build time**, `moveby build` runs checks 3 and 4 on the manifest too, so the author sees `file:line`.
The load-time checks stay, because the page can load any bytes. A scene of many files needs a resolver:
`compileSource(text, uri, { resolve })`, where `resolve(path, importer)` returns the text of each file
that the scene names (`Resolver`, `src/index.ts:118`). Without one, a scene that names a file is a
diagnostic.

---

## 8. The frame loop

No allocation. No reference to the page's record after the call (`scene-wasm-handoff` Decision 5).

```ts
// made once at load: fill (the $fill export), map, out (a view of $memory), stage (the engine's
// staging view), assets, camX/camY (out[] index or -1)
draw(dynamic: SceneDynamic): void {
  const position = dynamic.position, time = dynamic.time;      // by path, host-table order
  if (!Number.isFinite(position) || !Number.isFinite(time)) throw dynamicMissing(/* path */);
  fill(position, time);                                         // fixed arity: no spread, no slice
  for (let i = 0; i < map.length; i++) {
    const j = map[i];
    if (j >= 0) stage[i] = out[j];                              // gather out[] → block order
  }
  writeAssetSizes(stage, assets);                               // the page's records (Fork 2 (a))
  const bad = engine.commit_value_block();   // PROPOSED entry (§5): check + copy, all or nothing
  if (bad >= 0) throw sceneValue(pathOf(bad), stage[bad]);
  engine.seek(position);
  engine.set_camera_offset(camX >= 0 ? out[camX] : 0, camY >= 0 ? out[camY] : CAMERA_HEIGHT);
  this.drawPasses();                                            // lib-layer-composer's order
}
```

A scene with more dynamic inputs, or with a group, reads each one by its path, in host-table order. Build
the reader once at load, with a fixed arity per input count. Or keep the inputs in a preallocated
`Float64Array` and call `fill` with them listed by index. The language's own loader follows a plan of
paths that it builds once (`inputPlanOf`, `readInputValues`, `src/evaluate.ts:86`, `:111`). It checks only
that each leaf is a number, so a NaN input goes through (§4.3). A missing leaf there is `dynamic_missing`.
The code above uses `Number.isFinite`, which is stricter, on purpose: a NaN `position` would reach
`seek`. Use the library's own code for this fault.

**Do not reuse the language's `loadWasm(...).init(...).draw(...)` on the frame path.** It reads the
inputs into a new array, spreads it into `$fill`, and `buildFrame` (`src/evaluate.ts:424`) builds a new
record of objects each frame. It is the right oracle for tests (§9). It is the wrong frame loop.

---

## 9. How to test the join

- **The oracle.** `loadWasm(bytes).init(using).draw(dynamic)` takes nested objects shaped as the
  declarations are, for example `init({ moveby: { asset: { tree: 7 } } })` and `draw({ position, time })`.
  It gives the same values as the language's interpreter `evaluate`, bit for bit. The language's
  `npm run test:e2e:wasm` runs its whole behaviour suite on the module to show this. For N inputs, assert
  that each staging block slot equals the oracle record's value at the same leaf path. Compare `$kind`
  through `manifest.kinds`, never as a bare number.
- **The order.** One test with an object whose properties are in reverse order. One with a helper
  `out field` before the first object. Both must give the same block as the canonical order.
- **The kinds.** One test that adds a second call name that sorts first (it moves every `id`). One with
  an object behind `move … as a` (a dotted object name). One with a kind argument that a `with` expression
  computes (a word past `in[]`). Each must give the same block. The last two wait until `modules` is
  committed.
- **The faults.** A missing property, an extra property, an unknown call name, a wrong argument count, a
  non-integer asset value, a module with a wrong host version, a `0 / 0` value, a `scale` of −1. Each
  gives its code and names its leaf path.
- **No allocation.** The GL-spy run of `scene-wasm-handoff` Phase 3. Add one heap-snapshot or GC-count
  check around 1,000 `draw` calls. Neither sees a malloc inside WebAssembly memory (§5), so also count
  `__wbindgen_malloc` calls during those frames.
- **The language's commands** (in `~/works/ride`, Node ≥ 22): `npm run build`, then `npm run check`.
  The moveby-lang `CLAUDE.md` §10 lists them. Do not write in that repository from a moveby row.

---

## 10. Forks that Tiger owns

Each row is a decision. The costs are stated. This guide chooses none of them.

| # | Fork | Options and their costs |
|---|------|-------------------------|
| **F1** | Time-armed animation: decision 52 or `delta` | (a) keep decision 52: the page keeps one arm time per channel and passes it as a dynamic input. Cost: one input per channel, and the page owns animation state. (b) amend decision 52 to `WHEN … delta time`. Cost: the module keeps one snapshot table (the one non-pure part). The library must define who calls `$reset`, and when (a replay from the start that does not pass a falling edge). |
| **F2** | How an asset value is bound | The engine needs an asset index per placed object. The kind argument carries a number. Who chooses that number? (a) the library reserves the using group `moveby.asset` and fills each leaf with the index of the page's `asset()` record of the same name. The page gives every other using leaf. Cost: one group name is reserved. A literal argument (`image(17)`) and a `with`-computed argument (§7 step 5) have no name in that group, so the library must refuse them or accept a bare index. (b) the page gives every using value, asset indices too. The library reads each argument from memory after `$init` and checks it as an index. Cost: the page must know the index of each asset, and a typo binds the wrong look with no error. (c) ask the language for an asset form. Cost: a change on moveby-lang's board. The language already ruled that it knows no kind name. |
| **F3** | Where the placed rows come from | (a) the build writes them into the track's SCENERY and TEXT sections, as `scene-grammar` Decision 5 plans. Cost: two files describe one scene and can drift, so the load must check them against each other. (b) the library derives them from the host table and the kind arguments at load, and passes them to the engine. Cost: a new engine entry, and the SCENERY v2 placed path is no longer read from the track. |
| **F4** | `rotation_origin` and the sign's colour | (a) on the page's `asset()` record (origin) and as call arguments, `text("HELLO", 1, 0, 0)` (colour). The language accepts literal numbers and using paths as arguments. Cost: a positional colour. (b) per-object properties that the library reads once. Cost: a leaf per frame for a constant. (c) leave them out, with defaults. Cost: the corpus loses its sign colours (asset-binding Fork 6). |
| **F5** | Road values (`s`, `lateral`, `elevation`) | 399 of the corpus's 584 channels are road values. Options (a)–(c) are in the gap list's A2 and the review's D2. Decision 51 covers one object only. Cost of doing nothing: the corpus cannot port to placed objects. |
| **F6** | The camera and other `out field`s | (a) `out field camera_x` / `camera_y` is the rule, with the defaults when absent. Cost: the library reserves two field names. (b) the page owns the camera, as a dynamic group `dynamic { camera { x, y } }` that a scene can read. Cost: a scene cannot animate the camera. Also: is any other `out field` ignored, or a `SCENE_NAME` fault? And do the block's two camera slots stay, now that no code reads them? Cost of keeping them: two dead slots, and two places for one value. |
| **F7** | `scene-handoff-spike` | (a) drop it: the language measured its own module, and §11 has a number. Cost: no browser number, and no Safari stack number. (b) narrow it to the gather, the copy and the stack depth in Chrome and Safari, with the spike's protocol. (c) run it as written. Cost: its "imported `Math.sin`" variants no longer exist. |
| **F8** | The kind vocabulary | The language knows no call name (`docs/02-language.md` §02), so moveby must fix the list: the call names it accepts, the argument count and type of each, and the engine row each one fills. The language's examples use `image(<asset>)` and `text("<string>")`. Cost of each name: it is public scene syntax, and a later rename breaks every scene. Cost of no list: §7 step 4 has no rule. |

**What each Stage C and Stage D row becomes.** Each row below needs a re-plan (T10 or a fold) by Tiger's
word. Do not edit the RFCs on the strength of this guide.

| Row | What stays | What dissolves |
|-----|------------|----------------|
| `scene-grammar` | the schema check (§7 steps 3–5), on the manifest, with `file:line`, and the kind vocabulary (F8). `track.d.ts` from `manifest.dynamic`: a dotted path becomes a nested type. | the Langium grammar, the lowering, the precedence test (the language has one parser), `SCENE_CAMERA` |
| `scene-handoff-spike` | Fork F7 | the math-import variants |
| `scene-wasm-handoff` | `loadTrack(track, module)`, the host-table checks, the kind-argument read, the JS value entry, `scene.draw(dynamic)`, `STATE_FIELD`, `SCENE_VALUE` | `SCENE_EXPORT`'s per-function arity check (there are no such exports), the dependency on `ride-many-exports` |
| external `ride-many-exports` | — | all of it: `$fill` and `out[]` give decision 57 |
| `moveby-build` | the command, the watch, the diagnostics. It calls `compileSource` with a disk resolver, then `toWasm`. The watch must follow every file that the scene names. | the lowering step |
| `lib-package` | decision 56: bundle the compiler into `bin: moveby` | — . **A defect in the language's package blocks it today** (below). |

**The language's built package does not load by its name.** Found on 2026-12-01. The defect is on the
language's side and is not on its board yet.
- `tsconfig.json` has `rootDir: "."`, so `tsc` writes `out/src/index.js`. `package.json` `main` and
  `exports` name `./out/index.js`, which the build never writes. `import('moveby-lang')` from a package
  that depends on it fails with `ERR_MODULE_NOT_FOUND` (§11, probe C).
- The build copies `src/parse-worker.mjs` to `out/`. `compileSource` looks for the worker beside
  `out/src/index.js` (`src/index.ts:250`). So a scene that nests deeper than about 50 parentheses gets the
  diagnostic "the expression nests deeper than the compiler can read (Cannot find module …)" in place of
  a compile (§11, probe C).
- The language's tests run on `src/`, where both files are in place. No test reads the root package's
  built layout. So `npm run check` stays green. The test of a `build` script that names
  `parse-worker.mjs` reads the VS Code extension's `package.json`, not the root's.
- `rootDir` and `main` are in the first commit of the language's tree (`eb937f5`). The worker copy came
  with the D9 repair (`ecca4c7`, 2026-11-30). All three are older than this guide.

---

## 11. Measurements

All runs on 2026-12-01, Node 22.23.5 (V8), macOS, at the pinned tree (`out/` built at 18:03). The scripts
are in the session scratchpad and are not kept.

**Probe A — the sample scene in §6.** It compiles with 0 warnings into 26,051 bytes. Imports: none.
Exports: `$memory`, `$init`, `$fill`, `$reset`. `$init` takes 1 argument and `$fill` takes 2. Host table
version 2. Its values are those stated in §6. `draw({ position: 1 })` throws `dynamic_missing` for
`time`. `init({})` throws `using_missing` for `moveby.asset.tree`.

**Probe B — a scene of two files** (`modules`, not committed). A root moves `part.moveby` as `a`, with
`{ moveby, anchor = lane(3) + 20, look = start + 2 }`. The part holds `image(moveby.asset.tree)` and
`image(look)`. Result:
- objects `a.board` and `a.sign`; leaves `a.board.x … a.sign.scale`, then the root's `a_far`.
- `a.board`'s argument: `{ kind: 'using', slot: 1, path: 'moveby.asset.tree' }`. The word at slot 1 holds
  the bound value, 8.
- `a.sign`'s argument: `{ kind: 'using', slot: 20, path: 'look' }`. `in[]` is 4 words wide, so slot 20 is
  in `given[]`. The word holds 2, the value of `start + 2`. `look` is the part's own name for it.
- the manifest's `at` names `part.moveby:3` and `part.moveby:4` for the two objects.

**Probe C — the built package.** A scratch directory with `node_modules/moveby-lang` linked to
`~/works/ride`: `import('moveby-lang')` fails with `ERR_MODULE_NOT_FOUND …/moveby-lang/out/index.js`.
Through `out/src/index.js` directly: `out field y = ((…(p)…))` compiles at depth 40. At depth 200 and
2,000 it gives the "nests deeper" diagnostic, with `Cannot find module …/out/src/parse-worker.mjs`.

**Probe D — the engine entry.** `set_value_block` is at `engine.rs:500`, inside `impl Engine` at
`:374–537`, which has no `#[wasm_bindgen]`. No file in `packages/engine-binding/src` names it.

**Timing — the resume corpus as modules.** The corpus port of 2026-11-30
(`~/works/ride/experiments/beats-corpus/scenes/`, local, not committed), with `state` and
`static input` renamed in a scratch copy. Each run: a new instance, `WebAssembly.compile`, `$init`, then
2,000 frames after 200 warm-up frames. Each frame: `$fill(position, time)` with `position` growing 1.7 m
per frame, then either one `Float32Array.set` of `out[]` ("copy"), or a gather of every leaf through a
fixed permuted `Int32Array` map into a staging `Float32Array` ("gather"). Three runs each. Time per frame
in µs, median of the run medians, with the range of the p95s:

| Scene | Module bytes | Leaves | Objects | `delta` blocks | Copy median (p95) | Gather median (p95) |
|-------|-------------:|-------:|--------:|---------------:|------------------:|--------------------:|
| `ride.moveby` (the whole ride) | 693,791 | 2,697 | 275 | 12 | 36.9 (40.7–41.5) | 40.0 (55.4–88.8) |
| `18.architecture.moveby` | 76,184 | 317 | 31 | 0 | 2.7 (7.2–7.3) | 2.8 (10.0–10.2) |
| `8.beat-viii.moveby` | 56,117 | 154 | 14 | 6 | 0.9 (3.5) | 3.7 (6.1–6.3) |
| `1.beat-i.moveby` | 27,647 | 25 | 3 | 0 | 0.2 (0.3) | 0.7 (0.7) |

`WebAssembly.compile` took 1.2–9.8 ms for `ride.moveby`. V8 compiles a function lazily, at its first
call, so this is not the time until the module is ready to run.

**What this number is not.**
- It is not a browser number, and it is not the spike's protocol (`.claude/ENGINE_FOUNDATIONS.md` §14: no
  throttle stated, no Safari, one load).
- The gather here copies every leaf. The real map skips helper fields and fills asset slots from the page.
  It is a plain JS loop, and its p95 on the whole ride varies from run to run.
- The small scenes' gather values (`8.beat-viii`, `1.beat-i`) are larger than their copy values because
  a short loop over 2,200 frames probably never reaches V8's optimized tier. They measure unoptimized JS,
  not the cost of the map. On the whole ride the loop runs long enough, and the gather adds about 3 µs.
- The corpus port keeps beat-lang's property names (`s`, `lateral`, `elevationM`) and `cell(n)` kinds. It
  is not a valid engine scene (Fork F5). It shows the cost of the computation and the copy at the corpus's
  size only.
- 2,115 of the ride's 2,697 leaves are constants. The memo skips a leaf whose inputs did not change, so a
  constant runs once.

---

## Sources

**Tier 3 — code, read on 2026-12-01.**
- moveby: `packages/wasm-engine/src/engine.rs`, `base/consts.rs:11`, `layers/scenery.rs:568–598`,
  `layers/scenery/schema.rs:74–116`, `layers/text.rs:196–223`, `layers/text/schema.rs:79–96`,
  `macros.rs:60–116`, `packages/engine-binding/src/scene.ts`, the generated glue
  `packages/wasm-engine/dist/wasm_engine_bg.js:166–174, 565–570`.
- moveby-lang, working tree on top of `67cce81`: `src/wasm.ts` (header comment; `HOST_VERSION` 254;
  `HostTable` 282; `hostTableOf` 319; `decodeHostTable` 437; `toWasm` 1055; memory section 1539; export
  section 1559; `loadWasm` 2342 and `initInstance`), `src/compile.ts` (`KindValue` 128, `ObjectKind` 147,
  `Manifest` 258), `src/evaluate.ts` (`inputPlanOf` 86, `readInputValues` 111, `buildFrame` 424),
  `src/index.ts` (`Resolver` 118, `compileSource` 221, the worker 250), `package.json`, `tsconfig.json`,
  `test/editor.test.ts:236–243`, `README.md` §"A host of the WebAssembly module", `docs/02-language.md`
  §01–§03, §07, §10.

**Tier 3 — plans and decisions.**
- moveby: `.claude/tasks/_library-extraction.md`, `scene-grammar.md`, `scene-handoff-spike.md`,
  `scene-wasm-handoff.md`, `lib-world-objects.md`, `.claude/research/asset-binding-design-20261129.md`,
  `.claude/research/animation-language-gap-20261129.md`.
- moveby-lang: `.claude/tasks/_index.md`, `wasm-backend.md`, `inputs-rename.md`, `nested-inputs.md`
  (Status, "The kinds", "The host"), `modules.md`, `retire-runtime.md` (Status, Summary).
- `~/works/interactive-resume/docs/engine-library/10-decisions.md`, rows 8, 9, 13, 28, 36, 42, 51, 52,
  54–61.
