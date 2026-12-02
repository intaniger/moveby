<script lang="ts">
  import Playground from '$lib/Playground.svelte';
</script>

<svelte:head><title>Playground · moveby</title></svelte:head>

<article class="wide">
  <div class="eyebrow">Try it</div>
  <h1>Playground</h1>
  <p class="intro">
    Pick a track, move its inputs, and choose its layers. The tracks are built with <code>moveby build</code> when the
    site is built, and drawn here with the published package, the same way a page of yours draws them.
  </p>
  <Playground />
  <p>
    You change the numbers a scene reads, not the scene. To change a scene or a road, edit its file and build it
    again: the <a href="/quick-start/">Quick Start</a> shows how.
  </p>
  <h2 id="layers"><a class="anchor" href="#layers">What the layer list does</a></h2>
  <p>
    Every checkbox adds or removes one layer from the list that <code>createScene</code> receives. A change builds a new
    scene from the same track. The library draws the layers it is given in its own fixed order. It refuses a list that
    leaves out a layer whose content the track holds, and the playground shows the error it gives.
  </p>
</article>
