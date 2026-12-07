<script lang="ts">
  import Callout from "$lib/Callout.svelte";
  import Output from "$lib/Output.svelte";
  import Playground from "$lib/Playground.svelte";
  import Sample from "$lib/Sample.svelte";
  import Terminal from "$lib/Terminal.svelte";

  let { data } = $props();
  const engineSize = $derived(data.engineBytes.toLocaleString("en-US"));
</script>

<article>
  <div class="eyebrow">Get started</div>
  <h1>Quick Start</h1>

  <p class="intro">
    Welcome to the moveby documentation! This page gives you an introduction to
    80% of the moveby concepts that you will use on a daily basis.
  </p>

  <div
    class="diagram"
    role="img"
    aria-label="Three source files go into the build, which writes a track, a scene module and a type file. Your page loads the track and the scene module, and passes the dynamic inputs each frame."
  >
    <svg viewBox="0 0 770 390" aria-hidden="true" focusable="false">
      <defs>
        <marker
          id="ar-build"
          class="dg-head"
          viewBox="0 0 10 10"
          refX="9"
          refY="5"
          markerWidth="8"
          markerHeight="8"
          orient="auto"><path d="M0 0 L10 5 L0 10 z" /></marker
        >
      </defs>
      <rect class="dg-box" x="10" y="20" width="250" height="80" rx="8" />
      <text class="dg-title" x="24" y="43">road.json</text>
      <text class="dg-note" x="24" y="63">the ground: route, lanes, fields</text
      >

      <rect class="dg-box" x="10" y="115" width="250" height="80" rx="8" />
      <text class="dg-title" x="24" y="138">scene.moveby</text>
      <text class="dg-note" x="24" y="158"
        >a program: the camera, what stands</text
      >
      <text class="dg-note" x="24" y="175"
        >beside the road, what is written on it</text
      >

      <rect class="dg-box" x="10" y="210" width="250" height="80" rx="8" />
      <text class="dg-title" x="24" y="233">atlas.json</text>
      <text class="dg-note" x="24" y="253"
        >how the images are cut: the sprite</text
      >
      <text class="dg-note" x="24" y="270">grid, the field tiles, the font</text
      >

      <text class="dg-note" x="10" y="318">three files, side by side</text>
      <path
        class="dg-line"
        d="M260 60 C280 60 280 155 298 155"
        marker-end="url(#ar-build)"
      />
      <path class="dg-line" d="M260 155 H298" marker-end="url(#ar-build)" />
      <path
        class="dg-line"
        d="M260 250 C280 250 280 155 298 155"
        marker-end="url(#ar-build)"
      />
      <rect class="dg-accent" x="300" y="115" width="130" height="80" rx="8" />
      <text class="dg-title dg-mid" x="365" y="161">moveby build</text>
      <path
        class="dg-line"
        d="M430 155 C450 155 450 60 468 60"
        marker-end="url(#ar-build)"
      />
      <path class="dg-line" d="M430 155 H468" marker-end="url(#ar-build)" />
      <path
        class="dg-line"
        d="M430 155 C450 155 450 250 468 250"
        marker-end="url(#ar-build)"
      />
      <rect class="dg-box" x="470" y="20" width="260" height="80" rx="8" />
      <text class="dg-title" x="484" y="43">track.bin</text>
      <text class="dg-note" x="484" y="63">the road</text>

      <rect class="dg-box" x="470" y="115" width="260" height="80" rx="8" />
      <text class="dg-title" x="484" y="138">scene.wasm</text>
      <text class="dg-note" x="484" y="158">every value of one frame,</text>
      <text class="dg-note" x="484" y="175">in one call</text>

      <rect class="dg-box" x="470" y="210" width="260" height="80" rx="8" />
      <text class="dg-title" x="484" y="233">track.d.ts</text>
      <text class="dg-note" x="484" y="253">the dynamic inputs,</text>
      <text class="dg-note" x="484" y="270">as a TypeScript type</text>

      <path
        class="dg-line"
        d="M730 60 H752 V352 H732"
        marker-end="url(#ar-build)"
      />
      <path class="dg-line" d="M730 155 H752" />
      <text class="dg-note" x="300" y="318"
        >the page loads the track and the scene module</text
      >
      <rect class="dg-accent" x="300" y="330" width="430" height="44" rx="8" />
      <text class="dg-mono dg-mid" x="515" y="357"
        >your page: loadTrack → createScene → draw(inputs)</text
      >
    </svg>
  </div>

  <p>
    A moveby page starts as three small files that you write. The
    <strong>road file</strong> says where the road goes: its bends, its hills,
    its lanes, and the fields on each side. The <strong>scene</strong> says
    where the camera rides and what stands beside the road. The
    <strong>atlas file</strong>
    says how to cut your images into trees, field tiles and letters.
  </p>
  <p>
    <code>moveby build</code> reads the three files and checks them. If
    something is wrong, it stops and tells you the file, the line and the
    reason. If all is well, it writes a <strong>track</strong>, a
    <strong>scene module</strong>, and a TypeScript type for the scene's inputs.
  </p>
  <p>
    Your page loads the track and the scene module, then draws one frame at a
    time. For each frame, it tells the scene where the rider is on the road.
    When you change a source file, you build again and reload. This page follows
    the same order, one file at a time.
  </p>

  <h2 id="installing">
    <a class="anchor" href="#installing">Installing moveby</a>
  </h2>
  <p>
    moveby is one package. It contains the compiler command and the runtime that
    draws a track in the browser.
  </p>
  <Terminal lines={["$ npm install @i7r.tech/moveby"]} />
  <p>
    The package ships one prebuilt WebAssembly module, the engine, with every
    layer inside it. Your scene becomes a second module when you build it. You
    do not need Rust. You do not add a plugin to your bundler, and you do not
    configure raw shader imports. The shaders are already inside the JavaScript.
    The <code>moveby</code> command needs Node 22 or later.
  </p>
  <Callout kind="note" label="Note">
    <p>
      moveby draws with raw WebGL and its own WebAssembly module. It has no
      graphics library underneath. This keeps the time per frame and the memory
      footprint small.
    </p>
    <p>
      The engine module is one file for every page, and a page that draws only a
      road still loads all of it. In this version it is {engineSize} bytes raw.
    </p>
  </Callout>

  <h2 id="road-file">
    <a class="anchor" href="#road-file">Writing a road file</a>
  </h2>
  <p>
    A <em class="term">road file</em> describes the ground the ride runs on: the
    route, its lanes, and the fields beside it. It is data, not code, so it is plain
    JSON.
  </p>
  <p>The smallest road file has one segment:</p>
  <Sample path="quick-start/smallest-road/road.json" name="road.json" />
  <p>
    This is a complete road. It is 300 m long, straight and flat. It has two
    lanes, with a dashed white line between them.
  </p>

  <h3>Drawing a road</h3>
  <p>
    Draw a road as a list of segments, one after the other. Every segment has a <code
      >length</code
    >
    in metres. A segment can also <code>turn</code> by an angle in degrees, and
    <code>rise</code> by a height in metres. Then add lanes and fields along the
    road:
  </p>
  <Sample path="quick-start/road.json" name="road.json" />
  <p>In the above example:</p>
  <ul>
    <li>
      <code>{'{ "length": 60, "turn": 45 }'}</code> turns 45° to the right over
      60 m. The turn is even along the whole segment. Later,
      <code>"turn": -90</code> turns 90° to the left.
      <a href="/reference/road-file/#turn">The road file reference</a> draws
      which way <code>turn</code> goes.
    </li>
    <li>
      <code>{'{ "length": 150, "rise": 6 }'}</code> climbs 6 m. A negative
      <code>rise</code> goes down. moveby rounds each joint between two slopes, so
      a hilltop has no sharp corner.
    </li>
    <li>
      <code>"lanes"</code>: two lanes with a yellow line from 0 m, three lanes
      with solid lines from 180 m, and two lanes again from 400 m, with shorter
      dashes.
    </li>
    <li>
      <code>"fields"</code>: <code>tiles</code> gives a name to a cell of the field
      atlas. Grass covers both sides from 0 m. From 250 m the right side is sand.
      From 450 m the right side is rock, and the left side keeps its grass.
    </li>
    <li>
      <code>"viewDistance": 250</code>: how far ahead the road draws, in metres.
      The default is 200.
      <a href="/reference/road-file/">The road file reference</a> has the row.
    </li>
  </ul>
  <Callout kind="note" label="Three rules for the whole file">
    <ol>
      <li>
        Every distance is in metres along the road. That distance is called <code
          >s</code
        >.
      </li>
      <li>
        A list along the road is a list of <em class="term">changes</em>. Each
        entry starts at its <code>from</code> and lasts until the next entry, or
        to the end of the road. You never write an end.
      </li>
      <li>
        An entry never copies the entry before it. A key you leave out takes its
        default.
      </li>
    </ol>
  </Callout>

  <h3>Tracing a real road</h3>
  <p>
    To follow a real road, give its points from a map in place of segments. Each
    point has a latitude and a longitude in degrees. For hills, give every point
    a <code>height</code> in metres.
  </p>
  <Sample path="quick-start/gps-road/road.json" name="road.json" />
  <p>
    moveby joins each pair of points with an arc, and measures <code>s</code>
    along the result. The lanes and the fields use <code>s</code>, so they work
    the same way with either kind of route.
  </p>
  <Callout kind="pitfall" label="Pitfall">
    <p>
      Give a <code>height</code> to every point, or to none of them. If only
      some points have a height, the build stops with <code>ROUTE_HEIGHT</code>.
      moveby never guesses a missing height, because a guess of 0 m would put a
      cliff in the road.
    </p>
    <Output
      folder="failing/gps-partial-height"
      command="npx moveby build scene.moveby road.json"
    />
  </Callout>

  <h2 id="scene"><a class="anchor" href="#scene">Describing a scene</a></h2>
  <p>
    A <em class="term">scene</em> describes the
    <em class="term">camera</em>, the
    <em class="term">scenery</em> and the <em class="term">text</em>. It can
    describe the <a href="/lighting/">light</a> too. You write
    it as a program in
    <strong>moveby-lang</strong>, a small language over numbers, in a
    <code>.moveby</code> file. The camera rides the road's route, and the scene sets
    only how far to the side and how high. The scenery and the text stand in world
    space.
  </p>
  <div class="scene-split">
    <Sample path="quick-start/scene.moveby" name="scene.moveby" />
    <div class="scene-live">
      <Playground variant="quick-start" compact autoplay />
      <p class="scene-hint">
        The canvas plays by itself. Drag the slider to move <code>position</code
        >: past 20 the sign appears.
      </p>
    </div>
  </div>
  <p>In the above example:</p>
  <ul>
    <li>
      <code>{"dynamic { position }"}</code> names the number your page passes in
      each frame: how far along the road the camera is, in metres.
      <code>{"using { … }"}</code> names what it passes once, here the look of
      the tree. <a href="#state">The scene's inputs</a> shows both.
    </li>
    <li>
      <code>out field camera_x</code> and <code>camera_y</code> set the camera's
      offsets from the route: <code>x</code> to the side (positive is right) and
      <code>y</code> above the road's surface. The camera stands
      <code>position</code> metres along the route and faces along the road.
    </li>
    <li>
      <code>{"object tree = image(moveby.asset.tree) { … }"}</code> places one
      tree. <code>image</code> is its <em class="term">kind</em>, and the
      argument names the look.
    </li>
    <li>
      <code>{'object hello = text("HELLO") { … }'}</code> writes a sign over the
      road, 45 m ahead, with letters 6 m tall. <code>x</code> is the left edge
      of the word, so <code>x = -12</code> moves it left, over the road.
      <code>alpha = 0</code> hides it at the start.
    </li>
    <li>
      <code>WHEN</code> changes a value while a condition holds. Once
      <code>position</code> passes 20, <code>hello.alpha</code> is 1 and the sign
      shows.
    </li>
    <li>
      An object lists every property of its kind. If you leave one out, the
      build stops and names it.
    </li>
    <li>
      The library reads eight <code>out field</code> names: <code>camera_x</code>
      and <code>camera_y</code>, and the six names of
      <a href="/lighting/">light</a>. An <code>out field</code> with any other
      name is an error.
    </li>
  </ul>
  <p>
    A scene can do much more: functions of your own, values that follow the
    clock, and animations that start at a trigger.
    <a href="/language/">Scenes in moveby-lang</a> shows each one.
  </p>

  <Callout kind="note" label="Note">
    <p>
      Every page has a road file with at least a route, because the camera rides
      it. Objects and signs never read the road. They meet the route only in
      world space: the route starts at the origin and faces +Z, and objects use
      <code>x</code> to the right, <code>y</code> up and <code>z</code> forward,
      in metres.
    </p>
  </Callout>

  <h2 id="atlas"><a class="anchor" href="#atlas">Cutting the images</a></h2>
  <p>
    <code>atlas.json</code> says how your images are cut: the grid of the sprite
    sheet, the grid of the field tiles, and the font of the signs. Each key is optional.
    Leave the file out when your page has no image, no field and no sign.
  </p>
  <Sample path="quick-start/atlas.json" name="atlas.json" />
  <p>The samples on this page also use four files that are not code. Save them to follow along:</p>
  <ul>
    <li><a href="/sprites.png" download>sprites.png</a>, the sprite sheet. Its first cell is the tree.</li>
    <li><a href="/fields.png" download>fields.png</a>, the field tiles.</li>
    <li><a href="/glyphs.png" download>glyphs.png</a>, the letters of the signs.</li>
    <li>
      <a href="/kenpixel_square_fnt.json" download>kenpixel_square_fnt.json</a>, the font file that says where each
      letter is in <code>glyphs.png</code>. Put it beside <code>atlas.json</code>.
    </li>
  </ul>
  <p>
    The page serves the three images at <code>/sprites.png</code>, <code>/fields.png</code> and
    <code>/glyphs.png</code>. <a href="/reference/atlas-file/#making-font">The atlas reference</a> shows how to make a
    font file of your own.
  </p>
  <p>
    The field tiles' grid is in this file, not in <code>road.json</code>. The
    road names a tile by its cell, and the atlas says how many cells there are.
  </p>

  <h2 id="compiling">
    <a class="anchor" href="#compiling">Compiling a track</a>
  </h2>
  <p>The compiler reads three files and writes three, side by side:</p>
  <Terminal lines={["$ npx moveby build scene.moveby road.json atlas.json"]} />
  <ul>
    <li>
      <code>track.bin</code>, the <em class="term">track</em>: the road, the
      atlas grids and the font. It lists no objects: they come from the scene
      module.
    </li>
    <li>
      <code>scene.wasm</code>, the <em class="term">scene module</em>: the
      compiled scene. The page calls it once in every frame.
    </li>
    <li>
      <code>track.d.ts</code>: the scene's dynamic inputs as a TypeScript type.
      The next section shows why it matters.
    </li>
  </ul>
  <p>
    Leave <code>atlas.json</code> out when your page has no asset, no sign and
    no field tiles. Add
    <code>--out dist</code> to write the three files into a folder. The compiler
    runs in Node. It needs no browser, so it can run in CI.
  </p>
  <p>
    If the scene has a mistake, the compiler stops and names it. This scene has <code
      >20m</code
    > in it:
  </p>
  <Sample path="failing/unit-suffix/scene.moveby" name="scene.moveby" />
  <Output
    folder="failing/unit-suffix"
    command="npx moveby build scene.moveby road.json"
  />
  <p>
    The message names the word at fault. A diagnostic can also name a line. The
    compiler exits with status 1 and leaves the earlier outputs as they were.
  </p>

  <h2 id="state"><a class="anchor" href="#state">The scene's inputs</a></h2>
  <p>
    A scene has two kinds of input. A <em class="term">dynamic</em> input is a
    number your page gives every frame. A
    <em class="term">using</em> input is a number it gives once, when the scene loads.
    Nothing else reaches the scene: it has no clock and no speed of its own.
  </p>
  <div
    class="diagram"
    role="img"
    aria-label="scene.moveby declares inputs. The build writes the module and a TypeScript type. main.ts imports the type, and TypeScript checks every frame call against it."
  >
    <svg viewBox="0 0 740 340" aria-hidden="true" focusable="false">
      <defs>
        <marker
          id="ar-inputs"
          class="dg-head"
          viewBox="0 0 10 10"
          refX="9"
          refY="5"
          markerWidth="8"
          markerHeight="8"
          orient="auto"><path d="M0 0 L10 5 L0 10 z" /></marker
        >
      </defs>
      <rect class="dg-accent" x="10" y="10" width="340" height="70" rx="8" />
      <text class="dg-title" x="24" y="33">scene.moveby</text>
      <text class="dg-mono" x="24" y="53">dynamic &#123; position &#125;</text>
      <text class="dg-note" x="24" y="70">you declare the inputs</text>

      <text class="dg-note" x="196" y="104">moveby build</text>
      <path class="dg-line" d="M180 80 V130" marker-end="url(#ar-inputs)" />
      <path
        class="dg-line"
        d="M180 110 H560 V130"
        marker-end="url(#ar-inputs)"
      />
      <rect class="dg-box" x="10" y="132" width="340" height="80" rx="8" />
      <text class="dg-title" x="24" y="155">scene.wasm</text>
      <text class="dg-mono" x="24" y="175">$fill(position)</text>
      <text class="dg-note" x="24" y="192"
        >one call, arguments in this order</text
      >

      <rect class="dg-box" x="390" y="132" width="340" height="80" rx="8" />
      <text class="dg-title" x="404" y="155">track.d.ts</text>
      <text class="dg-mono" x="404" y="175"
        >interface SceneDynamic &#123; … &#125;</text
      >
      <text class="dg-note" x="404" y="192">the same names, as a type</text>

      <text class="dg-note" x="574" y="240">import type</text>
      <path class="dg-line" d="M560 212 V262" marker-end="url(#ar-inputs)" />
      <rect class="dg-accent" x="390" y="264" width="340" height="70" rx="8" />
      <text class="dg-title" x="404" y="287">main.ts</text>
      <text class="dg-mono" x="404" y="307"
        >scene.draw(&#123; position &#125;)</text
      >
      <text class="dg-note" x="404" y="324">TypeScript checks every key</text>
    </svg>
  </div>
  <p>
    This is the type that <code>moveby build</code> wrote for the scene above:
  </p>
  <Sample path="quick-start/track.d.ts" name="track.d.ts" />
  <p>
    <code>position</code> is a fixed name: every scene must declare it, because
    the camera needs it. The type follows the scene. Add <code>hover</code> to
    <code>{"dynamic { … }"}</code>, and the next build adds
    <code>hover: number</code>
    to <code>SceneDynamic</code>. TypeScript then marks each <code>draw()</code>
    call that does not pass it.
  </p>
  <p>
    The same inputs draw the same picture, with one exception: a <code
      >WHEN</code
    >
    that reads <code>delta</code>
    remembers when its condition became true. <code>scene.reset()</code> forgets
    it, for a replay from the start.
  </p>
  <Callout kind="pitfall" label="Pitfall">
    <p>
      A page in plain JavaScript gets no type check. So <code>draw()</code>
      checks each input while the page runs. If one is missing, or is not a finite
      number, it throws <code>SCENE_DYNAMIC</code> and names it. It never fills in
      a missing value. A key that the scene does not declare is ignored.
    </p>
  </Callout>

  <h2 id="showing"><a class="anchor" href="#showing">Showing a track</a></h2>
  <p>
    In the browser, load the track and the scene module, make a <em class="term"
      >scene</em
    >
    on a canvas, and call
    <code>scene.draw()</code> once per animation frame.
  </p>
  <Sample path="quick-start/main.ts" name="main.ts" />
  <p>
    In an app with a bundler, the files sit in your source tree and have other URLs.
    <a href="/vite/">moveby in a Vite app</a> shows where they go.
  </p>
  <p>
    The atlases are URLs, so they arrive after <code>createScene</code> returns.
    <code>await scene.ready</code>
    waits for them. Without it, the first <code>scene.draw()</code> can throw
    <code>FIELD_IMAGE_MISSING</code>
    before the field atlas is there. <code>asset("tree", …)</code> gives the
    look that the scene calls <code>moveby.asset.tree</code>: a cell of the
    sprite atlas and a size in metres. One look serves any number of objects. A
    name that the scene binds and the page does not give stops the load.
  </p>
  <p>
    <code>loadTrack</code> takes the track's bytes and the scene module's bytes.
    It reads the scene's objects from the module, then builds the engine from
    the track and those objects. A <code>using</code> input that is not an asset
    goes in a <code>using</code> option beside <code>assets</code>.
    <code>createScene</code> sets up the GPU programs for each layer in the list.
  </p>
  <p>
    Each frame states every input again, so none can go stale. moveby reads your
    record, passes the numbers to the scene module in its own order, and keeps
    no reference to the record. The record is the one object a frame makes.
  </p>

  <h2 id="asset-image">
    <a class="anchor" href="#asset-image">Changing an asset's image while the page runs</a>
  </h2>
  <p>
    The build declares an asset and its objects. The load fixes the cell of the
    asset in the sprite atlas. The page can still change the image in that cell
    while it runs, for example a drawing that the visitor makes on a canvas.
    Call <code>scene.setAssetImage(name, image)</code> with the name that
    <code>asset()</code> gave and any image the browser can upload to a
    texture: a canvas, an <code>ImageBitmap</code>, an <code>ImageData</code>
    or an <code>img</code> element.
  </p>
  <p>
    The image goes into the cell on the sprite atlas that the GPU already holds.
    The next <code>scene.draw()</code> shows it on every object that binds the
    asset. A second call for the same asset replaces the first image.
  </p>
  <ul>
    <li>
      The cell is transparent until the first call. A cell that
      <code>atlas.json</code> does not describe holds nothing.
    </li>
    <li>
      The image fills the whole cell block. Give the asset the shape of the
      image (<code>width</code> and <code>height</code> in <code>asset()</code>).
      An image of another shape stretches onto the card.
    </li>
    <li>
      The library scales an image of another size to the pixel size of the block.
      An <code>ImageData</code> is the exception: it must have the size of the
      block.
    </li>
    <li>
      The cell is sampled with <code>NEAREST</code>. A small cell looks blocky
      when its card is large on the canvas.
    </li>
    <li>
      A call before the sprite atlas is there is refused. When the atlas is a
      URL, call <code>await scene.ready</code> first.
    </li>
  </ul>
  <p>
    A refused call throws <code>SCENE_ASSET_IMAGE</code> before it makes any GL
    call. The cases are: a scene over an engine that the page moves itself, a
    name that no asset has, a scene with no <code>scenery()</code> in its list,
    an image of 0 × 0, an <code>ImageData</code> of the wrong size, and a sheet
    whose pixel size differs from its grid.
  </p>
  <Callout kind="note" label="Not in the installed version yet">
    <p>
      <code>setAssetImage</code> is not in 0.21.4-ywc, the version that this site
      installs. It ships with the next release. Its sample and its error code
      are not on the API and error pages until then. Every sample on this site
      is type-checked against the installed package, so no sample shows the call
      yet.
    </p>
  </Callout>

  <h2 id="layers"><a class="anchor" href="#layers">Choosing layers</a></h2>
  <p>
    A <em class="term">layer</em> is one thing moveby draws. Each layer has two halves:
    a Rust half inside the WebAssembly module that computes its vertices, and a JavaScript
    half that owns its shaders. When you list a layer, you turn on both halves.
  </p>
  <p>
    Every layer is optional, the road too. Under the layers sits the <em
      class="term">core</em
    >. The core is not a layer, and it is always there. It holds the route and
    the camera.
  </p>
  <div class="table-wrap">
    <table>
      <thead
        ><tr><th>Layer</th><th>Draws</th><th>Comes from</th><th>Needs</th></tr
        ></thead
      >
      <tbody>
        <tr
          ><td><code>backdrop()</code></td><td
            >the ground colour, and the sky colour above the horizon</td
          ><td>its options: <code>ground</code>, <code>sky</code></td><td>—</td
          ></tr
        >
        <tr
          ><td><code>road()</code></td><td
            >the road surface, its lanes and dividers</td
          ><td>road file: <code>route</code>, <code>lanes</code></td><td>—</td
          ></tr
        >
        <tr
          ><td><code>field()</code></td><td>the ground beside the road</td><td
            >road file: <code>route</code>, <code>fields</code></td
          ><td>a field atlas</td></tr
        >
        <tr
          ><td><code>sky()</code></td><td
            >the sky, and a cloud that shifts as the camera turns</td
          ><td>the camera heading (drawn by a shader)</td><td>—</td></tr
        >
        <tr
          ><td><code>scenery()</code></td><td>sprites beside the road</td><td
            >scene file</td
          ><td>a sprite atlas</td></tr
        >
        <tr
          ><td><code>text()</code></td><td>signs</td><td>scene file</td><td
            >a glyph atlas</td
          ></tr
        >
        <tr
          ><td><code>lighting()</code></td><td
            >light on the road, the ground, the images and the text, and a halo around each lamp</td
          ><td
            >scene file: <code>light()</code> objects, <code>ambient_*</code>,
            <code>sky_*</code></td
          ><td>—</td></tr
        >
      </tbody>
    </table>
  </div>
  <p>
    The scene file writes the light, and the page lists <code>lighting()</code>.
    <a href="/lighting/">Lighting a scene</a> builds one in steps, with a live canvas.
  </p>
  <p>
    So a page that only needs its scenery to move can list <code
      >backdrop()</code
    >
    and <code>scenery()</code>. Its track holds a route and a tree, and nothing
    for the other layers. Leave <code>backdrop()</code> out only when your
    layers cover every pixel: a pixel that no layer draws is black, because the
    browser clears the drawing buffer after each frame it shows. To keep the
    last frame instead, make the WebGL context yourself, with
    <code>preserveDrawingBuffer: true</code>, before <code>createScene</code>.
  </p>
  <Sample path="quick-start/layers/layers.ts" name="main.ts" />
  <p>
    The order of your list does not matter. moveby always draws in the same
    order: ground, road, field, sky, scenery, text. It skips each layer you
    leave out. The halos of <code>lighting()</code> draw between the scenery and
    the text. The blended layers are correct only in that order, so the library
    keeps it for you.
  </p>
  <Callout kind="pitfall" label="Pitfall">
    <p>
      If a track contains a section for a layer that you did not list, <code
        >createScene</code
      > throws an error that names the layer. It never drops the section in silence.
      Either add the layer, or build the track without that content.
    </p>
  </Callout>

  <h2 id="driving"><a class="anchor" href="#driving">Driving the ride</a></h2>
  <p>
    moveby does not read the scroll wheel, the keyboard, or touch. Your app owns
    its state. Turn your input into the record, and pass the record to <code
      >scene.draw()</code
    >. The camera stands <code>position</code> metres along the route. For example,
    to let the page scroll drive the ride from start to end:
  </p>
  <Sample path="quick-start/smallest-road/driving.ts" name="main.ts" />
  <p>
    This sample draws the smallest road from the start of this page, so its only
    layer is <code>road()</code>. A dynamic input can hold any number your page
    knows: the seconds since a click, a slider value, or a hover. Add it to
    <code>{"dynamic { … }"}</code> in the scene. After the next build,
    TypeScript marks each <code>draw()</code> call that must now pass it.
  </p>

  <h2 id="errors"><a class="anchor" href="#errors">Handling errors</a></h2>
  <p>
    Every error has a stable <code>code</code> for your program and a
    <code>message</code> for a person.
  </p>
  <Sample path="quick-start/errors.ts" name="main.ts" />
  <p>
    The build reports these errors first. <code>loadTrack</code> checks the bytes
    again, because a track file can come from anywhere.
  </p>
  <Callout kind="pitfall" label="Pitfall">
    <p>
      <code>scene.wasm</code> gets a weaker check. The browser checks that it is
      valid WebAssembly, and moveby checks its table. The language's own checks
      on the source do not run again. Load only a <code>scene.wasm</code> that
      <code>moveby build</code> made.
    </p>
  </Callout>

  <h2 id="watching">
    <a class="anchor" href="#watching">Building again each time you save</a>
  </h2>
  <p>Add <code>--watch</code> to build again after each burst of saves:</p>
  <Terminal
    lines={["$ npx moveby build scene.moveby road.json atlas.json --watch"]}
  />
  <p>
    The command watches the files the last build read. Each save writes the
    three outputs again, and your page's own development server reloads them.
  </p>

  <p class="footer-next">
    Every code sample on this page is a file. The site's tests build each scene
    and road with the package's
    <code>moveby build</code>, and type-check each TypeScript sample against the
    package's declarations.
  </p>
</article>
