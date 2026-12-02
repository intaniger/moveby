<script lang="ts">
  import Sample from '$lib/Sample.svelte';
  import Output from '$lib/Output.svelte';
  import Callout from '$lib/Callout.svelte';
</script>

<svelte:head><title>Scenes in moveby-lang · moveby</title></svelte:head>

<article>
  <div class="eyebrow">Learn moveby</div>
  <h1>Scenes in moveby-lang</h1>
  <p class="intro">
    A scene is a program in <strong>moveby-lang</strong>, a small language over numbers. This page covers the part of the
    language that a scene needs: its inputs, its camera, its objects, and <code>WHEN</code>. The program has no clock, no
    state and no loop of its own. It maps the numbers your page gives to the numbers the engine draws.
  </p>

  <h2 id="inputs"><a class="anchor" href="#inputs">Inputs: dynamic and using</a></h2>
  <p>
    <code>{'dynamic { … }'}</code> names the numbers your page gives <em class="term">every frame</em>.
    <code>{'using { … }'}</code> names the numbers it gives <em class="term">once</em>, when the scene loads. A name can
    sit in a group, and a group is a dotted path: <code>lamp.start</code>.
  </p>
  <Sample path="language/inputs/scene.moveby" name="scene.moveby" />
  <ul>
    <li><code>position</code> is a fixed name. Every scene declares it, because the camera needs it.</li>
    <li>
      The build writes the <code>dynamic</code> names into <code>track.d.ts</code> as a type, so TypeScript checks every
      <code>scene.draw</code> call. A <code>using</code> name that is not an asset becomes a key of the
      <code>using</code> option of <code>loadTrack</code>.
    </li>
    <li>
      <code>moveby.asset.&lt;name&gt;</code> is the group of looks. Your page gives each one with
      <code>asset(name, …)</code>: a cell of the sprite atlas, and a size in metres.
    </li>
  </ul>

  <h2 id="out-field"><a class="anchor" href="#out-field">The camera: out field</a></h2>
  <p>
    An <code>out field</code> is a number the scene gives to the engine. A scene has two: <code>camera_x</code>, how far to
    the side of the route the camera stands (positive is right), and <code>camera_y</code>, how high above the road.
    The camera stands <code>position</code> metres along the route and faces along it.
  </p>
  <p>Any other <code>out field</code> is an error. A helper value is a <code>let</code>.</p>
  <Output folder="failing/other-out-field" command="npx moveby build scene.moveby road.json" />

  <h2 id="objects"><a class="anchor" href="#objects">Objects: image and text</a></h2>
  <p>
    An <code>object</code> is one thing that stands in the world. Its <em class="term">kind</em> is a call:
    <code>image(moveby.asset.tree)</code> places a look from your sprite atlas, and <code>text("MOVEBY")</code> writes a
    sign. The properties are one block of <code>name = value</code> pairs. Each is an expression of the inputs, so any
    of them can move.
  </p>
  <Sample path="language/objects/scene.moveby" name="scene.moveby" />
  <ul>
    <li>Objects use world space, in metres: +x is right, +y is up and +z is forward. The route starts at the origin and faces +z.</li>
    <li>An object lists every property of its kind. If you leave one out, or add one, the build stops and names it.</li>
    <li><code>yaw</code> is positive clockwise, like <code>turn</code> in the road file.</li>
    <li>A <code>scale</code> or a <code>height</code> of 0 hides the object. A value below 0, or outside a property's range, stops the frame with <code>SCENE_VALUE</code>.</li>
  </ul>
  <Callout kind="pitfall" label="Pitfall">
    <p>
      Numbers have no units. Write <code>20</code>, not <code>20m</code>: the language reads <code>20m</code> as 20 times
      a value named <code>m</code>, and the build stops.
    </p>
    <Output folder="failing/unit-suffix" command="npx moveby build scene.moveby road.json" />
  </Callout>

  <h2 id="when"><a class="anchor" href="#when">Conditions: WHEN</a></h2>
  <p>
    <code>{'WHEN condition { … }'}</code> assigns a property while the condition holds. When it stops holding, the
    property goes back to the value of its object. Inside the block, <code>delta time</code> is the time since the
    condition became true. That is the one thing a scene remembers.
  </p>
  <Sample path="language/when/scene.moveby" name="scene.moveby" />
  <p>
    <code>interpolate delta time: 0..2 -&gt; 0..90 [gentle]</code> maps the first 2 seconds after the trigger to 0°…90°,
    with an easing. <code>scene.reset()</code> forgets every trigger, for a replay from the start.
  </p>

  <p class="footer-next">
    This page covers what a scene needs. Every scene above is a file that the site's tests build with
    <code>moveby build</code>.
  </p>
</article>
