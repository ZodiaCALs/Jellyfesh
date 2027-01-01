// AI Sorting in Jellyfesh Web (ADR-0030 §10; docs/ui.md "AI Sorting"): groups a Jellyfesh playlist
// or a source's playlist by language, singer, style or mood, as the core does. jf-web decides
// (core/jf-web/src/ai_sorting.rs, after jf-core's): what each facet needs, the text each song is
// sorted by, the remembered verdicts, the groups and their order, Sort Playlist and Make a Playlist
// for Each Group. This runs a grouping one step at a time (it reads a song's lyrics, or asks the
// AI Sorting plugin through its worker), keeps the remembered verdicts in this browser (IndexedDB,
// as the web keeps its other data) and holds the sheet "Sort “{playlist}”". The browser has no text
// model: the plugin's plan says Mood is unavailable, and Style groups by tags only.

import type { Jf } from '../core/wasm';
import type {
  AiSortingNeed,
  GroupBy,
  GroupView,
  GroupWord,
  Item,
  Lyrics,
  Saved,
  SheetStep,
  SortCollection,
  Sorter,
  SortingStep,
} from '../core/types';
import { language, t } from '../i18n/index.svelte';
import type { Plugin, PluginHost } from '../plugins/host';
import type { Store } from '../plugins/storage';
import type { AiLyrics } from './aiLyrics.svelte';
import type { Collections } from './collections.svelte';
import type { Files } from './files';
import { LIBRARY, type Library } from './library.svelte';
import type { Pro } from './pro.svelte';
import { toast } from './toast.svelte';

/** Where the remembered verdicts are kept (the store's `global`). */
const CACHE = 'ai-sorting-verdicts';
/** A source's playlist: songs fetched at most, one more than a grouping takes (jf-web refuses more). */
const FETCH_SONGS = 10_001;

/** What the sheet sorts: a Jellyfesh playlist, or a source's playlist and its item. */
export interface SortTarget {
  collection: SortCollection;
  /** Its name, for the sheet's title and the groups' playlists ("{name} – {group}"). */
  name: string;
  /** A source's playlist, whose songs are fetched to be grouped. */
  item: Item | null;
}

/** Group By's choices, in order. */
export const FACETS: GroupBy[] = ['Language', 'Singer', 'Style', 'Mood'];

/** Group By's words. */
export function facetName(by: GroupBy): string {
  switch (by) {
    case 'Language':
      return t('Language');
    case 'Singer':
      return t('Singer');
    case 'Style':
      return t('Style');
    case 'Mood':
      return t('Mood');
  }
}

/** A language by its BCP 47 tag, as the browser names it in the app's language. */
function languageName(tag: string): string | null {
  try {
    return new Intl.DisplayNames([language()], { type: 'language', fallback: 'none' }).of(tag) ?? null;
  } catch {
    return null;
  }
}

/** A group's name: the app's word for it, the browser's name for a language, or as written. */
export function groupName(word: GroupWord): string {
  switch (word.type) {
    case 'Cantonese':
      return t('Cantonese');
    case 'Instrumental':
      return t('Instrumental');
    case 'UnknownLanguage':
      return t('Unknown Language');
    case 'Language':
      return languageName(word.tag) ?? word.tag;
    case 'UnknownSinger':
      return t('Unknown Singer');
    case 'UnknownStyle':
      return t('Unknown Style');
    case 'Name':
      return word.name;
    case 'NotSorted':
      return t('Not Sorted');
    case 'Mood':
      switch (word.mood) {
        case 'calm':
          return t('Calm');
        case 'upbeat':
          return t('Upbeat');
        case 'sad':
          return t('Sad');
        case 'romantic':
          return t('Romantic');
        case 'unclear':
          return t('Unclear');
        case 'no-lyrics':
          return t('No Lyrics');
      }
      break;
    case 'Style':
      switch (word.style) {
        case 'pop':
          return t('Pop');
        case 'rock':
          return t('Rock');
        case 'metal':
          return t('Metal');
        case 'hip-hop':
          return t('Hip-Hop');
        case 'rnb':
          return t('R&B & Soul');
        case 'electronic':
          return t('Electronic');
        case 'jazz':
          return t('Jazz');
        case 'blues':
          return t('Blues');
        case 'classical':
          return t('Classical');
        case 'folk':
          return t('Folk');
        case 'country':
          return t('Country');
        case 'latin':
          return t('Latin');
        case 'reggae':
          return t('Reggae');
        case 'soundtrack':
          return t('Soundtrack');
        case 'world':
          return t('World');
        case 'easy-listening':
          return t('Easy Listening');
      }
  }
  return '';
}

/** A group's own playlist: "{name} – {group}". */
export function groupPlaylistName(playlist: string, group: string): string {
  return `${playlist} – ${group}`;
}

export class AiSorting {
  /** The plugin's plan: asked when it, its settings or Pro change. */
  plan = $state.raw<Sorter['plan']>('asking');
  /** The sheet "Sort “{playlist}”" is open, for this. */
  sheet = $state.raw<SortTarget | null>(null);
  /** Bumps whenever the grouping moves on or the plugin changes. */
  revision = $state(0);
  private inner: InstanceType<Jf['AiSorting']>;
  private key = '';
  /** The grouping's steps are being run. */
  private pumping = false;
  /** The plugin the running grouping asks. */
  private sorting: Plugin | null = null;
  /** Bumps when what a grouping waits for (its plugin, a source's songs) is no longer wanted. */
  private generation = 0;

  constructor(
    private readonly jf: Jf,
    private readonly host: PluginHost,
    private readonly pro: Pro,
    private readonly store: Store,
    private readonly collections: Collections,
    private readonly library: Library,
    private readonly files: Files,
    private readonly aiLyrics: AiLyrics,
  ) {
    this.inner = new jf.AiSorting();
    host.onChange(() => void this.refresh());
    pro.onChange((active) => {
      // Turning Pro off stops a grouping; nothing is deleted (as in the core).
      if (!active) this.cancel();
      void this.refresh();
    });
  }

  /** Loads the verdicts earlier visits remembered. */
  async init() {
    const cache = await this.store.getGlobal<string>(CACHE).catch(() => null);
    if (cache) {
      this.inner.free();
      this.inner = new this.jf.AiSorting(cache);
    }
  }

  /** The AI Sorting plugin: the first enabled one that runs. */
  plugin(): Plugin | undefined {
    return this.host.plugins.find((p) => p.state.enabled && !p.blocked && p.declares('SortSongs'));
  }

  /** Sort… is offered (on a playlist's own page) while the plugin is on; Pro is asked for after. */
  get available(): boolean {
    void this.revision;
    return this.plugin() !== undefined;
  }

  /** How many verdicts are remembered. */
  get remembered(): number {
    void this.revision;
    return this.inner.remembered();
  }

  /** The plugin as jf-web takes it: its build, its settings in use (a change in them means its
   *  remembered verdicts no longer count, as in the core) and its plan. */
  private sorter(): string | undefined {
    const plugin = this.plugin();
    if (!plugin) return undefined;
    const sorter: Sorter = {
      plugin: plugin.id,
      version: plugin.info?.version ?? plugin.entry.version,
      api_version: plugin.info?.api_version ?? '',
      settings: plugin.settings,
      plan: this.plan,
    };
    return JSON.stringify(sorter);
  }

  /** Asks the plugin's plan again when it, its settings or Pro changed. */
  async refresh() {
    this.revision += 1;
    const plugin = this.plugin();
    const key = plugin
      ? `${plugin.id}\u0000${plugin.info?.version ?? plugin.entry.version}\u0000${JSON.stringify(plugin.state.settings ?? null)}\u0000${this.pro.active}`
      : '';
    if (key === this.key) return;
    this.key = key;
    this.plan = 'asking';
    if (!plugin || !this.pro.active) return;
    try {
      const plan = await plugin.sorterPlan();
      if (this.key === key) this.plan = { ready: plan };
    } catch (error) {
      if (this.key === key) this.plan = { failed: this.said(error) };
    }
  }

  /** What grouping by `by` needs first. */
  need(by: GroupBy): AiSortingNeed {
    const facets = JSON.parse(this.jf.ai_sorting_facets(this.sorter(), this.pro.active)) as { by: GroupBy; need: AiSortingNeed }[];
    return facets.find((f) => f.by === by)?.need ?? { type: 'Nothing' };
  }

  /** Sort…: the sheet, or the Pro sheet while Pro is inactive. */
  open(target: SortTarget) {
    if (!this.pro.active) {
      this.pro.sheet = true;
      return;
    }
    this.sheet = target;
  }

  /** Closes the sheet: a grouping still running (or still fetching its songs) stops, and what it
   *  sorted stays remembered. */
  close() {
    this.cancel();
    this.sheet = null;
  }

  /** The facet of the grouping kept for `collection`, which its sheet shows again. */
  keptBy(collection: SortCollection): GroupBy | null {
    const by = this.inner.kept_by(JSON.stringify(collection));
    return by ? (JSON.parse(by) as GroupBy) : null;
  }

  /** Where the sheet of `collection` is, with `by` chosen. */
  step(collection: SortCollection, by: GroupBy | null): SheetStep {
    void this.revision;
    void this.plan;
    return JSON.parse(this.inner.sheet(JSON.stringify(collection), by ?? undefined, this.sorter(), this.pro.active)) as SheetStep;
  }

  /** Group By: groups the sheet's songs by `by`, or opens the Pro sheet first. A facet that cannot
   *  be grouped by here only shows why; a grouping already running or done stays. */
  async group(target: SortTarget, by: GroupBy) {
    const need = this.need(by);
    if (need.type === 'Pro') {
      this.pro.sheet = true;
      return;
    }
    if (need.type !== 'Nothing') return;
    const now = this.step(target.collection, by).type;
    if (now === 'Running' || now === 'Done') return;
    const plugin = this.plugin();
    if (!plugin) return;
    const generation = ++this.generation;
    try {
      // The plugin's build fingerprints what it answers; the sources' policies say where their
      // songs' verdicts may be kept.
      await plugin.verify();
      const collection = target.collection;
      if (collection.kind === 'playlist') {
        await this.verify(this.collections.entries(collection.id).map((e) => e.plugin));
        if (generation !== this.generation) return;
        this.sorting = plugin;
        this.inner.group_playlist(
          this.collections.core,
          this.library.catalogue,
          collection.id,
          by,
          this.sorter(),
          this.pro.active,
          this.policies(),
          Date.now(),
        );
      } else {
        const source = this.host.get(collection.plugin);
        if (!source || !target.item) return;
        await this.verify([collection.plugin]);
        const songs = await this.songsOf(source, target.item);
        if (generation !== this.generation) return;
        this.sorting = plugin;
        this.inner.group_source(
          collection.plugin,
          collection.id,
          collection.item_kind,
          JSON.stringify(songs),
          by,
          this.sorter(),
          this.pro.active,
          this.policies(),
          Date.now(),
        );
      }
    } catch (error) {
      // The core's refusal (no Pro, too many songs, …) or the source's error, as the apps show it.
      if (generation === this.generation) toast(this.said(error));
      return;
    } finally {
      this.revision += 1;
    }
    void this.pump();
  }

  /** Cancel: the grouping stops; the verdicts it got stay remembered. */
  cancel() {
    this.generation += 1;
    this.inner.cancel();
    this.revision += 1;
  }

  /** Sort Playlist: the playlist's songs in group order. Returns whether it was done; a refusal
   *  shows as a toast. */
  sortPlaylist(target: SortTarget): boolean {
    const collection = target.collection;
    if (collection.kind !== 'playlist') return false;
    try {
      this.collections.update((inner) => this.inner.sort_playlist(inner, collection.id, this.pro.active, Date.now()));
      return true;
    } catch (error) {
      toast(this.said(error));
      return false;
    }
  }

  /** Make a Playlist for Each Group: "{name} – {group}" for each group listed. Returns whether it
   *  was done; a refusal shows as a toast. */
  makePlaylists(target: SortTarget, groups: GroupView[]): boolean {
    const names = groups.map((g) => ({ group: g.key, name: groupPlaylistName(target.name, groupName(g.word)) }));
    try {
      this.collections.update((inner) => this.inner.make_playlists(inner, JSON.stringify(names), this.pro.active, Date.now()));
      return true;
    } catch (error) {
      toast(this.said(error));
      return false;
    }
  }

  /** Clear Sorting Results (Settings › Extensions › AI Sorting): forgets every verdict. */
  clearResults() {
    this.inner.clear_results();
    this.keep();
    this.revision += 1;
  }

  // ---- internals ------------------------------------------------------------------------------

  /** Why something was refused or failed, in the person's language where the plugin or the host has words. */
  private said(error: unknown): string {
    const text = error instanceof Error ? error.message : String(error);
    return this.plugin()?.say(text) ?? text;
  }

  /** Runs the grouping's steps until it is done, has failed or was cancelled; then keeps what it
   *  learned. One run at a time: a grouping started meanwhile is picked up by the same loop. */
  private async pump() {
    if (this.pumping) return;
    this.pumping = true;
    try {
      for (;;) {
        const step = JSON.parse(this.inner.step()) as SortingStep;
        this.revision += 1;
        if (step.type === 'Idle') break;
        if (step.type === 'Lyrics') {
          const { own, made } = await this.lyricsOf(step.song);
          this.inner.lyrics(step.job, step.index, own ? JSON.stringify(own) : undefined, made ? JSON.stringify(made) : undefined);
          continue;
        }
        const plugin = this.sorting;
        if (!plugin) {
          this.inner.cancel();
          continue;
        }
        try {
          this.inner.classified(step.job, JSON.stringify(await plugin.classify(step.facet, step.songs)));
        } catch (error) {
          this.inner.failed(step.job, this.said(error));
        }
      }
    } finally {
      this.pumping = false;
      this.revision += 1;
      this.keep();
    }
  }

  /** A song's own lyrics (its lyrics file or tags, or its source's) and those AI Lyrics made. */
  private async lyricsOf(song: Saved): Promise<{ own: Lyrics | null; made: Lyrics | null }> {
    let own: Lyrics | null = null;
    try {
      if (song.plugin === LIBRARY) {
        own = await this.files.libraryLyrics(song.item.id);
      } else {
        const source = this.host.get(song.plugin);
        if (source && !source.blocked && source.declares('Lyrics')) own = await source.lyrics(song.item);
      }
    } catch {
      // No lyrics to go by.
    }
    return { own, made: this.aiLyrics.madeFor(song) };
  }

  /** A source's playlist's songs, page by page. */
  private async songsOf(source: Plugin, item: Item): Promise<Item[]> {
    const songs: Item[] = [];
    let cursor: string | null = null;
    do {
      const page = await source.browse(item, cursor, 100);
      for (const song of page.items) if (song.kind === 'Track') songs.push(song);
      cursor = page.next;
    } while (cursor && songs.length < FETCH_SONGS);
    return songs;
  }

  /** Reads the packages of the sources `plugins` name, for their content policies. */
  private async verify(plugins: string[]) {
    const ids = [...new Set(plugins)].filter((id) => id !== LIBRARY);
    await Promise.all(ids.map((id) => this.host.get(id)?.verify().catch(() => undefined)));
  }

  /** The sources' content policies and names, by plugin. */
  private policies(): string {
    const policies: Record<string, unknown> = {};
    for (const plugin of this.host.plugins) {
      if (plugin.info) policies[plugin.id] = { ...plugin.info.content_policy, name: plugin.info.name };
    }
    return JSON.stringify(policies);
  }

  /** Keeps the remembered verdicts in this browser when they changed. */
  private keep() {
    const cache = this.inner.take_cache();
    if (cache !== undefined) void this.store.setGlobal(CACHE, cache).catch(() => undefined);
  }
}
