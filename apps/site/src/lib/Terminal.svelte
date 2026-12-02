<script lang="ts">
  import Code from './Code.svelte';

  let { lines }: { lines: string[] } = $props();
</script>

<Code name="Terminal" code={lines.join('\n')} language="sh" />
