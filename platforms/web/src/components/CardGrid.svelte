<script lang="ts">
  // Albums, artists and playlists of one source in a grid. Only the rows of cards near the screen are drawn
  // (src/lib/near.svelte.ts). They come in one after another the first time, and glide when the list changes
  // (src/lib/rows.ts).
  import type { Item } from '../lib/core/types';
  import { type Listing, Near } from '../lib/near.svelte';
  import { cascade, keysOf, Rows } from '../lib/rows';
  import ItemCard from './ItemCard.svelte';

  let {
    plugin,
    items,
    onactivate,
  }: {
    plugin: string;
    items: Listing<Item>;
    /** Opens one; `origin` is its cover, which grows into the page. */
    onactivate: (item: Item, origin: HTMLElement | null) => void;
  } = $props();

  let grid: HTMLElement | undefined = $state();
  const near = new Near({ kind: 'cards', guess: 260, beyond: [1, 3], count: () => items.length, list: () => grid });
  const keyOf = (item: Item) => item.kind + item.id;
  const all = $derived(Array.isArray(items) ? keysOf((items as Item[]).map(keyOf)) : null);
  const shown = $derived(items.slice(near.start, near.end));
  const keys = $derived(all?.slice(near.start, near.end) ?? keysOf(shown.map(keyOf)));

  const covers = new Rows();
  $effect.pre(() => {
    if (all) covers.before(grid, all);
    else covers.changed(grid, items);
  });
  $effect(() => {
    void (all ?? items);
    covers.after(grid);
  });
</script>

<div class="grid" bind:this={grid} use:cascade={'covers'}>
  {#if near.above}<div class="room" aria-hidden="true" style:height="{near.above}px"></div>{/if}
  {#each shown as item, i (keys[i])}
    <ItemCard {plugin} {item} onactivate={(origin) => onactivate(item, origin)} />
  {/each}
  {#if near.below}<div class="room" aria-hidden="true" style:height="{near.below}px"></div>{/if}
</div>

<style>
  /* Luminous: large covers, four to a row on a 1280 px window. */
  /* Each card's button reaches 8 px beyond its cover (a larger target, and room for the lift);
     the grid steps out by as much, so covers line up with the page's titles. */
  .grid {
    --near: visible;
    position: relative;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(196px, 1fr));
    gap: var(--jf-space-s3) var(--jf-space-s3);
    margin-inline: -8px;
  }
  .room {
    grid-column: 1 / -1;
  }
  @media (max-width: 760px) {
    .grid {
      grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
      gap: var(--jf-space-s1);
    }
  }
</style>
