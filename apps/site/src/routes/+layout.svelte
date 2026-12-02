<script lang="ts">
  import '$lib/site.css';
  import { page } from '$app/state';
  import { NAV, TOP } from '$lib/nav';

  let { children } = $props();
  /// The home page is a landing page: it has no side navigation, and the top bar carries the sections.
  const home = $derived(page.url.pathname === '/');
  /// A top-bar link marks its whole section: `Reference` stays marked on each page under `/reference/`.
  const inSection = (href: string) => page.url.pathname.startsWith(`/${href.split('/')[1]}/`);
</script>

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
  </div>
</header>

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
