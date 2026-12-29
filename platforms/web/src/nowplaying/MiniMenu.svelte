<script lang="ts">
  // The mini player's own menu (docs/ui.md, "The mini player"; ADR-0049 §3): Layout and Size with their
  // choices, the one in use checked, Show Lyrics Line, Open Jellyfesh and Close Mini Player; the same
  // settings as Settings › Appearance › Mini Player, applied at once. The window is the browser's, so
  // there is no Shape, no Keep on Top and no hiding at the screen's edge, and nothing can be drawn
  // outside it: the menu lies over the whole window, its entries side by side as small capsules that wrap
  // into rows, and it scrolls where the window is lower than that (a Bar's stays one row, and scrolls
  // sideways). A choice, Esc or a click beside the entries closes it; the arrow keys move.
  import { tick } from 'svelte';
  import Icon from '../components/Icon.svelte';
  import type { App } from '../lib/app';
  import type { MiniPlayerSettings } from '../lib/core/types';
  import { pt, t } from '../lib/i18n/index.svelte';
  import { miniLayouts, miniSizes } from '../lib/miniPlayer';

  let { app, onopen, onquit, onclose }: { app: App; onopen: () => void; onquit: () => void; onclose: () => void } = $props();
  const mini = $derived(app.settings.value.mini_player);
  let menu: HTMLDivElement | undefined = $state();

  $effect(() => {
    // The choice in use, else the first entry.
    void tick().then(() => (menu?.querySelector<HTMLElement>('[aria-checked="true"]') ?? menu?.querySelector('button'))?.focus());
  });

  function choose(change: Partial<MiniPlayerSettings>) {
    // First the window: resizing it needs this very click.
    app.settings.update((draft) => Object.assign(draft.mini_player, change));
    onclose();
  }

  function keys(event: KeyboardEvent) {
    const entries = [...(menu?.querySelectorAll<HTMLButtonElement>('button') ?? [])];
    const at = entries.indexOf(event.target as HTMLButtonElement);
    let next: number;
    if (event.key === 'Escape') {
      event.preventDefault();
      onclose();
      return;
    }
    if (event.key === 'ArrowDown' || event.key === 'ArrowRight') next = (at + 1) % entries.length;
    else if (event.key === 'ArrowUp' || event.key === 'ArrowLeft') next = (at - 1 + entries.length) % entries.length;
    else if (event.key === 'Home') next = 0;
    else if (event.key === 'End') next = entries.length - 1;
    else return;
    event.preventDefault();
    entries[next]?.focus();
    entries[next]?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }

  /** A row that scrolls sideways moves with an ordinary wheel, too. */
  function wheel(event: WheelEvent) {
    if (menu && menu.scrollWidth > menu.clientWidth && event.deltaX === 0) menu.scrollLeft += event.deltaY;
  }
</script>

{#snippet choice(name: string, checked: boolean, act: () => void)}
  <button class="chip small" role="menuitemradio" aria-checked={checked} onclick={act}>
    {#if checked}<Icon name="check" size={16} />{/if}{name}
  </button>
{/snippet}

<div
  class="menu"
  role="menu"
  tabindex="-1"
  aria-label={t('Mini Player')}
  bind:this={menu}
  onkeydown={keys}
  onwheel={wheel}
  onclick={(event) => {
    if (!(event.target as Element).closest('button')) onclose();
  }}
  oncontextmenu={(event) => event.preventDefault()}
>
  <div class="group" role="group" aria-label={t('Layout')}>
    {#each miniLayouts() as [layout, name] (layout)}
      {@render choice(name, mini.layout === layout, () => choose({ layout }))}
    {/each}
  </div>
  <div class="group" role="group" aria-label={pt('mini', 'Size')}>
    {#each miniSizes(mini.size) as [size, name] (size)}
      {@render choice(name, mini.size === size, () => choose({ size }))}
    {/each}
  </div>
  <div class="group" role="group">
    <button
      class="chip small"
      role="menuitemcheckbox"
      aria-checked={mini.show_lyrics_line}
      onclick={() => choose({ show_lyrics_line: !mini.show_lyrics_line })}
      >{#if mini.show_lyrics_line}<Icon name="check" size={16} />{/if}{t('Show Lyrics Line')}</button
    >
    <button class="chip small" role="menuitem" onclick={() => (onopen(), onclose())}>{t('Open Jellyfesh')}</button>
    <button class="chip small" role="menuitem" onclick={onquit}>{t('Close Mini Player')}</button>
  </div>
</div>

<style>
  .menu {
    position: absolute;
    inset: 0;
    z-index: 1;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    overflow-y: auto;
    overscroll-behavior: contain;
    outline: none;
    background: var(--jf-cloud);
    animation: jf-fade-in var(--jf-mini-window-controls) var(--jf-motion-ease-fluid);
  }
  /* In the middle where there is room, and from the top where it scrolls. */
  .group:first-child {
    margin-top: auto;
  }
  .group:last-child {
    margin-bottom: auto;
  }
  .group {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    justify-content: center;
    gap: 4px;
  }
  /* A window as low as a Bar has one row, which scrolls sideways. */
  @media (max-height: 89px) {
    .menu {
      flex-direction: row;
      align-items: center;
      gap: var(--jf-space-s3);
      overflow: auto hidden;
      scrollbar-width: none;
    }
    .group,
    .group:is(:first-child, :last-child) {
      flex-wrap: nowrap;
      margin: 0;
    }
  }
</style>
