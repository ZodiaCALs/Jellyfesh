// The sources' likes and playlists (ADR-0024 §2; docs/ui.md "Favourites" and "Playlists"), with
// the core's rules (jf-web's SourceLibraries): every enabled, signed-in source with the library
// capability (API 1.3), its liked songs, albums and artists and its playlists, the first 100 of
// each and more a page at a time. The lists are kept in this browser, so they show at once (offline
// too) with their age. Favourites refreshes the likes and Playlists the playlists: all of them the
// first time the page opens in a visit, then those older than ten minutes when it opens or shows
// again; nothing polls. Read-only: nothing changes on the services. On Favourites, a source whose
// likes all came back empty still shows its name, with "Nothing liked in {Service} yet.", and one
// whose likes failed shows why (`shownOn`).

import { untrack } from 'svelte';
import type { App } from '../app';
import type { Jf } from '../core/wasm';
import type { ItemKind, SourceLibrary, SourceLibraryList, SourceLibraryPart } from '../core/types';
import type { LibraryStore } from '../library/store';
import { CallError, type Plugin } from '../plugins/host';
import { explain, type Sources } from './sources.svelte';
import { toast } from './toast.svelte';

/** The pages that show the lists. */
export type SourceLibraryPage = 'favourites' | 'playlists';

const LIKED: Record<Exclude<SourceLibraryPart, 'playlists'>, ItemKind> = {
  liked_songs: 'Track',
  liked_albums: 'Album',
  liked_artists: 'Artist',
};

function pageOf(part: SourceLibraryPart): SourceLibraryPage {
  return part === 'playlists' ? 'playlists' : 'favourites';
}

/** A page shows a list that has entries, is loading or failed. */
function shows(list: SourceLibraryList): boolean {
  return list.entries.length > 0 || list.loading || list.error !== null;
}

/** A list that came back from its refresh with nothing in it. */
function cameBackEmpty(list: SourceLibraryList): boolean {
  return list.entries.length === 0 && !list.loading && list.error === null && list.refreshed_at_ms !== null;
}

/** A source as Favourites or Playlists shows it. */
export interface ShownSourceLibrary extends SourceLibrary {
  /**
   * Every list it keeps for the page came back empty (Favourites): it shows its name with
   * "Nothing liked in {Service} yet." instead of its lists, which are those empty lists.
   */
  empty: boolean;
}

/**
 * How `page` shows `source` (docs/ui.md, "Favourites" and "Playlists"), or null when it shows
 * nothing of it: the page's lists that have entries, are loading or failed (with why). On
 * Favourites, a source whose likes all came back empty still shows, as `empty`; a list it does not
 * keep, or has not asked for yet, makes it show nothing.
 */
export function shownOn(page: SourceLibraryPage, source: SourceLibrary): ShownSourceLibrary | null {
  const own = source.lists.filter((list) => pageOf(list.part) === page);
  const lists = own.filter(shows);
  if (lists.length > 0) return { ...source, lists, empty: false };
  const empty = own.filter(cameBackEmpty);
  if (page === 'favourites' && empty.length > 0) return { ...source, lists: empty, empty: true };
  return null;
}

/**
 * How Albums or Artists shows `source` (docs/ui.md, "Albums and Artists"): its liked albums or
 * its followed artists, when the list has entries, is loading or failed (with why); nothing when
 * it is empty or the source does not keep it. Read-only, as on Favourites.
 */
export function shownFor(part: 'liked_albums' | 'liked_artists', source: SourceLibrary): ShownSourceLibrary | null {
  const lists = source.lists.filter((list) => list.part === part && shows(list));
  return lists.length > 0 ? { ...source, lists, empty: false } : null;
}

export class SourceLibraries {
  /** Every covered source with its lists, in the order of the sources. */
  all = $state.raw<SourceLibrary[]>([]);
  /** More of a list on its way, by `plugin|part`. */
  loadingMore = $state.raw<ReadonlySet<string>>(new Set());
  /** The sources Favourites shows: their liked songs, albums and artists, or that they like nothing yet. */
  readonly likes = $derived(this.forPage('favourites'));
  /** Some source shows likes on Favourites (or their refresh, or why it failed), not only that it likes nothing yet. */
  readonly anyLiked = $derived(this.likes.some((source) => !source.empty));
  /** The sources with playlists to show (Playlists). */
  readonly playlists = $derived(this.forPage('playlists'));
  /** The sources' liked albums (Albums) and followed artists (Artists), kept and refreshed with the likes. */
  readonly albums = $derived(this.all.map((source) => shownFor('liked_albums', source)).filter((s): s is ShownSourceLibrary => s !== null));
  readonly artists = $derived(this.all.map((source) => shownFor('liked_artists', source)).filter((s): s is ShownSourceLibrary => s !== null));
  private inner: InstanceType<Jf['SourceLibraries']>;
  private readonly first: number;
  /** The pages opened in this visit. */
  private readonly opened = new Set<SourceLibraryPage>();
  private saving: Promise<void> = Promise.resolve();

  constructor(
    private readonly jf: Jf,
    private readonly sources: Sources,
    private readonly store: LibraryStore,
  ) {
    this.inner = new jf.SourceLibraries();
    this.first = jf.source_library_first_page();
  }

  /** The lists as jf-web keeps them, for Radio's seeds (their liked songs). */
  get kept(): InstanceType<Jf['SourceLibraries']> {
    return this.inner;
  }

  /** Reads the lists this browser kept. */
  async init() {
    let cache: string | null = null;
    try {
      cache = await this.store.sourceLibraries();
    } catch {
      // Unreadable: the lists come with the next refresh.
    }
    this.inner.free();
    this.inner = new this.jf.SourceLibraries(cache ?? undefined);
    this.cover();
  }

  /** The sources covered now: on, signed in and with the library capability (call when they change). */
  cover() {
    const covered = this.sources.usable('Library').map((plugin) => ({
      plugin: plugin.id,
      name: plugin.name,
      attribution: plugin.info?.content_policy.attribution ?? null,
    }));
    this.inner.cover(JSON.stringify(covered));
    this.publish();
  }

  /**
   * A source's active account changed (ADR-0029 §1): the lists kept for `to` show at once and, on
   * a switch from another account, refresh; signed-out accounts' lists (`gone`) are forgotten. A
   * first sign-in leaves the lists to the pages that show them, which refresh as they open.
   */
  accountChanged(plugin: Plugin, from: string | null, to: string | null, gone: string[]) {
    for (const id of gone) this.inner.forget_account(plugin.id, id);
    if (to && to !== from) this.inner.switch_account(plugin.id, from !== null && !gone.includes(from) ? from : undefined, to);
    this.save();
    this.cover();
    if (!to || from === null || from === to) return;
    for (const part of JSON.parse(this.inner.stale(plugin.id, Date.now(), true)) as SourceLibraryPart[]) void this.load(plugin, part);
  }

  /** Favourites or Playlists opened or showed again: their lists refresh as the module says. */
  shown(page: SourceLibraryPage) {
    const first = !this.opened.has(page);
    this.opened.add(page);
    const now = Date.now();
    for (const plugin of this.sources.usable('Library')) {
      const parts = JSON.parse(this.inner.stale(plugin.id, now, first)) as SourceLibraryPart[];
      for (const part of parts) if (pageOf(part) === page) void this.load(plugin, part);
    }
  }

  /**
   * A page's Refresh (ADR-0044): every list `page` shows, of every source, loaded again however
   * new; ends once each has answered. The first list that failed says why (its kept entries stay).
   */
  async refresh(page: SourceLibraryPage): Promise<void> {
    const now = Date.now();
    const loads: Promise<void>[] = [];
    for (const plugin of this.sources.usable('Library')) {
      for (const part of JSON.parse(this.inner.stale(plugin.id, now, true)) as SourceLibraryPart[]) {
        if (pageOf(part) === page) loads.push(this.load(plugin, part));
      }
    }
    await Promise.all(loads);
    const failed = this.forPage(page).flatMap((s) => s.lists).find((l) => l.error !== null);
    if (failed?.error) throw new Error(failed.error);
  }

  private async load(plugin: Plugin, part: SourceLibraryPart) {
    const account = plugin.state.accounts?.active ?? null;
    // Another account became active meanwhile: the lists here are its own, and load by themselves.
    const left = () => (plugin.state.accounts?.active ?? null) !== account;
    this.inner.begin(plugin.id, part);
    this.publish();
    try {
      if (part === 'playlists') {
        const page = await plugin.playlists(null, this.first);
        if (left()) return;
        this.inner.playlists(plugin.id, JSON.stringify(page), Date.now());
      } else {
        const page = await plugin.likes(LIKED[part], null, this.first);
        if (left()) return;
        this.inner.likes(plugin.id, part, JSON.stringify(page), Date.now());
      }
    } catch (error) {
      const unsupported = error instanceof CallError && error.plugin === 'Unsupported';
      const why = unsupported ? '' : await explain(error, plugin);
      if (left()) return;
      if (unsupported) this.inner.unsupported(plugin.id, part);
      else this.inner.fail(plugin.id, part, why);
    }
    this.publish();
    this.save();
  }

  /** More of a list (Show More). */
  async more(plugin: string, part: SourceLibraryPart) {
    const key = `${plugin}|${part}`;
    const source = this.sources.get(plugin);
    const cursor = this.inner.next(plugin, part);
    if (!source || !cursor || this.loadingMore.has(key)) return;
    this.loadingMore = new Set([...this.loadingMore, key]);
    try {
      if (part === 'playlists') {
        const page = await source.playlists(cursor, this.first);
        this.inner.more_playlists(plugin, JSON.stringify(page));
      } else {
        const page = await source.likes(LIKED[part], cursor, this.first);
        this.inner.more_likes(plugin, part, JSON.stringify(page));
      }
      this.publish();
      this.save();
    } catch (error) {
      toast(await explain(error, source));
    } finally {
      const loading = new Set(this.loadingMore);
      loading.delete(key);
      this.loadingMore = loading;
    }
  }

  private forPage(page: SourceLibraryPage): ShownSourceLibrary[] {
    return this.all.flatMap((source) => shownOn(page, source) ?? []);
  }

  private publish() {
    this.all = JSON.parse(this.inner.sources()) as SourceLibrary[];
  }

  private save() {
    const cache = this.inner.cache();
    this.saving = this.saving.then(() => this.store.saveSourceLibraries(cache)).catch(() => undefined);
  }
}

/**
 * For Favourites and Playlists, from their setup: the page's lists refresh as it opens, when the
 * sources change (one signs in or is turned off) and when the browser tab shows again.
 */
export function useSourceLibrary(app: App, page: SourceLibraryPage) {
  $effect(() => {
    void app.sources.revision;
    untrack(() => {
      app.sourceLibraries.cover();
      app.sourceLibraries.shown(page);
    });
  });
  $effect(() => {
    const again = () => {
      if (document.visibilityState === 'visible') app.sourceLibraries.shown(page);
    };
    document.addEventListener('visibilitychange', again);
    return () => document.removeEventListener('visibilitychange', again);
  });
}
