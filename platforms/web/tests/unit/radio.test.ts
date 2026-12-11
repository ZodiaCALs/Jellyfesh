// Radio in Jellyfesh Web (ADR-0035), with jf-web (the wasm build, `npm run wasm`): the page's
// queue (jf-web's Core) behind a stand-in for the player, favourites in jf-web's Collections, and
// invented sources. Radio starts from a liked song, keeps songs queued after the one playing and
// refills as they play, never repeats a song, leaves out a source whose terms forbid mixing, rests
// a source that fails, ends when something else plays, takes its songs to come out on Stop Radio,
// and comes back with the queue.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, beforeEach, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { ContentPolicy, Item, NewEntry, QueueSnapshot, Row } from '../../src/lib/core/types';
import type { Jf } from '../../src/lib/core/wasm';
import { CallError } from '../../src/lib/plugins/host';
import type { Collections } from '../../src/lib/state/collections.svelte';
import type { Library } from '../../src/lib/state/library.svelte';
import type { Player, RadioHooks } from '../../src/lib/state/player.svelte';
import { Radio } from '../../src/lib/state/radio.svelte';
import type { SourceLibraries } from '../../src/lib/state/sourceLibrary.svelte';
import type { Sources } from '../../src/lib/state/sources.svelte';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

/** localStorage, as the browser keeps it, for a station kept across a reload. */
const storage = new Map<string, string>();
beforeEach(() => {
  storage.clear();
  (globalThis as unknown as { localStorage: Storage }).localStorage = {
    getItem: (key: string) => storage.get(key) ?? null,
    setItem: (key: string, value: string) => void storage.set(key, value),
    removeItem: (key: string) => void storage.delete(key),
  } as Storage;
});

const MUSIC = 'org.example.music';
const NO_MIX = 'org.example.nomix';

const POLICY: ContentPolicy = {
  unified_search: true,
  mixed_queue: true,
  library_storage: 'Full',
  metadata_ttl_secs: null,
  lyrics_sync: true,
  attribution: null,
  qualities: [],
};

function song(id: string, artist = `Artist ${id}`): Item {
  return {
    id,
    kind: 'Track',
    title: `Song ${id}`,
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

/** An invented streaming source that answers songs like its own (`similar`, API 1.5). */
function source(id: string, policy: ContentPolicy = POLICY) {
  const plugin = {
    id,
    asked: [] as { item: Item; count: number }[],
    /** What `similar` does: answer, fail or say it has no such feature. */
    answer: 'songs' as 'songs' | 'fail' | 'unsupported',
    state: { enabled: true, account: 'me' },
    blocked: null,
    info: { name: id, content_policy: policy, playback_mode: 'Stream', capabilities: ['Browse', 'ResolveStream', 'Library', 'Similar'] },
    declares: (c: string) => plugin.info.capabilities.includes(c),
    verify: async () => {},
    similar: async (item: Item, count: number): Promise<Item[]> => {
      plugin.asked.push({ item, count });
      if (plugin.answer === 'fail') throw new CallError('plugin', 'network error: down', { Network: 'down' });
      if (plugin.answer === 'unsupported') throw new CallError('plugin', 'not supported by this plugin', 'Unsupported');
      return Array.from({ length: count }, (_, n) => song(`${item.id}-like-${n}`));
    },
  };
  return plugin;
}

/** The player as Radio sees it, over jf-web's queue; songs start when the test says so. */
class FakePlayer {
  radio: RadioHooks | null = null;
  core = new jf.Core(1, 2);
  queue: QueueSnapshot = JSON.parse(this.core.snapshot());

  private refresh() {
    this.queue = JSON.parse(this.core.snapshot());
  }

  window(offset: number, limit: number): Row[] {
    return JSON.parse(this.core.window(offset, limit));
  }

  playRadio(entries: NewEntry[]) {
    this.core.set_repeat('off');
    this.core.play(JSON.stringify(entries), 0, false);
    this.refresh();
  }

  /** Something else plays, as the views would play it. */
  playEntries(entries: NewEntry[]) {
    this.radio?.replaced();
    this.core.play(JSON.stringify(entries), 0, false);
    this.refresh();
  }

  append(entries: NewEntry[]): number[] {
    const uids = JSON.parse(this.core.append(JSON.stringify(entries))) as number[];
    this.refresh();
    this.radio?.changed();
    return uids;
  }

  radioSong(uid: number): string | null {
    const found = this.core.radio_song(uid);
    return found === 'null' ? null : found;
  }

  remove(uid: number) {
    this.core.remove(uid);
    this.refresh();
    this.radio?.changed();
  }

  jumpTo(uid: number) {
    this.core.jump_to(uid);
    this.refresh();
    this.start();
  }

  /** The current entry starts playing. */
  start() {
    const row = JSON.parse(this.core.current()) as Row;
    this.core.started(row.uid, Date.now());
    this.refresh();
    this.radio?.started(row.uid);
  }

  /** The current entry plays to its end: the next starts, or the queue ends. */
  next() {
    const row = JSON.parse(this.core.next(false)) as Row | null;
    this.refresh();
    if (row) this.start();
    else this.radio?.ended();
  }

  /** The current entry would not play. */
  fail() {
    const row = JSON.parse(this.core.current()) as Row;
    this.radio?.failed(row.uid);
  }

  /** The songs queued, as `plugin:id`, in playback order. */
  get ids(): string[] {
    return this.window(0, this.queue.length).map((r) => `${r.plugin}:${r.id}`);
  }

  get ahead(): number {
    return this.queue.length - (this.queue.position ?? 0) - 1;
  }
}

function setUp(...plugins: ReturnType<typeof source>[]) {
  const player = new FakePlayer();
  const sources = {
    usable: (capability: string) => plugins.filter((p) => p.declares(capability)),
    get: (id: string) => plugins.find((p) => p.id === id),
  } as unknown as Sources;
  const favourites = new jf.Collections();
  const collections = {
    radioSeeds: (catalogue: unknown, lists: unknown, rules: string) =>
      jf.radio_seeds(favourites, catalogue as jf.Library, lists as jf.SourceLibraries, rules),
  } as unknown as Collections;
  const library = { catalogue: new jf.Library() } as unknown as Library;
  const lists = { kept: new jf.SourceLibraries(undefined) } as unknown as SourceLibraries;
  const radio = new Radio(jf as unknown as Jf, player as unknown as Player, sources, library, collections, lists);
  const like = (plugin: string, ...ids: string[]) => {
    for (const id of ids) favourites.set_favorite(JSON.stringify({ plugin, item: song(id) }), true, Date.now());
  };
  return { player, radio, like };
}

/** Lets the refill's plugin calls answer. */
async function settle() {
  for (let i = 0; i < 10; i++) await new Promise((resolve) => setTimeout(resolve, 0));
}

describe('Radio on the page', () => {
  it('asks for liked songs first', async () => {
    const { radio, player } = setUp(source(MUSIC));
    radio.count();
    expect(radio.seeds).toBe(0);
    await radio.start();
    expect(radio.on).toBe(false);
    expect(player.queue.length).toBe(0);
  });

  it('starts from a liked song, keeps five songs ahead and refills as they play, never twice', async () => {
    const music = source(MUSIC);
    const { radio, player, like } = setUp(music);
    like(MUSIC, 'a', 'b', 'c');
    radio.count();
    expect(radio.seeds).toBe(3);
    await radio.start();
    expect(radio.on).toBe(true);
    player.start();
    await settle();
    expect(['org.example.music:a', 'org.example.music:b', 'org.example.music:c']).toContain(player.ids[0]);
    expect(player.ahead).toBe(5);
    expect(music.asked.length).toBeGreaterThan(0);
    expect(music.asked.every((a) => a.count === 20)).toBe(true);
    for (let played = 0; played < 12; played++) {
      player.next();
      await settle();
      expect(player.ahead).toBeGreaterThanOrEqual(2);
    }
    const ids = player.ids;
    expect(new Set(ids).size).toBe(ids.length);
    expect(radio.finding).toBe(false);
  });

  it('leaves out a source whose terms keep its songs out of a mixed queue', async () => {
    const music = source(MUSIC);
    const nomix = source(NO_MIX, { ...POLICY, mixed_queue: false });
    const { radio, player, like } = setUp(music, nomix);
    like(NO_MIX, 'x', 'y');
    radio.count();
    expect(radio.seeds).toBe(0);
    like(MUSIC, 'a');
    radio.count();
    expect(radio.seeds).toBe(1);
    await radio.start();
    player.start();
    await settle();
    expect(player.ids.some((id) => id.startsWith(`${NO_MIX}:`))).toBe(false);
    expect(nomix.asked).toEqual([]);
  });

  it('rests a source that fails and does not ask again in a loop', async () => {
    const music = source(MUSIC);
    music.answer = 'fail';
    const { radio, player, like } = setUp(music);
    like(MUSIC, 'a', 'b');
    await radio.start();
    player.start();
    await settle();
    const calls = music.asked.length;
    expect(calls).toBeGreaterThan(0);
    expect(calls).toBeLessThanOrEqual(3);
    // Its liked songs still play; the source rests, so nothing asks it again at once.
    player.next();
    await settle();
    player.next();
    await settle();
    expect(music.asked.length).toBe(calls);
    expect(radio.on).toBe(true);
  });

  it('ends when something else plays, and Stop Radio takes its songs to come out', async () => {
    const music = source(MUSIC);
    const { radio, player, like } = setUp(music);
    like(MUSIC, 'a', 'b');
    await radio.start();
    player.start();
    await settle();
    expect(player.queue.length).toBe(6);
    const current = player.queue.current?.uid;
    radio.stop();
    expect(radio.on).toBe(false);
    expect(player.queue.length).toBe(1);
    expect(player.queue.current?.uid).toBe(current);
    expect(storage.has('jf.radio')).toBe(false);

    await radio.start();
    player.start();
    await settle();
    expect(radio.on).toBe(true);
    player.playEntries([{ kind: 'source', plugin: MUSIC, item: song('other') }]);
    expect(radio.on).toBe(false);
    expect(player.ids).toEqual([`${MUSIC}:other`]);
  });

  it('comes back with the queue after a reload', async () => {
    const music = source(MUSIC);
    const { radio, player, like } = setUp(music);
    like(MUSIC, 'a', 'b');
    await radio.start();
    player.start();
    await settle();
    const kept = JSON.parse(storage.get('jf.radio') ?? 'null') as { added: number[] };
    expect(kept.added.length).toBe(6);

    // A new page: the queue comes back from what the player saved, then Radio.
    const saved = player.core.save();
    const again = setUp(music);
    again.player.core.restore(saved);
    again.player.queue = JSON.parse(again.player.core.snapshot());
    again.radio.restore();
    expect(again.radio.on).toBe(true);
    again.radio.stop();
    expect(again.player.queue.length).toBe(1);
  });
});
