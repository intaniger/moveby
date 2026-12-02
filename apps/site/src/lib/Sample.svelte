<script lang="ts">
  // One code sample, shown from its file under samples/. The tab names the file.
  import Code from './Code.svelte';
  import { languageOf, sampleText } from './samples';

  let { path, name }: { path: string; name?: string } = $props();
</script>

<Code name={name ?? path.split('/').at(-1)!} code={sampleText(path)} language={languageOf(path)} />
