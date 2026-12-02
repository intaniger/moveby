// The gate of "the benchmark page" (benchmark-page, row 19). The snapshot must be a consistent record of one bench
// run, and the BUILT /benchmark/ page must show its numbers (`bun run --cwd apps/site build` once).
import { describe, expect, test } from "bun:test";
import { bench, count, derived, ms, us } from "../src/lib/benchmark.ts";
import { NAV } from "../src/lib/nav.ts";
import { page, unescapeHtml } from "./built.mts";

/// The text of a built page region, without tags or Svelte's hydration comments, as a reader sees it.
function text(html: string): string {
  return unescapeHtml(html.replace(/<!--[\s\S]*?-->/g, "").replace(/<[^>]+>/g, " ")).replace(/\s+/g, " ");
}
/// The HTML of the first element that carries a data attribute, up to its closing tag.
function region(html: string, tag: string, attribute: string): string {
  const match = new RegExp(`<${tag}[^>]*\\b${attribute}\\b[^>]*>([\\s\\S]*?)</${tag}>`).exec(html);
  if (!match) throw new Error(`no <${tag} ${attribute}> on the page`);
  return match[1]!;
}

const ORDER = ["p50", "p90", "p95", "p99", "p999", "max"] as const;

describe("benchmark: the snapshot", () => {
  test("the snapshot is consistent", () => {
    const { cpu, gpu, paired, raf } = bench.measures;
    // The four page measures pool every scene of every launch; the trace pools every scene of one launch.
    for (const measure of [cpu, gpu, paired]) expect(measure.n).toBe(derived.frames);
    expect(raf.n).toBe(derived.frames);
    expect(derived.frames).toBe(90_000);
    for (const whole of [bench.whole.library, bench.whole.clear]) expect(whole.n).toBe(bench.scenes.length * bench.whole.framesPerScene);
    // Percentiles never fall as the rank rises.
    for (const measure of [cpu, gpu, paired, bench.whole.library, bench.whole.clear]) {
      const values = ORDER.map((key) => measure[key]);
      expect(values).toEqual([...values].sort((a, b) => a - b));
    }
    expect(bench.budgetMs).toBeCloseTo(1000 / bench.hz, 3);
    expect(Object.keys(bench.perScene).sort()).toEqual([...bench.scenes].sort());
  });
});

describe("benchmark: the page", () => {
  const html = page("/benchmark/");

  test("the page shows the snapshot", () => {
    const verdict = text(region(html, "section", "data-verdict"));
    expect(verdict).toContain(`${us(bench.whole.library.p99)} µs`);
    expect(verdict).toContain(`${derived.wholeShare}% of the ${us(bench.budgetMs)} µs frame at ${bench.hz} Hz`);
    expect(verdict).toContain(`${us(bench.measures.cpu.p99)} µs`);
    expect(verdict).toContain(`It leaves ${us(derived.headroomMs)} µs`);
    expect(verdict).toContain(`${bench.measures.raf.fps.toFixed(1)} fps`);
    expect(verdict).toContain(`${bench.measures.raf.dropped} of ${count(bench.measures.raf.n)} frames`);

    const all = text(html);
    expect(all).toContain(`${count(derived.frames)} frames per measure`);
    expect(all).toContain(`already costs ${us(bench.whole.clear.p50)} µs`);
    expect(all).toContain(`moveby adds about ${us(derived.libraryAddsMs)} µs`);
    // The bar's legend, smallest chunk first (Tiger 2026-12-02): moveby, Chrome, free.
    const legend = [...region(html, "ul", "data-budget-legend").matchAll(/<li[^>]*>([\s\S]*?)<\/li>/g)].map((li) => text(li[1]!).trim());
    expect(legend.map((line) => line.split(/[:,]/)[0])).toEqual(["moveby", "Chrome", "Free"]);
    const values = [derived.libraryAddsMs, bench.whole.clear.p50, derived.freeMs];
    expect(values).toEqual([...values].sort((a, b) => a - b));
    legend.forEach((line, k) => expect(line).toContain(`${us(values[k]!)} µs`));
    expect(all).toContain(`${bench.package.name}@${bench.package.version}`);
    expect(all).toContain(`${bench.canvas.width} × ${bench.canvas.height}`);

    // One row per scene, and one for all six, each with the snapshot's numbers in column order.
    const table = region(html, "table", "data-scenes");
    const cells = (id: string) => {
      const row = new RegExp(`<tr[^>]*data-scene="${id}"[^>]*>([\\s\\S]*?)</tr>`).exec(table);
      if (!row) throw new Error(`no row for ${id}`);
      return [...row[1]!.matchAll(/<td>([\s\S]*?)<\/td>/g)].slice(1).map((cell) => text(cell[1]!).trim());
    };
    for (const id of bench.scenes) {
      const row = bench.perScene[id as keyof typeof bench.perScene];
      expect(cells(id)).toEqual([row.cpu.p50, row.cpu.p99, row.gpu.p50, row.gpu.p99, row.paired.p99].map(us));
    }
    const { cpu, gpu, paired } = bench.measures;
    expect(cells("all")).toEqual([cpu.p50, cpu.p99, gpu.p50, gpu.p99, paired.p99].map(us));
  });

  test("each histogram holds its frames", () => {
    // The bins plus the frames past the axis end are every frame of the measure: a histogram drops none.
    for (const measure of [bench.measures.cpu, bench.measures.gpu, bench.whole.library]) {
      const { counts, beyond, binMs, axisMs } = measure.histogram;
      expect(counts.reduce((sum, c) => sum + c, 0) + beyond).toBe(measure.n);
      expect(counts.length).toBe(Math.round(axisMs / binMs));
      expect(axisMs).toBeGreaterThanOrEqual(bench.budgetMs);
    }
    // The page draws the three, each with one bar per non-empty bin.
    const figures = [...html.matchAll(/<figure[^>]*data-histogram="([^"]*)"[^>]*>([\s\S]*?)<\/figure>/g)];
    expect(figures.map((figure) => figure[1])).toEqual(["Library main thread", "GPU", "Whole frame"]);
    const sources = [bench.measures.cpu, bench.measures.gpu, bench.whole.library];
    figures.forEach((figure, k) => {
      const bars = (figure[2]!.match(/<rect class="bar/g) ?? []).length;
      expect(bars).toBe(sources[k]!.histogram.counts.filter((c) => c > 0).length);
      expect(text(figure[2]!)).toContain(`p99 ${us(sources[k]!.p99)} µs`);
    });
  });
});

describe("benchmark: the way in", () => {
  test("the home fact links to /benchmark/ and quotes the snapshot", () => {
    const home = page("/");
    const facts = /<section class="facts"[^>]*>([\s\S]*?)<\/section>/.exec(home)![1]!;
    const fact = /<div class="fact">([\s\S]*?)<\/div>/.exec(facts)![1]!;
    expect(fact).toContain('href="/benchmark/"');
    const words = text(fact);
    expect(words).toContain(`p99 of ${count(derived.frames)} measured frames`);
    expect(words).toContain(`is ${ms(bench.measures.paired.p99)} ms, against an ${ms(bench.budgetMs)} ms`);
    expect(words).toContain(`at ${bench.canvas.width}×${bench.canvas.height}`);
  });

  test("the side navigation lists /benchmark/ under More", () => {
    const more = NAV.find((section) => section.heading === "More")!;
    expect(more.pages.map((entry) => entry.href)).toContain("/benchmark/");
  });
});

