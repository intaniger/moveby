<script lang="ts">
  import type { Snippet } from 'svelte';

  let { kind, label, children }: { kind: 'note' | 'pitfall' | 'open'; label: string; children: Snippet } = $props();
</script>

<div class="callout {kind}">
  <div class="label">{label}</div>
  {@render children()}
</div>
