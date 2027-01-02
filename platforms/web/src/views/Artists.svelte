<script lang="ts">
  // Artists: the library's artists by name (docs/ui.md); each opens their albums and songs. Then
  // the sources' followed artists, one section per signed-in source (v0.0.10), kept and refreshed
  // with the likes, as on Favourites.
  import CardGrid from '../components/CardGrid.svelte';
  import LibraryState from '../components/LibraryState.svelte';
  import RefreshButton from '../components/RefreshButton.svelte';
  import SourceLibrarySection from '../components/SourceLibrarySection.svelte';
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import { Pages } from '../lib/pages';
  import { LIBRARY } from '../lib/state/library.svelte';
  import { useSourceLibrary } from '../lib/state/sourceLibrary.svelte';

  const app = useApp();
  const total = $derived(app.library.stats.artists);
  const items = $derived.by(() => {
    void app.library.revision;
    return new Pages(total, (offset, limit) => app.library.artists(offset, limit));
  });
  useSourceLibrary(app, 'favourites');
  const sources = $derived(app.sourceLibraries.artists);
  // Refresh (ADR-0044): the library is read as it is; the sources' followed artists load again.
  const refresh = () => app.sourceLibraries.refresh('favourites');
</script>

<section class="page" aria-labelledby="artists-title">
  <div class="title-row">
    <h1 id="artists-title" class="page-title">{t('Artists')}</h1>
    <RefreshButton onrefresh={refresh} />
  </div>
  <LibraryState title={t('No Artists Yet')} text={t('Add a music folder to see your artists here.')} empty={sources.length === 0} />
  {#if total > 0}
    <CardGrid plugin={LIBRARY} {items} onactivate={(item, origin) => app.nav.open({ view: 'browse', plugin: LIBRARY, item }, origin)} />
  {/if}
  {#each sources as source (source.plugin)}
    <SourceLibrarySection {source} />
  {/each}
</section>
