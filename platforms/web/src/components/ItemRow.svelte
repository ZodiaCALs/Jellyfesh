<script lang="ts">
  // One item in a list: artwork (or the track number), two lines of type, and "More". After Apple
  // Music and Media Player: hover fills the row, and the playing row is accent-soft with accent text
  // and a level glyph that moves only while playing. A song that cannot play here but has a link
  // (API 1.1) opens it in its service instead, next to its reason (docs/ui.md, Open in {Service}).
  // Rows and cards (v0.0.9): while the pointer is over the row or it has keyboard focus, a play
  // button shows over its artwork (or its number) and More at its end; the play button is the
  // row's own, so it plays from that row as activating the row does. Touch screens have no hover
  // and show More on every row. Right-click opens the More menu at the pointer, and so does a long
  // press on a touch screen (src/lib/contextMenu.ts).
  //
  // Song rows (v0.0.10): the columns artwork, title over artist, album, heart, length, More. The
  // heart shows on every song row all the time. From 720 px of row width the album has a column of
  // its own; narrower, the line under the title reads "Artist · Album". The artist and the album
  // open their pages (no Tab stop: the song menu has Go to Album and Go to Artist); phones and touch
  // screens leave them as text, and phones leave out the length. The row is a grid: the main button
  // spans it as a subgrid (artwork, title, length), so a click anywhere else plays the row, and the
  // names, the heart and More lie over it.
  import { useApp } from '../lib/app';
  import { contextMenu } from '../lib/contextMenu';
  import type { Item } from '../lib/core/types';
  import { formatTime, t } from '../lib/i18n/index.svelte';
  import { goToAlbum, goToArtist, heartOf, itemMenu, linkOf, type MenuEntry, openLink, secondary } from '../lib/items';
  import { LIBRARY, LIBRARY_ID } from '../lib/state/library.svelte';
  import { itemKey } from '../lib/state/nav.svelte';
  import { toast } from '../lib/state/toast.svelte';
  import Art from './Art.svelte';
  import Icon from './Icon.svelte';
  import Level from './Level.svelte';
  import Menu from './Menu.svelte';

  let {
    plugin,
    item,
    onactivate,
    alsoIn = [],
    number = null,
    showArt = true,
    showAlbum = true,
    enter = null,
    extra,
  }: {
    plugin: string;
    item: Item;
    onactivate: () => void;
    alsoIn?: string[];
    number?: number | null;
    showArt?: boolean;
    /** A song shows its album (not on its album's own page). */
    showAlbum?: boolean;
    /** Its place among the first rows of a list, which rise in one after another as it first shows. */
    enter?: number | null;
    /** Entries its More menu adds after Add to Playlist… (a playlist's Remove from Playlist). */
    extra?: () => MenuEntry[];
  } = $props();

  const app = useApp();
  const playing = $derived(
    item.kind === 'Track' &&
      (plugin === LIBRARY
        ? app.player.current?.kind === 'file' && app.player.current.id === `${LIBRARY_ID}${item.id}`
        : app.player.current?.kind === 'source' && app.player.current.plugin === plugin && app.player.current.id === item.id),
  );
  const unplayable = $derived(item.kind === 'Track' && !item.playable);
  // Known once the source's package has been read (it has, for anything it listed).
  const link = $derived((void app.sources.revision, linkOf(app, plugin, item)));
  /** The row's main action opens the item in its service. */
  const opensLink = $derived(unplayable && link !== null);
  const second = $derived(secondary(item));
  const label = $derived(
    opensLink && link
      ? t('Open {title} in {service}', { title: item.title, service: link.service })
      : item.kind === 'Track'
        ? t('Play {title}', { title: item.title })
        : t('Open {title}', { title: item.title }),
  );

  const song = $derived(item.kind === 'Track');
  /** The heart every song row shows (and its More menu's Add to or Remove from Favourites). */
  const heart = $derived(song ? (void app.collections.revision, heartOf(app, plugin, item, toast)) : null);
  /** The names under a song's title, each opening its page when the song knows it. */
  const artistName = $derived(item.artist ?? t('Unknown Artist'));
  const album = $derived(song && showAlbum && item.album ? item.album : null);
  const toArtist = $derived(song ? goToArtist(app, plugin, item) : null);
  const toAlbum = $derived(album ? goToAlbum(app, plugin, item) : null);
  /** Its main action plays it here: the play button shows over its artwork on hover or focus. */
  const plays = $derived(item.kind === 'Track' && !unplayable);

  let main: HTMLButtonElement | undefined = $state();
  let menu: ReturnType<typeof Menu> | undefined = $state();

  function activate() {
    if (opensLink && link) openLink(link.url);
    else onactivate();
  }
</script>

<div
  class="row"
  data-return={itemKey(plugin, item.id)}
  class:song
  class:with-album={album !== null}
  class:playing
  class:unplayable
  class:linked={opensLink}
  class:enter={enter !== null}
  style:--i={enter}
  use:contextMenu={(place) => menu?.openAt(place, main ?? null)}
>
  <div class="cells">
    <button
      class="main"
      class:single={!song && !second && !alsoIn.length}
      bind:this={main}
      onclick={activate}
      disabled={unplayable && !opensLink}
      aria-label={label}
      aria-current={playing ? 'true' : undefined}
    >
      {#if number !== null}
        <span class="lead number" aria-hidden="true">
          {#if playing}
            <Level moving={app.player.playing} />
          {:else}
            <span class="digit">{number}</span>
            <span class="glyph"><Icon name="play" size={16} /></span>
          {/if}
        </span>
      {:else if showArt}
        <span class="lead art">
          <Art {plugin} {item} size={40} />
          {#if playing}
            <span class="art-level"><Level moving={app.player.playing} /></span>
          {:else if plays}
            <span class="art-play" aria-hidden="true"><Icon name="play" size={18} /></span>
          {/if}
        </span>
      {/if}
      <span class="title"
        >{item.title}{#if item.explicit}<span class="badge" title={t('Explicit')}>E</span>{/if}{#if opensLink}<span
            class="external"
            aria-hidden="true"><Icon name="external" size={14} /></span
          >{/if}</span
      >
      {#if !song && (second || alsoIn.length)}
        <span class="second">
          {second}{#if alsoIn.length}<span class="also">{` · ${t('Also in {sources}', { sources: alsoIn.join(', ') })}`}</span>{/if}
        </span>
      {/if}
      {#if song}
        <span class="length">{item.duration_ms ? formatTime(item.duration_ms) : ''}</span>
      {:else}
        <span class="chevron" aria-hidden="true"><Icon name="forward" size={18} /></span>
      {/if}
    </button>
    {#if song}
      <span class="second names">
        {@render name(artistName, toArtist)}{#if album}<span class="album-inline"
            >{' · '}{@render name(album, toAlbum)}</span
          >{/if}{#if alsoIn.length}<span class="also">{` · ${t('Also in {sources}', { sources: alsoIn.join(', ') })}`}</span>{/if}{#if unplayable && item.unplayable?.message}<span
            class="also">{` · ${item.unplayable.message}`}</span
          >{/if}
      </span>
      {#if album}<span class="album">{@render name(album, toAlbum)}</span>{/if}
      {#if heart}
        <button class="heart" class:on={heart.on} aria-label={heart.label} title={heart.hint} onclick={heart.toggle}>
          <Icon name={heart.on ? 'heart-filled' : 'heart'} size={18} />
        </button>
      {/if}
    {/if}
    <span class="more">
      <Menu
        bind:this={menu}
        items={() => itemMenu(app, plugin, item, toast, { extra: extra?.() ?? [] })}
        label={t('More for {title}', { title: item.title })}
      />
    </span>
  </div>
</div>

{#snippet name(text: string, go: (() => void) | null)}
  {#if go}<button class="link" tabindex="-1" onclick={go}>{text}</button>{:else}<span>{text}</span>{/if}
{/snippet}

<style>
  /* The row is the container its columns ask about; the grid inside it lays them out. */
  .row {
    container-type: inline-size;
    border-radius: var(--jf-radius-r-md);
    content-visibility: auto;
    contain-intrinsic-size: auto var(--jf-player-row-height);
  }
  /* The pointer's row takes line.fill, as on the Mac, and so does a pressed one (a touch screen's,
     which has no hover); a press makes it no darker. */
  .row:hover,
  .row:has(.main:active:not(:disabled)) {
    background: var(--jf-fill);
  }
  .row.playing {
    background: var(--jf-accent-soft);
  }
  /* The first rows of a list rise in one after another (switching.page-in Fluid,
     switching.cascade-step apart; ADR-0045). */
  .row.enter {
    animation: jf-page-in var(--jf-switching-page-in) var(--jf-motion-ease-fluid) calc(var(--i) * var(--jf-switching-cascade-step)) both;
  }
  :global(:root[data-motion='reduced']) .row.enter {
    animation: none;
  }
  /* Columns: the artwork, the two lines, then the chevron (containers) or the heart, the length
     (songs), and More; the heart, the length and More keep fixed widths 4 px apart, so they line
     up down the list. Two rows: the title, and the line under it. */
  .cells {
    --heart: 32px;
    --length: 48px;
    display: grid;
    grid-template-columns: [lead] auto [text] minmax(0, 1fr) [end] auto [more] auto;
    grid-template-rows: auto auto;
    column-gap: var(--jf-space-s1);
    min-height: var(--jf-player-row-height);
  }
  .song .cells {
    grid-template-columns: [lead] auto [text] minmax(0, 1fr) [heart] var(--heart) [length] var(--length) [more] auto;
  }
  /* From 720 px of row width the album has a column of its own. */
  @container (min-width: 720px) {
    .song.with-album .cells {
      grid-template-columns:
        [lead] auto [text] minmax(0, 1.4fr) [album] minmax(0, 1fr) [heart] var(--heart) [length] var(--length)
        [more] auto;
    }
    .with-album .album {
      display: block;
    }
    .with-album .album-inline {
      display: none;
    }
  }
  /* The main button spans the row, so a click anywhere but on a name, the heart or More plays it;
     its artwork, title and length sit in the row's own columns (a subgrid). */
  .main {
    grid-column: 1 / -1;
    grid-row: 1 / -1;
    display: grid;
    grid-template-columns: subgrid;
    grid-template-rows: subgrid;
    min-width: 0;
    padding: 6px var(--jf-space-s2);
    border: 0;
    border-radius: var(--jf-radius-r-md);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: start;
    cursor: pointer;
  }
  .main:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .main:disabled {
    cursor: default;
  }
  .lead {
    grid-column: lead;
    grid-row: 1 / -1;
    align-self: center;
    margin-inline-end: var(--jf-space-s2);
  }
  .title {
    grid-column: text;
    grid-row: 1;
    align-self: end;
  }
  .main.single .title {
    grid-row: 1 / -1;
    align-self: center;
  }
  .second {
    grid-column: text;
    grid-row: 2;
    align-self: start;
    margin-top: 2px;
  }
  .length,
  .chevron {
    grid-row: 1 / -1;
    align-self: center;
  }
  .length {
    grid-column: length;
    justify-self: end;
  }
  .chevron {
    grid-column: end;
  }
  /* What lies over the main button: the names under the title, the album, the heart and More. */
  .names,
  .album,
  .heart,
  .more {
    position: relative;
    z-index: 1;
  }
  /* The names are text a click goes through, except their links. */
  .names,
  .album {
    pointer-events: none;
  }
  .album {
    display: none;
    grid-column: album;
    grid-row: 1 / -1;
    align-self: center;
    min-width: 0;
    margin-inline-start: var(--jf-space-s3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: calc(var(--jf-type-roles-list-secondary-size) * var(--jf-text-scale, 1));
    color: var(--jf-ink-70);
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: inherit;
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
  /* Phones and touch screens: the names are text, and a tap on them plays the row. */
  @media (hover: none), (max-width: 760px) {
    .link {
      pointer-events: none;
      cursor: default;
    }
  }
  .heart {
    grid-column: heart;
    grid-row: 1 / -1;
    align-self: center;
    justify-self: center;
    display: grid;
    place-items: center;
    width: var(--heart);
    height: 32px;
    margin-inline-start: var(--jf-space-s1);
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
  .heart:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .more {
    grid-column: more;
    grid-row: 1 / -1;
    align-self: center;
    display: grid;
  }
  /* A track's number, as the Mac's: in a 28 px column, the list's secondary role in ink-50. */
  .number {
    display: grid;
    place-items: center;
    width: 28px;
    font-variant-numeric: tabular-nums;
    color: var(--jf-ink-50);
    font-size: calc(var(--jf-type-roles-list-secondary-size) * var(--jf-text-scale, 1));
  }
  .glyph {
    display: none;
    color: var(--jf-ink-90);
  }
  /* The number turns into a play glyph on hover or keyboard focus. */
  .row:not(.unplayable) .main:focus-visible .digit {
    display: none;
  }
  .row:not(.unplayable) .main:focus-visible .glyph {
    display: grid;
  }
  .art {
    position: relative;
    display: grid;
  }
  .art-level,
  .art-play {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    border-radius: var(--jf-artwork-radius-list);
    background: var(--jf-scrim);
  }
  .art-level :global(.level) {
    color: var(--jf-on-accent);
  }
  /* The play button over the artwork, on hover or keyboard focus. */
  .art-play {
    color: var(--jf-on-accent);
    opacity: 0;
    transition: opacity var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
  }
  .main:focus-visible .art-play {
    opacity: 1;
  }
  /* Pointer screens: the play button and More show while the pointer is over the row, or it has
     the focus (More's menu open included). */
  @media (hover: hover) {
    .row:not(.unplayable):hover .digit {
      display: none;
    }
    .row:not(.unplayable):hover .glyph {
      display: grid;
    }
    .row:hover .art-play {
      opacity: 1;
    }
    .more {
      opacity: 0;
      transition: opacity var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
    }
    .row:hover .more,
    .row:focus-within .more {
      opacity: 1;
    }
  }
  /* Touch screens: a long press opens the menu, so it selects no text and shows no callout; the
     heart gets a 44 px target. */
  @media (hover: none) {
    .row {
      -webkit-touch-callout: none;
      -webkit-user-select: none;
      user-select: none;
    }
    .cells {
      --heart: 44px;
    }
    .heart {
      height: 44px;
    }
  }
  /* Phones: the artwork, the two lines, the heart and More; More holds the rest. */
  @media (max-width: 760px) {
    .song .cells {
      grid-template-columns: [lead] auto [text] minmax(0, 1fr) [heart] var(--heart) [more] auto;
    }
    .length {
      display: none;
    }
  }
  .title,
  .second {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .title {
    font-size: calc(var(--jf-type-roles-list-title-size) * var(--jf-text-scale, 1));
    line-height: var(--jf-type-roles-list-title-line-height);
    font-weight: var(--jf-type-roles-list-title-weight);
    color: var(--jf-ink-90);
  }
  .playing .title {
    color: var(--jf-accent-text);
  }
  .second {
    font-size: calc(var(--jf-type-roles-list-secondary-size) * var(--jf-text-scale, 1));
    line-height: var(--jf-type-roles-list-secondary-line-height);
    color: var(--jf-ink-70);
  }
  .also {
    color: var(--jf-ink-70);
  }
  .unplayable .title,
  .unplayable .number {
    color: var(--jf-ink-30);
  }
  /* It opens in its service: still readable, as a link is something to do. */
  .unplayable.linked .title {
    color: var(--jf-ink-70);
  }
  .linked .main {
    cursor: pointer;
  }
  .external {
    display: inline-grid;
    margin-inline-start: 6px;
    color: var(--jf-ink-30);
    vertical-align: -2px;
  }
  .badge {
    display: inline-grid;
    place-items: center;
    margin-inline-start: 6px;
    width: 16px;
    height: 16px;
    border-radius: var(--jf-radius-r-xs);
    background: var(--jf-ink-10);
    color: var(--jf-ink-70);
    font-size: calc(10px * var(--jf-text-scale, 1));
    font-weight: 700;
    vertical-align: 1px;
  }
  .length {
    font-size: calc(var(--jf-type-roles-list-secondary-size) * var(--jf-text-scale, 1));
    font-variant-numeric: tabular-nums;
    color: var(--jf-ink-50);
  }
  .chevron {
    color: var(--jf-ink-30);
  }
</style>
