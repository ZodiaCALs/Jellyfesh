// Now Playing's rules (ADR-0038): when Show Translations shows and what it does, and the names
// under the title, each artist and the album a link to its page, through jf-web's real exports
// (built by `npm run wasm`) and invented songs.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { App } from '../../src/lib/app';
import type { Item, Lyrics, Row, Saved, WebSettings } from '../../src/lib/core/types';
import { nowPlayingNames } from '../../src/lib/items';
import { estimated, hasTranslation, lyricsLookChanged, resetLyricsLook, toggleTranslations } from '../../src/lib/nowPlaying';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

function lyrics(tracks: Lyrics['doc']['tracks']): Lyrics {
  return {
    doc: {
      language: 'ja',
      timing: 'line',
      offset_ms: 0,
      agents: [],
      lines: [],
      tracks,
      metadata: {},
      source: {},
    },
    timeline: {},
    synced: true,
  } as unknown as Lyrics;
}

const translated = lyrics([{ kind: 'translation', language: 'en', lines: { '0': { text: 'A line', words: [] } } }]);

describe('Show Translations', () => {
  it('shows only while the lyrics have a translation with a line', () => {
    expect(hasTranslation(translated)).toBe(true);
    expect(hasTranslation(lyrics([{ kind: 'translation', language: 'en', lines: {} }]))).toBe(false);
    expect(hasTranslation(lyrics([{ kind: 'romanization', language: null, lines: { '0': { text: 'ra', words: [] } } }]))).toBe(false);
    expect(hasTranslation(lyrics([]))).toBe(false);
    expect(hasTranslation(null)).toBe(false);
  });

  it('switches the Show Translations setting, and does nothing without a translation', () => {
    const settings = { show_translation: true } as WebSettings;
    let ready: Lyrics | null = translated;
    const app = {
      player: {
        get lyrics() {
          return ready ? { status: 'ready', lyrics: ready } : { status: 'none' };
        },
      },
      settings: { value: settings, update: (change: (draft: WebSettings) => void) => change(settings) },
    } as unknown as App;
    expect(toggleTranslations(app)).toBe(true);
    expect(settings.show_translation).toBe(false);
    expect(toggleTranslations(app)).toBe(true);
    expect(settings.show_translation).toBe(true);
    ready = lyrics([]);
    expect(toggleTranslations(app)).toBe(false);
    expect(settings.show_translation).toBe(true);
  });
});

function item(fields: Partial<Item>): Item {
  return {
    id: 'x',
    kind: 'Track',
    title: 'Invented Song',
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
    ...fields,
  };
}

function row(fields: Partial<Row>): Row {
  return {
    uid: 1,
    kind: 'file',
    plugin: null,
    id: 'x',
    title: 'Invented Song',
    artist: null,
    album: null,
    duration_ms: null,
    artwork_url: null,
    album_key: null,
    ...fields,
  };
}

/** An app with an invented library, one source song and the routes it opened. */
function app(saved: Saved | null, source: { plugin: string; item: Item } | null) {
  const catalogue = new jf.Library();
  catalogue.load(
    JSON.stringify([
      {
        key: '1/duet.flac',
        folder: 1,
        path: 'duet.flac',
        title: 'Invented Duet',
        artist: 'Invented Singer feat. Invented Guest',
        artist_values: ['Invented Singer feat. Invented Guest'],
        explicit_artists: [],
        album: 'Invented Duets',
        album_artist: null,
        year: null,
        track_no: null,
        disc_no: null,
        duration_ms: 1000,
        replaygain: null,
        artwork: null,
        lyrics_path: null,
        size: 1,
        modified_ms: 0,
        added_ms: 0,
      },
    ]),
  );
  const opened: { plugin: string; item: Item }[] = [];
  const fake = {
    jf,
    core: { saved: () => JSON.stringify(saved) },
    collections: { current: (songs: Saved[]) => songs },
    library: { catalogue },
    player: { sourceItem: () => (source ? { plugin: { id: source.plugin }, item: source.item } : null) },
    nav: { open: (route: { plugin: string; item: Item }) => opened.push(route) },
  } as unknown as App;
  return { app: fake, opened };
}

describe('the names under the title', () => {
  it('links each of a library song’s artists and its album to the library’s pages', () => {
    const song = item({
      id: '1/duet.flac',
      artist: 'Invented Singer feat. Invented Guest',
      album: 'Invented Duets',
      album_id: 'invented duets\u001finvented singer',
    });
    const { app: fake, opened } = app({ plugin: 'library', item: song }, null);
    const names = nowPlayingNames(fake, row({ artist: song.artist, album: song.album }));
    expect(names.artists.map((p) => [p.text, p.go !== null])).toEqual([
      ['Invented Singer', true],
      [' feat. ', false],
      ['Invented Guest', true],
    ]);
    names.artists[2].go?.();
    expect(opened[0].plugin).toBe('library');
    expect(opened[0].item).toMatchObject({ kind: 'Artist', id: 'invented guest', title: 'Invented Guest' });
    names.album?.go?.();
    expect(opened[1].item).toMatchObject({ kind: 'Album', id: song.album_id });
  });

  it('links a source song’s primary artist and album when the source gave their ids', () => {
    const song = item({ id: 's1', artist: 'Lead, Friend', album: 'Invented Album', artist_id: 'ar1', album_id: 'al1' });
    const { app: fake, opened } = app(null, { plugin: 'org.example.source', item: song });
    const names = nowPlayingNames(fake, row({ kind: 'source', plugin: 'org.example.source', artist: song.artist, album: song.album }));
    expect(names.artists.map((p) => [p.text, p.go !== null])).toEqual([
      ['Lead', true],
      [', Friend', false],
    ]);
    names.artists[0].go?.();
    expect(opened[0]).toMatchObject({ plugin: 'org.example.source', item: { kind: 'Artist', id: 'ar1' } });
    const plain = nowPlayingNames(
      app(null, { plugin: 'org.example.source', item: { ...song, artist_id: null, album_id: null } }).app,
      row({ kind: 'source', artist: song.artist, album: song.album }),
    );
    expect(plain.artists.map((p) => [p.text, p.go])).toEqual([['Lead, Friend', null]]);
    expect(plain.album).toEqual({ text: 'Invented Album', go: null });
  });

  it('leaves a dropped file’s names as plain text', () => {
    const { app: fake } = app(null, null);
    const names = nowPlayingNames(fake, row({ artist: 'Somebody', album: 'Something' }));
    expect(names.artists).toEqual([{ text: 'Somebody', go: null }]);
    expect(names.album).toEqual({ text: 'Something', go: null });
    expect(nowPlayingNames(fake, row({})).artists).toEqual([]);
  });
});

describe('lyrics whose lines only have times', () => {
  /** Lyrics of these lines, each four seconds long and without times for its words. */
  function lines(texts: string[], timing: Lyrics['doc']['timing'] = 'line'): Lyrics {
    const doc = {
      ...lyrics([]).doc,
      source: { format: 'lrc', origin: null },
      language: 'en',
      timing,
      lines: texts.map((text, id) => ({
        id,
        start_ms: 1000 + id * 4000,
        end_ms: 5000 + id * 4000,
        agent: null,
        text,
        words: [],
        background: [],
        direction: 'ltr',
      })),
    };
    return { doc, timeline: JSON.parse(jf.lyric_timeline(JSON.stringify(doc), undefined)), synced: true } as unknown as Lyrics;
  }

  it('are drawn with their words estimated, and stay as they were found', () => {
    const found = lines(['Salt lamps and the kettle hums', 'Count the boats']);
    const guess = estimated(jf, found, 9000)!;
    expect(found.doc.timing).toBe('line');
    expect(found.doc.lines[0].words).toEqual([]);
    expect(guess.doc.timing).toBe('word');
    expect(guess.doc.lines[0].words.map((word) => word.text)).toEqual(['Salt', 'lamps', 'and', 'the', 'kettle', 'hums']);
    expect(guess.doc.lines.map((line) => line.text)).toEqual(found.doc.lines.map((line) => line.text));
    // Nobody knows that a guessed word is held.
    expect(guess.timeline.word_held).toEqual(guess.timeline.word_starts.map(() => false));
  });

  it('are left alone when their words have times, or nothing has', () => {
    expect(estimated(jf, lines(['Salt lamps'], 'word'), null)).toBeNull();
    expect(estimated(jf, lines(['Salt lamps'], 'unsynced'), null)).toBeNull();
    // Lyrics a source gives to be read only, not to follow (ADR-0024).
    expect(estimated(jf, { ...lines(['Salt lamps']), synced: false }, null)).toBeNull();
  });
});

describe('the lyrics’ look', () => {
  it('can be put back to what it was at first', () => {
    const first = JSON.parse(new jf.Core(1, 2).settings()) as WebSettings;
    const settings = structuredClone(first);
    expect(lyricsLookChanged(first, settings)).toBe(false);
    settings.lyrics_gradual = false;
    expect(lyricsLookChanged(first, settings)).toBe(true);
    Object.assign(settings, { lyrics_scale: 1.5, lyrics_font: 'Georgia', lyrics_colour: { kind: 'accent' }, word_rise: false, hue_source: { kind: 'fixed', hue: 30 } });
    resetLyricsLook(first, settings);
    expect(lyricsLookChanged(first, settings)).toBe(false);
    // Nothing else goes with it.
    expect(settings.hue_source).toEqual({ kind: 'fixed', hue: 30 });
  });
});
