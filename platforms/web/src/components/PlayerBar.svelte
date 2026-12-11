<script lang="ts">
  // The player bar on windows 900 px wide and wider (v0.0.4, after Media Player and Apple Music;
  // Luminous v0.0.6): a floating Veil capsule, player.bar-height (80 px) high with r-2xl corners,
  // over every page, Settings included. In the order every app has (docs/ui.md, "The player bar
  // and the mini player"): the artwork (56 px) and two lines, which open Now Playing; the
  // transport above the seek bar and its times; the quality badge and its menu; Lyrics, Queue, the
  // device button (only while a remote source plays) and the volume; the mini player button (where
  // the browser has picture-in-picture windows) and More. Room for the title (v0.0.10): below
  // 1,100 px of bar the volume folds into its button, which opens it in a popover; narrower, the
  // mini player button steps out (More has Open Mini Player), then Lyrics and Queue (both stay in
  // Now Playing), then the volume button. It bends CMP-02 (one
  // control) on purpose, for desktop use; play stays its only accent fill. The seek bar's clock
  // sleeps while inactive. With Show Lyrics Bar on and timed lyrics, the line being sung fills word
  // by word under the title, instead of the artist, with its translation when Show Translations is
  // on (ADR-0022 §6). While Desktop Lyrics waits for a click (the page opened with it on), Show
  // Desktop Lyrics opens it. The bar takes the rows' heart and links (v0.0.10): the heart follows
  // the two lines, in 32 px of its own, for any song but a dropped file; the second line's artist
  // and album open their pages, while the rest of the artwork and lines opens Now Playing; the
  // lyrics bar's line leaves the links to More. While Radio plays (ADR-0035), its glyph before the
  // quality badge says "Playing from Radio" and opens the queue, and More has Stop Radio.
  import { untrack } from 'svelte';
  import { useApp } from '../lib/app';
  import { miniPlayerEntries, nowPlayingMenu, playingHeart, playingNames } from '../lib/items';
  import { crossfade } from '../lib/motion';
  import { t } from '../lib/i18n/index.svelte';
  import { LyricsBarClock, showsLyricsBar } from '../lib/state/lyricsBar.svelte';
  import { toast } from '../lib/state/toast.svelte';
  import DeviceButton from './DeviceButton.svelte';
  import Icon from './Icon.svelte';
  import LyricsBarLine from './LyricsBarLine.svelte';
  import Menu from './Menu.svelte';
  import QualityMenu from './QualityMenu.svelte';
  import SeekBar from './SeekBar.svelte';
  import Transport from './Transport.svelte';
  import Volume from './Volume.svelte';
  import VolumeButton from './VolumeButton.svelte';

  let { active = true }: { active?: boolean } = $props();
  const app = useApp();
  const { player, nav, theme, settings, desktopLyrics, miniPlayer } = app;
  const row = $derived(player.current);
  const second = $derived(
    player.waitingForPlay
      ? t('Press play to resume')
      : [row?.artist ?? t('Unknown Artist'), row?.album].filter(Boolean).join(' · '),
  );

  /** The rows' heart for the song playing (none for a dropped file). */
  const heart = $derived(row ? (void app.collections.revision, playingHeart(app, row, toast)) : null);

  const lyrics = $derived(player.lyrics.status === 'ready' ? player.lyrics.lyrics : null);
  const showsBar = $derived(showsLyricsBar(settings.value.show_lyrics_bar, lyrics));
  const clock = new LyricsBarClock();
  $effect(() => {
    const timeline = showsBar && lyrics ? lyrics.timeline : null;
    const anchor = player.anchor;
    untrack(() => clock.set(timeline, anchor));
  });
  $effect(() => clock.setActive(active));
  $effect(() => () => clock.destroy());
  const barLine = $derived(
    showsBar && lyrics && !player.waitingForPlay && clock.bar.line !== null ? (lyrics.doc.lines[clock.bar.line] ?? null) : null,
  );
  /** The artist and the album as links, unless the line being sung or "Press play" replaces them. */
  const names = $derived(row && !barLine && !player.waitingForPlay ? (void app.sources.revision, playingNames(app, row)) : null);
  const translation = $derived.by(() => {
    if (!barLine || !lyrics || !settings.value.show_translation) return null;
    return lyrics.doc.tracks.find((track) => track.kind === 'translation')?.lines[String(barLine.id)]?.text ?? null;
  });
</script>

{#if row}
  <div class="bar" role="region" aria-label={t('Now Playing')}>
    <div class="inner glass-veil">
      <div class="first">
        <button class="open" onclick={() => nav.openNowPlaying()} aria-label={t('Open Now Playing')}>
          <span class="art">
            {#each theme.artwork ? [theme.artwork] : [] as url (url)}
              <img src={url} alt="" referrerpolicy="no-referrer" transition:crossfade />
            {/each}
          </span>
          <span class="title">{row.title}</span>
          {#if barLine && lyrics}
            <span class="lyric-line" lang={lyrics.doc.language ?? undefined}>
              <LyricsBarLine line={barLine} {clock} wordTimed={lyrics.doc.timing === 'word'} reduced={theme.reducedMotion} />
            </span>
            {#if translation}<span class="translation">{translation}</span>{/if}
          {:else if !names}
            <span class="second">{second}</span>
          {/if}
        </button>
        {#if names}
          <span class="second names"
            >{@render name(names.artist, names.toArtist)}{#if names.album}{' · '}{@render name(names.album, names.toAlbum)}{/if}</span
          >
        {/if}
        <span class="heart-slot">
          {#if heart}
            <button class="heart" class:on={heart.on} aria-label={heart.label} title={heart.hint} onclick={heart.toggle}>
              <Icon name={heart.on ? 'heart-filled' : 'heart'} size={18} />
            </button>
          {/if}
        </span>
      </div>
      <div class="middle">
        <Transport compact />
        <SeekBar compact anchor={player.anchor} durationMs={player.durationMs} onseek={(ms) => player.seek(ms)} {active} />
      </div>
      <div class="end">
        {#if app.radio.on}
          <button class="tool" aria-label={t('Playing from Radio')} title={t('Playing from Radio')} onclick={() => nav.openNowPlaying('queue')}>
            <Icon name="radio" />
          </button>
        {/if}
        <QualityMenu />
        {#if desktopLyrics.waiting}
          <button class="tool" aria-label={t('Show Desktop Lyrics')} title={t('Show Desktop Lyrics')} onclick={() => void desktopLyrics.show()}>
            <Icon name="external" />
          </button>
        {/if}
        <button class="tool pane" aria-label={t('Lyrics')} title={t('Lyrics')} onclick={() => nav.openNowPlaying('lyrics')}>
          <Icon name="lyrics" />
        </button>
        <button class="tool pane" aria-label={t('Queue')} title={t('Queue')} onclick={() => nav.openNowPlaying('queue')}>
          <Icon name="queue" />
        </button>
        {#if player.remote}<DeviceButton remote={player.remote} onchoose={() => {}} />{/if}
        <span class="volume"><Volume compact /></span>
        <span class="volume-button"><VolumeButton /></span>
        {#if miniPlayer.supported}
          <button
            class="tool mini-player"
            aria-label={miniPlayer.shown ? t('Close Mini Player') : t('Open Mini Player')}
            aria-pressed={miniPlayer.shown}
            title={miniPlayer.shown ? t('Close Mini Player') : t('Open Mini Player')}
            onclick={() => void miniPlayer.toggle()}
          >
            <Icon name="mini-player" />
          </button>
        {/if}
        <Menu items={() => [...nowPlayingMenu(app, row, toast), ...miniPlayerEntries(app)]} label={t('More')} />
      </div>
    </div>
  </div>
{/if}

{#snippet name(text: string, go: (() => void) | null)}
  {#if go}<button class="link" tabindex="-1" onclick={go}>{text}</button>{:else}<span>{text}</span>{/if}
{/snippet}

<style>
  .bar {
    width: 100%;
    max-width: 1280px;
    pointer-events: auto;
    container: bar / inline-size;
  }
  /* The columns share the width in docs/ui.md's order (v0.0.9): the tools keep their own width;
     the title and lines grow to 280 px first (the transport, with nearly all the shrink weight,
     gives way down to its 232 px before they shrink; the title's own weight stays 1, as a sum of
     weights under 1 would leave part of the shortfall unshrunk), then the transport to 340 px,
     then the title takes the rest. A grid gave the transport its 340 px first, leaving the title
     112 px. The heart's 36 px (4 px apart, then 32 px) come on top of the lines' 112–280 px. */
  .inner {
    display: flex;
    align-items: center;
    gap: var(--jf-space-s4);
    height: var(--jf-player-bar-height);
    padding: 0 var(--jf-space-s4) 0 var(--jf-space-s2);
    border-radius: var(--jf-radius-r-2xl);
  }
  /* The first column: the artwork and lines (the button that opens Now Playing, a subgrid), the
     artist and album over its second line, and the heart. */
  .first {
    flex: 1 1 316px;
    min-width: 148px;
    display: grid;
    grid-template-columns: [art] auto [lines] minmax(0, 1fr) [heart] 36px;
    /* The lines in the middle rows, centred by the outer ones. Those start at 0, not auto, so the
       artwork spanning them doesn't grow them before the lines have their height. */
    grid-template-rows: minmax(0, 1fr) auto auto auto minmax(0, 1fr);
    height: 68px;
  }
  .open {
    grid-column: art / heart;
    grid-row: 1 / -1;
    display: grid;
    grid-template-columns: subgrid;
    grid-template-rows: subgrid;
    min-width: 0;
    padding: 0 var(--jf-space-s2) 0 6px;
    border: 0;
    border-radius: var(--jf-radius-r-xl);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: start;
    cursor: pointer;
  }
  .open:hover {
    background: var(--jf-fill-hover);
  }
  .art {
    grid-column: art;
    grid-row: 1 / -1;
    align-self: center;
    width: 56px;
    height: 56px;
    margin-inline-end: var(--jf-space-s3);
    overflow: hidden;
    border-radius: var(--jf-radius-r-lg);
    background: linear-gradient(135deg, var(--jf-aurora-1), var(--jf-aurora-2));
    box-shadow:
      inset 0 0 0 1px var(--jf-line-soft),
      var(--jf-elevation-shadow-1);
  }
  .art {
    position: relative;
  }
  /* A new song's artwork fades in over the last (dur-3 Fluid). */
  .art img {
    position: absolute;
    inset: 0;
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  /* Grows into Now Playing's artwork (src/lib/motion.ts, viewTransition). */
  :global(:root[data-view-transition='now-playing']) .art {
    view-transition-name: np-artwork;
  }
  .title {
    grid-column: lines;
    grid-row: 2;
  }
  .second,
  .lyric-line {
    grid-column: lines;
    grid-row: 3;
    margin-top: 2px;
  }
  .translation {
    grid-column: lines;
    grid-row: 4;
    margin-top: 2px;
  }
  .title,
  .second {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* Over the button's second line: text a click goes through to it, except the links. */
  .names {
    position: relative;
    z-index: 1;
    margin-inline-end: var(--jf-space-s2);
    pointer-events: none;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
    pointer-events: auto;
  }
  @media (hover: hover) {
    .link:hover {
      color: var(--jf-ink-90);
      text-decoration: underline;
      text-underline-offset: 2px;
    }
  }
  /* Touch screens: the names are text, as in rows. */
  @media (hover: none) {
    .link {
      pointer-events: none;
      cursor: default;
    }
  }
  .heart-slot {
    grid-column: heart;
    grid-row: 1 / -1;
    align-self: center;
    justify-self: end;
    display: grid;
    width: 32px;
  }
  .heart {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border: 0;
    border-radius: var(--jf-radius-r-full);
    background: transparent;
    color: var(--jf-ink-50);
    cursor: pointer;
  }
  .heart:hover {
    background: var(--jf-fill-hover);
    color: var(--jf-ink-90);
  }
  .heart.on {
    color: var(--jf-accent-text);
  }
  .title {
    font-size: calc(15px * var(--jf-text-scale, 1));
    font-weight: 600;
    color: var(--jf-ink-90);
  }
  .second {
    font-size: calc(12.5px * var(--jf-text-scale, 1));
    color: var(--jf-ink-70);
  }
  .lyric-line {
    min-width: 0;
    font-size: calc(13px * var(--jf-text-scale, 1));
    font-weight: 600;
  }
  /* The sung line fades out at its column's edge rather than ending with "…" (v0.0.9): over its
     last 32 px, or its last 40 % in a narrow column. */
  .lyric-line :global(.bar-line) {
    text-overflow: clip;
    -webkit-mask-image: linear-gradient(to right, #000 max(60%, calc(100% - 32px)), transparent);
    mask-image: linear-gradient(to right, #000 max(60%, calc(100% - 32px)), transparent);
  }
  .lyric-line :global(.bar-line[dir='rtl']) {
    -webkit-mask-image: linear-gradient(to left, #000 max(60%, calc(100% - 32px)), transparent);
    mask-image: linear-gradient(to left, #000 max(60%, calc(100% - 32px)), transparent);
  }
  .translation {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: calc(11px * var(--jf-text-scale, 1));
    color: var(--jf-ink-70);
  }
  .middle {
    flex: 0 1000 340px;
    min-width: 232px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 2px;
  }
  /* Never narrower than its controls: a narrower track would push them into the scrubber's
     column (v0.0.9: nothing in the bar overlaps). The title's column gives way instead. */
  .end {
    flex: none;
    min-width: max-content;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 2px;
  }
  .tool {
    flex: none;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border: 0;
    border-radius: var(--jf-radius-r-full);
    background: transparent;
    color: var(--jf-ink-70);
    cursor: pointer;
  }
  .tool:hover {
    background: var(--jf-fill-hover);
    color: var(--jf-ink-90);
  }
  button:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .volume {
    flex: none;
    width: 132px;
    min-width: 44px;
  }
  .tool[aria-pressed='true'] {
    background: var(--jf-accent-soft);
    color: var(--jf-accent-text);
  }
  .volume-button {
    display: none;
    flex: none;
  }
  /* Room for the title (v0.0.10): the title keeps at least its v0.0.9 room with the heart beside it
     (about 14 characters in a 1,000 px window). The tools fold in this order: below 1,100 px of
     bar the volume into its button (Ctrl+↑/↓ and the wheel over the button still change it); below
     900 px the mini player button (More has Open Mini Player, and Ctrl+M); below 760 px, as in
     v0.0.9, Lyrics and Queue (Now Playing has both, and Ctrl+L and Ctrl+U); below 640 px the
     volume button. A 1,440 px window's bar (1,128 px beside the sidebar) has everything. */
  @container bar (max-width: 1099px) {
    .volume {
      display: none;
    }
    .volume-button {
      display: block;
    }
  }
  @container bar (max-width: 899px) {
    .mini-player {
      display: none;
    }
  }
  @container bar (max-width: 759px) {
    .pane {
      display: none;
    }
  }
  @container bar (max-width: 639px) {
    .volume-button {
      display: none;
    }
  }
</style>
