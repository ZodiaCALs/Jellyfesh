<script lang="ts">
  // The small pictures of the layouts in Settings › Appearance (docs/ui.md, "Settings"): the window with
  // its places at the side, in a narrow strip or along the top. 72 × 48, as the theme's pictures, in the
  // colours the page gives (--pv-*, Settings.svelte's previewStyle).
  import type { Navigation } from '../lib/core/types';

  let { layout }: { layout: Navigation } = $props();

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
  const picture = $derived(PLACES[layout]);
  const [x, y] = $derived([picture.page[0] + 6, picture.page[1] + 6]);
</script>

<svg viewBox="0 0 72 48" width="72" height="48" aria-hidden="true">
  <rect width="72" height="48" fill="var(--pv-sky)" />
  <rect width={picture.panel[0]} height={picture.panel[1]} fill="var(--pv-cloud)" />
  {#each picture.marks as [left, top, width], index (index)}
    <rect x={left} y={top} {width} height="3" rx="1.5" fill={index === 0 ? 'var(--pv-accent)' : 'var(--pv-ink)'} />
  {/each}
  {#if layout === 'top_bar'}
    <rect x="48.5" y="3.5" width="17" height="4" rx="2" fill="none" stroke="var(--pv-ink)" />
  {/if}
  <rect {x} {y} width="26" height="4" rx="2" fill="var(--pv-ink)" />
  <rect {x} y={y + 8} width="34" height="3" rx="1.5" fill="var(--pv-ink)" />
  <rect {x} y={y + 15} width="30" height="3" rx="1.5" fill="var(--pv-ink)" />
  <circle cx="61.5" cy="37.5" r="4.5" fill="var(--pv-accent)" />
</svg>

<style>
  svg {
    display: block;
  }
</style>
