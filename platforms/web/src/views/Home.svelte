<script lang="ts">
  // Home (docs/ui.md): the library's size, then Recently Added (albums), Recently Played and Most
  // Played (songs from anywhere, kept in this browser) and, in a customized look, Favourites, in
  // the look's order; then each signed-in source's own start page (what its `browse` lists at the
  // top). Settings › Appearance › Layout › Home lays every section out as shelves of covers and
  // lists of songs, or as columns of small rows (Compact, ADR-0050). With nothing at all, the welcome:
  // add music folders or connect a server (or drop files, which play without being kept).
  import { untrack } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import CompactShelf from '../components/CompactShelf.svelte';
  import ForYouShelves from '../components/ForYouShelves.svelte';
  import Icon from '../components/Icon.svelte';
  import ItemList from '../components/ItemList.svelte';
  import RefreshButton from '../components/RefreshButton.svelte';
  import Skeleton from '../components/Skeleton.svelte';
  import SongList from '../components/SongList.svelte';
  import { useApp } from '../lib/app';
  import { homeSections } from '../lib/look';
  import type { HomeSection, Item, ItemStats, Saved } from '../lib/core/types';
  import { savedEntries, savedOf } from '../lib/items';
  import { t, tn } from '../lib/i18n/index.svelte';
  import { LIBRARY } from '../lib/state/library.svelte';
  import { explain } from '../lib/state/sources.svelte';
  import { toast } from '../lib/state/toast.svelte';

  let { onopenfiles }: { onopenfiles: () => void } = $props();
  const app = useApp();
  /** Phones show For You as a section of Home, after the library's size (docs/ui.md, "For You"). */
  const phone = new MediaQuery('max-width: 760px');
  // The look's Home sections (ADR-0020), in its order.
  const sections = $derived(homeSections(app.look.value.home));
  const compact = $derived(app.settings.value.home_layout === 'compact');
  /** How many songs Recently Played, Most Played and Favourites show: a list's, or enough for the
   *  columns of the widest window. */
  const songsShown = $derived(compact ? 40 : 10);

  interface Shelf {
    plugin: string;
    name: string;
    items: Item[];
    error: string | null;
    loading: boolean;
  }

  // Back on this page, its sources' shelves are as they were left (src/lib/state/nav.svelte.ts, `keep`).
  const route = app.nav.route;
  const mark = $derived(app.sources.mark());
  const left = untrack(() => app.nav.kept<Shelf[]>(route, mark));
  let shelves = $state.raw<Shelf[]>(left ?? []);
  const library = app.library;
  const recent = $derived((void library.revision, library.recentlyAdded(compact ? 40 : 24)));
  const size = $derived(
    library.stats.tracks > 0
      ? [
          tn('{n} song', '{n} songs', library.stats.tracks),
          tn('{n} album', '{n} albums', library.stats.albums),
          tn('{n} artist', '{n} artists', library.stats.artists),
        ].join(' · ')
      : '',
  );

  const saved = (stats: ItemStats[]): Saved[] => stats.map((s) => ({ plugin: s.plugin, item: s.item }));
  const played = $derived.by(() => {
    void app.collections.plays;
    void library.revision;
    return {
      RecentlyPlayed: saved(app.collections.recentlyPlayed(songsShown)),
      MostPlayed: saved(app.collections.mostPlayed(songsShown)),
    };
  });
  const favourites = $derived((void app.collections.hearts, void library.revision, saved(app.collections.favorites(0, songsShown))));
  const songs = $derived<Partial<Record<HomeSection, Saved[]>>>({ ...played, Favourites: favourites });

  function songsTitle(section: HomeSection): string {
    switch (section) {
      case 'RecentlyPlayed':
        return t('Recently Played');
      case 'MostPlayed':
        return t('Most Played');
      default:
        return t('Favourites');
    }
  }

  function playFrom(rows: Saved[], index: number) {
    const { entries, start } = savedEntries(rows, index);
    if (entries.length > 0) app.player.playEntries(entries, start);
  }

  async function addFolder() {
    try {
      await library.addFolder();
    } catch (error) {
      toast(error instanceof Error ? error.message : String(error));
    }
  }

  /** The sources' start pages; a newer load (`live` false) drops an older one's answers. */
  let generation = 0;
  function loadShelves(keep: boolean): Promise<unknown> {
    const plugins = app.sources.usable('Browse');
    const mine = ++generation;
    // A Refresh keeps what shows until each start page answers again.
    if (!keep) shelves = plugins.map((p) => ({ plugin: p.id, name: p.name, items: [], error: null, loading: true }));
    return Promise.all(
      plugins.map((plugin) =>
        plugin
          .browse(null, null, 60)
          .then((page) => ({ items: page.items, error: null }))
          .catch(async (error) => ({ items: [] as Item[], error: await explain(error, plugin) }))
          .then((result) => {
            if (mine !== generation) return;
            const known = shelves.some((s) => s.plugin === plugin.id);
            const shelf = { plugin: plugin.id, name: plugin.name, ...result, loading: false };
            shelves = known ? shelves.map((s) => (s.plugin === plugin.id ? shelf : s)) : [...shelves, shelf];
          }),
      ),
    );
  }

  let asLeft = left !== null;
  $effect(() => {
    void mark;
    if (asLeft) asLeft = false;
    else void loadShelves(false);
    return () => {
      generation += 1;
    };
  });
  $effect(() => {
    if (shelves.length > 0 && shelves.every((shelf) => !shelf.loading && !shelf.error)) app.nav.keep(route, mark, shelves);
  });

  // Refresh (ADR-0044): the library is read as it is; the sources' start pages load again, and
  // on a phone For You's shelves.
  const refresh = () => Promise.all([loadShelves(true), phone.current ? app.forYou.refreshEverything() : null]);
</script>

<section class="page" aria-labelledby="home-title">
  <div class="title-row">
    <h1 id="home-title" class="page-title">{t('Home')}</h1>
    <RefreshButton onrefresh={refresh} />
  </div>
  {#if size && sections.includes('Summary')}<p class="size">{size}</p>{/if}
  {#if phone.current}
    <section class="for-you" aria-labelledby="home-for-you">
      <h2 id="home-for-you" class="section">{t('For You')}</h2>
      <ForYouShelves nested />
    </section>
  {/if}
  {#if shelves.length === 0 && library.isEmpty && library.folders.length === 0}
    <div class="welcome">
      <h2>{t('Welcome to Jellyfesh')}</h2>
      <p>{t('Add your music folders, or connect a server in Sources.')}</p>
      <div class="actions">
        <button class="pill primary" onclick={addFolder}><Icon name="folder-plus" size={18} />{t('Add Music Folder…')}</button>
        <button class="pill quiet" onclick={() => app.nav.switchTab('sources')}><Icon name="sources" size={18} />{t('Add a Source')}</button>
        <button class="pill quiet" onclick={onopenfiles}><Icon name="file" size={18} />{t('Open Files…')}</button>
      </div>
      <p class="hint">{t('Files you open or drop on this page play without being added.')}</p>
    </div>
  {/if}
  {#each sections as section (section)}
    {#if section === 'RecentlyAdded' && recent.length > 0}
      <section class="shelf" aria-labelledby="recent-title">
        <h2 id="recent-title" class="section">{t('Recently Added')}</h2>
        {#if compact}{@render columns(LIBRARY, recent, t('Recently Added'))}{:else}<ItemList plugin={LIBRARY} items={recent} />{/if}
      </section>
    {:else if section !== 'Summary' && section !== 'RecentlyAdded' && (songs[section]?.length ?? 0) > 0}
      {@const rows = songs[section] ?? []}
      <section class="shelf" aria-labelledby="home-{section}">
        <h2 id="home-{section}" class="section">{songsTitle(section)}</h2>
        {#if compact}
          <CompactShelf {rows} label={songsTitle(section)} onplay={(index) => playFrom(rows, index)} />
        {:else}
          <SongList {rows} label={songsTitle(section)} onplay={(index) => playFrom(rows, index)} />
        {/if}
      </section>
    {/if}
  {/each}
  {#each shelves as shelf (shelf.plugin)}
    <section class="shelf" aria-label={shelf.name}>
      <h2 class="section">{shelf.name}</h2>
      {#if shelf.error}
        <p class="problem" role="alert"><Icon name="alert" size={18} />{shelf.error}</p>
      {:else if shelf.loading}
        <Skeleton kind={compact ? 'rows' : 'tiles'} count={4} />
      {:else if compact && shelf.items.length > 0}
        {@render columns(shelf.plugin, shelf.items, shelf.name)}
      {:else}
        <ItemList plugin={shelf.plugin} items={shelf.items} />
      {/if}
    </section>
  {/each}
</section>

<!-- One source's items in columns of small rows. -->
{#snippet columns(plugin: string, items: Item[], label: string)}
  {@const rows = items.map((item) => savedOf(plugin, item))}
  <CompactShelf {rows} {label} onplay={(index) => playFrom(rows, index)} />
{/snippet}

<style>
  .size {
    margin: calc(-1 * var(--jf-space-s3)) 0 var(--jf-space-s6);
    color: var(--jf-ink-70);
  }
  .welcome .hint {
    margin-top: var(--jf-space-s4);
    font-size: calc(13px * var(--jf-text-scale, 1));
  }
  .welcome {
    max-width: var(--jf-layout-reading);
    padding: var(--jf-space-s7);
    border-radius: var(--jf-radius-r-2xl);
    background: var(--jf-tint-mist);
    box-shadow:
      inset 0 0 0 1px var(--jf-glass-edge),
      var(--jf-elevation-shadow-1);
  }
  .welcome h2 {
    margin: 0 0 var(--jf-space-s2);
    font-size: calc(var(--jf-type-text-h3) * var(--jf-text-scale, 1));
  }
  .welcome p {
    margin: 0;
    color: var(--jf-ink-70);
    line-height: 1.5;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--jf-space-s2);
    margin-top: var(--jf-space-s5);
  }
  .shelf + .shelf {
    margin-top: var(--jf-space-s8);
  }
  .problem {
    display: flex;
    gap: var(--jf-space-s2);
    align-items: flex-start;
    color: var(--jf-ink-70);
  }
  .problem :global(svg) {
    flex: none;
    color: var(--jf-warning);
  }
</style>
