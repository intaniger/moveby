## Errors

Two tables of codes, and they are not the same table.

The **load and the draw** raise codes the library knows. A library fault is a `MovebyError`: a
stable `code` and a readable message. An **engine** fault arrives as a plain `Error` whose message
**is** the code — the engine never ships English — so `ERROR_MESSAGES[error.message]` gives its text
too. The table below is every code of `ERROR_MESSAGES` and its message.
<!-- packages/engine-binding/src/errors.ts (`MovebyError`); packages/engine-binding/src/scene.ts:136-137 (an engine error's message is the code); packages/engine-binding/tests/errors.test.mts -->

{{errors}}

The **build** has its own diagnostics — `SCENE_COMPILE`, `SCENE_DEPTH`, `SCENE_LIMIT`,
`SCENE_VERIFY`, `SCENE_INTERNAL`, the check codes (`SCENE_KIND`, `SCENE_PROPERTY`, …), the road
codes (`ROAD_SCHEMA`, `ROUTE_FORM`, `ROUTE_HEIGHT`, `ROUTE_SHORT`, `CHANGE_ORDER`,
`CHANGE_PAST_END`, `FIELD_TILE`), the atlas codes (`ATLAS_SCHEMA`, `ATLAS_CELLS`, `ATLAS_IMAGE`,
`ATLAS_MISSING`), `FONT_SCHEMA`, and the engine's `WIRE_` codes. Those live in the build's exit
code and its printed line, not in `ERROR_MESSAGES`: `SCENE_COMPILE` is not a load-and-draw code.
<!-- packages/moveby-build/src/diagnostics.ts; packages/moveby-build/tests/diagnostics.test.mts pins every code's line and exit code; "Build and draw" above lists them -->

The messages above are the shipped text. When both a code and its text are needed apart from the
error, read them out of `ERROR_MESSAGES` — do not restate them in the page.
<!-- packages/engine-binding/src/scene.ts `ERROR_MESSAGES` doc comment -->
