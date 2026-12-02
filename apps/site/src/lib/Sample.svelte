<script lang="ts">
  // One code sample, shown from its file under samples/. The tab names the file. `lines` shows only those lines
  // of it (1-based, both included), and the tab says which.
  import Code from './Code.svelte';
  import type { Language } from './highlight';
  import { languageOf, sampleText } from './samples';

  let { path, name, lines, language }: { path: string; name?: string; lines?: [number, number]; language?: Language } = $props();

  const code = $derived(lines ? sampleText(path).split('\n').slice(lines[0] - 1, lines[1]).join('\n') : sampleText(path));
  const tab = $derived(name ?? (lines ? `${path.split('/').at(-1)}, lines ${lines[0]} to ${lines[1]}` : path.split('/').at(-1)!));
</script>

<Code name={tab} {code} language={language ?? languageOf(path)} />
