<script lang="ts">
  // A source's own folders (what its `browse` lists at the top), opened from Browse on its
  // Discover page.
  import { untrack } from 'svelte';
  import Icon from '../components/Icon.svelte';
  import ItemList from '../components/ItemList.svelte';
  import RefreshButton from '../components/RefreshButton.svelte';
  import Skeleton from '../components/Skeleton.svelte';
  import { useApp } from '../lib/app';
  import type { Item } from '../lib/core/types';
  import { t } from '../lib/i18n/index.svelte';
  import { explain } from '../lib/state/sources.svelte';

  let { plugin }: { plugin: string } = $props();
  const app = useApp();
  // Back on this page, it is as it was left (src/lib/state/nav.svelte.ts, `keep`).
  const route = app.nav.route;
  const mark = $derived(app.sources.mark(plugin));
  const left = untrack(() => app.nav.kept<{ items: Item[]; next: string | null }>(route, mark));
  let items = $state.raw<Item[]>(left?.items ?? []);
  let next = $state<string | null>(left?.next ?? null);
  let loading = $state(left === null);
  let error = $state<string | null>(null);
  const name = $derived(app.sources.get(plugin)?.name ?? plugin);

  async function load(cursor: string | null) {
    const source = app.sources.get(plugin);
    if (!source) {
      error = t('The source of this page is not available.');
      loading = false;
      return;
    }
    loading = true;
    try {
      const page = await source.browse(null, cursor, 100);
      items = cursor ? [...items, ...page.items] : page.items;
      next = page.next;
      error = null;
    } catch (e) {
      error = await explain(e, source);
    } finally {
      loading = false;
    }
  }

  let asLeft = left !== null;
  $effect(() => {
    void mark;
    if (asLeft) {
      asLeft = false;
      return;
    }
    items = [];
    void load(null);
  });
  $effect(() => {
    if (!loading && !error) app.nav.keep(route, mark, { items, next });
  });

  /** Refresh (ADR-0044): the first page afresh, replacing the rows once it comes. */
  async function refresh() {
    const source = app.sources.get(plugin);
    if (!source) return;
    try {
      const page = await source.browse(null, null, 100);
      items = page.items;
      next = page.next;
      error = null;
    } catch (e) {
      throw new Error(await explain(e, source));
    }
  }
</script>

<section class="page" aria-labelledby="source-title">
  <div class="title-row">
    <h1 id="source-title" class="page-title">{name}</h1>
    <RefreshButton onrefresh={refresh} />
  </div>
  {#if error}
    <p class="problem" role="alert"><Icon name="alert" size={18} />{error}</p>
  {:else if loading && items.length === 0}
    <Skeleton kind="tiles" count={4} />
  {:else if items.length === 0}
    <p class="muted">{t('Nothing here yet.')}</p>
  {/if}
  <ItemList {plugin} {items} hasMore={next !== null} loadingMore={loading} onmore={() => !loading && next && load(next)} />
</section>

<style>
  .problem {
    display: flex;
    gap: var(--jf-space-s2);
    align-items: center;
    color: var(--jf-ink-70);
  }
  .problem :global(svg) {
    color: var(--jf-warning);
  }
  .muted {
    color: var(--jf-ink-70);
  }
</style>
