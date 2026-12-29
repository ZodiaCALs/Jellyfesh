<script lang="ts">
  // The line being sung under the cover in the look's Artwork layout (ADR-0020), filling word by
  // word; nothing without timed lyrics.
  import { untrack } from 'svelte';
  import LyricsBarLine from '../components/LyricsBarLine.svelte';
  import { useApp } from '../lib/app';
  import { LyricsBarClock, timedLyrics } from '../lib/state/lyricsBar.svelte';

  const app = useApp();
  const player = app.player;
  const lyrics = $derived(player.lyrics.status === 'ready' ? timedLyrics(player.lyrics.lyrics) : null);
  const clock = new LyricsBarClock();
  $effect(() => {
    const followed = lyrics;
    const anchor = player.anchor;
    untrack(() => clock.set(followed, anchor));
  });
  $effect(() => () => clock.destroy());
</script>

{#if clock.line}
  <p class="sung"><LyricsBarLine {clock} reduced={app.theme.reducedMotion} /></p>
{/if}

<style>
  .sung {
    margin: 0;
    max-width: 100%;
    text-align: center;
    font-size: calc(24px * var(--jf-text-scale, 1));
    font-weight: var(--jf-lyrics-line-weight, 700);
    letter-spacing: -0.01em;
  }
</style>
