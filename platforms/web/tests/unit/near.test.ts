// Long lists (docs/web.md, "Long lists"): which rows or cards near the screen are drawn (src/lib/near.svelte.ts), and the
// library's lists, whose parts are read where they are looked at (src/lib/pages.ts).

import { describe, expect, it, vi } from 'vitest';
import { nearOf } from '../../src/lib/near.svelte';
import { Pages } from '../../src/lib/pages';

describe('what is near the screen', () => {
  const songs = { count: 50_000, pitch: 52, columns: 1, beyond: 10 };

  it('is what shows of it and a few rows beyond each edge', () => {
    expect(nearOf({ from: -200, to: 600 }, songs)).toEqual({ start: 0, end: 22 });
    expect(nearOf({ from: 52_000, to: 52_800 }, songs)).toEqual({ start: 990, end: 1026 });
    expect(nearOf({ from: 50_000 * 52 - 300, to: 50_000 * 52 + 500 }, songs)).toEqual({ start: 49_984, end: 50_000 });
  });

  it('has a whole row of cards or none of it', () => {
    const covers = { count: 1_001, pitch: 260, columns: 4, beyond: 2 };
    expect(nearOf({ from: 2_600, to: 3_400 }, covers)).toEqual({ start: 32, end: 64 });
    expect(nearOf({ from: 251 * 260 - 500, to: 251 * 260 }, covers)).toEqual({ start: 988, end: 1_001 });
  });

  it('is one row at least, from which the others’ height is known', () => {
    // The list is far below the screen, and far above it.
    expect(nearOf({ from: -9_000, to: -8_200 }, songs)).toEqual({ start: 0, end: 1 });
    expect(nearOf({ from: 9e6, to: 9e6 + 800 }, songs)).toEqual({ start: 49_999, end: 50_000 });
    expect(nearOf({ from: 0, to: 800 }, { ...songs, count: 0 })).toEqual({ start: 0, end: 0 });
  });

  it('is all of a short list', () => {
    expect(nearOf({ from: 0, to: 100 }, { ...songs, count: 60 })).toEqual({ start: 0, end: 60 });
  });
});

describe('a list that is read in parts', () => {
  it('asks once for each part that is looked at', () => {
    const ask = vi.fn((offset: number, limit: number) => Array.from({ length: Math.min(limit, 1_050 - offset) }, (_, at) => ({ at: offset + at })));
    const list = new Pages(1_050, ask);
    expect(list.length).toBe(1_050);
    const first = list.slice(95, 105);
    expect(first.map(({ at }) => at)).toEqual([95, 96, 97, 98, 99, 100, 101, 102, 103, 104]);
    expect(ask.mock.calls).toEqual([[0, 100], [100, 100]]);
    // The same things again, so that nothing that shows is drawn anew.
    expect(list.slice(95, 105)[0]).toBe(first[0]);
    expect(ask).toHaveBeenCalledTimes(2);
    expect(list.slice(1_040, 1_060).map(({ at }) => at)).toEqual([1_040, 1_041, 1_042, 1_043, 1_044, 1_045, 1_046, 1_047, 1_048, 1_049]);
    expect(list.slice(1_050, 1_060)).toEqual([]);
  });

  it('lets go of what was passed long ago', () => {
    const ask = vi.fn((offset: number, limit: number) => Array.from({ length: limit }, (_, at) => offset + at));
    const list = new Pages(100_000, ask);
    for (let at = 0; at < 40; at += 1) list.slice(at * 100, at * 100 + 40);
    ask.mockClear();
    list.slice(3_900, 3_940);
    expect(ask).not.toHaveBeenCalled();
    list.slice(0, 40);
    expect(ask).toHaveBeenCalledOnce();
  });
});
