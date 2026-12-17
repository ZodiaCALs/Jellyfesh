// For You (docs/ui.md, "For You"; ADR-0031 §2), by jf-web's rules (for_you): a shelf for each
// ready source that recommends (its first page, up to 20 items, in its order), titled with its
// name, with "Updated {time} ago"; then Because You Played {artist} shelves from recent plays, from
// the library and the song's source. What was kept shows at once, then each part refreshes when the
// page shows: after 30 minutes, and Because You Played also after a newer play (nothing polls). A source that fails says why, with Try Again; one
// whose for-user answers `unsupported` gets no shelf and is not asked again until its version changes.
// Switching a source's account reloads its shelf; signing out drops it. Free, not Pro.

import type { Jf } from '../core/wasm';
import type { Item } from '../core/types';
import { artistNamed } from '../items';
import { CallError } from '../plugins/host';
import type { Store } from '../plugins/storage';
import type { Collections } from './collections.svelte';
import type { Library } from './library.svelte';
import { explain, isReady, type Sources } from './sources.svelte';

/** A source's shelf as the page shows it. */
export interface ForYouShelf {
  plugin: string;
  name: string;
  attribution: string | null;
  items: Item[];
  refreshed_at_ms: number | null;
  loading: boolean;
  error: string | null;
}

/** An item of a Because You Played shelf: a library album or song, or a source's item. */
export type BecauseItem = { kind: 'album'; id: string } | { kind: 'track'; key: string } | { kind: 'source'; plugin: string; item: Item };

export interface ForYouView {
  sources: ForYouShelf[];
  because: { artist: string; items: BecauseItem[] }[];
  because_loading: boolean;
  because_refreshed_at_ms: number | null;
}

interface Seed {
  artist: string;
  page: { plugin: string; artist_id: string } | null;
  played: string;
}

/** Where the page keeps For You between visits (the plugin store's globals). */
const CACHE = 'for-you';

export class ForYou {
  view = $state.raw<ForYouView>({ sources: [], because: [], because_loading: false, because_refreshed_at_ms: null });
  private inner: InstanceType<Jf['ForYou']>;
  private readonly limits: { source_items: number; shelf_items: number };

  constructor(
    private readonly jf: Jf,
    private readonly store: Store,
    private readonly sources: Sources,
    private readonly library: Library,
    private readonly collections: Collections,
  ) {
    this.inner = new jf.ForYou(undefined);
    this.limits = JSON.parse(jf.for_you_limits());
  }

  async init() {
    let cache: string | null = null;
    try {
      cache = await this.store.getGlobal<string>(CACHE);
    } catch {
      // Unreadable: the shelves come with the next refresh.
    }
    this.inner.free();
    this.inner = new this.jf.ForYou(cache ?? undefined);
    this.publish();
  }

  /** The ready sources that recommend, with their active accounts and versions. */
  private covered(): string {
    return JSON.stringify(
      this.sources
        .usable('Recommendations')
        .filter((p) => p.info?.playback_mode !== 'Remote')
        .map((p) => ({
          plugin: p.id,
          name: p.name,
          attribution: p.info?.content_policy.attribution ?? null,
          account: p.state.accounts?.active ?? null,
          version: p.info?.version ?? p.entry.version,
        })),
    );
  }

  private publish() {
    this.view = JSON.parse(this.inner.view(this.covered())) as ForYouView;
  }

  private save() {
    void this.store.setGlobal(CACHE, this.inner.cache()).catch(() => undefined);
  }

  /** The latest counted play's time: Because You Played is made again once it changes (ADR-0031 §2). */
  private newestPlay(): number | undefined {
    return this.collections.recentlyPlayed(1)[0]?.last_played_ms ?? undefined;
  }

  /** The page (or the phones' Home section) showed, or Try Again for `plugin`: what is stale refreshes. */
  refresh(plugin: string | null = null) {
    const start = JSON.parse(this.inner.refresh(plugin ?? undefined, this.covered(), this.newestPlay(), Date.now())) as { sources: string[]; because: boolean };
    this.publish();
    for (const id of start.sources) void this.loadSource(id);
    if (start.because) void this.loadBecause();
  }

  /**
   * The page's Refresh (ADR-0044): every shelf and Because You Played, however new, as the core's
   * `Refresh { ForYou }`; ends once each has answered. The first source that failed says why.
   */
  async refreshEverything(): Promise<void> {
    const start = JSON.parse(this.inner.refresh_everything(this.covered(), Date.now())) as { sources: string[]; because: boolean };
    this.publish();
    await Promise.all([...start.sources.map((id) => this.loadSource(id)), start.because ? this.loadBecause() : null]);
    const failed = this.view.sources.find((s) => s.error !== null);
    if (failed?.error) throw new Error(failed.error);
  }

  private async loadSource(id: string) {
    const source = this.sources.get(id);
    if (!source) return;
    const account = source.state.accounts?.active ?? undefined;
    let items: string | undefined;
    let error: string | undefined;
    try {
      items = JSON.stringify((await source.forUser(this.limits.source_items)).items);
    } catch (problem) {
      if (problem instanceof CallError && problem.plugin === 'Unsupported') {
        // It doesn't recommend for the person (Jellyfin, Subsonic): no shelf.
        this.inner.on_unsupported(id, account, source.state.accounts?.active ?? undefined);
        this.save();
        this.publish();
        return;
      }
      error = await explain(problem, source);
    }
    this.inner.on_source(id, account, items, error, source.state.accounts?.active ?? undefined, Date.now());
    this.save();
    this.publish();
  }

  private async loadBecause() {
    const seeds = JSON.parse(this.collections.forYouSeeds()) as Seed[];
    const from = this.newestPlay();
    const pages: [number, Item[]][] = [];
    await Promise.all(
      seeds.map(async (seed, index) => {
        const source = seed.page ? this.sources.get(seed.page.plugin) : undefined;
        if (!seed.page || !source || !isReady(source, 'Browse')) return;
        try {
          pages.push([index, (await source.browse(artistNamed(seed.page.artist_id, seed.artist), null, this.limits.shelf_items)).items]);
        } catch {
          // That artist's page gives nothing this time.
        }
      }),
    );
    this.inner.on_because(this.library.forYouBecause(JSON.stringify(seeds), JSON.stringify(pages)), from, Date.now());
    this.save();
    this.publish();
  }

  /** A source's account changed: signed-out accounts' shelves go, and its shelf reloads. */
  accountChanged(plugin: string, gone: string[]) {
    for (const account of gone) this.inner.forget(plugin, account);
    this.refresh(plugin);
  }
}
