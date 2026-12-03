import { createScene, loadTrack, road } from "@i7r.tech/moveby";
import type { SceneDynamic } from "./scene/track"; // track.d.ts, written by moveby build
import sceneUrl from "./scene/scene.wasm?url"; // ?url: Vite serves the file, and gives its address
import trackUrl from "./scene/track.bin?url";

const bytes = async (url: string) => new Uint8Array(await (await fetch(url)).arrayBuffer());
const track = await loadTrack(await bytes(trackUrl), await bytes(sceneUrl));
const scene = createScene<SceneDynamic>(document.querySelector("canvas")!, track, [road()]);

function frame(now: number) {
  scene.draw({ position: (now / 100) % track.engine.track_length() }); // 10 m each second
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
