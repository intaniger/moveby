<script lang="ts">
  import CurveRows from "$lib/CurveRows.svelte";
  import { analytics } from "$lib/analytics";
  import { installCopyEvent } from "$lib/analytics-core";
  import Playground from "$lib/Playground.svelte";
  import Sample from "$lib/Sample.svelte";
  import { STEPS, bundlephobia, kB } from "$lib/landing";
  import { sampleText } from "$lib/samples";

  /// The install line is a file under `samples/`, like every code block of this page.
  const install = sampleText("landing/install.txt");

  /// The installed package's size, measured by `scripts/size.mts` at build time (bytes, gzipped).
  const FILES = import.meta.glob("/src/lib/generated/size.json", {
    eager: true,
    import: "default",
  }) as Record<
    string,
    { version: string; js: number; engine: number; total: number }
  >;
  const size = FILES["/src/lib/generated/size.json"];
  if (!size)
    throw new Error(
      'src/lib/generated/size.json is missing: run "bun run --cwd apps/site build-samples" first.',
    );
  let copyLabel = $state("Copy");

  async function copy() {
    try {
      await navigator.clipboard.writeText(install);
      copyLabel = "Copied";
    } catch {
      copyLabel = "Select and copy";
    }
    analytics.capture(installCopyEvent(copyLabel === "Copied" ? "copied" : "fallback"));
    setTimeout(() => (copyLabel = "Copy"), 1400);
  }
</script>

<div class="landing">
  <section class="hero" aria-label="Hero">
    <div class="hero-copy">
      <h1>3D animation system in Rust, WebAssembly and WebGL.</h1>
      <p class="blurb">
        Write a scene in a small language, build it once, and draw it on any
        page along a 3D road. One npm package, no bundler settings.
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
      <Playground
        variant="launch-night"
        compact
        drive={{ from: 0, to: 250, seconds: 20 }}
        layers={["road", "field", "scenery", "text"]}
      />
      <p class="caption">
        Launch Night, drawn by the library. It drives itself. Touch the slider,
        and you drive.
      </p>
    </div>
  </section>

  <section class="facts" aria-label="Three facts">
    <div class="fact">
      <h3>&lt; 1.5 ms per frame</h3>
      <p>
        p99 of 90,000 measured frames — CPU pass + GPU pass paired per frame, on
        an M1 Max in Chrome at 1280×720 — is 1.38 ms, against an 8.33 ms
        deadline.
      </p>
      <a href="/benchmark/">See the benchmark →</a>
    </div>
    <div class="fact">
      <h3
        title="{size.total} bytes gzipped: the JS {size.js} and the engine {size.engine}"
      >
        {kB(size.total)} kB gzipped
      </h3>
      <p>
        The JS is {kB(size.js)} kB and the engine is {kB(size.engine)} kB, minified,
        from the installed package. Bundlephobia's headline counts the JS alone.
      </p>
      <a href={bundlephobia("@i7r.tech/moveby", size.version)}>
        Check it on bundlephobia ↗
      </a>
    </div>
    <div class="fact">
      <h3>Raw WebGL</h3>
      <p>No 3D library in the bundle.</p>
      <a href="/quick-start/">Install it →</a>
    </div>
  </section>

  <section aria-label="Curves">
    <h2 id="curves">
      <a class="anchor" href="#curves">Any property, any formula</a>
    </h2>
    <p class="lede">
      Each property of an object is an expression of the rider's position and the
      clock: where the object stands, how big it is, how it turns. A spring, a
      projectile, a seeded swerve or a double jump is a few lines of moveby-lang.
      Each row below is one scene. Its plot is sampled frame by frame from the
      module that <code>moveby build</code> wrote, and its canvas runs that same
      module.
    </p>
    <CurveRows />
    <p>
      <a href="/showcase/">
        Five more curves, and how the scene follows the slider →
      </a>
    </p>
  </section>
  <section aria-label="How it works">
    <h2 id="how-it-works">
      <a class="anchor" href="#how-it-works">How it works</a>
    </h2>
    <p class="lede">
      Three files in, one call per frame. Each block below is read from a file
      that the site's tests check.
    </p>
    <div class="steps">
      {#each STEPS as step, at (step.title)}
        <article class="step">
          <header>
            <div class="num">Step {at + 1}</div>
            <h3>{step.title}</h3>
            <p>{step.blurb}</p>
          </header>
          <Sample
            path={step.path}
            lines={step.lines}
            name={step.tab}
            language={step.language}
          />
        </article>
      {/each}
    </div>
  </section>

  <section class="next" aria-label="Next">
    <h2 id="next"><a class="anchor" href="#next">Where to next</a></h2>
    <ul>
      <li>
        <a class="primary" href="/quick-start/">
          <span class="tag">Start here</span>
          <strong>Quick Start →</strong>
          <span>Install the package, then build and draw your first scene.</span>
        </a>
      </li>
      <li>
        <a href="/playground/">
          <strong>Playground →</strong>
          <span>Pick a track, move its inputs and switch its layers.</span>
        </a>
      </li>
      <li>
        <a href="/reference/cli/">
          <strong>Reference →</strong>
          <span>The command, the road file, the atlas file and the error codes.</span>
        </a>
      </li>
      <li>
        <a href="/planned/">
          <strong>Planned →</strong>
          <span>What moveby does not do yet, or does elsewhere.</span>
        </a>
      </li>
    </ul>
  </section>
</div>
