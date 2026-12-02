<script lang="ts">
  // The three curve rows of the home page. A row holds a curve's plot, one block of its code, and a canvas that
  // runs that code. The code, the plot and the canvas come from one file, `samples/showcase/<id>/scene.moveby`:
  // the plot is sampled from the module that `moveby build` wrote from it (`scripts/curves.mts`), the code is
  // read from it, and the canvas loads its `static/tracks/<id>/` copy. The canvas sweeps the curve's range by
  // itself, and the first touch of its slider takes over.
  import CurvePlot from "./CurvePlot.svelte";
  import Playground from "./Playground.svelte";
  import Sample from "./Sample.svelte";
  import { ROWS, curveOf, type SampledCurves } from "./curves";

  const FILES = import.meta.glob("/src/lib/generated/rows.json", {
    eager: true,
    import: "default",
  }) as Record<string, SampledCurves>;
  const data = FILES["/src/lib/generated/rows.json"];
  if (!data) {
    throw new Error(
      'src/lib/generated/rows.json is missing: run "bun run --cwd apps/site build-samples" first.',
    );
  }
</script>

<div class="rows">
  {#each ROWS as row (row.id)}
    {@const def = curveOf(row.id)}
    <section class="curve row" data-curve={row.id} data-variant={row.id}>
      <div class="text">
        <h3>{def.title}</h3>
        <Sample
          path={`showcase/${row.id}/scene.moveby`}
          // lines={row.show}
          language="moveby"
        />
        <CurvePlot
          def={{ ...def, series: row.series, plot: row.plot }}
          data={data[row.id]!}
        />
        <p class="src">{def.prose}</p>
      </div>
      <div class="scene">
        <Playground
          variant={row.id}
          compact
          drive={{
            from: def.sweep.from,
            to: def.sweep.to,
            seconds: row.seconds,
          }}
          layers={["road", "field", "scenery", "text"]}
        />
        <p class="caption">
          Runs the code of this row. It sweeps the curve by itself. Touch the
          slider, and you drive.
        </p>
      </div>
    </section>
  {/each}
</div>

<style>
  .rows {
    display: grid;
    gap: 20px;
    margin: 20px 0;
  }
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    gap: 20px;
    align-items: start;
    min-width: 0;
    border: 1px solid var(--rule);
    border-radius: 12px;
    padding: 4px 18px 16px;
    background: var(--surface);
  }
  .text,
  .scene {
    min-width: 0;
  }
  .scene {
    position: sticky;
    top: 72px;
    padding-top: 16px;
  }
  .row h3 {
    margin: 16px 0 8px;
  }
  .row p {
    margin: 10px 0;
    font-size: 15px;
  }
  .row :global(.codeblock) {
    margin: 12px 0;
  }
  .row :global(.codeblock pre) {
    overflow-x: auto;
  }
  .caption {
    color: var(--muted);
    font-size: 13px;
  }
  .src {
    font-size: 13px;
    color: var(--muted);
    border-top: 1px solid var(--rule);
    padding-top: 10px;
    padding-left: 16px;
    padding-right: 16px;
  }
  /* a phone: one column, and the canvas goes above the plot */
  @media (max-width: 959px) {
    .row {
      grid-template-columns: minmax(0, 1fr);
    }
    .scene {
      order: -1;
      position: static;
    }
  }
</style>
