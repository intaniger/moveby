<script lang="ts">
  let { data } = $props();
</script>

<svelte:head><title>Error codes · moveby</title></svelte:head>

<article class="wide">
  <div class="eyebrow">Reference</div>
  <h1>Error codes</h1>
  <p class="intro">
    Every fault the library raises at run time is a <code>MovebyError</code> with a stable <code>code</code> and a
    readable <code>message</code>. This table is the package's own <code>ERROR_MESSAGES</code>: the site reads it from the
    installed version when it builds, so it lists every code of that version and nothing else.
  </p>
  <p>
    The engine, which is WebAssembly, returns only the code. moveby's JavaScript turns the code into the message, so no
    English text is stored inside the module, and you can show your own message for any code.
  </p>
  <p>
    The <code>moveby build</code> command has its own diagnostics. They name the file, the code and a reading of the
    fault. <a href="/reference/cli/">The command's page</a> shows their form.
  </p>
  <p>This version has {data.rows.length} codes.</p>
  <div class="table-wrap">
    <table>
      <thead><tr><th>Code</th><th>Message</th></tr></thead>
      <tbody>
        {#each data.rows as row (row.code)}
          <tr id={row.code} data-code={row.code}>
            <td><code>{row.code}</code></td>
            <td>{row.message}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</article>
