<script lang="ts">
  // Songs from anywhere (Favourites, a Jellyfesh playlist, Recently Played): each row with its own
  // source, in one grouped surface. Activating a row plays the list from it. A long list draws only
  // the rows near the screen (the page's column is the scroller; rows are one height), so a few
  // thousand songs cost what a screenful does. With `reorder`, each row has a handle: drag it, or
  // focus it and press ↑ or ↓, to move the song (docs/ui.md: "Songs reorder by dragging"). The row held
  // lifts and follows the pointer, and the others make room for it; when the songs change, each glides to
  // its new place (src/lib/rows.ts).
  import { tick, untrack } from 'svelte';
  import type { Saved } from '../lib/core/types';
  import { t } from '../lib/i18n/index.svelte';
  import type { MenuEntry } from '../lib/items';
  import { plan } from '../lib/motion';
  import { cascade, keysOf, Rows, scrollerOf } from '../lib/rows';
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

  /** Lists this long draw only the rows near the screen. */
  const VIRTUAL_FROM = 60;
  /** Rows drawn beyond each edge of the screen. */
  const OVERSCAN = 12;

  let list: HTMLDivElement | undefined = $state();
  let rowHeight = $state(0);
  let start = $state(0);
  let end = $state(VIRTUAL_FROM);
  const virtual = $derived(rows.length >= VIRTUAL_FROM);
  const shown = $derived(virtual ? rows.slice(start, end) : rows);
  const first = $derived(virtual ? start : 0);
  const keys = $derived(keysOf(rows.map((row, index) => keyOf(row, index))));

  /** Which rows are near the screen; only a change of rows redraws. */
  function measure() {
    if (!list) return;
    if (!virtual) {
      start = 0;
      end = rows.length;
      return;
    }
    const sample = list.querySelector<HTMLElement>('.slot');
    if (sample && sample.offsetHeight > 0) rowHeight = sample.offsetHeight;
    const height = rowHeight || 56;
    const scroller = scrollerOf(list);
    const view = scroller.getBoundingClientRect();
    const top = list.getBoundingClientRect().top + list.clientTop;
    const from = Math.floor((view.top - top) / height) - OVERSCAN;
    const to = Math.ceil((view.bottom - top) / height) + OVERSCAN;
    start = Math.max(0, Math.min(rows.length, from));
    end = Math.max(start, Math.min(rows.length, Math.max(to, start + 1)));
  }

  $effect(() => {
    const element = list;
    if (!element || !virtual) return;
    const scroller = scrollerOf(element);
    let frame = 0;
    const later = () => {
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        measure();
      });
    };
    scroller.addEventListener('scroll', later, { passive: true });
    const observer = new ResizeObserver(later);
    observer.observe(scroller);
    untrack(measure);
    return () => {
      scroller.removeEventListener('scroll', later);
      observer.disconnect();
      if (frame) cancelAnimationFrame(frame);
    };
  });
  // The list grew or shrank: the window follows.
  $effect(() => {
    void rows.length;
    untrack(measure);
  });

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

  const heightOf = () => rowHeight || list?.querySelector<HTMLElement>('.slot')?.offsetHeight || 56;

  function grab(event: PointerEvent, index: number) {
    if (!reorder || event.button !== 0) return;
    event.preventDefault();
    const handle = event.currentTarget as HTMLElement;
    handle.setPointerCapture(event.pointerId);
    rowHeight = heightOf();
    held = { from: index, to: index, by: 0, grabbed: within(event.clientY) };
  }

  function drag(event: PointerEvent) {
    if (!held) return;
    const at = within(event.clientY);
    const to = Math.max(0, Math.min(rows.length - 1, Math.floor(at / rowHeight)));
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
    if (index > held.from && index <= held.to) return -rowHeight;
    return index < held.from && index >= held.to ? rowHeight : 0;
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
  {#if virtual && start > 0}<div aria-hidden="true" style:height="{start * (rowHeight || 56)}px"></div>{/if}
  {#each shown as row, i (keys[first + i])}
    {@const index = first + i}
    <div
      class="slot"
      role="listitem"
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
  {#if virtual && end < rows.length}<div aria-hidden="true" style:height="{(rows.length - end) * (rowHeight || 56)}px"></div>{/if}
</div>

<style>
  /* A list is a grouped surface: Mist without a blur layer, with shadow-1. Its rows sit one inset
   * from every edge, and the first and last round with it, less that inset (concentric corners,
   * ADR-0044): a row's hover fill meets the list's corner in one curve. A spacer before or after
   * (a long list drawing only the rows near the screen) means the end row is not drawn. */
  .rows {
    --inset: var(--jf-space-s2);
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
