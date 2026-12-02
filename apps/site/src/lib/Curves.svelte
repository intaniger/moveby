<script lang="ts">
  // The cards of the curves that a page names: for each one, a plot sampled from the compiled excerpt, the lines
  // of the excerpt that the card names, and where in the production ride they came from. The data is written by
  // `scripts/build-samples.mts`. The code is read from the excerpt's file, never pasted.
  import Code from './Code.svelte';
  import CurvePlot from './CurvePlot.svelte';
  import { curveOf, type CurveDef, type SampledCurves } from './curves';
  import { sampleText } from './samples';

  /// The ids of the cards to show, in the order to show them.
  let { ids }: { ids: string[] } = $props();
  const defs = $derived(ids.map(curveOf));

  const FILES = import.meta.glob('/src/lib/generated/curves.json', { eager: true, import: 'default' }) as Record<string, SampledCurves>;
  const data = FILES['/src/lib/generated/curves.json'];
  if (!data) {
    throw new Error('src/lib/generated/curves.json is missing: run "bun run --cwd apps/site build-samples" first.');
  }

  /// The lines of the excerpt that a card shows.
  const shown = (def: CurveDef) =>
    sampleText(`showcase/curves/${def.id}.moveby`).split('\n').slice(def.show[0] - 1, def.show[1]).join('\n');
</script>

<div class="curves">
  {#each defs as def (def.id)}
    <section class="curve" data-curve={def.id}>
      <h3>{def.title}</h3>
      <CurvePlot {def} data={data[def.id]!} />
      <p>{def.prose}</p>
      <Code name={`${def.id}.moveby, lines ${def.show[0]} to ${def.show[1]}`} code={shown(def)} language="moveby" />
      <p class="src">
        Source in the production ride: <code>{def.source.file}:{def.source.line}</code><br />
        Without it: {def.without}.
      </p>
    </section>
  {/each}
</div>

<style>
  .curves { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 420px), 1fr)); gap: 20px; margin: 20px 0; }
  .curve { min-width: 0; border: 1px solid var(--rule); border-radius: 12px; padding: 4px 18px 16px; background: var(--surface); }
  .curve h3 { margin: 16px 0 8px; }
  .curve p { margin: 10px 0; font-size: 15px; }
  .curve :global(.codeblock) { margin: 12px 0; }
  .curve :global(.codeblock pre) { overflow-x: auto; }
  .src { font-size: 13px; color: var(--muted); border-top: 1px solid var(--rule); padding-top: 10px; }
</style>
