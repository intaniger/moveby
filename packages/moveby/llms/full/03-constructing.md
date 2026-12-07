## Constructing a scene

A page loads the two build outputs one time, builds a scene from them and a list of layers, and then
draws frames.

### loadTrack

```ts
const track = await loadTrack(trackBytes, sceneBytes, {
  assets: [asset("tree", { cell: 0, width: 6, height: 3 })],
  using: { wind: 4 },
  viewDistance: 250,
});
```

`loadTrack` reads the track bytes and the scene module, checks the scene against the library's own
rules — the kinds, their properties, `position`, and the eight `out field` names — and returns a
`Track`. A scene the compiler accepted but the library refuses rejects the load with a `MovebyError`
whose code names the fault (`SCENE_KIND`, `SCENE_PROPERTY`, …): the compiler alone does not enforce
the library's vocabulary.
<!-- packages/engine-binding/src/scene-module.ts `checkScene` (run at load); packages/moveby-build/src/build.ts runs the same check at the build, with the object's `file:line` -->

`asset(name, { cell, width, height })` binds one `moveby.asset.<name>` look: the atlas cell it
draws, and its size in metres. The scene names the asset; your page gives it here. A scene that
binds no asset needs no `assets`. `using` gives every other `using` name of the scene its value.

### createScene

```ts
const scene = createScene(canvas, track, [
  backdrop(),
  road(),
  scenery({ atlas: "/sprites.png" }),
  text({ atlas: "/glyphs.png" }),
]);
```

The layer list is the page's choice, and the library checks it against the track: a layer the track
declares but the page does not list is `LAYER_UNLISTED`, and a layer the page lists but the track
does not declare is `LAYER_MISSING`. The one exception is `road()`: it always draws the route, with
lanes or without. A scene that writes any light value must list `lighting()`, and one that writes
none refuses it.
<!-- packages/engine-binding/src/scene.ts `checkDeclared`; scene-gl.test.mts and lighting.test.mts pin both directions -->

Every check runs before the canvas is touched: a rejected list leaves no half-built GL state, and
`createScene` has asked the canvas for a context zero times when it throws. The context it takes is
`webgl` with `alpha: false` — the canvas is opaque. A canvas's context is fixed at its first
`getContext` call, so a page that probes the canvas first must pass the same option.
<!-- packages/engine-binding/src/scene.ts `createScene`; lighting.test.mts counts the context calls of a rejection -->

`createScene` draws an engine the page moves itself when you pass an `Engine` instead of a `Track`.
Such a scene takes no dynamic inputs: `draw()` draws the engine's current state.

### The view distance

The engine draws the road, the ground and the objects up to a view distance ahead of the camera.
Three sources give it, and the first that sets it wins: the page's `loadTrack(..., { viewDistance })`,
then the road file's `"viewDistance"`, then the library's default of 200 metres. A value that is not
a number above 0 rejects the load with `VIEW_DISTANCE`. The stores are sized from the view distance,
so a large value on a dense track can outgrow one draw: the load succeeds, and `createScene` throws
`ROAD_CAPACITY` (or `FIELD_CAPACITY`).
<!-- packages/wasm-engine/src/engine.rs (the page's value wins); packages/moveby/README.md "How far the road draws"; apps/site/tests/view-distance.test.mts pins the far edge and the code's rule -->

### track.d.ts

The build writes `track.d.ts` beside the scene. It types the scene's `dynamic` names as a
`SceneDynamic` record, so `scene.draw({ … })` is checked by TypeScript before anything runs.
<!-- apps/site/samples/app/src/main.ts imports `SceneDynamic` from `./scene/track` -->
