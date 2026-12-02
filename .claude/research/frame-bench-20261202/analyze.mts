// The analysis of one bench run: reads results/<run>/raw.json (and profile.json), writes summary.json,
// tables.md and report.html (histograms in the style of the reference chart) into the same folder.
//
//   bun .claude/research/frame-bench-20261202/analyze.mts run-20261202
//   bun .claude/research/frame-bench-20261202/analyze.mts run-20261202 --site apps/site/src/lib/benchmark.json
//
// --site also writes the snapshot that the site's /benchmark/ page reads: the statistics and the histogram bins,
// no raw frames (benchmark-page, row 19).
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const RUN_NAME = process.argv[2] && !process.argv[2].startsWith("--") ? process.argv[2] : "run-20261202";
const RUN = join(import.meta.dir, "results", RUN_NAME);
const SITE_AT = process.argv.indexOf("--site");
const SITE_FILE = SITE_AT > 0 ? process.argv[SITE_AT + 1] : undefined;
const data = JSON.parse(readFileSync(join(RUN, "raw.json"), "utf8"));
const profiles = existsSync(join(RUN, "profile.json")) ? JSON.parse(readFileSync(join(RUN, "profile.json"), "utf8")) : [];

/// The frame budget is the display refresh the browser paced rAF at: the median rAF interval of the run.
const allRaf = data.raw.flatMap((r: any) => (r.raf ?? []).filter(Number.isFinite)).sort((a: number, b: number) => a - b);
const PERIOD = allRaf[allRaf.length >> 1];
const HZ = Math.round(1000 / PERIOD);
const BUDGET = 1000 / HZ;

function quantile(sorted: number[], q: number): number {
  const h = (sorted.length - 1) * q;
  const lo = Math.floor(h);
  return sorted[lo]! + (h - lo) * ((sorted[Math.min(lo + 1, sorted.length - 1)] ?? sorted[lo]!) - sorted[lo]!);
}
const finite = (v: number[]) => v.filter((x) => Number.isFinite(x));
function describe(values: number[]) {
  const v = finite(values).sort((a, b) => a - b);
  const n = v.length;
  const mean = v.reduce((s, x) => s + x, 0) / n;
  const sd = Math.sqrt(v.reduce((s, x) => s + (x - mean) ** 2, 0) / (n - 1));
  return { n, mean, sd, min: v[0]!, p50: quantile(v, 0.5), p90: quantile(v, 0.9), p95: quantile(v, 0.95), p99: quantile(v, 0.99),
    p999: quantile(v, 0.999), max: v[n - 1]!, overBudget: v.filter((x) => x > BUDGET).length };
}
/// Student t, two-sided 95 %, for the launch means (df = launches − 1).
const T95: Record<number, number> = { 1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262 };

const scenes: string[] = [...new Set<string>(data.raw.map((r: any) => r.scene))].sort();
const launches: number[] = [...new Set<number>(data.raw.map((r: any) => r.launch))].sort();
const get = (scene: string, pass: string, launch: number) => data.raw.find((r: any) => r.scene === scene && r.pass === pass && r.launch === launch);

/// The measures. `paired` adds the cpu and gpu passes frame by frame: frame i of both passes draws the same
/// inputs on the same launch, so the sum is that frame's library work with no CPU/GPU overlap.
const MEASURES: Record<string, { label: string; series: (scene: string, launch: number) => number[] | null }> = {
  cpu: { label: "library main-thread time (scene.draw: JS + WASM + GL command encoding)", series: (s, l) => get(s, "cpu", l)?.time ?? null },
  gpu: { label: "GPU time (EXT_disjoint_timer_query around scene.draw)", series: (s, l) => get(s, "gpu", l)?.time ?? null },
  paired: {
    label: "CPU + GPU per frame (cpu pass + gpu pass, paired by frame)",
    series: (s, l) => {
      const c = get(s, "cpu", l)?.time;
      const g = get(s, "gpu", l)?.time;
      return c && g ? c.map((x: number, i: number) => x + g[i]) : null;
    },
  },
  sync: { label: "end-to-end, serialized (scene.draw + readPixels 1 px)", series: (s, l) => get(s, "sync", l)?.time ?? null },
  base: { label: "floor of the sync pass (clear + readPixels 1 px)", series: (s, l) => get(s, "base", l)?.time ?? null },
  raf: { label: "rAF interval during the cpu pass (delivered frame time)", series: (s, l) => get(s, "cpu", l)?.raf ?? null },
};

const summary: any = { pkgVersion: data.pkgVersion, machine: data.machine, caps: data.runs[0]?.caps, hz: HZ, budgetMs: BUDGET,
  framesPerPass: data.frames, warm: data.warm, launches: launches.length, measures: {} };

for (const [key, measure] of Object.entries(MEASURES)) {
  const rows: any = {};
  const pooledAll: number[] = [];
  for (const scene of [...scenes, "ALL"]) {
    const perLaunch: number[][] = [];
    for (const launch of launches) {
      const values = scene === "ALL" ? scenes.flatMap((s) => measure.series(s, launch) ?? []) : (measure.series(scene, launch) ?? []);
      if (values.length) perLaunch.push(finite(values));
    }
    if (!perLaunch.length) continue;
    const pooled = perLaunch.flat();
    if (scene !== "ALL") pooledAll.push(...pooled);
    const stats = perLaunch.map((v) => describe(v));
    const means = stats.map((s) => s.mean);
    const mm = means.reduce((a, b) => a + b, 0) / means.length;
    const msd = Math.sqrt(means.reduce((a, b) => a + (b - mm) ** 2, 0) / (means.length - 1));
    const half = (T95[means.length - 1] ?? 1.96) * msd / Math.sqrt(means.length);
    const range = (k: "p50" | "p95" | "p99") => [Math.min(...stats.map((s) => s[k])), Math.max(...stats.map((s) => s[k]))];
    rows[scene] = { ...describe(pooled), meanCi95: [mm - half, mm + half], launchRange: { p50: range("p50"), p95: range("p95"), p99: range("p99") } };
    if (key === "raf") {
      rows[scene].fps = 1000 / rows[scene].mean;
      rows[scene].dropped = pooled.filter((x) => x > 1.5 * BUDGET).length;
    }
  }
  summary.measures[key] = { label: measure.label, rows };
}
const gpuRaw = data.raw.filter((r: any) => r.pass === "gpu");
summary.gpuDisjointFrames = gpuRaw.reduce((s: number, r: any) => s + (r.disjointFrames ?? 0), 0);
summary.gpuUnresolved = gpuRaw.reduce((s: number, r: any) => s + (r.unresolved ?? 0), 0);
summary.profiles = profiles.map((p: any) => ({ id: p.id, perFrameMs: Object.fromEntries(Object.entries(p.categoriesMs as Record<string, number>)
  .filter(([k]) => k !== "idle" && k !== "root").sort((a, b) => b[1] - a[1]).map(([k, v]) => [k, v / p.framesProfiled])) }));
// The trace (bench.mts --trace): the busy time per frame of the renderer main thread and of Chrome's GPU
// process, drawing with the library (`cpu`) and drawing a clear alone (`clear`). Thread busy times, traced.
const tracePath = join(RUN, "trace.json");
const trace = existsSync(tracePath) ? JSON.parse(readFileSync(tracePath, "utf8")) : null;
const THREADS = { rendererMain: "renderer main thread", gpuMain: "GPU process: CrGpuMain", vizCompositor: "GPU process: VizCompositorThread",
  gpuAllThreads: "GPU process: all threads", total: "renderer main + GPU process (all threads)" } as const;
const traceSeries = (t: any, thread: keyof typeof THREADS): number[] =>
  thread === "total" ? t.rendererMain.map((x: number, i: number) => x + t.gpuAllThreads[i]) : t[thread];
if (trace) {
  summary.trace = { frames: trace.frames, warm: trace.warm, categories: trace.categories, rows: {} };
  for (const thread of Object.keys(THREADS) as (keyof typeof THREADS)[]) {
    const row: any = {};
    for (const kind of ["cpu", "clear"]) row[kind] = describe(trace.traces.filter((t: any) => t.kind === kind).flatMap((t: any) => traceSeries(t, thread)));
    row.p50DeltaByScene = Object.fromEntries(scenes.map((scene) => {
      const of = (kind: string) => describe(traceSeries(trace.traces.find((t: any) => t.scene === scene && t.kind === kind), thread)).p50;
      return [scene, of("cpu") - of("clear")];
    }));
    summary.trace.rows[thread] = row;
  }
}
writeFileSync(join(RUN, "summary.json"), JSON.stringify(summary, null, 1));

// ── tables.md ─────────────────────────────────────────────────────────────────────────────────────────

const f = (x: number, d = 3) => x.toFixed(d);
let md = `Run: ${launches.length} Chrome launches × ${scenes.length} scenes × ${data.frames} timed frames per pass (+${data.warm} warm). `
  + `Refresh ${HZ} Hz → budget ${f(BUDGET, 2)} ms. All times in ms. Percentiles: linear interpolation (type 7) over the pooled frames. `
  + `For raf, "> budget" is not shown: rAF timestamps jitter about ±1 ms around the vsync, so a frame drop is an interval over 1.5 × budget. "launch range" = min–max of that percentile across the ${launches.length} launches. "mean 95 % CI" = t interval over the launch means.\n`;
for (const [key, { label, rows }] of Object.entries(summary.measures) as any) {
  md += `\n### ${key}: ${label}\n\n| scene | n | mean ± sd | mean 95 % CI | p50 | p90 | p95 | p99 | p99.9 | max | > budget | p50 launch range | p99 launch range |${key === "raf" ? " fps | dropped (>1.5×) |" : ""}\n`;
  md += `|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|${key === "raf" ? "---:|---:|" : ""}\n`;
  for (const [scene, r] of Object.entries(rows) as any) {
    md += `| ${scene === "ALL" ? "**all six**" : scene} | ${r.n} | ${f(r.mean)} ± ${f(r.sd)} | ${f(r.meanCi95[0])}–${f(r.meanCi95[1])} | ${f(r.p50)} | ${f(r.p90)} | ${f(r.p95)} | ${f(r.p99)} | ${f(r.p999)} | ${f(r.max)} | ${key === "raf" ? "—" : r.overBudget} | ${f(r.launchRange.p50[0])}–${f(r.launchRange.p50[1])} | ${f(r.launchRange.p99[0])}–${f(r.launchRange.p99[1])} |${key === "raf" ? ` ${f(r.fps, 1)} | ${r.dropped} |` : ""}\n`;
  }
}
if (summary.profiles.length) {
  const cats = [...new Set(summary.profiles.flatMap((p: any) => Object.keys(p.perFrameMs)))] as string[];
  md += `\n### CPU profile: main-thread self time per frame (ms), by owner (one launch, sampling every 50 µs, warm frames included)\n\n| owner | ${summary.profiles.map((p: any) => p.id).join(" | ")} |\n|---|${summary.profiles.map(() => "---:").join("|")}|\n`;
  for (const c of cats) md += `| ${c} | ${summary.profiles.map((p: any) => f(p.perFrameMs[c] ?? 0, 4)).join(" | ")} |\n`;
}
if (summary.trace) {
  md += `\n### trace: thread busy time per frame (ms), one launch, ${trace.frames} frames per scene and kind (+${trace.warm} warm), all six scenes pooled\n\n`
    + `cpu = the frame draws with scene.draw(); clear = the frame draws one WebGL clear. Busy = the merged \`toplevel\` task slices of the thread inside the window between two FireAnimationFrame starts. Tracing adds its own overhead.\n\n`
    + `| thread | kind | n | mean ± sd | p50 | p90 | p95 | p99 | p99.9 | max | cpu − clear p50, per scene (min … max) |\n|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n`;
  for (const [thread, label] of Object.entries(THREADS)) {
    const row = summary.trace.rows[thread];
    const deltas = Object.values(row.p50DeltaByScene) as number[];
    for (const kind of ["cpu", "clear"]) {
      const r = row[kind];
      md += `| ${label} | ${kind} | ${r.n} | ${f(r.mean)} ± ${f(r.sd)} | ${f(r.p50)} | ${f(r.p90)} | ${f(r.p95)} | ${f(r.p99)} | ${f(r.p999)} | ${f(r.max)} | ${kind === "cpu" ? `${f(Math.min(...deltas))} … ${f(Math.max(...deltas))}` : ""} |\n`;
    }
  }
}
md += `\nGPU timer queries voided by a disjoint event: ${summary.gpuDisjointFrames}; unresolved: ${summary.gpuUnresolved}.\n`;
writeFileSync(join(RUN, "tables.md"), md);

// ── report.html: one histogram per measure, all six scenes pooled ─────────────────────────────────────

const BIN = 0.1;
function histogram(key: string, title: string, note: string) {
  const values = launches.flatMap((l) => scenes.flatMap((s) => finite(MEASURES[key]!.series(s, l) ?? [])));
  return histogramOf(key, values, summary.measures[key].rows.ALL, title, note);
}
function histogramOf(key: string, values: number[], r: any, title: string, note: string) {
  // The axis runs to the budget, or to p99.9 when that is further: a lone outlier must not squash the shape.
  const xmax = Math.max(Math.ceil(BUDGET + 0.5), Math.ceil(r.p999 + 0.5));
  const beyond = values.filter((v) => v >= xmax).length;
  const bins = new Array(Math.ceil(xmax / BIN)).fill(0);
  for (const v of values) if (v < xmax) bins[Math.floor(v / BIN)]++;
  const W = 760, H = 300, L = 44, R = 16, T = 84, B = 34;
  const x = (ms: number) => L + (ms / xmax) * (W - L - R);
  const ymax = Math.max(...bins);
  const y = (c: number) => T + (H - T - B) * (1 - c / ymax);
  let bars = "";
  bins.forEach((c, i) => {
    if (!c) return;
    const x0 = x(i * BIN) + 1, w = Math.max(1, x((i + 1) * BIN) - x(i * BIN) - 2), h = Math.max(1, H - B - y(c));
    bars += `<rect class="bar" x="${x0.toFixed(1)}" y="${(H - B - h).toFixed(1)}" width="${w.toFixed(1)}" height="${h.toFixed(1)}" rx="1.5"><title>${(i * BIN).toFixed(1)}–${((i + 1) * BIN).toFixed(1)} ms: ${c.toLocaleString("en")} frames (${(100 * c / values.length).toFixed(2)} %)</title></rect>`;
  });
  const marks = ([["p50", r.p50], ["p95", r.p95], ["p99", r.p99]] as [string, number][]).map(([name, v], k) =>
    `<line class="pct" x1="${x(v)}" x2="${x(v)}" y1="${18 + k * 17 + 4}" y2="${H - B}"/><text class="pct-label" ${x(v) + 120 > W - R ? `x="${x(v) - 4}" text-anchor="end"` : `x="${x(v) + 4}"`} y="${18 + k * 17}">${name} ${v.toFixed(2)} ms</text>`).join("");
  const ticks = Array.from({ length: Math.floor(xmax / 2) + 1 }, (_, k) => k * 2).filter((t) => t <= xmax).map((t) => `<text class="tick" x="${x(t)}" y="${H - B + 20}" text-anchor="middle">${t} ms</text>`).join("");
  const budget = `<line class="budget" x1="${x(BUDGET)}" x2="${x(BUDGET)}" y1="${T - 4}" y2="${H - B}"/><text class="budget-label" x="${x(BUDGET) - 4}" y="${T - 10}" text-anchor="end">${BUDGET.toFixed(2)} ms budget (${HZ} Hz)</text>`;
  return `<figure><figcaption>${values.length.toLocaleString("en")} frames · ${title}</figcaption>
<svg viewBox="0 0 ${W} ${H}" role="img" aria-label="${title}: p50 ${r.p50.toFixed(2)} ms, p95 ${r.p95.toFixed(2)} ms, p99 ${r.p99.toFixed(2)} ms, max ${r.max.toFixed(2)} ms">
<line class="axis" x1="${L}" x2="${W - R}" y1="${H - B}" y2="${H - B}"/>${bars}${marks}${budget}${ticks}</svg>
<p>${note} Max ${r.max.toFixed(2)} ms${beyond ? ` (${beyond} frame${beyond === 1 ? "" : "s"} past the axis end, ${xmax} ms)` : ""}.${key === "raf" ? "" : r.overBudget ? ` ${r.overBudget} frame${r.overBudget === 1 ? "" : "s"} of ${r.n.toLocaleString("en")} over budget.` : " No frame over budget."}</p></figure>`;
}
const caps = summary.caps ?? {};
const html = `<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>moveby frame bench</title>
<style>
:root{--t-text:var(--foreground,#191919);--t-muted:var(--muted-foreground,#666666);--t-card:var(--card,#ffffff);--t-rule:var(--border,#e3e6ea);--t-bar:color-mix(in srgb,var(--t-muted) 60%,transparent)}
body{margin:0;color:var(--t-text);font:15px/1.5 var(--font-sans,-apple-system,system-ui,sans-serif)}
main{max-width:820px;margin:0 auto}h1{font-size:22px;margin:0 0 4px}.meta{color:var(--t-muted);font-size:13px;margin:0 0 20px}
figure{margin:0 0 20px;background:var(--t-card);border:1px solid var(--t-rule);border-radius:var(--radius,14px);padding:18px 20px}
figcaption{font:600 12px var(--font-mono,ui-monospace,monospace);letter-spacing:.08em;text-transform:uppercase;color:var(--t-muted);margin-bottom:6px}
svg{width:100%;height:auto;display:block}.bar{fill:var(--t-bar)}.bar:hover{fill:var(--t-muted)}.axis{stroke:var(--t-text);stroke-width:1.5}
.pct{stroke:var(--t-muted);stroke-dasharray:3 3}.pct-label{font:600 13px var(--font-mono,ui-monospace,monospace);fill:var(--t-muted)}
.budget{stroke:var(--t-text);stroke-width:2}.budget-label{font:700 13px var(--font-mono,ui-monospace,monospace);fill:var(--t-text)}.tick{font:12px var(--font-mono,ui-monospace,monospace);fill:var(--t-muted)}
figure p{margin:8px 0 0;color:var(--t-muted);font-size:14px}
</style></head><body><main>
<h1>moveby frame bench</h1>
<p class="meta">@i7r.tech/moveby ${data.pkgVersion} (npm build) · ${caps.renderer ?? ""} · ${caps.userAgent?.match(/Chrome\/[\d.]+/)?.[0] ?? ""} · macOS ${data.machine.macos} · 1280×720 canvas, all six layers ·
six playground scenes, each ridden end to end · ${launches.length} Chrome launches × ${data.frames} frames per pass</p>
${histogram("cpu", "library main thread", "Time inside scene.draw(): the binding JS, the engine and scene-module WASM, and the WebGL calls it issues.")}
${histogram("gpu", "GPU", "GPU execution time of the commands scene.draw() issued, from a TIME_ELAPSED query.")}
${histogram("paired", "CPU + GPU, serialized", "The two passes added frame by frame, as if the GPU began only when the CPU ended: an upper bound of the library's work per frame.")}
${histogram("sync", "end-to-end with readback", "scene.draw() plus a 1-pixel readPixels, which waits for the GPU through Chrome's GPU process. The readback alone (no draw) costs " + summary.measures.base.rows.ALL.p50.toFixed(2) + " ms at p50.")}
${trace ? histogramOf("total", trace.traces.filter((t: any) => t.kind === "cpu").flatMap((t: any) => traceSeries(t, "total")), summary.trace.rows.total.cpu,
  "renderer + GPU process, traced", "The busy time of the renderer main thread plus every thread of Chrome's GPU process (command decode, ANGLE → Metal, compositing), from a Chrome trace of one launch. A frame that draws one clear alone costs " + summary.trace.rows.total.clear.p50.toFixed(2) + " ms at p50: most of this time is Chrome's own, per frame, whatever the canvas draws.") : ""}
${histogram("raf", "delivered frame interval", "The rAF interval while the library drew every frame. " + summary.measures.raf.rows.ALL.fps.toFixed(1) + " fps mean; " + summary.measures.raf.rows.ALL.dropped + " intervals over 1.5 × budget.")}
</main></body></html>`;
writeFileSync(join(RUN, "report.html"), html);
console.log(md);

// ── The site snapshot (--site) ─────────────────────────────────────────────────────────────────────

if (SITE_FILE) {
  const r3 = (x: number) => Math.round(x * 1000) / 1000;
  const stats = (r: any) => ({ n: r.n, mean: r3(r.mean), sd: r3(r.sd), p50: r3(r.p50), p90: r3(r.p90), p95: r3(r.p95), p99: r3(r.p99),
    p999: r3(r.p999), max: r3(r.max), overBudget: r.overBudget });
  /// The bins of one histogram, as report.html draws them: 0.1 ms wide, from 0 to the axis end; the frames at or
  /// past the end are counted, not binned.
  const bins = (values: number[], r: any) => {
    const axisMs = Math.max(Math.ceil(BUDGET + 0.5), Math.ceil(r.p999 + 0.5));
    const counts = new Array(Math.round(axisMs / BIN)).fill(0);
    let beyond = 0;
    for (const v of values) {
      if (v >= axisMs) beyond++;
      else counts[Math.floor(v / BIN)]++;
    }
    return { binMs: BIN, axisMs, counts, beyond };
  };
  const pooled = (key: string) => launches.flatMap((l) => scenes.flatMap((s) => finite(MEASURES[key]!.series(s, l) ?? [])));
  const wholeOf = (kind: string) => trace.traces.filter((t: any) => t.kind === kind).flatMap((t: any) => traceSeries(t, "total"));
  const perScene = Object.fromEntries(scenes.map((scene) => [scene, {
    cpu: { p50: r3(summary.measures.cpu.rows[scene].p50), p99: r3(summary.measures.cpu.rows[scene].p99) },
    gpu: { p50: r3(summary.measures.gpu.rows[scene].p50), p99: r3(summary.measures.gpu.rows[scene].p99) },
    paired: { p50: r3(summary.measures.paired.rows[scene].p50), p99: r3(summary.measures.paired.rows[scene].p99) },
  }]));
  // The profile, per frame and per scene, in the owners a reader needs: the library's own code, the browser's
  // work for the library's WebGL calls, and the page's compiled scene module.
  const owners = summary.profiles.map((p: any) => {
    const ms = (...keys: string[]) => keys.reduce((sum, k) => sum + (p.perFrameMs[k] ?? 0), 0);
    return { scene: p.id, libraryCode: ms("library WASM (engine)", "library JS (binding, passes)", "library JS (wasm-bindgen glue)"),
      webglCalls: ms("browser native (WebGL API calls)"), sceneModule: ms("scene module WASM (the page's scene.wasm)") };
  });
  const range = (key: string) => [r3(Math.min(...owners.map((o: any) => o[key]))), r3(Math.max(...owners.map((o: any) => o[key])))];
  const snapshot = {
    run: RUN_NAME,
    date: "2026-12-02",
    package: { name: "@i7r.tech/moveby", version: data.pkgVersion },
    machine: { chip: data.machine.chip, macos: data.machine.macos, power: /AC Power/.test(data.machine.pmset) ? "AC" : "battery" },
    browser: caps.userAgent?.match(/Chrome\/[\d.]+/)?.[0] ?? "",
    renderer: caps.renderer ?? "",
    // The drawn size. A run records it in sanity (after the fix of 2026-12-02); run-20261202 predates the fix, and a
    // probe with the same bench.html drew 1280 × 720 in all six scenes.
    canvas: { width: data.runs[0][scenes[0]!].sanity?.width ?? 1280, height: data.runs[0][scenes[0]!].sanity?.height ?? 720 },
    hz: HZ,
    budgetMs: r3(BUDGET),
    launches: launches.length,
    framesPerPass: data.frames,
    warmFrames: data.warm,
    scenes,
    measures: {
      cpu: { ...stats(summary.measures.cpu.rows.ALL), histogram: bins(pooled("cpu"), summary.measures.cpu.rows.ALL) },
      gpu: { ...stats(summary.measures.gpu.rows.ALL), histogram: bins(pooled("gpu"), summary.measures.gpu.rows.ALL) },
      paired: stats(summary.measures.paired.rows.ALL),
      raf: { mean: r3(summary.measures.raf.rows.ALL.mean), fps: Math.round(summary.measures.raf.rows.ALL.fps * 10) / 10,
        dropped: summary.measures.raf.rows.ALL.dropped, n: summary.measures.raf.rows.ALL.n },
    },
    whole: {
      framesPerScene: trace.frames,
      library: { ...stats(summary.trace.rows.total.cpu), histogram: bins(wholeOf("cpu"), summary.trace.rows.total.cpu) },
      clear: stats(summary.trace.rows.total.clear),
    },
    profile: { libraryCodeMs: range("libraryCode"), webglCallsMs: range("webglCalls"), sceneModuleMs: range("sceneModule") },
    perScene,
  };
  const out = resolve(process.cwd(), SITE_FILE);
  writeFileSync(out, JSON.stringify(snapshot, null, 1) + "\n");
  console.log(`site snapshot: ${out} (${JSON.stringify(snapshot).length} bytes)`);
}
