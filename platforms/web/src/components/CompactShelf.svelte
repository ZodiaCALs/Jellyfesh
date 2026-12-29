<script lang="ts">
  // A section of Home in the Compact layout (docs/ui.md, "Home"; ADR-0050): columns of small rows on a
  // card instead of a shelf of covers or a list. As many columns as fit, each at least 260 px wide, and at
  // most four rows, filled column by column (src/lib/look.ts, compactGrid); phones have one column.
  import { useApp } from '../lib/app';
  import type { Saved } from '../lib/core/types';
  import { COMPACT, compactGrid } from '../lib/look';
  import { CASCADE_ROWS } from '../lib/motion';
  import CompactRow from './CompactRow.svelte';

  let {
    rows,
    label,
    onplay,
  }: {
    /** What the section has, each with its source: songs, albums, playlists, folders. */
    rows: Saved[];
    label: string;
    /** Plays the section's songs from one. */
    onplay: (index: number) => void;
  } = $props();

  const app = useApp();
  let width = $state(0);
  const grid = $derived(compactGrid(width, rows.length));
  const shown = $derived(rows.slice(0, grid.shown));

  function activate(index: number, origin: HTMLElement | null) {
    const { plugin, item } = rows[index];
    if (item.kind === 'Track') onplay(index);
    else app.nav.open({ view: 'browse', plugin, item }, origin);
  }
</script>

<div class="compact surface-mist">
  <div
    class="columns"
    role="list"
    aria-label={label}
    bind:clientWidth={width}
    style:column-gap="{COMPACT.gap}px"
    style:grid-template-columns="repeat({grid.columns}, minmax(0, 1fr))"
    style:grid-template-rows="repeat({grid.rows}, auto)"
  >
    {#each shown as row, index (`${row.plugin}\u001f${row.item.id}\u001f${index}`)}
      <div role="listitem">
        <CompactRow
          plugin={row.plugin}
          item={row.item}
          enter={index < CASCADE_ROWS ? index : null}
          onactivate={(origin) => activate(index, origin)}
        />
      </div>
    {/each}
  </div>
</div>

<style>
  /* A grouped surface, as the lists: Mist without a blur layer, with shadow-1. The rows' corners are
     concentric with the card's. */
  .compact {
    --inset: var(--jf-space-s2);
    --row-radius: calc(var(--jf-radius-r-2xl) - var(--inset));
    padding: var(--inset);
    border-radius: var(--jf-radius-r-2xl);
  }
  .columns {
    display: grid;
    grid-auto-flow: column;
  }
  .columns > div {
    min-width: 0;
  }
  @media (max-width: 760px) {
    .compact {
      --inset: var(--jf-space-s1);
    }
  }
</style>
