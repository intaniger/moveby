// The frame bench runner: a cross-origin-isolated static server (so performance.now() has its fine 5 µs
// resolution, not the coarse 100 µs one), and a headed Chrome over the DevTools protocol (the pattern of
// apps/site/scripts/check.mts). It drives bench.js over every playground variant with the PUBLISHED package
// that apps/site installs from npm, and writes the raw frames and their statistics.
//
//   bun run --cwd apps/site build      # once: the tracks and the atlases under apps/site/build/
//   bun .claude/research/frame-bench-20261202/bench.mts --launches 5 --frames 3000 --warm 300 --profile
//   bun .claude/research/frame-bench-20261202/bench.mts --trace --frames 1200 --warm 300 --out <run>   # GPU-process CPU time
//   bun .claude/research/frame-bench-20261202/bench.mts --lit --pkg packages/moveby --passes cpu,gpu --out <run>   # the cost of the light
//
// It reads apps/site/ and writes only under results/ next to this file (--lit: and a temporary folder).
import { appendFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { parseArgs } from "node:util";

const HERE = import.meta.dir;
const ROOT = join(HERE, "../../..");
const SITE = join(ROOT, "apps/site");
const BUILD = join(SITE, "build");
// The package the page draws with: the npm copy that apps/site installs, or `--pkg <dir>` (relative to the
// repository root), for example `packages/moveby`, the workspace build of the tree.
const PKG_DIR = (() => { const i = process.argv.indexOf("--pkg"); return i >= 0 ? process.argv[i + 1] : undefined; })();
const PKG = PKG_DIR ? join(ROOT, PKG_DIR) : join(SITE, "node_modules/@i7r.tech/moveby");
const CHROME = process.env.CHROME_PATH ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
// The DevTools port. Two benches on one port attach to each other's page: give a second run its own port.
const PORT_DEFAULT = 9336;
const ALL_PASSES = ["cpu", "gpu", "sync", "base"] as const;
type PassKind = (typeof ALL_PASSES)[number];

const { values: args } = parseArgs({
  options: {
    launches: { type: "string", default: "5" },
    frames: { type: "string", default: "3000" },
    warm: { type: "string", default: "300" },
    scenes: { type: "string" },
    profile: { type: "boolean", default: false },
    trace: { type: "boolean", default: false },
    gc: { type: "boolean", default: false },
    // The positive control of --gc: force a full GC this many ms into every cpu pass (HeapProfiler.collectGarbage).
    "force-gc-at": { type: "string" },
    // Which code allocates the garbage: V8's sampling heap profiler over a cpu pass and a clear pass per scene.
    alloc: { type: "boolean", default: false },
    // With --alloc: the package to draw with (see PKG above), and the allocation rules that fail the run.
    // A rule is a callee (`values`), or a function and its own code (`fillSky:(self)`), or the same with the
    // source file of the function in front (`passes/road.ts#draw:(self)`: `draw` of that file only). A `(self)`
    // rule matches only a function whose own code has a closure, a spread, an object literal or `Object.values`.
    // The run exits 1 when a cpu pass has a binding site that matches a rule and allocates more than --floor
    // bytes per frame.
    pkg: { type: "string" },
    forbid: { type: "string" },
    floor: { type: "string", default: "16" },
    port: { type: "string" },
    // The cost of the light (light-sources.md, Phase 5): `launch-night` unlit, then lit with 0, 1 and 8 lamps,
    // in place of the playground scenes. Needs --pkg with a package that has lighting().
    lit: { type: "boolean", default: false },
    // The passes to time, for a shorter run: for example `cpu,gpu`.
    passes: { type: "string" },
    out: { type: "string" },
  },
});
const PASSES = ALL_PASSES.filter((pass) => !args.passes || args.passes.split(",").includes(pass));
const PORT = Number(args.port ?? PORT_DEFAULT);
const LAUNCHES = Number(args.launches);
const FRAMES = Number(args.frames);
const WARM = Number(args.warm);

if (!existsSync(join(BUILD, "tracks"))) throw new Error('apps/site/build/ is missing: run "bun run --cwd apps/site build" first');

// ── The variants: every playground variant.json whose track the site build wrote ──────────────────────

interface Variant { id: string; lit?: boolean; assets: unknown[]; inputs: { name: string; kind: string; initial?: number }[] }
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
/// The four scenes of --lit. `launch-night` is a straight road from the origin, so the camera is at
/// z = position, and lamps that ride ahead of it are all in view in every frame. No halo: the difference between two
/// lit scenes is the light loop alone.
const LIT_TRACKS = join(tmpdir(), `moveby-frame-bench-lit-${process.pid}`);
function litVariants(): Variant[] {
  const source = join(SITE, "samples/showcase/launch-night");
  const json = JSON.parse(readFileSync(join(source, "variant.json"), "utf8"));
  return [null, 0, 1, 8].map((lamps) => {
    const id = lamps === null ? "unlit" : `lit-${lamps}`;
    const folder = join(LIT_TRACKS, id);
    cpSync(source, folder, { recursive: true });
    if (lamps !== null) {
      const ambient = ["r", "g", "b"].map((part) => `out field ambient_${part} = 0.2\n`).join("");
      const lamp = (k: number) => `object bench_lamp_${k} = light() {
    x = ${k % 2 ? -5 : 5}, y = 5, z = position + ${8 + 12 * k}, radius = 14,
    color_r = 1, color_g = 0.8, color_b = 0.5, glow = 0
}
`;
      appendFileSync(join(folder, "scene.moveby"), `\n${ambient}\n${Array.from({ length: lamps }, (_, k) => lamp(k)).join("\n")}`);
    }
    const inputs = ["scene.moveby", "road.json", "atlas.json"].map((name) => join(folder, name));
    const built = Bun.spawnSync(["node", join(PKG, "bin/moveby.js"), "build", ...inputs, "--out", folder]);
    if (built.exitCode !== 0) throw new Error(`${id}: ${built.stderr.toString()}${built.stdout.toString()}`);
    return { id, lit: lamps !== null, assets: json.assets, inputs: json.inputs };
  });
}
let VARIANTS = args.lit ? litVariants() : variants();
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
      else if (args.lit && path.startsWith("/tracks/")) file = inside(LIT_TRACKS, path.slice(8));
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
  // A port that already answers belongs to another Chrome: attaching to it would drive another run's page.
  if (await fetch(`http://127.0.0.1:${PORT}/json/version`).then(() => true, () => false)) {
    throw new Error(`port ${PORT} already has a DevTools server (another bench?): pass --port`);
  }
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

// ── GC: which frames a garbage collection fell on (--gc) ──────────────────────────────────────────────

/// Only the GC categories (they emit nothing between collections) and the user-timing anchor. No `v8`, no
/// `devtools.timeline`: those emit on every frame, whether or not a GC runs.
const GC_CATEGORIES = ["disabled-by-default-v8.gc", "disabled-by-default-cppgc", "blink.user_timing"];

/// The kind of one merged GC interval, named by its outermost slice.
function gcKind(name: string): string {
  if (name === "V8.GC_SCAVENGER" || name === "V8.GC_MINOR_MARK_SWEEPER") return "minor";
  if (name === "V8.GC_MARK_COMPACTOR") return "major";
  if (name.startsWith("V8.GC_MC_INCREMENTAL")) return "incremental-mark";
  if (name.startsWith("CppGC.")) return "blink";
  return `other: ${name}`;
}

/// One pass under a GC-only trace. The page's main thread is the thread of the anchor mark, and the anchor maps
/// the trace clock to performance.now(): page ms = (ts − offset) / 1000.
async function gcPass(page: Page, kind: string, forceAt?: number) {
  const events: any[] = [];
  const stop = page.on("Tracing.dataCollected", (params) => events.push(...params.value));
  const complete = new Promise<void>((resolve) => { const off = page.on("Tracing.tracingComplete", () => { off(); resolve(); }); });
  await page.send("Tracing.start", { traceConfig: { recordMode: "recordAsMuchAsPossible", includedCategories: GC_CATEGORIES }, transferMode: "ReportEvents" });
  await page.evaluate(`performance.mark("gc-anchor")`);
  const heapBefore = await page.send("Runtime.getHeapUsage");
  const forced = forceAt !== undefined && kind === "cpu"
    ? Bun.sleep(forceAt).then(async () => { const at = await page.evaluate<number>("performance.now()"); await page.send("HeapProfiler.collectGarbage"); return at; })
    : null;
  const result = await page.evaluate<any>(`bench.pass(${JSON.stringify(kind)}, ${FRAMES}, ${WARM}, true)`);
  const forcedAt = forced ? await forced : null;
  const heapAfter = await page.send("Runtime.getHeapUsage");
  await page.send("Tracing.end");
  await complete;
  stop();
  return { result, gc: gcFrames(events, result), heap: { usedBefore: heapBefore.usedSize, usedAfter: heapAfter.usedSize }, forcedAt };
}

/// Merge the GC slices of each renderer thread into pauses, put each main-thread pause on its frame, and sum
/// the background GC time of the other renderer threads.
function gcFrames(events: any[], result: any) {
  const anchor = events.find((e) => e.name === "gc-anchor" && e.cat === "blink.user_timing");
  if (!anchor || !result?.frames) throw new Error("--gc: no anchor mark in the trace, or no frame record from the page");
  const offset = anchor.ts - anchor.args.data.startTime * 1000; // µs
  const main = `${anchor.pid}:${anchor.tid}`;
  const slices = events.filter((e) => e.ph === "X" && e.pid === anchor.pid && e.dur > 0 && /v8\.gc|cppgc/.test(e.cat ?? ""));
  const byThread = new Map<string, any[]>();
  for (const e of slices) {
    const key = `${e.pid}:${e.tid}`;
    if (!byThread.has(key)) byThread.set(key, []);
    byThread.get(key)!.push(e);
  }
  // One GC is a run of sibling slices (safepoint, prologue, the collection, epilogue) with gaps of a few µs. The
  // positive control (gc-control-20261203) shows the gaps between slices of one GC under 0.5 ms, and the gaps
  // between two GCs at 2 ms or more. So slices closer than 0.5 ms are one pause. Its kind is the strongest
  // kind among its slices. Merged intervals [from, to, kind], in µs of the trace clock.
  const GAP_US = 500;
  const RANK = ["major", "minor", "incremental-mark", "blink"];
  const rank = (kind: string) => (RANK.includes(kind) ? RANK.indexOf(kind) : RANK.length);
  const pauses = (key: string, gapUs: number) => {
    const out: [number, number, string][] = [];
    for (const e of (byThread.get(key) ?? []).sort((a, b) => a.ts - b.ts || b.dur - a.dur)) {
      const last = out[out.length - 1];
      const kind = gcKind(e.name);
      if (last && e.ts <= last[1] + gapUs) {
        last[1] = Math.max(last[1], e.ts + e.dur);
        if (rank(kind) < rank(last[2])) last[2] = kind;
      } else out.push([e.ts, e.ts + e.dur, kind]);
    }
    return out;
  };
  const { frameAt, workFrom, workTo } = result.frames as { frameAt: number[]; workFrom: number[]; workTo: number[] };
  const onMain = pauses(main, GAP_US).map(([a, b, kind]) => {
    const from = (a - offset) / 1000; // page ms
    const to = (b - offset) / 1000;
    // The frame: the last rAF timestamp at or before the pause start (−1: before the first frame).
    let lo = -1, hi = frameAt.length - 1;
    while (lo < hi) { const mid = (lo + hi + 1) >> 1; if (frameAt[mid]! <= from) lo = mid; else hi = mid - 1; }
    const k = lo;
    const inWork = k >= 0 ? Math.max(0, Math.min(to, workTo[k]!) - Math.max(from, workFrom[k]!)) : 0;
    return { frame: k - WARM, kind, ms: to - from, atMs: from, inWorkMs: inWork };
  });
  const end = frameAt[frameAt.length - 1]! + 50;
  const inPass = onMain.filter((p) => p.frame >= -WARM && p.atMs <= end);
  let backgroundMs = 0;
  for (const key of byThread.keys()) {
    if (key === main) continue;
    for (const [a, b] of pauses(key, 0)) if ((a - offset) / 1000 >= frameAt[0]! && (a - offset) / 1000 <= end) backgroundMs += (b - a) / 1000;
  }
  return { mainThread: inPass, outsidePass: onMain.length - inPass.length, backgroundMs };
}

// ── Allocation: which code allocates the bytes that a GC later collects (--alloc) ─────────────────────

/// One pass under V8's sampling heap profiler. The two include flags keep the samples of objects that a
/// minor or a major GC already collected: those are exactly the garbage. Every sample is put on two keys:
/// its own frame (often a builtin such as `slice`), and the first library or harness frame on its stack
/// (the line of our code that asked for it). selfSize is V8's estimate of the bytes, scaled by the interval.
async function allocPass(page: Page, kind: string, interval: number) {
  await page.send("HeapProfiler.enable");
  await page.send("HeapProfiler.collectGarbage");
  await page.send("HeapProfiler.startSampling", {
    samplingInterval: interval, includeObjectsCollectedByMajorGC: true, includeObjectsCollectedByMinorGC: true,
  });
  await page.evaluate(`bench.pass(${JSON.stringify(kind)}, ${FRAMES}, ${WARM})`);
  const { profile } = await page.send("HeapProfiler.stopSampling");
  await page.send("HeapProfiler.disable");
  const where = (f: { functionName: string; url: string; lineNumber: number; columnNumber: number }) =>
    `${f.functionName || "(anonymous)"} ${f.url ? `${f.url.split("/").slice(-2).join("/")}:${f.lineNumber + 1}:${f.columnNumber + 1}` : "(native)"}`;
  // The line of our code that asked for the bytes: the deepest frame in the binding bundle (dist/index.js),
  // else in the wasm-bindgen glue, else in the harness. `via` is the frame that allocated (a builtin such as
  // `slice`, or the glue's cast intrinsic), so a key reads "this line, through that call".
  const isBinding = (url: string) => url.endsWith("/pkg/dist/index.js");
  const isGlue = (url: string) => url.includes("/pkg/dist/engine/");
  const isHarness = (url: string) => url.endsWith("/bench.js");
  const self: Record<string, number> = {};
  const sites: Record<string, { bytes: number; frame: any; callee: string; via: Record<string, number> }> = {};
  let total = 0;
  const walk = (node: any, path: any[]) => {
    const here = [...path, node.callFrame];
    if (node.selfSize > 0) {
      total += node.selfSize;
      const via = where(node.callFrame);
      self[via] = (self[via] ?? 0) + node.selfSize;
      const deepest = (test: (url: string) => boolean) => [...here].reverse().find((f) => test(f.url));
      const site = deepest(isBinding) ?? deepest(isGlue) ?? deepest(isHarness);
      // The profile names a function by where it STARTS, not by the line that allocates. The callee that the
      // site called (the frame just below it) pins the line: "(self)" means the site's own code allocated.
      const below = site ? here[here.lastIndexOf(site) + 1] : undefined;
      const callee = below ? below.functionName || "(anonymous)" : "(self)";
      const key = site ? `${where(site)} → ${callee}` : "(no library or harness frame)";
      sites[key] ??= { bytes: 0, frame: site ?? null, callee, via: {} };
      sites[key].bytes += node.selfSize;
      sites[key].via[via] = (sites[key].via[via] ?? 0) + node.selfSize;
    }
    for (const child of node.children ?? []) walk(child, here);
  };
  walk(profile.head, []);
  const n = FRAMES + WARM;
  const bySite = Object.entries(sites).sort((a, b) => b[1].bytes - a[1].bytes).slice(0, 40).map(([key, s]) => ({
    key, bytesPerFrame: s.bytes / n,
    lines: s.frame && isBinding(s.frame.url) ? callLines(s.frame.lineNumber, s.callee) : null,
    via: Object.entries(s.via).sort((a, b) => b[1] - a[1]).map(([v, b]) => ({ via: v, bytesPerFrame: b / n })),
  }));
  // Every site, with the function that holds it and that function's source file, for the --forbid rules.
  const allSites = Object.entries(sites).map(([key, s]) => ({
    key, bytesPerFrame: s.bytes / n, callee: s.callee,
    functionName: s.frame?.functionName || "(anonymous)",
    file: s.frame && isBinding(s.frame.url) ? bundleFile(s.frame.lineNumber) : null,
    // How many lines of the function's own code can allocate (an arrow function, a spread, an object literal,
    // `Object.values`). With none, a `(self)` site is a boxed number: a double read from a typed array, passed
    // to a call that the JIT has not yet optimised. The library cannot remove that, so no rule names it.
    constructs: s.callee === "(self)" && s.frame && isBinding(s.frame.url) ? callLines(s.frame.lineNumber, "(self)").length : 0,
  }));
  const bySelf = Object.entries(self).sort((a, b) => b[1] - a[1]).slice(0, 30).map(([key, b]) => ({ key, bytesPerFrame: b / n }));
  return { kind, interval, frames: n, totalBytes: total, bytesPerFrame: total / n, bySite, bySelf, allSites };
}

/// The bundle has no source map, but it is not minified: a line of dist/index.js is a line of the binding
/// source, as text. Find that text in packages/engine-binding/src. The npm build (0.0.21-ywc) may predate the
/// tree, so a line with no match, or with several, says so instead of guessing.
let DIST_LINES: string[] | null = null;
const distLines = () => (DIST_LINES ??= readFileSync(join(PKG, "dist/index.js"), "utf8").split("\n"));
let SOURCE_LINES: { file: string; line: number; text: string }[] | null = null;
function sourceOf(distLine: number): string {
  const lines = distLines();
  const text = lines[distLine]?.trim();
  if (!text) return "(no dist text)";
  if (!SOURCE_LINES) {
    SOURCE_LINES = [];
    const base = join(ROOT, "packages/engine-binding/src");
    const walk = (dir: string) => {
      for (const entry of readdirSync(dir, { withFileTypes: true })) {
        const path = join(dir, entry.name);
        if (entry.isDirectory()) walk(path);
        else if (entry.name.endsWith(".ts")) readFileSync(path, "utf8").split("\n").forEach((t, i) =>
          SOURCE_LINES!.push({ file: path.slice(ROOT.length + 1), line: i + 1, text: t.trim() }));
      }
    };
    walk(base);
  }
  // A TypeScript line loses its annotations in the bundle (`: Type`, a non-null `!`), and `1.0` prints as `1`.
  const bare = (t: string) => t.replace(/:\s*[A-Za-z_$][\w$.<>\[\]| ]*(?=\s*[,)=])/g, "").replace(/!(?=[.\[);,])/g, "")
    .replace(/(\d)\.0\b/g, "$1").replace(/\s+/g, " ");
  // The bundle marks each source file with a `// ../engine-binding/src/<file>.ts` line: the section of this
  // line names its file. Inside that file, the k-th equal line of the section is the k-th equal source line.
  let from = distLine;
  while (from > 0 && !/^\/\/ \.\.\/engine-binding\/src\/.+\.ts$/.test(lines[from]!)) from--;
  const file = lines[from]!.replace(/^\/\/ \.\.\//, "packages/");
  const same = (t: string) => bare(t.trim()) === bare(text);
  let ordinal = 0;
  for (let k = from + 1; k < distLine; k++) if (same(lines[k]!)) ordinal++;
  const hits = SOURCE_LINES.filter((l) => l.file === file && same(l.text));
  if (hits[ordinal]) return `${file}:${hits[ordinal]!.line}`;
  const anywhere = SOURCE_LINES.filter((l) => same(l.text));
  if (anywhere.length === 0) return `(no source line with this text; the bundle section is ${file})`;
  return `(${anywhere.length} candidate source lines: ${anywhere.slice(0, 4).map((h) => `${h.file}:${h.line}`).join(", ")})`;
}

/// The source file of a bundle line (0-based): the nearest `// ../engine-binding/src/<file>.ts` marker above it,
/// as `<file>.ts` (for example `passes/road.ts`).
function bundleFile(distLine: number): string | null {
  const lines = distLines();
  for (let k = distLine; k >= 0; k--) {
    const marker = /^\/\/ \.\.\/engine-binding\/src\/(.+\.ts)$/.exec(lines[k]!);
    if (marker) return marker[1]!;
  }
  return null;
}

/// The sites of one pass that a --forbid rule matches and that allocate above the floor.
function forbidden(sites: { key: string; bytesPerFrame: number; callee: string; functionName: string; file: string | null; constructs: number }[], rules: string[], floor: number) {
  return sites.filter((site) => site.bytesPerFrame > floor && rules.some((rule) => {
    const [where, name] = rule.includes("#") ? rule.split("#") as [string, string] : [null, rule];
    if (where && !(site.file ?? "").endsWith(where)) return false;
    const self = /^(.+):\(self\)$/.exec(name);
    // A `(self)` rule needs a construct in the function's own code: a boxed number alone does not match.
    return self ? site.callee === "(self)" && site.functionName === self[1] && site.constructs > 0 : site.callee === name;
  }));
}

/// The lines of one bundle function (it starts at `start`, 0-based, and ends at the first later line with its
/// indentation and a closing brace) that call `callee`: `callee(`, `.callee(`. For "(self)", the lines whose own
/// code can allocate: an arrow function, a spread, an object literal, `Object.values`. Each comes with its source.
function callLines(start: number, callee: string) {
  const lines = distLines();
  const indent = lines[start]!.length - lines[start]!.trimStart().length;
  let end = start + 1;
  while (end < lines.length && !(lines[end]!.trim().startsWith("}") && lines[end]!.length - lines[end]!.trimStart().length === indent)) end++;
  const test = callee === "(self)"
    ? (t: string) => /=>|\.\.\.|(^|[=(,]|return)\s*\{\s*\w+[:,}]|Object\.values/.test(t)
    : (t: string) => new RegExp(`(^|[^\\w$])${callee.replace(/[$]/g, "\\$")}\\(`).test(t);
  const out: { dist: number; text: string; source: string }[] = [];
  for (let k = start + 1; k < end; k++) if (test(lines[k]!)) out.push({ dist: k + 1, text: lines[k]!.trim(), source: sourceOf(k) });
  return out;
}

/// A DevTools call that cannot hang the run: it fails after `ms`.
const within = <T>(ms: number, what: string, promise: Promise<T>) =>
  Promise.race([promise, Bun.sleep(ms).then(() => { throw new Error(`timed out after ${ms} ms: ${what}`); })]);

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
const gcs: any[] = [];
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

if (args.alloc) {
  const page = await openChrome();
  const out: any[] = [];
  const violations: any[] = [];
  try {
    await page.send("Page.navigate", { url });
    for (let k = 0; k < 100 && !(await page.evaluate<boolean>("Boolean(window.bench?.ready)").catch(() => false)); k++) await Bun.sleep(100);
    for (const variant of VARIANTS) {
      await within(60_000, `load ${variant.id}`, page.evaluate(`bench.load(${JSON.stringify(variant)})`));
      for (const kind of ["cpu", "clear"]) {
        console.log(`  ${new Date().toISOString().slice(11, 19)} ${variant.id} ${kind}: sampling…`);
        const result = await within(180_000, `${variant.id} ${kind}`, allocPass(page, kind, 256));
        out.push({ scene: variant.id, ...result });
        if (kind === "cpu" && args.forbid) {
          const found = forbidden(result.allSites, args.forbid.split(","), Number(args.floor));
          for (const site of found) console.log(`      FORBIDDEN ${site.bytesPerFrame.toFixed(0).padStart(5)} B  ${site.key}`);
          violations.push(...found.map((site) => ({ scene: variant.id, ...site })));
        }
        console.log(`  ${variant.id.padEnd(15)} ${kind.padEnd(5)} ${result.bytesPerFrame.toFixed(0)} B/frame sampled`);
        for (const { key, bytesPerFrame, lines } of result.bySite.slice(0, 16)) {
          console.log(`      ${bytesPerFrame.toFixed(0).padStart(6)} B  ${key}`);
          for (const l of lines ?? []) console.log(`               index.js:${l.dist}  ${l.source}  ${l.text.slice(0, 70)}`);
          // No call in the body: V8 inlined the function that made the call (for example the glue's `.slice()`).
          if (lines && lines.length === 0) console.log(key.endsWith("(self)")
            ? `               (the function's own code, with no closure, spread or literal: a boxed number or an inlined builtin)`
            : `               (no direct call in this function: an inlined callee made it)`);
        }
        writeFileSync(join(OUT, "alloc.json"), JSON.stringify({ pkgVersion, frames: FRAMES, warm: WARM, passes: out }, null, 1));
      }
    }
    if (page.problems.length) throw new Error(`page problems:\n${page.problems.join("\n")}`);
  } finally {
    await page.close();
    server.stop(true);
  }
  writeFileSync(join(OUT, "alloc.json"), JSON.stringify({ pkgVersion, frames: FRAMES, warm: WARM, passes: out }, null, 1));
  console.log(`allocations: ${join(OUT, "alloc.json")}`);
  if (args.forbid) {
    console.log(violations.length
      ? `forbidden allocations: ${violations.length} site(s) above ${args.floor} B/frame`
      : `forbidden allocations: none above ${args.floor} B/frame (rules: ${args.forbid})`);
  }
  process.exit(violations.length ? 1 : 0);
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
        let result: any;
        if (args.gc) {
          const traced = await gcPass(page, kind, args["force-gc-at"] ? Number(args["force-gc-at"]) : undefined);
          result = traced.result;
          const timed = traced.gc.mainThread.filter((p) => p.frame >= 0);
          gcs.push({ launch, scene: variant.id, pass: kind, ...traced.gc, heap: traced.heap, forcedAt: traced.forcedAt,
            time: result?.time ?? null });
          const kinds = [...new Set(timed.map((p) => p.kind))].map((k) => `${k} ${timed.filter((p) => p.kind === k).length}`).join(", ");
          console.log(`  ${"".padEnd(15)} gc    timed ${timed.length} (${kinds || "none"}; in frame work ${timed.filter((p) => p.inWorkMs > 0).length}, ${timed.reduce((s, p) => s + p.ms, 0).toFixed(3)} ms)  warm ${traced.gc.mainThread.length - timed.length}  background ${traced.gc.backgroundMs.toFixed(3)} ms${traced.forcedAt !== null ? `  forced at ${traced.forcedAt.toFixed(1)}` : ""}`);
        } else {
          result = await page.evaluate<any>(`bench.pass(${JSON.stringify(kind)}, ${FRAMES}, ${WARM})`);
        }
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
  if (args.gc) writeFileSync(join(OUT, "gc.json"), JSON.stringify(gcSummary(), null, 1));
}

/// The GC verdict: per pass, the main-thread GC in the timed frames; and for every slow frame (> 2 ms, or the
/// max of its pass), whether a main-thread GC fell on it.
function gcSummary() {
  const passes = gcs.map(({ launch, scene, pass, mainThread, outsidePass, backgroundMs, heap, forcedAt }) => {
    const timed = mainThread.filter((p: any) => p.frame >= 0);
    return { launch, scene, pass, forcedAt, timedCount: timed.length, timedInWork: timed.filter((p: any) => p.inWorkMs > 0).length,
      timedMs: timed.reduce((s: number, p: any) => s + p.ms, 0), warmCount: mainThread.length - timed.length, outsidePass,
      backgroundMs, heap, events: mainThread };
  });
  const slow: any[] = [];
  for (const g of gcs) {
    if (!g.time) continue;
    const t: number[] = g.time;
    let maxAt = -1;
    for (let i = 0; i < t.length; i++) if (Number.isFinite(t[i]) && (maxAt < 0 || t[i]! > t[maxAt]!)) maxAt = i;
    for (let i = 0; i < t.length; i++) {
      if (!(t[i]! > 2 || i === maxAt)) continue;
      const hits = g.mainThread.filter((p: any) => p.frame === i);
      slow.push({ launch: g.launch, scene: g.scene, pass: g.pass, frame: i, ms: t[i], isPassMax: i === maxAt,
        gc: hits.map((p: any) => ({ kind: p.kind, ms: p.ms, inWorkMs: p.inWorkMs })) });
    }
  }
  const total = (pass: string) => passes.filter((p) => p.pass === pass);
  const byPass = Object.fromEntries(PASSES.map((pass) => [pass, {
    passes: total(pass).length,
    timedCount: total(pass).reduce((s, p) => s + p.timedCount, 0),
    timedInWork: total(pass).reduce((s, p) => s + p.timedInWork, 0),
    timedMs: total(pass).reduce((s, p) => s + p.timedMs, 0),
    warmCount: total(pass).reduce((s, p) => s + p.warmCount, 0),
    slowFrames: slow.filter((s) => s.pass === pass && s.ms > 2).length,
    slowFramesWithGc: slow.filter((s) => s.pass === pass && s.ms > 2 && s.gc.length).length,
  }]));
  return { pkgVersion, frames: FRAMES, warm: WARM, categories: GC_CATEGORIES, byPass, slow, passes };
}
if (profiles.length) writeFileSync(join(OUT, "profile.json"), JSON.stringify(profiles, null, 1));
server.stop(true);
console.log(`raw frames: ${join(OUT, "raw.json")}`);
if (args.lit) {
  // CPU + GPU of the same frame of the same launch, all launches pooled.
  const frames = (scene: string, pass: PassKind, launch: number) => raw.find((r) => r.scene === scene && r.pass === pass && r.launch === launch)?.time ?? [];
  const launches = Array.from({ length: LAUNCHES }, (_, k) => k + 1);
  for (const { id } of VARIANTS) {
    const measures: Record<string, number[]> = {
      cpu: launches.flatMap((launch) => frames(id, "cpu", launch)),
      gpu: launches.flatMap((launch) => frames(id, "gpu", launch)),
      paired: launches.flatMap((launch) => { const gpu = frames(id, "gpu", launch); return frames(id, "cpu", launch).map((ms, i) => ms + gpu[i]!); }),
    };
    for (const [name, values] of Object.entries(measures)) {
      const d = describe(values, 1000 / 120);
      console.log(`| ${id} | ${name} | ${d.n} | ${[d.mean, d.p50, d.p95, d.p99, d.max].map((x) => x.toFixed(3)).join(" | ")} | ${d.overBudget} |`);
    }
  }
  rmSync(LIT_TRACKS, { recursive: true, force: true });
}
