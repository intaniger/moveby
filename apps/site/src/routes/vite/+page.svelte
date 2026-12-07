<script lang="ts">
  import Callout from '$lib/Callout.svelte';
  import Sample from '$lib/Sample.svelte';
</script>

<article>
  <div class="eyebrow">Get started</div>
  <h1>moveby in a Vite app</h1>
  <p class="intro">
    Where your scene and the build's outputs go in an app with Vite and plain TypeScript, and what changes when you work
    with a dev server.
  </p>

  <h2 id="files"><a class="anchor" href="#files">Where the files go</a></h2>
  <p>
    Keep the scene's sources in your source tree. Run <code>moveby build</code> with no <code>--out</code>, and it writes
    its three outputs beside the scene:
  </p>
  <Sample path="app/layout.txt" name="Your app" language="sh" />
  <ul>
    <li><code>track.d.ts</code> sits where your code imports its type.</li>
    <li><code>track.bin</code> and <code>scene.wasm</code> are files that the browser fetches, so Vite must serve them.</li>
  </ul>
  <p>The outputs are made again by each build, so you can leave them out of version control:</p>
  <Sample path="app/gitignore.txt" name=".gitignore" language="sh" />
  <p>
    Then build the scene before Vite starts and before it builds. With npm, a <code>pre</code> script does that. Merge
    these lines with the scripts that your app has:
  </p>
  <Sample path="app/package-scripts.json" name="package.json" />
  <p>
    To keep what you write apart from what the build writes, add <code>--out &lt;dir&gt;</code> to the
    <code>scene</code> script, and import the three outputs from that folder.
  </p>

  <h2 id="urls"><a class="anchor" href="#urls">Getting the two URLs</a></h2>
  <p>
    <code>loadTrack</code> takes bytes, so your code fetches the two files. Import each one with <code>?url</code>, and
    Vite gives you its address in development and in a production build:
  </p>
  <Sample path="app/src/main.ts" name="src/main.ts" />
  <p>TypeScript needs Vite's types to accept those imports:</p>
  <Sample path="app/src/vite-env.d.ts" name="src/vite-env.d.ts" />
  <p>
    In a production build, Vite puts a file smaller than 4 KiB inside the JavaScript as a <code>data:</code> URL, and a
    small track is that small. The code does not change: <code>fetch</code> reads a <code>data:</code> URL too.
  </p>

  <h2 id="browser"><a class="anchor" href="#browser">Run it in the browser only</a></h2>
  <p>
    moveby draws with WebGL on a canvas, and a server has neither. If your framework renders pages on a server, call
    <code>loadTrack</code> and <code>createScene</code> only in code that runs in the browser, such as the hook that a
    component runs after it is on the page.
  </p>

  <h2 id="layers"><a class="anchor" href="#layers">The layer list must match the track</a></h2>
  <p>
    The list that you give <code>createScene</code> must fit what the track holds. The road file of this page's sample holds only a
    route, and its scene has no objects, so <code>road()</code> alone is enough. A wrong list does not fail the build or
    the type check. It fails when the page runs:
  </p>
  <ul>
    <li>
      <code>LAYER_UNLISTED</code>: the track holds lanes, fields, sprites, signs or light, and the list does not have their
      layer.
    </li>
    <li><code>LAYER_MISSING</code>: the list has <code>field()</code>, <code>scenery()</code>, <code>text()</code> or <code>lighting()</code>, and the track holds nothing for it.</li>
  </ul>
  <p>The message names the layer. <code>track.d.ts</code> does not hold the list of layers.</p>
  <Callout kind="pitfall" label="Pitfall">
    <p>
      So a change to a scene or a road can break a page that type-checks. When you add the first sign to a scene, add
      <code>text()</code> to the list in the same change.
    </p>
  </Callout>

  <h2 id="watch"><a class="anchor" href="#watch">Working with the dev server</a></h2>
  <p>Run the scene build with <code>--watch</code> beside Vite's dev server:</p>
  <Sample path="app/watch.txt" name="Two terminals" language="sh" />
  <p>
    When you save a source of the scene, <code>moveby build</code> writes the outputs again. Vite sees that
    <code>track.bin</code> and <code>scene.wasm</code> changed, and reloads the page. A build that fails leaves the
    earlier outputs, so the page keeps drawing the last good track while you read the error in the first terminal.
  </p>

  <p class="footer-next">
    The code blocks on this page are files. The site's tests build the scene and type-check the TypeScript against the
    package's declarations.
  </p>
</article>
