import { asset, backdrop, createScene, field, lighting, loadTrack, road, scenery, sky, text } from "@i7r.tech/moveby";
import type { SceneDynamic } from "./track"; // track.d.ts, written by moveby build

const bytes = async (url: string) => new Uint8Array(await (await fetch(url)).arrayBuffer());
const track = await loadTrack(await bytes("/track.bin"), await bytes("/scene.wasm"), {
  assets: [
    asset("pole", { cell: 2, width: 1.2, height: 10 }),
    asset("tree", { cell: 0, width: 8, height: 12 }),
  ],
});

// The scene writes light values, so the list holds lighting(): without it, createScene throws LAYER_UNLISTED.
// maxLights is how many lights shade the pixels at once. 8 is the default.
const scene = createScene<SceneDynamic>(document.querySelector("canvas")!, track, [
  backdrop({ ground: [0.35, 0.5, 0.2], sky: [0.53, 0.81, 0.98] }),
  road(),
  field({ atlas: "/fields.png" }),
  sky(),
  scenery({ atlas: "/sprites.png" }),
  text({ atlas: "/glyphs.png" }),
  lighting({ maxLights: 8 }),
]);
await scene.ready; // the three sheets are URLs: they arrive after createScene returns

const length = track.engine.track_length(); // metres along the route
function frame(now: number) {
  const seconds = now / 1000;
  scene.draw({
    position: (seconds * 12) % length, // 12 m a second
    time: seconds, // the searchlight turns with the clock
    dusk: 0.8, // 0 is day, 1 is night
    lamps: 1, // the reach of each lamp, as a part of its full radius
    beam: 1, // 0 switches the searchlight off
    halo: 1, // the size of each halo, as a part of its full size
  });
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
