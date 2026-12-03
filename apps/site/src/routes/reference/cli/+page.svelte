<script lang="ts">
  import Sample from '$lib/Sample.svelte';
  import Output from '$lib/Output.svelte';
  import Code from '$lib/Code.svelte';
  import { sampleText } from '$lib/samples';
</script>

<article>
  <div class="eyebrow">Reference</div>
  <h1>The moveby command</h1>
  <p class="intro">
    The package has one command, <code>moveby build</code>. It turns a scene, a road and an atlas file into a track. It
    runs in Node 22 or later, and it needs nothing else at run time: the scene compiler is bundled into it.
  </p>

  <h2 id="usage"><a class="anchor" href="#usage">Usage</a></h2>
  <Code name="Terminal" code={`$ npx moveby build\n${sampleText('cli/usage.txt')}`} language="sh" />
  <ul>
    <li><code>scene.moveby</code> is the scene, a program in moveby-lang.</li>
    <li><code>road.json</code> is the road. <a href="/reference/road-file/">Its keys</a> are in the reference.</li>
    <li><code>atlas.json</code> is the image description. It is optional: a page with no image, no field and no sign needs none. <a href="/reference/atlas-file/">Its keys</a> are in the reference.</li>
    <li><code>--out &lt;dir&gt;</code> writes the three outputs into a folder. Without it they sit beside the scene.</li>
    <li><code>--watch</code> builds again after each burst of saves, and never for its own writes.</li>
  </ul>

  <h2 id="outputs"><a class="anchor" href="#outputs">What it writes</a></h2>
  <ul>
    <li><code>track.bin</code> holds the road, the atlas grids and the font, as bytes.</li>
    <li><code>scene.wasm</code> holds the compiled scene. Your page calls it once in every frame.</li>
    <li><code>track.d.ts</code> holds the scene's inputs as a TypeScript type. This is the one for the Quick Start scene:</li>
  </ul>
  <Sample path="quick-start/track.d.ts" name="track.d.ts" />
  <p>
    A build writes each file whole or not at all. A build that fails leaves the earlier outputs as they were.
  </p>

  <h2 id="diagnostics"><a class="anchor" href="#diagnostics">Diagnostics</a></h2>
  <p>
    A fault is one line: the file, then a code, then a reading of the fault. A fault in a JSON file names the path
    inside it. A fault in a scene can name a line. A line with the time and the count of faults closes the output.
  </p>
  <Output folder="failing/unit-suffix" command="npx moveby build scene.moveby road.json" />
  <Output folder="failing/gps-partial-height" command="npx moveby build scene.moveby road.json" />
  <Output folder="failing/other-out-field" command="npx moveby build scene.moveby road.json" />

  <h2 id="exit"><a class="anchor" href="#exit">Exit status</a></h2>
  <div class="table-wrap">
    <table>
      <thead><tr><th>Status</th><th>Means</th></tr></thead>
      <tbody>
        <tr><td><code>0</code></td><td>the three files are written</td></tr>
        <tr><td><code>1</code></td><td>the build found at least one fault in a file, and wrote nothing</td></tr>
        <tr><td><code>2</code></td><td>the command line is wrong, or a file cannot be read</td></tr>
      </tbody>
    </table>
  </div>
  <p>
    The runtime has its own codes. <a href="/reference/errors/">The error page</a> lists every one of them.
  </p>

  <h2 id="troubleshooting"><a class="anchor" href="#troubleshooting">Troubleshooting</a></h2>
  <h3>SCENE_INTERNAL: Object.groupBy is not a function</h3>
  <p>With an old Node, here 18.17.1, a build of a good scene prints this:</p>
  <Code name="Terminal" code={`$ npx moveby build scene.moveby road.json\n${sampleText('cli/node18.txt')}`} language="sh" />
  <p>
    The fault is not in your scene. The compiler uses <code>Object.groupBy</code>, which that Node does not have. The
    command still exits with status 1, the status of a fault in a file. Run <code>node --version</code>, and use Node 22
    or later.
  </p>
</article>
