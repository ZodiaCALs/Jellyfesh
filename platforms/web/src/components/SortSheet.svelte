<script lang="ts">
  // AI Sorting's sheet, "Sort “{playlist}”" (docs/ui.md, "AI Sorting"; ADR-0030), for a Jellyfesh
  // playlist or a source's playlist: Group By Language, Singer, Style or Mood; while the plugin
  // works, "Sorting… 42%" with Cancel; then the groups, each with its name and number of songs,
  // Make a Playlist for Each Group and Sort Playlist (a Jellyfesh playlist). A facet that cannot be
  // grouped by here says why: in the browser, Mood, which needs a text model. Closing the sheet
  // cancels a grouping still running; the songs already sorted are remembered. The sheet shows
  // where jf-web's grouping is (app.aiSorting) and only asks it to act. Its footer has Done at the
  // start and the grouping's actions at the end, together: on a narrow sheet they take a row of
  // their own above Done, and on a phone every button takes the whole width, the primary first.
  // The buttons are in the page in the order they are shown, so Tab follows the screen.
  import { MediaQuery } from 'svelte/reactivity';
  import { useApp } from '../lib/app';
  import type { GroupBy } from '../lib/core/types';
  import { t, tn } from '../lib/i18n/index.svelte';
  import { FACETS, facetName, groupName, type SortTarget } from '../lib/state/aiSorting.svelte';
  import Sheet from './Sheet.svelte';

  let { target }: { target: SortTarget } = $props();
  const app = useApp();
  const sorting = app.aiSorting;
  // The sheet is made for one playlist (App.svelte keys it on the target). Its kept grouping shows
  // again.
  // svelte-ignore state_referenced_locally
  let by = $state<GroupBy | null>(sorting.keptBy(target.collection));
  const step = $derived(sorting.step(target.collection, by));
  // A Jellyfesh playlist by the name it has now.
  const name = $derived.by(() => {
    void app.collections.revision;
    const collection = target.collection;
    return collection.kind === 'playlist' ? (app.collections.playlist(collection.id)?.name ?? target.name) : target.name;
  });
  const line = $derived.by(() => {
    switch (step.type) {
      case 'Pro':
        return t('Part of Jellyfesh Pro.');
      case 'Unavailable':
        return step.reason;
      case 'Running':
        return t('Sorting… {percent}%', { percent: step.percent });
      case 'Failed':
        return t('Couldn’t sort: {message}', { message: step.message });
      default:
        return null;
    }
  });

  /** Group By: groups by `by`, or opens the Pro sheet; a facet that cannot be used says why. */
  function choose(next: GroupBy) {
    by = next;
    void sorting.group({ ...target, name }, next);
  }

  function makePlaylists() {
    if (step.type === 'Done' && sorting.makePlaylists({ ...target, name }, step.groups)) sorting.close();
  }

  function sortPlaylist() {
    if (sorting.sortPlaylist(target)) sorting.close();
  }

  // The footer's layout, which its buttons' order in the page follows. A phone stacks them; a wider
  // sheet has Done and the grouping's actions in one row when they fit beside each other (the
  // buttons keep their own width, so whether they do is the same in either order).
  const phone = new MediaQuery('max-width: 760px');
  const actions = $derived(
    step.type === 'Done' ? { make: step.can_make_playlists, sort: step.can_sort_playlist } : { make: false, sort: false },
  );
  let footer: HTMLDivElement | undefined = $state();
  let footerWidth = $state(0);
  let doneWidth = $state(0);
  let makeWidth = $state(0);
  let sortWidth = $state(0);
  const wrapped = $derived.by(() => {
    if (!footer || footerWidth === 0) return false;
    const widths = [doneWidth, actions.make ? makeWidth : 0, actions.sort ? sortWidth : 0].filter((w) => w > 0);
    const gap = parseFloat(getComputedStyle(footer).columnGap) || 0;
    // A pixel to spare for the widths' rounding.
    return widths.reduce((sum, w) => sum + w, 0) + gap * (widths.length - 1) + 1 > footerWidth;
  });

  // Closed any way (Done, Esc, the close button, a click outside): a grouping still running stops.
  // The dialog reports closing again as the sheet goes; by then there is nothing left to do.
  function closed() {
    if (sorting.sheet === target) sorting.close();
  }
</script>

<Sheet title={t('Sort “{playlist}”', { playlist: name })} onclose={closed} wide>
  <div class="by">
    <span class="label" id="sort-by">{t('Group By')}</span>
    <div class="segmented" role="radiogroup" aria-labelledby="sort-by">
      {#each FACETS as facet (facet)}
        <label class:on={by === facet}>
          <input
            type="radio"
            name="sort-by"
            value={facet}
            checked={by === facet}
            onchange={() => choose(facet)}
            onclick={() => by === facet && choose(facet)}
          />
          <span>{facetName(facet)}</span>
        </label>
      {/each}
    </div>
  </div>

  {#if line}
    <div class="step">
      <p class="line" aria-live="polite">{line}</p>
      {#if step.type === 'Running'}
        <button class="secondary" onclick={() => sorting.cancel()}>{t('Cancel')}</button>
      {:else if step.type === 'Failed' && by}
        <button class="secondary" onclick={() => by && choose(by)}>{t('Try Again')}</button>
      {/if}
    </div>
  {/if}
  {#if step.type === 'Running'}
    <progress max="100" value={step.percent}></progress>
  {/if}

  {#if step.type === 'Done' && step.groups.length > 0}
    <ul class="groups" aria-label={t('Groups')}>
      {#each step.groups as group (group.key)}
        {@const count = tn('{n} song', '{n} songs', group.songs)}
        <li>
          <span class="name">{groupName(group.word)}</span>
          <span class="count">{group.guessed ? `${count} · ${t('Guessed')}` : count}</span>
          {#if group.word.type === 'NotSorted'}
            <!-- Their sources keep them out of AI (ADR-0035): why they were not sorted. -->
            <span class="why">{t('{name} doesn’t allow its songs to be used with AI.', { name: group.word.name })}</span>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  <!-- On a phone: Sort Playlist, Make a Playlist for Each Group, Done, one under another. Wider: Done,
       then the actions; or, when they don't fit beside Done, the actions' row, then Done under it. -->
  <div class="footer" class:phone={phone.current} class:wrapped bind:this={footer} bind:clientWidth={footerWidth}>
    {#if phone.current}
      {#if actions.sort}<button class="primary" onclick={sortPlaylist}>{t('Sort Playlist')}</button>{/if}
      {#if actions.make}<button class="secondary" onclick={makePlaylists}>{t('Make a Playlist for Each Group')}</button>{/if}
      <button class="secondary" onclick={() => sorting.close()}>{t('Done')}</button>
    {:else if wrapped}
      {@render grouping()}
      {@render done()}
    {:else}
      {@render done()}
      {#if actions.make || actions.sort}{@render grouping()}{/if}
    {/if}
  </div>
</Sheet>

{#snippet done()}
  <button class="secondary" bind:offsetWidth={doneWidth} onclick={() => sorting.close()}>{t('Done')}</button>
{/snippet}

{#snippet grouping()}
  <div class="grouping">
    {#if actions.make}
      <button class="secondary" bind:offsetWidth={makeWidth} onclick={makePlaylists}>{t('Make a Playlist for Each Group')}</button>
    {/if}
    {#if actions.sort}
      <button class="primary" bind:offsetWidth={sortWidth} onclick={sortPlaylist}>{t('Sort Playlist')}</button>
    {/if}
  </div>
{/snippet}

<style>
  .by {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--jf-space-s3);
    margin-bottom: var(--jf-space-s4);
  }
  .label {
    color: var(--jf-ink-70);
  }
  .segmented {
    display: inline-flex;
    flex-wrap: wrap;
    padding: 3px;
    border-radius: var(--jf-radius-r-full);
    background: var(--jf-fill);
    box-shadow: inset 0 0 0 1px var(--jf-line-soft);
  }
  .segmented label {
    position: relative;
    display: grid;
    place-items: center;
    min-height: 36px;
    padding: 0 var(--jf-space-s4);
    border-radius: var(--jf-radius-r-full);
    color: var(--jf-ink-70);
    font-size: calc(14px * var(--jf-text-scale, 1));
    font-weight: 600;
    cursor: pointer;
    transition:
      background-color var(--jf-motion-dur-1) var(--jf-motion-ease-fluid),
      color var(--jf-motion-dur-1) var(--jf-motion-ease-fluid);
  }
  .segmented label.on {
    background: var(--jf-cloud);
    color: var(--jf-ink-90);
    box-shadow: var(--jf-elevation-shadow-1);
  }
  /* Native radios (arrow keys move), each invisible over its whole option. */
  .segmented input {
    position: absolute;
    inset: 0;
    z-index: 1;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }
  .segmented label:has(input:focus-visible) {
    box-shadow: var(--jf-elevation-focus);
  }
  .step {
    display: flex;
    align-items: center;
    gap: var(--jf-space-s3);
    margin-bottom: var(--jf-space-s3);
  }
  .line {
    flex: 1;
    margin: 0;
    color: var(--jf-ink-70);
    overflow-wrap: anywhere;
  }
  progress {
    width: 100%;
    height: 4px;
    margin-bottom: var(--jf-space-s4);
    accent-color: var(--jf-accent);
  }
  .groups {
    max-height: 280px;
    margin: 0 0 var(--jf-space-s4);
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }
  .groups li {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--jf-space-s3);
    padding: var(--jf-space-s2) 0;
    border-bottom: 1px solid var(--jf-line-soft);
  }
  .name {
    overflow-wrap: anywhere;
  }
  .count {
    flex: none;
    font-size: calc(13px * var(--jf-text-scale, 1));
    color: var(--jf-ink-70);
  }
  .groups li:has(.why) {
    flex-wrap: wrap;
  }
  .why {
    flex: 1 0 100%;
    font-size: calc(13px * var(--jf-text-scale, 1));
    color: var(--jf-ink-70);
  }
  /* Done at the start, the grouping's actions at the end. When they don't fit beside Done, the
     actions take a row of their own above it (they come first in the page then), still together
     and at the end. */
  .footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--jf-space-s2);
  }
  .grouping {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--jf-space-s2);
    margin-inline-start: auto;
  }
  .footer.wrapped .grouping {
    flex-basis: 100%;
  }
  /* A phone: one button a row, the whole width, in the page's order. */
  .footer.phone {
    flex-direction: column;
    align-items: stretch;
  }
  /* A phone: Group By's four choices share the width. */
  @media (max-width: 760px) {
    .segmented {
      display: flex;
      flex-wrap: nowrap;
      width: 100%;
    }
    .segmented label {
      flex: 1 1 0;
      min-width: 0;
      padding: 0 var(--jf-space-s1);
      text-align: center;
    }
  }
  button {
    min-height: 44px;
    padding: 0 var(--jf-space-s5);
    border: 0;
    border-radius: var(--jf-radius-r-full);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  button:focus-visible {
    outline: none;
    box-shadow: var(--jf-elevation-focus);
  }
  .secondary {
    background: var(--jf-fill);
    color: var(--jf-ink-90);
  }
  .primary {
    background: var(--jf-accent);
    color: var(--jf-on-accent);
  }
</style>
