<script lang="ts">
  import '$lib/site.css';
  import { onMount } from 'svelte';
  import { afterNavigate } from '$app/navigation';
  import { page } from '$app/state';
  import ConsentBanner from '$lib/ConsentBanner.svelte';
  // The version of the installed package, from its own package.json at build time. It is typed on no page.
  import { version } from '../../node_modules/@i7r.tech/moveby/package.json';
  import { analytics } from '$lib/analytics';
  import type { Status } from '$lib/analytics-core';
  import { NAV, TOP } from '$lib/nav';
  import { CARD, META, ORIGIN, SITE_NAME, documentTitle } from '$lib/meta';

  let { children } = $props();
  /// The page's share text and card (`$lib/meta.ts`). A page with no entry gets no tags, and `tests/meta.test.mts` fails.
  const meta = $derived(META[page.url.pathname]);
  const url = $derived(ORIGIN + page.url.pathname);
  const image = $derived(meta && `${ORIGIN}/og/${meta.card.file}`);
  /// The home page is a landing page: it has no side navigation, and the top bar carries the sections.
  const home = $derived(page.url.pathname === '/');
  /// A top-bar link marks its whole section: `Reference` stays marked on each page under `/reference/`.
  const inSection = (href: string) => page.url.pathname.startsWith(`/${href.split('/')[1]}/`);

  /// The analytics state (`$lib/analytics-core.ts`): `off` until the idle init says otherwise, and for good off the
  /// production origin. `choosing` is true while the banner shows: a visitor who has not chosen, or who asked to choose again.
  let consent = $state<Status>('off');
  let reopened = $state(false);
  const choosing = $derived(consent === 'pending' || reopened);
  const choose = (choice: 'accept' | 'reject') => {
    consent = analytics[choice]();
    reopened = false;
  };

  // The router, not a page load, changes the page: the first call is the first page, and each later one is a client-side
  // navigation. A call before the init is buffered by the core.
  afterNavigate(() => analytics.pageview());

  // Idle init: the client stays off the first paint and off the playground's WebGL start (site-analytics, Architecture).
  onMount(() => {
    const start = () => void analytics.init().then((status) => (consent = status));
    // At most 4 s after the page loads (`check.mts` waits 5 s for it). Safari has no `requestIdleCallback`: a timer stands in.
    if ('requestIdleCallback' in window) requestIdleCallback(start, { timeout: 4000 });
    else setTimeout(start, 1500);
  });
</script>

<svelte:head>
  {#if meta}
    <title>{documentTitle(page.url.pathname, meta)}</title>
    <meta name="description" content={meta.description} />
    <link rel="canonical" href={url} />
    <meta property="og:type" content="website" />
    <meta property="og:site_name" content={SITE_NAME} />
    <meta property="og:locale" content="en_US" />
    <meta property="og:url" content={url} />
    <meta property="og:title" content={meta.title} />
    <meta property="og:description" content={meta.description} />
    <meta property="og:image" content={image} />
    <meta property="og:image:type" content="image/jpeg" />
    <meta property="og:image:width" content={String(CARD.width)} />
    <meta property="og:image:height" content={String(CARD.height)} />
    <meta property="og:image:alt" content={meta.card.alt} />
    <meta name="twitter:card" content="summary_large_image" />
    <meta name="twitter:title" content={meta.title} />
    <meta name="twitter:description" content={meta.description} />
    <meta name="twitter:image" content={image} />
    <meta name="twitter:image:alt" content={meta.card.alt} />
  {/if}
</svelte:head>

<header class="topbar">
  <div class="topbar-inner">
    <a class="brand" href="/">
      <svg class="brand-mark" viewBox="0 0 26 26" aria-hidden="true">
        <path d="M9 24 L12 2 L14 2 L17 24 Z" fill="currentColor" opacity="0.9" />
        <path d="M13 5 L13 8 M13 11.5 L13 15 M13 18.5 L13 22.5" stroke="var(--open)" stroke-width="1.4" fill="none" />
      </svg>
      moveby
    </a>
    <nav class="toplinks" aria-label="Sections">
      {#each TOP as entry}
        <a href={entry.href} aria-current={inSection(entry.href) ? 'true' : undefined}>{entry.title}</a>
      {/each}
    </nav>
    <span class="topbar-note">@i7r.tech/moveby</span>
    {#if consent === 'pending' || consent === 'granted' || consent === 'denied'}
      <button class="privacy-open" type="button" onclick={() => (reopened = true)}>Privacy choices</button>
    {/if}
  </div>
</header>

{#if choosing}
  <ConsentBanner onaccept={() => choose('accept')} onreject={() => choose('reject')} />
{/if}

<div class="shell" class:home>
  {#if !home}
    <nav class="sidenav" aria-label="Documentation">
      <details class="mobile-nav">
        <summary>Menu</summary>
        <div class="inner">
          {@render links()}
        </div>
      </details>
      <div class="sidenav-full">
        {@render links()}
      </div>
    </nav>
  {/if}
  {@render children()}
</div>

<footer class="site-version">These pages document <code>@i7r.tech/moveby</code> <code data-version>{version}</code>.</footer>

{#snippet links()}
  {#each NAV as section}
    <h4>{section.heading}</h4>
    <ul>
      {#each section.pages as entry}
        <li><a href={entry.href} aria-current={page.url.pathname === entry.href ? 'page' : undefined}>{entry.title}</a></li>
      {/each}
    </ul>
  {/each}
{/snippet}
