<script lang="ts">
  // The benchmark page (benchmark-page, row 19): what a frame of moveby costs, for the people who decide whether it
  // fits their frame budget. Every number comes from the snapshot in $lib/benchmark.json, through $lib/benchmark.
  import { bench, count, derived, us } from "$lib/benchmark";
  import FrameHistogram from "$lib/FrameHistogram.svelte";
  import { VARIANTS } from "$lib/variants";

  const { cpu, gpu, paired, raf } = bench.measures;
  const { library: whole, clear } = bench.whole;
  const titleOf = (id: string) =>
    VARIANTS.find((variant) => variant.id === id)?.title ?? id;
  /// A share of the frame budget, as a CSS width.
  const share = (value: number) =>
    `${((100 * value) / bench.budgetMs).toFixed(2)}%`;
</script>

<article class="wide">
  <div class="eyebrow">Performance</div>
  <h1>Benchmark</h1>
  <p class="intro">
    How much of a frame does moveby take? We rode six of the playground scenes from
    start to finish in Chrome, with the package as npm ships it (<code>
      {bench.package.name}@{bench.package.version}
    </code>), and timed
    {count(derived.frames)} frames per measure. At {bench.hz}&nbsp;Hz, the
    library leaves most of every frame to your own code.
  </p>

  <section class="facts" aria-label="The verdict" data-verdict>
    <div class="fact">
      <h3>{us(whole.p99)} µs</h3>
      <p>
        The whole frame at p99, with nothing left out: the page's main thread
        plus Chrome's GPU process. That is {derived.wholeShare}% of the {us(
          bench.budgetMs,
        )} µs frame at {bench.hz} Hz.
      </p>
    </div>
    <div class="fact">
      <h3>{us(cpu.p99)} µs</h3>
      <p>
        The library's own main-thread time at p99, inside <code>
          scene.draw()
        </code>. It leaves
        {us(derived.headroomMs)} µs of each {bench.hz} Hz frame for your code.
      </p>
    </div>
    <div class="fact">
      <h3>{raf.fps.toFixed(1)} fps</h3>
      <p>
        Delivered by Chrome while the library drew every frame. {raf.dropped} of
        {count(raf.n)} frames took longer than
        {us(1.5 * bench.budgetMs)} µs (1.5 frames).
      </p>
    </div>
  </section>

  <h2 id="where-a-frame-goes">
    <a class="anchor" href="#where-a-frame-goes">Where a frame goes</a>
  </h2>
  <p>
    At the median, one frame costs {us(whole.p50)} µs of CPU across the page and
    Chrome's GPU process. A frame that only clears the canvas already costs {us(
      clear.p50,
    )} µs: that part is Chrome's, whatever a page draws. moveby adds about
    {us(derived.libraryAddsMs)} µs to it.
  </p>
  <!-- Smallest chunk first: moveby, then Chrome, then what is free of the budget. -->
  <div
    class="budget-bar"
    role="img"
    aria-label="Median frame of a {us(bench.budgetMs)} µs budget: moveby {us(
      derived.libraryAddsMs,
    )} µs, Chrome {us(clear.p50)} µs, free {us(derived.freeMs)} µs"
  >
    <span class="seg moveby" style:width={share(derived.libraryAddsMs)}></span>
    <span class="seg chrome" style:width={share(clear.p50)}></span>
    <span class="seg free"></span>
  </div>
  <ul class="budget-legend" data-budget-legend>
    <li>
      <span class="swatch moveby"></span>moveby: {us(derived.libraryAddsMs)} µs
    </li>
    <li>
      <span class="swatch chrome"></span>Chrome, for any WebGL canvas: {us(
        clear.p50,
      )} µs
    </li>
    <li>
      <span class="swatch free"></span>Free, to the {us(bench.budgetMs)} µs budget
      at {bench.hz} Hz: {us(derived.freeMs)} µs
    </li>
  </ul>
  <p>
    Inside the library's own main-thread time, its JavaScript and WebAssembly
    take
    {us(bench.profile.libraryCodeMs[0])}–{us(bench.profile.libraryCodeMs[1])} µs
    per frame. Most of the rest is the browser carrying out its WebGL calls. On the
    GPU, a frame takes {us(gpu.p50)} µs at the median and {us(gpu.p99)} µs at p99.
  </p>

  <h2 id="distributions">
    <a class="anchor" href="#distributions">Every frame</a>
  </h2>
  <p>
    A median hides the slow frames, so here is each measure in full: every
    frame, all six scenes. The axis ends at the budget, or later when a slow
    frame needs it.
  </p>
  <FrameHistogram
    title="Library main thread"
    histogram={cpu.histogram}
    stats={cpu}
    budgetMs={bench.budgetMs}
    hz={bench.hz}
    note="Time inside scene.draw(): the library's JavaScript and WebAssembly, and the WebGL calls it makes."
  />
  <FrameHistogram
    title="GPU"
    histogram={gpu.histogram}
    stats={gpu}
    budgetMs={bench.budgetMs}
    hz={bench.hz}
    note="The GPU's time for the commands of one scene.draw(), from a WebGL timer query."
  />
  <FrameHistogram
    title="Whole frame"
    histogram={whole.histogram}
    stats={whole}
    budgetMs={bench.budgetMs}
    hz={bench.hz}
    note="The page's main thread plus every thread of Chrome's GPU process, from a Chrome trace of one launch."
  />

  <h2 id="per-scene"><a class="anchor" href="#per-scene">Per scene</a></h2>
  <p>
    Each of those scenes from the <a href="/playground/">playground</a>, all six layers on.
    Times in microseconds. "CPU + GPU" adds the two for each frame, as if they
    never overlapped, so it is an upper bound.
  </p>
  <div class="table-wrap">
    <table data-scenes>
      <thead>
        <tr>
          <th>Scene</th><th>Library, p50</th><th>Library, p99</th><th>
            GPU, p50
          </th><th>GPU, p99</th><th>CPU + GPU, p99</th>
        </tr>
      </thead>
      <tbody>
        {#each bench.scenes as id (id)}
          {@const row = bench.perScene[id as keyof typeof bench.perScene]}
          <tr data-scene={id}>
            <td>{titleOf(id)}</td>
            <td>{us(row.cpu.p50)}</td><td>{us(row.cpu.p99)}</td>
            <td>{us(row.gpu.p50)}</td><td>{us(row.gpu.p99)}</td>
            <td>{us(row.paired.p99)}</td>
          </tr>
        {/each}
        <tr data-scene="all">
          <td><strong>All six</strong></td>
          <td>{us(cpu.p50)}</td><td>{us(cpu.p99)}</td>
          <td>{us(gpu.p50)}</td><td>{us(gpu.p99)}</td>
          <td>{us(paired.p99)}</td>
        </tr>
      </tbody>
    </table>
  </div>

  <h2 id="how-we-measured">
    <a class="anchor" href="#how-we-measured">How we measured</a>
  </h2>
  <div class="table-wrap">
    <table data-method>
      <tbody>
        <tr>
          <th scope="row">Package</th><td>
            <code>{bench.package.name}@{bench.package.version}</code>, the npm
            build
          </td>
        </tr>
        <tr>
          <th scope="row">Browser</th><td>
            {bench.browser.replace("/", " ")}, a fresh profile, on the real GPU
            ({bench.renderer})
          </td>
        </tr>
        <tr>
          <th scope="row">Machine</th><td>
            {bench.machine.chip}, macOS {bench.machine.macos}, on {bench.machine
              .power} power, a {bench.hz} Hz display
          </td>
        </tr>
        <tr>
          <th scope="row">Canvas</th><td>
            {bench.canvas.width} × {bench.canvas.height}, all six layers
          </td>
        </tr>
        <tr>
          <th scope="row">Frames</th><td>
            {bench.launches} Chrome launches × {count(bench.framesPerPass)} frames
            per scene and measure, after {bench.warmFrames} warm-up frames. Each
            pass rides the whole track once
          </td>
        </tr>
        <tr>
          <th scope="row">Timer</th><td>
            A cross-origin isolated page, so <code>performance.now()</code> resolves
            5 µs
          </td>
        </tr>
        <tr>
          <th scope="row">Percentiles</th><td>
            Over all frames pooled, by linear interpolation between ranks
          </td>
        </tr>
      </tbody>
    </table>
  </div>
  <p>Each measure ran in its own pass, so one probe never slowed another:</p>
  <ul>
    <li>
      <strong>Library main thread</strong>: <code>performance.now()</code>
      around <code>scene.draw()</code>. It holds the library's JavaScript, its
      WebAssembly, and the WebGL calls it makes.
    </li>
    <li>
      <strong>GPU</strong>: a WebGL timer query (<code>
        EXT_disjoint_timer_query
      </code>) around <code>scene.draw()</code>.
    </li>
    <li>
      <strong>Whole frame</strong>: a Chrome trace of the busy time of the
      page's main thread and of every thread of Chrome's GPU process, which
      decodes the WebGL commands, translates them for the GPU, and composites
      the page. {count(whole.n)} frames, in one launch.
    </li>
    <li>
      <strong>Frame rate</strong>: the interval between animation frames while
      the library drew.
    </li>
  </ul>
</article>

<style>
  .facts {
    margin-bottom: 28px;
  }
  /* Two hues far apart (blue, orange) and a light neutral, so each chunk reads apart from the next. The pair is the
     dataviz reference pair, validated for colour-vision deficiency in both modes; the legend's labels carry the values. */
  article {
    --seg-moveby: #257de0;
    --seg-chrome: #f47230;
    --seg-free: var(--rule);
  }
  @media (prefers-color-scheme: dark) {
    article {
      --seg-moveby: #338ced;
      --seg-chrome: #e76624;
    }
  }
  .budget-bar {
    display: flex;
    height: 18px;
    border-radius: 4px;
    overflow: hidden;
    gap: 2px;
    margin: 18px 0 10px;
  }
  .seg.moveby,
  .swatch.moveby {
    background: var(--seg-moveby);
  }
  .seg.chrome,
  .swatch.chrome {
    background: var(--seg-chrome);
  }
  .seg.free {
    flex: 1;
  }
  .seg.free,
  .swatch.free {
    background: var(--seg-free);
  }
  .budget-legend {
    list-style: none;
    padding: 0;
    margin: 0 0 18px;
    display: flex;
    flex-wrap: wrap;
    gap: 6px 22px;
    font-size: 14px;
    color: var(--muted);
  }
  .budget-legend li {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .swatch {
    width: 12px;
    height: 12px;
    border-radius: 3px;
    display: inline-block;
  }
</style>
