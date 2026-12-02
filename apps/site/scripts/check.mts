// The Chrome check of the playground (docs-site Phase 3): a separate Chrome instance over the DevTools
// protocol (the pattern of packages/moveby/scripts/smoke.mts) opens the BUILT site, and for each variant
//   - draws it at three positions, with all six layers and with one layer fewer: the canvas holds drawn
//     pixels at 25 points, in more than one colour, and the picture moves with the position;
//   - removes a layer whose content the track holds, and the page shows the library's error;
//   - leaves no console error.
// It also RUNS the Quick Start's TypeScript samples: each one, with its types stripped, in a plain page
// with an import map, beside the files its folder built. A sample that throws, or draws nothing, is a
// fault. And a Chrome with WebGL off shows the library's WEBGL_UNSUPPORTED message in the playground.
// It prints `playground: ok` and exits 0, or names the fault and exits 1.
//
//   bun run --cwd apps/site build && bun run apps/site/scripts/check.mts
//
// Chrome is the one this machine has; set CHROME_PATH to use another.
import { existsSync, mkdtempSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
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
  /// A PNG of the page, as base64.
  screenshot(): Promise<string>;
  problems: string[];
  /// What the page wrote with console.log.
  logs: string[];
  /// Run a script in every page, before the page's own scripts.
  beforeLoad(source: string): Promise<void>;
  close(): Promise<void>;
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

  return {
    problems,
    logs,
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
    async screenshot() {
      return (await send("Page.captureScreenshot", { format: "png" })).data as string;
    },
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

/// Twenty-five pixels of the canvas (a 5 × 5 grid), read in the animation frame that follows the page's own draw.
const SAMPLE = `new Promise((resolve) => requestAnimationFrame(() => {
  const canvas = document.querySelector('.pg-stage canvas');
  const gl = canvas.getContext('webgl');
  const out = [];
  for (const fy of [0.1, 0.3, 0.5, 0.7, 0.9]) for (const fx of [0.1, 0.3, 0.5, 0.7, 0.9]) {
    const rgba = new Uint8Array(4);
    gl.readPixels(Math.floor(canvas.width * fx), Math.floor(canvas.height * (1 - fy)), 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
    out.push(Array.from(rgba).join(','));
  }
  resolve(out);
}))`;

/// A range input set the way a reader sets it: a value, then the event the page listens to.
const setRange = (name: string, value: number) => `(() => {
  const input = document.querySelector('input[type=range][name="${name}"]');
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
  const max = Number(await page.evaluate<string>(`document.querySelector('input[type=range][name=position]').max`));
  if (!(max > 100)) throw new Error(`${id}: the position slider spans ${max} m`);

  // Two layer lists: all six, and all but the sky.
  const pictures: string[][] = [];
  for (const list of ["all six layers", "no sky layer"]) {
    if (list === "no sky layer") {
      await page.evaluate(`document.querySelector('input[type=checkbox][name=sky]').click()`);
      await until(page, "the scene without the sky", READY);
      if (await page.evaluate<boolean>(`Boolean(document.querySelector('[data-fault]'))`)) {
        const refusal = await page.evaluate<string>(`document.querySelector('[data-fault]').textContent`);
        throw new Error(`${id}: the library refused the list without the sky: ${refusal}`);
      }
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
  } finally {
    await noGl.close();
    server.stop(true);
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
    console.log(`playground: ${id} ok`);
  }

  // The Quick Start's own embedded example draws as well.
  await page.navigate(`http://127.0.0.1:${server.port}/quick-start/`);
  await until(page, "the Quick Start example", READY);
  await Bun.sleep(300);
  drawn(await page.evaluate<string[]>(SAMPLE), "the Quick Start example");

  if (page.problems.length > 0) throw new Error(`the console holds:\n${page.problems.join("\n")}`);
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
