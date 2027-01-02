<script lang="ts">
  // Songs from anywhere (Favourites, a Jellyfesh playlist, Recently Played): each row with its own
  // source, in one grouped surface. Activating a row plays the list from it. A long list draws only
  // the rows near the screen (src/lib/near.svelte.ts). With `reorder`, each row has a handle: drag it, or
  // focus it and press ↑ or ↓, to move the song (docs/ui.md: "Songs reorder by dragging"). The row held
  // lifts and follows the pointer, and the others make room for it; when the songs change, each glides to
  // its new place (src/lib/rows.ts).
  import { tick } from 'svelte';
  import type { Saved } from '../lib/core/types';
  import { t } from '../lib/i18n/index.svelte';
  import type { MenuEntry } from '../lib/items';
  import { plan } from '../lib/motion';
  import { Near } from '../lib/near.svelte';
  import { cascade, keysOf, Rows } from '../lib/rows';
  import ItemRow from './ItemRow.svelte';

  let {
    rows,
    label,
    onplay,
    extra,
    reorder,
    keyOf = (row: Saved) => `${row.plugin}\u001f${row.item.id}`,
  }: {
    rows: Saved[];
    label: string;
    onplay: (index: number) => void;
    extra?: (index: number) => MenuEntry[];
    reorder?: (from: number, to: number) => void;
    keyOf?: (row: Saved, index: number) => string;
  } = $props();

  let list: HTMLDivElement | undefined = $state();
  const near = new Near({ kind: 'songs', guess: 52, beyond: [6, 14], count: () => rows.length, list: () => list });
  const first = $derived(near.start);
  const shown = $derived(rows.slice(first, near.end));
  const keys = $derived(keysOf(rows.map((row, index) => keyOf(row, index))));

  // ---- movement and reordering ----------------------------------------------------------------

  const songs = new Rows();
  $effect.pre(() => songs.before(list, keys));
  $effect(() => {
    void keys;
    songs.after(list);
  });

  /** The row held, where it would be dropped, and how far the pointer took it (px). */
  let held = $state<{ from: number; to: number; by: number; grabbed: number } | null>(null);

  /** Where a pointer is in the list, which may scroll under it. */
  function within(clientY: number): number {
    return list ? clientY - list.getBoundingClientRect().top - list.clientTop : 0;
  }

  function grab(event: PointerEvent, index: number) {
    if (!reorder || event.button !== 0) return;
    event.preventDefault();
    const handle = event.currentTarget as HTMLElement;
    handle.setPointerCapture(event.pointerId);
    held = { from: index, to: index, by: 0, grabbed: within(event.clientY) };
  }

  function drag(event: PointerEvent) {
    if (!held) return;
    const at = within(event.clientY);
    const to = Math.max(0, Math.min(rows.length - 1, Math.floor(at / near.rowHeight)));
    held = { ...held, to, by: at - held.grabbed };
  }

  /** The one let go, which lies over the others until it is in its place. */
  let settling = $state<string | null>(null);

  /** Let go: the row glides from under the pointer into its place. */
  function drop() {
    const moved = held;
    if (!moved) return;
    songs.note(list);
    const key = keys[moved.from];
    settling = key;
    setTimeout(() => settling === key && (settling = null), plan().rows.glide?.ms ?? 0);
    held = null;
    if (moved.from !== moved.to) reorder?.(moved.from, moved.to);
    void tick().then(() => songs.after(list));
  }

  /** Which way a row makes room while another is held over it. */
  function roomFor(index: number): number {
    if (!held || index === held.from) return 0;
    if (index > held.from && index <= held.to) return -near.rowHeight;
    return index < held.from && index >= held.to ? near.rowHeight : 0;
  }

  function press(event: KeyboardEvent, index: number) {
    if (!reorder) return;
    const to = event.key === 'ArrowUp' ? index - 1 : event.key === 'ArrowDown' ? index + 1 : null;
    if (to === null || to < 0 || to >= rows.length) return;
    event.preventDefault();
    reorder(index, to);
    // Keep the focus on the moved song's handle.
    requestAnimationFrame(() => list?.querySelector<HTMLElement>(`[data-index="${to}"] .handle`)?.focus());
  }
</script>

<div class="rows surface-mist" class:reordering={held !== null} bind:this={list} use:cascade={'rows'} role="list" aria-label={label}>
  {#if near.above}<div class="room" aria-hidden="true" style:height="{near.above}px"></div>{/if}
  {#each shown as row, i (keys[first + i])}
    {@const index = first + i}
    <div
      class="slot"
      role="listitem"
      aria-setsize={rows.length}
      aria-posinset={index + 1}
      data-index={index}
      class:held={held?.from === index}
      class:settling={settling === keys[index]}
      style:translate={held ? `0 ${held.from === index ? held.by : roomFor(index)}px` : undefined}
    >
      {#if reorder}
        <button
          class="icon-button in-row handle"
          aria-label={t('Move {title}', { title: row.item.title })}
          title={t('Drag to move, or press ↑ or ↓')}
          onpointerdown={(event) => grab(event, index)}
          onpointermove={drag}
          onpointerup={drop}
          onpointercancel={() => {
            if (held) held = { ...held, to: held.from };
            drop();
          }}
          onkeydown={(event) => press(event, index)}
        >
          <svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="currentColor">
            <circle cx="9" cy="6" r="1.6" /><circle cx="15" cy="6" r="1.6" /><circle cx="9" cy="12" r="1.6" />
            <circle cx="15" cy="12" r="1.6" /><circle cx="9" cy="18" r="1.6" /><circle cx="15" cy="18" r="1.6" />
          </svg>
        </button>
      {/if}
      <div class="row-body">
        <ItemRow
          plugin={row.plugin}
          item={row.item}
          onactivate={() => onplay(index)}
          extra={extra ? () => extra(index) : undefined}
        />
      </div>
    </div>
  {/each}
  {#if near.below}<div class="room" aria-hidden="true" style:height="{near.below}px"></div>{/if}
</div>

<style>
  /* A list is a grouped surface: Mist without a blur layer, with shadow-1. Its rows sit one inset
   * from every edge, and the first and last round with it, less that inset (concentric corners,
   * ADR-0044): a row's hover fill meets the list's corner in one curve. A spacer before or after
   * (a long list drawing only the rows near the screen) means the end row is not drawn. */
  .rows {
    --inset: var(--jf-space-s2);
    container: songs / inline-size;
    position: relative;
    display: flex;
    flex-direction: column;
    padding: var(--inset);
    border-radius: var(--jf-radius-r-2xl);
  }
  .rows > .slot:first-child :global(.row) {
    border-top-left-radius: calc(var(--jf-radius-r-2xl) - var(--inset));
    border-top-right-radius: calc(var(--jf-radius-r-2xl) - var(--inset));
  }
  .rows > .slot:last-child :global(.row) {
    border-bottom-left-radius: calc(var(--jf-radius-r-2xl) - var(--inset));
    border-bottom-right-radius: calc(var(--jf-radius-r-2xl) - var(--inset));
  }
  .slot {
    display: flex;
    align-items: center;
    gap: 2px;
    border-radius: var(--jf-radius-r-md);
  }
  .row-body {
    flex: 1;
    min-width: 0;
  }
  .handle {
    /* Under a finger it is larger, but takes no more of the row. */
    margin-inline: calc((28px - var(--size)) / 2);
    color: var(--jf-ink-30);
    cursor: grab;
    touch-action: none;
  }
  .reordering .handle {
    cursor: grabbing;
  }
  /* The others make room; the one held lies over them, lifted. */
  .reordering .slot {
    transition: translate var(--mv-drag-pace);
  }
  .slot:is(.held, .settling) {
    position: relative;
    z-index: 2;
    background: var(--jf-cloud);
    box-shadow: var(--jf-elevation-shadow-3);
  }
  .slot.held {
    scale: var(--mv-drag);
    transition: scale var(--mv-drag-pace);
  }
  @media (max-width: 760px) {
    .rows {
      --inset: var(--jf-space-s1);
    }
  }
</style>
