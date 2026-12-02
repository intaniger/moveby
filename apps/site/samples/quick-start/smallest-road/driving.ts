import { createScene, loadTrack, road } from "@i7r.tech/moveby";
import type { SceneDynamic } from "./track"; // track.d.ts, written by moveby build

const bytes = async (url: string) => new Uint8Array(await (await fetch(url)).arrayBuffer());
const track = await loadTrack(await bytes("/track.bin"), await bytes("/scene.wasm"));
const scene = createScene<SceneDynamic>(document.querySelector("canvas")!, track, [road()]);
const trackLength = track.engine.track_length(); // metres along the route

function frame() {
  // How far the page is scrolled, from 0 to 1. A page that cannot scroll stays at 0.
  const scrollRange = document.documentElement.scrollHeight - innerHeight;
  const progress = scrollRange > 0 ? Math.min(Math.max(scrollY / scrollRange, 0), 1) : 0;

  scene.draw({ position: progress * trackLength });
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
