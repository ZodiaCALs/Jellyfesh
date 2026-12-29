<script lang="ts">
  // The small pictures of the layouts in Settings › Appearance (docs/ui.md, "Settings"): the window with
  // its places at the side, in a narrow strip or along the top, and the mini player as a card, a cover or
  // a bar. 72 × 48, as the theme's pictures, in the colours the page gives (--pv-*, Settings.svelte's
  // previewStyle).
  import type { MiniPlayerLayout, Navigation } from '../lib/core/types';

  let { layout }: { layout: Navigation | MiniPlayerLayout } = $props();

  /** The panel, where the page starts beside or under it, and each place's mark (the first is shown). */
  const PLACES: Record<Navigation, { panel: [number, number]; page: [number, number]; marks: [number, number, number][] }> = {
    sidebar: { panel: [18, 48], page: [18, 0], marks: [0, 1, 2, 3].map((i) => [4, 8 + 7 * i, i === 0 ? 11 : 9]) },
    rail: { panel: [9, 48], page: [9, 0], marks: [0, 1, 2, 3].map((i) => [3, 8 + 7 * i, 3]) },
    top_bar: {
      panel: [72, 11],
      page: [0, 11],
      marks: [
        [6, 4, 8],
        [17, 4, 5],
        [25, 4, 5],
        [33, 4, 5],
      ],
    },
  };
  /** The mini player: its window, the cover in it, its lines and its play button. */
  const MINI: Record<MiniPlayerLayout, { window: [number, number, number, number]; cover: number; lines: [number, number, number][]; play: [number, number, number] }> = {
    card: { window: [9, 14, 54, 20], cover: 14, lines: [[29, 18, 24], [29, 22.5, 16]], play: [32, 29, 2.5] },
    cover: { window: [22, 10, 28, 28], cover: 28, lines: [], play: [36, 31, 3] },
    bar: { window: [6, 19, 60, 10], cover: 6, lines: [[18, 21.5, 22], [18, 25, 14]], play: [59, 24, 2.5] },
  };
  const isMini = (layout: Navigation | MiniPlayerLayout): layout is MiniPlayerLayout => layout in MINI;
</script>

<svg viewBox="0 0 72 48" width="72" height="48" aria-hidden="true">
  <rect width="72" height="48" fill="var(--pv-sky)" />
  {#if isMini(layout)}
    {@const { window, cover, lines, play } = MINI[layout]}
    {@const [x, y, width, height] = window}
    {@const inset = (height - cover) / 2}
    <rect {x} {y} {width} {height} rx="3" fill="var(--pv-cloud)" stroke="var(--pv-line)" stroke-width="0.5" />
    <rect x={x + inset} y={y + inset} width={cover} height={cover} rx={inset === 0 ? 3 : 1.5} fill="var(--pv-aurora-1)" />
    <circle cx={x + inset + cover * 0.62} cy={y + inset + cover * 0.36} r={cover * 0.22} fill="var(--pv-aurora-2)" />
    {#each lines as [left, top, long], index (index)}
      <rect x={left} y={top} width={long} height={index === 0 ? 2.5 : 2} rx="1" fill="var(--pv-ink)" />
    {/each}
    <circle cx={play[0]} cy={play[1]} r={play[2]} fill="var(--pv-accent)" />
  {:else}
    {@const { panel, page, marks } = PLACES[layout]}
    {@const [x, y] = [page[0] + 6, page[1] + 6]}
    <rect width={panel[0]} height={panel[1]} fill="var(--pv-cloud)" />
    {#each marks as [left, top, width], index (index)}
      <rect x={left} y={top} {width} height="3" rx="1.5" fill={index === 0 ? 'var(--pv-accent)' : 'var(--pv-ink)'} />
    {/each}
    {#if layout === 'top_bar'}
      <rect x="48.5" y="3.5" width="17" height="4" rx="2" fill="none" stroke="var(--pv-ink)" />
    {/if}
    <rect {x} {y} width="26" height="4" rx="2" fill="var(--pv-ink)" />
    <rect {x} y={y + 8} width="34" height="3" rx="1.5" fill="var(--pv-ink)" />
    <rect {x} y={y + 15} width="30" height="3" rx="1.5" fill="var(--pv-ink)" />
    <circle cx="61.5" cy="37.5" r="4.5" fill="var(--pv-accent)" />
  {/if}
</svg>

<style>
  svg {
    display: block;
  }
</style>
