// The Chrome check of the playground (docs-site Phase 3): a separate Chrome instance over the DevTools
// protocol (the pattern of packages/moveby/scripts/smoke.mts) opens the BUILT site, and for each variant
//   - draws it at three positions, with every layer that the track can use and with one layer fewer: the canvas holds drawn
//     pixels across a 41 × 23 grid, in more than one colour, and the picture moves with the position;
//   - removes a layer whose content the track holds, and the page shows the library's error;
//   - leaves no console error.
// The lit variant (Night ride) has its own part: the lighting() box is in its layer list and in no other, and the
// canvas gets brighter with each light (dusk, lamps, halo, a turn of the beam): `lighting: ok`.
// It also RUNS the Quick Start's and the lighting page's TypeScript samples: each one, with its types stripped, in a plain page
// with an import map, beside the files its folder built. A sample that throws, or draws nothing, is a
// fault. And a Chrome with WebGL off shows the library's WEBGL_UNSUPPORTED message in the playground.
// The home page draws Launch Night at three positions and its three curve rows, each with a canvas of its own, and
// /showcase/ draws five plots (`showcase: ok`).
// site-analytics: it counts the requests that a 127.0.0.1 page makes to PostHog (0), and it fails if the analytics gate is open
// there. Then a Chrome that serves the production origin from build/ runs the three states of a visitor (before a choice,
// Reject, Accept) against the real client, with every PostHog request answered in the check, and never sent.
// It prints `playground: ok` and exits 0, or names the fault and exits 1.
//
//   bun run --cwd apps/site build && bun run apps/site/scripts/check.mts
//
// Chrome is the one this machine has; set CHROME_PATH to use another.
import { existsSync, mkdtempSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { gunzipSync } from "node:zlib";
import { join } from "node:path";
import { ROWS, curveOf } from "../src/lib/curves.ts";
import { ORIGIN } from "../src/lib/meta.ts";
import { routes } from "../tests/built.mts";
import { SAMPLES, SITE, buildSample, variantFolders, variantId } from "./samples.mts";

const BUILD = join(SITE, "build");
const CHROME = process.env.CHROME_PATH ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const PORT = 9334;
const PACKAGE = join(SITE, "node_modules/@i7r.tech/moveby");
const STATIC = join(SITE, "static");

if (!existsSync(join(BUILD, "playground/index.html"))) {
  throw new Error('apps/site/build/ is missing: run "bun run --cwd apps/site build" first');
}

// ── Serving the built site ─────────────────────────────────────────────────────

/// The built folder, as a static host serves it: a path with no file is its index.html.
function serve() {
  return Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    fetch(request) {
      const path = decodeURIComponent(new URL(request.url).pathname);
      const file = join(BUILD, path.endsWith("/") ? `${path}index.html` : path);
      // This folder only: a path that climbs out of it is not served.
      if (!file.startsWith(BUILD) || !existsSync(file)) return new Response("not found", { status: 404 });
      return new Response(Bun.file(file));
    },
  });
}

// ── One page of Chrome, over the DevTools protocol ─────────────────────────────

interface Page {
  /// Evaluate an expression in the page; a promise is awaited.
  evaluate<T>(expression: string): Promise<T>;
  navigate(url: string): Promise<void>;
  /// A PNG of the page, as base64. `whole` takes the whole page, not the part in view.
  screenshot(whole?: boolean): Promise<string>;
  problems: string[];
  /// What the page wrote with console.log.
  logs: string[];
  /// The URL of every request that the page started, in order (site-analytics: a request to PostHog is a fault).
  requests: string[];
  /// The events that the page sent to PostHog: each ingest request is gzip JSON, read here for the consent proof.
  posted: { event: string; properties: Record<string, any> }[];
  /// Answer the requests that match `Fetch.enable`'s patterns yourself. A handler that returns nothing leaves the
  /// default: an empty 200. The default is what keeps a request to PostHog from leaving this machine.
  intercept(handler: (url: string) => Promise<Reply | undefined>): void;
  /// Run a script in every page, before the page's own scripts.
  beforeLoad(source: string): Promise<void>;
  /// One DevTools command, for what the page cannot do itself: a viewport size, a media feature.
  send(method: string, params?: object): Promise<any>;
  close(): Promise<void>;
}

const isPostHog = (url: string) => /(^|\.)posthog\.com$/.test(new URL(url).hostname);

/// A reply that `Fetch.fulfillRequest` sends, with the body as bytes.
interface Reply {
  status: number;
  type: string;
  body: Uint8Array;
}

async function openChrome(port = PORT): Promise<Page> {
  const profile = mkdtempSync(join(tmpdir(), "moveby-site-check-"));
  const instance = Bun.spawn(
    [CHROME, `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, "--no-first-run",
      "--no-default-browser-check", "--window-size=1100,900", "about:blank"],
    { stdout: "ignore", stderr: "ignore" },
  );
  type Target = { type: string; webSocketDebuggerUrl?: string };
  let target: Target | undefined;
  for (let attempt = 0; attempt < 100 && !target; attempt++) {
    await Bun.sleep(200);
    const list = await fetch(`http://127.0.0.1:${port}/json/list`)
      .then((response) => response.json() as Promise<Target[]>)
      .catch(() => [] as Target[]);
    target = list.find((entry) => entry.type === "page" && entry.webSocketDebuggerUrl);
  }
  if (!target?.webSocketDebuggerUrl) throw new Error("the Chrome instance opened no DevTools page");

  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise<void>((resolve, reject) => {
    socket.addEventListener("open", () => resolve(), { once: true });
    socket.addEventListener("error", () => reject(new Error("no DevTools connection")), { once: true });
  });
  const problems: string[] = [];
  const logs: string[] = [];
  const requests: string[] = [];
  const posted: { event: string; properties: Record<string, any> }[] = [];
  let intercepting: ((url: string) => Promise<Reply | undefined>) | undefined;
  let next = 0;
  const waiting = new Map<number, (reply: { result?: any; error?: { message: string } }) => void>();
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(String(event.data));
    if (message.id !== undefined) {
      waiting.get(message.id)?.(message);
      waiting.delete(message.id);
    } else if (message.method === "Runtime.exceptionThrown") {
      problems.push(`exception: ${message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text}`);
    } else if (message.method === "Runtime.consoleAPICalled" && message.params.type === "log") {
      logs.push(message.params.args.map((arg: any) => arg.value ?? arg.description).join(" "));
    } else if (message.method === "Runtime.consoleAPICalled" && message.params.type === "error") {
      problems.push(`console.error: ${message.params.args.map((arg: any) => arg.value ?? arg.description).join(" ")}`);
    } else if (message.method === "Network.requestWillBeSent") {
      requests.push(message.params.request.url);
      const bytes = message.params.request.postDataEntries?.[0]?.bytes;
      if (isPostHog(message.params.request.url) && bytes) {
        try {
          const body = JSON.parse(gunzipSync(Buffer.from(bytes, "base64")).toString());
          posted.push(...(Array.isArray(body) ? body : (body.batch ?? [body])));
        } catch {
          // A body that is not gzip JSON is counted as a request, and not read.
        }
      }
    } else if (message.method === "Fetch.requestPaused") {
      // A request to PostHog never leaves this machine, with the gate open or closed: it is counted above, and answered here.
      (async () => {
        const reply = await intercepting?.(message.params.request.url);
        await send("Fetch.fulfillRequest", {
          requestId: message.params.requestId,
          responseCode: reply?.status ?? 200,
          responseHeaders: [
            { name: "Content-Type", value: reply?.type ?? "text/plain" },
            { name: "Access-Control-Allow-Origin", value: "*" },
          ],
          body: Buffer.from(reply?.body ?? new Uint8Array()).toString("base64"),
        });
      })().catch(() => {});
    } else if (message.method === "Log.entryAdded" && message.params.entry.level === "error") {
      problems.push(`log: ${message.params.entry.text} ${message.params.entry.url ?? ""}`);
    }
  });
  const send = (method: string, params: object = {}) =>
    new Promise<any>((resolve, reject) => {
      const id = ++next;
      waiting.set(id, (reply) => (reply.error ? reject(new Error(`${method}: ${reply.error.message}`)) : resolve(reply.result)));
      socket.send(JSON.stringify({ id, method, params }));
    });
  await send("Runtime.enable");
  await send("Log.enable");
  await send("Page.enable");
  await send("Network.enable");
  await send("Fetch.enable", { patterns: [{ urlPattern: "*posthog.com*" }] });

  return {
    problems,
    logs,
    requests,
    posted,
    intercept(handler) {
      intercepting = handler;
    },
    async beforeLoad(source) {
      await send("Page.addScriptToEvaluateOnNewDocument", { source });
    },
    async evaluate<T>(expression: string) {
      const reply = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (reply.exceptionDetails) throw new Error(`in the page: ${reply.exceptionDetails.exception?.description ?? reply.exceptionDetails.text}`);
      return reply.result.value as T;
    },
    async navigate(url) {
      await send("Page.navigate", { url });
    },
    async screenshot(whole = false) {
      return (await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: whole })).data as string;
    },
    send,
    async close() {
      try {
        await send("Browser.close");
      } catch {
        // Chrome closes the socket as it answers.
      }
      socket.close();
      instance.kill();
      await instance.exited;
      rmSync(profile, { recursive: true, force: true });
    },
  };
}

// ── What the check does in the page ────────────────────────────────────────────

/// Wait until a condition of the page holds, polling it.
async function until(page: Page, what: string, condition: string, seconds = 30): Promise<void> {
  const deadline = Date.now() + seconds * 1000;
  while (Date.now() < deadline) {
    if (await page.evaluate<boolean>(`Boolean(${condition})`)) return;
    await Bun.sleep(100);
  }
  throw new Error(`timed out waiting for ${what}`);
}

const READY = `document.querySelector('.playground')?.dataset.status === 'ready'`;
/// The same, for the playground inside `root` (a selector). On the home page the hero is the first playground of the
/// document, so the unscoped reads below read the hero. A curve row reads through its own `root`.
const readyIn = (root: string) => `document.querySelector('${root} .playground')?.dataset.status === 'ready'`;

/// A 41 × 23 grid of the canvas, read in the animation frame that follows the page's own draw. Twenty-five
/// points miss a small moving object over a road that looks the same at every position (Launch Night).
const sampleIn = (root: string) => `new Promise((resolve) => requestAnimationFrame(() => {
  const canvas = document.querySelector('${root} .pg-stage canvas');
  const gl = canvas.getContext('webgl');
  const out = [];
  for (let row = 0; row < 23; row++) {
    const y = Math.floor(canvas.height * (row + 0.5) / 23);
    const strip = new Uint8Array(canvas.width * 4);
    gl.readPixels(0, y, canvas.width, 1, gl.RGBA, gl.UNSIGNED_BYTE, strip);
    for (let col = 0; col < 41; col++) {
      const at = Math.floor((col + 0.5) * canvas.width / 41) * 4;
      out.push(strip[at] + ',' + strip[at + 1] + ',' + strip[at + 2] + ',' + strip[at + 3]);
    }
  }
  resolve(out);
}))`;
const SAMPLE = sampleIn("");

/// A range input set the way a reader sets it: a value, then the event the page listens to. `root` scopes it to one
/// playground, as `sampleIn` does.
const setRange = (name: string, value: number, root = "") => `(() => {
  const input = document.querySelector('${root} input[type=range][name="${name}"]');
  input.value = String(${value});
  input.dispatchEvent(new Event('input', { bubbles: true }));
})()`;

/// The drawn canvas: no pixel is the browser's blank black, and the 25 are not one colour.
function drawn(samples: string[], where: string): void {
  if (samples.some((pixel) => pixel === "0,0,0,0")) throw new Error(`${where}: a pixel is blank: ${samples}`);
  if (new Set(samples).size < 3) throw new Error(`${where}: the canvas has fewer than 3 colours: ${[...new Set(samples)]}`);
}

async function checkVariant(page: Page, id: string): Promise<void> {
  await page.evaluate(`(() => {
    const select = document.querySelector('.playground select');
    select.value = ${JSON.stringify(id)};
    select.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await until(page, `${id} to load`, `${READY} && document.querySelector('.playground select').value === ${JSON.stringify(id)}`);
  // A variant with a clock input (Launch Night) runs it by default. Pause it, so the reads below differ
  // only by the position. A variant without one has no button, and the click is skipped.
  await page.evaluate(`document.querySelector('.pg-controls button')?.click()`);
  const max = Number(await page.evaluate<string>(`document.querySelector('input[type=range][name=position]').max`));
  if (!(max > 100)) throw new Error(`${id}: the position slider spans ${max} m`);

  // Two layer lists: every layer that the track can use, and all but the sky.
  const pictures: string[][] = [];
  for (const list of ["all layers", "no sky layer"]) {
    if (list === "no sky layer") {
      await page.evaluate(`document.querySelector('input[type=checkbox][name=sky]').click()`);
      await until(page, "the scene without the sky", READY);
      // One read: the fault box can leave the page between two.
      const refusal = await page.evaluate<string | null>(`document.querySelector('[data-fault]')?.textContent ?? null`);
      if (refusal !== null) throw new Error(`${id}: the library refused the list without the sky: ${refusal}`);
    }
    for (const fraction of [0.1, 0.5, 0.9]) {
      await page.evaluate(setRange("position", Math.round(max * fraction)));
      await Bun.sleep(150);
      const samples = await page.evaluate<string[]>(SAMPLE);
      if (process.env.SCREENSHOTS) {
        const file = join(process.env.SCREENSHOTS, `${id}-${list.replace(/ /g, "-")}-${Math.round(fraction * 100)}.png`);
        await Bun.write(file, Buffer.from(await page.screenshot(), "base64"));
      }
      drawn(samples, `${id}, ${list}, at ${Math.round(fraction * 100)} %`);
      pictures.push(samples);
    }
  }
  if (new Set(pictures.slice(0, 3).map((picture) => picture.join("|"))).size < 2) {
    throw new Error(`${id}: the picture does not change with the position`);
  }

  // A list the library refuses: the page shows the error, and the last scene keeps drawing.
  await page.evaluate(`document.querySelector('input[type=checkbox][name=scenery]').click()`);
  await until(page, "the library's error", `document.querySelector('[data-fault]')`);
  const fault = await page.evaluate<string>(`document.querySelector('[data-fault]').dataset.fault`);
  if (fault !== "LAYER_UNLISTED") throw new Error(`${id}: removing scenery gave ${fault}, not LAYER_UNLISTED`);
  drawn(await page.evaluate<string[]>(SAMPLE), `${id}, after the refused list`);
  // The refused toggle goes back, and the sky comes back for the next variant.
  const scenery = await page.evaluate<boolean>(`document.querySelector('input[type=checkbox][name=scenery]').checked`);
  if (!scenery) throw new Error(`${id}: the scenery checkbox stayed off after the refusal`);
  await page.evaluate(`document.querySelector('input[type=checkbox][name=sky]').click()`);
  await until(page, "the sky layer back", `${READY} && !document.querySelector('[data-fault]')`);
}

// ── The lit variant: the light, in numbers ─────────────────────────────────────

/// The mean of red + green + blue over the whole canvas, read in the animation frame that follows the page's own draw.
/// The 41 × 23 grid of `SAMPLE` is too coarse for a halo that is a few pixels wide. With `shot`, the canvas itself
/// comes back too, as a PNG data URL taken in the same frame.
const meanOf = (shot: boolean) => `new Promise((resolve) => requestAnimationFrame(() => {
  const canvas = document.querySelector('.pg-stage canvas');
  const gl = canvas.getContext('webgl');
  const px = new Uint8Array(canvas.width * canvas.height * 4);
  gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, px);
  let sum = 0;
  for (let at = 0; at < px.length; at += 4) sum += px[at] + px[at + 1] + px[at + 2];
  resolve({ mean: sum / (canvas.width * canvas.height), png: ${shot} ? canvas.toDataURL('image/png') : '' });
}))`;

/// The `lighting()` checkbox is in a variant's layer list exactly when its manifest says `"lighting": true`. The
/// manifest equals the scene (`tests/playground.test.mts`), so this reads the Playground's own rule.
async function checkLightingBox(page: Page, id: string): Promise<void> {
  const flag = variantFolders()
    .filter((folder) => variantId(folder) === id)
    .map((folder) => JSON.parse(readFileSync(join(folder, "variant.json"), "utf8")).lighting === true)[0];
  const listed = await page.evaluate<boolean>(`Boolean(document.querySelector('.pg-layers input[name="lighting"]'))`);
  if (listed !== flag) throw new Error(`${id}: the layer list ${listed ? "has" : "lacks"} lighting(), and its manifest says ${flag}`);
}

/// What the lit variant's light does to the canvas. Each input of the scene is set the way a reader sets it, and
/// the mean brightness of the canvas is read. Day against night: the ambient colour. Lamps, halo and beam, each on
/// its own over a dark scene: each one must add light. The clock is paused, so the beam stands still.
async function checkLighting(page: Page, id: string): Promise<void> {
  await page.evaluate(`(() => {
    const select = document.querySelector('.playground select');
    select.value = ${JSON.stringify(id)};
    select.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await until(page, `${id} to load`, `${READY} && document.querySelector('.playground select').value === ${JSON.stringify(id)}`);
  // The clock keeps its state across variants, so set it by its button's label: "Pause" while it runs, "Run" while it waits.
  const clock = async (run: boolean): Promise<void> => {
    const label = await page.evaluate<string>(`document.querySelector('.pg-controls button').textContent.trim()`);
    if ((label === "Pause") !== run) await page.evaluate(`document.querySelector('.pg-controls button').click()`);
  };
  await clock(false);

  const mean = async (label: string, inputs: Record<string, number>): Promise<number> => {
    for (const [name, value] of Object.entries(inputs)) await page.evaluate(setRange(name, value));
    await Bun.sleep(150);
    const read = await page.evaluate<{ mean: number; png: string }>(meanOf(Boolean(process.env.SCREENSHOTS)));
    if (process.env.SCREENSHOTS) {
      await Bun.write(join(process.env.SCREENSHOTS, `${id}-light-${label}.png`), Buffer.from(read.png.split(",")[1]!, "base64"));
    }
    return read.mean;
  };
  const dark = { dusk: 1, lamps: 0, beam: 0, halo: 0 };
  // The first lamp stands 20 m ahead of the camera at 10 m. The searchlight tower is 50 m ahead of 150 m.
  await page.evaluate(setRange("position", 10));
  const night = await mean("night", dark);
  const day = await mean("day", { ...dark, dusk: 0 });
  const lamps = await mean("lamps", { ...dark, lamps: 1 });
  const halo = await mean("halo", { ...dark, halo: 1 });
  // The beam turns with the clock, so one read can catch it aimed away from the camera. The tower is 25 m ahead of
  // 125 m. Let the clock run for one turn (2 pi s), and read every 0.45 s: the beam must light the canvas at some
  // moment, and the picture must change as it turns.
  await page.evaluate(setRange("position", 125));
  const nightFar = await mean("night-125", dark);
  await page.evaluate(setRange("beam", 1));
  await clock(true);
  const turn: number[] = [];
  for (let read = 0; read < 16; read++) {
    await Bun.sleep(450);
    turn.push((await page.evaluate<{ mean: number }>(meanOf(false))).mean);
  }
  await clock(false);
  const beam = Math.max(...turn);
  const dim = Math.min(...turn);
  await mean("all-125", { dusk: 1, lamps: 1, beam: 1, halo: 1 });
  console.log(
    `lighting: mean red+green+blue: night ${night.toFixed(2)}, day ${day.toFixed(2)}, lamps ${lamps.toFixed(2)}, halo ${halo.toFixed(2)}; ` +
      `at 125 m: night ${nightFar.toFixed(2)}, beam from ${dim.toFixed(2)} to ${beam.toFixed(2)}`,
  );
  if (!(day > 2 * night)) throw new Error(`${id}: dusk 0 (${day}) is not twice as bright as dusk 1 (${night})`);
  if (!(lamps > night + 1)) throw new Error(`${id}: the lamps add no light: ${night} with them off, ${lamps} on`);
  if (!(halo > night + 0.05)) throw new Error(`${id}: the halos add no light: ${night} with them off, ${halo} on`);
  if (!(beam > nightFar + 1)) throw new Error(`${id}: the beam adds no light: ${nightFar} with it off, ${beam} at its best`);
  if (!(beam - dim > 1)) throw new Error(`${id}: the beam does not move: ${dim} to ${beam} over one turn`);

  // The library's own refusal: a lit track without lighting() is LAYER_UNLISTED, and the last scene keeps drawing.
  await page.evaluate(`document.querySelector('input[type=checkbox][name=lighting]').click()`);
  await until(page, "the library's error", `document.querySelector('[data-fault]')`);
  const fault = await page.evaluate<string>(`document.querySelector('[data-fault]').dataset.fault`);
  if (fault !== "LAYER_UNLISTED") throw new Error(`${id}: removing lighting() gave ${fault}, not LAYER_UNLISTED`);
  const back = await page.evaluate<boolean>(`document.querySelector('input[type=checkbox][name=lighting]').checked`);
  if (!back) throw new Error(`${id}: the lighting checkbox stayed off after the refusal`);
  drawn(await page.evaluate<string[]>(SAMPLE), `${id}, after the refused list`);
}

/// The playground of the lighting page itself (`<Playground variant="night-ride" autoplay />`). The Playground
/// checks above drive the variant through the picker of `/playground/`. A first mount takes its layers from another
/// path, so this one reads the page as a reader gets it: `lighting()` is ticked and there is no refusal, the canvas
/// draws, and the lamps add light.
async function checkLightingPage(page: Page): Promise<void> {
  const shown = await page.evaluate<string>(`document.querySelector('.playground select').value`);
  if (shown !== "night-ride") throw new Error(`the lighting page shows ${shown}, not night-ride`);
  const ticked = await page.evaluate<boolean>(`document.querySelector('input[type=checkbox][name=lighting]')?.checked === true`);
  if (!ticked) throw new Error("the lighting page starts with lighting() not ticked");
  if (await page.evaluate<boolean>(`Boolean(document.querySelector('[data-fault]'))`)) throw new Error("the lighting page starts with a refusal");
  drawn(await page.evaluate<string[]>(SAMPLE), "the lighting page");
  // A reader's first touch stops the autoplay. The first lamp stands 20 m ahead of the camera at 10 m.
  const mean = async (inputs: Record<string, number>): Promise<number> => {
    for (const [name, value] of Object.entries(inputs)) await page.evaluate(setRange(name, value));
    await Bun.sleep(150);
    return (await page.evaluate<{ mean: number }>(meanOf(false))).mean;
  };
  await page.evaluate(setRange("position", 10));
  const dark = await mean({ dusk: 1, lamps: 0, beam: 0, halo: 0 });
  const lit = await mean({ lamps: 1 });
  if (!(lit > dark + 1)) throw new Error(`the lighting page: the lamps add no light: ${dark} with them off, ${lit} on`);
  console.log(`lighting page: mean red+green+blue ${dark.toFixed(2)} with the lamps off, ${lit.toFixed(2)} on`);
}

// ── The Quick Start samples, run ───────────────────────────────────────────────

/// What a drawn canvas must show. `black` is the share of pure-black pixels the sample may leave: the library
/// makes its context with `alpha: false`, so a pixel that no layer drew reads 0,0,0,255.
interface Runnable {
  file: string;
  /// "draw": the canvas holds a picture. "log": the sample writes its result with console.log.
  expect: { kind: "draw"; maxBlack: number; minColours: number } | { kind: "log"; lines: number };
}

const RUNNABLE: Runnable[] = [
  { file: "quick-start/main.ts", expect: { kind: "draw", maxBlack: 0, minColours: 3 } },
  // backdrop() colours every pixel with two colours (ground, sky); the tree is a third.
  { file: "quick-start/layers/layers.ts", expect: { kind: "draw", maxBlack: 0, minColours: 3 } },
  // road() alone: the pixels beside the road stay black.
  { file: "quick-start/smallest-road/driving.ts", expect: { kind: "draw", maxBlack: 0.95, minColours: 2 } },
  { file: "quick-start/errors.ts", expect: { kind: "log", lines: 2 } },
  // The lighting page's code: the seven layers with lighting() last, a lit night scene. Its picture holds the dark
  // ground, the lit road and the sky, and a pixel that no layer drew would read as black.
  { file: "lighting/night-ride/main.ts", expect: { kind: "draw", maxBlack: 0.5, minColours: 3 } },
];

/// Make every WebGL context keep its drawing buffer. The browser clears that buffer after it shows a frame, and
/// a sample that draws once (layers.ts) would read as black a moment later. The samples are not changed.
const KEEP_BUFFER = `(() => {
  const getContext = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (type, attributes) {
    return getContext.call(this, type, { ...attributes, preserveDrawingBuffer: true });
  };
})();`;

/// A server for one sample: a plain page, an import map to the installed package, the sample with its types
/// stripped, and the files of its folder and `static/` at the paths the sample fetches.
function serveSample(file: string) {
  const folder = join(SAMPLES, file.split("/").slice(0, -1).join("/"));
  const transpiler = new Bun.Transpiler({ loader: "ts" });
  const code = transpiler.transformSync(readFileSync(join(SAMPLES, file), "utf8"));
  const page = `<!doctype html><meta charset="utf-8">
<link rel="icon" href="data:,">
<script>${KEEP_BUFFER}</script>
<script type="importmap">{ "imports": { "@i7r.tech/moveby": "/pkg/dist/index.js" } }</script>
<canvas width="640" height="360"></canvas>
<script type="module" src="/sample.js"></script>`;
  return Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    fetch(request) {
      const path = decodeURIComponent(new URL(request.url).pathname);
      if (path === "/") return new Response(page, { headers: { "content-type": "text/html" } });
      if (path === "/sample.js") return new Response(code, { headers: { "content-type": "text/javascript" } });
      const candidates = path.startsWith("/pkg/")
        ? [join(PACKAGE, path.slice("/pkg/".length))]
        : [join(folder, path), join(STATIC, path)];
      const found = candidates.find((candidate) => existsSync(candidate) && statSync(candidate).isFile());
      if (!found || !(found.startsWith(folder) || found.startsWith(STATIC) || found.startsWith(PACKAGE))) {
        return new Response("not found", { status: 404 });
      }
      return new Response(Bun.file(found));
    },
  });
}

/// The whole canvas, read back: how many pixels no layer drew, and how many colours the rest holds.
const CANVAS_STATS = `(() => {
  const canvas = document.querySelector('canvas');
  const gl = canvas.getContext('webgl');
  const { width, height } = canvas;
  const px = new Uint8Array(width * height * 4);
  gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, px);
  let black = 0;
  const colours = new Set();
  for (let i = 0; i < px.length; i += 4) {
    if (px[i] === 0 && px[i + 1] === 0 && px[i + 2] === 0) black++;
    else colours.add((px[i] >> 4) + ',' + (px[i + 1] >> 4) + ',' + (px[i + 2] >> 4));
  }
  return { black: black / (width * height), colours: colours.size };
})()`;

async function runSample(page: Page, sample: Runnable): Promise<void> {
  // Build the folder first: its outputs are not kept in version control, and a test may have removed them.
  const built = buildSample(join(SAMPLES, sample.file.split("/").slice(0, -1).join("/")));
  if (built.exitCode !== 0) throw new Error(`${sample.file}: its folder does not build:\n${built.output}`);
  const server = serveSample(sample.file);
  page.problems.length = 0;
  page.logs.length = 0;
  try {
    await page.navigate(`http://127.0.0.1:${server.port}/`);
    const { expect } = sample;
    if (expect.kind === "log") {
      const deadline = Date.now() + 10_000;
      while (page.logs.length < expect.lines && Date.now() < deadline) await Bun.sleep(100);
      if (page.logs.length !== expect.lines) throw new Error(`${sample.file}: wrote ${page.logs.length} lines, not ${expect.lines}: ${page.logs}`);
      if (!/^[A-Z][A-Z_]+$/.test(page.logs[0])) throw new Error(`${sample.file}: the first line is not an error code: ${page.logs[0]}`);
    } else {
      // Poll: the sample loads its files first. Stop when the canvas holds a picture, or after 10 s.
      type Stats = { black: number; colours: number };
      let stats: Stats = { black: 1, colours: 0 };
      const deadline = Date.now() + 10_000;
      while (Date.now() < deadline && page.problems.length === 0) {
        await Bun.sleep(150);
        stats = await page.evaluate<Stats>(CANVAS_STATS).catch(() => stats);
        if (stats.black <= expect.maxBlack && stats.colours >= expect.minColours) break;
      }
      if (stats.black > expect.maxBlack || stats.colours < expect.minColours) {
        throw new Error(`${sample.file}: the canvas shows ${(stats.black * 100).toFixed(1)} % black and ${stats.colours} colours; it needs at most ${expect.maxBlack * 100} % and at least ${expect.minColours}`);
      }
    }
    await Bun.sleep(300); // a loop sample gets a few more frames to throw in
    if (page.problems.length > 0) throw new Error(`${sample.file}: the console holds:\n${page.problems.join("\n")}`);
  } finally {
    server.stop(true);
  }
}

/// A browser with no WebGL: the playground shows the library's message, and does not throw. Chrome's own
/// switches (--disable-3d-apis, --disable-gpu) leave a software WebGL on this machine, so the page's
/// `getContext` answers null for the WebGL types before any script runs: the answer a browser without WebGL gives.
async function checkNoWebgl(): Promise<void> {
  // Its own port: the first instance is still open, and it holds PORT.
  const noGl = await openChrome(PORT + 1);
  const server = serve();
  try {
    await noGl.beforeLoad(`(() => {
      const getContext = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (type, ...rest) {
        return /webgl/.test(type) ? null : getContext.call(this, type, ...rest);
      };
    })();`);
    await noGl.navigate(`http://127.0.0.1:${server.port}/playground/`);
    await until(noGl, "the WEBGL_UNSUPPORTED message", `document.querySelector('[data-fault="WEBGL_UNSUPPORTED"]')`);
    const visible = await noGl.evaluate<boolean>(`(() => {
      const box = document.querySelector('[data-fault="WEBGL_UNSUPPORTED"]').getBoundingClientRect();
      return box.width > 0 && box.height > 0;
    })()`);
    if (!visible) throw new Error("the WEBGL_UNSUPPORTED message is on the page and not visible");
    noAnalyticsRequests(noGl, "the page with no WebGL");
  } finally {
    await noGl.close();
    server.stop(true);
  }
}

/// site-analytics: every page of this check is on 127.0.0.1, and the analytics gate is closed there. Not one request
/// goes to a PostHog host. A request that was started and then answered by the stub in `openChrome` is still a fault.
function noAnalyticsRequests(page: Page, where: string): void {
  const sent = page.requests.filter(isPostHog);
  if (sent.length > 0) throw new Error(`${where} sent ${sent.length} request(s) to PostHog: ${sent.slice(0, 3)}`);
}

/// Open a page in a way that cannot be mistaken for the page that was open before: the old document is
/// marked, and the new one is not.
async function load(page: Page, url: string): Promise<void> {
  await page.evaluate(`window.__old = true`);
  await page.navigate(url);
  await until(page, "the new document", `!window.__old && document.readyState !== 'loading'`);
}

/// The curve cards of the page that `page` shows: exactly `ids`, in that order, each with a plot of at least 300
/// points and some code. With `SCREENSHOTS` set, each card is saved as a picture.
async function checkCards(page: Page, route: string, ids: string[]): Promise<void> {
  await until(page, `the ${ids.length} plots of ${route}`, `document.querySelectorAll('.curve svg path.line').length >= ${ids.length}`);
  const cards = await page.evaluate<{ id: string; points: number; code: boolean }[]>(`[...document.querySelectorAll('.curve')].map((card) => ({
    id: card.dataset.curve,
    points: Math.max(...[...card.querySelectorAll('svg path.line')].map((line) => line.getAttribute('d').split('L').length)),
    code: card.querySelector('.codeblock code')?.textContent.trim().length > 0,
  }))`);
  const found = cards.map((card) => card.id);
  if (found.join() !== ids.join()) throw new Error(`${route} shows the curve cards ${found.join(", ")}, not ${ids.join(", ")}`);
  for (const card of cards) {
    if (card.points < 300) throw new Error(`the ${card.id} plot has ${card.points} points`);
    if (!card.code) throw new Error(`the ${card.id} card shows no code`);
  }
  if (process.env.SCREENSHOTS) {
    for (const card of cards) {
      await scrollToCenter(page, `[data-curve="${card.id}"]`);
      await Bun.sleep(100);
      await Bun.write(join(process.env.SCREENSHOTS, `curve-${card.id}.png`), Buffer.from(await page.screenshot(), "base64"));
    }
  }
}

/// Scroll the first element that `selector` matches to the middle of the window, in one jump.
const scrollToCenter = (page: Page, selector: string) =>
  page.evaluate(`document.querySelector('${selector}').scrollIntoView({ block: 'center', behavior: 'instant' })`);

/// The three curve rows of the home page (landing-page Phase 5). Each row has a canvas of its own, and each canvas:
///   - waits while it is off the screen: a row that nobody sees neither moves nor draws;
///   - moves by itself over its curve's range once it is on the screen, and says so (`data-driving`);
///   - draws the picture of its variant at three positions of the range, and the picture changes;
///   - stops for good at the first touch of its slider.
/// With `SCREENSHOTS` set, each row is saved at its three positions.
async function checkRows(page: Page, port: number): Promise<void> {
  await load(page, `http://127.0.0.1:${port}/`);
  await until(page, "the home page", READY);
  // Chrome may restore the scroll of the page that was open at this address: start at the top.
  await page.evaluate(`window.scrollTo(0, 0)`);
  await Bun.sleep(300);
  const root = (id: string) => `[data-curve="${id}"]`;
  const read = (id: string) =>
    page.evaluate<{ position: number; driving: string; variant: string }>(`({
      position: Number(document.querySelector('${root(id)} input[type=range][name=position]').value),
      driving: document.querySelector('${root(id)} .playground').dataset.driving,
      variant: document.querySelector('${root(id)} .playground').dataset.variant,
    })`);

  // Off the screen: the last row has loaded, and it still sits at the start of its range while the hero moves.
  const last = ROWS.at(-1)!;
  const lastDef = curveOf(last.id);
  await until(page, `the ${last.id} row to load`, readyIn(root(last.id)));
  const heroStart = await page.evaluate<number>(`Number(document.querySelector('input[type=range][name=position]').value)`);
  await Bun.sleep(900);
  const heroLater = await page.evaluate<number>(`Number(document.querySelector('input[type=range][name=position]').value)`);
  const waiting = await read(last.id);
  if (heroLater === heroStart) throw new Error("the hero did not move while the check waited for the last row");
  if (waiting.position !== lastDef.sweep.from) throw new Error(`the ${last.id} row moved to ${waiting.position} while it was off the screen`);

  for (const row of ROWS) {
    const def = curveOf(row.id);
    const { from, to } = def.sweep;
    /// A position at `fraction` of the curve's range, to the 0.1 m that the slider's step keeps.
    const at = (fraction: number) => Math.round((from + (to - from) * fraction) * 10) / 10;
    await scrollToCenter(page, root(row.id));
    await until(page, `the ${row.id} row to load`, readyIn(root(row.id)));
    const first = await read(row.id);
    if (first.variant !== row.id) throw new Error(`the ${row.id} row's canvas runs the variant ${first.variant}`);
    await Bun.sleep(900);
    const second = await read(row.id);
    if (second.position === first.position) throw new Error(`the ${row.id} row does not move by itself on the screen: it stays at ${first.position}`);
    if (second.driving !== "true") throw new Error(`the ${row.id} row moves, and data-driving is ${second.driving}`);
    if (!(second.position >= from && second.position <= to)) throw new Error(`the ${row.id} row left its range ${from} to ${to}: ${second.position}`);

    // Three positions of the range, set the way a reader sets them. The first one is the first touch.
    const pictures: string[] = [];
    for (const fraction of [0.2, 0.5, 0.8]) {
      const position = at(fraction);
      await page.evaluate(setRange("position", position, root(row.id)));
      await Bun.sleep(150);
      const samples = await page.evaluate<string[]>(sampleIn(root(row.id)));
      if (process.env.SCREENSHOTS) {
        await Bun.write(join(process.env.SCREENSHOTS, `row-${row.id}-${Math.round(fraction * 100)}.png`), Buffer.from(await page.screenshot(), "base64"));
      }
      drawn(samples, `the ${row.id} row, at ${position}`);
      pictures.push(samples.join("|"));
    }
    if (new Set(pictures).size < 3) throw new Error(`the ${row.id} row's picture does not change with the position`);
    await Bun.sleep(500);
    const after = await read(row.id);
    if (after.position !== at(0.8) || after.driving !== "false") {
      throw new Error(`the ${row.id} row moved on after the first touch: ${JSON.stringify(after)}`);
    }
  }
}

/// Under `prefers-reduced-motion: reduce` the hero and each curve row hold still: the position stays at its start, the
/// hero's clock stays paused (its button reads "Run"), and the page says that it does not drive.
async function checkHeroStillUnderReducedMotion(page: Page, port: number): Promise<void> {
  await page.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
  try {
    await load(page, `http://127.0.0.1:${port}/`);
    await until(page, "the hero under reduced motion", READY);
    const read = () =>
      page.evaluate<{ position: number; driving: string; button: string }>(`({
        position: Number(document.querySelector('input[type=range][name=position]').value),
        driving: document.querySelector('.playground').dataset.driving,
        button: document.querySelector('.pg-controls button').textContent.trim(),
      })`);
    const first = await read();
    await Bun.sleep(1000);
    const later = await read();
    if (JSON.stringify(first) !== JSON.stringify(later)) throw new Error(`the hero moved under reduced motion: ${JSON.stringify(first)} then ${JSON.stringify(later)}`);
    if (first.driving !== "false" || first.position !== 0 || first.button !== "Run") {
      throw new Error(`the hero is not still at its start under reduced motion: ${JSON.stringify(first)}`);
    }
    // Each curve row too, with the row on the screen, so that the screen is not what holds it still.
    for (const row of ROWS) {
      const { from } = curveOf(row.id).sweep;
      const root = `[data-curve="${row.id}"]`;
      await scrollToCenter(page, root);
      await until(page, `the ${row.id} row under reduced motion`, readyIn(root));
      await Bun.sleep(900);
      const still = await page.evaluate<{ position: number; driving: string }>(`({
        position: Number(document.querySelector('${root} input[type=range][name=position]').value),
        driving: document.querySelector('${root} .playground').dataset.driving,
      })`);
      if (still.driving !== "false" || still.position !== from) {
        throw new Error(`the ${row.id} row is not still at ${from} under reduced motion: ${JSON.stringify(still)}`);
      }
    }
  } finally {
    await page.send("Emulation.setEmulatedMedia", { features: [] });
  }
}

/// The first screen (landing-page Requirements): at 1280 × 800 the tagline, the blurb, the primary button, the
/// install line and the canvas all end above the fold. At 390 × 844 the tagline, the blurb and the button do.
async function checkFirstScreen(page: Page, port: number): Promise<void> {
  const screens = [
    { width: 1280, height: 800, parts: ["h1", ".blurb", ".btn", ".install", ".pg-stage"] },
    { width: 390, height: 844, parts: ["h1", ".blurb", ".btn"] },
  ];
  try {
    for (const { width, height, parts } of screens) {
      await page.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
      await load(page, `http://127.0.0.1:${port}/`);
      await until(page, "the first screen", READY);
      const bottoms = await page.evaluate<Record<string, number>>(
        `Object.fromEntries(${JSON.stringify(parts)}.map((selector) => [selector, document.querySelector(selector).getBoundingClientRect().bottom]))`,
      );
      if (process.env.SCREENSHOTS) {
        await Bun.write(join(process.env.SCREENSHOTS, `first-screen-${width}.png`), Buffer.from(await page.screenshot(), "base64"));
        await Bun.write(join(process.env.SCREENSHOTS, `whole-page-${width}.png`), Buffer.from(await page.screenshot(true), "base64"));
      }
      for (const part of parts) {
        if (!(bottoms[part]! <= height)) throw new Error(`at ${width} x ${height}, ${part} ends at ${Math.round(bottoms[part]!)}, below the first screen`);
      }
    }
  } finally {
    await page.send("Emulation.clearDeviceMetricsOverride");
  }
}

// ── site-analytics: the gate and the three states, against the real PostHog client ─────────────────────────────

/// Every page above is on 127.0.0.1, and the gate of `analytics-core.ts` is closed there: after the idle init (it has a
/// 4 s timeout), the page has no banner and no "Privacy choices" button.
async function checkGateClosed(page: Page, port: number): Promise<void> {
  await load(page, `http://127.0.0.1:${port}/`);
  await Bun.sleep(5000);
  const shown = await page.evaluate<string[]>(`[...document.querySelectorAll('.consent, .privacy-open')].map((el) => el.className)`);
  if (shown.length > 0) throw new Error(`the analytics gate is open off the production origin: the page shows ${shown}`);
}

/// A Chrome that serves the production origin from `build/` (a `Fetch` answer, so the gate opens for real, with no edit
/// of the source), and answers every request to PostHog itself, so nothing reaches the live project.
async function openProduction(local: number, devtools: number): Promise<Page> {
  const page = await openChrome(devtools);
  await page.send("Fetch.enable", { patterns: [{ urlPattern: "*posthog.com*" }, { urlPattern: `${ORIGIN}/*` }] });
  page.intercept(async (url) => {
    if (!url.startsWith(`${ORIGIN}/`)) return undefined;
    const response = await fetch(`http://127.0.0.1:${local}${url.slice(ORIGIN.length)}`);
    return { status: response.status, type: response.headers.get("content-type") ?? "text/plain", body: new Uint8Array(await response.arrayBuffer()) };
  });
  return page;
}

/// What PostHog keeps in the browser: the cookie, and the keys of both storages that are its own (`ph_…`, `__ph_…`, or
/// `posthog` in the name). Its window and session ids go to `sessionStorage`, so that one counts as well. The router keeps
/// keys of its own there (`sveltekit:scroll`), and those are not analytics.
const STORED = `({
  cookie: document.cookie,
  keys: [...Object.keys(localStorage), ...Object.keys(sessionStorage).map((key) => 'session:' + key)].filter((key) => /(^|:)_*ph_|posthog/i.test(key)),
})`;
/// A `sendBeacon` that records its URL and sends nothing: a page that is leaving cannot be watched by a request counter.
const BEACONS = `window.__sent = []; navigator.sendBeacon = (url) => { window.__sent.push(url); return true; };`;
const LEAVE = `window.dispatchEvent(new Event('beforeunload')); window.dispatchEvent(new Event('pagehide'))`;
const choose = (name: "Accept" | "Reject") =>
  `[...document.querySelectorAll('.consent-choice')].find((button) => button.textContent === '${name}').click()`;

/// The banner, at desktop and phone width: the two buttons are the same size, the banner covers no playground, and the
/// page does not scroll sideways.
async function checkBanner(page: Page): Promise<void> {
  for (const width of [1100, 390]) {
    await page.send("Emulation.setDeviceMetricsOverride", { width, height: 800, deviceScaleFactor: 1, mobile: false });
    await Bun.sleep(250);
    const shape = await page.evaluate<{ accept: number[]; reject: number[]; covers: boolean; overflow: number; labels: string[] }>(`(() => {
      const [accept, reject] = [...document.querySelectorAll('.consent-choice')];
      const size = (el) => { const box = el.getBoundingClientRect(); return [box.width, box.height]; };
      const banner = document.querySelector('.consent').getBoundingClientRect();
      const covers = [...document.querySelectorAll('.pg-stage')].some((stage) => {
        const box = stage.getBoundingClientRect();
        return box.top < banner.bottom && box.bottom > banner.top;
      });
      return {
        accept: size(accept), reject: size(reject), covers,
        overflow: document.documentElement.scrollWidth - innerWidth,
        labels: [accept.textContent, reject.textContent],
      };
    })()`);
    if (shape.labels.join() !== "Accept,Reject") throw new Error(`the banner buttons read ${shape.labels}`);
    if (shape.accept.join() !== shape.reject.join()) throw new Error(`at ${width} px, Accept is ${shape.accept} and Reject is ${shape.reject}`);
    if (shape.covers) throw new Error(`at ${width} px, the banner covers a playground`);
    if (shape.overflow > 0) throw new Error(`at ${width} px, the banner makes the page scroll sideways by ${shape.overflow} px`);
  }
  await page.send("Emulation.clearDeviceMetricsOverride");
}

/// One visitor: before a choice nothing is sent and nothing is stored, then a client-side navigation, then the choice.
/// The two `$pageview` events (the first page and the second) wait for the choice, and each keeps its own URL.
async function visit(page: Page, choice: "Accept" | "Reject"): Promise<{ posted: Page["posted"]; stored: { cookie: string; keys: string[] } }> {
  await page.beforeLoad(BEACONS);
  await page.navigate(`${ORIGIN}/`);
  await until(page, "the banner", `document.querySelector('.consent')`, 20);
  await checkBanner(page);
  await page.evaluate(`document.querySelector('.toplinks a[href="/quick-start/"]').click()`);
  await until(page, "the second page", `location.pathname === '/quick-start/'`);
  // The idle init has run (the banner is its answer). The client holds two events and sends nothing: not a request, not
  // a beacon from a page that is leaving, and nothing stored.
  await page.evaluate(LEAVE);
  await Bun.sleep(2500);
  const before = await page.evaluate<{ cookie: string; keys: string[] }>(STORED);
  const beaconed = await page.evaluate<string[]>(`window.__sent`);
  if (page.requests.some(isPostHog) || beaconed.length > 0 || before.cookie !== "" || before.keys.length > 0) {
    throw new Error(`before a choice: ${page.requests.filter(isPostHog).length} request(s), ${beaconed.length} beacon(s), cookie "${before.cookie}", keys ${before.keys}`);
  }
  await page.evaluate(choose(choice));
  const deadline = Date.now() + 20_000;
  while (page.posted.filter((event) => event.event === "$pageview").length < 2 && Date.now() < deadline) await Bun.sleep(200);
  const stored = await page.evaluate<{ cookie: string; keys: string[] }>(STORED);
  // After the choice, a page that leaves sends its `$pageleave` by beacon.
  await page.evaluate(LEAVE);
  await Bun.sleep(300);
  if ((await page.evaluate<string[]>(`window.__sent`)).length === 0) throw new Error("after a choice, the leaving page sent no beacon ($pageleave)");
  return { posted: page.posted, stored };
}

/// E2–E6 leave the page: an accepted visitor presses the hero's Copy, a code block's Copy, a layer box, and the track pick.
/// Each event arrives with its own properties, and with no text that the reader or the library wrote.
async function checkSiteEvents(page: Page): Promise<void> {
  const arrived = async (name: string) => {
    const deadline = Date.now() + 20_000;
    while (!page.posted.some((event) => event.event === name) && Date.now() < deadline) await Bun.sleep(200);
    const found = page.posted.find((event) => event.event === name);
    if (!found) throw new Error(`${name} never arrived`);
    return found.properties;
  };
  const outcomes = ["copied", "fallback"];
  // The page is on /quick-start/, and holds code blocks.
  await page.evaluate(`document.querySelector('.codeblock .copy').click()`);
  const block = await page.evaluate<string>(`document.querySelector('.codeblock .tab span').textContent`);
  const code = await arrived("code_copy");
  if (code.block !== block || !outcomes.includes(code.outcome)) throw new Error(`code_copy carries ${JSON.stringify([code.block, code.outcome])}`);
  await page.evaluate(`document.querySelector('.brand').click()`);
  await until(page, "the home page", `location.pathname === '/' && document.querySelector('.install .copy')`);
  await page.evaluate(`document.querySelector('.install .copy').click()`);
  const install = await arrived("install_copy");
  if (!outcomes.includes(install.outcome)) throw new Error(`install_copy carries ${install.outcome}`);
  await page.evaluate(`document.querySelector('.toplinks a[href="/playground/"]').click()`);
  // The home page's hero is a playground that is ready too: wait for the page that holds the layer boxes. The sky is
  // the layer that every track lets go (`checkVariant` removes it too): a layer that a track needs is refused, and a refused list sends nothing.
  await until(page, "the playground page", `location.pathname === '/playground/' && ${READY} && document.querySelector('.pg-layers input[name="sky"]:not([disabled])')`);
  await page.evaluate(`document.querySelector('.pg-layers input[name="sky"]').click()`);
  const layers = await arrived("playground_layers");
  if (layers.layers.join() !== "backdrop,road,field,scenery,text") throw new Error(`playground_layers carries ${layers.layers}`);
  await page.evaluate(`(() => {
    const select = document.querySelector('.pg-row select');
    select.value = [...select.options].find((option) => option.value !== select.value).value;
    select.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  const variant = await arrived("playground_variant");
  if (typeof variant.variant !== "string" || variant.variant === "") throw new Error(`playground_variant carries ${variant.variant}`);
  const sent = page.posted.filter((event) => ["code_copy", "install_copy", "playground_layers", "playground_variant"].includes(event.event));
  if (JSON.stringify(sent).includes("message")) throw new Error("an event carries a message");
  console.log("consent: code_copy, install_copy, playground_layers and playground_variant arrive with their own properties");
}

async function checkConsent(local: number): Promise<void> {
  const views = (posted: Page["posted"]) => posted.filter((event) => event.event === "$pageview").map((event) => event.properties.$current_url);
  const both = [`${ORIGIN}/`, `${ORIGIN}/quick-start/`];

  const rejecting = await openProduction(local, 9337);
  try {
    const { posted, stored } = await visit(rejecting, "Reject");
    if (views(posted).join() !== both.join()) throw new Error(`after Reject the page views are ${views(posted)}`);
    for (const event of posted) {
      if (event.properties.distinct_id !== "$posthog_cookieless" || event.properties.$cookieless_mode !== true) {
        throw new Error(`after Reject, ${event.event} is not cookieless: ${event.properties.distinct_id}`);
      }
    }
    // The consent record is the one thing that the browser keeps. It holds no id.
    if (stored.cookie !== "" || stored.keys.some((key) => !key.startsWith("__ph_opt_in_out_"))) {
      throw new Error(`after Reject the browser keeps a cookie "${stored.cookie}" or the keys ${stored.keys}`);
    }
    console.log(`consent: before a choice 0 requests; after Reject ${posted.length} events, no cookie, keys ${stored.keys.length}`);
  } finally {
    await rejecting.close();
  }

  const accepting = await openProduction(local, 9337);
  try {
    const { posted, stored } = await visit(accepting, "Accept");
    if (views(posted).join() !== both.join()) throw new Error(`after Accept the page views are ${views(posted)}`);
    if (posted.some((event) => event.event === "$opt_in")) throw new Error("Accept sent the $opt_in event (OQ11 = a skips it)");
    for (const event of posted) {
      if (event.properties.distinct_id === "$posthog_cookieless" || !event.properties.$device_id) throw new Error(`after Accept, ${event.event} has no device id`);
    }
    if (!/(^|; )ph_phc_[^=]*_posthog=/.test(stored.cookie)) throw new Error(`after Accept there is no PostHog cookie: "${stored.cookie}"`);
    console.log(`consent: after Accept ${posted.length} events, with a cookie and a device id`);
    await checkSiteEvents(accepting);

    // The choice is kept: a new load shows no banner, and the "Privacy choices" button shows it again.
    await load(accepting, `${ORIGIN}/`);
    await until(accepting, "the Privacy choices button", `document.querySelector('.privacy-open')`, 20);
    if (await accepting.evaluate<boolean>(`Boolean(document.querySelector('.consent'))`)) throw new Error("the banner shows again after a choice");
    await accepting.evaluate(`document.querySelector('.privacy-open').click()`);
    await until(accepting, "the banner, opened again", `document.querySelector('.consent')`);
    await accepting.evaluate(choose("Reject"));
    await until(accepting, "the banner to close", `!document.querySelector('.consent')`);
    // Reject after Accept: the cookie and the stored id go. The two window-id keys of `sessionStorage` stay until the tab
    // closes (the privacy page says so): they hold no person id, and the events after Reject do not carry them.
    const switched = await accepting.evaluate<{ cookie: string; keys: string[] }>(STORED);
    const stays = /^(__ph_opt_in_out_|session:ph_phc_[^_]*_(window_id|primary_window_exists)$)/;
    if (switched.cookie !== "" || switched.keys.some((key) => !stays.test(key))) {
      throw new Error(`after Accept then Reject the browser keeps a cookie "${switched.cookie}" or the keys ${switched.keys}`);
    }
    console.log("consent: the choice is kept, and it can change");
  } finally {
    await accepting.close();
  }
}

const server = serve();
const page = await openChrome();
try {
  for (const sample of RUNNABLE) {
    await runSample(page, sample);
    console.log(`sample: ${sample.file} ok`);
  }
  page.problems.length = 0;

  await page.navigate(`http://127.0.0.1:${server.port}/playground/`);
  await until(page, "the playground", READY);
  const ids = variantFolders().map(variantId);
  if (ids.length < 2) throw new Error(`the playground needs at least two variants, and found ${ids}`);
  for (const id of ids) {
    await checkVariant(page, id);
    await checkLightingBox(page, id);
    console.log(`playground: ${id} ok`);
  }
  await checkLighting(page, "night-ride");
  console.log("lighting: ok");

  // The Quick Start's own embedded example draws as well.
  await page.navigate(`http://127.0.0.1:${server.port}/quick-start/`);
  await until(page, "the Quick Start example", READY);
  await Bun.sleep(300);
  drawn(await page.evaluate<string[]>(SAMPLE), "the Quick Start example");

  // The lighting page draws its own night-ride playground, lit from the first mount.
  await page.navigate(`http://127.0.0.1:${server.port}/lighting/`);
  await until(page, "the lighting page's scene", READY);
  await checkLightingPage(page);
  console.log("lighting page: ok");

  // The home page draws Launch Night, and the picture moves with the position. The clock is paused, so
  // the reads differ only by the position: the parcel hangs in the air at 90, is mid-bounce at 130, and
  // is behind the camera at 170, while the comet's spiral radius shrinks with the position.
  await page.navigate(`http://127.0.0.1:${server.port}/`);
  await until(page, "the home page's scene", READY);
  // The hero drives itself (landing-page Phase 2): with no input, the position changes, and the page says so.
  // This step comes before the first `setRange`: that call is the first touch, and it stops the motion.
  const POSITION = `Number(document.querySelector('input[type=range][name=position]').value)`;
  const DRIVING = `document.querySelector('.playground').dataset.driving`;
  const start = await page.evaluate<number>(POSITION);
  await Bun.sleep(800);
  const moved = await page.evaluate<number>(POSITION);
  if (!(moved > start)) throw new Error(`the hero does not drive itself: the position went from ${start} to ${moved} with no input`);
  if ((await page.evaluate<string>(DRIVING)) !== "true") throw new Error("the hero moves, and data-driving is not true");
  await page.evaluate(`document.querySelector('.pg-controls button')?.click()`);
  const shown: string[] = [];
  for (const position of [90, 130, 170]) {
    await page.evaluate(setRange("position", position));
    await Bun.sleep(150);
    const samples = await page.evaluate<string[]>(SAMPLE);
    if (process.env.SCREENSHOTS) {
      await Bun.write(join(process.env.SCREENSHOTS, `home-${position}.png`), Buffer.from(await page.screenshot(), "base64"));
    }
    drawn(samples, `the home page, at ${position} m`);
    shown.push(samples.join("|"));
  }
  if (new Set(shown).size < 3) throw new Error("the home page's picture does not change with the position");
  // The first touch stopped the motion for good: the position stays where the reader put it.
  await Bun.sleep(500);
  if ((await page.evaluate<number>(POSITION)) !== 170) throw new Error("the hero moved on after the first touch");
  if ((await page.evaluate<string>(DRIVING)) !== "false") throw new Error("the first touch left data-driving true");
  await checkHeroStillUnderReducedMotion(page, server.port);
  await checkFirstScreen(page, server.port);
  // The curve cards: the home page shows three, and /showcase/ shows the other five. Each card draws its plot
  // from the sampled data (a path of many points) and shows its excerpt.
  await checkCards(page, "/", ["log_1", "chaos", "tiger_teaching"]);
  await checkRows(page, server.port);
  await load(page, `http://127.0.0.1:${server.port}/showcase/`);
  await checkCards(page, "/showcase/", ["rust_lang", "light", "parcel_1", "minutes_hand", "crossing"]);
  // A phone-wide page: every page of the site, in a frame of PHONE px, has no horizontal scroll. The top bar
  // (landing-page Phase 1) is on every page, so every page is read, not the home page alone.
  const PHONE = 500;
  for (const route of routes()) {
    const overflow = await page.evaluate<number>(`new Promise((resolve) => {
      const frame = document.createElement('iframe');
      frame.style.cssText = 'position:fixed;left:0;top:0;width:${PHONE}px;height:800px;border:0';
      frame.addEventListener('load', () => setTimeout(() => {
        resolve(frame.contentDocument.documentElement.scrollWidth - ${PHONE});
        frame.remove();
      }, 1500));
      frame.src = ${JSON.stringify(route)};
      document.body.append(frame);
    })`);
    if (overflow > 0) throw new Error(`${route} scrolls sideways at ${PHONE} px, by ${overflow} px`);
  }
  console.log("showcase: ok");

  if (page.problems.length > 0) throw new Error(`the console holds:\n${page.problems.join("\n")}`);
  await checkGateClosed(page, server.port);
  noAnalyticsRequests(page, "the check");
  console.log("analytics: 0 requests ok");
  await checkConsent(server.port);
  console.log("consent: ok");
  console.log("playground: ok");
  await checkNoWebgl();
  console.log("no WebGL: ok");
} catch (error) {
  console.error(`playground: FAILED — ${error instanceof Error ? error.message : error}`);
  if (page.problems.length > 0) console.error(`console:\n${page.problems.join("\n")}`);
  process.exitCode = 1;
} finally {
  await page.close();
  server.stop(true);
}
