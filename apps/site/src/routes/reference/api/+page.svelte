<script lang="ts">
  import Code from '$lib/Code.svelte';

  let { data } = $props();
  /// A sentence in its parts: each second part stands between backticks, and shows as code.
  const parts = (sentence: string) => sentence.split('`');
</script>

<article class="wide">
  <div class="eyebrow">Reference</div>
  <h1>The JavaScript API</h1>
  <p class="intro">
    Everything that you can import from <code>@i7r.tech/moveby</code>. The names and the signatures are read from the
    package's own type declarations when the site builds.
  </p>

  <h2 id="canvas"><a class="anchor" href="#canvas">The scene and its canvas</a></h2>
  <h3>The canvas pixel size</h3>
  <p>
    Each <code>scene.draw()</code> sets <code>canvas.width</code> and <code>canvas.height</code> to the canvas's CSS
    size, when they differ. So give the canvas its size in CSS. On such a canvas, a <code>width</code> or
    <code>height</code> that your code sets is overwritten at the next draw.
  </p>
  <p>
    moveby does not read <code>devicePixelRatio</code>. On a screen with a ratio of 2, a canvas of 800 × 450 CSS pixels
    is drawn with 800 × 450 pixels, and the browser scales that picture up to the screen's 1600 × 900. Its edges look
    softer than the rest of your page.
  </p>
  <h3>One context for each canvas</h3>
  <p>
    <code>createScene</code> calls <code>canvas.getContext("webgl", {'{ alpha: false }'})</code>. A canvas keeps the
    context of its first <code>getContext</code> call, with the options of that call. So give moveby a canvas that
    no other code took a context from: after a <code>"2d"</code> context, <code>createScene</code> throws
    <code>WEBGL_UNSUPPORTED</code>. If your code asks for the WebGL context first, pass <code>alpha: false</code> too,
    or the page behind the canvas can show through the scene.
  </p>
  <h3>A scene has no dispose method</h3>
  <p>
    A scene has <code>draw()</code>, <code>reset()</code> and <code>ready</code>. No method frees what it made on the
    GPU. A second <code>createScene</code> on the same canvas uses the same context and makes new GPU programs and
    buffers, and moveby does not delete the old ones. In an app that mounts and unmounts a component, keep this in mind.
  </p>

  <h2 id="exports"><a class="anchor" href="#exports">Exports</a></h2>
  <p>This version has {data.entries.length} exports.</p>
  {#each data.entries as entry (entry.name)}
    <section id="api-{entry.name}" data-export={entry.name}>
      <h3><a class="anchor" href="#api-{entry.name}"><code>{entry.name}</code></a></h3>
      <p data-sentence>
        {#each parts(entry.sentence) as part, at}{#if at % 2}<code>{part}</code>{:else}{part}{/if}{/each}
      </p>
      <Code name="index.d.ts" code={entry.signature} language="ts" />
      {#if entry.usedIn}
        <p><a href={entry.usedIn}>A sample that uses <code>{entry.name}</code></a></p>
      {/if}
    </section>
  {/each}
</article>
