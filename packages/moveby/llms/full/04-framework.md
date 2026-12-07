## The TypeScript framework

The entry exports what a page needs: `loadTrack`, `asset`, `createScene`, the seven layer factories
(`backdrop`, `road`, `field`, `sky`, `scenery`, `text`, `lighting`), `trackTypes`, `ERROR_MESSAGES`,
`MovebyError` and the error-code tables. The declarations below are the package's own, file for
file, with their doc comments — what the entry exports and what the engine glue offers, exactly as
shipped.

A `Scene` has four members:

- `draw(dynamic?)` runs one frame: the scene module first, then the passes. On a track scene the
  frame's inputs come from `dynamic`; on an engine scene `draw()` takes none.
- `reset()` drops every stored `WHEN` snapshot, for a replay from the start.
- `ready` is a promise for the images the scene names as URLs. A URL atlas fetches and decodes on
  its own; the pass draws nothing until it arrives, and a failed fetch rejects `ready` with
  `SCENE_ATLAS`.
- `setAssetImage(name, image)` writes a new image into an asset's cell of the sprite sheet while the
  page runs. The next `draw` shows it on every object that binds the asset. The write is refused
  with `SCENE_ASSET_IMAGE` until the sheet is there — await `scene.ready` first when the sheet is a
  URL.

The canvas takes its CSS display size at each draw, and the picture follows it. The library ignores
`devicePixelRatio` entirely: a canvas that CSS shows larger than its pixel size draws soft, and a
page that wants crisp pixels sizes the canvas itself (`canvas.width = clientWidth *
devicePixelRatio`) before it draws. There is no `dispose`: a scene holds what it built until the
page drops it.
<!-- packages/engine-binding/src/scene.ts `draw` (canvas.width = canvas.clientWidth; no DPR anywhere in the library); the declarations block below shows every export — there is no `dispose` among them -->

{{declarations}}
