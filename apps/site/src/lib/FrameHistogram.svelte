<script lang="ts">
  // One histogram of frame times, from a bench snapshot's bins (benchmark-page, row 19). Static SVG: a bar per bin,
  // dashed lines at p50, p95 and p99, and a solid line at the frame budget. No <title> per bar: the
  // layout's <title> is the page's only one (tests/meta.test.mts). The data is in milliseconds; the labels print µs.
  import { us } from '$lib/benchmark';
  interface Histogram {
    binMs: number;
    axisMs: number;
    counts: number[];
    beyond: number;
  }
  interface Stats {
    n: number;
    p50: number;
    p95: number;
    p99: number;
    max: number;
  }
  let { title, histogram, stats, budgetMs, hz, note }: {
    title: string;
    histogram: Histogram;
    stats: Stats;
    budgetMs: number;
    hz: number;
    note: string;
  } = $props();

  const W = 720, H = 260, L = 8, R = 8, T = 78, B = 30;
  const x = (msValue: number) => L + (msValue / histogram.axisMs) * (W - L - R);
  const peak = $derived(Math.max(...histogram.counts));
  const height = (c: number) => Math.max(1, (H - T - B) * (c / peak));
  const ticks = $derived(Array.from({ length: Math.floor(histogram.axisMs / 2) + 1 }, (_, k) => k * 2));
  // A label that would run past the right edge sits on the left of its line.
  const anchorOf = (msValue: number) => (x(msValue) + 120 > W - R ? 'end' : 'start');
  const lines = $derived([
    { name: 'p50', value: stats.p50 },
    { name: 'p95', value: stats.p95 },
    { name: 'p99', value: stats.p99 }
  ]);
</script>

<figure class="frame-histogram" data-histogram={title}>
  <figcaption>{stats.n.toLocaleString('en')} frames · {title}</figcaption>
  <svg viewBox="0 0 {W} {H}" role="img"
    aria-label="{title}: p50 {us(stats.p50)} µs, p95 {us(stats.p95)} µs, p99 {us(stats.p99)} µs, max {us(stats.max)} µs, budget {us(budgetMs)} µs">
    <line class="axis" x1={L} x2={W - R} y1={H - B} y2={H - B} />
    {#each histogram.counts as c, i (i)}
      {#if c > 0}
        <rect class="bar" x={x(i * histogram.binMs) + 1} y={H - B - height(c)}
          width={Math.max(1, x((i + 1) * histogram.binMs) - x(i * histogram.binMs) - 2)} height={height(c)} rx="1.5" />
      {/if}
    {/each}
    {#each lines as line, k (line.name)}
      <line class="pct" x1={x(line.value)} x2={x(line.value)} y1={22 + k * 17} y2={H - B} />
      <text class="pct-label" x={anchorOf(line.value) === 'end' ? x(line.value) - 4 : x(line.value) + 4} y={18 + k * 17}
        text-anchor={anchorOf(line.value)}>{line.name} {us(line.value)} µs</text>
    {/each}
    <line class="budget" x1={x(budgetMs)} x2={x(budgetMs)} y1={T - 4} y2={H - B} />
    <text class="budget-label" x={x(budgetMs) - 4} y={T - 10} text-anchor="end">{us(budgetMs)} µs budget ({hz} Hz)</text>
    {#each ticks as t (t)}
      <text class="tick" x={x(t)} y={H - B + 20} text-anchor={t === 0 ? 'start' : 'middle'}>{us(t)} µs</text>
    {/each}
  </svg>
  <p>
    {note} Max {us(stats.max)} µs{#if histogram.beyond > 0}&nbsp;({histogram.beyond} past the {us(histogram.axisMs)} µs axis){/if}.
  </p>
</figure>

<style>
  .frame-histogram {
    margin: 0 0 18px;
    background: var(--surface);
    border: 1px solid var(--rule);
    border-radius: 12px;
    padding: 16px 18px;
  }
  figcaption {
    font: 600 12px var(--font-mono);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
    margin-bottom: 6px;
  }
  svg {
    width: 100%;
    height: auto;
    display: block;
  }
  .bar {
    fill: color-mix(in srgb, var(--muted) 55%, transparent);
  }
  .axis {
    stroke: var(--fg);
    stroke-width: 1.5;
  }
  .pct {
    stroke: var(--muted);
    stroke-dasharray: 3 3;
  }
  .pct-label {
    font: 600 13px var(--font-mono);
    fill: var(--muted);
  }
  .budget {
    stroke: var(--fg);
    stroke-width: 2;
  }
  .budget-label {
    font: 700 13px var(--font-mono);
    fill: var(--fg);
  }
  .tick {
    font: 12px var(--font-mono);
    fill: var(--muted);
  }
  p {
    margin: 8px 0 0;
    color: var(--muted);
    font-size: 14px;
  }
</style>
