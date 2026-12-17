// A Shuffle of a source's list gathers every page first (ADR-0044), with the core's rules from
// jf-web (built by `npm run wasm`), against an invented paged source: the whole list comes, a list
// longer than 5,000 songs stops there and says so, an artist gives its albums' songs, Cancel and a
// newer play stop it, and the notice counts up while more pages are to come.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { Jf } from '../../src/lib/core/wasm';
import type { Item, ItemPage } from '../../src/lib/core/types';
import { gatherAll } from '../../src/lib/gather';
import { gathering } from '../../src/lib/state/gathering.svelte';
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
