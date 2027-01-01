<script lang="ts">
  // The places in a floating panel beside the pages, in windows 761 px and wider (docs/ui.md,
  // "Navigation"; ADR-0050): the sidebar, each place with its icon and name, or the icon rail, the same
  // panel 68 px wide, where the names are tooltips. The app's mark, the places in their groups, and at
  // the foot Open Files… and Settings. A panel of Mist glass (Misty 1.2: it carries text), r-2xl, 12 px
  // from the window's edges. In a low window its rows and circles get lower, down to 36 px, before the
  // panel scrolls. The mark of the place shown glides to the next one chosen.
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import { placeGroups, SETTINGS } from '../lib/places';
  import { glides } from '../lib/tracks';
  import Icon from './Icon.svelte';

  let { rail = false, onopenfiles }: { rail?: boolean; onopenfiles: () => void } = $props();
  const { nav, look } = useApp();
  const groups = $derived(placeGroups(look.value));
</script>

{#snippet entry(name: string, icon: string, current: boolean, act: () => void, foot = false)}
  {#if rail}
    <button class="icon-button" class:foot class:marked={current} aria-label={name} title={name} aria-current={current ? 'page' : undefined} onclick={act}>
      <Icon name={icon} />
    </button>
  {:else}
    <button class="nav-item" class:marked={current} class:foot aria-current={current ? 'page' : undefined} onclick={act}>
      <Icon name={icon} />{name}
    </button>
  {/if}
{/snippet}

<nav class="sidebar glass-mist marks" class:rail aria-label={t('Library sections')} use:glides={nav.place}>
  <div class="brand">
    <img src="./icons/icon.svg" alt="" width="32" height="32" />
    {#if !rail}<span>Jellyfesh</span>{/if}
  </div>
  {#each groups as group, index (index)}
    {#if index > 0}<hr class="nav-gap" />{/if}
    {#each group as place (place.id)}
      {@render entry(t(place.label), place.icon, nav.place === place.id, () => nav.switchTab(place.id))}
    {/each}
  {/each}
  {@render entry(t('Open Files…'), 'file', false, onopenfiles, true)}
  {@render entry(t(SETTINGS.label), SETTINGS.icon, nav.place === SETTINGS.id, () => nav.switchTab(SETTINGS.id))}
</nav>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-height: 0;
    margin: max(var(--jf-space-s3), env(safe-area-inset-top)) 0 var(--jf-space-s3) max(var(--jf-space-s3), env(safe-area-inset-left));
    padding: var(--jf-space-s5) var(--jf-space-s3);
    overflow-y: auto;
    border-radius: var(--jf-radius-r-2xl);
  }
  .rail {
    align-items: center;
    gap: 2px;
    padding-inline: 0;
    scrollbar-width: none;
  }
  .brand {
    display: flex;
    flex: none;
    align-items: center;
    gap: 11px;
    padding: 0 10px var(--jf-space-s6);
    font-weight: 700;
    font-size: calc(16px * var(--jf-text-scale, 1));
    letter-spacing: -0.01em;
  }
  .rail .brand {
    padding: 0 0 var(--jf-space-s5);
  }
  .brand img {
    border-radius: 9px;
  }
  .nav-item {
    position: relative;
    display: flex;
    flex: 0 1 42px;
    align-items: center;
    gap: var(--jf-space-s3);
    min-height: 36px;
    padding: 0 var(--jf-space-s3);
    border: 0;
    border-radius: var(--jf-radius-r-lg);
    background: transparent;
    color: var(--jf-ink-70);
    font: inherit;
    font-size: calc(14.5px * var(--jf-text-scale, 1));
    font-weight: 500;
    text-align: start;
    cursor: pointer;
  }
  .nav-item:hover:not(.marked) {
    background: var(--jf-fill-hover);
    color: var(--jf-ink-90);
  }
  .nav-item.marked {
    color: var(--jf-accent-text);
    font-weight: 600;
  }
  .nav-item:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  /* The rail's circles give up their size in a low window as the rows do, and stay circles. */
  .rail > .icon-button {
    flex: 0 1 var(--size);
    width: auto;
    height: auto;
    min-height: 36px;
    aspect-ratio: 1;
  }
  @media (pointer: coarse) {
    .nav-item,
    .rail > .icon-button {
      flex-basis: 44px;
      min-height: 44px;
    }
  }
  .nav-gap {
    flex: none;
    margin: var(--jf-space-s2) var(--jf-space-s3);
    border: 0;
    border-top: 1px solid var(--jf-line-soft);
  }
  .rail .nav-gap {
    align-self: stretch;
    margin-inline: var(--jf-space-s4);
  }
  .foot {
    margin-top: auto;
  }
  /* Phones and narrow windows have their tabs. */
  @media (max-width: 760px) {
    .sidebar {
      display: none;
    }
  }
</style>
