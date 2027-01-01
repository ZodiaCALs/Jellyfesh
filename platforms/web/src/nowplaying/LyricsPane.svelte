<script lang="ts">
  // Lyrics that follow the song: the active line sits at lyrics.anchor-position (38 %) of the pane,
  // its words light up as they are sung, with the translation and romanization under each line
  // when the lyrics have them and the person wants them. Redrawn only when a line or word changes
  // (the core's next_change); a sweeping word is a CSS animation, so nothing runs per frame
  // otherwise.
  //
  // After Apple Music (v0.0.4; Luminous v0.0.6): when the line changes, the lines move up in a
  // cascade. The pane jumps to its new scroll position, every line on screen is put back where it
  // was drawn with a translate, and CSS transitions (dur-3 Fluid) bring them home, each line
  // lyrics.stagger (40 ms) after the one above (a per-line transition-delay). Lines are
  // lyrics.line (40 px bold where the pane is wide, line height 1.18); the active line is ink-90,
  // the others fade to lyrics.ink-inactive (sung ones ink-30) through opacity alone. Lines stay
  // crisp (ADR-0038): every line keeps its size, and nothing is blurred, scaled or glows. Size and
  // alignment follow the settings. Reduced motion: lines jump, and the whole line lights at once.
  //
  // A line keeps its layout while it is sung (v0.1.2): it is drawn from the same pieces before,
  // while and after (lyricPieces), so only colours change, and every line has its real height at
  // all times, so nothing above the active line can push it. Between two lines the line just sung
  // stays the active one; it dims only in a long pause, or while the lyrics mark an instrumental,
  // shown as dots: the core's places say which (lyricCursor's `place`).
  //
  // Gradual Change (ADR-0051, on unless turned off): a line's colours take 600 ms to become the active
  // one's and to stop being them, the sung part of a word ends softly, and the lines fade out over more
  // of the pane at its top and bottom (app.css, data-lyrics). So that nothing jumps, the line just left
  // is drawn as it stood, with what was sung of it, while its colours change.
  //
  // Every timed line, its translation and romanization included, is one button that plays from it
  // and brings the list back to it. Its text can be selected, so a drag is no click. Lyrics without
  // times are plain text.
  import { tick, untrack } from 'svelte';
  import { useApp } from '../lib/app';
  import type { Line, Lyrics } from '../lib/core/types';
  import { cascadeStep } from '../lib/drawing/cascade';
  import { cursor, isSung, type LineKind, nextChange, type Place, place as placeAt, wordsOver } from '../lib/drawing/lyricCursor';
  import type { PlaybackAnchor } from '../lib/drawing/displayClock';
  import { isTall, type LyricPiece, lyricPieces } from '../lib/drawing/lyricPieces';
  import { Ticker } from '../lib/drawing/ticker';
  import { t } from '../lib/i18n/index.svelte';
  import MakeLyrics from './MakeLyrics.svelte';

  // `made`: AI Lyrics made these, with this engine ("Made by AI Lyrics · {engine}" under the last
  // line); plain lyrics offer Time These Lyrics there.
  let { lyrics, anchor, made = null }: { lyrics: Lyrics; anchor: PlaybackAnchor; made?: string | null } = $props();
  const app = useApp();

  /** Where the lyrics stay, and whether that line is the active one; `drawnAt`: when (ms). */
  let place = $state.raw<Place>({ line: null, current: false });
  let drawnAt = $state(0);
  let activeWord = $state<number | null>(null);
  let progress = $state(0);
  let remainingMs = $state(0);
  let running = $state(false);
  let parity = $state(0);
  /** The line that was the active one before, with how many of its words were over and how much of the
   *  next one was sung: it is drawn so while its colours change, and after that nobody can tell. */
  let left = $state.raw<{ line: number; over: number; progress: number } | null>(null);
  /** The anchor the last drawing was for: with another one the song did not just go on. */
  let drawnFor: PlaybackAnchor | null = null;
  let pane: HTMLDivElement | undefined = $state();
  /** When the person last scrolled by hand; the list follows again FOLLOW_AFTER_MS later. */
  let userScrolledAt = Number.NEGATIVE_INFINITY;
  const FOLLOW_AFTER_MS = 4000;
  /** The first follow after the lyrics appear jumps; later ones cascade. */
  let settled = false;

  const reduced = $derived(app.theme.reducedMotion);
  const synced = $derived(lyrics.synced && lyrics.doc.timing !== 'unsynced');
  const wordTimed = $derived(lyrics.doc.timing === 'word');
  /** The song's lines. They stay the same when its length comes to be known, which only changes the
   *  timeline. */
  const doc = $derived(lyrics.doc);
  const translation = $derived(
    app.settings.value.show_translation ? lyrics.doc.tracks.find((tr) => tr.kind === 'translation') : undefined,
  );
  const romanization = $derived(
    app.settings.value.show_romanization ? lyrics.doc.tracks.find((tr) => tr.kind === 'romanization') : undefined,
  );
  /** Lyrics Size: every line's text, its translation and its romanization multiply by it. */
  const size = $derived(app.settings.value.lyrics_scale);
  const align = $derived(app.settings.value.lyrics_align);

  const ticker = new Ticker((us, isRunning) => {
    const tl = lyrics.timeline;
    const ms = Number(us / 1000n);
    const at = cursor(tl, ms);
    const now = placeAt(tl, ms);
    const moved = now.line !== place.line;
    if (place.current && place.line !== null && (moved || !now.current)) {
      const over = drawnFor === anchor ? wordsOver(tl, place.line, ms) : (activeWord ?? 0) + (progress >= 1 ? 1 : 0);
      left = { line: place.line, over, progress: drawnFor === anchor || progress >= 1 ? 0 : progress };
    }
    drawnFor = anchor;
    place = now;
    drawnAt = ms;
    running = isRunning;
    if (at.line === now.line) {
      activeWord = at.word;
      progress = at.wordProgress;
    } else {
      // Between two lines: every word of the line just sung is over.
      activeWord = now.line === null ? null : lyrics.doc.lines[now.line].words.length;
      progress = 0;
    }
    // How long the current word still sweeps.
    if (at.line !== null && at.line === now.line && at.word !== null) {
      const index = tl.word_offsets[at.line] + at.word;
      remainingMs = Math.max(0, (tl.word_ends[index] ?? ms) - ms) / (anchor.rate > 0 ? anchor.rate : 1);
    } else {
      remainingMs = 0;
    }
    parity += 1;
    if (moved) queueMicrotask(() => follow());
    const next = nextChange(tl, ms);
    return next === null ? null : BigInt(next) * 1000n;
  });

  // Redraw for a new anchor or new lyrics; the drawing itself reads state, so it runs untracked.
  $effect(() => {
    const current = anchor;
    const on = synced;
    void lyrics;
    untrack(() => {
      if (on) ticker.set(current);
      else place = { line: null, current: false };
    });
  });
  $effect(() => () => ticker.destroy());
  // New lyrics start with a jump to their line, or to their start.
  $effect(() => {
    const on = synced;
    void doc;
    left = null;
    settled = false;
    userScrolledAt = Number.NEGATIVE_INFINITY;
    untrack(() => {
      if (on) void tick().then(() => follow(false));
      else if (pane) pane.scrollTop = 0;
    });
  });
  // Another size, alignment or look, and a translation or romanization shown or hidden, move every
  // line: put the active one back in place at once.
  $effect(() => {
    void size;
    void align;
    void app.look.value;
    void translation;
    void romanization;
    untrack(() => void tick().then(() => follow(false)));
  });
  // So does another size of the pane.
  $effect(() => {
    const element = pane;
    if (!element) return;
    let width = element.clientWidth;
    let height = element.clientHeight;
    const observer = new ResizeObserver(() => {
      if (element.clientWidth === width && element.clientHeight === height) return;
      width = element.clientWidth;
      height = element.clientHeight;
      follow(false);
    });
    observer.observe(element);
    return () => observer.disconnect();
  });

  /** The lyrics.anchor-position token: where the active line's middle sits in the pane. */
  function anchorAt(element: HTMLElement): number {
    const value = Number.parseFloat(getComputedStyle(element).getPropertyValue('--jf-lyrics-anchor-position'));
    return Number.isFinite(value) ? value : 0.38;
  }

  /** How far a line is drawn from its place now (still moving in a cascade), px. */
  function offsetOf(element: HTMLElement): number {
    const translate = getComputedStyle(element).translate;
    if (!translate || translate === 'none') return 0;
    const parts = translate.split(' ');
    return parts.length > 1 ? Number.parseFloat(parts[1]) || 0 : 0;
  }

  /**
   * Keeps the active line at the anchor position (before the first one, the lyrics at their start),
   * unless the person scrolled a moment ago: a cascade when `animate`, motion is allowed and the
   * move is shorter than the pane; else a jump.
   */
  function follow(animate = true) {
    if (!pane || !synced) return;
    if (performance.now() - userScrolledAt < FOLLOW_AFTER_MS) return;
    const height = pane.clientHeight;
    const most = Math.max(0, pane.scrollHeight - height);
    let target = 0;
    if (place.line !== null) {
      const line = pane.querySelector<HTMLElement>(`[data-line="${place.line}"]`);
      if (!line) return;
      target = Math.min(most, Math.max(0, line.offsetTop + line.offsetHeight / 2 - height * anchorAt(pane)));
    }
    const from = pane.scrollTop;
    const lines = [...pane.querySelectorAll<HTMLElement>('.line')];
    if (!animate || !settled || reduced || Math.abs(target - from) > height) {
      settled = true;
      for (const element of lines) element.style.removeProperty('--dy');
      if (Math.abs(target - from) >= 1) pane.scrollTop = target;
      return;
    }
    if (Math.abs(target - from) < 1) return;
    // The lines on screen before or after the move.
    const top = Math.min(from, target) - 64;
    const bottom = Math.max(from, target) + height + 64;
    const moving = lines.filter((element) => element.offsetTop + element.offsetHeight >= top && element.offsetTop <= bottom);
    const drawn = moving.map(offsetOf);
    pane.scrollTop = target;
    const moved = pane.scrollTop - from;
    // First each line goes back to where it was drawn, without a transition...
    moving.forEach((element, index) => {
      element.classList.add('jump');
      element.style.setProperty('--dy', `${(drawn[index] + moved).toFixed(2)}px`);
    });
    void pane.offsetHeight;
    // ...then home, each a stagger after the line above it.
    const active = place.line;
    for (const element of moving) {
      element.style.setProperty('--k', String(cascadeStep(Number(element.dataset.line), active)));
      element.classList.remove('jump');
      element.style.setProperty('--dy', '0px');
    }
  }

  /** What pressing a line does, for screen readers. */
  const hint = `line-${Math.random().toString(36).slice(2, 8)}`;
  /** Where the pointer went down on a line, to tell a click from a drag that selects text. */
  let pressed: { x: number; y: number } | null = null;
  /** How far a click may slip, px. */
  const CLICK_SLIP = 6;

  /** Plays from `line`, and brings the list back to it if the person had scrolled away. */
  function jumpTo(event: MouseEvent & { currentTarget: HTMLElement }, line: Line) {
    if (line.start_ms === null) return;
    // 0 for Enter, Space and a screen reader's press.
    if (event.detail > 0) {
      const from = pressed;
      pressed = null;
      // The second click of two selects a word; the first one jumped.
      if (event.detail > 1 || event.shiftKey) return;
      if (from && Math.hypot(event.clientX - from.x, event.clientY - from.y) > CLICK_SLIP) return;
      // Nothing stays selected from a slip, and Space plays and pauses again instead of pressing
      // the line a second time.
      getSelection()?.empty();
      event.currentTarget.blur();
    }
    userScrolledAt = Number.NEGATIVE_INFINITY;
    app.player.seek(line.start_ms);
    if (!app.player.playing) app.player.play();
    // The list follows when the line changes; it comes back to the line already sung too.
    void tick().then(() => follow());
  }

  /** Whether word `w` of the active line is over (-1, the text before the first one, always is; with
   *  reduced motion the whole line is lit). */
  function isOver(w: number): boolean {
    return w < 0 || reduced || (activeWord !== null && (w < activeWord || (w === activeWord && progress >= 1)));
  }

  /** How much of a piece of the line just left was sung, 0 to 1. */
  function leftOf(piece: LyricPiece): number {
    if (!left || piece.word < left.over || reduced) return 1;
    return piece.timed && piece.word === left.over ? left.progress : 0;
  }

  function aux(track: typeof translation, line: Line): string | null {
    return track?.lines[String(line.id)]?.text ?? null;
  }
</script>

<!-- Scrolling by hand (wheel, touch or keys on the region) pauses the follow for a moment. Lyrics
     without times have no line to focus, so the region itself takes the focus and the keys. -->
<!-- svelte-ignore a11y_no_static_element_interactions, a11y_no_noninteractive_tabindex -->
<div
  class="lyrics"
  class:synced
  class:reduced
  class:center={align === 'center'}
  style:--size={size}
  tabindex={synced ? undefined : 0}
  bind:this={pane}
  onwheel={() => (userScrolledAt = performance.now())}
  ontouchmove={() => (userScrolledAt = performance.now())}
  onkeydown={(event) => {
    if (['ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End', 'Tab'].includes(event.key)) userScrolledAt = performance.now();
  }}
>
  <div class="spacer top" aria-hidden="true"></div>
  {#if synced}<span class="sr-only" id={hint}>{t('Play from this line')}</span>{/if}
  {#each lyrics.doc.lines as line, index (line.id)}
    {@const kind = synced ? lyrics.timeline.line_kinds[index] : 'Words'}
    {#if kind !== 'End'}
      {@const active = synced && place.current && index === place.line}
      {@const leaving = synced && !active && index === left?.line}
      <div
        class="line"
        class:active
        class:leaving
        class:sung={synced && isSung(lyrics.timeline, place, index, drawnAt)}
        class:end={line.agent === 'v2'}
        class:rtl={line.direction === 'rtl'}
        class:tall={isTall(line.text, lyrics.doc.language)}
        data-line={index}
      >
        {#if synced && line.start_ms !== null}
          <button
            class="hit"
            aria-current={active ? 'true' : undefined}
            aria-label={kind === 'Dots' ? t('Instrumental') : undefined}
            aria-describedby={hint}
            onpointerdown={(event) => (pressed = { x: event.clientX, y: event.clientY })}
            onclick={(event) => jumpTo(event, line)}
          >
            {@render content(line, kind, active, leaving)}
          </button>
        {:else}
          <div class="hit">{@render content(line, kind, active, leaving)}</div>
        {/if}
      </div>
    {/if}
  {/each}
  <div class="spacer bottom" aria-hidden="true"></div>
  {#if made}
    <p class="credit">{t('Made by AI Lyrics · {engine}', { engine: made })}</p>
  {:else if lyrics.doc.source.origin || lyrics.doc.metadata.by}
    <p class="credit">{lyrics.doc.source.origin ?? lyrics.doc.metadata.by}</p>
  {/if}
  {#if !synced && !made && app.player.current}
    <div class="time-these"><MakeLyrics row={app.player.current} text={lyrics.doc.lines.map((l) => l.text).join('\n')} /></div>
  {/if}
</div>

<!-- A line's text, with its background vocals, romanization and translation under it. -->
{#snippet content(line: Line, kind: LineKind, active: boolean, leaving: boolean)}
  {@const translated = aux(translation, line)}
  {@const romanized = aux(romanization, line)}
  <span class="ink">
    {#if kind === 'Dots'}
      <span class="text">• • •</span>
    {:else}
      <span class="text" dir={line.direction} lang={lyrics.doc.language ?? undefined}
        >{#if wordTimed}{#each lyricPieces(line) as piece, p (p)}{#if piece.text === ' '}{piece.text}{:else}{@render word(
                piece,
                active,
                leaving,
              )}{/if}{/each}{:else}{line.text}{/if}</span
      >
    {/if}
    {#if line.background.length}
      <span class="background" dir={line.direction} lang={lyrics.doc.language ?? undefined}
        >{line.background.map((w) => w.text + (w.joins_next ? '' : ' ')).join('')}</span
      >
    {/if}
    {#if romanized}<span class="aux romanization" lang="{lyrics.doc.language ?? 'und'}-Latn">{romanized}</span>{/if}
    {#if translated}<span class="aux translation" lang={translation?.language ?? undefined}>{translated}</span>{/if}
  </span>
{/snippet}

<!-- A word (or untimed text) of a word-timed line: while its line is the active one, sung, still to
     come or filling now; in the line just left, as it stood. -->
{#snippet word(piece: LyricPiece, active: boolean, leaving: boolean)}
  {@const sung = active && isOver(piece.word)}
  {@const current = active && !sung && piece.timed && piece.word === activeWord}
  {@const sweeping = current && running && !reduced && remainingMs > 0}
  <span
    class="word"
    class:layered={active || leaving}
    class:sung
    class:current
    class:sweeping
    style:--from={active ? (sung ? 1 : current ? progress : 0).toFixed(3) : leaving ? leftOf(piece).toFixed(3) : undefined}
    style:--ms={sweeping ? `${Math.round(remainingMs)}ms` : undefined}
    style:animation-name={sweeping ? `jf-sweep-${parity % 2}` : undefined}>{piece.text}</span
  >
{/snippet}

<style>
  .lyrics {
    position: relative;
    height: 100%;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: none;
    /* Room for a line's focus ring beside it. */
    padding: 0 4px;
    outline: none;
    mask-image: linear-gradient(
      to bottom,
      transparent 0,
      black calc(var(--lyrics-fade) * 100%),
      black calc((1 - var(--lyrics-fade)) * 100%),
      transparent 100%
    );
  }
  .lyrics::-webkit-scrollbar {
    display: none;
  }
  .spacer.top {
    height: 30%;
  }
  .spacer.bottom {
    height: 55%;
  }
  .line {
    --dy: 0px;
    --k: 0;
    /* How much of its ink a line shows: all of it while it is the active one. */
    --ink: var(--jf-lyrics-dim, 0.67);
    /* lyrics.line-gap between two lines, less the room above and below their text. */
    margin-bottom: calc(var(--jf-lyrics-line-gap) - 4px);
    translate: 0 var(--dy);
    transition: translate var(--jf-motion-dur-3) var(--jf-motion-ease-fluid) calc(var(--k) * var(--jf-lyrics-stagger));
  }
  /* Put back where it was drawn, before the cascade brings it home. */
  .line:global(.jump) {
    transition: none;
  }
  .line.sung {
    --ink: var(--jf-lyrics-dim-sung, 0.38);
  }
  .line.active,
  .lyrics:not(.synced) .line {
    --ink: 1;
  }
  /* A right-to-left line and what stands under it read from the right, a duet's second voice from
     the other side. */
  .lyrics:not(.center) :is(.line.end, .line.rtl) {
    text-align: right;
  }
  .lyrics:not(.center) .line.end.rtl {
    text-align: left;
  }
  .center .line {
    text-align: center;
  }
  /* The whole line is what a click takes: its text and what stands under it. Its room around the
     text is always there, so pointing at it moves nothing. */
  .hit {
    display: block;
    width: 100%;
    margin: 0;
    padding: 6px 12px;
    border: 0;
    border-radius: var(--jf-radius-r-lg);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: inherit;
    -webkit-user-select: text;
    user-select: text;
    transition: background-color var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
  }
  .ink {
    display: flex;
    flex-direction: column;
    gap: 4px;
    opacity: var(--ink);
    transition: opacity var(--jf-motion-dur-2) var(--jf-motion-ease-fluid);
  }
  /* A line that comes to be the active one, or was: as long as Gradual Change says. The others answer
     the pointer sooner. */
  :is(.active, .leaving) .ink {
    transition-duration: var(--lyrics-change);
  }
  button.hit {
    cursor: pointer;
  }
  /* Pointed at: a soft fill, and the line two fifths of the way to its full ink. A finger has no
     hover (it would stay after a tap), but both show a press. */
  @media (hover: hover) {
    button.hit:hover {
      background: var(--jf-fill-hover);
    }
    button.hit:hover .ink {
      opacity: calc(var(--ink) + (1 - var(--ink)) * 0.4);
    }
  }
  button.hit:active {
    background: var(--jf-fill-press);
  }
  .hit:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .ink {
    font-family: var(--jf-lyrics-font);
  }
  .text {
    display: block;
    /* lyrics.line between its fluid ends, by the pane's width (Now Playing's pane is a container). */
    font-size: calc(clamp(var(--jf-lyrics-line-fluid-min), 6.4cqi, var(--jf-lyrics-line-fluid-max)) * var(--size, 1) * var(--jf-text-scale, 1));
    line-height: var(--jf-lyrics-line-line-height);
    font-weight: var(--jf-lyrics-line-weight);
    letter-spacing: -0.02em;
    color: var(--jf-ink-90);
    overflow-wrap: anywhere;
  }
  /* Han, Kana and Hangul need more room between their lines. */
  .tall .text {
    line-height: var(--jf-lyrics-line-cjk-line-height);
  }
  /* The active line's own colours: the sung part ink-90 (or the look's highlight), the rest ink-70. A
     line comes to them, and goes from them, over as long as its ink takes; the others change with the
     theme at once. */
  .text {
    --lyrics-lit: var(--jf-ink-90);
    --lyrics-unsung: var(--jf-ink-90);
  }
  .active .text {
    --lyrics-lit: var(--jf-lyrics-highlight, var(--jf-ink-90));
    --lyrics-unsung: var(--jf-ink-70);
    color: var(--jf-lyrics-highlight, var(--jf-ink-90));
  }
  :is(.active, .leaving) .text {
    transition-property: color, --lyrics-lit, --lyrics-unsung;
    transition-duration: var(--lyrics-change);
    transition-timing-function: var(--jf-motion-ease-fluid);
  }
  /* With reduced motion only the colours change, over dur-1 (every other transition is instant). */
  .reduced :is(.ink, .text) {
    transition-duration: var(--jf-motion-dur-1) !important;
  }
  .word {
    line-height: inherit;
  }
  /* The sung part of a word lies over the unsung one, and ends in Gradual Change's soft edge, so the
     sweep reads as light moving through the word (app.css, jf-sweep-*). The room above and below only
     lets tall letters keep their tips: it is outside the line's own height. */
  .word.layered {
    --towards: 90deg;
    padding-block: 0.15em;
    color: transparent;
    background-image:
      linear-gradient(var(--towards), var(--lyrics-lit) calc(100% - var(--lyrics-edge)), transparent 100%),
      linear-gradient(var(--lyrics-unsung), var(--lyrics-unsung));
    background-repeat: no-repeat;
    background-size:
      calc((100% + var(--lyrics-edge)) * var(--from)) 100%,
      100% 100%;
    -webkit-background-clip: text;
    background-clip: text;
  }
  /* A right-to-left word fills from its right. */
  .rtl .word.layered {
    --towards: 270deg;
    background-position: 100% 0;
  }
  .active .word.sweeping {
    animation-duration: var(--ms);
    animation-timing-function: linear;
    animation-fill-mode: forwards;
  }
  .background {
    display: block;
    font-size: calc(var(--jf-lyrics-translation-size) * var(--size, 1) * var(--jf-text-scale, 1));
    font-weight: 600;
    color: var(--jf-ink-70);
  }
  .aux {
    display: block;
    color: var(--jf-ink-70);
  }
  .translation {
    font-size: calc(var(--jf-lyrics-translation-size) * var(--size, 1) * var(--jf-text-scale, 1));
    line-height: var(--jf-lyrics-translation-line-height);
    font-weight: var(--jf-lyrics-translation-weight);
  }
  .romanization {
    font-size: calc(var(--jf-lyrics-romanization-size) * var(--size, 1) * var(--jf-text-scale, 1));
    line-height: var(--jf-lyrics-romanization-line-height);
    font-weight: var(--jf-lyrics-romanization-weight);
  }
  .credit {
    margin: 0 12px var(--jf-space-s8);
    font-size: calc(12px * var(--jf-text-scale, 1));
    color: var(--jf-ink-70);
  }
  .time-these {
    margin: 0 12px var(--jf-space-s8);
  }
</style>
