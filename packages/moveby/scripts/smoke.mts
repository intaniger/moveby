// The first program of 09-the-first-program.md, from the packed tarball (lib-package Phase 4). Two
// projects in a temp folder: a fresh Vite app, and a plain HTML page with an import map and no
// bundler. Each installs the tarball, runs `npx moveby build` on the guide fixtures, and draws. The
// Chrome check is the measure.ts pattern (scene-wasm-handoff Phase 5): a separate Chrome instance
// over the DevTools protocol, no console error, and the canvas holding non-background pixels at
// three positions. `npm publish --dry-run` closes the gate.
//
//   bun run packages/moveby/scripts/smoke.mts
//
// The Vite install needs the npm registry. Chrome is the one this machine has.
import { cpSync, existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { deflateSync } from "node:zlib";

const PACKAGE = join(import.meta.dir, "..");
const REPO = join(PACKAGE, "../..");
/// The guide scene, its road, its atlas sheet description, its font, and the font's glyph page.
const FIXTURES = join(PACKAGE, "fixtures");
const VITE_VERSION = "8.4.0";

// ── The sprite sheet, generated ────────────────────────────────────────────────

/// The CRC of one PNG chunk (the standard table-based CRC-32, over the chunk type and data).
function crc32(bytes: Uint8Array): number {
  let crc = 0xffffffff;
  for (const byte of bytes) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit++) {
      crc = (crc >>> 1) ^ (0xedb88320 & -(crc & 1));
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

/// One PNG chunk: length, type, data, CRC.
function chunk(type: string, data: Uint8Array): Uint8Array {
  const out = new Uint8Array(12 + data.length);
  const view = new DataView(out.buffer);
  view.setUint32(0, data.length);
  out.set(new TextEncoder().encode(type), 4);
  out.set(data, 8);
  view.setUint32(8 + data.length, crc32(out.subarray(4, 8 + data.length)));
  return out;
}

/// An 8-bit RGBA PNG whose pixel (x, y), from the top left, is `colourAt(x, y)`.
function png(width: number, height: number, colourAt: (x: number, y: number) => number[]): Uint8Array {
  const pixels = new Uint8Array(height * (width * 4 + 1));
  for (let y = 0; y < height; y++) {
    const row = y * (width * 4 + 1);
    pixels[row] = 0; // no filter
    for (let x = 0; x < width; x++) {
      pixels.set(colourAt(x, y), row + 1 + x * 4);
    }
  }
  const header = new Uint8Array(13);
  const view = new DataView(header.buffer);
  view.setUint32(0, width);
  view.setUint32(4, height);
  header.set([8, 6, 0, 0, 0], 8); // 8-bit RGBA, deflate, adaptive, no interlace
  return new Uint8Array([
    ...new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    ...chunk("IHDR", header),
    ...chunk("IDAT", new Uint8Array(deflateSync(pixels))),
    ...chunk("IEND", new Uint8Array()),
  ]);
}

/// The sprite sheet: `cells` × `cells` cells of `cell` pixels, every cell one deterministic colour.
/// Cell 0 — the guide scene's tree — is the strongest green. The sheet is POT-sized, which the text
/// pass needs of its own sheet and the grid atlases accept.
function spritesSheet(cells: number, cell: number): Uint8Array {
  const size = cells * cell;
  return png(size, size, (x, y) => {
    const index = Math.floor(y / cell) * cells + Math.floor(x / cell);
    if (index === 0) return [46, 168, 42, 255]; // the tree: a strong green
    const hue = (index * 37) % 256;
    return [hue, (hue * 3) % 256, (255 - hue) % 256, 255];
  });
}

/// The sky image: one opaque colour that no layer's colour is near, so a pixel that has it came from the
/// image. 4 : 1, wide enough for no edge on the page's 800 × 600 canvas at the default share.
const SKY_TEXEL = [200, 40, 160, 255];

// ── The page both projects draw ────────────────────────────────────────────────

/// The first program, as a module's text. It records what the harness checks (the console's errors
/// and three pixel rows of the canvas) and posts it. The atlas layers take URLs, so the frame drawn
/// after `scene.ready` is the one with the sheets and the sky image in.
function pageModule(run: string): string {
  return `
import { asset, backdrop, createScene, loadTrack, road, scenery, text } from "@i7r.tech/moveby";

const canvas = document.getElementById("canvas");
const problems = [];
console.error = (...args) => problems.push(args.map(String).join(" "));
window.addEventListener("error", (event) => problems.push(event.message));
window.addEventListener("unhandledrejection", (event) => problems.push(String(event.reason)));

const [trackBytes, sceneBytes] = await Promise.all([
  fetch("./track.bin").then((response) => response.arrayBuffer()),
  fetch("./scene.wasm").then((response) => response.arrayBuffer()),
]);
const track = await loadTrack(new Uint8Array(trackBytes), new Uint8Array(sceneBytes), {
  assets: [asset("tree", { cell: 0, width: 6, height: 3 })],
});
const scene = createScene(canvas, track, [
  backdrop({ ground: [0.25, 0.22, 0.16], sky: { image: "./sky.png", color: [0.5, 0.8, 0.95] } }),
  road(),
  scenery({ atlas: "./sprites.png" }),
  text({ atlas: "./glyphs.png" }),
]);
scene.draw({ position: 30, time: 0.5 }); // before the sheets: the passes that wait draw nothing
await scene.ready;
scene.draw({ position: 30, time: 0.5 }); // after them: every layer draws

const gl = canvas.getContext("webgl");
const pixel = (x, y) => {
  const rgba = new Uint8Array(4);
  gl.readPixels(x, y, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
  return Array.from(rgba);
};
const samples = [pixel(400, 50), pixel(400, 300), pixel(400, 550)];
await fetch("/result", { method: "POST", body: JSON.stringify({ run: "${run}", problems, samples }) });
`;
}

/// The page's HTML: a canvas and the module.
const pageHtml = (module: string) => `<!doctype html>
<canvas id="canvas" width="800" height="600"></canvas>
<script type="module" src="${module}"></script>
`;

interface PageResult {
  run: string;
  problems: string[];
  samples: number[][];
}

/// What the harness accepts: no console error, and the three pixel rows are drawn (none is the
/// browser's blank black) and not all one colour (the scene composed, not a flat fill).
function accept(result: PageResult): string | undefined {
  if (result.problems.length > 0) return `the console holds: ${result.problems.join("; ")}`;
  for (const [row, sample] of result.samples.entries()) {
    if (sample.slice(0, 3).every((part) => part === 0)) {
      return `the canvas row ${row} is the blank black: ${sample}`;
    }
  }
  const flat = result.samples.every((sample) => sample.join() === result.samples[0]!.join());
  if (flat) return `the canvas is one colour everywhere: ${result.samples[0]}`;
  // The third row is above the horizon and inside the sky image: its texel, not the colour under it.
  const above = result.samples[2]!;
  if (SKY_TEXEL.some((part, at) => Math.abs(part - above[at]!) > 2)) {
    return `the canvas above the horizon is not the sky image's texel: ${above}`;
  }
  return undefined;
}

// ── Serving and Chrome ─────────────────────────────────────────────────────────

/// Serve a folder on this machine, open it in a separate Chrome instance, and wait for the page's
/// posted result. The check: no console error, and the canvas drawn.
async function drawInChrome(folder: string, run: string): Promise<void> {
  let posted: PageResult | undefined;
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(request) {
      const url = new URL(request.url);
      if (url.pathname === "/result" && request.method === "POST") {
        posted = (await request.json()) as PageResult;
        return new Response("ok");
      }
      const path = join(folder, url.pathname === "/" ? "index.html" : url.pathname.slice(1));
      // This folder only: a path that climbs out of it is not served.
      if (!path.startsWith(folder) || !existsSync(path)) return new Response("not found", { status: 404 });
      return new Response(Bun.file(path));
    },
  });
  const origin = `http://127.0.0.1:${server.port}`;
  try {
    await chromeOpen(`${origin}/`, () => posted !== undefined);
    const fault = posted ? accept(posted) : `${run}: the page posted no result within 90 s`;
    if (fault) throw new Error(fault);
  } finally {
    server.stop(true);
  }
}

/// One page in a separate Chrome instance over the DevTools protocol (the measure.ts pattern: a
/// temporary profile, its own instance, closed afterwards; nothing opens in the browser already in
/// use). The page stays open until `done` holds (the posted result) or the timeout passes.
async function chromeOpen(url: string, done: () => boolean, seconds = 90): Promise<void> {
  const port = 9333;
  const profile = mkdtempSync(join(tmpdir(), "moveby-smoke-profile-"));
  const instance = Bun.spawn(
    [
      "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
      `--remote-debugging-port=${port}`,
      `--user-data-dir=${profile}`,
      "--no-first-run",
      "--no-default-browser-check",
      "--window-size=1040,760",
      "about:blank",
    ],
    { stdout: "ignore", stderr: "ignore" },
  );
  try {
    type Version = { webSocketDebuggerUrl?: string };
    let version: Version = {};
    for (let attempt = 0; attempt < 100 && !version.webSocketDebuggerUrl; attempt++) {
      await Bun.sleep(200);
      version = await fetch(`http://127.0.0.1:${port}/json/version`)
        .then((response) => response.json() as Promise<Version>)
        .catch(() => ({}) as Version);
    }
    if (!version.webSocketDebuggerUrl) throw new Error("the Chrome instance opened no DevTools port");

    const socket = new WebSocket(version.webSocketDebuggerUrl);
    await new Promise<void>((resolve, reject) => {
      socket.addEventListener("open", () => resolve(), { once: true });
      socket.addEventListener("error", () => reject(new Error("no DevTools connection")), { once: true });
    });
    let next = 0;
    const waiting = new Map<number, (reply: { result?: unknown }) => void>();
    socket.addEventListener("message", (event) => {
      const message = JSON.parse(String(event.data)) as { id?: number; result?: unknown };
      if (message.id === undefined || !waiting.has(message.id)) return;
      waiting.get(message.id)!(message);
      waiting.delete(message.id);
    });
    const send = (method: string, params: object): Promise<Record<string, unknown>> =>
      new Promise((resolve) => {
        const id = ++next;
        waiting.set(id, (message) => resolve((message.result ?? {}) as Record<string, unknown>));
        socket.send(JSON.stringify({ id, method, params }));
      });
    const { targetId } = (await send("Target.createTarget", { url })) as { targetId: string };
    const deadline = Date.now() + seconds * 1000;
    while (!done() && Date.now() < deadline) await Bun.sleep(200);
    await send("Target.closeTarget", { targetId });
    await send("Browser.close");
    socket.close();
  } finally {
    instance.kill();
    await instance.exited;
    rmSync(profile, { recursive: true, force: true });
  }
}

// ── The two projects ───────────────────────────────────────────────────────────

/// One `npm install` line: quiet, no audit, nothing saved to a lockfile (the folder is thrown
/// away). Prints nothing on success.
function npmInstall(cwd: string, what: string[]): void {
  const run = Bun.spawnSync(["npm", "install", "--no-save", "--no-audit", "--no-fund", ...what], { cwd });
  if (run.exitCode !== 0) {
    throw new Error(`npm install failed:\n${run.stdout.toString()}${run.stderr.toString()}`);
  }
}

/// Run `npx moveby build` in a project: the guide scene, the road, and the atlas description in,
/// `track.bin`, `scene.wasm` and `track.d.ts` out, beside the scene.
function movebyBuild(cwd: string, where: string): void {
  const run = Bun.spawnSync(["npx", "moveby", "build", ...where], { cwd });
  if (run.exitCode !== 0) {
    throw new Error(`npx moveby build failed:\n${run.stdout.toString()}${run.stderr.toString()}`);
  }
}

/// The guide fixtures, the two sheets and the sky image, copied into a project: the files `moveby build`
/// reads (the scene, the road, `atlas.json`, the font it names) and the three images the page's layers fetch.
function copyFixtures(folder: string): void {
  for (const name of ["main.moveby", "road.json", "atlas.json", "minecraft_fnt.json", "glyphs.png"]) {
    cpSync(join(FIXTURES, name), join(folder, name));
  }
  writeFileSync(join(folder, "sprites.png"), spritesSheet(8, 16));
  writeFileSync(join(folder, "sky.png"), png(1024, 256, () => SKY_TEXEL));
}

async function viteProject(root: string, tarball: string): Promise<void> {
  const project = join(root, "vite");
  mkdirSync(join(project, "public"), { recursive: true });
  mkdirSync(join(project, "src"), { recursive: true });
  writeFileSync(
    join(project, "package.json"),
    JSON.stringify({ name: "smoke-vite", private: true, type: "module" }),
  );
  npmInstall(project, [`vite@${VITE_VERSION}`, tarball]);
  copyFixtures(join(project, "public"));
  writeFileSync(join(project, "index.html"), pageHtml("/src/main.ts"));
  writeFileSync(join(project, "src/main.ts"), pageModule("vite"));
  movebyBuild(project, ["public/main.moveby", "public/road.json", "public/atlas.json"]);
  const build = Bun.spawnSync(["npx", "vite", "build"], { cwd: project });
  if (build.exitCode !== 0) {
    throw new Error(`vite build failed:\n${build.stdout.toString()}${build.stderr.toString()}`);
  }
  await drawInChrome(join(project, "dist"), "vite");
  console.log("vite: ok");
}

async function plainProject(root: string, tarball: string): Promise<void> {
  const project = join(root, "plain");
  mkdirSync(project, { recursive: true });
  writeFileSync(
    join(project, "package.json"),
    JSON.stringify({ name: "smoke-plain", private: true, type: "module" }),
  );
  npmInstall(project, [tarball]);
  copyFixtures(project);
  writeFileSync(
    join(project, "index.html"),
    `<!doctype html>
<canvas id="canvas" width="800" height="600"></canvas>
<script type="importmap">
  { "imports": { "@i7r.tech/moveby": "./node_modules/@i7r.tech/moveby/dist/index.js" } }
</script>
<script type="module" src="./main.mjs"></script>
`,
  );
  writeFileSync(join(project, "main.mjs"), pageModule("plain"));
  movebyBuild(project, ["main.moveby", "road.json", "atlas.json"]);
  await drawInChrome(project, "plain");
  console.log("plain: ok");
}

// ── Run ───────────────────────────────────────────────────────────────────────

if (!existsSync(join(PACKAGE, "dist/index.js"))) {
  throw new Error('dist/ is missing: run "bun run --cwd packages/moveby build" first');
}
const root = mkdtempSync(join(tmpdir(), "moveby-smoke-"));
try {
  const pack = Bun.spawnSync(["npm", "pack", "--json", "--pack-destination", root], { cwd: PACKAGE });
  if (pack.exitCode !== 0) {
    throw new Error(`npm pack failed:\n${pack.stdout.toString()}${pack.stderr.toString()}`);
  }
  const [entry] = JSON.parse(pack.stdout.toString()) as { filename: string }[];
  if (!entry) throw new Error("npm pack printed no entry");
  const tarball = join(root, entry.filename);

  await viteProject(root, tarball);
  await plainProject(root, tarball);

  // The dry run of the publish Tiger owns (decision 91): the tarball as npm would take it. The
  // version is a prerelease (decision 100), so npm demands a dist-tag; `next` is the dry run's
  // stand-in — the real publish's tag is Tiger's call.
  const publish = Bun.spawnSync(["npm", "publish", "--dry-run", "--access", "public", "--tag", "next"], {
    cwd: PACKAGE,
  });
  if (publish.exitCode !== 0) {
    throw new Error(`npm publish --dry-run failed:\n${publish.stdout.toString()}${publish.stderr.toString()}`);
  }
  console.log("publish: dry-run ok");
} finally {
  rmSync(root, { recursive: true, force: true });
}
