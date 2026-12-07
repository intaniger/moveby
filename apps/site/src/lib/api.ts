// One sentence for each export of the package, written by hand. The names, the signatures and the sample links are
// read from the installed package (`server/api.ts`). `tests/api.test.mts` fails for an export with no sentence here,
// and for a sentence that names no export. It cannot tell that a sentence became wrong: read these again when the
// installed version changes.
//
// The order of the keys is the order of the page. A part between backticks is shown as code.
export const SENTENCES: Record<string, string> = {
  loadTrack:
    'Loads a track from the bytes of `track.bin` and `scene.wasm`: it compiles the scene module, fills its `using` inputs and its assets, and builds the engine.',
  asset:
    'Makes one look for `loadTrack`: the cell of the sprite sheet, the span in cells (1 × 1 when left out), and the size in metres.',
  createScene:
    'Makes a scene on a canvas from a list of layers, over a track from `loadTrack` or over an engine that your page moves itself. Pass the scene’s `SceneDynamic` type to check each `draw()` call.',
  Scene:
    '`draw()` draws one frame, `draw(dynamic)` runs the scene module first, `reset()` drops each `delta` clock, and `ready` resolves when every image given as a URL has arrived.',
  Track:
    'What `loadTrack` gives you: the engine and the scene module. `track.engine` is the WebAssembly engine, and `track.engine.track_length()` is the length of the route in metres.',
  LoadInputs:
    'The third argument of `loadTrack`: the asset records, each `using` input that is not an asset, and the `viewDistance` in metres — how far ahead the road draws. The page’s value wins over the track’s own; the default is 200.',
  Asset: 'One look record, as `asset()` makes it.',
  Layer: 'One entry of the layer list: what the seven layer functions return.',
  backdrop:
    'The ground colour below the horizon (black when left out) and the sky above it (white when left out). `sky` takes a colour, an image, an image URL, or `{ image, color, share }`.',
  road: 'The road surface and its lanes. `asphalt` is the colour of the surface, grey when left out.',
  field: 'The textured ground beside the road, from an atlas sheet, from one tile for each texture number, or both. Give at least one.',
  sky: 'The clouds above the horizon.',
  scenery: 'The sprites beside the road, drawn from a sprite sheet: an image or a URL.',
  text: 'The signs in the world, drawn from a glyph sheet: an image or a URL.',
  lighting:
    'The light of the scene: its `light()` objects, its ambient colour and its sky colour. List it when the scene writes a light value, and not otherwise. `maxLights` is how many lights shade the pixels at once (8 when left out).',
  Rgb: 'A colour: red, green and blue, each from 0 to 1.',
  MovebyError:
    'The error that the library’s JavaScript throws: an `Error` with a stable `code`. A fault that the engine finds, such as a cut track file in `loadTrack`, is a plain `Error` instead: see `ERROR_MESSAGES`.',
  ERROR_MESSAGES:
    'The message of every code. An error from the engine is a plain `Error` whose message is the code, so look that message up here.',
  CORE_ERRORS: 'The codes of the route and of the track file, and of the view distance.',
  SCENE_ERRORS: 'The codes of `createScene` and its canvas, layer list and images.',
  SCENE_MODULE_ERRORS: 'The codes of loading and running a scene module.',
  ROAD_ERRORS: 'The codes of the road layer.',
  FIELD_ERRORS: 'The codes of the field layer.',
  SCENERY_ERRORS: 'The codes of the scenery layer.',
  TEXT_ERRORS: 'The codes of the text layer.',
  trackTypes:
    'Writes the text of `track.d.ts` from a scene module’s host table. `moveby build` calls it for you, and a page does not need it.'
};
