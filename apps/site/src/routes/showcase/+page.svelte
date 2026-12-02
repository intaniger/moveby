<script lang="ts">
  import Curves from '$lib/Curves.svelte';
</script>

<svelte:head><title>Showcase · moveby</title></svelte:head>

<article class="wide">
  <div class="eyebrow">Try it</div>
  <h1>Showcase</h1>
  <p class="intro">
    How a scene follows the slider, and five curves from a production ride. The home page shows the other three.
  </p>

  <h2 id="scrubbing"><a class="anchor" href="#scrubbing">Scrub it, and the scene follows</a></h2>
  <p>
    Most of <a href="/">the Launch Night scene on the home page</a> is a plain function of <code>position</code> and
    <code>time</code>. The parcel's clock is the road: an <code>interpolate</code> turns the position into the seconds
    that the bounce has run. Drag the slider back, and the parcel un-bounces. The shadow reads the parcel's output, and
    the comet reads the position and the clock. The scene stores no velocity and integrates no step, so a frame costs the
    same wherever you drag. A test checks it: after thousands of frames of history, these objects equal a fresh instance
    at the same inputs.
  </p>
  <p>
    The fireworks are the one exception. Each one is a <code>WHEN</code> block on <code>position</code> that reads
    <code>delta time</code>. That clock counts from the frame where you land in the block. It does not count from the
    road position where the block begins. Drag from before the block to the middle of it, and the clock starts at 0
    where you land. Drag out and back in, and it starts at 0 again. <code>scene.reset()</code> clears every such
    clock.
  </p>

  <h2 id="curves"><a class="anchor" href="#curves">Five more curves from production</a></h2>
  <p>
    These curves come from the scenes of a production scroll-driven ride. Each plot is sampled from the compiled module
    at build time, frame by frame. It is not redrawn from the formulas. Under each plot: the lines of the excerpt, which
    are the ride's own text, and the line they came from. The excerpts keep the ride's own scene dialect. The
    <code>moveby build</code> command refuses that dialect, so these excerpts do not build as they stand. They run
    without a renderer, and the plots show their numbers.
  </p>
  <Curves ids={['rust_lang', 'light', 'parcel_1', 'minutes_hand', 'crossing']} />
  <p><a href="/quick-start/">Start with the Quick Start</a>, or <a href="/playground/">try a track in the playground</a>.</p>
</article>
