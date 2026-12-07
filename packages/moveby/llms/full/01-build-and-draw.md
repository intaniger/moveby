## Build and draw

### The command

`moveby build` reads a scene (`.moveby`), a road file (`road.json`) and — when the scene names
sprites or the ground names tiles — an atlas file (`atlas.json`). It writes three files beside the
scene: `track.bin` (the road and the objects, in the engine's own format), `scene.wasm` (the scene
module: the program that computes each frame's values) and `track.d.ts` (TypeScript types for the
values your page passes to `draw`).

```
usage: moveby build <scene.moveby> <road.json> [atlas.json] [--out <dir>] [--watch]
```

The command exits 0 after a build, 1 when an input is at fault, and 2 when the usage is wrong. A
fault prints one physical line: the place, two spaces, a stable code, two spaces, the message. A
line of the scene gives `file:line`, a place in a JSON file gives `file#/json/path`, anything else
gives `file` alone.

```
scene.moveby:12  SCENE_PROPERTY  the object tree_1 is missing its yaw
```
<!-- packages/moveby-build/src/command.ts `run` and `USAGE`; packages/moveby-build/src/diagnostics.ts `diagnosticLine`; packages/moveby-build/tests/diagnostics.test.mts pins every code's line and exit code -->

A scene fault's code begins `SCENE_`: `SCENE_COMPILE` for a program that does not compile,
`SCENE_DEPTH` for a block too deep, `SCENE_LIMIT` for a block too large, `SCENE_VERIFY` for a module
that does not verify, `SCENE_INTERNAL` for a compiler fault, and — from the library's own check —
`SCENE_HOST`, `SCENE_POSITION`, `SCENE_KIND`, `SCENE_PROPERTY`, `SCENE_NAME`, `SCENE_ASSET`,
`SCENE_USING`, `SCENE_TRACK`, `SCENE_DYNAMIC`, `SCENE_VALUE`. A road fault's code begins `ROAD_`,
`ROUTE_`, `CHANGE_` or `FIELD_`; an atlas fault's begins `ATLAS_`; a font fault's code is
`FONT_SCHEMA`. The engine can still refuse a number that the build's own checks let through; such a
fault keeps the engine's `WIRE_` code.
<!-- packages/moveby-build/src/diagnostics.ts; packages/moveby-build/tests/diagnostics.test.mts -->

The build writes each output on its own, through a temporary file and a rename. After a fault
nothing is written, and no temporary file is left behind.
<!-- packages/moveby-build/src/shell.ts `buildOnce`; packages/moveby-build/tests/diagnostics.test.mts ("outputs unchanged after an error") -->

`--watch` builds again after each burst of saves, and never for its own writes.
<!-- packages/moveby-build/src/watch.ts; packages/moveby-build/tests/watch.test.mts -->

### The road and the atlas

The road file names the route — as `segments`, or as GPS points — the lanes, the fields and the
view distance. The road's height is one continuous profile, not the raw rises: the build smooths the
rises so the slope ramps continuously across every boundary, and the whole road keeps its net rise.
A hill from raw GPS rises would crease at every point; drawn from this profile it does not.
<!-- packages/wasm-engine/src/route/polyline.rs `smooth_slopes`; packages/wasm-engine/tests/polyline_test.rs `xz_to_segments_smooths_elevation_into_c1_ramps_preserving_net_rise` -->

The atlas file describes a grid of cells and the image each cell holds. The packer scales each
image to fit its cell, keeps its aspect, and sits it at the bottom centre of the cell: a 300 × 200
image in a 256 × 256 cell lands 256 × 171, at the bottom. The engine stands a sprite on the bottom
centre of its card, so an image at the bottom of its cell stands on the ground. A cell with no entry
stays transparent.
<!-- packages/moveby-build/src/pack.ts `fitRect` and `packGrid`; packages/moveby-build/tests/pack.test.mts (`fitRect`) -->

### One frame

Your page drives the engine and calls `draw` for each frame. One frame always runs in the library's
own order, whatever order the page listed the layers in:

1. The scene module runs. It reads the frame's inputs and writes the values: the camera's seat, each
   object's place, size, turn and colour, and the light.
2. The canvas takes its CSS display size, the road and the ground draw (they are opaque and write
   depth), the ground colour and the sky fill, the billboards draw, the halos draw, and the labels
   draw last.
<!-- packages/engine-binding/src/scene.ts `draw` — the fixed order; packages/engine-binding/tests/scene-gl.test.mts pins the whole call log ("a scene listing every layer … makes the same calls") -->

The camera sits `position` metres along the route, `camera_x` metres to the road's right and
`camera_y` metres above the surface — 2 metres when the scene writes neither field. It looks along
the road. The camera is wide: its vertical view is 150°, so a metre of world is worth about
`0.268 / depth` of the half-screen. A 6 m card 30 m ahead is about 19 px tall on a canvas 720 px
high: `6 × 0.268 ÷ 30 × 360`.
<!-- packages/wasm-engine/src/base/consts.rs `TAN_75_DEG` / `CAMERA_DEPTH` / `CAMERA_HEIGHT`; packages/wasm-engine/src/camera.rs `project` (`scale = CAMERA_DEPTH / cz`) -->

Cards draw back to front, and the sort key is the camera depth of the card's **foot** — its base
point on the ground. The sort never reads a card's corners, so a turned or wide card cannot reorder
the draw by reaching toward or away from the camera.
<!-- packages/wasm-engine/src/layers/scenery.rs:188 and src/layers/text.rs:225; packages/wasm-engine/tests/scenery_test.rs `a_yawed_card_keeps_the_base_keyed_back_to_front_order` -->

Two culls run before anything draws. A card whose foot sits nearer than 0.25 m is near-plane
country: an **image** card drops whole when any one of its four corners dips inside that plane, and
a **label** drops only the one glyph whose corner dips — the rest of the row keeps drawing. At the
far end, a card past the view distance drops.
<!-- packages/wasm-engine/src/layers/scenery.rs:490-492 and src/layers/text.rs:388-390; scenery_test.rs `a_card_whose_foot_clears_near_plane_but_a_corner_dips_inside_it_is_culled`; text_test.rs `a_label_drops_the_glyph_inside_the_near_plane_and_keeps_the_others` -->

There is no back-face culling. A card reads from both of its sides, and nothing in the library
turns `CULL_FACE` on.
<!-- packages/engine-binding/tests/scene-gl.test.mts `no_pass_enables_back_face_culling` -->
