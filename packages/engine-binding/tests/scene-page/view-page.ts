// The viewer page of the corpus scene: the binding draws `scene-corpus.wasm` on a straight road that is
// long enough for all of it. The playhead runs by itself; the slider moves it by hand. `time` is the
// time since the load, so the scene's pulses go on while the playhead stands.
import { backdrop, createScene, road, scenery, text } from "../../src/scene";
import { asset, loadTrack } from "../../src/scene-module";
import font from "../../../wasm-engine/tests/fixtures/minecraft_glyph_table.json";
// The page's engine, under the binding's name for it. Do not also import `./view-engine` by its path:
// bun 1.3.10 then writes a call of a helper that it does not emit (`__promiseAll`), and the page fails.
import { encode_config_bytes } from "@repo/wasm-engine";
import { glyphPng, sceneWasm } from "embed:files";
import { unzip } from "./view-unzip";

const byId = <T extends HTMLElement>(id: string): T => document.getElementById(id) as T;
const canvas = byId<HTMLCanvasElement>("view");
const slider = byId<HTMLInputElement>("position");
const play = byId<HTMLButtonElement>("play");
const speed = byId<HTMLSelectElement>("speed");
const readout = byId("readout");

/// The scene's 24 looks, one atlas cell each, with the sizes the bun test and the measurement give.
const LOOKS = Array.from({ length: 24 }, (_, i) =>
  asset(`a${i}`, { cell: i, width: 2 + (i % 5), height: 3 + (i % 4) }));

/// No art exists for a0–a23. This sheet has a tinted card with its name for each, 8 × 8 cells of
/// 64 pixels. The 2-pixel margin of a cell stays transparent.
function cards(): HTMLCanvasElement {
  const sheet = document.createElement("canvas");
  sheet.width = sheet.height = 512;
  const context = sheet.getContext("2d")!;
  context.textAlign = "center";
  context.textBaseline = "middle";
  context.font = "bold 24px system-ui, sans-serif";
  for (let i = 0; i < LOOKS.length; i++) {
    const x = (i % 8) * 64;
    const y = Math.floor(i / 8) * 64;
    // 137° is near the golden angle: neighbouring cards get hues far apart.
    context.fillStyle = `hsl(${(i * 137) % 360} 65% 52%)`;
    context.fillRect(x + 2, y + 2, 60, 60);
    // A bar at the top shows which way is up.
    context.fillStyle = "#fff";
    context.fillRect(x + 6, y + 6, 52, 5);
    context.fillStyle = "#111";
    context.fillText(`a${i}`, x + 32, y + 36);
  }
  return sheet;
}

async function main(): Promise<void> {
  // One straight segment of about 2.2 km: two points 0.02° apart in longitude. The scene places its
  // images up to z = 1940 and its labels up to z = 1974. The atlas size is the card sheet's.
  const trackBytes = encode_config_bytes({
    polyline: "???_|B",
    scenery: { atlas: { cols: 8, rows: 8, pxWidth: 512, pxHeight: 512 }, sprites: [], objects: [] },
    text: { font, labels: [] },
  });
  const track = await loadTrack(trackBytes, await unzip(sceneWasm), { assets: LOOKS });

  // A pass uploads its sheet when the scene is made: the image must be decoded by then.
  const glyphs = new Image();
  glyphs.src = glyphPng;
  await glyphs.decode();

  const scene = createScene(canvas, track, [
    backdrop({ ground: [0.2, 0.25, 0.18], sky: [0.5, 0.67, 0.88] }),
    road(),
    scenery({ atlas: cards() }),
    text({ atlas: glyphs }),
  ]);

  const end = Number(slider.max);
  let position = 0;
  let playing = true;
  const started = performance.now();
  let last = started;

  play.onclick = () => {
    playing = !playing;
  };
  slider.oninput = () => {
    position = Number(slider.value);
    playing = false;
  };

  const frame = (now: number): void => {
    // A frame after a hidden tab must not jump far: at most 0.1 s of travel.
    const seconds = Math.min(0.1, Math.max(0, now - last) / 1000);
    last = now;
    if (playing) {
      position = (position + seconds * Number(speed.value)) % end;
      slider.value = String(position);
    }
    scene.draw({ position, time: (now - started) / 1000 });
    play.textContent = playing ? "Pause" : "Play";
    readout.textContent = `${position.toFixed(0)} m of ${end} m`;
    requestAnimationFrame(frame);
  };
  frame(started);
}

main().catch((error) => {
  readout.textContent = `The scene did not load: ${error}`;
  console.error(error);
});
