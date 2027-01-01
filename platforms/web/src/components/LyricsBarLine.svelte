<script lang="ts">
  // One lyric line in one row (the lyrics bar, the mini player, the Artwork layout and Desktop
  // Lyrics): its words fill from the start edge in the highlight colour as they are sung, over the
  // unsung ink; the word being sung sweeps as a CSS animation (jf-sweep-*, app.css). A line without
  // word timing, a right-to-left line, and any line under Reduce Motion show whole in the sung
  // colour, as in the apps. An instrumental the lyrics mark shows as dots, and in a long pause the
  // line dims, both as in the Lyrics pane (the core's places). Too long for the row, it ends with
  // an ellipsis.
  import { lyricPieces } from '../lib/drawing/lyricPieces';
  import { t } from '../lib/i18n/index.svelte';
  import { type LyricsBarClock, sweepOf } from '../lib/state/lyricsBar.svelte';

  let {
    clock,
    reduced,
    next = false,
  }: {
    clock: LyricsBarClock;
    reduced: boolean;
    /** The line after the one the clock is on, unsung. */
    next?: boolean;
  } = $props();

  const line = $derived(next ? clock.next : clock.line);
  const dots = $derived(!next && clock.bar.dots);
  const words = $derived(
    line &&
      !next &&
      !reduced &&
      clock.lyrics?.doc.timing === 'word' &&
      line.direction !== 'rtl' &&
      line.words.length > 0 &&
      clock.bar.words.length === line.words.length
      ? clock.bar.words
      : null,
  );
  const sweep = $derived(words ? sweepOf(words) : null);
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
    {:else if sweep}
      {#each lyricPieces(line) as piece, p (p)}
        {@const current = piece.timed && piece.word === sweep.word}
        {@const lit = piece.word < sweep.word || (piece.word === sweep.word && sweep.progress >= 1)}
        {@const moving = current && !lit && clock.running && clock.remainingMs > 0}
        <span
          class="word"
          style:--from={(lit ? 1 : current ? sweep.progress : 0).toFixed(3)}
          style:--ms="{Math.round(clock.remainingMs)}ms"
          style:animation-name={moving ? `jf-sweep-${clock.parity % 2}` : 'none'}>{piece.text}</span
        >
      {/each}
    {:else}
      {line.text}
    {/if}
  </span>
{/if}

<style>
  /* The lyrics' own font and weight, as in the Lyrics pane (the line after it is as heavy as its place
     says). */
  .bar-line {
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
  /* As the Lyrics pane's words: the sung layer is the highlight colour, with Gradual Change's edge. */
  .word {
    color: transparent;
    background-image:
      linear-gradient(90deg, var(--jf-lyrics-highlight, var(--jf-ink-90)) calc(100% - var(--lyrics-edge)), transparent 100%),
      linear-gradient(var(--jf-ink-70), var(--jf-ink-70));
    background-repeat: no-repeat;
    background-size:
      calc((100% + var(--lyrics-edge)) * var(--from)) 100%,
      100% 100%;
    -webkit-background-clip: text;
    background-clip: text;
    animation-duration: var(--ms);
    animation-timing-function: linear;
    animation-fill-mode: forwards;
  }
</style>
