<script lang="ts">
  import type { Snippet } from 'svelte';

  let { title, children }: { title: string; children: Snippet } = $props();
</script>

<details class="deepdive">
  <summary><span class="dd-label">Deep Dive</span><span class="dd-title">{title}</span></summary>
  <div class="dd-body">{@render children()}</div>
</details>
