// The frame bench runner: a cross-origin-isolated static server (so performance.now() has its fine 5 µs
// resolution, not the coarse 100 µs one), and a headed Chrome over the DevTools protocol (the pattern of
// apps/site/scripts/check.mts). It drives bench.js over every playground variant with the PUBLISHED package
// that apps/site installs from npm, and writes the raw frames and their statistics.
//
//   bun run --cwd apps/site build      # once: the tracks and the atlases under apps/site/build/
//   bun .claude/research/frame-bench-20261202/bench.mts --launches 5 --frames 3000 --warm 300 --profile
//   bun .claude/research/frame-bench-20261202/bench.mts --trace --frames 1200 --warm 300 --out <run>   # GPU-process CPU time
//
// It reads apps/site/ and writes only under results/ next to this file.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { parseArgs } from "node:util";

const HERE = import.meta.dir;
const ROOT = join(HERE, "../../..");
const SITE = join(ROOT, "apps/site");
const BUILD = join(SITE, "build");
const PKG = join(SITE, "node_modules/@i7r.tech/moveby");
const CHROME = process.env.CHROME_PATH ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const PORT = 9336;
const PASSES = ["cpu", "gpu", "sync", "base"] as const;
type PassKind = (typeof PASSES)[number];

const { values: args } = parseArgs({
  options: {
    launches: { type: "string", default: "5" },
    frames: { type: "string", default: "3000" },
    warm: { type: "string", default: "300" },
    scenes: { type: "string" },
    profile: { type: "boolean", default: false },
    trace: { type: "boolean", default: false },
    out: { type: "string" },
  },
});
const LAUNCHES = Number(args.launches);
const FRAMES = Number(args.frames);
const WARM = Number(args.warm);

if (!existsSync(join(BUILD, "tracks"))) throw new Error('apps/site/build/ is missing: run "bun run --cwd apps/site build" first');

// ── The variants: every playground variant.json whose track the site build wrote ──────────────────────

interface Variant { id: string; assets: unknown[]; inputs: { name: string; kind: string; initial?: number }[] }
function variants(): Variant[] {
  const found: Variant[] = [];
  const walk = (dir: string) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) walk(path);
      else if (entry.name === "variant.json") {
        const id = dirname(path).split("/").pop()!;
        if (!existsSync(join(BUILD, "tracks", id, "track.bin"))) continue;
        const json = JSON.parse(readFileSync(path, "utf8"));
        found.push({ id, assets: json.assets, inputs: json.inputs });
      }
    }
  };
  walk(join(SITE, "samples"));
  return found.sort((a, b) => a.id.localeCompare(b.id));
}
let VARIANTS = variants();
if (args.scenes) VARIANTS = VARIANTS.filter((v) => args.scenes!.split(",").includes(v.id));

// ── The server: cross-origin isolated, read-only ─────────────────────────────────────────────────────

function serve() {
  const isolate = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp", "Cache-Control": "no-store" };
  const inside = (base: string, rest: string) => {
    const file = join(base, rest);
    return file.startsWith(base) && existsSync(file) ? file : null;
  };
  return Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    fetch(request) {
      const path = decodeURIComponent(new URL(request.url).pathname);
      let file: string | null = null;
      if (path === "/bench.html" || path === "/bench.js") file = join(HERE, path);
      else if (path.startsWith("/pkg/")) file = inside(PKG, path.slice(5));
      else if (path.startsWith("/tracks/") || /^\/[a-z]+\.png$/.test(path)) file = inside(BUILD, path.slice(1));
      if (!file) return new Response("not found", { status: 404, headers: isolate });
      return new Response(Bun.file(file), { headers: isolate });
    },
  });
}

// ── One headed Chrome, over the DevTools protocol ─────────────────────────────────────────────────────

interface Page {
  evaluate<T>(expression: string): Promise<T>;
  send(method: string, params?: object): Promise<any>;
  problems: string[];
  /// Listen to a DevTools event; returns the function that stops listening.
  on(method: string, listener: (params: any) => void): () => void;
  close(): Promise<void>;
}

async function openChrome(): Promise<Page> {
  const profile = mkdtempSync(join(tmpdir(), "moveby-frame-bench-"));
  const instance = Bun.spawn(
    [CHROME, `--remote-debugging-port=${PORT}`, `--user-data-dir=${profile}`, "--no-first-run",
      "--no-default-browser-check", "--window-size=1400,900",
      // A window behind another one keeps its full frame rate: the bench must not be throttled.
      "--disable-background-timer-throttling", "--disable-renderer-backgrounding",
      "--disable-backgrounding-occluded-windows", "about:blank"],
    { stdout: "ignore", stderr: "ignore" },
  );
  type Target = { type: string; webSocketDebuggerUrl?: string };
  let target: Target | undefined;
  for (let attempt = 0; attempt < 100 && !target; attempt++) {
    await Bun.sleep(200);
    const list = await fetch(`http://127.0.0.1:${PORT}/json/list`).then((r) => r.json() as Promise<Target[]>).catch(() => []);
    target = list.find((entry) => entry.type === "page" && entry.webSocketDebuggerUrl);
  }
  if (!target?.webSocketDebuggerUrl) throw new Error("the Chrome instance opened no DevTools page");
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise<void>((resolve, reject) => {
    socket.addEventListener("open", () => resolve(), { once: true });
    socket.addEventListener("error", () => reject(new Error("no DevTools connection")), { once: true });
  });
  const problems: string[] = [];
  let next = 0;
  const waiting = new Map<number, (reply: any) => void>();
  const listeners = new Set<{ method: string; listener: (params: any) => void }>();
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(String(event.data));
    for (const entry of listeners) if (entry.method === message.method) entry.listener(message.params);
    if (message.id !== undefined) {
      waiting.get(message.id)?.(message);
      waiting.delete(message.id);
    } else if (message.method === "Runtime.exceptionThrown") {
      problems.push(`exception: ${message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text}`);
    } else if (message.method === "Runtime.consoleAPICalled" && message.params.type === "error") {
      problems.push(`console.error: ${message.params.args.map((a: any) => a.value ?? a.description).join(" ")}`);
    }
  });
  const send = (method: string, params: object = {}) =>
    new Promise<any>((resolve, reject) => {
      const id = ++next;
      waiting.set(id, (reply) => (reply.error ? reject(new Error(`${method}: ${reply.error.message}`)) : resolve(reply.result)));
      socket.send(JSON.stringify({ id, method, params }));
    });
  await send("Runtime.enable");
  await send("Page.enable");
  // The window in front: a page the system holds in the background can lose its frame rate.
  await send("Page.bringToFront");
  return {
    problems,
    send,
    on(method, listener) {
      const entry = { method, listener };
      listeners.add(entry);
      return () => listeners.delete(entry);
    },
    async evaluate<T>(expression: string) {
      const reply = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (reply.exceptionDetails) throw new Error(`in the page: ${reply.exceptionDetails.exception?.description ?? reply.exceptionDetails.text}`);
      return reply.result.value as T;
    },
    async close() {
      try { await send("Browser.close"); } catch { /* Chrome closes the socket as it answers */ }
      socket.close();
      instance.kill();
      await instance.exited;
      rmSync(profile, { recursive: true, force: true });
    },
  };
}

// ── Statistics ───────────────────────────────────────────────────────────────────────────────────────

/// Percentile by linear interpolation between closest ranks (Hyndman & Fan type 7, the R and NumPy default).
function quantile(sorted: number[], q: number): number {
  if (!sorted.length) return NaN;
  const h = (sorted.length - 1) * q;
  const lo = Math.floor(h);
  return sorted[lo]! + (h - lo) * ((sorted[Math.min(lo + 1, sorted.length - 1)] ?? sorted[lo]!) - sorted[lo]!);
}
export function describe(values: number[], budget: number) {
  const v = values.filter((x) => Number.isFinite(x)).sort((a, b) => a - b);
  const n = v.length;
  const mean = v.reduce((s, x) => s + x, 0) / n;
  const sd = Math.sqrt(v.reduce((s, x) => s + (x - mean) ** 2, 0) / (n - 1));
  return {
    n, mean, sd, min: v[0]!, p50: quantile(v, 0.5), p90: quantile(v, 0.9), p95: quantile(v, 0.95),
    p99: quantile(v, 0.99), p999: quantile(v, 0.999), max: v[n - 1]!,
    overBudget: v.filter((x) => x > budget).length,
  };
}

// ── The CPU profile: where the library's main-thread time goes ───────────────────────────────────────

function categorize(frame: { functionName: string; url: string }): string {
  const { functionName: fn, url } = frame;
  if (fn === "(idle)") return "idle";
  if (fn === "(program)") return "browser (program)";
  if (fn === "(garbage collector)") return "garbage collector";
  if (fn === "(root)") return "root";
  // The engine is fetched from its URL; the scene module is compiled from bytes, so V8 names it wasm://.
  if (url.endsWith("/pkg/dist/engine/wasm_engine_bg.wasm")) return "library WASM (engine)";
  if (url.startsWith("wasm://")) return "scene module WASM (the page's scene.wasm)";
  if (url.includes("/pkg/dist/engine/")) return "library JS (wasm-bindgen glue)";
  if (url.includes("/pkg/dist/")) return "library JS (binding, passes)";
  if (url.endsWith("/bench.js")) return "bench harness JS";
  if (url === "") return "browser native (WebGL API calls)";
  return `other: ${url}`;
}

async function profilePass(page: Page, id: string) {
  await page.send("Profiler.enable");
  await page.send("Profiler.setSamplingInterval", { interval: 50 });
  await page.send("Profiler.start");
  await page.evaluate(`bench.pass("cpu", ${FRAMES}, ${WARM})`);
  const { profile } = await page.send("Profiler.stop");
  await page.send("Profiler.disable");
  const byId = new Map<number, any>(profile.nodes.map((n: any) => [n.id, n]));
  const categories: Record<string, number> = {};
  const functions: Record<string, number> = {};
  // timeDeltas[k + 1] is the dwell time of samples[k] (the V8 convention).
  for (let k = 0; k < profile.samples.length - 1; k++) {
    const node = byId.get(profile.samples[k])!;
    const dt = profile.timeDeltas[k + 1] / 1000; // µs → ms
    const cat = categorize(node.callFrame);
    categories[cat] = (categories[cat] ?? 0) + dt;
    if (cat !== "idle") {
      const { functionName, url, lineNumber, columnNumber } = node.callFrame;
      const key = `${cat} | ${functionName || "(anonymous)"} ${url.split("/").pop()}:${lineNumber}:${columnNumber}`;
      functions[key] = (functions[key] ?? 0) + dt;
    }
  }
  const top = Object.entries(functions).sort((a, b) => b[1] - a[1]).slice(0, 25);
  // The profile spans the warm frames too: per-frame shares divide by FRAMES + WARM.
  return { id, framesProfiled: FRAMES + WARM, categoriesMs: categories, topFunctionsMs: top };
}

// ── The trace: the CPU time of Chrome's GPU process, which no pass in the page can see ──────────────────

/// Categories every Chrome records (Tracing.getCategories returns an empty list in Chrome 158, so the list
/// is fixed here, and traceFrames() prints what really arrived).
const TRACE_CATEGORIES = ["toplevel", "gpu", "viz", "devtools.timeline", "disabled-by-default-gpu.service", "__metadata"];

async function tracePass(page: Page, kind: string): Promise<any[]> {
  const events: any[] = [];
  const stop = page.on("Tracing.dataCollected", (params) => events.push(...params.value));
  const complete = new Promise<void>((resolve) => { const off = page.on("Tracing.tracingComplete", () => { off(); resolve(); }); });
  await page.send("Tracing.start", { traceConfig: { recordMode: "recordAsMuchAsPossible", includedCategories: TRACE_CATEGORIES }, transferMode: "ReportEvents" });
  await page.evaluate(`bench.pass(${JSON.stringify(kind)}, ${FRAMES}, ${WARM})`);
  await page.send("Tracing.end");
  await complete;
  stop();
  return events;
}

/// The busy time of each thread of interest, per frame. A frame is the window between two consecutive
/// FireAnimationFrame starts on the page's renderer main thread. A thread is busy while a `toplevel` task
/// (the scheduler's RunTask slice) runs on it; the slices of one thread are merged first, so a nested slice
/// is never counted twice.
function traceFrames(events: any[]) {
  const threadName = new Map<string, string>();
  const processName = new Map<number, string>();
  for (const e of events) {
    if (e.ph !== "M") continue;
    if (e.name === "thread_name") threadName.set(`${e.pid}:${e.tid}`, e.args.name);
    if (e.name === "process_name") processName.set(e.pid, e.args.name);
  }
  const fires = events.filter((e) => e.name === "FireAnimationFrame" && e.ph === "X");
  const counts = new Map<number, number>();
  for (const e of fires) counts.set(e.pid, (counts.get(e.pid) ?? 0) + 1);
  const renderer = [...counts].sort((a, b) => b[1] - a[1])[0]?.[0];
  const gpu = [...processName].find(([, name]) => /gpu/i.test(name))?.[0];
  const starts = fires.filter((e) => e.pid === renderer).map((e) => e.ts).sort((a, b) => a - b).slice(WARM);
  const toplevel = events.filter((e) => e.ph === "X" && typeof e.cat === "string" && e.cat.split(",").includes("toplevel") && e.dur > 0);
  const byThread = new Map<string, [number, number][]>();
  for (const e of toplevel) {
    const key = `${e.pid}:${e.tid}`;
    if (!byThread.has(key)) byThread.set(key, []);
    byThread.get(key)!.push([e.ts, e.ts + e.dur]);
  }
  const merged = (key: string) => {
    const spans = (byThread.get(key) ?? []).sort((a, b) => a[0] - b[0]);
    const out: [number, number][] = [];
    for (const [a, b] of spans) {
      const last = out[out.length - 1];
      if (last && a <= last[1]) last[1] = Math.max(last[1], b);
      else out.push([a, b]);
    }
    return out;
  };
  const perFrame = (keys: string[]) => {
    const busy = new Array(Math.max(0, starts.length - 1)).fill(0);
    for (const key of keys) {
      for (const [a, b] of merged(key)) {
        // The frames this span overlaps, by binary search on the window starts.
        let lo = 0, hi = starts.length - 1;
        while (lo < hi) { const mid = (lo + hi + 1) >> 1; if (starts[mid]! <= a) lo = mid; else hi = mid - 1; }
        for (let k = lo; k < busy.length && starts[k]! < b; k++) {
          const overlap = Math.min(b, starts[k + 1]!) - Math.max(a, starts[k]!);
          if (overlap > 0) busy[k] += overlap / 1000; // µs → ms
        }
      }
    }
    return busy;
  };
  const threadsOf = (pid: number | undefined, name?: RegExp) =>
    [...threadName].filter(([key, n]) => Number(key.split(":")[0]) === pid && (!name || name.test(n))).map(([key]) => key);
  const gpuThreads = threadsOf(gpu).map((key) => `${threadName.get(key)} (${merged(key).length} tasks)`);
  return {
    diag: { renderer: renderer && processName.get(renderer), gpuProcess: gpu && processName.get(gpu), frames: starts.length - 1, gpuThreads },
    rendererMain: perFrame(threadsOf(renderer, /^CrRendererMain$/)),
    gpuMain: perFrame(threadsOf(gpu, /^CrGpuMain$/)),
    vizCompositor: perFrame(threadsOf(gpu, /^VizCompositorThread$/)),
    gpuAllThreads: perFrame(threadsOf(gpu)),
  };
}

// ── The run ──────────────────────────────────────────────────────────────────────────────────────────

/// A small seeded shuffle, so each launch takes the scenes in its own order, and the order is on record.
function shuffled<T>(items: T[], seed: number): T[] {
  const out = [...items];
  let s = seed * 2654435761 >>> 0;
  for (let i = out.length - 1; i > 0; i--) {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    const j = s % (i + 1);
    [out[i], out[j]] = [out[j]!, out[i]!];
  }
  return out;
}

const stamp = new Date().toISOString().replace(/[:.]/g, "-");
const OUT = args.out ? join(HERE, "results", args.out) : join(HERE, "results", stamp);
mkdirSync(OUT, { recursive: true });

const server = serve();
const url = `http://127.0.0.1:${server.port}/bench.html`;
const pkgVersion = JSON.parse(readFileSync(join(PKG, "package.json"), "utf8")).version;
const machine = {
  pmset: (await new Response(Bun.spawn(["pmset", "-g", "batt"]).stdout).text()).trim(),
  chip: (await new Response(Bun.spawn(["sysctl", "-n", "machdep.cpu.brand_string"]).stdout).text()).trim(),
  macos: (await new Response(Bun.spawn(["sw_vers", "-productVersion"]).stdout).text()).trim(),
};
console.log(args.trace ? `frame trace: ${VARIANTS.length} scenes × 2 kinds, ${FRAMES} frames (+${WARM} warm) each; @i7r.tech/moveby ${pkgVersion}` : `frame bench: ${VARIANTS.length} scenes × ${PASSES.length} passes × ${LAUNCHES} launches, ${FRAMES} frames (+${WARM} warm) each; @i7r.tech/moveby ${pkgVersion}`);
console.log(machine.pmset.split("\n").pop());

type Raw = { launch: number; scene: string; pass: PassKind; order: number; time: number[] | null; raf: number[] | null; disjointFrames?: number; unresolved?: number };
const raw: Raw[] = [];
const runs: any[] = [];
const profiles: any[] = [];

if (args.trace) {
  // One launch: each scene traced twice, drawing with the library and drawing a clear alone.
  const page = await openChrome();
  const traces: any[] = [];
  try {
    await page.send("Page.navigate", { url });
    for (let k = 0; k < 100 && !(await page.evaluate<boolean>("Boolean(window.bench?.ready)").catch(() => false)); k++) await Bun.sleep(100);
    for (const [index, variant] of VARIANTS.entries()) {
      await page.evaluate(`bench.load(${JSON.stringify(variant)})`);
      // The order alternates by scene, so neither kind is always traced first.
      for (const kind of index % 2 ? ["clear", "cpu"] : ["cpu", "clear"]) {
        const frames = traceFrames(await tracePass(page, kind));
        traces.push({ scene: variant.id, kind, ...frames });
        const med = (v: number[]) => [...v].sort((a, b) => a - b)[v.length >> 1]!.toFixed(3);
        console.log(`  ${variant.id.padEnd(15)} ${kind.padEnd(5)} frames ${frames.diag.frames}  renderer ${med(frames.rendererMain)}  gpu-main ${med(frames.gpuMain)}  viz ${med(frames.vizCompositor)}  gpu-all ${med(frames.gpuAllThreads)} ms (p50)`);
        if (traces.length === 1) console.log("  diag:", JSON.stringify(frames.diag));
      }
    }
    if (page.problems.length) throw new Error(`page problems:\n${page.problems.join("\n")}`);
  } finally {
    await page.close();
    server.stop(true);
  }
  writeFileSync(join(OUT, "trace.json"), JSON.stringify({ pkgVersion, machine, frames: FRAMES, warm: WARM, categories: TRACE_CATEGORIES, traces }));
  console.log(`trace frames: ${join(OUT, "trace.json")}`);
  process.exit(0);
}

for (let launch = 1; launch <= LAUNCHES; launch++) {
  const page = await openChrome();
  try {
    await page.send("Page.navigate", { url });
    for (let k = 0; k < 100 && !(await page.evaluate<boolean>("Boolean(window.bench?.ready)").catch(() => false)); k++) await Bun.sleep(100);
    const caps = await page.evaluate<any>("bench.caps()");
    if (!caps.crossOriginIsolated) throw new Error("the page is not cross-origin isolated: performance.now() is coarse");
    if (/swiftshader|llvmpipe|software/i.test(caps.renderer)) throw new Error(`software GL: ${caps.renderer}`);
    runs.push({ launch, caps: { ...caps, extensions: undefined }, extensions: caps.extensions });
    console.log(`launch ${launch}: ${caps.renderer}; timer ${caps.timerResolutionMs.toFixed(4)} ms; timer query ${caps.timerQuery}; idle rAF ${caps.idleRafMedianMs.toFixed(2)} ms`);

    let order = 0;
    for (const variant of shuffled(VARIANTS, launch)) {
      const loaded = await page.evaluate<any>(`bench.load(${JSON.stringify(variant)})`);
      const sanity = await page.evaluate<any>("bench.sanity()");
      if (!sanity.ok) throw new Error(`${variant.id}: the canvas shows no drawn picture: ${JSON.stringify(sanity)}`);
      // The pass order rotates with the launch, so no pass always runs first (cold) or last (hot).
      const passes = PASSES.map((_, k) => PASSES[(k + launch - 1) % PASSES.length]!);
      for (const kind of passes) {
        const result = await page.evaluate<any>(`bench.pass(${JSON.stringify(kind)}, ${FRAMES}, ${WARM})`);
        raw.push({ launch, scene: variant.id, pass: kind, order: order++, time: result?.time ?? null, raf: result?.raf ?? null,
          disjointFrames: result?.disjointFrames, unresolved: result?.unresolved });
        const t = result?.time?.filter((x: number) => Number.isFinite(x)).sort((a: number, b: number) => a - b);
        console.log(`  ${variant.id.padEnd(15)} ${kind.padEnd(5)} ${t ? `p50 ${quantile(t, 0.5).toFixed(3)}  p99 ${quantile(t, 0.99).toFixed(3)}  max ${t[t.length - 1].toFixed(3)} ms  (n ${t.length})` : "unavailable"}`);
      }
      runs[runs.length - 1][variant.id] = { ...loaded, sanity };
    }
    if (args.profile && launch === 1) {
      for (const variant of VARIANTS) {
        await page.evaluate(`bench.load(${JSON.stringify(variant)})`);
        profiles.push(await profilePass(page, variant.id));
        console.log(`  profiled ${variant.id}`);
      }
    }
    await page.evaluate("bench.release()");
    if (page.problems.length) throw new Error(`page problems:\n${page.problems.join("\n")}`);
  } finally {
    await page.close();
  }
  writeFileSync(join(OUT, "raw.json"), JSON.stringify({ pkgVersion, machine, frames: FRAMES, warm: WARM, runs, raw }));
}
if (profiles.length) writeFileSync(join(OUT, "profile.json"), JSON.stringify(profiles, null, 1));
server.stop(true);
console.log(`raw frames: ${join(OUT, "raw.json")}`);
