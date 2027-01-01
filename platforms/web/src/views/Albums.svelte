<script lang="ts">
  // Albums: the library's albums in a grid, sorted by Title, Artist, Year or Recently Added
  // (docs/ui.md). Then the sources' liked
  // albums, one section per signed-in source (v0.0.10), kept and refreshed with the likes, as on
  // Favourites.
  import CardGrid from '../components/CardGrid.svelte';
  import LibraryState from '../components/LibraryState.svelte';
  import SortMenu from '../components/SortMenu.svelte';
  import RefreshButton from '../components/RefreshButton.svelte';
  import SourceLibrarySection from '../components/SourceLibrarySection.svelte';
  import { useApp } from '../lib/app';
  import type { AlbumSort } from '../lib/core/types';
  import { t } from '../lib/i18n/index.svelte';
  import { Pages } from '../lib/pages';
  import { LIBRARY } from '../lib/state/library.svelte';
  import { remember, remembered } from '../lib/state/prefs';
  import { useSourceLibrary } from '../lib/state/sourceLibrary.svelte';

  const app = useApp();
  let sort = $state<AlbumSort>(remembered('albums.sort', 'title'));
  let descending = $state(remembered('albums.descending', false));
  $effect(() => {
    remember('albums.sort', sort);
    remember('albums.descending', descending);
  });
  const total = $derived(app.library.stats.albums);
  const items = $derived.by(() => {
    void app.library.revision;
    const [by, down] = [sort, descending];
    return new Pages(total, (offset, limit) => app.library.albums(by, down, offset, limit));
  });
  useSourceLibrary(app, 'favourites');
  const sources = $derived(app.sourceLibraries.albums);
  // Refresh (ADR-0044): the library is read as it is; the sources' liked albums load again.
  const refresh = () => app.sourceLibraries.refresh('favourites');
</script>

<section class="page" aria-labelledby="albums-title">
  <header class="title-row">
    <h1 id="albums-title" class="page-title">{t('Albums')}</h1>
    {#if total > 0}
      <div class="tools">
        <SortMenu
          options={[
            ['title', t('Title')],
            ['artist', t('Artist')],
            ['year', t('Year')],
            ['added', t('Recently Added')],
          ]}
          bind:sort
          bind:descending
        />
      </div>
    {/if}
    <RefreshButton onrefresh={refresh} />
  </header>
  <LibraryState title={t('No Albums Yet')} text={t('Add a music folder to see your albums here.')} empty={sources.length === 0} />
  {#if total > 0}
    <CardGrid plugin={LIBRARY} {items} onactivate={(item, origin) => app.nav.open({ view: 'browse', plugin: LIBRARY, item }, origin)} />
  {/if}
  {#each sources as source (source.plugin)}
    <SourceLibrarySection {source} />
  {/each}
</section>
