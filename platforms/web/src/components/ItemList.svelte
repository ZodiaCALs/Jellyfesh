<script lang="ts">
  // A source's items: containers in a grid, tracks in rows. Activating a track plays the list's
  // tracks from it; a container opens. Lazy: rows render when near the screen (content-visibility),
  // artwork loads when visible, and more pages load as the end comes into view. They come in one after
  // another the first time, and glide when the list changes (src/lib/rows.ts).
  import { useApp } from '../lib/app';
  import type { Item } from '../lib/core/types';
  import { t } from '../lib/i18n/index.svelte';
  import { tracksFrom } from '../lib/items';
  import { cards, cascade, keysOf, Rows } from '../lib/rows';
  import Icon from './Icon.svelte';
  import ItemCard from './ItemCard.svelte';
  import ItemRow from './ItemRow.svelte';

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
  const coverKeys = $derived(keysOf((row ? items : containers).map((i) => i.kind + i.id)));
  const trackKeys = $derived(keysOf(tracks.map((i) => i.id)));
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

  let grid: HTMLElement | undefined = $state();
  let list: HTMLElement | undefined = $state();
  const covers = new Rows();
  const songs = new Rows();
  $effect.pre(() => covers.before(grid, coverKeys));
  $effect.pre(() => songs.before(list, trackKeys));
  $effect(() => {
    void coverKeys;
    covers.after(grid);
  });
  $effect(() => {
    void trackKeys;
    songs.after(list);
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
    {#each items as item, index (coverKeys[index])}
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
  <div class="grid" bind:this={grid} use:cards use:cascade={'covers'}>
    {#each containers as item, index (coverKeys[index])}
      <ItemCard {plugin} {item} onactivate={(origin) => activate(item, origin)} />
    {/each}
  </div>
{/if}
{#if tracks.length}
  <div class="rows surface-mist" bind:this={list} use:cascade={'rows'}>
    {#each tracks as item, index (trackKeys[index])}
      <ItemRow
        {plugin}
        {item}
        number={numbered ? (item.track_number ?? index + 1) : null}
        showAlbum={!numbered}
        alsoIn={alsoIn?.(item) ?? []}
        onactivate={() => activate(item)}
      />
    {/each}
  </div>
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
  .folders + .grid,
  .folders + .rows {
    margin-top: var(--jf-space-s6);
  }
  /* Luminous: large covers, four to a row on a 1280 px window. */
  /* Each card's button reaches 8 px beyond its cover (a larger target, and room for the lift);
     the grid steps out by as much, so covers line up with the page's titles. */
  .grid {
    position: relative;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(196px, 1fr));
    gap: var(--jf-space-s3) var(--jf-space-s3);
    margin-inline: -8px;
  }
  /* A list is a grouped surface: Mist without a blur layer, with shadow-1. Its rows sit one inset
   * from every edge, and the first and last round with it, less that inset (concentric corners,
   * ADR-0044): a row's hover fill meets the list's corner in one curve. */
  .rows {
    --inset: var(--jf-space-s2);
    position: relative;
    display: flex;
    flex-direction: column;
    padding: var(--inset);
    border-radius: var(--jf-radius-r-2xl);
  }
  .rows > :global(.row:first-child) {
    border-top-left-radius: calc(var(--jf-radius-r-2xl) - var(--inset));
    border-top-right-radius: calc(var(--jf-radius-r-2xl) - var(--inset));
  }
  .rows > :global(.row:last-child) {
    border-bottom-left-radius: calc(var(--jf-radius-r-2xl) - var(--inset));
    border-bottom-right-radius: calc(var(--jf-radius-r-2xl) - var(--inset));
  }
  @media (max-width: 760px) {
    .grid {
      grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
      gap: var(--jf-space-s1);
    }
    .rows {
      --inset: var(--jf-space-s1);
    }
  }
  .grid + .rows {
    margin-top: var(--jf-space-s6);
  }
  .more {
    display: flex;
    justify-content: center;
    padding: var(--jf-space-s4);
  }
</style>
