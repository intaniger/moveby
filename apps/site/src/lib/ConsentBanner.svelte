<script lang="ts">
  // The consent banner (site-analytics Phase 2). `+layout.svelte` decides when it shows: when the visitor has not
  // chosen, and when the visitor asks to choose again. Accept and Reject are the same element with the same style,
  // so neither one is easier to reach. The banner sits in the page flow under the top bar. It covers nothing, and
  // the reader can scroll past it.
  let { onaccept, onreject }: { onaccept: () => void; onreject: () => void } = $props();
</script>

<section class="consent" aria-label="Privacy choice">
  <p>
    This site counts visits with PostHog. If you accept, it keeps a cookie so it can tell a return visit. If you
    reject, it still counts the visit, with no cookie and no stored id.
    <a href="/privacy/">What is collected</a>
  </p>
  <div class="consent-actions">
    <button type="button" class="consent-choice" onclick={onaccept}>Accept</button>
    <button type="button" class="consent-choice" onclick={onreject}>Reject</button>
  </div>
</section>

<style>
  .consent {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 24px;
    max-width: 1360px;
    margin: 0 auto;
    padding: 12px max(16px, env(safe-area-inset-left));
    border-bottom: 1px solid var(--rule);
    background: var(--accent-soft);
  }
  p {
    flex: 1 1 28rem;
    margin: 0;
    font-size: 14px;
    line-height: 1.5;
  }
  .consent-actions {
    display: flex;
    gap: 10px;
  }
  /* One style for both buttons: the same size, the same weight, the same colour. */
  .consent-choice {
    font: inherit;
    font-weight: 600;
    min-width: 6.5rem;
    padding: 8px 18px;
    border-radius: 10px;
    border: 1px solid var(--accent);
    background: var(--surface);
    color: var(--accent);
    cursor: pointer;
  }
  .consent-choice:hover {
    background: var(--accent);
    color: var(--surface);
  }
</style>
