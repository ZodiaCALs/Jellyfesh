<script lang="ts">
  // The heart on a song's, an album's or an artist's button: an outline, and filled once it is a favourite.
  // Given or taken by a press on its button, the new shape grows and springs back, or the two crossfade
  // (src/lib/motion.ts, `pop`); changed in any other way (the next song, a list that learns its hearts), it is
  // simply there.
  import { pop, pressed } from '../lib/motion';
  import Icon from './Icon.svelte';

  let { on, size = 20 }: { on: boolean; size?: number } = $props();
  let glyph: HTMLSpanElement | undefined = $state();

  // svelte-ignore state_referenced_locally
  let was = on;
  $effect(() => {
    if (on !== was && glyph && pressed(glyph)) pop(glyph, on);
    was = on;
  });
</script>

<span class="glyph" class:on bind:this={glyph}>
  <Icon name="heart" {size} /><Icon name="heart-filled" {size} />
</span>

<style>
  .glyph {
    display: grid;
  }
  .glyph > :global(svg) {
    grid-area: 1 / 1;
    width: var(--glyph, auto);
    height: var(--glyph, auto);
    transition: opacity var(--mv-crossfade);
  }
  .glyph:not(.on) > :global(:last-child),
  .on > :global(:first-child) {
    opacity: 0;
  }
</style>
