// The songs and minutes footer of an album or playlist page, and a card's second line.

import { describe, expect, it } from 'vitest';
import type { Item } from '../../src/lib/core/types';
import { minutesText, secondary, summary } from '../../src/lib/items';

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
