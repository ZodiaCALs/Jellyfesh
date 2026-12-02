// The v0.0.9 rules behind rows, cards, Favourites and Search (docs/ui.md, "Rows and cards",
// "Favourites", "Search"; ADR-0027): which sources a search asks, how Favourites shows a source
// whose likes came back empty or failed, the words of a plugin's error, a card's menu, and the
// song menu of a source's song wherever it shows (its album, artist and link).

import { describe, expect, it } from 'vitest';
import type { App } from '../../src/lib/app';
import type { Capability, Item, Row, SourceLibrary, SourceLibraryList } from '../../src/lib/core/types';
import { cardMenu, goToAlbum, goToArtist, heartOf, itemMenu, rowLinks } from '../../src/lib/items';
import { pluginErrorText } from '../../src/lib/plugins/convert';
import { LIBRARY } from '../../src/lib/state/library.svelte';
import { shownFor, shownOn } from '../../src/lib/state/sourceLibrary.svelte';
import { isReady, type ReadySource } from '../../src/lib/state/sources.svelte';

function item(kind: Item['kind'], id: string, more: Partial<Item> = {}): Item {
  return {
    id,
    kind,
    title: `Invented ${kind} ${id}`,
    artist: null,
    album: null,
    album_id: null,
    artist_id: null,
    duration_ms: null,
    track_number: null,
    disc_number: null,
    year: null,
    child_count: null,
    isrc: null,
    artwork: null,
    explicit: false,
    playable: true,
    unplayable: null,
    ...more,
  };
}

describe('the sources a search asks (ADR-0027 §3)', () => {
  function source(capabilities: Capability[], { blocked = null as unknown, account = null as string | null } = {}): ReadySource {
    return { blocked, declares: (c) => capabilities.includes(c), state: { account } };
  }

  it('asks a source that is on, searches and is signed in', () => {
    expect(isReady(source(['Auth', 'Search'], { account: 'demo' }), 'Search')).toBe(true);
  });

  it('asks a source that needs no sign-in', () => {
    expect(isReady(source(['Search']), 'Search')).toBe(true);
  });

  it('leaves out a source that needs a sign-in and has none', () => {
    expect(isReady(source(['Auth', 'Search']), 'Search')).toBe(false);
  });

  it('leaves out a source that is off, or a community plugin while they are not allowed', () => {
    expect(isReady(source(['Search'], { blocked: new Error('Turned off in Sources.'), account: 'demo' }), 'Search')).toBe(false);
  });

  it('leaves out a source that does not search', () => {
    expect(isReady(source(['Auth', 'Browse'], { account: 'demo' }), 'Search')).toBe(false);
  });
});

describe('a plugin’s error, in words', () => {
  it('shows the text a plugin writes for people without a code’s prefix', () => {
    expect(pluginErrorText({ InvalidInput: 'Enter your server’s address in Sources.' })).toBe('Enter your server’s address in Sources.');
    expect(pluginErrorText({ Service: 'The server is busy.' })).toBe('The server is busy.');
  });

  it('keeps saying what kind of problem the others are', () => {
    expect(pluginErrorText({ Network: 'timed out' })).toBe('network error: timed out');
    expect(pluginErrorText('AuthRequired')).toBe('you need to log in');
  });
});

describe('a source on Favourites', () => {
  const NOW = Date.UTC(2026, 10, 27, 12);

  function list(part: SourceLibraryList['part'], more: Partial<SourceLibraryList> = {}): SourceLibraryList {
    return { part, entries: [], total: null, next: null, refreshed_at_ms: NOW, loading: false, error: null, ...more };
  }

  function library(lists: SourceLibraryList[]): SourceLibrary {
    return { plugin: 'org.example.music', name: 'Example Music', attribution: null, lists };
  }

  const liked = { item: item('Track', 's1'), owned: false, songs_listed: true };

  it('shows the lists with something in them', () => {
    const shown = shownOn('favourites', library([list('liked_songs', { entries: [liked] }), list('liked_albums'), list('playlists')]));
    expect(shown?.empty).toBe(false);
    expect(shown?.lists.map((l) => l.part)).toEqual(['liked_songs']);
  });

  it('gives Albums its liked albums and Artists its followed artists, when they have any (v0.0.10)', () => {
    const album = { item: item('Album', 'al1'), owned: false, songs_listed: true };
    const source = library([list('liked_songs', { entries: [liked] }), list('liked_albums', { entries: [album] }), list('liked_artists')]);
    expect(shownFor('liked_albums', source)?.lists.map((l) => l.part)).toEqual(['liked_albums']);
    expect(shownFor('liked_albums', source)?.name).toBe('Example Music');
    // Empty or not kept: Artists shows nothing of it (only Favourites says it likes nothing yet).
    expect(shownFor('liked_artists', source)).toBeNull();
    expect(shownFor('liked_artists', library([list('liked_songs')]))).toBeNull();
    // While it loads, or when it failed (with why), it shows.
    expect(shownFor('liked_artists', library([list('liked_artists', { loading: true, refreshed_at_ms: null })]))).not.toBeNull();
    expect(shownFor('liked_artists', library([list('liked_artists', { error: 'The server answered 500.' })]))?.lists[0].error).toBe(
      'The server answered 500.',
    );
  });

  it('still shows a source whose likes all came back empty, as empty', () => {
    const shown = shownOn('favourites', library([list('liked_songs'), list('liked_albums'), list('liked_artists')]));
    expect(shown).not.toBeNull();
    expect(shown?.empty).toBe(true);
    expect(shown?.name).toBe('Example Music');
  });

  it('shows why its likes failed, not that it likes nothing', () => {
    const shown = shownOn('favourites', library([list('liked_songs'), list('liked_albums', { error: 'The server is busy.' })]));
    expect(shown?.empty).toBe(false);
    expect(shown?.lists.map((l) => [l.part, l.error])).toEqual([['liked_albums', 'The server is busy.']]);
  });

  it('shows a refresh on its way', () => {
    const shown = shownOn('favourites', library([list('liked_songs', { loading: true, refreshed_at_ms: null })]));
    expect(shown?.empty).toBe(false);
    expect(shown?.lists).toHaveLength(1);
  });

  it('shows nothing of a source that keeps no likes, or before it was asked', () => {
    expect(shownOn('favourites', library([list('playlists', { entries: [liked] })]))).toBeNull();
    expect(shownOn('favourites', library([list('liked_songs', { refreshed_at_ms: null })]))).toBeNull();
  });

  it('leaves a source without playlists off Playlists', () => {
    expect(shownOn('playlists', library([list('liked_songs'), list('playlists')]))).toBeNull();
  });
});

describe('menus', () => {
  const SERVICE = 'Example Music';
  const PLUGIN = 'org.example.music';

  /** An app with one source, which links its songs, and no hearts. */
  function app(): App {
    const source = {
      id: PLUGIN,
      name: SERVICE,
      blocked: null,
      declares: (c: string) => ['Auth', 'Search', 'Browse'].includes(c),
      link: (i: Item) => `https://music.example.com/${i.kind.toLowerCase()}/${i.id}`,
    };
    return {
      sources: { get: (id: string) => (id === PLUGIN ? source : undefined) },
      collections: { isFavorite: () => false },
      nav: { open: () => {} },
      player: {
        sourceItem: (row: Row) => (row.kind === 'source' ? { plugin: source, item: song } : null),
      },
    } as unknown as App;
  }

  const song = item('Track', 't1', { artist: 'Someone', artist_id: 'ar1', album: 'Somewhere', album_id: 'al1' });

  it('offers a source’s song its album, artist and link wherever it shows', () => {
    const labels = itemMenu(app(), PLUGIN, song, () => {}).map((e) => e.label);
    expect(labels).toEqual([
      'Play Next',
      'Play Last',
      'Add to Playlist…',
      'Add to Favourites',
      'Go to Album',
      'Go to Artist',
      'Get Info',
      `Open in ${SERVICE}`,
    ]);
  });

  it('offers a queue entry’s album, artist and link', () => {
    const row: Row = {
      uid: 7,
      kind: 'source',
      plugin: PLUGIN,
      id: 't1',
      title: song.title,
      artist: song.artist,
      album: song.album,
      duration_ms: null,
      artwork_url: null,
      album_key: null,
    };
    expect(rowLinks(app(), row).map((e) => e.label)).toEqual(['Go to Album', 'Go to Artist', `Open in ${SERVICE}`]);
  });

  it('starts an album card’s menu with Play and Shuffle, then its More entries', () => {
    const album = item('Album', 'al1', { artist: 'Someone', artist_id: 'ar1' });
    expect(cardMenu(app(), LIBRARY, album, () => {}).map((e) => e.label)).toEqual([
      'Play',
      'Shuffle',
      'Play Next',
      'Play Last',
      'Add to Playlist…',
      'Go to Artist',
    ]);
    expect(cardMenu(app(), PLUGIN, item('Playlist', 'p1'), () => {}).map((e) => e.label)).toEqual([
      'Play',
      'Shuffle',
      'Play Next',
      'Play Last',
      'Add to Playlist…',
      `Open in ${SERVICE}`,
    ]);
  });

  it('adds Play and Shuffle before a card’s own entries, and nothing to an artist', () => {
    const more = () => [{ label: 'Rename…', action: () => {} }];
    expect(cardMenu(app(), LIBRARY, item('Playlist', 'jellyfesh-playlist:1'), () => {}, { more }).map((e) => e.label)).toEqual([
      'Play',
      'Shuffle',
      'Rename…',
    ]);
    expect(cardMenu(app(), LIBRARY, item('Artist', 'ar1'), () => {}).map((e) => e.label)).not.toContain('Play');
  });
});

describe('song rows (v0.0.10)', () => {
  const PLUGIN = 'org.example.music';
  const song = item('Track', 't9', { artist: 'Someone', artist_id: 'ar9', album: 'Somewhere', album_id: 'al9' });

  function app(favourite: boolean, refuse = false) {
    const calls: { favourite: [unknown, boolean][]; opened: unknown[] } = { favourite: [], opened: [] };
    const fake = {
      collections: {
        isFavorite: () => favourite,
        setFavorite: (song: unknown, on: boolean) => {
          if (refuse) throw new Error('invalid input: the library is read-only');
          calls.favourite.push([song, on]);
        },
      },
      nav: { open: (route: unknown) => calls.opened.push(route) },
      sources: { get: () => undefined },
    } as unknown as App;
    return { fake, calls };
  }

  it('gives every song a heart that names it, outline until it is a favourite', () => {
    const off = heartOf(app(false).fake, PLUGIN, song, () => {});
    expect(off.on).toBe(false);
    expect(off.label).toBe(`Add ${song.title} to Favourites`);
    expect(off.hint).toBe('Add to Favourites');
    const on = heartOf(app(true).fake, PLUGIN, song, () => {});
    expect(on.on).toBe(true);
    expect(on.label).toBe(`Remove ${song.title} from Favourites`);
    expect(on.hint).toBe('Remove from Favourites');
  });

  it('toggles the song in Jellyfesh’s favourites, as the song menu does', () => {
    const { fake, calls } = app(false);
    heartOf(fake, PLUGIN, song, () => {}).toggle();
    expect(calls.favourite).toEqual([[{ plugin: PLUGIN, item: song }, true]]);
    const menu = itemMenu(fake, PLUGIN, song, () => {});
    menu.find((entry) => entry.label === 'Add to Favourites')!.action();
    expect(calls.favourite).toHaveLength(2);
  });

  it('says why when the heart cannot be set', () => {
    const shown: string[] = [];
    heartOf(app(false, true).fake, PLUGIN, song, (text) => shown.push(text)).toggle();
    expect(shown).toHaveLength(1);
  });

  it('opens the album and the artist from their names, in the song’s own source', () => {
    const { fake, calls } = app(false);
    goToAlbum(fake, PLUGIN, song)!();
    goToArtist(fake, PLUGIN, song)!();
    expect(calls.opened).toEqual([
      { view: 'browse', plugin: PLUGIN, item: expect.objectContaining({ kind: 'Album', id: 'al9', title: 'Somewhere' }) },
      { view: 'browse', plugin: PLUGIN, item: expect.objectContaining({ kind: 'Artist', id: 'ar9', title: 'Someone' }) },
    ]);
  });

  it('leaves a name without a page as text', () => {
    const bare = item('Track', 't10', { artist: 'Someone', album: 'Somewhere' });
    expect(goToAlbum(app(false).fake, PLUGIN, bare)).toBeNull();
    expect(goToArtist(app(false).fake, PLUGIN, bare)).toBeNull();
    // An artist's own row has no artist to go to.
    expect(goToArtist(app(false).fake, PLUGIN, item('Artist', 'ar9', { artist_id: 'ar9' }))).toBeNull();
  });
});
