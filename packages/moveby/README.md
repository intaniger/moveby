# moveby

A 3D road renderer. A Rust engine compiled to WebAssembly, raw WebGL 1 passes, and a small scene
language. One package, no bundler settings: the engine `.wasm` is prebuilt and the shaders are
inside the JavaScript. For coding agents, this package ships `docs/llms.txt` and
`docs/llms-full.txt` — the same text the site serves at `https://moveby.i7r.tech/llms.txt` and
`https://moveby.i7r.tech/llms-full.txt`.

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

## How far the road draws

The engine draws the road, the ground and the objects up to a view distance ahead of the camera.
The default is 200 metres. Three sources give it, and the first one that sets it wins:

1. the page: `loadTrack(trackBytes, sceneBytes, { viewDistance: 250 })`
2. the road file: `"viewDistance": 250` in `road.json` (it rides the track file)
3. the library's default, 200

A value that is not a number above 0 rejects the load with `VIEW_DISTANCE`, and nothing is built.
The stores are sized from the view distance, so a large value on a dense track can outgrow one
draw: the load succeeds, and the first `createScene` throws `ROAD_CAPACITY` (or `FIELD_CAPACITY`).
Lower the view distance, or make the track sparser.

## An atlas is a URL or an image

`scenery`, `text` and `field` take an atlas. An image (`TexImageSource`) uploads at once. A URL
fetches and decodes on its own, and the pass draws nothing until it arrives:

```ts
const scene = createScene(canvas, track, [backdrop(), road(), scenery({ atlas: "/sprites.png" })]);
await scene.ready; // rejects with a SCENE_ATLAS MovebyError if the fetch or the decode fails
```

## A sky image

`backdrop()` takes a ground colour and a sky. The sky is a colour, an image (`TexImageSource`), a URL,
or an object that holds one of the two:

```ts
const scene = createScene(canvas, track, [
  backdrop({ ground: [0.25, 0.22, 0.16], sky: { image: "/hills.png", color: [0.5, 0.8, 0.95], share: 0.4 } }),
  road(),
]);
await scene.ready; // a URL: SCENE_ATLAS if the fetch or the decode fails
```

The image stands on the horizon and moves sideways with the heading of the road.

- `share` is the part of the canvas height that the image takes, above 0 and at most 1. The default is
  0.5. The width follows the image's shape.
- `color` is the colour under the image. The default is white. It shows above the image, beside it,
  through its transparent parts, and until a URL image arrives.
- No edge shows while the image is drawn at least 1.25 canvas widths wide. So its width divided by its
  height must be at least `1.25 × canvasWidth / (share × canvasHeight)`. At the default share that is
  about 4.2 : 1 on a 1000 × 600 canvas, and 1.4 : 1 on a 390 × 700 canvas. A narrower image is not
  stretched: the colour shows beside it, on a bend or, if it is narrower than the canvas, always.
- The image is filtered `LINEAR` and has no mipmaps. Pixel art goes soft, and an image much larger than
  its drawn size shimmers when it moves.
- Transparency blends with premultiplied alpha. The library premultiplies a URL, an `<img>`, a canvas and
  `ImageData`. The browser cannot do it for an `ImageBitmap` at the upload: make your own one with
  `createImageBitmap(source, { premultiplyAlpha: "premultiply" })`.
- An image larger than the device's largest texture is a `SCENE_IMAGE_SIZE` error: `createScene` throws
  it for an image, and `scene.ready` rejects with it for a URL.

## Light

A scene without light draws every pixel at its full colour. Light comes from the scene file: an ambient
colour, a sky colour, and `light()` objects.

```
// Dusk: the colour of everything falls as the ride goes on.
out field ambient_r = interpolate position: 0 .. 200 -> 1 .. 0.10
out field ambient_g = interpolate position: 0 .. 200 -> 1 .. 0.12
out field ambient_b = interpolate position: 0 .. 200 -> 1 .. 0.25

// A street lamp: it shines in all directions.
object lamp = light() {
    x = 4, y = 5, z = 50, radius = 12,
    color_r = 1, color_g = 0.8, color_b = 0.5, glow = 2
}

// A lighthouse: yaw, pitch and cone make the light a beam.
object tower = light() {
    x = -30, y = 14, z = 160, radius = 80,
    color_r = 1, color_g = 1, color_b = 0.9, glow = 12,
    yaw = time, pitch = 0.1, cone = 0.2
}
```

The page lists `lighting()`. A scene that writes any light value needs it (`LAYER_UNLISTED`), and a scene
that writes none refuses it (`LAYER_MISSING`):

```ts
createScene(canvas, track, [backdrop(), road(), scenery({ atlas: "/sprites.png" }), lighting()]);
```

| Property | Meaning |
|---|---|
| `x, y, z` | the place, in world metres |
| `radius` | how far the light reaches, in metres. `0` lights nothing |
| `color_r, color_g, color_b` | the colour, each 0 to 1. A darker colour is a dimmer light |
| `glow` | the radius of the visible halo, in metres. `0` shows no halo |
| `yaw, pitch` | the aim of a beam, in radians. `yaw = 0` aims along +Z, and a positive `pitch` aims down |
| `cone` | the angle from the aim to the edge of the beam, in radians, 0 to π |

- A light declares all of `yaw`, `pitch` and `cone`, or none of them.
- `ambient_r, ambient_g, ambient_b` colour the road, the ground, the images and the text. Each is 0 to 1,
  and 1 when the scene leaves it out.
- `sky_r, sky_g, sky_b` colour the sky: its colour, its image and the clouds. One that the scene leaves out
  follows its `ambient_*`. Write 1, 1, 1 for a starry sky over a dark road.
- The nearest 8 lights in view light the scene. `lighting({ maxLights: 12 })` changes the limit, and each
  light costs GPU time at every pixel. A device with few shader uniforms holds fewer, at least 4. Every
  halo draws, whatever the limit is.
- The camera is wide, so a halo needs a large number: on a canvas 720 pixels high, a `glow` of 2 at 20
  metres has a radius of about 10 pixels.
- There are no shadows: a light shines through a hill and through a sign. A hill hides a halo. An image does
  not, so a lamp behind a tree still shows its halo.
- `backdrop({ ground })` is a plain colour. The ambient colour dims it, but a lamp shows there only with
  `field()`.

## An image for an asset while the page runs

The scene declares an asset and its objects at the build, and the load fixes the cell. The image the
cell shows, the page gives while it runs:

```ts
const pad = document.querySelector<HTMLCanvasElement>("canvas.pad")!;
pad.addEventListener("pointerup", () => scene.setAssetImage("drawing", pad));
```

The write goes into the asset's cell block, on the scenery sheet the GPU already holds. The next
`draw` shows it on every object that binds the asset. A second write replaces the first.

- The cell is transparent until the first write — a cell with no entry in `atlas.json` holds nothing.
  The write is refused with `SCENE_ASSET_IMAGE` until the sheet is there, so await `scene.ready`
  first when the sheet is a URL.
- The image fills the block: give the record the image's shape (`width`, `height`), or the image
  stretches onto the card. An image of another size is scaled to the block's own pixel size first.
- The cell samples `NEAREST`, so a small cell draws blocky when its card is large on the canvas.

## Errors

Every fault the library raises is a `MovebyError` with a stable `code` and a readable message.
`ERROR_MESSAGES[code]` holds the message text of every code, if a page needs it apart from the
error.

## License

Apache-2.0. The `moveby` command bundles the compiler of `moveby-lang` (Apache-2.0) and parts of
`langium` (MIT); see `docs/attribution.md`.
