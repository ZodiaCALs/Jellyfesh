<script lang="ts">
  // Artists: the library's artists by name (docs/ui.md); each opens their albums and songs. Then
  // the sources' followed artists, one section per signed-in source (v0.0.10), kept and refreshed
  // with the likes, as on Favourites.
  import ItemList from '../components/ItemList.svelte';
  import LibraryState from '../components/LibraryState.svelte';
  import SourceLibrarySection from '../components/SourceLibrarySection.svelte';
  import { useApp } from '../lib/app';
  import { t } from '../lib/i18n/index.svelte';
  import { LIBRARY } from '../lib/state/library.svelte';
  import { useSourceLibrary } from '../lib/state/sourceLibrary.svelte';

  const app = useApp();
  const PAGE = 120;
  let count = $state(PAGE);
  const items = $derived((void app.library.revision, app.library.artists(0, count)));
  const total = $derived(app.library.stats.artists);
  useSourceLibrary(app, 'favourites');
  const sources = $derived(app.sourceLibraries.artists);
</script>

<section class="page" aria-labelledby="artists-title">
  <h1 id="artists-title" class="page-title">{t('Artists')}</h1>
  <LibraryState title={t('No Artists Yet')} text={t('Add a music folder to see your artists here.')} empty={sources.length === 0} />
  {#if total > 0}
    <ItemList plugin={LIBRARY} {items} hasMore={count < total} onmore={() => (count += PAGE)} />
  {/if}
  {#each sources as source (source.plugin)}
    <SourceLibrarySection {source} />
  {/each}
</section>
