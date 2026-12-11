// Radio (ADR-0035; docs/ui.md "Radio"), by jf-web's rules (core/jf-web/src/radio.rs, after the
// core's): songs like the person's liked songs, from the library and the sources. The seeds are
// the favourites, then the liked songs of each ready source whose terms let its songs share a
// queue and that plays here. The station (jf-radio, shared with the core) picks a random seed and
// asks for songs like it: the library for a library song (the same artists, the same genres), the
// song's source for a source's song (`similar`, API 1.5), with a liked song now and then, never one
// of the latest. A few songs stay queued after the one playing and more come as they play.
//
// Radio ends when something else is played or the queue is cleared, and with Stop Radio, which
// takes its songs still to come out of the queue. It comes back with the queue after a reload (the
// station and the entries it added are kept in this browser). Offline it keeps to songs in the
// library; a source that fails rests for a while; a refill that finds nothing waits for the next
// song to start, so nothing loops.

import type { Jf } from '../core/wasm';
import type { ContentPolicy, Item, NewEntry, QueueSnapshot } from '../core/types';
import { t } from '../i18n/index.svelte';
import { CallError, type Plugin } from '../plugins/host';
import type { Collections } from './collections.svelte';
import type { Library } from './library.svelte';
import type { Player } from './player.svelte';
import type { SourceLibraries } from './sourceLibrary.svelte';
import { isReady, type Sources } from './sources.svelte';
import { toast } from './toast.svelte';

/** Where the station and its entries are kept while Radio is on. */
const KEY = 'jf.radio';

/** One of Radio's songs (`jf_radio::Song`). */
interface Song {
  track: unknown;
  title: string;
  artist: string | null;
  local: boolean;
}

/** A source song whose similar songs the page asks its plugin for (`radio::Ask`). */
interface Ask {
  seed: string;
  plugin: string;
  item: Item;
  count: number;
}

/** How a source's `similar` call ended (`radio::Asked`). */
type Asked =
  | { kind: 'songs'; seed: string; items: Item[] }
  | { kind: 'unsupported'; seed: string }
  | { kind: 'failed'; seed: string; message: string };

interface Kept {
  station: string;
  added: number[];
}

/** What a source shows Radio (`radio::SourceRules`). */
interface SourceRules {
  plugin: string;
  policy?: ContentPolicy;
  mode: string;
  capabilities: string[];
  ready: boolean;
}

/** Whether a source's songs may join Radio (jf-radio's `source_mixes`): its terms let them share a
 *  queue, and it streams through the page's engine. */
function mixes(rules: SourceRules): boolean {
  return rules.ready && rules.policy?.mixed_queue !== false && rules.mode === 'Stream' && rules.capabilities.includes('ResolveStream');
}

function readKept(): Kept | null {
  try {
    const raw = localStorage.getItem(KEY);
    return raw === null ? null : (JSON.parse(raw) as Kept);
  } catch {
    return null;
  }
}

function writeKept(kept: Kept | null) {
  try {
    if (kept) localStorage.setItem(KEY, JSON.stringify(kept));
    else localStorage.removeItem(KEY);
  } catch {
    // Storage full or blocked: Radio lasts this visit only.
  }
}

/** The entries after the current one in the playback order. */
function ahead(queue: QueueSnapshot): number {
  return queue.position === null ? 0 : Math.max(0, queue.length - queue.position - 1);
}

export class Radio {
  /** Radio is on: the queue is Radio's ("Playing from Radio"). */
  on = $state(false);
  /** The liked songs Radio can start from (0: "Like a few songs, then start Radio."). */
  seeds = $state(0);
  /** A refill is asking for songs. */
  finding = $state(false);
  private station: InstanceType<Jf['RadioStation']> | null = null;
  /** The entries Radio added (Stop Radio takes those still to come out). */
  private added = new Set<number>();
  private refilling = false;
  /** The last refill found nothing: none again until a song starts. */
  private quiet = false;
  /** The queue ended while Radio was finding songs: play the first one found. */
  private waiting = false;
  /** Bumps when Radio starts or ends, so a refill in flight from before is dropped. */
  private version = 0;

  constructor(
    private readonly jf: Jf,
    private readonly player: Player,
    private readonly sources: Sources,
    private readonly library: Library,
    private readonly collections: Collections,
    private readonly sourceLibraries: SourceLibraries,
  ) {
    player.radio = {
      replaced: () => this.end(),
      started: (uid) => this.started(uid),
      failed: (uid) => this.failed(uid),
      ended: () => this.queueEnded(),
      changed: () => void this.check(),
    };
    globalThis.addEventListener?.('online', () => void this.check());
  }

  /** After the queue came back: Radio too, when it was on. */
  restore() {
    const kept = readKept();
    if (!kept || this.player.queue.length === 0) {
      writeKept(null);
      this.count();
      return;
    }
    try {
      this.station = this.jf.RadioStation.restore(kept.station);
    } catch {
      writeKept(null);
      this.count();
      return;
    }
    this.added = new Set(kept.added);
    this.on = true;
    this.count();
  }

  /** Counts the liked songs Radio can start from (Favourites and For You read `seeds`). */
  count() {
    this.seeds = this.seedCount();
  }

  /** The liked songs Radio can start from now. */
  seedCount(): number {
    try {
      return (JSON.parse(this.seedList()) as Song[]).length;
    } catch {
      return 0;
    }
  }

  /** Start Radio: replaces the queue with a liked song, then fills it up. */
  async start() {
    await Promise.all(this.sources.usable('ResolveStream').map((plugin) => plugin.verify().catch(() => undefined)));
    const seeds = this.seedList();
    this.seeds = (JSON.parse(seeds) as Song[]).length;
    if (this.seeds === 0) {
      toast(t('Like a few songs, then start Radio.'));
      return;
    }
    const pick = crypto.getRandomValues(new Uint32Array(2));
    const station = new this.jf.RadioStation(pick[0], pick[1]);
    let first: Song;
    try {
      first = JSON.parse(station.start(seeds, this.context())) as Song;
    } catch {
      station.free();
      toast(t('You’re offline, and none of your liked songs is on this device.'));
      return;
    }
    const entries = JSON.parse(this.jf.radio_entries(JSON.stringify([first]))) as NewEntry[];
    this.version += 1;
    this.station?.free();
    this.station = station;
    this.added = new Set();
    this.quiet = false;
    this.waiting = false;
    this.refilling = false;
    this.finding = false;
    this.on = true;
    this.player.playRadio(entries);
    this.added = new Set(this.player.queue.current ? [this.player.queue.current.uid] : []);
    this.save();
    void this.check();
  }

  /** Stop Radio: its songs still to come leave the queue; what plays goes on. */
  stop() {
    if (!this.on) return;
    const current = this.player.queue.current?.uid;
    const upcoming = new Set(this.player.window((this.player.queue.position ?? -1) + 1, this.player.queue.length).map((r) => r.uid));
    const remove = [...this.added].filter((uid) => uid !== current && upcoming.has(uid));
    this.end();
    for (const uid of remove) this.player.remove(uid);
  }

  /** Radio ends (something else plays, the queue was cleared, or Stop Radio). */
  private end() {
    if (!this.on) return;
    this.version += 1;
    this.on = false;
    this.finding = false;
    this.refilling = false;
    this.waiting = false;
    this.added = new Set();
    this.station?.free();
    this.station = null;
    writeKept(null);
  }

  private save() {
    if (!this.on || !this.station) return;
    const queued = new Set(this.player.window(0, this.player.queue.length).map((r) => r.uid));
    for (const uid of this.added) if (!queued.has(uid)) this.added.delete(uid);
    writeKept({ station: this.station.state(), added: [...this.added] });
  }

  /** The sources as Radio sees them: what their manifests say and whether they are ready. */
  private rules(): SourceRules[] {
    return this.sources.usable('ResolveStream').map((plugin: Plugin) => ({
      plugin: plugin.id,
      policy: plugin.info?.content_policy,
      // Until its package is read, nothing is known of how it plays: it stays out.
      mode: plugin.info?.playback_mode ?? 'Vendor',
      capabilities: plugin.info?.capabilities ?? [],
      ready: plugin.info !== null && isReady(plugin, 'ResolveStream'),
    }));
  }

  private seedList(): string {
    return this.collections.radioSeeds(this.library.catalogue, this.sourceLibraries.kept, JSON.stringify(this.rules()));
  }

  /** The moment: the time, the network, and the sources asked for songs like their own. */
  private context(): string {
    const suggest = this.rules()
      .filter((s) => mixes(s) && s.capabilities.includes('Similar'))
      .map((s) => s.plugin);
    // Where the browser cannot tell, online.
    const online = typeof navigator === 'undefined' || navigator.onLine !== false;
    return JSON.stringify({ now_ms: Date.now(), online, suggest });
  }

  /** Fills the queue up when few of Radio's songs are left after the one playing. */
  private async check() {
    if (!this.on || !this.station || this.refilling) return;
    const need = this.jf.radio_refill(ahead(this.player.queue), false, this.quiet);
    if (need === 0) return;
    const version = this.version;
    const station = this.station;
    this.refilling = true;
    this.finding = true;
    try {
      const asks = JSON.parse(station.plan(this.seedList(), need, this.context(), this.library.catalogue)) as Ask[];
      const asked = await Promise.all(asks.map((ask) => this.ask(ask)));
      if (version !== this.version) return;
      const songs = JSON.parse(station.pick(JSON.stringify(asked), this.context())) as Song[];
      if (songs.length === 0) {
        this.quiet = true;
        return;
      }
      const entries = JSON.parse(this.jf.radio_entries(JSON.stringify(songs))) as NewEntry[];
      const uids = this.player.append(entries);
      for (const uid of uids) this.added.add(uid);
      this.save();
      if (this.waiting && uids.length > 0) {
        this.waiting = false;
        this.player.jumpTo(uids[0]);
      }
    } catch {
      // A refill that broke is like one that found nothing: tried again when a song starts.
      if (version === this.version) this.quiet = true;
    } finally {
      if (version === this.version) {
        this.refilling = false;
        this.finding = false;
      }
    }
  }

  /** Asks a source for songs like one of its own; never throws. */
  private async ask(ask: Ask): Promise<Asked> {
    const plugin = this.sources.get(ask.plugin);
    if (!plugin || !plugin.declares('Similar')) return { kind: 'unsupported', seed: ask.seed };
    try {
      return { kind: 'songs', seed: ask.seed, items: await plugin.similar(ask.item, ask.count) };
    } catch (error) {
      if (error instanceof CallError && (error.kind === 'not-declared' || error.plugin === 'Unsupported')) {
        return { kind: 'unsupported', seed: ask.seed };
      }
      return { kind: 'failed', seed: ask.seed, message: error instanceof Error ? error.message : String(error) };
    }
  }

  private started(uid: number) {
    if (!this.on || !this.station) return;
    const song = this.player.radioSong(uid);
    if (song) this.station.played(song);
    this.quiet = false;
    this.save();
    void this.check();
  }

  /** One of Radio's songs would not start: its source rests. */
  private failed(uid: number) {
    if (!this.on || !this.station || !this.added.has(uid)) return;
    const song = this.player.radioSong(uid);
    const source = song ? (JSON.parse(song) as { track: { source?: { plugin: string } } }).track.source?.plugin : undefined;
    if (source) this.station.failed(source, Date.now());
    this.save();
  }

  /** The queue ran out while Radio is on: play what the refill finds. */
  private queueEnded() {
    if (!this.on) return;
    this.waiting = true;
    this.quiet = false;
    void this.check();
  }
}
