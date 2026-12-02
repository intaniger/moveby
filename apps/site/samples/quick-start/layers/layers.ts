import { asset, backdrop, createScene, loadTrack, scenery } from "@i7r.tech/moveby";
import type { SceneDynamic } from "./track"; // track.d.ts, written by moveby build

const bytes = async (url: string) => new Uint8Array(await (await fetch(url)).arrayBuffer());
const track = await loadTrack(await bytes("/track.bin"), await bytes("/scene.wasm"), {
  assets: [asset("tree", { cell: 0, width: 2, height: 3 })],
});

// Two layers only: the ground colour, and the scenery on it. This track holds a route and one tree,
// so it needs no other layer.
const scene = createScene<SceneDynamic>(document.querySelector("canvas")!, track, [
  backdrop({ ground: [0.6, 0.584, 0.165], sky: [0.53, 0.81, 0.98] }),
  scenery({ atlas: "/sprites.png" }),
]);

await scene.ready; // the sprite sheet is a URL: it arrives after createScene returns
scene.draw({ position: 5 });
