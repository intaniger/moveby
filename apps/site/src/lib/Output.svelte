<script lang="ts">
  // A failing build, shown from its files: the command a reader runs, and the first line it prints. The
  // line is the sample's `expected.txt`, which the site's tests compare with the real command's output.
  import Code from './Code.svelte';
  import { sampleText } from './samples';

  let { folder, command }: { folder: string; command: string } = $props();
</script>

<Code name="Terminal" code={`$ ${command}\n${sampleText(`${folder}/expected.txt`)}`} language="sh" />
