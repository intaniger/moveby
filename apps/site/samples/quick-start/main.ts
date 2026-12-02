import {
  asset, backdrop, createScene, field, loadTrack, road, scenery, sky, text,
} from "@i7r.tech/moveby";
import type { SceneDynamic } from "./track"; // track.d.ts, written by moveby build

const bytes = async (url: string) => new Uint8Array(await (await fetch(url)).arrayBuffer());
const track = await loadTrack(await bytes("/track.bin"), await bytes("/scene.wasm"), {
  assets: [asset("tree", { cell: 0, width: 2, height: 3 })],
});

const scene = createScene<SceneDynamic>(document.querySelector("canvas")!, track, [
  backdrop({ ground: [0.6, 0.584, 0.165], sky: [0.53, 0.81, 0.98] }),
  road(),
  sky(),
  field({ atlas: "/fields.png" }),
  scenery({ atlas: "/sprites.png" }),
  text({ atlas: "/glyphs.png" }),
]);

await scene.ready; // the atlases are URLs: they arrive after createScene returns

function frame(now: number) {
  scene.draw({
    position: 120,
    time: now / 1000,
  });
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
