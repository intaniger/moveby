<script lang="ts">
  import CurveRows from '$lib/CurveRows.svelte';
  import Playground from '$lib/Playground.svelte';
  import Sample from '$lib/Sample.svelte';
  import { STEPS, bundlephobia, kB } from '$lib/landing';
  import { sampleText } from '$lib/samples';

  /// The install line is a file under `samples/`, like every code block of this page.
  const install = sampleText('landing/install.txt');

  /// The installed package's size, measured by `scripts/size.mts` at build time (bytes, gzipped).
  const FILES = import.meta.glob('/src/lib/generated/size.json', { eager: true, import: 'default' }) as Record<
    string,
    { version: string; js: number; engine: number; total: number }
  >;
  const size = FILES['/src/lib/generated/size.json'];
  if (!size) throw new Error('src/lib/generated/size.json is missing: run "bun run --cwd apps/site build-samples" first.');
  let copyLabel = $state('Copy');

  async function copy() {
    try {
      await navigator.clipboard.writeText(install);
      copyLabel = 'Copied';
    } catch {
      copyLabel = 'Select and copy';
    }
    setTimeout(() => (copyLabel = 'Copy'), 1400);
  }
</script>

<svelte:head><title>moveby: 3D animation system in Rust, WebAssembly and WebGL</title></svelte:head>

<div class="landing">
  <section class="hero" aria-label="Hero">
    <div class="hero-copy">
      <h1>3D animation system in Rust, WebAssembly and WebGL.</h1>
      <p class="blurb">
        Write a scene in a small language, build it once, and draw it on any page along a 3D road. One npm package, no
        bundler settings.
      </p>
      <div class="ctas">
        <a class="btn" href="/quick-start/">Start the Quick Start</a>
        <a class="second" href="/playground/">Open the playground →</a>
      </div>
      <div class="install">
        <span><span class="dollar" aria-hidden="true">$</span>{install}</span>
        <button class="copy" type="button" onclick={copy}>{copyLabel}</button>
      </div>
    </div>
    <div class="hero-scene">
      <Playground variant="launch-night" compact drive={{ from: 0, to: 300, seconds: 16 }} />
      <p class="caption">Launch Night, drawn by the library. It drives itself. Touch the slider, and you drive.</p>
    </div>
  </section>

  <section class="facts" aria-label="Three facts">
    <div class="fact">
      <h3>One package</h3>
      <p>The engine <code>.wasm</code> is prebuilt. No Rust toolchain, no bundler settings.</p>
      <a href="/quick-start/">Install it →</a>
    </div>
    <div class="fact">
      <h3 title="{size.total} bytes gzipped: the JS {size.js} and the engine {size.engine}">{kB(size.total)} kB gzipped</h3>
      <p>
        The JS is {kB(size.js)} kB and the engine is {kB(size.engine)} kB, minified, from the installed package.
        Bundlephobia's headline counts the JS alone.
      </p>
      <a href={bundlephobia('@i7r.tech/moveby', size.version)}>Check it on bundlephobia ↗</a>
    </div>
    <div class="fact">
      <h3>Raw WebGL</h3>
      <p>No 3D library in the bundle.</p>
      <a href="/playground/">See the layers →</a>
    </div>
  </section>

  <section aria-label="How it works">
    <h2 id="how-it-works"><a class="anchor" href="#how-it-works">How it works</a></h2>
    <p class="lede">Three files in, one call per frame. Each block below is read from a file that the site's tests check.</p>
    <div class="steps">
      {#each STEPS as step, at (step.title)}
        <article class="step">
          <header>
            <div class="num">Step {at + 1}</div>
            <h3>{step.title}</h3>
            <p>{step.blurb}</p>
          </header>
          <Sample path={step.path} lines={step.lines} name={step.tab} language={step.language} />
        </article>
      {/each}
    </div>
  </section>
  <section aria-label="Curves">
    <h2 id="curves"><a class="anchor" href="#curves">Three curves from a production ride</a></h2>
    <p class="lede">
      These curves come from the scenes of a production scroll-driven ride. Each one has the ride's own formulas,
      written in the library's object dialect, so it builds with <code>moveby build</code> and runs on the canvas of its
      row. The plot is sampled from the built module, frame by frame. It is not redrawn from the formulas.
    </p>
    <CurveRows />
    <p><a href="/showcase/">Five more curves, and how the scene follows the slider →</a></p>
  </section>

  <section class="next" aria-label="Next">
    <h2 id="next"><a class="anchor" href="#next">Where to next</a></h2>
    <ul>
      <li><a href="/quick-start/">Quick Start</a></li>
      <li><a href="/playground/">Playground</a></li>
      <li><a href="/reference/cli/">Reference</a></li>
      <li><a href="/planned/">Planned</a></li>
    </ul>
  </section>
</div>
