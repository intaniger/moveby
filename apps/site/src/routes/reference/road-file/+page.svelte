<script lang="ts">
  import Callout from '$lib/Callout.svelte';
  import PropertyTables from '$lib/PropertyTables.svelte';
  import Sample from '$lib/Sample.svelte';

  let { data } = $props();
</script>

<article class="wide">
  <div class="eyebrow">Reference</div>
  <h1>The road file</h1>
  <p class="intro">
    <code>road.json</code> describes the ground the ride runs on: the route, its lanes, and the fields beside it. The
    tables below list every key of its schema, with its type, its default and its meaning. The site reads them from
    the schema file when it builds.
  </p>
  <p>
    One key is not about the ground: <code>viewDistance</code> holds how far ahead the road draws, in metres. The
    default is 200. A page can change it per load with <code>loadTrack</code>'s <code>viewDistance</code>.
  </p>
  <p>{data.description}</p>
  <Sample path="quick-start/road.json" name="road.json" />
  <p>The <a href="/quick-start/#road-file">Quick Start</a> walks through this file.</p>
  <div id="turn">
    <Callout kind="note" label="Which way turn goes">
      <p>
        <code>turn</code> counts clockwise, seen from above. A positive turn goes right. A negative turn goes left.
      </p>
      <div
        class="diagram"
        role="img"
        aria-label="Seen from above: turn minus 45 points up and to the left, turn 0 points straight ahead, turn plus 45 points up and to the right."
      >
        <svg viewBox="0 0 480 270" aria-hidden="true" focusable="false">
          <defs>
            <marker id="ar-turn" class="dg-head" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="8" markerHeight="8" orient="auto"
              ><path d="M0 0 L10 5 L0 10 z" /></marker
            >
          </defs>
          <text class="dg-note" x="12" y="22">seen from above, driving up the page</text>
          <path class="dg-line" d="M240 212 L134 106" marker-end="url(#ar-turn)" />
          <path class="dg-line" d="M240 212 V62" marker-end="url(#ar-turn)" />
          <path class="dg-line" d="M240 212 L346 106" marker-end="url(#ar-turn)" />
          <text class="dg-mono dg-mid" x="120" y="92">turn: -45</text>
          <text class="dg-mono dg-mid" x="240" y="50">turn: 0</text>
          <text class="dg-mono dg-mid" x="360" y="92">turn: +45</text>
          <path class="dg-rider" d="M240 206 L228 230 L252 230 z" />
          <text class="dg-note dg-mid" x="240" y="252">the rider</text>
        </svg>
      </div>
    </Callout>
  </div>
  <PropertyTables scope="road" tables={data.tables} />
</article>
