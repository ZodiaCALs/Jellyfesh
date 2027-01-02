<script lang="ts">
  // The mini player's window (ADR-0026 §4, ADR-0049; docs/ui.md, "The mini player"), drawn into a
  // Document Picture-in-Picture window by MiniPlayerWindow, in one of three layouts: Card, the cover with
  // the lines and the buttons beside it; Cover, the cover alone, whose lines and buttons show over a dark
  // veil at its foot while the pointer is on the window or the keyboard's focus in it; Bar, one thin row.
  // Every length is the core's (`mini_window`), for the size the window has: nothing here has a number of
  // its own for them. The window's corners are the browser's.
  //
  // The line being sung (word by word, with timed lyrics; Show Lyrics Line) has a row of its own where
  // there is room for three, and else the artist's. A click on the cover opens Jellyfesh, in the Cover
  // layout a double click. Close always shows. A secondary click, a long press or the menu key opens the
  // window's menu (MiniMenu.svelte).
  //
  // Nothing runs per frame: the progress line moves by device pixels and the lyric line at the next word,
  // and both sleep while the window is hidden.
  import { untrack } from 'svelte';
  import Icon from '../components/Icon.svelte';
  import LyricsBarLine from '../components/LyricsBarLine.svelte';
  import PlayGlyph from '../components/PlayGlyph.svelte';
  import { anew } from '../lib/anew.svelte';
  import type { App } from '../lib/app';
  import { nextDrawUs } from '../lib/drawing/steps';
  import { Ticker } from '../lib/drawing/ticker';
  import { t } from '../lib/i18n/index.svelte';
  import { comes, notePress, plan, turns } from '../lib/motion';
  import { focusPage } from '../lib/pip';
  import { LyricsBarClock, timedLyrics } from '../lib/state/lyricsBar.svelte';
  import MiniMenu from './MiniMenu.svelte';

  let { app, win, onclose }: { app: App; win: Window; onclose: () => void } = $props();
  // The window is made for one app and closed with it.
  // svelte-ignore state_referenced_locally
  const { player, theme, miniPlayer } = app;
  const hidden = () => win.document.visibilityState === 'hidden';
  const row = $derived(player.current);
  const w = $derived(miniPlayer.drawn ?? app.look.value.mini_window);
  const title = $derived(row?.title ?? t('Nothing Playing'));
  const artist = $derived(row ? (row.artist ?? t('Unknown Artist')) : t('Pick a song, an album or a playlist.'));

  // The progress line.
  let fraction = $state(0);
  let line: HTMLSpanElement | undefined = $state();
  let width = $state(0);
  const ticker = new Ticker((us) => {
    const duration = player.durationMs;
    if (!duration) {
      fraction = 0;
      return null;
    }
    const durationUs = BigInt(Math.round(duration * 1000));
    fraction = Math.min(1, Number(us) / Number(durationUs));
    return nextDrawUs(us, durationUs, width, win.devicePixelRatio, false);
  }, hidden);
  $effect(() => {
    const anchor = player.anchor;
    untrack(() => ticker.set(anchor));
  });
  $effect(() => {
    void player.durationMs;
    void width;
    untrack(() => ticker.tick());
  });
  $effect(() => {
    const element = line;
    if (!element) return;
    const observer = new ResizeObserver((entries) => {
      width = entries[entries.length - 1].contentRect.width;
    });
    observer.observe(element);
    return () => observer.disconnect();
  });

  // The line being sung, with timed lyrics, where the window has a place for it.
  const clock = new LyricsBarClock(hidden);
  const lyrics = $derived(w.lyrics && player.lyrics.status === 'ready' ? timedLyrics(player.lyrics.lyrics) : null);
  $effect(() => {
    const followed = lyrics;
    const anchor = player.anchor;
    untrack(() => clock.set(followed, anchor));
  });

  $effect(() => {
    const wake = () => {
      ticker.tick();
      clock.wake();
    };
    win.document.addEventListener('visibilitychange', wake);
    return () => {
      win.document.removeEventListener('visibilitychange', wake);
      ticker.destroy();
      clock.destroy();
    };
  });
  $effect(() => {
    win.document.title = row ? row.title : t('Mini Player');
  });

  // The next song's cover and names come from the side it is on, as in the player bar (src/lib/motion.ts).
  const song = anew(() => row?.uid);
  const cover = anew(() => theme.artwork);
  const way = () => player.way;
  const art = turns((p) => p.song.cover, way);
  const name = turns((p) => p.song.names, way);
  const under = turns((p) => p.song.names, way);

  let menu = $state(false);
  /** Where the focus was when the menu opened. */
  let before: HTMLElement | null = null;
  function openMenu(event: Event) {
    event.preventDefault();
    if (menu) return;
    before = win.document.activeElement as HTMLElement | null;
    menu = true;
  }
  function closeMenu() {
    menu = false;
    const to = before;
    // Once the window under the menu can take the focus again.
    requestAnimationFrame(() => to?.focus());
  }

  /** The drawings fill three quarters of their boxes (controls.css). */
  const box = (drawn: number) => Math.round((drawn * 4) / 3);
</script>

{#snippet picture()}
  {#each cover.shown.is ? [cover.shown] : [] as picture (picture)}
    <img src={picture.is} alt="" decoding="sync" referrerpolicy="no-referrer" draggable="false" use:art.enters out:art.goes />
  {:else}
    <span class="placeholder" aria-hidden="true"><Icon name="note" size={Math.round(w.cover * 0.36)} /></span>
  {/each}
{/snippet}

{#snippet lines()}
  <div class="lines">
    {#if w.lines === 'one'}
      <p class="title">
        {#key song.shown}<span class="said" use:name.enters out:name.goes>{title}<span class="by">{` · ${artist}`}</span></span>{/key}
      </p>
    {:else}
      <p class="title">{#key song.shown}<span class="said" use:name.enters out:name.goes>{title}</span>{/key}</p>
      {#if lyrics && w.lines === 'two' && clock.line}
        <p class="lyric second"><LyricsBarLine {clock} {app} /></p>
      {:else}
        <p class="artist second">{#key song.shown}<span class="said" use:under.enters out:under.goes>{artist}</span>{/key}</p>
      {/if}
      <!-- Its row is there from the start of a song with timed lyrics, so nothing moves when the first
           line begins. -->
      {#if lyrics && w.lines === 'three'}
        <p class="lyric"><LyricsBarLine {clock} {app} /></p>
      {/if}
    {/if}
  </div>
{/snippet}

{#snippet buttons()}
  <div class="controls">
    {@render skip('previous', t('Previous'), () => player.previous())}
    <button
      class="play-button"
      style:--size="{w.play}px"
      aria-label={player.playing ? t('Pause') : t('Play')}
      title={t('Play or pause')}
      disabled={!row}
      onclick={() => player.toggle()}
    >
      <PlayGlyph playing={player.playing} size={box(w.glyph)} />
    </button>
    {@render skip('next', t('Next'), () => player.next())}
  </div>
{/snippet}

{#snippet skip(icon: string, name: string, act: () => void)}
  <button
    class="icon-button in-mini"
    style:--size="{w.skip}px"
    style:--glyph="{box(w.glyph)}px"
    aria-label={name}
    title={name}
    disabled={!row}
    onclick={act}
  >
    <Icon name={icon} />
  </button>
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="window"
  role="region"
  aria-label={t('Mini Player')}
  oncontextmenu={openMenu}
  onclickcapture={notePress}
  style:--width="{w.width}px"
  style:--height="{w.height}px"
  style:--padding="{w.padding}px"
  style:--end-padding="{w.end_padding}px"
  style:--inset="{w.inset}px"
  style:--cover="{w.cover}px"
  style:--cover-corner="{w.cover_corner}px"
  style:--gap="{w.gap}px"
  style:--title="{w.title}px"
  style:--second="{w.second}px"
  style:--lyric="{w.lyric}px"
  style:--close="{w.close}px"
  style:--line="{w.progress_width}px"
  style:--line-inset="{w.progress_inset}px"
>
  <div class="mini {w.layout}-layout" inert={menu} use:comes={plan().window}>
    {#if w.layout === 'cover'}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="cover" ondblclick={focusPage}>{@render picture()}</div>
      <div class="over">{@render lines()}{@render buttons()}</div>
    {:else}
      <button class="cover" aria-label={t('Open Jellyfesh')} title={t('Open Jellyfesh')} onclick={focusPage}>{@render picture()}</button>
      {#if w.layout === 'card'}
        <div class="side">{@render lines()}{@render buttons()}</div>
      {:else}
        {@render lines()}{@render buttons()}
      {/if}
    {/if}
    <span class="progress" bind:this={line} aria-hidden="true">
      <span class="played" style:translate="{(fraction - 1) * 100}% 0"></span>
    </span>
    <button
      class="icon-button in-mini close"
      class:on-cover={w.layout === 'cover'}
      style:--size="{w.close}px"
      style:--glyph="14px"
      aria-label={t('Close Mini Player')}
      title={t('Close Mini Player')}
      onclick={onclose}
    >
      <Icon name="close" />
    </button>
  </div>
  {#if menu}<MiniMenu {app} onopen={focusPage} onquit={onclose} onclose={closeMenu} />{/if}
</div>

<style>
  /* What the browser's window has beyond the size the layout can have stays empty around it. */
  .window {
    position: relative;
    display: grid;
    place-items: center;
    height: 100%;
    overflow: hidden;
    background: var(--jf-cloud);
  }
  .mini {
    position: relative;
    box-sizing: border-box;
    display: flex;
    gap: var(--gap);
    width: var(--width);
    height: var(--height);
    padding: var(--padding) var(--end-padding) 0 var(--padding);
  }
  .bar-layout {
    align-items: center;
    padding-block: 0;
  }
  .cover {
    position: relative;
    flex: none;
    width: var(--cover);
    height: var(--cover);
    padding: 0;
    overflow: hidden;
    border: 0;
    border-radius: var(--cover-corner);
    background: linear-gradient(135deg, var(--jf-aurora-1), var(--jf-aurora-2));
  }
  button.cover {
    cursor: pointer;
    box-shadow:
      inset 0 0 0 1px var(--jf-line-soft),
      var(--jf-elevation-shadow-1);
  }
  button.cover:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .cover img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .placeholder {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    color: var(--jf-ink-30);
  }
  /* Beside the cover, as high as it: the lines at its top, the buttons at its foot. */
  .side {
    display: flex;
    flex: 1;
    flex-direction: column;
    justify-content: space-between;
    min-width: 0;
    height: var(--cover);
  }
  .lines {
    min-width: 0;
  }
  .bar-layout .lines {
    flex: 1;
  }
  p {
    position: relative;
    margin: 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .said {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* The last song's, as it goes. */
  .said[inert] {
    position: absolute;
    inset: 0;
  }
  .title {
    font-size: calc(var(--title) * var(--jf-text-scale, 1));
    line-height: 1.2;
    font-weight: 600;
    color: var(--jf-ink-90);
  }
  /* The title keeps clear of Close in the corner. */
  .card-layout .title {
    padding-inline-end: max(0px, calc(var(--jf-space-s3) + var(--close) - var(--end-padding)));
  }
  .artist,
  .by {
    font-size: calc(var(--second) * var(--jf-text-scale, 1));
    font-weight: 400;
    color: var(--jf-ink-70);
  }
  .second {
    line-height: 1.2;
  }
  .lyric {
    font-size: calc(var(--lyric) * var(--jf-text-scale, 1));
  }
  .lyric:not(.second) {
    min-height: 1.35em;
    line-height: 1.35;
  }
  .controls {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--jf-space-s1);
  }
  .controls .icon-button {
    color: var(--jf-ink-90);
  }
  .close {
    position: absolute;
    top: var(--jf-space-s2);
    inset-inline-end: var(--jf-space-s2);
  }
  .bar-layout .close {
    top: calc(50% - var(--close) / 2);
    inset-inline-end: calc(var(--end-padding) - var(--close) - 4px);
  }
  /* The progress: a straight line along the bottom edge, inset from its corners. */
  .progress {
    position: absolute;
    bottom: 2px;
    inset-inline: var(--line-inset);
    height: var(--line);
    overflow: hidden;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-ink-10);
  }
  .played {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: var(--jf-ink-70);
  }

  /* Cover: the window is the cover, to its corners, which are the browser's. What lies over it is white on
     a dark veil in every theme. */
  .cover-layout {
    padding: 0;
  }
  .cover-layout .cover {
    border-radius: 0;
  }
  .over {
    position: absolute;
    inset: auto 0 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: calc(var(--inset) / 2);
    padding: calc(var(--inset) * 3) var(--inset) var(--inset);
    background: linear-gradient(
      to top,
      rgb(0 0 0 / var(--jf-mini-window-scrim)) calc(100% - var(--inset) * 3),
      transparent
    );
    text-align: center;
    opacity: 0;
    transition: opacity var(--jf-mini-window-controls) var(--jf-motion-ease-fluid);
  }
  .over .lines {
    max-width: 100%;
  }
  .over :is(.title, .artist, .icon-button) {
    color: #fff;
  }
  .over .artist {
    opacity: 0.8;
  }
  .cover-layout:is(:hover, :has(:focus-visible)) .over {
    opacity: 1;
  }
  .cover-layout .close {
    top: var(--inset);
    inset-inline-end: var(--inset);
  }
  .cover-layout .progress {
    background: rgb(255 255 255 / 0.3);
  }
  .cover-layout .played {
    background: #fff;
  }
</style>
