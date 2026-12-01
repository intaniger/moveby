# moveby

A 3D road renderer. A Rust engine compiled to WebAssembly, raw WebGL 1 passes, and a small scene
language. One package, no bundler settings: the engine `.wasm` is prebuilt and the shaders are
inside the JavaScript.

## Install

```sh
npm install @i7r.tech/moveby
```

The package carries its own engine, so a page needs no Rust toolchain and no wasm plugin.

## Build the track

`moveby build` reads a scene (`.moveby`), a road (`road.json`) and an atlas sheet description
(`atlas.json`), and writes `track.bin`, `scene.wasm` and `track.d.ts` beside the scene:

```sh
npx moveby build scene.moveby road.json atlas.json
```

The command is Node with no dependencies at run time: the scene compiler is bundled in.

## Draw it

```ts
import {
  loadTrack, asset, createScene, backdrop, road, scenery, text,
} from "@i7r.tech/moveby";

const track = await loadTrack(trackBytes, sceneBytes, {
  assets: [asset("tree", { cell: 0, width: 6, height: 3 })],
});
const scene = createScene(canvas, track, [
  backdrop(),
  road(),
  scenery({ atlas: "/sprites.png" }),
  text({ atlas: "/glyphs.png" }),
]);
scene.draw({ position: 120, time: 0 });
```

The layer list is the page's choice; the library draws the layers in its own order and checks the
list against the track. `scene.draw({ … })` runs one frame of the scene module, then the passes.
Types are included: `track.d.ts` (written by `moveby build`) types the scene's own inputs.

## An atlas is a URL or an image

`scenery`, `text` and `field` take an atlas. An image (`TexImageSource`) uploads at once. A URL
fetches and decodes on its own, and the pass draws nothing until it arrives:

```ts
const scene = createScene(canvas, track, [backdrop(), road(), scenery({ atlas: "/sprites.png" })]);
await scene.ready; // rejects with a SCENE_ATLAS MovebyError if the fetch or the decode fails
```

## Errors

Every fault the library raises is a `MovebyError` with a stable `code` and a readable message.
`ERROR_MESSAGES[code]` holds the message text of every code, if a page needs it apart from the
error.

## License

Apache-2.0. The `moveby` command bundles the compiler of `moveby-lang` (Apache-2.0) and parts of
`langium` (MIT); see `docs/attribution.md`.
