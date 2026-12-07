// The bench page. It loads one playground variant with the PUBLISHED package (`@i7r.tech/moveby`, through the
// import map), draws it with all six layers, and times one pass over the whole ride. bench.mts drives it over
// DevTools. Each pass is a separate loop, so one probe never perturbs another:
//   cpu   performance.now() around scene.draw(): the library's main-thread time (JS + WASM + GL command encoding)
//   gpu   EXT_disjoint_timer_query TIME_ELAPSED around scene.draw(): the GPU time of the frame's commands
//   sync  performance.now() around scene.draw() + readPixels(1 px): CPU + IPC + GPU, serialized (pessimistic)
//   base  the same as sync, with a clear in place of scene.draw(): the floor of the sync pass
//   clear a clear alone: the floor of a traced frame (bench.mts --trace)
// Every pass also records the rAF interval before each frame: the delivered frame rate.
import * as moveby from "@i7r.tech/moveby";

const W = 1280;
const H = 720;

let state = null; // { id, scene, gl, canvas, trackLength, inputs, frameInput }

const bytes = async (url) => new Uint8Array(await (await fetch(url)).arrayBuffer());
const nextFrame = () => new Promise((resolve) => requestAnimationFrame(resolve));

function release() {
  if (!state) return;
  state.gl.getExtension("WEBGL_lose_context")?.loseContext();
  state.canvas.remove();
  state = null;
}

/// Load a variant exactly as Playground.svelte does: its assets, all six layers, the same atlases and colours.
async function load(variant) {
  release();
  const [trackBytes, sceneBytes] = await Promise.all([
    bytes(`/tracks/${variant.id}/track.bin`),
    bytes(`/tracks/${variant.id}/scene.wasm`),
  ]);
  const track = await moveby.loadTrack(trackBytes, sceneBytes, {
    assets: variant.assets.map((entry) => moveby.asset(entry.name, entry)),
  });
  const canvas = document.createElement("canvas");
  document.body.append(canvas);
  const scene = moveby.createScene(canvas, track, [
    moveby.backdrop({ ground: [0.35, 0.5, 0.2], sky: [0.53, 0.81, 0.98] }),
    moveby.road(),
    moveby.field({ atlas: "/fields.png" }),
    moveby.sky(),
    moveby.scenery({ atlas: "/sprites.png" }),
    moveby.text({ atlas: "/glyphs.png" }),
    ...(variant.lit ? [moveby.lighting()] : []), // bench.mts --lit
  ]);
  // Until the atlases arrive the passes draw nothing, and every timing would be falsely fast.
  await scene.ready;
  // The same context the library made (a canvas's context is fixed at its first getContext call).
  const gl = canvas.getContext("webgl", { alpha: false });
  const frameInput = {};
  for (const input of variant.inputs) frameInput[input.name] = 0;
  state = { id: variant.id, scene, gl, canvas, trackLength: track.engine.track_length(), inputs: variant.inputs, frameInput };
  // No size here: the library sizes the canvas at its first draw (sanity() reports the drawn size).
  return { trackLength: state.trackLength };
}

/// The inputs of frame i of n: the position sweeps the whole ride once, the clock runs at 120 Hz of
/// simulated time, a slider holds its initial value. A pure function of i, so every run draws the same frames.
function inputsAt(i, n) {
  const { inputs, frameInput, trackLength } = state;
  for (const input of inputs) {
    if (input.kind === "position") frameInput[input.name] = (i / n) * trackLength;
    else if (input.kind === "clock") frameInput[input.name] = i / 120;
    else frameInput[input.name] = input.initial ?? 0;
  }
  return frameInput;
}

/// Proof that the timed path draws: at three positions the canvas holds more than one colour on a 41 × 23
/// grid, and the picture differs between positions.
async function sanity() {
  const { gl, scene } = state;
  const shots = [];
  let W_ = 0;
  let H_ = 0;
  for (const at of [0.25, 0.5, 0.75]) {
    await nextFrame();
    scene.draw(inputsAt(Math.round(at * 1000), 1000));
    // Read the size after the draw: the library sizes the backing store to the CSS size inside draw().
    W_ = gl.drawingBufferWidth;
    H_ = gl.drawingBufferHeight;
    const pixels = new Uint8Array(W_ * H_ * 4);
    gl.readPixels(0, 0, W_, H_, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    const colours = new Set();
    let hash = 0;
    for (let gy = 0; gy < 23; gy++) {
      for (let gx = 0; gx < 41; gx++) {
        const x = Math.floor(((gx + 0.5) / 41) * W_);
        const y = Math.floor(((gy + 0.5) / 23) * H_);
        const o = (y * W_ + x) * 4;
        const c = (pixels[o] << 16) | (pixels[o + 1] << 8) | pixels[o + 2];
        colours.add(c);
        hash = (Math.imul(hash, 31) + c) | 0;
      }
    }
    shots.push({ at, colours: colours.size, hash });
  }
  const moves = new Set(shots.map((s) => s.hash)).size > 1;
  // The drawn size: the library sizes the backing store at draw time, so it is read here, after three draws.
  return { ok: shots.every((s) => s.colours > 1) && moves, shots, moves, width: W_, height: H_ };
}

/// One timed pass of n frames, after `warm` untimed frames that sweep the whole ride (they warm the JIT and
/// the GPU caches over every code path the timed frames take).
/// `record` (bench.mts --gc only): also keep, for every frame k = i + warm (warm frames included), the rAF
/// timestamp and the performance.now() window of the frame's work, so a trace event can be put on its frame.
function pass(kind, n, warm, record = false) {
  const { gl, scene } = state;
  const ext = kind === "gpu" ? gl.getExtension("EXT_disjoint_timer_query") : null;
  if (kind === "gpu" && !ext) return Promise.resolve(null);
  const time = new Float64Array(n).fill(NaN);
  const raf = new Float64Array(n).fill(NaN);
  const frameAt = record ? new Float64Array(n + warm).fill(NaN) : null;
  const workFrom = record ? new Float64Array(n + warm).fill(NaN) : null;
  const workTo = record ? new Float64Array(n + warm).fill(NaN) : null;
  const px = new Uint8Array(4);
  const pending = []; // [query, frame]
  let disjointFrames = 0;
  let i = -warm;
  let last;

  const poll = () => {
    // A disjoint event (a GPU clock change, a context switch) voids every query in flight.
    if (gl.getParameter(ext.GPU_DISJOINT_EXT)) {
      disjointFrames += pending.length;
      for (const [q] of pending) ext.deleteQueryEXT(q);
      pending.length = 0;
      return;
    }
    while (pending.length) {
      const [q, frame] = pending[0];
      if (!ext.getQueryObjectEXT(q, ext.QUERY_RESULT_AVAILABLE_EXT)) break;
      time[frame] = ext.getQueryObjectEXT(q, ext.QUERY_RESULT_EXT) / 1e6;
      ext.deleteQueryEXT(q);
      pending.shift();
    }
  };

  return new Promise((resolve) => {
    let drain = 0;
    function frame(now) {
      if (i >= n) {
        // Only the gpu pass has results in flight: wait for them (Chrome answers a query a frame or more later).
        if (ext && pending.length && drain++ < 240) {
          poll();
          requestAnimationFrame(frame);
          return;
        }
        const out = { time: Array.from(time), raf: Array.from(raf), disjointFrames, unresolved: pending.length };
        if (record) out.frames = { frameAt: Array.from(frameAt), workFrom: Array.from(workFrom), workTo: Array.from(workTo) };
        resolve(out);
        return;
      }
      requestAnimationFrame(frame);
      if (i >= 0 && last !== undefined) raf[i] = now - last;
      last = now;
      const input = i < 0 ? inputsAt(i + warm, warm) : inputsAt(i, n);
      if (record) {
        frameAt[i + warm] = now;
        workFrom[i + warm] = performance.now();
      }

      if (kind === "cpu") {
        const t0 = performance.now();
        scene.draw(input);
        const t1 = performance.now();
        if (i >= 0) time[i] = t1 - t0;
      } else if (kind === "gpu") {
        poll();
        const q = ext.createQueryEXT();
        ext.beginQueryEXT(ext.TIME_ELAPSED_EXT, q);
        scene.draw(input);
        ext.endQueryEXT(ext.TIME_ELAPSED_EXT);
        if (i >= 0) pending.push([q, i]);
        else ext.deleteQueryEXT(q);
      } else if (kind === "sync") {
        const t0 = performance.now();
        scene.draw(input);
        gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
        const t1 = performance.now();
        if (i >= 0) time[i] = t1 - t0;
      } else if (kind === "clear") {
        // The floor of a traced frame: one WebGL clear and no readback, so Chrome still composites a new canvas.
        const t0 = performance.now();
        gl.clearColor(0.35, 0.5, 0.2, 1);
        gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
        const t1 = performance.now();
        if (i >= 0) time[i] = t1 - t0;
      } else if (kind === "base") {
        const t0 = performance.now();
        gl.clearColor(0.35, 0.5, 0.2, 1);
        gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
        gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
        const t1 = performance.now();
        if (i >= 0) time[i] = t1 - t0;
      }
      if (record) workTo[i + warm] = performance.now();
      i++;
    }
    requestAnimationFrame(frame);
  });
}

/// What this browser and machine give the bench: isolation (timer resolution), the GPU, the extensions, the refresh.
async function caps() {
  let resolution = Infinity;
  let previous = performance.now();
  for (let k = 0; k < 200000; k++) {
    const now = performance.now();
    if (now > previous) resolution = Math.min(resolution, now - previous);
    previous = now;
  }
  const probe = document.createElement("canvas").getContext("webgl");
  const info = probe.getExtension("WEBGL_debug_renderer_info");
  const timer = probe.getExtension("EXT_disjoint_timer_query");
  const out = {
    userAgent: navigator.userAgent,
    crossOriginIsolated: self.crossOriginIsolated,
    timerResolutionMs: resolution,
    devicePixelRatio,
    renderer: info ? probe.getParameter(info.UNMASKED_RENDERER_WEBGL) : probe.getParameter(probe.RENDERER),
    vendor: info ? probe.getParameter(info.UNMASKED_VENDOR_WEBGL) : probe.getParameter(probe.VENDOR),
    timerQuery: Boolean(timer),
    timerQueryBits: timer ? timer.getQueryEXT(timer.TIME_ELAPSED_EXT, timer.QUERY_COUNTER_BITS_EXT) : 0,
    extensions: probe.getSupportedExtensions(),
  };
  probe.getExtension("WEBGL_lose_context")?.loseContext();
  const intervals = [];
  let last = await nextFrame();
  for (let k = 0; k < 240; k++) {
    const now = await nextFrame();
    intervals.push(now - last);
    last = now;
  }
  intervals.sort((a, b) => a - b);
  out.idleRafMedianMs = intervals[intervals.length >> 1];
  return out;
}

window.bench = { caps, load, sanity, pass, release, ready: true };
