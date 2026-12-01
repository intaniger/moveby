// The measurement's harness (scene-wasm-handoff Phase 5, decision 71). It builds the page beside its
// files, serves them on this machine, opens them in each browser, and prints what the pages posted.
//
//   bun run packages/engine-binding/tests/scene-page/measure.ts [--chrome] [--safari] [--repeat=3]
//
// Chrome runs in a SEPARATE instance with a temporary profile, driven over the DevTools protocol: once
// with no CPU throttle and once at 4×, and nothing opens in the browser you already use. It closes
// itself. Safari is the one Safari there is: the page opens in a new tab of it, and the harness closes
// that tab afterwards if Automation lets it. The module is the ordinary build (the fixtures), never a
// debug one. The numbers depend on what else the machine was doing: the load average rides along.
import { cpSync, existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const HERE = new URL("./", import.meta.url);
const REPO = new URL("../../../../", import.meta.url);
const args = new Set(process.argv.slice(2));
const REPEAT = Number([...args].find((arg) => arg.startsWith("--repeat="))?.slice(9) ?? 3);
const DIST = new URL("packages/wasm-engine/dist/", REPO);
if (!existsSync(new URL("wasm_engine_bg.wasm", DIST))) {
  throw new Error('dist/ is missing: run "bun run --cwd packages/wasm-engine build:stable"');
}

// ── Build and serve ────────────────────────────────────────────────────────────

const folder = mkdtempSync(join(tmpdir(), "moveby-scene-page-"));
const built = await Bun.build({
  entrypoints: [new URL("page.ts", HERE).pathname, new URL("engine-web.ts", HERE).pathname],
  outdir: folder,
  target: "browser",
  loader: { ".glsl": "text" },
  // The page asks for the engine at run time; the import map in index.html sends it to engine-web.js.
  external: ["@repo/wasm-engine"],
});
if (!built.success) {
  rmSync(folder, { recursive: true, force: true });
  throw new Error(`the page does not build:\n${built.logs.map(String).join("\n")}`);
}
for (const [from, to] of [
  [new URL("index.html", HERE), "index.html"],
  [new URL("wasm_engine_bg.wasm", DIST), "engine.wasm"],
  [new URL("packages/engine-binding/tests/fixtures/scene-modules.json", REPO), "scene-modules.json"],
  [new URL("packages/engine-binding/tests/fixtures/scene-corpus.wasm", REPO), "scene-corpus.wasm"],
  [new URL("packages/engine-binding/tests/fixtures/scene-deep.wasm", REPO), "scene-deep.wasm"],
]) {
  cpSync(from.pathname, join(folder, to));
}

interface Result {
  run: string;
  scene: string;
  userAgent: string;
  chain?: number;
  trapped: boolean;
  /// `crossOriginIsolated` in the page. A page that is not isolated gets a coarse clock (Chrome:
  /// 100 µs), so its result is not a measurement.
  isolated?: boolean;
  /// The smallest step of `performance.now()` the page saw: the clock's resolution there.
  tickUs?: number;
  loadMs?: number;
  frames?: number;
  /// The whole timed run over its frames: exact to a tick over 2,000 frames, whatever the tick.
  meanUs?: number;
  medianUs?: number;
  p95Us?: number;
  /// The share of frames that read one tick or more.
  tickedShare?: number;
  drawsPerFrame?: number;
  error?: string;
}

const SCENES = ["guide", "corpus", "deep"];
/// The two headers that make the page cross-origin isolated. An isolated page gets a finer clock
/// (`performance.now()` in Chrome: 100 µs without them). Every file is served from here, and the
/// sheets are drawn in the page, so no request crosses an origin.
const ISOLATED = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp" };
const results: Result[] = [];
const watchers = new Set<() => void>();

const server = Bun.serve({
  hostname: "127.0.0.1",
  port: 0,
  async fetch(request) {
    const url = new URL(request.url);
    if (url.pathname === "/result" && request.method === "POST") {
      const result = (await request.json()) as Result;
      results.push(result);
      for (const watch of watchers) watch();
      return new Response("ok", { headers: ISOLATED });
    }
    // This folder only: a path that climbs out of it is not served.
    const path = join(folder, url.pathname === "/" ? "index.html" : url.pathname.slice(1));
    if (!path.startsWith(folder) || !existsSync(path)) return new Response("not found", { status: 404 });
    return new Response(Bun.file(path), { headers: ISOLATED });
  },
});
const origin = `http://127.0.0.1:${server.port}`;

/// Resolve when a run has posted one result per scene; reject after `seconds`, so a page that cannot
/// load ends the harness instead of leaving it waiting.
function waitFor(run: string, seconds = 180): Promise<void> {
  return new Promise((resolve, reject) => {
    const watch = () => {
      if (SCENES.every((scene) => results.some((result) => result.run === run && result.scene === scene))) done();
    };
    const timer = setTimeout(() => done(new Error(`${run}: not every scene posted within ${seconds} s`)), seconds * 1000);
    const done = (error?: Error) => {
      clearTimeout(timer);
      watchers.delete(watch);
      error ? reject(error) : resolve();
    };
    watchers.add(watch);
    watch();
  });
}

const loadAverage = (): string => Bun.spawnSync(["uptime"]).stdout.toString().replace(/^.*load averages?: /, "").trim();

// ── Chrome: a separate instance, over the DevTools protocol ───────────────────

/// The least client the DevTools protocol needs here: one call at a time.
async function connect(url: string) {
  const socket = new WebSocket(url);
  await new Promise<void>((resolve, reject) => {
    socket.addEventListener("open", () => resolve(), { once: true });
    socket.addEventListener("error", () => reject(new Error(`no DevTools connection at ${url}`)), { once: true });
  });
  let next = 0;
  const waiting = new Map<number, (message: { result?: unknown; error?: unknown }) => void>();
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(String(event.data)) as { id?: number; result?: unknown; error?: unknown };
    const reply = message.id === undefined ? undefined : waiting.get(message.id);
    if (message.id !== undefined && reply) {
      waiting.delete(message.id);
      reply(message);
    }
  });
  const send = (method: string, params: object = {}, sessionId?: string): Promise<Record<string, unknown>> =>
    new Promise((resolve, reject) => {
      const id = ++next;
      waiting.set(id, (message) =>
        message.error
          ? reject(new Error(`${method}: ${JSON.stringify(message.error)}`))
          : resolve((message.result ?? {}) as Record<string, unknown>),
      );
      socket.send(JSON.stringify({ id, method, params, sessionId }));
    });
  return { send, close: () => socket.close() };
}

async function chrome(): Promise<void> {
  const port = 9333;
  const profile = mkdtempSync(join(tmpdir(), "moveby-chrome-profile-"));
  const instance = Bun.spawn(
    [
      "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
      `--remote-debugging-port=${port}`,
      `--user-data-dir=${profile}`,
      "--no-first-run",
      "--no-default-browser-check",
      "--window-size=1040,760",
      "--window-position=40,40",
      "about:blank",
    ],
    { stdout: "ignore", stderr: "ignore" },
  );
  let devtools: Awaited<ReturnType<typeof connect>> | undefined;
  try {
    type Version = { webSocketDebuggerUrl?: string; Browser?: string };
    let version: Version = {};
    for (let attempt = 0; attempt < 100 && !version.webSocketDebuggerUrl; attempt++) {
      await Bun.sleep(200);
      version = await fetch(`http://127.0.0.1:${port}/json/version`).then((response) => response.json() as Promise<Version>).catch(() => ({}));
    }
    if (!version.webSocketDebuggerUrl) throw new Error("the Chrome instance opened no DevTools port");
    console.log(`measure: ${version.Browser}, a separate instance`);
    devtools = await connect(version.webSocketDebuggerUrl);
    for (const throttle of [1, 4]) {
      for (let repetition = 1; repetition <= REPEAT; repetition++) {
        const run = `chrome-${throttle}x-${repetition}`;
        const { targetId } = (await devtools.send("Target.createTarget", { url: "about:blank" })) as { targetId: string };
        const { sessionId } = (await devtools.send("Target.attachToTarget", { targetId, flatten: true })) as { sessionId: string };
        await devtools.send("Emulation.setCPUThrottlingRate", { rate: throttle }, sessionId);
        await devtools.send("Page.navigate", { url: `${origin}/?run=${run}` }, sessionId);
        await waitFor(run);
        console.log(`measure: ${run} posted (load ${loadAverage()})`);
        await devtools.send("Target.closeTarget", { targetId });
      }
    }
    await devtools.send("Browser.close");
  } finally {
    devtools?.close();
    // If the instance is still up (a failed run), end it, and remove the profile either way.
    instance.kill();
    await instance.exited;
    rmSync(profile, { recursive: true, force: true });
  }
}

// ── Safari: the one Safari, a new tab ─────────────────────────────────────────

async function safari(): Promise<void> {
  for (let repetition = 1; repetition <= REPEAT; repetition++) {
    const run = `safari-1x-${repetition}`;
    Bun.spawnSync(["open", "-a", "Safari", `${origin}/?run=${run}`]);
    await waitFor(run);
    console.log(`measure: ${run} posted (load ${loadAverage()})`);
  }
  // Close the tabs this harness opened, and only those. Automation may be refused: then they stay.
  const closed = Bun.spawnSync([
    "osascript",
    "-e",
    `tell application "Safari" to close (every tab of every window whose URL starts with "${origin}/")`,
  ]);
  console.log(
    closed.exitCode === 0
      ? "measure: the Safari tabs are closed"
      : `measure: the Safari tabs stay open (${closed.stderr.toString().trim()})`,
  );
}

// ── Report ────────────────────────────────────────────────────────────────────

const browserOf = (userAgent: string): string =>
  userAgent.includes("Chrome/")
    ? `Chrome ${userAgent.match(/Chrome\/([\d.]+)/)?.[1] ?? "?"}`
    : `Safari ${userAgent.match(/Version\/([\d.]+)/)?.[1] ?? "?"}`;

let failure: unknown;
try {
  if (args.has("--chrome")) await chrome();
  if (args.has("--safari")) await safari();
} catch (error) {
  failure = error;
}
server.stop(true);
rmSync(folder, { recursive: true, force: true });

const outFile = join(tmpdir(), "moveby-scene-draw-results.json");
writeFileSync(outFile, JSON.stringify(results, null, 2));
for (const result of results) {
  const head = `${browserOf(result.userAgent).padEnd(14)} ${result.run.padEnd(16)} ${result.scene.padEnd(7)}`;
  if (result.error) console.log(`${head} ERROR${result.trapped ? " (a trap)" : ""}: ${result.error}`);
  else {
    console.log(
      `${head} isolated ${result.isolated}  tick ${result.tickUs} µs  load ${String(result.loadMs).padStart(7)} ms  mean ${String(result.meanUs).padStart(6)} µs  p50 ${String(result.medianUs).padStart(6)} µs  p95 ${String(result.p95Us).padStart(6)} µs  ticked ${result.tickedShare}  draws/frame ${result.drawsPerFrame}${result.chain ? `  chain ${result.chain}` : ""}`,
    );
  }
}
console.log(`measure: ${results.length} results in ${outFile}; load at the end ${loadAverage()}`);
if (failure) throw failure;
