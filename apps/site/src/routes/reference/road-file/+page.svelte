<script lang="ts">
  import PropertyTables from '$lib/PropertyTables.svelte';
  import Sample from '$lib/Sample.svelte';

  let { data } = $props();
</script>

<svelte:head><title>The road file · moveby</title></svelte:head>

<article class="wide">
  <div class="eyebrow">Reference</div>
  <h1>The road file</h1>
  <p class="intro">
    <code>road.json</code> describes the ground the ride runs on: the route, its lanes, and the fields beside it. The
    tables below list every key of its schema, with its type, its default and its meaning. The site reads them from
    the schema file when it builds.
  </p>
  <p>{data.description}</p>
  <Sample path="quick-start/road.json" name="road.json" />
  <p>
    The <a href="/quick-start/#road-file">Quick Start</a> walks through this file. The sign of <code>turn</code> is
    clockwise, seen from above: a positive turn goes right.
  </p>
  <PropertyTables scope="road" tables={data.tables} />
</article>
