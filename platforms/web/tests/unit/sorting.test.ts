// AI Sorting in Jellyfesh Web (ADR-0030 §10): the plugin's answers as the host reads them from a
// component (API 1.4, `sorter`), and the page's groupings with jf-web (the wasm build, `npm run
// wasm`), an invented plugin and an invented source.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { Item, Lyrics, PlaylistEntry, SortFacet, SortSong, SortVerdict } from '../../src/lib/core/types';
import type { Jf } from '../../src/lib/core/wasm';
import { facetToJco, sorterPlanFromJco, sortSongToJco, verdictsFromJco } from '../../src/lib/plugins/convert';
import type { PluginHost } from '../../src/lib/plugins/host';
import type { Store } from '../../src/lib/plugins/storage';
import type { AiLyrics } from '../../src/lib/state/aiLyrics.svelte';
import { AiSorting, groupName, type SortTarget } from '../../src/lib/state/aiSorting.svelte';
import type { Collections } from '../../src/lib/state/collections.svelte';
import type { Files } from '../../src/lib/state/files';
import type { Library } from '../../src/lib/state/library.svelte';
import type { Pro } from '../../src/lib/state/pro.svelte';

describe('the sorter’s answers', () => {
  it('reads a plan, Mood unavailable without a text model', () => {
    const plan = sorterPlanFromJco({
      engine: 'AI Sorting',
      facets: [
        { facet: 'language', need: { tag: 'nothing' } },
        { facet: 'style', need: { tag: 'nothing' } },
        { facet: 'mood', need: { tag: 'unavailable', val: 'there is no text model on this device' } },
      ],
      lyrics: true,
    });
    expect(plan).toEqual({
      engine: 'AI Sorting',
      facets: [
        { facet: 'Language', need: 'Nothing' },
        { facet: 'Style', need: 'Nothing' },
        { facet: 'Mood', need: { Unavailable: 'there is no text model on this device' } },
      ],
      lyrics: true,
    });
    expect(sorterPlanFromJco({ engine: 'x', facets: [{ facet: 'mood', need: { tag: 'model', val: 'granite' } }], lyrics: false }).facets[0].need).toEqual({
      Model: 'granite',
    });
  });

  it('sends songs as text, without the fields a song lacks', () => {
    expect(facetToJco('Language')).toBe('language');
    expect(facetToJco('Mood')).toBe('mood');
    expect(
      sortSongToJco({ key: 3, title: '月亮代表我的心', artist: '邓丽君', album: null, genres: ['C-Pop'], language: 'zh', lyrics: null }),
    ).toEqual({ key: 3, title: '月亮代表我的心', artist: '邓丽君', album: undefined, genres: ['C-Pop'], language: 'zh', lyrics: undefined });
  });

  it('reads verdicts', () => {
    expect(verdictsFromJco([{ key: 0, group: 'ja', basis: 'lyrics', confidence: 0.9 }])).toEqual([
      { key: 0, group: 'ja', basis: 'Lyrics', confidence: 0.9 },
    ]);
  });
});

// ---- the page's groupings ----------------------------------------------------------------------

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

const SOURCE = 'org.example.music';
const SORTER = 'org.jellyfesh.ai-sorting';

function song(id: string, title: string, artist: string): Item {
  return {
    id,
    kind: 'Track',
    title,
    artist,
    album: null,
    album_id: null,
    artist_id: null,
    duration_ms: 200_000,
    track_number: null,
    disc_number: null,
    year: null,
    child_count: null,
    isrc: null,
    artwork: null,
    explicit: false,
    playable: true,
    unplayable: null,
  } as Item;
}

function lyrics(...lines: string[]): Lyrics {
  return { doc: { lines: lines.map((text) => ({ text })) }, timeline: {}, synced: false } as unknown as Lyrics;
}

/** The manifest's content policy, the permissive default. */
const POLICY = {
  unified_search: true,
  mixed_queue: true,
  library_storage: 'Full',
  metadata_ttl_secs: null,
  lyrics_sync: true,
  attribution: null,
  qualities: [],
};

/** An invented AI Sorting plugin: Japanese for kana, English otherwise; Mood needs a text model. */
function sorterPlugin(asked: SortSong[][]) {
  return {
    id: SORTER,
    state: { enabled: true, settings: null },
    /** The settings in use, defaults filled in. */
    settings: { cantonese: true, use_lyrics: true } as Record<string, unknown>,
    blocked: null,
    entry: { version: '0.0.10' },
    info: { version: '0.0.10', api_version: '1.4', content_policy: POLICY },
    declares: (c: string) => c === 'SortSongs',
    verify: async () => {},
    sorterPlan: async () => ({
      engine: 'AI Sorting',
      facets: [
        { facet: 'Language', need: 'Nothing' },
        { facet: 'Style', need: 'Nothing' },
        { facet: 'Mood', need: { Unavailable: 'there is no text model on this device' } },
      ],
      lyrics: true,
    }),
    classify: async (_facet: SortFacet, songs: SortSong[]): Promise<SortVerdict[]> => {
      asked.push(songs);
      return songs.map((s) => ({
        key: s.key,
        group: /[぀-ヿ]/.test(`${s.title}${s.lyrics ?? ''}`) ? 'ja' : 'en',
        basis: s.lyrics ? 'Lyrics' : 'Title',
        confidence: 0.9,
      }));
    },
  };
}

/** An invented source with lyrics for one song. */
const source = {
  id: SOURCE,
  state: { enabled: true, settings: null },
  blocked: null,
  info: { version: '1.0.0', api_version: '1.3', content_policy: POLICY },
  declares: (c: string) => c === 'Lyrics' || c === 'Browse',
  verify: async () => {},
  lyrics: async (item: Item) => (item.id === 's3' ? lyrics('灯台のあかり', '波にゆれて') : null),
  browse: async () => ({ items: [song('s1', 'Night Ferry', 'Tidal Choir'), song('s3', 'Lights', 'Tidal Choir')], next: null }),
};

function memoryStore() {
  const kept = new Map<string, unknown>();
  return {
    kept,
    store: {
      getGlobal: async (name: string) => kept.get(name) ?? null,
      setGlobal: async (name: string, value: unknown) => void kept.set(name, value),
    } as unknown as Store,
  };
}

function setUp(kept = memoryStore()) {
  const asked: SortSong[][] = [];
  const sorter = sorterPlugin(asked);
  const plugins = [sorter, source];
  const host = { plugins, onChange: () => () => {}, get: (id: string) => plugins.find((p) => p.id === id) } as unknown as PluginHost;
  const pro = { active: true, sheet: false, onChange: () => () => {} };
  const inner = new jf.Collections();
  const collections = {
    core: inner,
    entries: (id: number) => JSON.parse(inner.entries(id, 0, 100_000)) as PlaylistEntry[],
    update: <T>(run: (c: typeof inner) => T) => run(inner),
  } as unknown as Collections;
  const library = { catalogue: new jf.Library() } as unknown as Library;
  const files = { libraryLyrics: async () => null } as unknown as Files;
  const aiLyrics = { madeFor: () => null } as unknown as AiLyrics;
  const sorting = new AiSorting(jf as unknown as Jf, host, pro as unknown as Pro, kept.store, collections, library, files, aiLyrics);
  return { sorting, asked, inner, pro, kept, sorter };
}

/** Waits for the grouping's steps to run out. */
async function settled(sorting: AiSorting, target: SortTarget, by: 'Language' | 'Singer') {
  for (let i = 0; i < 100; i++) {
    const step = sorting.step(target.collection, by);
    if (step.type !== 'Running' && step.type !== 'Starting') return step;
    await new Promise((resolve) => setTimeout(resolve, 0));
  }
  throw new Error('the grouping did not end');
}

describe('AI Sorting on the page', () => {
  it('groups a playlist by language, remembers the verdicts, sorts the playlist and makes playlists', async () => {
    const { sorting, asked, inner, kept } = setUp();
    await sorting.refresh();
    const songs = [
      { plugin: SOURCE, item: song('s1', 'Night Ferry', 'Tidal Choir') },
      { plugin: SOURCE, item: song('s3', 'Lights', 'Tidal Choir') },
      { plugin: SOURCE, item: song('s2', 'Still Water', 'Glass Harbour') },
    ];
    const id = inner.create_playlist('Mix', 1);
    inner.add_to_playlist(id, JSON.stringify(songs), undefined, 2);
    const target: SortTarget = { collection: { kind: 'playlist', id }, name: 'Mix', item: null };

    // Mood says why it is unavailable, with the plugin's words; the others need nothing.
    expect(sorting.need('Mood')).toEqual({ type: 'Unavailable', reason: 'there is no text model on this device' });
    expect(sorting.need('Language')).toEqual({ type: 'Nothing' });
    expect(sorting.step(target.collection, 'Mood')).toEqual({ type: 'Unavailable', reason: 'there is no text model on this device' });

    await sorting.group(target, 'Language');
    const done = await settled(sorting, target, 'Language');
    expect(done.type).toBe('Done');
    if (done.type !== 'Done') return;
    expect(done.groups.map((g) => [groupName(g.word), g.songs])).toEqual([
      ['English', 2],
      ['Japanese', 1],
    ]);
    expect(done.can_sort_playlist).toBe(true);
    // One call, the source's lyrics sent with its song.
    expect(asked).toHaveLength(1);
    expect(asked[0].find((s) => s.title === 'Lights')?.lyrics).toBe('灯台のあかり\n波にゆれて');
    // The sheet opens again on the kept grouping.
    expect(sorting.keptBy(target.collection)).toBe('Language');

    // Sort Playlist: English first, then Japanese, each in the playlist's order.
    expect(sorting.sortPlaylist(target)).toBe(true);
    expect((JSON.parse(inner.entries(id, 0, 100)) as PlaylistEntry[]).map((e) => e.item.title)).toEqual(['Night Ferry', 'Still Water', 'Lights']);
    // Make a Playlist for Each Group: "{name} – {group}".
    expect(sorting.makePlaylists(target, done.groups)).toBe(true);
    const names = (JSON.parse(inner.playlists()) as { name: string }[]).map((p) => p.name);
    expect(names).toContain('Mix – English');
    expect(names).toContain('Mix – Japanese');

    // The verdicts are kept in this browser: the next visit asks the plugin nothing for them.
    expect(typeof kept.kept.get('ai-sorting-verdicts')).toBe('string');
    const again = setUp(kept);
    await again.sorting.init();
    await again.sorting.refresh();
    expect(again.sorting.remembered).toBe(3);
    const copy = again.inner.create_playlist('Mix', 1);
    again.inner.add_to_playlist(copy, JSON.stringify(songs), undefined, 2);
    const later: SortTarget = { collection: { kind: 'playlist', id: copy }, name: 'Mix', item: null };
    await again.sorting.group(later, 'Language');
    expect((await settled(again.sorting, later, 'Language')).type).toBe('Done');
    expect(again.asked).toHaveLength(0);
  });

  it('groups a source playlist by singer, and Clear Sorting Results forgets every verdict', async () => {
    const { sorting, kept } = setUp();
    await sorting.refresh();
    const target: SortTarget = {
      collection: { kind: 'source', plugin: SOURCE, id: 'p1', item_kind: 'Playlist' },
      name: 'Evening Walk',
      item: { ...song('p1', 'Evening Walk', ''), kind: 'Playlist' },
    };
    await sorting.group(target, 'Singer');
    const done = await settled(sorting, target, 'Singer');
    expect(done.type).toBe('Done');
    if (done.type !== 'Done') return;
    expect(done.groups.map((g) => [groupName(g.word), g.songs])).toEqual([['Tidal Choir', 2]]);
    // A source playlist offers its groups' playlists, not Sort Playlist.
    expect(done.can_sort_playlist).toBe(false);
    expect(done.can_make_playlists).toBe(true);

    await sorting.group(target, 'Language');
    expect((await settled(sorting, target, 'Language')).type).toBe('Done');
    expect(sorting.remembered).toBe(2);
    sorting.clearResults();
    expect(sorting.remembered).toBe(0);
    expect(new jf.AiSorting(kept.kept.get('ai-sorting-verdicts') as string).remembered()).toBe(0);
  });

  it('asks the plugin again once its settings change, as the core does', async () => {
    const { sorting, asked, inner, sorter } = setUp();
    await sorting.refresh();
    const songs = [{ plugin: SOURCE, item: song('s1', 'Night Ferry', 'Tidal Choir') }];
    // Each time a playlist of its own, so each is a new grouping.
    const group = async () => {
      const id = inner.create_playlist('Mix', 1);
      inner.add_to_playlist(id, JSON.stringify(songs), undefined, 2);
      const target: SortTarget = { collection: { kind: 'playlist', id }, name: 'Mix', item: null };
      await sorting.group(target, 'Language');
      expect((await settled(sorting, target, 'Language')).type).toBe('Done');
    };
    await group();
    expect(asked).toHaveLength(1);
    // The same settings: remembered.
    await group();
    expect(asked).toHaveLength(1);
    // Cantonese off: what was remembered with it on no longer counts.
    sorter.settings = { ...sorter.settings, cantonese: false };
    await group();
    expect(asked).toHaveLength(2);
  });

  it('opens the Pro sheet while Pro is inactive', () => {
    const { sorting, pro } = setUp();
    pro.active = false;
    sorting.open({ collection: { kind: 'playlist', id: 1 }, name: 'Mix', item: null });
    expect(pro.sheet).toBe(true);
    expect(sorting.sheet).toBeNull();
  });
});
