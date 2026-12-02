<script lang="ts">
  import PropertyTables from '$lib/PropertyTables.svelte';
  import Sample from '$lib/Sample.svelte';

  let { data } = $props();
</script>

<svelte:head><title>The atlas file · moveby</title></svelte:head>

<article class="wide">
  <div class="eyebrow">Reference</div>
  <h1>The atlas file and the font</h1>
  <p class="intro">
    <code>atlas.json</code> says how your images are cut: the grid of the sprite sheet, the grid of the field tiles, and
    the font of the signs. The tables list every key of its schema, and of the font file it names. The site reads them
    from the schema files when it builds.
  </p>
  <h2 id="atlas"><a class="anchor" href="#atlas">atlas.json</a></h2>
  <p>{data.atlasDescription}</p>
  <Sample path="quick-start/atlas.json" name="atlas.json" />
  <PropertyTables scope="atlas" tables={data.atlasTables} />
  <h2 id="font"><a class="anchor" href="#font">The font file</a></h2>
  <p>{data.fontDescription}</p>
  <PropertyTables scope="font" tables={data.fontTables} />
</article>
