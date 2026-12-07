<script lang="ts">
  import Sample from '$lib/Sample.svelte';
  import Output from '$lib/Output.svelte';
  import Callout from '$lib/Callout.svelte';
</script>

<article>
  <div class="eyebrow">Learn moveby</div>
  <h1>Scenes in moveby-lang</h1>
  <p class="intro">
    A scene is a program in <strong>moveby-lang</strong>, a small language over numbers. Your page gives numbers to the
    program. The program gives numbers to the engine, and the engine draws them. The program has no clock, no loop, no
    list and no recursion.
  </p>

  <h2 id="life-cycle"><a class="anchor" href="#life-cycle">From files to frames</a></h2>
  <p>You build the scene one time. Your page loads it one time. Then your page draws it again for each frame.</p>
  <div
    class="diagram"
    role="img"
    aria-label="Sequence diagram. At build time, moveby build gives your page three files: track.bin, scene.wasm and track.d.ts. At load, your page calls loadTrack and createScene one time. For each frame, your page calls scene.draw, the scene module calculates the numbers, and the engine draws them."
  >
    <svg viewBox="0 0 740 430" aria-hidden="true" focusable="false">
      <defs>
        <marker
          id="ar-life"
          class="dg-head"
          viewBox="0 0 10 10"
          refX="9"
          refY="5"
          markerWidth="8"
          markerHeight="8"
          orient="auto"><path d="M0 0 L10 5 L0 10 z" /></marker
        >
      </defs>
      <rect class="dg-box" x="20" y="10" width="160" height="38" rx="8" />
      <text class="dg-title dg-mid" x="100" y="34">moveby build</text>
      <rect class="dg-accent" x="260" y="10" width="160" height="38" rx="8" />
      <text class="dg-title dg-mid" x="340" y="34">your page</text>
      <rect class="dg-box" x="570" y="10" width="160" height="38" rx="8" />
      <text class="dg-title dg-mid" x="650" y="34">moveby library</text>
      <path class="dg-line" d="M100 48 V420" stroke-dasharray="4 5" />
      <path class="dg-line" d="M340 48 V420" stroke-dasharray="4 5" />
      <path class="dg-line" d="M650 48 V420" stroke-dasharray="4 5" />

      <text class="dg-note" x="10" y="76">at build</text>
      <text class="dg-mono dg-mid" x="220" y="94">track.bin, scene.wasm</text>
      <text class="dg-mono dg-mid" x="220" y="111">track.d.ts</text>
      <path class="dg-line" d="M100 120 H338" marker-end="url(#ar-life)" />

      <text class="dg-note" x="350" y="146">at load, one time</text>
      <text class="dg-mono dg-mid" x="495" y="174">loadTrack(…, &#123; assets, using &#125;)</text>
      <path class="dg-line" d="M340 182 H648" marker-end="url(#ar-life)" />
      <text class="dg-mono dg-mid" x="495" y="215">createScene(canvas, track, layers)</text>
      <path class="dg-line" d="M340 223 H648" marker-end="url(#ar-life)" />

      <rect class="dg-line" x="260" y="248" width="470" height="160" rx="8" />
      <text class="dg-note" x="274" y="270">for each frame</text>
      <text class="dg-mono dg-mid" x="495" y="300">scene.draw(&#123; position, … &#125;)</text>
      <path class="dg-line" d="M340 308 H648" marker-end="url(#ar-life)" />
      <text class="dg-note" x="500" y="345">1. the scene calculates</text>
      <text class="dg-note" x="500" y="363">2. the engine draws</text>
      <path class="dg-line" d="M650 330 H700 V382 H652" marker-end="url(#ar-life)" />
    </svg>
  </div>

  <h2 id="at-a-glance"><a class="anchor" href="#at-a-glance">The language at a glance</a></h2>
  <div class="table-wrap">
    <table>
      <thead>
        <tr><th>You write</th><th>It means</th></tr>
      </thead>
      <tbody>
        <tr><td><code>{'dynamic { … }'}</code></td><td>Numbers that your page gives for each frame.</td></tr>
        <tr><td><code>{'using { … }'}</code></td><td>Numbers that your page gives one time, at load.</td></tr>
        <tr><td><code>out field</code></td><td>A number for the camera.</td></tr>
        <tr><td><code>object</code></td><td>One thing in the world: an image or a sign.</td></tr>
        <tr><td><code>let</code></td><td>A named value or a function.</td></tr>
        <tr><td><code>if … then … else</code></td><td>A choice that gives a value.</td></tr>
        <tr><td><code>interpolate</code></td><td>A change from one range of numbers to another.</td></tr>
        <tr><td><code>WHEN</code></td><td>A change that applies while a condition is true.</td></tr>
        <tr><td><code>delta</code></td><td>The change of an input since the condition of its <code>WHEN</code> became true.</td></tr>
        <tr><td><code>move</code>, <code>import</code></td><td>Parts of the scene in other files.</td></tr>
      </tbody>
    </table>
  </div>

  <h2 id="inputs"><a class="anchor" href="#inputs">Inputs: dynamic and using</a></h2>
  <p>
    <code>{'dynamic { … }'}</code> names the numbers that your page gives <em class="term">for each frame</em>.
    <code>{'using { … }'}</code> names the numbers that it gives <em class="term">one time</em>, when the scene loads. You
    can put names in a group. Then you read a name with a dot: <code>lamp.start</code>.
  </p>
  <Sample path="language/inputs/scene.moveby" name="scene.moveby" />
  <ul>
    <li>Each scene must declare <code>position</code>, because the camera needs it.</li>
    <li>
      The build writes the <code>dynamic</code> names into <code>track.d.ts</code> as a type. TypeScript then checks each
      <code>scene.draw</code> call.
    </li>
    <li>
      <code>moveby.asset.&lt;name&gt;</code> is one look. Your page gives it with <code>asset(name, …)</code>: a cell of
      the sprite atlas and a size in metres. Each other <code>using</code> name is a key of the <code>using</code> option
      of <code>loadTrack</code>.
    </li>
  </ul>

  <h2 id="out-field"><a class="anchor" href="#out-field">The camera and the light: out field</a></h2>
  <p>
    An <code>out field</code> is a number that the scene gives to the engine. The camera has two.
    <code>camera_x</code> is the distance of the camera to the side of the route (positive is right).
    <code>camera_y</code> is its height above the road. The camera stands <code>position</code> metres along the route and
    faces along it.
  </p>
  <p>
    Light has six: <code>ambient_r</code>, <code>ambient_g</code> and <code>ambient_b</code> for the colour that a pixel
    keeps in the dark, and <code>sky_r</code>, <code>sky_g</code> and <code>sky_b</code> for the sky.
    <a href="/lighting/">Lighting a scene</a> shows them.
  </p>
  <p>Each other <code>out field</code> is an error. For a helper value, use <code>let</code>.</p>
  <Output folder="failing/other-out-field" command="npx moveby build scene.moveby road.json" />

  <h2 id="objects"><a class="anchor" href="#objects">Objects: image and text</a></h2>
  <p>
    An <code>object</code> is one thing in the world. Its <em class="term">kind</em> tells what it is:
    <code>image(moveby.asset.tree)</code> shows a look from your sprite atlas, and <code>text("MOVEBY")</code> writes a
    sign. Each property is an expression, so each property can move.
  </p>
  <Sample path="language/objects/scene.moveby" name="scene.moveby" />
  <ul>
    <li>Objects use metres: +x is right, +y is up and +z is forward. The route starts at the origin and faces +z.</li>
    <li>An object must list each property of its kind. If one is missing or extra, the build stops and names it.</li>
    <li><code>yaw</code>, <code>pitch</code> and <code>roll</code> are radians (<code>tau</code> is one full turn), and <code>yaw</code> is positive clockwise, as <code>turn</code> is in the road file. <code>turn</code> is in degrees.</li>
    <li>
      A <code>scale</code> or a <code>height</code> of 0 hides the object. A value below 0, or outside the range of a
      property, stops the frame with <code>SCENE_VALUE</code>.
    </li>
  </ul>
  <Callout kind="pitfall" label="Pitfall">
    <p>
      Numbers have no units. Write <code>20</code>, not <code>20m</code>. The language reads <code>20m</code> as 20 times
      a value with the name <code>m</code>, and the build stops.
    </p>
    <Output folder="failing/unit-suffix" command="npx moveby build scene.moveby road.json" />
  </Callout>

  <h2 id="expressions"><a class="anchor" href="#expressions">Calculate values</a></h2>
  <p>Each value in a scene is an expression. The inputs change, so the results change.</p>
  <Sample path="language/expressions/scene.moveby" name="scene.moveby" />
  <ul>
    <li>
      Operators are <code>+ - * / % ^</code>. The comparisons <code>&lt; &gt; &lt;= &gt;= ==</code> give 1 or 0.
      <code>pi</code> and <code>tau</code> are constants.
    </li>
    <li>
      The built-in functions are <code>abs</code>, <code>sign</code>, <code>sqrt</code>, <code>sin</code>,
      <code>cos</code>, <code>exp</code>, <code>min</code>, <code>max</code>, <code>clamp</code>, <code>step</code>,
      <code>mix</code> and <code>select</code>.
    </li>
    <li>
      <code>step(edge, x)</code> gives 0 if <code>x &lt; edge</code>, else 1. <code>select(edge, x, a, b)</code> gives
      <code>a</code> if <code>x &lt; edge</code>, else <code>b</code>. <code>mix(a, b, t)</code> goes from <code>a</code>
      to <code>b</code> and does not limit <code>t</code>.
    </li>
    <li>
      <code>interpolate</code> accepts a curve at its end: <code>[linear]</code>, <code>[gentle]</code>,
      <code>[wobbly]</code>, <code>[stiff]</code> or <code>[noWobble]</code>. A spring curve can go past the end value inside
      the range.
    </li>
    <li>A value can read a value that a later line declares. A value cannot read itself, directly or through others.</li>
    <li>You can call a function, but you cannot pass it as a value.</li>
  </ul>

  <h2 id="when"><a class="anchor" href="#when">Conditions: WHEN</a></h2>
  <p>
    <code>{'WHEN condition { … }'}</code> sets a property while the condition is true. When the condition becomes false,
    the property gets the value of its object again. In the block, <code>delta time</code> is the change of
    <code>time</code> since the condition became true. The scene stores the value of <code>time</code> from that
    moment. This stored value is the one thing that a scene remembers.
  </p>
  <Sample path="language/when/scene.moveby" name="scene.moveby" />
  <p>
    The second block of this scene has the condition <code>position &gt; 40</code>. The last column of this table is the
    value of <code>delta time</code>:
  </p>
  <div class="table-wrap">
    <table>
      <thead>
        <tr><th>position</th><th>time</th><th>Condition</th><th>Change in time</th></tr>
      </thead>
      <tbody>
        <tr><td>30</td><td>1</td><td>false</td><td>not used</td></tr>
        <tr><td>41</td><td>2</td><td>becomes true: the stored value is 2</td><td>0</td></tr>
        <tr><td>50</td><td>3.5</td><td>true</td><td>1.5</td></tr>
        <tr><td>35</td><td>4</td><td>becomes false: the scene drops the stored value</td><td>not used</td></tr>
        <tr><td>45</td><td>6</td><td>becomes true again: the stored value is 6</td><td>0</td></tr>
        <tr><td>60</td><td>7</td><td>true</td><td>1</td></tr>
      </tbody>
    </table>
  </div>
  <ul>
    <li><code>delta</code> works only in the values of a <code>WHEN</code> block, and only on a <code>dynamic</code> input.</li>
    <li>If two blocks set the same property and both are true, the later block wins.</li>
    <li><code>scene.reset()</code> drops each stored value, for a replay from the start.</li>
  </ul>

  <h2 id="files"><a class="anchor" href="#files">More than one file</a></h2>
  <p>
    <code>move</code> adds the objects of another file to your scene. This scene uses one file two times. The names get a
    prefix: <code>first.board</code> and <code>second.board</code>.
  </p>
  <Sample path="language/files/scene.moveby" name="scene.moveby" />
  <Sample path="language/files/tree.moveby" name="tree.moveby" />
  <ul>
    <li>A <code>dynamic</code> input of the other file reads the input of the same name in the first file.</li>
    <li><code>with</code> gives the <code>using</code> values. It cannot read a <code>dynamic</code> input.</li>
    <li>A <code>WHEN</code> can change only the values of its own file.</li>
    <li>
      <code>{'import { ramp } from "./lib.moveby"'}</code> brings functions only. Such a function cannot read an input or
      an output.
    </li>
    <li>Two files cannot name each other, directly or through other files.</li>
  </ul>

  <h2 id="surprises"><a class="anchor" href="#surprises">Rules that can surprise you</a></h2>
  <div class="table-wrap">
    <table>
      <thead>
        <tr><th>You write</th><th>You get</th><th>Why</th></tr>
      </thead>
      <tbody>
        <tr><td><code>-position^2</code>, position 3</td><td>9</td><td>The minus applies before <code>^</code>.</td></tr>
        <tr>
          <td><code>2position^2</code>, position 3</td><td>36</td>
          <td><code>2position</code> is calculated before <code>^</code>.</td>
        </tr>
        <tr><td><code>-1 % 3</code></td><td>2</td><td>With a positive divisor, the remainder is not negative.</td></tr>
        <tr>
          <td><code>interpolate time: 0..1 -&gt; 0..1 + 5</code>, time 0.5</td><td>3</td>
          <td><code>+ 5</code> is part of the end value. Parentheses around <code>interpolate</code> give 5.5.</td>
        </tr>
        <tr>
          <td><code>if 0 / 0 then 1 else 0</code></td><td>1</td>
          <td>Only 0 and -0 are false. <code>0 / 0</code> is not a number, and it is true.</td>
        </tr>
        <tr><td><code>1e5</code></td><td>The build stops</td><td>There is no exponent form.</td></tr>
        <tr>
          <td><code>!=</code>, <code>&amp;&amp;</code>, <code>1 &lt; x &lt; 5</code></td><td>The build stops</td>
          <td>These forms do not exist.</td>
        </tr>
      </tbody>
    </table>
  </div>

  <p class="footer-next">
    This page covers what a scene needs. The site's tests build each scene file on this page with
    <code>moveby build</code>.
  </p>
</article>
