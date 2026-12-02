<script lang="ts">
  // The keys of one schema, one table for each shape that has keys. A row carries data-table and data-key,
  // which the site's tests read.
  import type { PropertyTable } from './server/schema';
  import { anchorOf } from './anchor';

  let { tables, scope }: { tables: PropertyTable[]; scope: string } = $props();
</script>

{#each tables as table (scope + table.pointer)}
  <h3 id={anchorOf(scope + table.pointer)}>{table.title}</h3>
  {#if table.description}<p>{table.description}</p>{/if}
  <div class="table-wrap">
    <table>
      <thead><tr><th>Key</th><th>Type</th><th>Default</th><th>Means</th></tr></thead>
      <tbody>
        {#each table.rows as row (row.key)}
          <tr data-table={scope + table.pointer} data-key={row.key}>
            <td><code>{row.key}</code>{#if row.required}<br /><small>required</small>{/if}</td>
            <td>
              {#if row.link}<a href={`#${anchorOf(scope + row.link)}`}>{row.type}</a>{:else}{row.type}{/if}
            </td>
            <td>{#if row.default}<code>{row.default}</code>{:else}—{/if}</td>
            <td>{row.description ?? '—'}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/each}
