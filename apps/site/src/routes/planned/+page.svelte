<svelte:head><title>Planned · moveby</title></svelte:head>

<article>
  <div class="eyebrow">Planned</div>
  <h1>Planned</h1>
  <p class="intro">
    These are the things that moveby does not do yet, or does elsewhere. The page changes when a plan lands.
  </p>

  <ul class="decided undecided">
    <li>
      <span>
        <strong>Objects that follow a curved road.</strong> An object stands at a world position. A scene does not place
        it by distance along the route and distance to its side. The way to port such values from a ride that has them
        is still open.
      </span>
    </li>
    <li>
      <span>
        <strong>Building in the browser.</strong> <code>moveby build</code> runs in Node. The scene compiler has no
        browser entry point yet, so a page cannot turn a <code>.moveby</code> file or a <code>road.json</code> into a
        track. The <a href="/playground/">playground</a> draws tracks that the site's build made, for this reason.
      </span>
    </li>
    <li>
      <span>
        <strong>A preview that watches your files.</strong> The package has no studio. <code>moveby build --watch</code>
        builds again on each save, and your page's own development server reloads the result. A local studio is a
        separate application.
      </span>
    </li>
    <li>
      <span>
        <strong>A playground you can type in.</strong> The playground changes inputs and layers. It does not edit a scene
        or a road, and it does not run your TypeScript.
      </span>
    </li>
    <li>
      <span>
        <strong>A generated API reference.</strong> The JavaScript API of the package is shown through samples that the
        site type-checks. A generated reference is a later plan.
      </span>
    </li>
  </ul>
</article>
