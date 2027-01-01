<script lang="ts">
  // The places in a floating bar above the pages, in windows 761 px and wider (docs/ui.md, "Navigation",
  // Top Bar; ADR-0050): the app's mark, the places as capsules with icon and name, the search field, and
  // at the end Open Files… and Settings. The sidebar's glass and corners, 56 px high, 12 px from the
  // window's edges. The place shown is a filled capsule, which glides to the next one chosen.
  //
  // The search field stands for Search, which is not among the places here. Typing in it opens Search
  // with the results over the page on screen; Esc clears it, and again goes back to that page. It is
  // 320 px wide and gives up width first, down to 200 px, as the window narrows; then the names fold
  // away, all at once, and the places are circles with tooltips. An unseen copy of the places tells how
  // wide they are with their names, in every language and text size.
  import { tick } from 'svelte';
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import { barPlaces, FIELD, hasSearch, namesFit, SETTINGS } from '../lib/places';
  import { glides } from '../lib/tracks';
  import Icon from './Icon.svelte';
  import SearchField from './SearchField.svelte';

  let { onopenfiles }: { onopenfiles: () => void } = $props();
  const { nav, look, search } = useApp();
  const places = $derived(barPlaces(look.value));
  const field = $derived(hasSearch(look.value));

  let room = $state(0);
  let named = $state(0);
  const names = $derived(room === 0 || namesFit(room, named, field));
  let input: HTMLInputElement | undefined = $state();

  /** The Search key: the focus goes into the field, its words chosen, so typing replaces them. */
  export async function focusSearch() {
    await tick();
    input?.focus();
    input?.select();
  }

  function typed(text: string) {
    search.input(text);
    if (text.trim()) nav.openSearch();
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!search.query.trim()) return;
    nav.openSearch();
    void search.run();
  }

  function keys(event: KeyboardEvent) {
    if (event.key !== 'Escape' || event.isComposing) return;
    // Taken here: the page does not go back too.
    event.preventDefault();
    if (search.query) search.input('');
    else {
      input?.blur();
      nav.leaveSearch();
    }
  }
</script>

<nav class="top-bar glass-mist marks" aria-label={t('Library sections')} style:--widest="{FIELD.widest}px" use:glides={nav.place}>
  <img class="mark" src="./icons/icon.svg" alt="" width="28" height="28" />
  <div class="middle" bind:clientWidth={room} style:--gap="{FIELD.gap}px">
    <div class="places">
      {#each places as place (place.id)}
        {@const current = nav.place === place.id ? 'page' : undefined}
        {@const name = t(place.label)}
        {#if names}
          <button class="place-button" class:marked={current} aria-current={current} onclick={() => nav.switchTab(place.id)}>
            <Icon name={place.icon} /><span class="name" data-name={name}>{name}</span>
          </button>
        {:else}
          <button class="icon-button in-page" class:marked={current} aria-current={current} aria-label={name} title={name} onclick={() => nav.switchTab(place.id)}>
            <Icon name={place.icon} />
          </button>
        {/if}
      {/each}
    </div>
    {#if field}
      <form class="field" class:here={nav.place === 'search'} role="search" onsubmit={submit}>
        <SearchField
          bind:input
          value={search.query}
          label={t('Search')}
          placeholder={t('Songs, albums and artists')}
          oninput={typed}
          onkeydown={keys}
        />
      </form>
    {/if}
    <div class="places copy" aria-hidden="true" inert bind:clientWidth={named}>
      {#each places as place (place.id)}
        {@const name = t(place.label)}
        <span class="place-button"><Icon name={place.icon} /><span class="name" data-name={name}>{name}</span></span>
      {/each}
    </div>
  </div>
  <button class="icon-button in-page" aria-label={t('Open Files…')} title={t('Open Files…')} onclick={onopenfiles}><Icon name="file" /></button>
  <button
    class="icon-button in-page"
    class:marked={nav.place === SETTINGS.id}
    aria-label={t(SETTINGS.label)}
    title={t(SETTINGS.label)}
    aria-current={nav.place === SETTINGS.id ? 'page' : undefined}
    onclick={() => nav.switchTab(SETTINGS.id)}><Icon name={SETTINGS.icon} /></button
  >
</nav>

<style>
  /* Its height is the shell's (App.svelte, --top-bar), which keeps the pages clear of it. */
  .top-bar {
    position: fixed;
    top: max(var(--jf-space-s3), env(safe-area-inset-top));
    left: max(var(--jf-space-s3), env(safe-area-inset-left));
    right: max(var(--jf-space-s3), env(safe-area-inset-right));
    z-index: 11;
    display: flex;
    align-items: center;
    gap: 2px;
    height: var(--top-bar);
    /* The last button is as far from the bar's end as from its top. */
    padding: 0 calc((var(--top-bar) - var(--control)) / 2) 0 calc((var(--top-bar) - 28px) / 2);
    border-radius: var(--jf-radius-r-2xl);
  }
  .mark {
    flex: none;
    margin-inline-end: 10px;
    border-radius: 8px;
  }
  .middle {
    position: relative;
    display: flex;
    flex: 1;
    align-items: center;
    justify-content: space-between;
    gap: var(--gap);
    min-width: 0;
    margin-inline-end: var(--jf-space-s2);
  }
  .places {
    display: flex;
    flex: none;
    gap: 2px;
  }
  .field {
    flex: 0 1 var(--widest);
    min-width: 0;
  }
  /* Search is shown: its glyph is in the accent, as the shown place's. */
  .field.here :global(.search-field > svg) {
    color: var(--jf-accent-text);
  }
  /* The places as wide as they are with their names: measured, never seen. */
  .copy {
    position: absolute;
    top: 0;
    left: 0;
    width: max-content;
    visibility: hidden;
    pointer-events: none;
  }
  /* Phones and narrow windows have their tabs. */
  @media (max-width: 760px) {
    .top-bar {
      display: none;
    }
  }
</style>
