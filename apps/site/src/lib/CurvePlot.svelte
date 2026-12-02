<script lang="ts">
  // One plot of a sampled curve, as inline SVG: the axes, the series, and the marks that the card names. Every
  // number on it comes from `curves.json`. The plot has the width of its box and draws once it is measured, so
  // the prerendered page holds an empty box and the browser fills it.
  import type { CurveDef, CurveMark, SampledCurve } from "./curves";

  let { def, data }: { def: CurveDef; data: SampledCurve } = $props();

  const COLORS = ["var(--accent)", "var(--open)", "var(--note)"];
  /// Series that end at the same point (the three swerves) get labels at three heights.
  const LABEL_DY = [-6, 16, 30];
  const MARGIN = { left: 48, right: 16, top: 16, bottom: 38 };
  /// A mark label needs this many pixels to its right. A mark nearer the edge puts the label on its left.
  const LABEL_ROOM = 90;

  let width = $state(0);
  const path = $derived(def.plot.mode === "path");
  const height = $derived(path ? 340 : 240);

  /// A series' plotted values: the sampled values times the series' scale.
  const plotted = (name: string) => {
    const scale = def.series.find((entry) => entry.name === name)?.scale ?? 1;
    return data.series[name]!.map((value) => value * scale);
  };

  /// The lines to draw, each a list of [x, y]. A path plot has one line: its first series across, its second up.
  const lines = $derived(
    path
      ? [
          {
            name: def.series[1]!.name,
            points: plotted(def.series[0]!.name).map(
              (x, i) => [x, plotted(def.series[1]!.name)[i]!] as const,
            ),
          },
        ]
      : def.series.map((entry) => ({
          name: entry.name,
          points: plotted(entry.name).map((y, i) => [data.x[i]!, y] as const),
        })),
  );

  interface Mark {
    x: number;
    y: number;
    text: string;
  }
  /// The points that a mark names, found in the data.
  function marksOf(mark: CurveMark): Mark[] {
    const ys = plotted(mark.series);
    const at = (i: number): Mark => ({
      x: data.x[i]!,
      y: ys[i]!,
      text: ys[i]!.toFixed(mark.digits) + (mark.unit ?? ""),
    });
    if (mark.kind === "last") return [at(ys.length - 1)];
    if (mark.kind === "max") return [at(ys.indexOf(Math.max(...ys)))];
    const found: Mark[] = [];
    for (let i = 1; i < ys.length - 1 && found.length < (mark.count ?? 3); i++)
      if (ys[i]! > ys[i - 1]! && ys[i]! >= ys[i + 1]!) found.push(at(i));
    return found;
  }
  const marks = $derived(def.plot.marks.flatMap(marksOf));

  /// Round tick values inside [low, high], about `count` of them.
  function ticks(low: number, high: number, count: number): number[] {
    const raw = (high - low || 1) / count;
    const magnitude = 10 ** Math.floor(Math.log10(raw));
    const step = [1, 2, 2.5, 5, 10]
      .map((m) => m * magnitude)
      .find((candidate) => candidate >= raw)!;
    const out: number[] = [];
    for (let v = Math.ceil(low / step) * step; v <= high + 1e-9; v += step)
      out.push(+v.toFixed(6));
    return out;
  }

  /// The frame: the data's range with a margin, and for a path the same metres per pixel on both axes.
  const frame = $derived.by(() => {
    const all = lines.flatMap((line) => line.points);
    let [x0, x1] = [
      Math.min(...all.map((p) => p[0])),
      Math.max(...all.map((p) => p[0])),
    ];
    let [y0, y1] = [
      Math.min(...all.map((p) => p[1])),
      Math.max(...all.map((p) => p[1])),
    ];
    const pad = (y1 - y0) * 0.08 || 1;
    y0 -= pad;
    y1 += pad;
    if (path) {
      const k = Math.min(
        (width - MARGIN.left - MARGIN.right) / (x1 - x0),
        (height - MARGIN.top - MARGIN.bottom) / (y1 - y0),
      );
      const [cx, cy] = [(x0 + x1) / 2, (y0 + y1) / 2];
      const [hw, hh] = [
        (width - MARGIN.left - MARGIN.right) / k / 2,
        (height - MARGIN.top - MARGIN.bottom) / k / 2,
      ];
      [x0, x1, y0, y1] = [cx - hw, cx + hw, cy - hh, cy + hh];
    }
    return { x0, x1, y0, y1 };
  });
  const X = (v: number) =>
    MARGIN.left +
    ((v - frame.x0) / (frame.x1 - frame.x0)) *
      (width - MARGIN.left - MARGIN.right);
  const Y = (v: number) =>
    height -
    MARGIN.bottom -
    ((v - frame.y0) / (frame.y1 - frame.y0)) *
      (height - MARGIN.top - MARGIN.bottom);
  const label = $derived(
    `${def.title}: ${def.plot.yLabel} against ${def.plot.xLabel}`,
  );
</script>

<div class="plot" class:tall={path} bind:clientWidth={width}>
  {#if width > 0}
    <svg {width} {height} role="img" aria-label={label}>
      {#each ticks(frame.y0, frame.y1, 5) as v (v)}
        <line
          x1={MARGIN.left}
          x2={width - MARGIN.right}
          y1={Y(v)}
          y2={Y(v)}
          class="grid"
          class:zero={v === 0}
        />
        <text x={MARGIN.left - 6} y={Y(v) + 4} text-anchor="end">{v}</text>
      {/each}
      {#each ticks(frame.x0, frame.x1, width < 520 ? 4 : 7) as v (v)}
        <text x={X(v)} y={height - MARGIN.bottom + 18} text-anchor="middle"
          >{v}</text
        >
      {/each}
      <text x={width - MARGIN.right} y={height - 4} text-anchor="end"
        >{def.plot.xLabel}</text
      >
      <text x={MARGIN.left} y={MARGIN.top - 4}>{def.plot.yLabel}</text>
      {#each lines as line, n (line.name)}
        <path
          class="line"
          d={line.points
            .map(
              (p, i) =>
                `${i ? "L" : "M"}${X(p[0]).toFixed(1)} ${Y(p[1]).toFixed(1)}`,
            )
            .join("")}
          stroke={COLORS[n % COLORS.length]}
        />
        {#if lines.length > 1}
          {@const last = line.points.at(-1)!}
          <text
            x={X(last[0]) - 4}
            y={Y(last[1]) + LABEL_DY[n % LABEL_DY.length]!}
            text-anchor="end"
            style:fill={COLORS[n % COLORS.length]}
            class="series">{line.name}</text
          >
        {/if}
      {/each}
      {#each marks as mark (mark.x + ":" + mark.y)}
        <circle cx={X(mark.x)} cy={Y(mark.y)} r="4.5" class="mark" />
        {@const flip = X(mark.x) > width - MARGIN.right - LABEL_ROOM}
        <text
          x={X(mark.x) + (flip ? -8 : 8)}
          y={Y(mark.y) - 8}
          text-anchor={flip ? "end" : "start"}
          class="mark-text">{mark.text}</text
        >
      {/each}
    </svg>
  {/if}
</div>

<style>
  .plot {
    position: relative;
    min-height: 240px;
    margin: 32px 0;
  }
  .plot.tall {
    min-height: 340px;
  }
  svg {
    display: block;
    max-width: 100%;
  }
  text {
    font: 12px var(--font-body);
    fill: var(--muted);
    paint-order: stroke;
    stroke: var(--surface);
    stroke-width: 4px;
  }
  text.series {
    font-weight: 600;
  }
  text.mark-text {
    fill: var(--fg);
    font-weight: 600;
  }
  .grid {
    stroke: var(--rule);
    stroke-width: 1;
  }
  .grid.zero {
    stroke-width: 1.5;
  }
  .line {
    fill: none;
    stroke-width: 2.25;
    stroke-linejoin: round;
  }
  .mark {
    fill: var(--pit);
  }
</style>
