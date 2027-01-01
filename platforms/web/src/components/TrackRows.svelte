<script lang="ts">
  // Songs of one source in rows, in one grouped surface: an album's, a search's, the whole library's. Only the rows
  // near the screen are drawn (src/lib/near.svelte.ts). They come in one after another the first time, and glide when
  // the list changes (src/lib/rows.ts). (Songs from anywhere, which a hand may move, are SongList.svelte's.)
  import type { Item } from '../lib/core/types';
  import { type Listing, Near } from '../lib/near.svelte';
  import { cascade, keysOf, Rows } from '../lib/rows';
  import ItemRow from './ItemRow.svelte';

  let {
    plugin,
    items,
    numbered = false,
    alsoIn,
    onactivate,
  }: {
    plugin: string;
    items: Listing<Item>;
    /** An album's songs: numbered, without the album in each row. */
    numbered?: boolean;
    alsoIn?: (item: Item) => string[];
    onactivate: (item: Item) => void;
  } = $props();

  let list: HTMLElement | undefined = $state();
  const near = new Near({ kind: 'songs', guess: 52, beyond: [6, 14], count: () => items.length, list: () => list });
  /** A list that is all here has a key for each of its rows; one that is read in parts only for those it draws. */
  const all = $derived(Array.isArray(items) ? keysOf((items as Item[]).map((item) => item.id)) : null);
  const shown = $derived(items.slice(near.start, near.end));
  const keys = $derived(all?.slice(near.start, near.end) ?? keysOf(shown.map((item) => item.id)));

  const songs = new Rows();
  $effect.pre(() => {
    if (all) songs.before(list, all);
    else songs.changed(list, items);
  });
  $effect(() => {
    void (all ?? items);
    songs.after(list);
  });
</script>

<div class="rows surface-mist" bind:this={list} use:cascade={'rows'}>
  {#if near.above}<div class="room" aria-hidden="true" style:height="{near.above}px"></div>{/if}
  {#each shown as item, i (keys[i])}
    <ItemRow
      {plugin}
      {item}
      number={numbered ? (item.track_number ?? near.start + i + 1) : null}
      showAlbum={!numbered}
      alsoIn={alsoIn?.(item) ?? []}
      onactivate={() => onactivate(item)}
    />
  {/each}
  {#if near.below}<div class="room" aria-hidden="true" style:height="{near.below}px"></div>{/if}
</div>

<style>
  /* A list is a grouped surface: Mist without a blur layer, with shadow-1. Its rows sit one inset
   * from every edge, and the first and last round with it, less that inset (concentric corners,
   * ADR-0044): a row's hover fill meets the list's corner in one curve. */
  .rows {
    --inset: var(--jf-space-s2);
    container: songs / inline-size;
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
    .rows {
      --inset: var(--jf-space-s1);
    }
  }
</style>
