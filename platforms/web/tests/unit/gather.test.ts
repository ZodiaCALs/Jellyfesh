// A Shuffle of a source's list gathers every page first (ADR-0044), with the core's rules from
// jf-web (built by `npm run wasm`), against an invented paged source: the whole list comes, a list
// longer than 5,000 songs stops there and says so, an artist gives its albums' songs, Cancel and a
// newer play stop it, and the notice counts up while more pages are to come. A busy source is asked
// again after the core's waits (ADR-0053), on fake time, and the notice says what the list waits for, or
// why it ended early (docs/busy-sources.md).

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { Jf } from '../../src/lib/core/wasm';
import type { Item, ItemPage } from '../../src/lib/core/types';
import { gatherAll } from '../../src/lib/gather';
import { gathering, type Hold, type Listed, noticeLines } from '../../src/lib/state/gathering.svelte';
import { toasts } from '../../src/lib/state/toast.svelte';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

const core = jf as unknown as Jf;

function item(id: string, kind: Item['kind'] = 'Track'): Item {
  return {
    id,
    kind,
    title: id,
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
  } as Item;
}

/** A list of `len` songs a source pages: what it was asked, and a page at a time. */
function source(len: number, prefix = 's') {
  const asked: { cursor: string | null; limit: number }[] = [];
  const pages = async (cursor: string | null, limit: number): Promise<ItemPage> => {
    asked.push({ cursor, limit });
    const start = cursor ? Number(cursor) : 0;
    const end = Math.min(start + limit, len);
    return {
      items: Array.from({ length: end - start }, (_, n) => item(`${prefix}${start + n}`)),
      next: end < len ? String(end) : null,
      total: len,
    };
  };
  return { asked, pages };
}

describe('gathering a whole list', () => {
  it('asks for every page, the most a plugin answers at a time', async () => {
    const list = source(450);
    const notices: (string | null)[] = [];
    const watched = list.pages;
    const gathered = await gatherAll(core, async (cursor, limit) => {
      const page = await watched(cursor, limit);
      notices.push(gathering.text);
      return page;
    });
    expect(gathered?.items).toHaveLength(450);
    expect(gathered?.capped).toBe(false);
    expect(gathered?.items[449].id).toBe('s449');
    expect(list.asked.map((a) => a.limit)).toEqual([200, 200, 200]);
    // While more pages were to come, the notice counted up; it goes at the end.
    expect(notices).toEqual([null, 'Loading Songs… 200 of 450', 'Loading Songs… 400 of 450']);
    expect(gathering.text).toBeNull();
  });

  it('stops at 5,000 songs and says that the first ones are shuffled', async () => {
    const list = source(12_000);
    const gathered = await gatherAll(core, list.pages);
    expect(gathered?.items).toHaveLength(5_000);
    expect(gathered?.capped).toBe(true);
    expect(list.asked).toHaveLength(25);
    expect(toasts.items.at(-1)?.text).toBe('Shuffling the first 5,000 songs.');
  });

  it("gives an artist's albums' songs", async () => {
    const albums = async (): Promise<ItemPage> => ({ items: [item('al1', 'Album'), item('al2', 'Album')], next: null, total: 2 });
    const gathered = await gatherAll(core, albums, (album) => source(3, `${album.id}-`).pages);
    expect(gathered?.items.map((i) => i.id)).toEqual(['al1-0', 'al1-1', 'al1-2', 'al2-0', 'al2-1', 'al2-2']);
  });

  it('stops for Cancel, or when something else plays', async () => {
    const list = source(1_000);
    let release: () => void = () => {};
    const held = new Promise<void>((resolve) => (release = resolve));
    const pages = async (cursor: string | null, limit: number) => {
      if (cursor) await held;
      return list.pages(cursor, limit);
    };
    const running = gatherAll(core, pages);
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(gathering.text).toBe('Loading Songs… 200 of 1,000');
    gathering.stop();
    expect(gathering.text).toBeNull();
    release();
    expect(await running).toBeNull();
    expect(list.asked).toHaveLength(2);
  });

  it('keeps what came when a later page fails, and fails when nothing did', async () => {
    const list = source(450);
    const flaky = async (cursor: string | null, limit: number) => {
      if (cursor === '200') throw new Error('the service is down');
      return list.pages(cursor, limit);
    };
    const gathered = await gatherAll(core, flaky);
    expect(gathered?.items).toHaveLength(200);
    expect((gathered?.error as Error).message).toBe('the service is down');
    await expect(gatherAll(core, async () => Promise.reject(new Error('offline')))).rejects.toThrow('offline');
  });
});

describe('a source that is busy', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.spyOn(Math, 'random').mockReturnValue(0);
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  /** An error as the plugin host gives it. */
  const failure = (plugin: unknown) => Object.assign(new Error('mock'), { plugin });
  const busy = () => failure('RateLimited');

  /** A list whose page at `cursor` fails first with each of `errors`. */
  function troubled(len: number, cursor: string | null, errors: Error[]) {
    const list = source(len);
    let asked = 0;
    const pages = async (at: string | null, limit: number) => {
      asked += 1;
      if (at === cursor && errors.length > 0) throw errors.shift()!;
      return list.pages(at, limit);
    };
    return { pages, asked: () => asked };
  }

  /** What each gathering's notice said it waits for. */
  function watch() {
    const said: Hold[] = [];
    const begin = gathering.begin.bind(gathering);
    vi.spyOn(gathering, 'begin').mockImplementation(() => {
      const run = begin();
      return { ...run, waiting: (hold) => (said.push(hold), run.waiting(hold)) };
    });
    return said;
  }

  it('is asked for the same page again, after longer and longer waits', async () => {
    const said = watch();
    const list = troubled(450, '200', [busy(), failure({ Network: 'timed out' })]);
    const running = gatherAll(core, list.pages);
    await vi.advanceTimersByTimeAsync(1_999);
    expect(list.asked()).toBe(2);
    expect(gathering.text).toBe('Loading Songs… 200 of 450');
    await vi.advanceTimersByTimeAsync(1);
    expect(list.asked()).toBe(3);
    await vi.advanceTimersByTimeAsync(5_000);
    // It answered; the page after it comes a second later.
    expect(list.asked()).toBe(4);
    await vi.advanceTimersByTimeAsync(1_000);
    const gathered = await running;
    expect(gathered).toMatchObject({ capped: false, error: null, more: false });
    expect(gathered?.items.map((i) => i.id)).toEqual(Array.from({ length: 450 }, (_, n) => `s${n}`));
    expect(said).toEqual(['Busy', 'Unreachable']);
    expect(gathering.text).toBeNull();
  });

  it('is given up after a minute, with what came', async () => {
    const list = troubled(450, '200', Array.from({ length: 9 }, busy));
    const running = gatherAll(core, list.pages);
    await vi.advanceTimersByTimeAsync(52_000);
    const gathered = await running;
    expect(list.asked()).toBe(6);
    expect(gathered?.items).toHaveLength(200);
    expect((gathered?.error as { plugin: unknown }).plugin).toBe('RateLimited');
    // Nothing came: the error is thrown, for whoever explains it.
    const none = gatherAll(core, troubled(450, null, Array.from({ length: 9 }, busy)).pages);
    const thrown = expect(none).rejects.toMatchObject({ plugin: 'RateLimited' });
    await vi.advanceTimersByTimeAsync(52_000);
    await thrown;
  });

  it('does not hold the music up when the rest may come late', async () => {
    const list = troubled(650, '200', [busy(), busy()]);
    const late: { items: string[]; error: unknown }[] = [];
    const running = gatherAll(core, list.pages, undefined, true, (items, error) =>
      late.push({ items: items.map((i) => i.id), error }),
    );
    // Two seconds are no reason to shuffle a part; five more are.
    await vi.advanceTimersByTimeAsync(2_000);
    const gathered = await running;
    expect(gathered).toMatchObject({ error: null, more: true });
    expect(gathered?.items).toHaveLength(200);
    expect(late).toEqual([]);
    expect(gathering.text).toBe('Loading Songs… 200 of 650');
    await vi.advanceTimersByTimeAsync(5_000 + 3 * 1_000);
    expect(late.map((l) => l.items.length)).toEqual([200, 200, 50]);
    expect(late.flatMap((l) => l.items)[0]).toBe('s200');
    expect(late.at(-1)?.error).toBeNull();
    expect(gathering.text).toBeNull();
  });

  it('stops waiting for Cancel', async () => {
    const list = troubled(450, '200', [busy()]);
    const running = gatherAll(core, list.pages);
    await vi.advanceTimersByTimeAsync(500);
    gathering.stop();
    await vi.advanceTimersByTimeAsync(200);
    expect(await running).toBeNull();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(list.asked()).toBe(2);
  });
});

describe('what the notice says', () => {
  const lines = () => (gathering.notice ? noticeLines(gathering.notice) : null);
  const listed: Listed = { service: 'Harbour Music', why: async (error) => `Harbour Music: ${(error as Error).message}` };
  beforeEach(() => gathering.stop());

  it('counts up, and says under the count what the list waits for', () => {
    const run = gathering.begin(listed);
    expect(lines()).toBeNull();
    run.progress(340, 1200);
    expect(lines()).toEqual({ first: 'Loading Songs… 340 of 1,200', second: null });
    run.waiting('Busy');
    expect(lines()).toEqual({ first: 'Loading Songs… 340 of 1,200', second: 'Harbour Music is busy. The rest will load by itself.' });
    run.waiting('Unreachable');
    expect(lines()?.second).toBe('Harbour Music can’t be reached. The rest will load by itself.');
    // It answered: only the count again.
    run.progress(540, 1200);
    expect(lines()).toEqual({ first: 'Loading Songs… 540 of 1,200', second: null });
    run.end();
    expect(lines()).toBeNull();
  });

  it('says only what it waits for while nothing came', () => {
    const run = gathering.begin(listed);
    run.waiting('Unreachable');
    expect(lines()).toEqual({ first: null, second: 'Harbour Music can’t be reached. The rest will load by itself.' });
  });

  it('is heard once for new words, not at every count', () => {
    const run = gathering.begin(listed);
    const heard: string[] = [];
    const hear = () => gathering.said !== heard.at(-1) && heard.push(gathering.said);
    for (const step of [() => run.progress(200, 900), () => run.progress(400, 900), () => run.waiting('Busy'), () => run.waiting('Busy'), () => run.progress(600, 900)]) {
      step();
      hear();
    }
    expect(heard).toEqual(['Loading Songs… 200 of 900', 'Harbour Music is busy. The rest will load by itself.']);
    run.end();
    expect(gathering.said).toBe('');
  });

  it('stays for a list that ended early, with how much is in the queue and why, until it is closed', async () => {
    const list = source(450);
    const flaky = async (cursor: string | null, limit: number) => {
      if (cursor === '200') throw new Error('the page is gone');
      return list.pages(cursor, limit);
    };
    const gathered = await gatherAll(core, flaky, undefined, true, undefined, listed);
    expect(gathered?.items).toHaveLength(200);
    await Promise.resolve();
    expect(lines()).toEqual({ first: '200 of 450 songs are in the queue.', second: 'Harbour Music: the page is gone' });
    expect(gathering.said).toBe('200 of 450 songs are in the queue. Harbour Music: the page is gone');
    gathering.close();
    expect(lines()).toBeNull();
  });

  it('counts the songs in the queue where the list does not say how many it has', async () => {
    for (const [loaded, said] of [[1, '1 song is in the queue.'], [340, '340 songs are in the queue.']] as const) {
      const run = gathering.begin(listed);
      run.early(loaded, null, new Error('gone'));
      run.end();
      await Promise.resolve();
      await Promise.resolve();
      expect(lines()?.first).toBe(said);
    }
  });

  it('says nothing of a list once something else plays', async () => {
    const run = gathering.begin(listed);
    run.early(200, 450, new Error('gone'));
    run.end();
    gathering.stop();
    await Promise.resolve();
    await Promise.resolve();
    expect(lines()).toBeNull();
    // A newer list has the notice.
    const older = gathering.begin(listed);
    older.early(200, 450, new Error('gone'));
    const newer = gathering.begin(listed);
    newer.progress(200, 400);
    await Promise.resolve();
    await Promise.resolve();
    expect(lines()).toEqual({ first: 'Loading Songs… 200 of 400', second: null });
  });
});
