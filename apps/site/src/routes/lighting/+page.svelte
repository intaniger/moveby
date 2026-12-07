<script lang="ts">
  import Callout from '$lib/Callout.svelte';
  import Playground from '$lib/Playground.svelte';
  import Sample from '$lib/Sample.svelte';
  import { AMBIENT, LAMP, ROAD, SIDES, WINDOWS, lightAt, reachSquared, roadAt } from '$lib/lighting';

  // The chart of the worked example: reach² along the ground, from the foot of the lamp to its radius. Each number
  // comes from `lighting.ts`, the file that the test of this page reads too.
  const PLOT = { left: 70, right: 690, top: 34, bottom: 204 };
  const across = (side: number) => PLOT.left + (side / LAMP.radius) * (PLOT.right - PLOT.left);
  const up = (value: number) => PLOT.bottom - value * (PLOT.bottom - PLOT.top);
  const curve = Array.from({ length: 53 }, (_, step) => {
    const side = (step / 52) * Math.sqrt(LAMP.radius ** 2 - LAMP.height ** 2);
    return `${across(side).toFixed(1)},${up(reachSquared(side)).toFixed(1)}`;
  }).join(' ');
  const distance = (side: number) => Math.sqrt(LAMP.height ** 2 + side ** 2);
  const chartLabel = `A chart of the part of a lamp that reaches the ground, from the foot of the lamp to its radius. ${SIDES.map(
    (side) => `At ${side} metres the value is ${reachSquared(side).toFixed(2)}.`
  ).join(' ')}`;
</script>

<article>
  <div class="eyebrow">Learn moveby</div>
  <h1>Lighting a scene</h1>
  <p class="intro">
    A scene without light draws every pixel at its full colour. Light changes that. It gives a scene a dusk, a street
    lamp, a searchlight, a halo. This page adds each part to one scene, in turn, and draws the result live.
  </p>

  <h2 id="finished"><a class="anchor" href="#finished">The finished scene</a></h2>
  <p>
    The canvas draws <code>night-ride</code>, the scene that this page builds. It is a straight road at night, with
    eight street lamps, a searchlight that turns, and a sign. The canvas runs by itself. Press Pause to stop the ride,
    and drag the <code>position</code> slider to look around.
  </p>
  <Playground variant="night-ride" autoplay />
  <ul>
    <li><code>dusk</code>: 0 is day, 1 is night. It sets the ambient colour (<a href="#ambient">Step 1</a>).</li>
    <li><code>lamps</code>: the reach of each street lamp. At 0 a lamp lights nothing (<a href="#lamps">Step 2</a>).</li>
    <li><code>beam</code>: 1 switches the searchlight on, and 0 switches it off (<a href="#beams">Step 3</a>).</li>
    <li><code>halo</code>: the size of each halo. At 0 no halo shows (<a href="#halos">Step 4</a>).</li>
    <li>
      <code>lighting()</code> in the layer list: clear it, and the library refuses the list. The scene writes light, so
      the list must hold <code>lighting()</code> (<a href="#layer">Step 5</a>).
    </li>
  </ul>

  <h2 id="pixel"><a class="anchor" href="#pixel">How a pixel gets its colour</a></h2>
  <p>
    Light adds no object to the scene. It changes the colour of what the scene already draws. For each pixel of the
    road, the ground, an image or a sign, the shader multiplies the colour of the surface by the light at that pixel.
    The GPU stops the result at 1.
  </p>
  <div class="table-wrap">
    <table>
      <thead><tr><th>Term</th><th>What it is</th></tr></thead>
      <tbody>
        <tr>
          <td><code>pixel</code></td>
          <td>the surface colour times <code>light</code>, for each of red, green and blue</td>
        </tr>
        <tr>
          <td><code>light</code></td>
          <td>the ambient colour, plus the part of each light that reaches the pixel</td>
        </tr>
        <tr>
          <td>the part of a lamp</td>
          <td>the colour of the lamp times <code>reach²</code>, where <code>reach = 1 − (distance / radius)²</code></td>
        </tr>
      </tbody>
    </table>
  </div>
  <p>
    The part of a lamp is strongest near the lamp. It falls to 0 at the lamp's <code>radius</code>, and it has no hard
    edge there. Here is one lamp: white, {LAMP.height} m over the road, with a radius of {LAMP.radius} m. The ambient
    colour is {AMBIENT}, and the road is a grey of {ROAD}.
  </p>
  <div
    class="diagram"
    role="img"
    aria-label={chartLabel}
  >
    <svg viewBox="0 0 740 262" aria-hidden="true" focusable="false">
      <text class="dg-title" x="70" y="18">reach² along the ground</text>
      <line class="dg-line" x1={PLOT.left} y1={PLOT.bottom} x2={PLOT.right} y2={PLOT.bottom} />
      <line class="dg-line" x1={PLOT.left} y1={PLOT.top} x2={PLOT.left} y2={PLOT.bottom} />
      <text class="dg-note" x={PLOT.left - 10} y={PLOT.top + 4} text-anchor="end">1</text>
      <text class="dg-note" x={PLOT.left - 10} y={PLOT.bottom + 4} text-anchor="end">0</text>
      <polyline class="curve" points={curve} />
      {#each SIDES as side (side)}
        <line class="drop" x1={across(side)} y1={up(reachSquared(side))} x2={across(side)} y2={PLOT.bottom} />
        <circle class="dg-rider" cx={across(side)} cy={up(reachSquared(side))} r="5" />
        <text class="dg-mono dg-mid" x={across(side)} y={up(reachSquared(side)) - 12}>
          {reachSquared(side).toFixed(2)}
        </text>
        <text class="dg-note dg-mid" x={across(side)} y={PLOT.bottom + 20}>{side} m</text>
      {/each}
      <text class="dg-note dg-mid" x={(PLOT.left + PLOT.right) / 2} y="254">
        metres from the foot of the lamp, along the ground
      </text>
    </svg>
  </div>
  <p>The same four points, with the colour of the road at each:</p>
  <div class="table-wrap">
    <table>
      <thead>
        <tr>
          <th>Ground point</th>
          <th>Distance to the lamp</th>
          <th><code>reach²</code></th>
          <th><code>light</code></th>
          <th>Road</th>
        </tr>
      </thead>
      <tbody>
        {#each SIDES as side (side)}
          <tr>
            <td>{side === 0 ? 'under the lamp' : `${side} m to the side`}</td>
            <td>{distance(side).toFixed(1)} m</td>
            <td>{reachSquared(side).toFixed(3)}</td>
            <td>{AMBIENT} + {reachSquared(side).toFixed(3)} = {lightAt(side).toFixed(3)}</td>
            <td>{ROAD} × {lightAt(side).toFixed(3)} = {roadAt(side).toFixed(3)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  <p>
    At 12 m the lamp is {distance(12)} m away, exactly its radius. It lights that point by 0, and the road keeps only
    the ambient colour. Two lamps add: a pixel between two lamps takes the part of each, so the pools blend where they
    meet.
  </p>
  <p>
    The shader does this sum for each pixel, not for each corner of a shape. A straight road is one long shape with
    four corners, and a lamp in its middle has no corner near it. Light at the corners would miss the lamp.
  </p>

  <h2 id="ambient"><a class="anchor" href="#ambient">Step 1: the ambient colour</a></h2>
  <p>
    The ambient colour is what a pixel keeps where no light reaches it. It is the first term of <code>light</code>. The
    scene writes it with three <code>out field</code> lines, next to <code>camera_y</code>:
  </p>
  <Sample path="lighting/night-ride/scene.moveby" lines={WINDOWS.ambient} />
  <ul>
    <li>
      <code>ambient_r</code>, <code>ambient_g</code> and <code>ambient_b</code> are each 0 to 1. A name that the scene
      leaves out is 1.
    </li>
    <li>
      The ambient colour multiplies the road, the ground, the images and the text. At <code>dusk = 1</code> the
      three numbers are 0.1, 0.12 and 0.3: a dark blue.
    </li>
    <li>
      The sky follows the ambient colour: its colour, its image and its clouds. So a dusk needs no sky field. To give
      the sky its own colour, write <code>sky_r</code>, <code>sky_g</code> and <code>sky_b</code>. Write 1, 1, 1 for a
      starry sky over a dark road.
    </li>
    <li>
      <code>backdrop({'{ ground }'})</code> is a plain colour, and the ambient colour dims it. A lamp lights the ground
      only when the list has <code>field()</code>, because only <code>field()</code> draws a surface for the lamp to
      light.
    </li>
  </ul>
  <p>
    A scene can have an ambient colour and no lamp. That is a dusk, and nothing more. The library reads eight
    <code>out field</code> names: <code>camera_x</code> and <code>camera_y</code>, and the six names of light. It
    refuses any other.
  </p>

  <h2 id="lamps"><a class="anchor" href="#lamps">Step 2: a lamp</a></h2>
  <p>
    A <em class="term">lamp</em> is an object of the kind <code>light()</code>. It shines in all directions, from one
    place.
  </p>
  <Sample path="lighting/night-ride/scene.moveby" lines={WINDOWS.lamp} />
  <div class="table-wrap">
    <table>
      <thead><tr><th>Property</th><th>Meaning</th></tr></thead>
      <tbody>
        <tr><td><code>x, y, z</code></td><td>the place, in world metres</td></tr>
        <tr><td><code>radius</code></td><td>how far the light reaches, in metres. <code>0</code> lights nothing</td></tr>
        <tr>
          <td><code>color_r, color_g, color_b</code></td>
          <td>the colour, each 0 to 1. A darker colour is a dimmer light</td>
        </tr>
        <tr><td><code>glow</code></td><td>the radius of the visible halo, in metres. <code>0</code> shows no halo</td></tr>
      </tbody>
    </table>
  </div>
  <ul>
    <li>
      Each property is an expression, so each property can move. <code>radius = 36 lamps</code> multiplies the radius by
      the slider. At <code>lamps = 0</code> the radius is 0, and the lamp lights nothing.
    </li>
    <li>
      A light has no brightness property. A darker colour is a dimmer light, and a flicker is the colour times a
      function of <code>time</code>. One light adds at most 1 to a colour channel.
    </li>
    <li>
      A light reaches every surface that the scene draws: the road, the ground, the images and the text. Look at the
      poles, the trees and the sign in the canvas. Each one is bright near a lamp and dark between two lamps.
    </li>
    <li>
      A light in the place of an image lights that image: the distance is near 0, so the part is strong. To make an
      object look like it glows, put a <code>light()</code> where its <code>image</code> is.
    </li>
  </ul>
  <Sample path="lighting/night-ride/scene.moveby" lines={WINDOWS.images} />
  <p>
    The poles and the trees are plain images. They have no light property. The lamps light them as they light the
    road.
  </p>

  <h2 id="beams"><a class="anchor" href="#beams">Step 3: a beam</a></h2>
  <p>
    A <em class="term">beam</em> is a lamp that shines in one direction, inside a cone. A light becomes a beam when it
    writes <code>yaw</code>, <code>pitch</code> and <code>cone</code>.
  </p>
  <Sample path="lighting/night-ride/scene.moveby" lines={WINDOWS.beam} />
  <div class="table-wrap">
    <table>
      <thead><tr><th>Property</th><th>Meaning</th></tr></thead>
      <tbody>
        <tr>
          <td><code>yaw</code></td>
          <td>
            where the beam aims, in radians. <code>yaw = 0</code> aims along +Z, and <code>yaw = π / 2</code> aims along
            +X
          </td>
        </tr>
        <tr><td><code>pitch</code></td><td>in radians. A positive <code>pitch</code> aims down</td></tr>
        <tr>
          <td><code>cone</code></td>
          <td>the angle from the aim to the edge of the beam, in radians, 0 to π</td>
        </tr>
      </tbody>
    </table>
  </div>
  <ul>
    <li>A light declares all of <code>yaw</code>, <code>pitch</code> and <code>cone</code>, or none of them.</li>
    <li>
      The beam is at full strength out to 0.8 of the cone, and it falls to 0 at the edge. With
      <code>cone = 0.35</code>, that is full strength out to 0.28 rad from the aim, and 0 at 0.35 rad.
    </li>
    <li>
      <code>yaw = time</code> turns the beam with the clock, once for each 2π seconds. At <code>time = 0</code> it aims
      along the road. At <code>time = π / 2</code> it aims along +X: across the road, to the right of the tower.
    </li>
    <li>
      The beam has the same <code>radius</code> and colour as a lamp, and the same falloff. The cone multiplies the
      part of the lamp by the square of the edge of the cone.
    </li>
  </ul>

  <h2 id="halos"><a class="anchor" href="#halos">Step 4: a halo</a></h2>
  <p>
    A <em class="term">halo</em> is the glow that you see around a lamp. It is a soft round spot that the lamp's
    <code>glow</code> sizes. The <code>glow</code> line is in the lamp's own block, in
    <a href="#lamps">Step 2</a>: <code>glow = 10 halo</code>.
  </p>
  <ul>
    <li>
      <code>radius</code> and <code>glow</code> are independent. A light with <code>radius = 0</code> and
      <code>glow = 2</code> is a halo that lights nothing. A light with <code>glow = 0</code> lights without a halo.
      The searchlight does that.
    </li>
    <li>
      The camera is wide, so a halo needs a large number. A halo of <code>glow</code> metres, at <em>d</em> metres from
      the camera, on a canvas <em>h</em> pixels high, has a radius of about <code>glow × 0.268 × h / (2 d)</code>
      pixels. On the canvas above (450 pixels high) a <code>glow</code> of 10 is 30 pixels at 20 m, and 6 pixels at
      100 m.
    </li>
    <li>
      A halo adds to the picture. The library draws every halo, between the scenery and the text, however many lights
      the scene holds.
    </li>
    <li>
      A hill hides a halo. An image does not, so a lamp behind a tree still shows its halo.
    </li>
  </ul>

  <h2 id="layer"><a class="anchor" href="#layer">Step 5: list lighting()</a></h2>
  <p>
    The scene file holds the light. The page turns it on: it puts <code>lighting()</code> in the layer list, as it puts
    <code>scenery()</code> for images.
  </p>
  <Sample path="lighting/night-ride/main.ts" name="main.ts" />
  <ul>
    <li>
      A scene that writes any light value needs <code>lighting()</code>. Without it, <code>createScene</code> throws
      <a href="/reference/errors/#LAYER_UNLISTED"><code>LAYER_UNLISTED</code></a>. A scene that writes no light value
      refuses it, with <a href="/reference/errors/#LAYER_MISSING"><code>LAYER_MISSING</code></a>.
    </li>
    <li>
      <code>lighting({'{ maxLights: 8 }'})</code> sets how many lights shade the pixels at once. A value that is not a
      whole number above 0 throws
      <a href="/reference/errors/#LIGHTING_MAX"><code>LIGHTING_MAX</code></a>.
    </li>
    <li>
      A scene with no <code>lighting()</code> runs the same shaders that it ran before light existed. A scene that
      does not use light pays nothing for it.
    </li>
  </ul>

  <h2 id="limits"><a class="anchor" href="#limits">Limits and costs</a></h2>
  <ul>
    <li>
      <strong>The nearest lights win.</strong> The nearest 8 lights in view shade the pixels, and the rest shade
      nothing. In <code>night-ride</code> the lamps stand 50 m apart, so only a few are in view at once. Each light costs
      GPU time at every pixel, so raise <code>maxLights</code> only when the scene needs it. A device with few shader
      uniforms holds fewer lights, and never fewer than 4.
    </li>
    <li>
      <strong>Every halo draws.</strong> A halo is a sprite, not a part of the shader loop. Forty lamps show forty
      halos, and the nearest 8 light the ground.
    </li>
    <li>
      <strong>There are no shadows.</strong> A lamp shines through a hill and through a sign.
    </li>
    <li>
      <strong>There is no surface angle.</strong> A lamp lights the front of a flat card, a tree or a sign, as it lights
      the road. So a lamp behind a sign lights the front of the sign.
    </li>
    <li>
      <strong>The sky takes no light.</strong> It takes its own colour: <code>sky_r</code>, <code>sky_g</code> and
      <code>sky_b</code>, or the ambient colour when the scene leaves them out.
    </li>
  </ul>
  <Callout kind="note" label="Not covered here">
    <p>
      A light has a place in world metres, <code>x</code>, <code>y</code> and <code>z</code>. It does not follow the
      camera or the bends of a road. A headlight that keeps its place on a curve needs road words for the light. They
      are not in the library yet.
    </p>
  </Callout>

  <h2 id="errors"><a class="anchor" href="#errors">Errors</a></h2>
  <p>Light adds four codes to the <a href="/reference/errors/">error codes</a> of <code>createScene</code>.</p>
  <div class="table-wrap">
    <table>
      <thead><tr><th>Code</th><th>When</th></tr></thead>
      <tbody>
        <tr>
          <td><a href="/reference/errors/#LAYER_UNLISTED"><code>LAYER_UNLISTED</code></a></td>
          <td>the scene writes a light value, and the list has no <code>lighting()</code></td>
        </tr>
        <tr>
          <td><a href="/reference/errors/#LAYER_MISSING"><code>LAYER_MISSING</code></a></td>
          <td>the list has <code>lighting()</code>, and the scene writes no light value</td>
        </tr>
        <tr>
          <td><a href="/reference/errors/#LIGHTING_MAX"><code>LIGHTING_MAX</code></a></td>
          <td><code>maxLights</code> is not a whole number above 0</td>
        </tr>
        <tr>
          <td><a href="/reference/errors/#LIGHTING_CAPACITY"><code>LIGHTING_CAPACITY</code></a></td>
          <td>the scene has more lights than one draw can index</td>
        </tr>
      </tbody>
    </table>
  </div>
  <p>
    The first two codes are the two halves of one rule: the list holds a layer if and only if the scene declares it. The
    same rule holds for the layers that a track has a section for, such as <code>scenery()</code>.
  </p>
</article>

<style>
  .curve {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2.5;
  }
  .drop {
    stroke: var(--rule);
    stroke-width: 1;
    stroke-dasharray: 3 4;
  }
</style>
