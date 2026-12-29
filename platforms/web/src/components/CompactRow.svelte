<script lang="ts">
  // A card of Home drawn small (docs/ui.md, "Home", Compact; ADR-0050): a 44 px cover, the title over the
  // artist, and a song's length at the end. It does what the card does (an album opens, a song plays from
  // there) and has its menu, by a right-click, a long press or More. While the pointer is over it or it
  // has the keyboard's focus, Play shows over its cover, and More takes the length's place, so nothing
  // moves. Touch screens have no hover: More stands beside the length.
  import { useApp } from '../lib/app';
  import { contextMenu } from '../lib/contextMenu';
  import type { Item } from '../lib/core/types';
  import { formatTime, t } from '../lib/i18n/index.svelte';
  import { byLine, cardMenu, isCurrent, linkOf, mainLabel, openLink, playContainer } from '../lib/items';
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
    enter = null,
  }: {
    plugin: string;
    item: Item;
    /** Plays or opens it; `origin` is the cover, which grows into the page where browsers can. */
    onactivate: (origin: HTMLElement | null) => void;
    /** Its place among the first rows, which rise in one after another as they first show. */
    enter?: number | null;
  } = $props();

  const app = useApp();
  const song = $derived(item.kind === 'Track');
  const current = $derived(isCurrent(app, plugin, item));
  const unplayable = $derived(song && !item.playable);
  // A song that cannot play here opens in its service, where it has a link.
  const link = $derived(unplayable ? (void app.sources.revision, linkOf(app, plugin, item)) : null);
  /** Play over the cover is a button of its own on what a click opens. */
  const container = $derived(item.kind === 'Album' || item.kind === 'Playlist');

  let main: HTMLButtonElement | undefined = $state();
  let cover: HTMLElement | undefined = $state();
  let menu: ReturnType<typeof Menu> | undefined = $state();
  let starting = $state(false);

  function activate() {
    if (link) openLink(link.url);
    else onactivate(cover ?? null);
  }

  async function play() {
    if (starting) return;
    starting = true;
    try {
      await playContainer(app, plugin, item, toast);
    } finally {
      starting = false;
    }
  }
</script>

<div
  class="row"
  data-return={itemKey(plugin, item.id)}
  class:current
  class:unplayable
  class:enter={enter !== null}
  style:--i={enter}
  use:contextMenu={(place) => menu?.openAt(place, main ?? null)}
>
  <button
    class="main"
    bind:this={main}
    onclick={activate}
    disabled={unplayable && !link}
    aria-label={mainLabel(item, link)}
    aria-current={current ? 'true' : undefined}
    title={unplayable ? item.unplayable?.message : undefined}
  >
    <span class="cover" bind:this={cover}>
      <Art {plugin} {item} size={44} />
      {#if current}
        <span class="shade"><Level moving={app.player.playing} /></span>
      {:else if song && !unplayable}
        <span class="shade play" aria-hidden="true"><Icon name="play" size={18} /></span>
      {/if}
    </span>
    <span class="names"><span class="title">{item.title}</span><span class="second">{byLine(item)}</span></span>
    <span class="length">{song && item.duration_ms ? formatTime(item.duration_ms) : ''}</span>
  </button>
  {#if container}
    <button class="shade play cover-play" aria-label={t('Play {title}', { title: item.title })} title={t('Play')} disabled={starting} onclick={play}>
      <Icon name="play" size={18} />
    </button>
  {/if}
  <span class="more">
    <Menu bind:this={menu} items={() => cardMenu(app, plugin, item, toast)} label={t('More for {title}', { title: item.title })} />
  </span>
</div>

<style>
  .row {
    position: relative;
    border-radius: var(--row-radius, var(--jf-radius-r-lg));
    transition: background-color var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
  }
  .row.enter {
    animation: jf-page-in var(--jf-switching-page-in) var(--jf-motion-ease-fluid) calc(var(--i) * var(--jf-switching-cascade-step)) both;
  }
  :global(:root[data-motion='reduced']) .row.enter {
    animation: none;
  }
  .row.current {
    background: var(--jf-accent-soft);
  }
  .main {
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) minmax(28px, auto);
    align-items: center;
    column-gap: var(--jf-space-s3);
    width: 100%;
    /* The cover is as far from the row's start as from its top. */
    min-height: 56px;
    padding: 0 var(--jf-space-s2) 0 6px;
    border: 0;
    border-radius: inherit;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: start;
    cursor: pointer;
  }
  .main:disabled {
    cursor: default;
  }
  .main:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .cover {
    position: relative;
    display: block;
  }
  /* Play, and the bars of the song that plays: white over the scrim, which is dark in every theme. */
  .shade {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    border-radius: var(--jf-artwork-radius-list);
    background: var(--jf-scrim);
    color: #fff;
  }
  .shade :global(.level) {
    color: #fff;
  }
  .play {
    opacity: 0;
    transition: opacity var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
  }
  .cover-play {
    inset: calc(50% - 22px) auto auto 6px;
    width: 44px;
    height: 44px;
    cursor: pointer;
  }
  .cover-play:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .cover-play:disabled {
    cursor: progress;
  }
  .names {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .title,
  .second {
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
  .second,
  .length {
    font-size: calc(var(--jf-type-roles-list-secondary-size) * var(--jf-text-scale, 1));
    line-height: var(--jf-type-roles-list-secondary-line-height);
    color: var(--jf-ink-70);
  }
  .length {
    justify-self: end;
    font-variant-numeric: tabular-nums;
    color: var(--jf-ink-50);
  }
  .current .title {
    color: var(--jf-accent-text);
  }
  .unplayable :is(.title, .second) {
    color: var(--jf-ink-30);
  }
  .more {
    position: absolute;
    inset-inline-end: var(--jf-space-s1);
    top: 0;
    bottom: 0;
    display: grid;
    align-items: center;
    opacity: 0;
    transition: opacity var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
  }
  @media (hover: hover) {
    .row:hover:not(.current) {
      background: var(--jf-fill-hover);
    }
    .row:hover .play {
      opacity: 1;
    }
  }
  .row:has(.main:focus-visible) .play,
  .cover-play:focus-visible {
    opacity: 1;
  }
  .row:is(:hover, :focus-within) .more {
    opacity: 1;
  }
  .row:is(:hover, :focus-within) .length {
    opacity: 0;
  }
  @media (hover: none) {
    .row {
      -webkit-touch-callout: none;
      -webkit-user-select: none;
      user-select: none;
    }
    .main {
      padding-inline-end: calc(var(--jf-space-s1) + 44px);
    }
    .more,
    .row:is(:hover, :focus-within) .length {
      opacity: 1;
    }
    .cover-play {
      display: none;
    }
  }
</style>
