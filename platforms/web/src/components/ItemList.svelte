<script lang="ts">
  // A source's items: containers in a grid (CardGrid.svelte), tracks in rows (TrackRows.svelte). Activating a
  // track plays the list's tracks from it; a container opens. Artwork loads when it is near the screen, and more pages
  // load as the end comes into view.
  import { useApp } from '../lib/app';
  import type { Item } from '../lib/core/types';
  import { t } from '../lib/i18n/index.svelte';
  import { tracksFrom } from '../lib/items';
  import { cascade, keysOf } from '../lib/rows';
  import CardGrid from './CardGrid.svelte';
  import Icon from './Icon.svelte';
  import ItemCard from './ItemCard.svelte';
  import TrackRows from './TrackRows.svelte';

  let {
    plugin,
    items,
    numbered = false,
    row = false,
    hasMore = false,
    loadingMore = false,
    onmore,
    alsoIn,
    onplay,
    listed,
  }: {
    plugin: string;
    items: Item[];
    /** An album's songs: numbered, without the album in each row. */
    numbered?: boolean;
    /** One row of cards that scrolls sideways (a Discover row shelf), tracks included. */
    row?: boolean;
    hasMore?: boolean;
    loadingMore?: boolean;
    onmore?: () => void;
    alsoIn?: (item: Item) => string[];
    /** Plays from a track instead of the tracks listed (a list longer than what is loaded). */
    onplay?: (item: Item) => void;
    /** Whether the source lists a playlist's songs here (false: only in its own app; ADR-0024). */
    listed?: (item: Item) => boolean;
  } = $props();

  const app = useApp();
  const folders = $derived(items.filter((i) => i.kind === 'Folder'));
  const containers = $derived(items.filter((i) => i.kind !== 'Track' && i.kind !== 'Folder'));
  const tracks = $derived(items.filter((i) => i.kind === 'Track'));
  const shelfKeys = $derived(row ? keysOf(items.map((i) => i.kind + i.id)) : []);
  let sentinel: HTMLElement | undefined = $state();

  $effect(() => {
    if (!sentinel || !hasMore || !onmore) return;
    const more = onmore;
    const observer = new IntersectionObserver((entries) => entries.some((e) => e.isIntersecting) && more(), {
      rootMargin: '400px',
    });
    observer.observe(sentinel);
    return () => observer.disconnect();
  });

  function activate(item: Item, origin: HTMLElement | null = null) {
    if (item.kind === 'Track' && onplay) {
      onplay(item);
    } else if (item.kind === 'Track') {
      const { entries, start } = tracksFrom(plugin, tracks, item);
      app.player.playEntries(entries, start);
    } else {
      const songsListed = listed?.(item) ?? true;
      app.nav.open(songsListed ? { view: 'browse', plugin, item } : { view: 'browse', plugin, item, songsListed }, origin);
    }
  }
</script>

{#if row}
  <div class="row-shelf" use:cascade={'covers'}>
    {#each items as item, index (shelfKeys[index])}
      <ItemCard {plugin} {item} onactivate={(origin) => activate(item, origin)} />
    {/each}
  </div>
{:else}
{#if folders.length}
  <div class="folders" use:cascade={'rows'}>
    {#each folders as item (item.id)}
      <button class="folder" onclick={() => activate(item)} aria-label={t('Open {title}', { title: item.title })}>
        <Icon name="folder" /><span>{item.title}</span><Icon name="forward" size={16} />
      </button>
    {/each}
  </div>
{/if}
{#if containers.length}
  {#if folders.length}<div class="between"></div>{/if}
  <CardGrid {plugin} items={containers} onactivate={activate} />
{/if}
{#if tracks.length}
  {#if folders.length || containers.length}<div class="between"></div>{/if}
  <TrackRows {plugin} items={tracks} {numbered} {alsoIn} onactivate={activate} />
{/if}
{/if}
{#if hasMore}
  <div class="more" bind:this={sentinel}>
    <button class="pill" onclick={() => onmore?.()} disabled={loadingMore}>{t('Load More')}</button>
  </div>
{/if}

<style>
  /* A row shelf: cards side by side, scrolling sideways, snapping to each card. */
  .row-shelf {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 168px;
    gap: var(--jf-space-s4);
    overflow-x: auto;
    overscroll-behavior-x: contain;
    scroll-snap-type: x proximity;
    padding: 4px 4px var(--jf-space-s3);
    margin: -4px -4px 0;
    scrollbar-width: thin;
  }
  .row-shelf > :global(*) {
    scroll-snap-align: start;
  }
  .folders {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: var(--jf-space-s2);
  }
  .folder {
    display: flex;
    align-items: center;
    gap: var(--jf-space-s3);
    min-height: 56px;
    padding: 0 var(--jf-space-s4);
    border: 0;
    border-radius: var(--jf-radius-r-xl);
    background: var(--jf-tint-mist);
    color: var(--jf-ink-90);
    font: inherit;
    font-weight: 600;
    text-align: start;
    cursor: pointer;
    box-shadow:
      inset 0 0 0 1px var(--jf-glass-edge),
      var(--jf-elevation-shadow-1);
  }
  .folder span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .folder :global(svg:first-child) {
    color: var(--jf-accent-text);
  }
  .folder :global(svg:last-child) {
    color: var(--jf-ink-30);
  }
  .folder:hover {
    background: var(--jf-fill-hover);
  }
  .folder:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .between {
    height: var(--jf-space-s6);
  }
  .more {
    display: flex;
    justify-content: center;
    padding: var(--jf-space-s4);
  }
</style>
