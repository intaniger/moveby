<script lang="ts">
  import { analytics } from './analytics';
  import { codeCopyEvent } from './analytics-core';
  import { highlight, type Language } from './highlight';

  let { name, code, language }: { name: string; code: string; language: Language } = $props();

  let label = $state('Copy');

  async function copy() {
    try {
      // The shell prompt is not part of what a reader pastes.
      await navigator.clipboard.writeText(code.replace(/^\$ /gm, ''));
      label = 'Copied';
    } catch {
      label = 'Select and copy';
    }
    analytics.capture(codeCopyEvent(name, label === 'Copied' ? 'copied' : 'fallback'));
    setTimeout(() => (label = 'Copy'), 1400);
  }
</script>

<div class="codeblock">
  <div class="tab"><span>{name}</span><button class="copy" type="button" onclick={copy}>{label}</button></div>
  <pre><code>{@html highlight(code, language)}</code></pre>
</div>
