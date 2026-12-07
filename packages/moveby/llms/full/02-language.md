## The language

A scene is a program in moveby-lang, a small language over numbers. Your page gives the program
numbers; the program gives the engine numbers. The program has no clock, no loop, no list and no
recursion.

{{kinds}}

### Values

`dynamic { … }` names the numbers your page gives **for each frame**; `using { … }` names the
numbers it gives **one time**, at load. Every scene must declare `position`, because the camera
needs it. The build writes the `dynamic` names into `track.d.ts` as a type, so TypeScript checks
each `draw` call. `moveby.asset.<name>` is one look: your page gives it with `asset(name, …)`. Every
other `using` name is a key of the `using` option of `loadTrack`.

An `out field` is a number the scene gives to the engine. There are exactly eight: the camera's
`camera_x` and `camera_y`, and the light's `ambient_r, ambient_g, ambient_b` and `sky_r, sky_g,
sky_b`. Any other `out field` name is a build fault. For a helper value, use `let`.
<!-- packages/engine-binding/src/scene-module.ts `checkScene` refuses any other name; apps/site/tests/samples.test.mts builds the failing sample `failing/other-out-field` -->

### Objects

An `object` is one thing in the world. Its kind — `image(moveby.asset.tree)` or `text("MOVEBY")` —
tells what it is, and each property of its kind must be there: one missing or extra, and the build
stops and names it.

Metres and radians: +x is right, +y is up, +z is forward; the route starts at the origin and faces
+z. `yaw`, `pitch` and `roll` are radians (`tau` is one full turn), and the record's `yaw` is
**clockwise**: +π/2 turns the card to face +x. The engine turns a card **roll first, then pitch,
then yaw**, and the record's clockwise yaw enters that chain negated.
<!-- packages/wasm-engine/tests/scenery_test.rs `the_card_turns_roll_then_pitch_then_yaw` -->

The record pins a card at its **foot**: `x, y, z` is the base point of the card, on the ground, and
the card grows up from there. The pivot — `origin_x, origin_y` — says which point of the card sits
there while it turns: `origin_x` reads the **unrotated** width (0 left, 1 right; 0.5 centre),
`origin_y` reads the height (0 foot, 1 top). A turned card turns about that point, so a pivot off
the centre moves the card as it turns.
<!-- packages/wasm-engine/src/layers/scenery.rs:457-464 (the pivot term) and :176-177 (`origin_x` reads the unrotated width); placed_test.rs `placed_pivot_keeps_the_road_card_in_place` and `a_pivot_in_the_block_moves_the_next_frame` -->

A `scale` of 0 (or a label `height` of 0) hides the object — a deliberate, legal author's choice. A
value below 0, or outside a property's range, stops the frame with `SCENE_VALUE`.
<!-- packages/moveby/docs/decisions.md ("a scale of 0 is a legal, deliberate author"); scene-module.ts `check_values`; apps/site/src/routes/language/+page.svelte -->

### Expressions

Operators are `+ - * / % ^`, and the comparisons `< > <= >= ==` give 1 or 0. `pi` and `tau` are
constants. `let` names a value or a function. `if … then … else` gives a value.

The built-in calls are twelve, and there are no others:

| Call | Arguments |
|---|---|
| `sin` | 1 |
| `cos` | 1 |
| `sqrt` | 1 |
| `abs` | 1 |
| `sign` | 1 |
| `exp` | 1 |
| `max` | 2 |
| `min` | 2 |
| `step` | 2 |
| `mix` | 3 |
| `clamp` | 3 |
| `select` | 4 |

`step(edge, x)` gives 0 when `x < edge`, else 1. `select(edge, x, a, b)` gives `a` when
`x < edge`, else `b`. `mix(a, b, t)` goes from `a` to `b` and does not limit `t`.

`interpolate input: a..b -> c..d` maps a range to a range and holds the end value outside it. A
curve can follow the mapping: `[linear]`, `[gentle]`, `[wobbly]`, `[stiff]` or `[noWobble]` — a
spring curve may overshoot inside the range.
<!-- apps/site/samples/language/when/scene.moveby uses `[gentle]`; apps/site/tests/samples.test.mts builds every sample and pins `tree_1.yaw` = `tau/4`; the pinned compiler `@i7r.tech/moveby-lang` `src/compile.ts` (`SPRINGS`, `LINEAR`) -->

Two precedence rules surprise people:

- `-position^2` at position 3 is **9**: the minus binds before `^`, so this is `(-position)^2`.
  `-(position^2)` is −9.
<!-- the pinned compiler `@i7r.tech/moveby-lang` `src/moveby-lang.langium` (the unary minus binds tighter than `^`); apps/site/src/routes/language/+page.svelte, the "rules that can surprise you" table -->
- `interpolate time: 0..1 -> 0..1 + 5` at time 0.5 is **3**: the `+ 5` is part of the end value.
  Parentheses around the `interpolate` give 5.5.

A value can read a value a later line declares. A value cannot read itself, directly or through
others. You can call a function; you cannot pass one as a value.

### WHEN and delta

`WHEN condition { … }` replaces a property while the condition holds; when it stops holding, the
property reads its object's value again. A `WHEN` turns on at the **first frame whose condition
holds** — that frame's `delta` is 0, and it counts up from there. `delta time` is the change of
`time` since the condition became true: the scene stores the value of `time` at that frame, and
that stored value is the one thing a scene remembers. A backward `position` turns a block off and
drops its snapshot; the next arrival starts again at 0. `scene.reset()` drops every stored value,
for a replay from the start.
<!-- packages/engine-binding/tests/scene-draw.test.mts "scene.reset drops every delta snapshot: the next frame the block holds is a rising edge again"; apps/site/tests/samples.test.mts (the `when` sample: `tree_1.yaw` reaches `tau/4` at `delta time` 2) -->

If two blocks set the same property and both hold, the later block wins. `delta` works only inside a
`WHEN` block's values, and only on a `dynamic` input.

### More than one file

`move` adds the objects of another file to your scene; used twice, the names take a prefix. A
`dynamic` input of the moved file reads the input of the same name in the first file. `with` gives
the moved file its `using` values; it cannot read a `dynamic` input. A `WHEN` can change only the
values of its own file. `import { name } from "./lib.moveby"` brings functions only, and such a
function cannot read an input or an output. Two files cannot name each other, directly or through
other files.
<!-- apps/site/src/routes/language/+page.svelte, "More than one file"; apps/site/tests/samples.test.mts builds the `files` samples with the workspace CLI -->
