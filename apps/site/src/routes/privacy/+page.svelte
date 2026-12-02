<article>
  <div class="eyebrow">Privacy</div>
  <h1>What this site collects</h1>
  <p class="intro">
    This site counts visits to find out which pages people read, and where the playground fails for them. It uses
    PostHog for that. This page lists every event that the site sends, and what each of your two choices changes.
  </p>

  <h2 id="choice"><a class="anchor" href="#choice">Your choice</a></h2>
  <p>
    The first time you visit, a banner asks you to accept or reject. Until you choose, the site sends nothing. You can
    choose again at any time with the <strong>Privacy choices</strong> button in the top bar.
  </p>
  <div class="table-wrap">
    <table>
      <thead><tr><th>You</th><th>What the browser keeps</th><th>What the site sends</th></tr></thead>
      <tbody>
        <tr>
          <td>have not chosen</td>
          <td>nothing</td>
          <td>nothing</td>
        </tr>
        <tr>
          <td>accept</td>
          <td>a cookie and a local-storage entry with a random id, so a return visit is the same visitor</td>
          <td>the events below, with that id</td>
        </tr>
        <tr>
          <td>reject</td>
          <td>no cookie and no id. It keeps your choice, and nothing else</td>
          <td>the events below, with no id. PostHog's server makes a privacy-preserving hash to tell visits apart</td>
        </tr>
      </tbody>
    </table>
  </div>
  <p>
    If you accept and then reject, the cookie and the local-storage entry go at once. A window id that PostHog made while
    you accepted stays in session storage until you close the tab. It is not sent after you reject.
  </p>
  <p>
    Like any request, an event reaches PostHog's servers from your network address. The site keeps no account, no name
    and no email, and it does not know who you are.
  </p>

  <h2 id="events"><a class="anchor" href="#events">The events</a></h2>
  <p>Each event also carries the address of the page that it came from. No event carries free text, an error message or something that you typed.</p>
  <div class="table-wrap">
    <table>
      <thead><tr><th>Event</th><th>When</th><th>What it adds</th></tr></thead>
      <tbody>
        <tr><td><code>$pageview</code>, <code>$pageleave</code></td><td>you open a page, and you leave it</td><td>nothing</td></tr>
        <tr><td><code>install_copy</code></td><td>you press Copy on the install command</td><td>whether the copy worked</td></tr>
        <tr><td><code>code_copy</code></td><td>you press Copy on a code block</td><td>the block's name, and whether the copy worked</td></tr>
        <tr><td><code>playground_variant</code></td><td>you pick a track in the playground</td><td>the track's id</td></tr>
        <tr><td><code>playground_layers</code></td><td>you switch a layer on or off</td><td>the list of layers that are on</td></tr>
        <tr><td><code>playground_fault</code></td><td>the playground cannot draw</td><td>the error code, such as <code>WEBGL_UNSUPPORTED</code>, and never its message</td></tr>
      </tbody>
    </table>
  </div>

  <h2 id="not"><a class="anchor" href="#not">What the site does not do</a></h2>
  <ul>
    <li>It does not record your screen or your clicks. It has no session replay and no automatic capture of clicks.</li>
    <li>It does not show surveys, and it does not run feature flags.</li>
    <li>It does not send events from a development copy of the site, or from a preview address. Only <code>moveby.i7r.tech</code> sends.</li>
    <li>A tracker blocker in your browser can stop the events. The site works the same when it does.</li>
  </ul>
</article>
