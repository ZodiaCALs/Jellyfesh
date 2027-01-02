<script lang="ts">
  // Now Playing as a stage (Luminous, v0.0.6), in the person's backdrop style: Artwork (the core's
  // baked backdrop of the cover, tone-mapped for the appearance), Blurred Cover (the cover itself,
  // baked once per song by the media worker: 96 px, blurred, saturated, under the smallest layer
  // of the sky that keeps ink-90 at 4.5:1; v0.0.10, ADR-0029 §6) or Misty (the Misty field in the
  // theme's hue) behind everything. Library (⌄ on phones) and the segmented control (Lyrics, Queue,
  // Info) float at the top; the artwork (380 px, shadow-3) and the titles on one side and the
  // chosen pane on the other, or stacked on a phone; every control in one floating Veil dock
  // (radius 40, 80 px high; a rounded card on phones): shuffle, previous, play, next, repeat, the
  // seek bar with its times, the volume, the quality badge and More; the heart beside the title
  // (a dropped file has none). There is no device button: a browser decides where sound goes, and
  // Jellyfesh Web has no remote sessions (ADR-0018). How it moves (src/lib/motion.ts): the player's artwork
  // flies into its own as it opens, and back as it closes (src/lib/state/nav.svelte.ts), while its parts come
  // one after another over the backdrop, which fades in; after Apple Music, the artwork rests smaller while
  // paused, the next song's comes from the side that song is on, and the backdrops crossfade.
  // The dock is the view's one live blur layer; the top controls are Veil without blur.
  // From v0.1.1 the Fluid backdrop too (ADR-0039, Pro: the look says which backdrop to draw).
  // ADR-0038: the artist names and the album under the title open their pages (the library's, or
  // the song's source's when it gave their ids; plain text otherwise), closing Now Playing; at the
  // top right, Lyrics Look (while the lyrics show; ADR-0059, LyricsLook.svelte), Show Translations (while the
  // lyrics have a translation; it has a key) and Vinyl, which turns the artwork into a record turning while
  // music plays (Pro: the Pro sheet without it; Vinyl.svelte).
  import { MediaQuery } from 'svelte/reactivity';
  import Art from '../components/Art.svelte';
  import HeartGlyph from '../components/HeartGlyph.svelte';
  import Icon from '../components/Icon.svelte';
  import Menu from '../components/Menu.svelte';
  import QualityMenu from '../components/QualityMenu.svelte';
  import SeekBar from '../components/SeekBar.svelte';
  import Transport from '../components/Transport.svelte';
  import Turn from '../components/Turn.svelte';
  import Volume from '../components/Volume.svelte';
  import { anew } from '../lib/anew.svelte';
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import { nowPlayingMenu, nowPlayingNames, type NamePiece } from '../lib/items';
  import { hasTranslation, playingLyrics, toggleTranslations } from '../lib/nowPlaying';
  import type { Saved } from '../lib/core/types';
  import { refusalText } from '../lib/state/collections.svelte';
  import { toast } from '../lib/state/toast.svelte';
  import { come, comeOneByOne, leaving, plan, turns } from '../lib/motion';
  import type { Pane } from '../lib/state/nav.svelte';
  import { glides } from '../lib/tracks';
  import { arrangement } from '../lib/look';
  import CommentsPane from './CommentsPane.svelte';
  import Fluid from './Fluid.svelte';
  import MakeLyrics from './MakeLyrics.svelte';
  import SungLine from './SungLine.svelte';
  import InfoPane from './InfoPane.svelte';
  import LyricsLook from './LyricsLook.svelte';
  import LyricsPane from './LyricsPane.svelte';
  import QueuePane from './QueuePane.svelte';
  import Vinyl from './Vinyl.svelte';

  const app = useApp();
  const { player, theme, nav } = app;
  /** The backdrop: Artwork, Blurred Cover, Misty or Fluid (the look's: Fluid needs Pro). */
  const backdrop = $derived(app.look.value.backdrop);
  const row = $derived(player.current);
  /** On a phone the pane replaces the artwork while one is chosen. */
  let phonePane = $state(false);
  /** Wider than a phone: the dock is one row, with the seek bar's times beside it. */
  const wide = new MediaQuery('min-width: 761px');
  const more = $derived((void app.sources.revision, void app.collections.hearts, nowPlayingMenu(app, row, toast)));
  // The heart for the song playing (kept in this browser; a dropped file has none).
  const saved = $derived<Saved | null>(row ? (JSON.parse(app.core.saved(row.uid)) as Saved | null) : null);
  const favourite = $derived(saved !== null && (void app.collections.hearts, app.collections.isFavorite(saved.plugin, saved.item.id)));
  /** The artists and the album under the title, each a link to its page where it has one. */
  const names = $derived(row ? (void app.sources.revision, void app.library.revision, nowPlayingNames(app, row)) : null);
  /** Show Translations: only while the lyrics have a translation. */
  const translatable = $derived(hasTranslation(playingLyrics(app)));
  const vinyl = $derived(app.look.value.vinyl);
  function heart() {
    if (!saved) return;
    try {
      const [song] = app.collections.current([saved]);
      app.collections.setFavorite(song, !favourite);
    } catch (error) {
      toast(refusalText(error));
    }
  }

  // The backdrop crossfades when the artwork changes. The one Now Playing opens with comes with it, in its
  // first frame (ADR-0045).
  let layers = $state<{ id: number; url: string; blurred: boolean; first: boolean }[]>([]);
  let layerId = 0;
  let opening = true;
  $effect(() => {
    const blurred = backdrop === 'blurred_cover';
    const url = backdrop === 'artwork' ? theme.backdrop : blurred ? theme.blurredCover : null;
    const first = opening;
    opening = false;
    const top = layers[layers.length - 1];
    if ((top?.url ?? null) === url && (!url || top?.blurred === blurred)) return;
    if (!url) {
      layers = [];
      return;
    }
    const id = ++layerId;
    layers = [...layers.slice(-1), { id, url, blurred, first }];
    const timer = setTimeout(() => (layers = layers.filter((l) => l.id >= id)), 700);
    return () => clearTimeout(timer);
  });

  // The look's layout (ADR-0020): Stage (v0.0.6), Artwork (the cover and the sung line in place of
  // the Lyrics pane) or Lyrics (any pane across the window, a small cover in the corner).
  const arranged = $derived(arrangement(app.look.value.now_playing, nav.pane));

  /** The lyrics are in sight, in their pane (on a phone, while it is open). */
  const lyricsShow = $derived(
    nav.pane === 'lyrics' && player.lyrics.status === 'ready' && (wide.current ? arranged !== 'cover' : phonePane),
  );

  // A fourth pane, Comments, for songs of a source whose plugin has comments (API 1.2).
  const commented = $derived.by(() => {
    void app.sources.revision;
    const found = row ? player.sourceItem(row) : null;
    return found && found.plugin.declares('Comments') ? found : null;
  });
  const PANES = $derived<[Pane, string, string][]>([
    ['lyrics', 'Lyrics', 'lyrics'],
    ['queue', 'Queue', 'queue'],
    ['info', 'Info', 'info'],
    ...(commented ? ([['comments', 'Comments', 'comments']] as [Pane, string, string][]) : []),
  ]);
  // A song without comments leaves the Comments pane for its lyrics.
  $effect(() => {
    if (nav.pane === 'comments' && !commented) nav.pane = 'lyrics';
  });

  function choose(pane: Pane) {
    if (nav.pane === pane && phonePane) phonePane = false;
    else {
      nav.pane = pane;
      phonePane = true;
    }
  }

  let dialog: HTMLDivElement | undefined = $state();
  $effect(() => {
    dialog?.focus();
  });

  /** It opens: its parts one after another beside the artwork, which flies, or all of it at once. */
  function opens(view: HTMLElement) {
    const { stage, rest, nowPlaying } = plan();
    if (!stage) {
      come(view, nowPlaying.comes);
      return;
    }
    for (const part of view.querySelectorAll('.backdrop, .top, .hero')) come(part, rest);
    comeOneByOne(view.querySelectorAll('.titles, .pane, :scope > .dock'), stage.part, stage.step);
  }

  const cover = anew(() => theme.artwork);
  const way = () => player.way;
  const art = turns((p) => p.song.art, way);
</script>

<div
  class="np {backdrop}"
  class:pane-open={phonePane}
  use:opens
  out:leaving={plan().nowPlaying.goes}
  role="dialog"
  aria-modal="true"
  aria-label={t('Now Playing')}
  tabindex="-1"
  bind:this={dialog}
>
  <div class="backdrop" aria-hidden="true">
    <div class="field"></div>
    {#if backdrop === 'fluid' && app.look.value.fluid}<Fluid spec={app.look.value.fluid} />{/if}
    {#each layers as layer (layer.id)}
      <img class="layer" class:blurred={layer.blurred} class:first={layer.first} src={layer.url} alt="" />
    {/each}
  </div>

  <header class="top">
    <button class="back-button on-stage" onclick={() => nav.closeNowPlaying()} aria-label={t('Back to Library')}>
      <Icon name="back" size={18} /><span class="back-label">{t('Library')}</span>
    </button>
    <div class="segmented on-stage" role="toolbar" aria-label={t('Now Playing views')} use:glides={nav.pane}>
      {#each PANES as [id, label, icon] (id)}
        <button
          aria-pressed={nav.pane === id}
          class:on={nav.pane === id}
          class:phone-on={nav.pane === id && phonePane}
          aria-label={t(label)}
          title={t(label)}
          onclick={() => choose(id)}
        >
          <span class="seg-icon"><Icon name={icon} /></span><span class="seg-label">{t(label)}</span>
        </button>
      {/each}
    </div>
    <div class="tools">
      {#if lyricsShow}<LyricsLook />{/if}
      {#if translatable}
        <button
          class="icon-button in-bar on-stage"
          aria-pressed={app.settings.value.show_translation}
          aria-label={t('Show Translations')}
          title={t('Show Translations')}
          onclick={() => toggleTranslations(app)}
        >
          <Icon name="translate" />
        </button>
      {/if}
      <button
        class="icon-button in-bar on-stage vinyl-button"
        aria-pressed={vinyl}
        aria-label={t('Vinyl')}
        title={t('Vinyl')}
        onclick={() => app.look.toggleVinyl()}
      >
        <Icon name="vinyl" />
      </button>
    </div>
  </header>

  <main class="stage" class:cover-layout={arranged === 'cover'} class:wide-pane={arranged === 'wide-pane'}>
    <section class="player" aria-label={t('Player')}>
      <div class="hero" class:paused={!player.playing}>
        <!-- It rests smaller while paused, whatever lies in it and goes from it. -->
        <div class="sleeve">
          {#if vinyl}
            <Vinyl url={theme.artwork} label={t('Artwork of {title}', { title: row?.title ?? '' })} playing={player.playing} />
          {:else}
            {#key cover.shown}
              {@const url = cover.shown.is}
              <div class="side" use:art.enters out:art.goes>
                {#if url}
                  <img
                    class="cover"
                    src={url}
                    alt={t('Artwork of {title}', { title: row?.title ?? '' })}
                    decoding="sync"
                    referrerpolicy="no-referrer"
                  />
                {:else}
                  <Art kind="Album" size={380} radius="hero" />
                {/if}
              </div>
            {/key}
          {/if}
        </div>
      </div>
      <div class="titles">
        <div class="title-line">
          <Turn at={row?.uid} way={player.way} change={(p) => p.song.names}>
            <h1 class="title">{row?.title ?? t('Nothing Playing')}</h1>
          </Turn>
          {#if saved}
            <button
              class="icon-button heart"
              aria-pressed={favourite}
              aria-label={favourite ? t('Remove from Favourites') : t('Add to Favourites')}
              title={favourite ? t('Remove from Favourites') : t('Add to Favourites')}
              onclick={heart}
            >
              <HeartGlyph on={favourite} />
            </button>
          {/if}
        </div>
        <Turn at={row?.uid} way={player.way} change={(p) => p.song.names}>
          <p class="artist">
            {#if row && names}{#each names.artists as piece, i (i)}{@render name(piece, t('Go to Artist'))}{:else}{t(
                  'Unknown Artist',
                )}{/each}{#if names.album}{' · '}{@render name(names.album, t('Go to Album'))}{/if}{:else}{t(
                'Pick a song, an album or a playlist.',
              )}{/if}
          </p>
        </Turn>
      </div>
      {#if arranged === 'cover' && wide.current}<SungLine />{/if}
      {#if player.problem}
        <p class="problem" role="alert"><Icon name="alert" size={18} />{player.problem}</p>
      {/if}
    </section>

    <section class="pane" aria-label={t(PANES.find((p) => p[0] === nav.pane)?.[1] ?? 'Lyrics')}>
      <Turn at={nav.pane} order={PANES.findIndex(([id]) => id === nav.pane)} full>
        {#snippet children(pane)}
          {#if pane === 'lyrics'}
            {#if player.lyrics.status === 'ready'}
              <LyricsPane lyrics={player.lyrics.lyrics} anchor={player.anchor} made={player.lyrics.made ?? null} />
            {:else if player.lyrics.status === 'loading'}
              <p class="muted">{t('Loading…')}</p>
            {:else}
              <div class="no-lyrics">
                <p class="title-2">{t('No Lyrics')}</p>
                <p>
                  {row?.kind === 'file'
                    ? t('Jellyfesh shows lyrics from a .lrc, .ttml or .vtt file next to the song, or from its tags.')
                    : t('The server has no lyrics for this song.')}
                </p>
                {#if row}<MakeLyrics {row} />{/if}
              </div>
            {/if}
          {:else if pane === 'queue'}
            <QueuePane />
          {:else if pane === 'comments' && commented}
            <CommentsPane plugin={commented.plugin} item={commented.item} />
          {:else}
            <InfoPane />
          {/if}
        {/snippet}
      </Turn>
    </section>
  </main>

  <div class="dock glass-veil" class:has-more={more.length > 0} role="group" aria-label={t('Playback')}>
    <div class="transport"><Transport dock /></div>
    <div class="seek">
      <SeekBar anchor={player.anchor} durationMs={player.durationMs} onseek={(ms) => player.seek(ms)} disabled={!row} compact={wide.current} />
    </div>
    <div class="vol"><Volume /></div>
    {#if more.length > 0}
      <div class="more"><QualityMenu /><Menu items={more} label={t('More')} place="in-bar" /></div>
    {/if}
  </div>
</div>

{#snippet name(piece: NamePiece, hint: string)}
  {#if piece.go}<button class="link" title={hint} onclick={piece.go}>{piece.text}</button>{:else}<span>{piece.text}</span>{/if}
{/snippet}

<style>
  .np {
    /* The artwork: 380 px, smaller in short windows. */
    --art: clamp(200px, calc(100dvh - 400px), 380px);
    --side: clamp(var(--jf-space-s6), 7.5vw, 96px);
    --top: calc(78px + env(safe-area-inset-top));
    --dock-h: var(--jf-player-bar-height);
    --dock-bottom: max(28px, env(safe-area-inset-bottom));
    position: fixed;
    inset: 0;
    z-index: 20;
    overflow: hidden;
    color: var(--jf-ink-90);
    outline: none;
  }
  /* Behind everything, the sky under it: it fades in as a whole. */
  .backdrop {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }
  .field {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(60% 55% at 10% 8%, var(--jf-aurora-1) 0%, transparent 70%),
      radial-gradient(55% 55% at 92% 92%, var(--jf-aurora-2) 0%, transparent 70%),
      radial-gradient(45% 50% at 4% 98%, var(--jf-aurora-3) 0%, transparent 70%),
      radial-gradient(40% 40% at 94% 6%, var(--jf-aurora-1) 0%, transparent 70%),
      var(--jf-sky);
  }
  .layer {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    /* The next song's backdrop crossfades in over the last. */
    animation: jf-fade-in var(--mv-backdrop);
  }
  /* The backdrop Now Playing opens with fades in with Now Playing itself. */
  .layer.first {
    animation: none;
  }
  /* Blurred Cover (v0.0.10): the baked image is 96 px wide at most and already blurred; scaled up to
     fill Now Playing, it stays smooth. */
  .layer.blurred {
    image-rendering: auto;
  }

  /* Library and the segmented control, floating at the top. */
  .top {
    position: absolute;
    inset: 0 0 auto;
    z-index: 3;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    height: var(--top);
    padding: env(safe-area-inset-top) max(28px, env(safe-area-inset-right)) 0 max(28px, env(safe-area-inset-left));
  }
  /* The Mac's segmented control on its Veil capsule: a quiet track (ink-06, a line-soft edge) 3 px
     inside it, the chosen view raised on Cloud with shadow-1. */
  .back-button {
    justify-self: start;
  }
  .seg-icon {
    display: none;
  }
  /* Lyrics Look, Show Translations and Vinyl, at the top right. */
  .tools {
    grid-column: 3;
    justify-self: end;
    display: flex;
    gap: var(--jf-space-s2);
  }

  /* The stage: the artwork and titles, and the pane, between the top controls and the dock. */
  .stage {
    position: absolute;
    top: var(--top);
    bottom: calc(var(--dock-bottom) + var(--dock-h) + var(--jf-space-s5));
    left: var(--side);
    right: var(--side);
    max-width: 1320px;
    margin-inline: auto;
    display: grid;
    grid-template-columns: var(--art) minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    column-gap: clamp(var(--jf-space-s7), 5vw, var(--jf-space-s10));
    align-items: start;
  }
  .player {
    display: flex;
    flex-direction: column;
    gap: var(--jf-space-s7);
    min-width: 0;
    padding-top: 22px;
  }
  .hero {
    width: var(--art);
    height: var(--art);
    display: grid;
    place-items: center;
    container-type: size;
  }
  /* Square, as large as the space allows (on a phone the space is taller than wide or the
     other way round); two covers share it while one follows the other. Paused, it rests smaller. */
  .sleeve {
    display: grid;
    width: min(100cqw, 100cqh);
    height: min(100cqw, 100cqh);
    transition: scale var(--mv-paused-pace);
  }
  .paused .sleeve {
    scale: var(--mv-paused);
  }
  .sleeve > :global(*) {
    grid-area: 1 / 1;
    min-width: 0;
    min-height: 0;
  }
  .cover,
  .hero :global(.art) {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    border-radius: var(--jf-artwork-radius-hero);
    box-shadow: var(--jf-elevation-shadow-3);
  }
  .titles {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .title-line {
    display: flex;
    align-items: flex-start;
    gap: var(--jf-space-s2);
  }
  .title-line > :global(.turn) {
    flex: 1;
    min-width: 0;
  }
  .heart {
    margin-top: -4px;
  }
  .title {
    margin: 0;
    font-size: calc(var(--jf-type-roles-now-playing-title-size) * var(--jf-text-scale, 1));
    line-height: var(--jf-type-roles-now-playing-title-line-height);
    font-weight: var(--jf-type-roles-now-playing-title-weight);
    letter-spacing: -0.018em;
    overflow-wrap: anywhere;
  }
  .artist {
    margin: 0;
    font-size: calc(17px * var(--jf-text-scale, 1));
    line-height: var(--jf-type-roles-now-playing-artist-line-height);
    font-weight: 500;
    color: var(--jf-ink-70);
    overflow-wrap: anywhere;
  }
  /* An artist or the album with a page: underlined while pointed at, as the rows' links. */
  .link {
    display: inline;
    margin: 0;
    padding: 0;
    border: 0;
    border-radius: var(--jf-radius-r-xs);
    background: none;
    color: inherit;
    font: inherit;
    text-align: inherit;
    cursor: pointer;
  }
  .link:hover {
    color: var(--jf-ink-90);
    text-decoration: underline;
    text-underline-offset: 0.18em;
  }
  .link:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .problem {
    display: flex;
    gap: var(--jf-space-s2);
    margin: 0;
    padding: var(--jf-space-s3);
    border-radius: var(--jf-radius-r-lg);
    background: var(--jf-tint-veil);
    color: var(--jf-ink-90);
    font-size: calc(14px * var(--jf-text-scale, 1));
    line-height: 1.4;
  }
  .problem :global(svg) {
    flex: none;
    color: var(--jf-warning);
  }
  /* The look's layouts, where the stage is wide (phones keep one view at a time). */
  @media (min-width: 761px) {
    .stage.cover-layout {
      grid-template-columns: minmax(0, 1fr);
      justify-items: center;
    }
    .stage.cover-layout .pane {
      display: none;
    }
    .stage.cover-layout .player {
      align-items: center;
      text-align: center;
    }
    .stage.wide-pane {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto minmax(0, 1fr);
      row-gap: var(--jf-space-s4);
    }
    .stage.wide-pane .player {
      flex-direction: row;
      align-items: center;
      gap: var(--jf-space-s4);
      padding-top: 0;
    }
    .stage.wide-pane .hero {
      width: 72px;
      height: 72px;
    }
  }
  .pane {
    height: 100%;
    min-height: 0;
    min-width: 0;
    /* Lyrics size themselves to the pane (lyrics.line: 40 px, the fluid maximum, where it is wide). */
    container-type: inline-size;
  }
  .muted {
    color: var(--jf-ink-70);
  }
  .no-lyrics {
    max-width: 420px;
    padding-top: 22px;
    color: var(--jf-ink-70);
  }
  .title-2 {
    font-size: calc(var(--jf-type-text-h3) * var(--jf-text-scale, 1));
    font-weight: 700;
    color: var(--jf-ink-90);
  }

  /* Every control in one floating Veil dock. */
  .dock {
    position: absolute;
    left: var(--side);
    right: var(--side);
    bottom: var(--dock-bottom);
    z-index: 3;
    max-width: 1320px;
    height: var(--dock-h);
    margin-inline: auto;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) minmax(120px, 200px);
    grid-template-areas: 'transport seek vol';
    align-items: center;
    column-gap: var(--jf-space-s6);
    padding: 0 var(--jf-space-s6) 0 var(--jf-space-s4);
    border-radius: 40px;
  }
  .dock.has-more {
    grid-template-columns: auto minmax(0, 1fr) minmax(120px, 200px) auto;
    grid-template-areas: 'transport seek vol more';
    padding-inline-end: var(--jf-space-s3);
    column-gap: var(--jf-space-s5);
  }
  .transport {
    grid-area: transport;
  }
  .seek {
    grid-area: seek;
    min-width: 0;
  }
  .vol {
    grid-area: vol;
    min-width: 0;
  }
  .more {
    grid-area: more;
    display: flex;
    align-items: center;
    gap: var(--jf-space-s2);
  }
  /* A narrower dock keeps the mute button and drops the volume line; Ctrl+↑/↓ still change it. */
  @media (min-width: 761px) and (max-width: 1040px) {
    .dock,
    .dock.has-more {
      grid-template-columns: auto minmax(0, 1fr) auto auto;
      column-gap: var(--jf-space-s3);
    }
    .vol :global(.line),
    .vol :global(.glyph) {
      display: none;
    }
  }

  /* Phones: one column under the top controls; the chosen pane replaces the artwork; the dock is
     a rounded card with the seek bar, the transport, and the volume with More. */
  @media (max-width: 760px) {
    .np {
      --top: calc(64px + env(safe-area-inset-top));
      --side: var(--jf-space-s4);
      --dock-bottom: max(var(--jf-space-s4), env(safe-area-inset-bottom));
      --dock-h: 216px;
    }
    .top {
      grid-template-columns: auto minmax(0, 1fr) auto;
      padding-inline: max(18px, env(safe-area-inset-left)) max(18px, env(safe-area-inset-right));
    }
    .back-button {
      width: var(--control-stage);
      padding: 0;
      justify-content: center;
    }
    .back-label,
    .seg-label {
      display: none;
    }
    .segmented {
      grid-column: 3;
    }
    .tools {
      grid-column: 2;
      grid-row: 1;
      margin-inline-end: var(--jf-space-s2);
    }
    .segmented button {
      flex: none;
      width: 44px;
      padding: 0;
    }
    .seg-icon {
      display: grid;
    }
    .segmented button.on:not(.phone-on) {
      color: var(--jf-ink-70);
    }
    .segmented button.on:not(.phone-on)::before {
      visibility: hidden;
    }
    .stage {
      left: var(--jf-space-s6);
      right: var(--jf-space-s6);
      display: flex;
      flex-direction: column;
      align-items: stretch;
      gap: var(--jf-space-s5);
      padding-top: var(--jf-space-s3);
    }
    .player {
      flex: 1;
      min-height: 0;
      gap: var(--jf-space-s5);
      padding-top: 0;
    }
    .hero {
      flex: 1;
      min-height: 0;
      width: 100%;
      height: auto;
    }
    .title {
      font-size: calc(25px * var(--jf-text-scale, 1));
    }
    .artist {
      font-size: calc(15.5px * var(--jf-text-scale, 1));
    }
    .pane {
      display: none;
    }
    .pane-open .pane {
      display: block;
      flex: 1;
      height: auto;
      min-height: 0;
    }
    /* The artwork, which Vinyl turns into a record, is out of sight with it. */
    .pane-open :is(.player, .vinyl-button) {
      display: none;
    }
    .dock,
    .dock.has-more {
      height: auto;
      grid-template-columns: minmax(0, 1fr) auto;
      grid-template-areas:
        'seek seek'
        'transport transport'
        'vol more';
      row-gap: var(--jf-space-s2);
      padding: var(--jf-space-s5) 22px var(--jf-space-s3);
      border-radius: 32px;
    }
  }
</style>
