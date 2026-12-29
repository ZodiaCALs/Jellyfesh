<script lang="ts">
  // Favourites (docs/ui.md): the songs marked with the heart, the latest first, from the library
  // and every source, with Play, Shuffle and Radio (ADR-0035: songs like the liked ones, from the
  // library and the sources); kept in this browser. Then one section per signed-in
  // source that keeps likes (API 1.3): its liked songs, albums and artists, refreshed when the
  // page opens, or "Nothing liked in {Service} yet.", or why its likes failed. With nothing
  // hearted and nothing liked anywhere: "No Favourites Yet", then the sources that like nothing.
  import EmptyState from '../components/EmptyState.svelte';
  import Icon from '../components/Icon.svelte';
  import RefreshButton from '../components/RefreshButton.svelte';
  import SongList from '../components/SongList.svelte';
  import SourceLibrarySection from '../components/SourceLibrarySection.svelte';
  import { useSourceLibrary } from '../lib/state/sourceLibrary.svelte';
  import { useApp } from '../lib/app';
  import type { Saved } from '../lib/core/types';
  import { t, tn } from '../lib/i18n/index.svelte';
  import { savedEntries } from '../lib/items';

  const app = useApp();
  const rows = $derived.by((): Saved[] => {
    void app.collections.revision;
    void app.library.revision;
    return app.collections.favorites().map((s) => ({ plugin: s.plugin, item: s.item }));
  });

  function play(index?: number) {
    const { entries, start } = savedEntries(rows, index);
    if (entries.length > 0) app.player.playEntries(entries, start);
  }

  function shuffle() {
    const { entries } = savedEntries(rows);
    if (entries.length > 0) app.player.shuffleEntries(entries);
  }

  useSourceLibrary(app, 'favourites');
  const sources = $derived(app.sourceLibraries.likes);
  // Refresh (ADR-0044): the hearts are in this browser; the sources' likes load again.
  const refresh = () => app.sourceLibraries.refresh('favourites');
</script>

<section class="page" aria-labelledby="favourites-title">
  <div class="title-row">
    <h1 id="favourites-title" class="page-title">{t('Favourites')}</h1>
    <RefreshButton onrefresh={refresh} />
  </div>
  {#if rows.length === 0 && !app.sourceLibraries.anyLiked}
    <EmptyState title={t('No Favourites Yet')} text={t('Songs you mark with the heart appear here.')} />
  {:else}
    <div class="page-actions">
      {#if rows.length > 0}
        <button class="pill primary" onclick={() => play()}><Icon name="play" size={18} />{t('Play')}</button>
        <button class="pill" onclick={shuffle}><Icon name="shuffle" size={18} />{t('Shuffle')}</button>
      {/if}
      <button class="pill" onclick={() => void app.radio.start()}><Icon name="radio" size={18} />{t('Radio')}</button>
      {#if rows.length > 0}<span class="count">{tn('{n} song', '{n} songs', rows.length)}</span>{/if}
    </div>
    {#if rows.length > 0}<SongList {rows} label={t('Favourites')} onplay={play} />{/if}
  {/if}
  {#each sources as source, index (source.plugin)}
    <SourceLibrarySection {source} main={rows.length === 0 && index === 0} />
  {/each}
</section>

<style>
  .count {
    margin-inline-start: var(--jf-space-s2);
    color: var(--jf-ink-70);
    font-size: calc(14px * var(--jf-text-scale, 1));
  }
</style>
