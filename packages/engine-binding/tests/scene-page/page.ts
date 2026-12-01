// The measurement page (scene-wasm-handoff Phase 5, decision 71). For each scene it loads the track
// and the scene module, composes a scene of `scenery()` and `text()` alone, draws 200 warm-up frames,
// then times 2,000 frames with `performance.now()` around `scene.draw`. A browser's clock can be
// coarser than a frame, so the page also reports the clock's step, the whole run's mean, and the share
// of frames that read one step or more. Three scenes, in order on one page: the guide's §6 scene on a
// one-segment road, the corpus-size scene, and the scene at the deepest call chain `toWasm` accepts — which a browser with a smaller stack, Safari's in particular, must
// still draw. Each result goes to the server that serves the page (`measure.ts`), and to the page.
import { createScene, scenery, text } from "../../src/scene";
import { asset, type Asset, loadTrack } from "../../src/scene-module";
import font from "../../../wasm-engine/tests/fixtures/minecraft_glyph_table.json";

interface Fixture {
  module?: string;
  moduleFile?: string;
  chain?: number;
  dynamic: string[];
}

const WARM_UP_FRAMES = 200;
const TIMED_FRAMES = 2000;
/// How far the playhead runs, in metres, before it starts again at 0: far enough for the camera to
/// reach every object, near enough that the objects stay around it.
const SPAN = { guide: 80, corpus: 1900, deep: 200 } as const;

// The page's engine comes from `@repo/wasm-engine`, which the import map sends to the engine linked
// by hand. Only the studio encoder is used here: the track is built in the page.
const { encode_config_bytes } = await import("@repo/wasm-engine");

const fixtures: { fixtures: Record<string, Fixture> } = await (await fetch("./scene-modules.json")).json();
const params = new URLSearchParams(location.search);
const run = params.get("run") ?? "manual";
const names = (params.get("scenes") ?? "guide,corpus,deep").split(",");

const canvas = document.querySelector("canvas") as HTMLCanvasElement;
// The scene copies the CSS size into the drawing buffer when they differ: fix both.
canvas.style.width = `${canvas.width}px`;
canvas.style.height = `${canvas.height}px`;

/// Count the draws, so a result says whether the passes had work. A frame with nothing in view
/// measures the module and the gather, not the passes.
const gl = canvas.getContext("webgl", { alpha: false }) as WebGLRenderingContext;
let draws = 0;
const drawElements = gl.drawElements.bind(gl);
gl.drawElements = (...args: Parameters<WebGLRenderingContext["drawElements"]>) => {
  draws += 1;
  drawElements(...args);
};

/// A track for a scene: a one-segment road of 222 m (two points 0.002° apart in longitude — the start
/// at the origin, +Z forward), an 8 × 8 atlas of 16-pixel cells, and the Minecraft font.
function trackBytes(): Uint8Array {
  return encode_config_bytes({
    polyline: "???oK",
    scenery: { atlas: { cols: 8, rows: 8, pxWidth: 16, pxHeight: 16 }, sprites: [], objects: [] },
    text: { font, labels: [] },
  });
}

/// A stand-in sheet for a layer's image: a canvas of the sheet's size, every cell a different tint.
function sheet(size: number, cells: number): TexImageSource {
  const image = document.createElement("canvas");
  image.width = size;
  image.height = size;
  const context = image.getContext("2d")!;
  const cell = size / cells;
  for (let row = 0; row < cells; row++) {
    for (let col = 0; col < cells; col++) {
      context.fillStyle = `hsl(${(row * cells + col) * (360 / (cells * cells))} 70% 55%)`;
      context.fillRect(col * cell, row * cell, cell, cell);
    }
  }
  return image;
}

/// The corpus scene's 24 looks, one cell each, as the bun test builds them; and the guide's one.
const LOOKS: Asset[] = Array.from({ length: 24 }, (_, i) =>
  asset(`a${i}`, { cell: i, width: 2 + (i % 5), height: 3 + (i % 4) }));
const TREE = asset("tree", { cell: 0, width: 6, height: 3 });

/// The smallest step of `performance.now()`, in microseconds: the clock's resolution on this page.
/// It spins until the clock has moved 200 times and keeps the smallest move.
function tickUs(): number {
  let smallest = Infinity;
  let last = performance.now();
  for (let moves = 0; moves < 200; ) {
    const now = performance.now();
    if (now !== last) {
      smallest = Math.min(smallest, now - last);
      last = now;
      moves += 1;
    }
  }
  return Math.round(smallest * 1000 * 100) / 100;
}

function base64(text: string): Uint8Array<ArrayBuffer> {
  const binary = atob(text);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

function moduleOf(fixture: Fixture): Promise<Uint8Array<ArrayBuffer>> | Uint8Array<ArrayBuffer> {
  return fixture.moduleFile
    ? fetch(`./${fixture.moduleFile}`).then((response) => response.arrayBuffer()).then((buffer) => new Uint8Array(buffer))
    : base64(fixture.module!);
}

async function measure(name: string): Promise<Record<string, unknown>> {
  const fixture = fixtures.fixtures[name]!;
  const started = performance.now();
  const track = await loadTrack(trackBytes(), await moduleOf(fixture), {
    assets: name === "corpus" ? LOOKS : [TREE],
  });
  const loadMs = performance.now() - started;
  const scene = createScene(canvas, track, [scenery({ atlas: sheet(128, 8) }), text({ atlas: sheet(256, 16) })]);

  const takesTime = fixture.dynamic.includes("time");
  const span = SPAN[name as keyof typeof SPAN];
  const samples = new Float64Array(TIMED_FRAMES);
  const tick = tickUs();
  draws = 0;
  let timedFrom = 0;
  for (let i = 0; i < WARM_UP_FRAMES + TIMED_FRAMES; i++) {
    const position = (i * 1.7) % span;
    const before = performance.now();
    if (i === WARM_UP_FRAMES) timedFrom = before;
    scene.draw(takesTime ? { position, time: i / 60 } : { position });
    const after = performance.now();
    if (i >= WARM_UP_FRAMES) samples[i - WARM_UP_FRAMES] = after - before;
  }
  // One clock read at each end of the timed run: the mean is exact to a step over 2,000 frames. It
  // holds the loop and two clock reads a frame too.
  const meanUs = ((performance.now() - timedFrom) * 1000) / TIMED_FRAMES;
  const ticked = samples.filter((sample) => sample > 0).length / TIMED_FRAMES;
  samples.sort();
  const at = (quantile: number): number => samples[Math.min(samples.length - 1, Math.floor(quantile * samples.length))]!;
  return {
    run,
    scene: name,
    userAgent: navigator.userAgent,
    chain: fixture.chain,
    trapped: false,
    isolated: crossOriginIsolated,
    tickUs: tick,
    loadMs: Math.round(loadMs * 10) / 10,
    frames: TIMED_FRAMES,
    meanUs: Math.round(meanUs * 10) / 10,
    medianUs: Math.round(at(0.5) * 1000),
    p95Us: Math.round(at(0.95) * 1000),
    tickedShare: Math.round(ticked * 1000) / 1000,
    drawsPerFrame: Math.round((draws / (WARM_UP_FRAMES + TIMED_FRAMES)) * 100) / 100,
  };
}

const results: Array<Record<string, unknown>> = [];
for (const name of names) {
  try {
    results.push(await measure(name));
  } catch (error) {
    results.push({
      run,
      scene: name,
      userAgent: navigator.userAgent,
      chain: fixtures.fixtures[name]!.chain,
      trapped: error instanceof WebAssembly.RuntimeError,
      error: String(error),
    });
  }
  await fetch("./result", { method: "POST", body: JSON.stringify(results.at(-1)) });
}
(document.querySelector("pre") as HTMLElement).textContent = JSON.stringify(results, null, 2);
document.title = "done";
