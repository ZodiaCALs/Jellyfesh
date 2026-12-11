<script lang="ts">
  // For You's shelves (docs/ui.md, "For You"), on its page and on the phones' Home: each ready
  // source that recommends, titled with its name, with the credit its terms ask for and "Updated
  // {time} ago" (placeholders while it loads with nothing kept, its reason and Try Again when it
  // fails); then Because You Played {artist}, from the library and the songs' sources (two
  // placeholder shelves while the first ones are made). With nothing at all: "Nothing for You Yet".
  // Albums and playlists open their pages; songs play the shelf's songs from the one chosen. On a
  // phone's Home (`nested`), under its For You heading, the shelves' titles are a step below it.
  // Radio's card comes first (ADR-0035).
  import { untrack } from 'svelte';
  import { useApp } from '../lib/app';
  import type { Item } from '../lib/core/types';
  import { t, updatedText } from '../lib/i18n/index.svelte';
  import { entryOf } from '../lib/items';
  import { LIBRARY, trackItem } from '../lib/state/library.svelte';
  import type { BecauseItem } from '../lib/state/forYou.svelte';
  import EmptyState from './EmptyState.svelte';
  import ItemCard from './ItemCard.svelte';
  import ItemList from './ItemList.svelte';
  import RadioCard from './RadioCard.svelte';
  import Skeleton from './Skeleton.svelte';

  let { nested = false }: { nested?: boolean } = $props();
  const heading = $derived(nested ? 'h3' : 'h2');
  const headingClass = $derived(nested ? 'subsection' : 'section');
  const app = useApp();
  // Shown: what is stale refreshes, and again when the sources change.
  $effect(() => {
    void app.sources.revision;
    untrack(() => app.forYou.refresh());
  });
  let now = $state(Date.now());
  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(timer);
  });

  const view = $derived(app.forYou.view);
  const nothing = $derived(
    view.sources.every((shelf) => shelf.items.length === 0 && !shelf.loading && !shelf.error) && view.because.length === 0 && !view.because_loading,
  );

  /** A Because You Played item as a card shows it, with the place it comes from. */
  function resolve(entry: BecauseItem): { plugin: string; item: Item } | null {
    if (entry.kind === 'source') return { plugin: entry.plugin, item: entry.item };
    if (entry.kind === 'album') {
      const item = app.library.item('Album', entry.id);
      return item ? { plugin: LIBRARY, item } : null;
    }
    const view = app.library.tracksByKey([entry.key])[0];
    return view ? { plugin: LIBRARY, item: trackItem(view) } : null;
  }

  function open(shelf: { plugin: string; item: Item }[], at: number, origin: HTMLElement | null) {
    const { plugin, item } = shelf[at];
    if (item.kind !== 'Track') {
      app.nav.open({ view: 'browse', plugin, item }, origin);
      return;
    }
    const songs = shelf.filter((entry) => entry.item.kind === 'Track' && entry.item.playable);
    app.player.playEntries(
      songs.map((entry) => entryOf(entry.plugin, entry.item)),
      Math.max(0, songs.indexOf(shelf[at])),
    );
  }
</script>

<RadioCard {nested} />
{#each view.sources as shelf (shelf.plugin)}
  <section class="shelf" aria-labelledby="for-you-{shelf.plugin}">
    <div class="head">
      <svelte:element this={heading} id="for-you-{shelf.plugin}" class={headingClass}>{shelf.name}</svelte:element>
      {#if shelf.attribution}<p class="note">{shelf.attribution}</p>{/if}
      {#if shelf.refreshed_at_ms && !shelf.loading}<p class="note">{updatedText(shelf.refreshed_at_ms, now)}</p>{/if}
    </div>
    {#if shelf.items.length > 0}
      <ItemList plugin={shelf.plugin} items={shelf.items} row />
    {:else if shelf.loading}
      <Skeleton kind="cards" count={6} />
    {:else if shelf.error}
      <div class="problem" role="alert">
        <p>{shelf.error}</p>
        <button class="secondary" onclick={() => app.forYou.refresh(shelf.plugin)}>{t('Try Again')}</button>
      </div>
    {/if}
  </section>
{/each}
{#each view.because as shelf, index (index)}
  {@const entries = shelf.items.map(resolve).filter((entry): entry is { plugin: string; item: Item } => entry !== null)}
  {#if entries.length > 0}
    <section class="shelf" aria-labelledby="because-{index}">
      <svelte:element this={heading} id="because-{index}" class={headingClass}>{t('Because You Played {artist}', { artist: shelf.artist })}</svelte:element>
      <div class="row">
        {#each entries as entry, at (`${entry.plugin}\u001f${entry.item.id}`)}
          <ItemCard plugin={entry.plugin} item={entry.item} onactivate={(origin) => open(entries, at, origin)} />
        {/each}
      </div>
    </section>
  {/if}
{/each}
{#if view.because_loading && view.because.length === 0}
  <Skeleton kind="cards" count={6} />
  <Skeleton kind="cards" count={6} />
{/if}
{#if nothing}
  <!-- As the other empty pages, and as For You's in the other apps: on a phone's Home it sits under
       the For You heading, no bigger than it, with room before what follows. -->
  <EmptyState title={t('Nothing for You Yet')} text={t('Play some music or sign in to a source to see recommendations here.')} />
{/if}

<style>
  .shelf {
    margin: 0 0 var(--jf-space-s6);
  }
  /* Under Home's For You heading (type-roles.section, 20/700) on a phone: one step below it, in
     the 16/600 of type-roles.now-playing-artist. */
  .subsection {
    margin: 0 0 var(--jf-space-s3);
    font-size: calc(var(--jf-type-roles-now-playing-artist-size) * var(--jf-text-scale, 1));
    line-height: var(--jf-type-roles-now-playing-artist-line-height);
    font-weight: var(--jf-type-roles-now-playing-artist-weight);
    color: var(--jf-ink-90);
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 var(--jf-space-s3);
  }
  .note {
    margin: 0 0 var(--jf-space-s3);
    font-size: calc(13px * var(--jf-text-scale, 1));
    color: var(--jf-ink-70);
  }
  .row {
    display: flex;
    gap: var(--jf-space-s4);
    overflow-x: auto;
    padding-bottom: var(--jf-space-s2);
    scrollbar-width: thin;
  }
  .row > :global(*) {
    flex: none;
    width: 168px;
  }
  .problem p {
    margin: 0 0 var(--jf-space-s3);
    color: var(--jf-ink-70);
  }
  .secondary {
    min-height: 40px;
    padding: 0 var(--jf-space-s4);
    border: 0;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-fill);
    color: var(--jf-ink-90);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .secondary:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
</style>
