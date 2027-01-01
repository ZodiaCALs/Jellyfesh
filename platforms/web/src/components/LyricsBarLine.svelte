<script lang="ts">
  // One lyric line in one row (the lyrics bar, the mini player, the Artwork layout and Desktop
  // Lyrics): its words light from the start edge in the highlight colour as they are sung, over the
  // unsung ink, and rise and swell as in the Lyrics pane (LyricWords.svelte). A line without
  // word timing, and any line that lights whole (Word by Word off, or less movement asked for), shows in the
  // sung colour. An instrumental the lyrics mark shows as dots, and in a long pause the
  // line dims, both as in the Lyrics pane (the core's places). Too long for the row, it ends with
  // an ellipsis.
  import { wordLight } from '../lib/drawing/wordLight';
  import { useApp, type App } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import type { LyricsBarClock } from '../lib/state/lyricsBar.svelte';
  import { lyricsFace } from '../lib/state/look.svelte';
  import LyricWords from './LyricWords.svelte';

  let {
    clock,
    app = useApp(),
    next = false,
  }: {
    clock: LyricsBarClock;
    /** The app, in a window of its own, which has no context. */
    app?: App;
    /** The line after the one the clock is on, unsung. */
    next?: boolean;
  } = $props();

  const line = $derived(next ? clock.next : clock.line);
  const dots = $derived(!next && clock.bar.dots);
  const light = $derived(wordLight(app.settings.value, app.theme.movement));
  const words = $derived(
    line !== null &&
      !next &&
      light.light !== 'line' &&
      clock.lyrics?.doc.timing === 'word' &&
      line.words.length > 0 &&
      clock.bar.words.length === line.words.length,
  );
  const timeline = $derived(clock.lyrics?.timeline);
  const first = $derived(clock.bar.line === null ? 0 : (timeline?.word_offsets[clock.bar.line] ?? 0));
</script>

{#if line}
  <span
    class="bar-line"
    class:sung={!next && !words}
    class:next
    class:dim={!next && !clock.bar.current}
    dir={line.direction}
    lang={clock.lyrics?.doc.language ?? undefined}
  >
    {#if dots}
      <span role="img" aria-label={t('Instrumental')}>• • •</span>
    {:else if words}
      <LyricWords
        {line}
        {light}
        font={lyricsFace(app.look.value)}
        sung={{ word: clock.word, progress: clock.progress, remainingMs: clock.remainingMs, running: clock.running, parity: clock.parity }}
        held={(word) => timeline?.word_held[first + word] ?? false}
        lengthOf={(word) => (timeline ? timeline.word_ends[first + word] - timeline.word_starts[first + word] : 0)}
      />
    {:else}
      {line.text}
    {/if}
  </span>
{/if}

<style>
  /* The lyrics' own font and weight, as in the Lyrics pane (the line after it is as heavy as its place
     says). */
  .bar-line {
    --lyrics-lit: var(--jf-lyrics-highlight, var(--jf-ink-90));
    --lyrics-unsung: var(--jf-ink-70);
    display: block;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--jf-lyrics-font);
    font-weight: var(--jf-lyrics-line-weight);
    color: var(--jf-ink-70);
    transition: opacity var(--jf-motion-dur-2) var(--jf-motion-ease-fluid);
  }
  .bar-line.sung {
    color: var(--jf-lyrics-highlight, var(--jf-ink-90));
  }
  .bar-line.next {
    font-weight: inherit;
    color: var(--jf-ink-50, var(--jf-ink-70));
  }
  /* A long pause: the line is over, and the next one is far off. */
  .bar-line.dim {
    opacity: var(--jf-lyrics-dim-sung, 0.38);
  }
</style>
