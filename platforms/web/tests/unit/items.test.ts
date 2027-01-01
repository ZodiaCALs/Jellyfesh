// The songs and minutes footer of an album or playlist page, a card's second line, and what a card's
// commands say when its source gives no songs.

import { describe, expect, it, vi } from 'vitest';
import type { App } from '../../src/lib/app';
import type { Item } from '../../src/lib/core/types';
import { cardMenu, minutesText, playContainer, secondary, songsOf, summary } from '../../src/lib/items';
import { CallError } from '../../src/lib/plugins/host';

function item(kind: Item['kind'], fields: Partial<Item> = {}): Item {
  return {
    id: String(Math.random()),
    kind,
    title: 'Invented',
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

describe('the songs and minutes footer', () => {
  function track(seconds: number | null): Item {
    return item('Track', { duration_ms: seconds === null ? null : seconds * 1000 });
  }

  it('counts songs and rounds to minutes, at least one', () => {
    expect(summary([track(8), track(8), track(8), track(8)])).toBe('4 songs, 1 minute');
    expect(summary(Array.from({ length: 12 }, () => track(240)))).toBe('12 songs, 48 minutes');
    expect(summary([track(null)])).toBe('1 song');
  });

  it('gives hours from an hour on', () => {
    expect(minutesText(65 * 60_000)).toBe('1 hour 5 minutes');
    expect(minutesText(120 * 60_000)).toBe('2 hours');
    expect(minutesText(10_000)).toBe('1 minute');
  });
});

describe('a card’s second line', () => {
  it('counts an artist’s albums, and says nothing for an artist with none or an unknown count', () => {
    expect(secondary(item('Artist', { child_count: 2 }))).toBe('2 albums');
    expect(secondary(item('Artist', { child_count: 1 }))).toBe('1 album');
    expect(secondary(item('Artist', { child_count: 0 }))).toBe('');
    expect(secondary(item('Artist', { child_count: null }))).toBe('');
  });

  it('still counts an empty playlist’s songs', () => {
    expect(secondary(item('Playlist', { child_count: 0 }))).toBe('0 songs');
  });
});

describe('a source that gives no songs', () => {
  /** An app with one source, whose second page of a playlist fails. */
  function appWith(error: CallError) {
    const player = { playEntries: vi.fn(), enqueue: vi.fn() };
    const browse = vi.fn(async (_list: Item, cursor: string | null) => {
      if (cursor) throw error;
      return { items: [item('Track')], next: '100', total: 200 };
    });
    const source = { name: 'Invented Music', settings: {}, networkError: null, browse, link: () => null, say: (text: string) => text };
    const app = { sources: { get: () => source, allowsDownload: () => false }, player } as unknown as App;
    return { app, player };
  }
  const busy = new CallError('plugin', 'the service is busy; try again in a minute', 'RateLimited');
  const list = item('Playlist');

  it('says why Play plays nothing', async () => {
    const { app, player } = appWith(busy);
    const said: string[] = [];
    await playContainer(app, 'x', list, (text) => said.push(text));
    expect(said).toEqual(['Invented Music is busy. Try again in a minute.']);
    expect(player.playEntries).not.toHaveBeenCalled();
  });

  it('says why Play Next and Play Last add nothing: no part of a list', async () => {
    const { app, player } = appWith(new CallError('timeout', 'the plugin ran too long'));
    const said: string[] = [];
    const menu = cardMenu(app, 'x', list, (text) => said.push(text));
    for (const label of ['Play Next', 'Play Last']) menu.find((entry) => entry.label === label)!.action();
    await vi.waitFor(() => expect(said).toHaveLength(2));
    expect(said).toEqual(Array(2).fill('Invented Music did not answer in time.'));
    expect(player.enqueue).not.toHaveBeenCalled();
  });

  it('tells Add to Playlist… and Save as Playlist… the same', async () => {
    const { app } = appWith(busy);
    await expect(songsOf(app, 'x', list)).rejects.toThrow('Invented Music is busy. Try again in a minute.');
  });
});
