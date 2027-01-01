// The player: the core's queue and rules (jf-web Core) driving the browser's audio engine.
//
// The core decides what plays (next, previous, shuffle, repeat, what to prepare), how two tracks
// join (gapless, or a crossfade of a given length with album continuity), what counts as a play,
// the ReplayGain scale and whether the limiter engages. This file resolves streams through the
// plugins (stepping down in quality when the browser cannot play a format), hands them to the
// engine, and keeps the views, the Media Session and the saved queue up to date.

import type { Jf } from '../core/wasm';
import { VOLUME_STEP } from '../volume';
import type {
  AudioFormat,
  FileMeta,
  FinishedPlay,
  Item,
  Lyrics,
  LyricTiming,
  NewEntry,
  PreviousAction,
  Quality,
  QualityMenuInfo,
  QueueSnapshot,
  RemoteDevices,
  ReplayGainInfo,
  RepeatMode,
  Row,
  TrackSort,
  Transition,
  WebSettings,
} from '../core/types';
import { AudioEngine, type MediaSource } from '../audio/engine';
import * as mediaSession from '../audio/mediaSession';
import type { Plan } from '../audio/scheduler';
import { prepareStream } from '../audio/streams';
import { monotonicNowNs, type PlaybackAnchor } from '../drawing/displayClock';
import { t } from '../i18n/index.svelte';
import { estimated, untilEnd } from '../nowPlaying';
import type { Plugin } from '../plugins/host';
import type { Artworks } from './artwork';
import type { Files } from './files';
import { gathering } from './gathering.svelte';
import { explain, type Sources } from './sources.svelte';
import type { ArtworkSource, Theme } from './theme.svelte';

type Core = InstanceType<Jf['Core']>;

interface Resolved {
  media: MediaSource;
  gain: number;
  replaygain: ReplayGainInfo | null;
  /** The quality asked for (null for a dropped file). */
  quality: Quality | null;
  /** What it is, for About This Song's Audio rows (with the core's quality label). */
  format: AudioFormat | null;
  expiresAt: number | null;
  release(): void;
}

/** The lyrics found for a song. `made`: AI Lyrics made them, with this engine ("Made by AI Lyrics · {engine}"). */
type FoundLyrics = { status: 'none' } | { status: 'loading' } | { status: 'missing' } | { status: 'ready'; lyrics: Lyrics; made?: string };

/** What the lyrics' views draw. `timing`: what has times in the lyrics as they were found, also while their
 *  words are estimated. */
export type LyricsState = Exclude<FoundLyrics, { status: 'ready' }> | (Extract<FoundLyrics, { status: 'ready' }> & { timing: LyricTiming });

const QUEUE_KEY = 'jf.queue';
const PLAYBACK_KEY = 'jf.playback';
const VOLUME_KEY = 'jf.volume';
/** Consecutive tracks that fail before playback stops instead of skipping on. */
const MAX_FAILURES = 3;
/** Re-resolve a stream this close to its expiry. */
const EXPIRY_MARGIN_MS = 30_000;
const NOW_PLAYING_ART = 1024;

const EMPTY: QueueSnapshot = { revision: 0, length: 0, position: null, current: null, shuffle: false, repeat: 'off', up_next: [] };

/** What Radio (ADR-0035) follows of the queue. */
export interface RadioHooks {
  /** Something else replaced the queue, or it was cleared: Radio ends. */
  replaced(): void;
  /** An entry started playing. */
  started(uid: number): void;
  /** An entry would not play. */
  failed(uid: number): void;
  /** The queue ran out. */
  ended(): void;
  /** Entries were added, removed or moved. */
  changed(): void;
}

function stoppedAnchor(positionMs = 0, durationMs: number | null = null): PlaybackAnchor {
  return {
    trackGeneration: 0n,
    positionUs: BigInt(Math.round(positionMs * 1000)),
    anchorMonoNs: monotonicNowNs(),
    rate: 0,
    durationUs: durationMs === null ? null : BigInt(Math.round(durationMs * 1000)),
  };
}

function read<T>(key: string): T | null {
  try {
    const raw = localStorage.getItem(key);
    return raw === null ? null : (JSON.parse(raw) as T);
  } catch {
    return null;
  }
}

/**
 * Whether the browser reports a metered connection, for Auto (ADR-0026 §1): a cellular one, or Save
 * Data turned on (the Network Information API, Chromium only; elsewhere never metered).
 */
function metered(): boolean {
  const connection = (navigator as Navigator & { connection?: { type?: string; saveData?: boolean } }).connection;
  return connection?.saveData === true || connection?.type === 'cellular';
}

function write(key: string, value: unknown) {
  try {
    localStorage.setItem(key, typeof value === 'string' ? value : JSON.stringify(value));
  } catch {
    // Storage full or blocked: this visit only.
  }
}

export class Player {
  queue = $state.raw<QueueSnapshot>(EMPTY);
  current = $state.raw<Row | null>(null);
  /** Which side the song playing came from: 1 from further on in the queue, -1 from before (Previous), for its
   *  movement (docs/ui.md, "Movement"). */
  way: 1 | -1 = 1;
  /** Playing, or about to (the person has not paused). */
  playing = $state(false);
  /** Resolving or buffering. */
  loading = $state(false);
  anchor = $state.raw<PlaybackAnchor>(stoppedAnchor());
  durationMs = $state<number | null>(null);
  volume = $state(1);
  muted = $state(false);
  /** The lyrics found for the song playing. */
  private found = $state.raw<FoundLyrics>({ status: 'none' });
  /** Estimate the Words is on (ADR-0059 §4). */
  private estimates = $state(false);
  /** The same with the timeline of a song of this length, once it is known: the pause after the last
   *  line ends with the song (docs/lyrics-model.md, "The current line"); and with their words estimated, where
   *  that is wanted and only the lines have times. */
  readonly lyrics = $derived.by((): LyricsState => {
    const found = this.found;
    if (found.status !== 'ready') return found;
    const guess = this.estimates ? estimated(this.jf, found.lyrics, this.durationMs) : null;
    return { ...found, timing: found.lyrics.doc.timing, lyrics: guess ?? untilEnd(this.jf, found.lyrics, this.durationMs) };
  });
  /** The last problem, for the banner. */
  problem = $state<string | null>(null);
  /** The person must press play (autoplay policy, or a restored queue). */
  waitingForPlay = $state(false);
  /** The current track's format, once its stream is prepared (with the core's quality label). */
  format = $state.raw<AudioFormat | null>(null);
  /** The devices of a remote session, for the bar's device button: none, as Jellyfesh Web plays
   *  no remote sources (they are refused at install, ADR-0018). */
  readonly remote: RemoteDevices | null = null;

  readonly engine: AudioEngine;
  /** An entry opened again at another streaming level, whose start is not a new play. */
  private reopened: number | null = null;
  /** What the player did lately (the last 100 events), for diagnostics and the end-to-end tests. */
  readonly trace: string[] = [];
  private resumeAt: number | null = null;
  private resolved = new Map<number, Resolved>();
  private resolving = new Map<number, Promise<Resolved>>();
  /** The entry whose artwork was asked for before its turn. */
  private prepared: number | null = null;
  private generation = 0;
  private failures = 0;
  private overlapping = false;
  private saveTimer: ReturnType<typeof setTimeout> | null = null;
  /** The queue's revision that is kept, while no other page of the app wrote its own over it. */
  private kept: number | null = null;
  private positionTimer: ReturnType<typeof setInterval> | null = null;
  private probe: HTMLAudioElement | null = null;

  constructor(
    private readonly jf: Jf,
    private readonly core: Core,
    private readonly sources: Sources,
    private readonly files: Files,
    private readonly theme: Theme,
    private readonly artworks: Artworks,
    private settings: WebSettings,
  ) {
    this.estimates = settings.word_by_word && settings.word_estimate;
    this.engine = new AudioEngine(
      {
        started: (uid, durationMs) => this.onStarted(uid, durationMs),
        advanced: (from, to) => this.onAdvanced(from, to),
        ended: (uid) => this.onEnded(uid),
        anchor: (anchor) => (this.anchor = anchor),
        buffering: (uid, buffering) => {
          if (uid === this.current?.uid) this.loading = buffering;
        },
        error: (uid, unsupported, message) => void this.onError(uid, unsupported, message),
        duration: (uid, durationMs) => {
          if (uid !== this.current?.uid) return;
          this.durationMs = durationMs;
          void this.armNext();
        },
        overlapping: (overlap) => {
          this.overlapping = overlap;
          this.updateLimiter();
        },
        blocked: (uid) => {
          this.note(`blocked ${uid}`);
          if (uid !== this.current?.uid) return;
          this.playing = false;
          this.loading = false;
          this.waitingForPlay = true;
        },
      },
      (points) => {
        const both = jf.fade_curves(points);
        return [both.slice(0, points), both.slice(points)];
      },
      JSON.parse(jf.limiter_params()),
    );
    const volume = read<{ volume: number; muted: boolean }>(VOLUME_KEY);
    if (volume) {
      this.volume = Math.min(1, Math.max(0, volume.volume));
      this.muted = volume.muted;
    }
    this.engine.setVolume(this.volume);
    this.engine.setMuted(this.muted);
    this.engine.setEq(settings.eq);
    mediaSession.bindMediaSession({
      play: () => this.play(),
      pause: () => this.pause(),
      next: () => this.next(),
      previous: () => this.previous(),
      seekTo: (ms) => this.seek(ms),
      seekBy: (ms) => this.seek(this.positionMs + ms),
      stop: () => this.stop(),
    });
    addEventListener('storage', (event) => {
      if (event.key === QUEUE_KEY || event.key === null) this.kept = null;
    });
    addEventListener('pagehide', () => this.savePosition());
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState === 'hidden') this.savePosition();
    });
  }

  // ---- startup and settings --------------------------------------------------------------------

  /** Restores the saved queue, ready to play (browsers do not start audio before a click). */
  restore() {
    const saved = (() => {
      try {
        return localStorage.getItem(QUEUE_KEY);
      } catch {
        return null;
      }
    })();
    if (!saved || !this.core.restore(saved)) return;
    this.queue = this.snapshot();
    const row = this.queue.current;
    if (!row) return;
    const playback = read<{ uid: number; position_ms: number }>(PLAYBACK_KEY);
    this.resumeAt = this.settings.resume_on_launch && playback?.uid === row.uid ? playback.position_ms : null;
    this.show(row, this.resumeAt ?? 0);
    this.waitingForPlay = this.resumeAt !== null;
  }

  applySettings(settings: WebSettings) {
    const before = this.settings;
    this.settings = settings;
    this.estimates = settings.word_by_word && settings.word_estimate;
    this.engine.setEq(settings.eq);
    for (const [uid, resolved] of this.resolved) {
      resolved.gain = this.core.replaygain_scale(JSON.stringify(resolved.replaygain));
      this.engine.setGain(uid, resolved.gain);
    }
    this.updateLimiter();
    if (JSON.stringify(before.crossfade) !== JSON.stringify(settings.crossfade)) void this.armNext();
    if (this.levelFor(before) !== this.levelFor(settings)) {
      this.dropPrepared();
      void this.reopenAtQuality();
    }
  }

  /**
   * The quality menu for what plays (the core's rules): Auto and the source's levels, or why there
   * are none ("Files play as they are." for library songs and dropped files).
   */
  get qualityMenu(): QualityMenuInfo {
    const row = this.current;
    if (!row || row.kind !== 'source') return this.parse<QualityMenuInfo>(this.jf.quality_menu(false));
    void this.sources.revision;
    const plugin = this.sourceItem(row)?.plugin;
    const policy = plugin?.info?.content_policy;
    return this.parse<QualityMenuInfo>(
      this.jf.quality_menu(true, plugin?.name ?? row.plugin ?? undefined, policy ? JSON.stringify(policy) : undefined),
    );
  }

  /** The level sources are asked for: Streaming Quality, with Auto resolved for this connection. */
  private levelFor(settings: WebSettings): Quality {
    return this.parse<Quality>(this.jf.streaming_level(settings.streaming_quality, metered()));
  }

  /**
   * A new streaming level (the quality menu, or Settings): the song playing opens again at the
   * same position when it can seek; otherwise the level applies from the next song (ADR-0026 §1).
   */
  private async reopenAtQuality() {
    const row = this.current;
    if (!row || row.kind !== 'source' || !this.loaded || !this.engine.canSeek) return;
    const generation = this.generation;
    let fresh: Resolved;
    try {
      fresh = await this.resolveNow(row, this.levelFor(this.settings));
    } catch {
      return;
    }
    if (generation !== this.generation || this.current?.uid !== row.uid || !this.loaded) {
      fresh.release();
      return;
    }
    const old = this.resolved.get(row.uid);
    this.resolved.set(row.uid, fresh);
    this.format = fresh.format;
    this.reopened = row.uid;
    this.note(`reopen ${row.uid} at ${fresh.quality}`);
    this.engine.play(row.uid, fresh.media, fresh.gain, this.engine.positionMs, !this.playing);
    old?.release();
    void this.armNext();
  }

  // ---- what the views call ----------------------------------------------------------------------

  /** Replaces the queue with `entries` and plays from `start`. */
  playEntries(entries: NewEntry[], start = 0, shuffle = false) {
    if (entries.length === 0) return;
    this.replaceQueue(() => this.core.play(JSON.stringify(entries), start, shuffle));
  }

  /** Shuffle: replaces the queue with `entries` shuffled, starting on a random one (the core's). */
  shuffleEntries(entries: NewEntry[]) {
    if (entries.length === 0) return;
    this.replaceQueue(() => this.core.play_shuffled(JSON.stringify(entries)));
  }

  /** Every song of the library in a list's order: from the song `from` (its key) on, or shuffled. */
  playLibrary(sort: TrackSort, descending: boolean, from: string | null, shuffle: boolean) {
    this.replaceQueue(() => this.core.play_library(sort, descending, from ?? undefined, shuffle));
  }

  /** What came of a list that is being gathered (src/lib/gather.ts), from its start or shuffled: more of
   *  it may be on its way, so its gathering goes on. */
  playGathered(entries: NewEntry[], shuffle: boolean) {
    if (entries.length === 0) return;
    const json = JSON.stringify(entries);
    this.replaceQueue(() => (shuffle ? this.core.play_shuffled(json) : this.core.play(json, 0, false)), { gathered: true });
  }

  /** Songs of that list that came after the ones that play: at the queue's end, or shuffled in. */
  arrive(entries: NewEntry[]) {
    if (entries.length === 0) return;
    this.core.extend_arriving(JSON.stringify(entries));
    this.changed();
  }

  /** Radio's first song: the queue becomes it, in order, not repeating (as the core starts Radio). */
  playRadio(entries: NewEntry[]) {
    if (entries.length === 0) return;
    this.replaceQueue(
      () => {
        this.core.set_repeat('off');
        this.core.play(JSON.stringify(entries), 0, false);
      },
      { radio: true },
    );
  }

  /** Radio's songs at the end of the queue; returns their entries' uids. */
  append(entries: NewEntry[]): number[] {
    if (entries.length === 0) return [];
    const wasEmpty = this.queue.length === 0;
    const uids = this.parse<number[]>(this.core.append(JSON.stringify(entries)));
    this.changed();
    if (wasEmpty) {
      const row = this.parse<Row | null>(this.core.current());
      if (row) this.show(row, 0);
    }
    return uids;
  }

  /** Entry `uid` as one of Radio's songs (`jf_radio::Song` JSON), or null. */
  radioSong(uid: number): string | null {
    const song = this.core.radio_song(uid);
    return song === 'null' ? null : song;
  }

  /** Radio follows the queue (set by the Radio state). */
  radio: RadioHooks | null = null;

  private replaceQueue(replace: () => void, { radio = false, gathered = false } = {}) {
    // Something else plays: a Shuffle still gathering its list stops (ADR-0044).
    if (!gathered) gathering.stop();
    if (!radio) this.radio?.replaced();
    this.engine.ensureContext();
    this.endPlay(false);
    try {
      replace();
    } catch (error) {
      this.problem = (error as Error).message;
      return;
    }
    this.failures = 0;
    this.dropPrepared();
    const row = this.parse<Row | null>(this.core.current());
    if (row) void this.startRow(row, 0, false);
  }

  /** Play Next (`next`) or Play Last. */
  enqueue(entries: NewEntry[], next: boolean) {
    if (entries.length === 0) return;
    const wasEmpty = this.queue.length === 0;
    this.core.enqueue(JSON.stringify(entries), next);
    this.changed();
    if (wasEmpty) {
      const row = this.parse<Row | null>(this.core.current());
      if (row) this.show(row, 0);
    }
  }

  /** The engine plays the current entry (not still the one before it while a stream resolves). */
  get loaded(): boolean {
    return this.engine.current !== null && this.engine.current === this.current?.uid;
  }

  /** The current entry's position, ms (0 until its stream starts). */
  get positionMs(): number {
    return this.loaded ? this.engine.positionMs : (this.resumeAt ?? 0);
  }

  play() {
    this.engine.ensureContext();
    this.waitingForPlay = false;
    if (this.loaded) {
      this.playing = true;
      this.engine.resume();
      return;
    }
    const row = this.current ?? this.parse<Row | null>(this.core.current());
    if (!row) return;
    const at = this.resumeAt ?? 0;
    this.resumeAt = null;
    void this.startRow(row, at, false);
  }

  pause() {
    this.note('pause');
    this.playing = false;
    this.engine.pause();
    mediaSession.setPlaybackState('paused');
    this.savePosition();
  }

  toggle() {
    if (this.playing) this.pause();
    else this.play();
  }

  stop() {
    this.note('stop');
    this.endPlay(false);
    this.generation += 1;
    this.engine.stop();
    this.playing = false;
    this.loading = false;
    mediaSession.setPlaybackState('none');
    this.savePosition();
  }

  next() {
    this.engine.ensureContext();
    this.endPlay(false);
    const row = this.parse<Row | null>(this.core.next(true));
    if (row) void this.startRow(row, 0, !this.playing && this.loaded);
    else this.stopAtEnd();
  }

  previous() {
    this.engine.ensureContext();
    const position = this.positionMs;
    const action = this.parse<PreviousAction | null>(this.core.previous(position, this.loaded));
    this.note(`previous at ${Math.round(position)} ms: ${action ? (action.action === 'play' ? `play ${action.row.uid}` : 'restart') : 'none'}`);
    if (!action) return;
    if (action.action === 'restart') {
      if (this.loaded) this.seek(0);
      else if (this.current) void this.startRow(this.current, 0, !this.playing);
      return;
    }
    this.endPlay(false);
    void this.startRow(action.row, 0, !this.playing && this.loaded, -1);
  }

  seek(positionMs: number) {
    if (!this.loaded) {
      if (this.current) this.resumeAt = Math.max(0, positionMs);
      this.anchor = stoppedAnchor(this.resumeAt ?? 0, this.durationMs);
      return;
    }
    const duration = this.engine.durationMs ?? this.durationMs;
    this.engine.seek(Math.max(0, duration ? Math.min(positionMs, duration - 250) : positionMs));
  }

  jumpTo(uid: number) {
    this.engine.ensureContext();
    this.endPlay(false);
    const from = this.queue.position;
    const row = this.parse<Row | null>(this.core.jump_to(uid));
    if (row) void this.startRow(row, 0, false, (this.snapshot().position ?? 0) < (from ?? 0) ? -1 : 1);
  }

  remove(uid: number) {
    const wasCurrent = this.core.remove(uid);
    this.release(uid);
    if (wasCurrent) {
      this.endPlay(false);
      const row = this.parse<Row | null>(this.core.current());
      if (row) void this.startRow(row, 0, !this.playing);
      else this.clearPlayer();
    }
    this.changed();
  }

  move(uid: number, to: number) {
    this.core.move_item(uid, to);
    this.changed();
  }

  clear() {
    gathering.stop();
    this.radio?.replaced();
    this.stop();
    this.core.clear();
    this.clearPlayer();
    this.changed();
  }

  setShuffle(on: boolean) {
    this.core.set_shuffle(on);
    this.changed();
  }

  cycleRepeat() {
    const order: RepeatMode[] = ['off', 'all', 'one'];
    const next = order[(order.indexOf(this.queue.repeat) + 1) % order.length];
    this.core.set_repeat(next);
    this.changed();
  }

  /** Moves the volume by `steps` steps of 5 % (Ctrl+↑/↓, the wheel over the bar's volume button). */
  stepVolume(steps: number) {
    this.setVolume(this.volume + steps * VOLUME_STEP);
  }

  setVolume(volume: number) {
    this.volume = Math.min(1, Math.max(0, volume));
    if (this.volume > 0 && this.muted) this.muted = false;
    this.engine.setVolume(this.volume);
    this.engine.setMuted(this.muted);
    write(VOLUME_KEY, { volume: this.volume, muted: this.muted });
  }

  setMuted(muted: boolean) {
    this.muted = muted;
    this.engine.setMuted(muted);
    write(VOLUME_KEY, { volume: this.volume, muted: this.muted });
  }

  /** The rows of the playback order from `offset` (the queue view's lazy list). */
  window(offset: number, limit: number): Row[] {
    return this.parse<Row[]>(this.core.window(offset, limit));
  }

  /** The source and item behind a row. */
  sourceItem(row: Row): { plugin: Plugin; item: Item } | null {
    if (row.kind !== 'source') return null;
    const found = this.parse<{ plugin: string; item: Item } | null>(this.core.source_item(row.uid));
    const plugin = found ? this.sources.get(found.plugin) : undefined;
    return found && plugin ? { plugin, item: found.item } : null;
  }

  // ---- internals ---------------------------------------------------------------------------------

  private note(event: string) {
    this.trace.push(`${Math.round(performance.now())} ${event}`);
    if (this.trace.length > 100) this.trace.shift();
  }

  private parse<T>(json: string): T {
    return JSON.parse(json) as T;
  }

  private snapshot(): QueueSnapshot {
    return this.parse<QueueSnapshot>(this.core.snapshot());
  }

  /** The queue changed: refresh the views, prepare what follows, save. */
  private changed() {
    this.queue = this.snapshot();
    if (this.engine.current !== null) void this.armNext();
    this.scheduleSave();
    this.radio?.changed();
  }

  private scheduleSave() {
    if (this.saveTimer) return;
    this.saveTimer = setTimeout(() => this.saveQueue(), 400);
  }

  /** Keeps the queue, unless it is kept as it is: a long one is megabytes of text, and the position in
   *  the song is kept every few seconds. */
  private saveQueue() {
    if (this.saveTimer) clearTimeout(this.saveTimer);
    this.saveTimer = null;
    const revision = this.core.revision();
    if (this.kept === revision) return;
    this.kept = revision;
    write(QUEUE_KEY, this.core.save());
  }

  private savePosition() {
    const uid = this.current?.uid;
    if (uid === undefined) return;
    write(PLAYBACK_KEY, { uid, position_ms: Math.round(this.positionMs) });
    this.saveQueue();
  }

  /** Shows `row` as the current entry: views, lyrics, artwork, Media Session. */
  private show(row: Row, positionMs: number, way: 1 | -1 = 1) {
    const changed = this.current?.uid !== row.uid;
    if (changed) this.way = way;
    this.current = row;
    this.queue = this.snapshot();
    if (changed) {
      this.durationMs = row.duration_ms;
      this.anchor = stoppedAnchor(positionMs, row.duration_ms);
      void this.loadLyrics(row);
      void this.loadArtwork(row);
    }
    this.scheduleSave();
  }

  private clearPlayer() {
    this.current = null;
    this.format = null;
    this.durationMs = null;
    this.anchor = stoppedAnchor();
    this.found = { status: 'none' };
    void this.theme.setArtwork(null);
    mediaSession.setMetadata(null);
    mediaSession.setPlaybackState('none');
  }

  /** The play in progress ends (a skip unless `natural`). */
  private endPlay(natural: boolean) {
    if (this.engine.current === null) return;
    const played = natural ? (this.engine.durationMs ?? this.durationMs ?? this.engine.positionMs) : this.engine.positionMs;
    this.finishPlay(played, natural);
  }

  /** Tells the core a play ended; it says whether it counted, which goes to `onPlayed`. */
  private finishPlay(playedMs: number, natural: boolean) {
    const play = this.parse<FinishedPlay | null>(this.core.finish(playedMs, natural));
    if (play) this.onPlayed?.(play);
  }

  private async startRow(row: Row, positionMs: number, paused: boolean, way: 1 | -1 = 1) {
    const generation = ++this.generation;
    this.note(`start ${row.uid} at ${Math.round(positionMs)}${paused ? ' paused' : ''} (playing ${this.playing})`);
    this.show(row, positionMs, way);
    this.playing = !paused;
    this.loading = !paused;
    this.problem = null;
    this.waitingForPlay = false;
    let resolved: Resolved;
    try {
      resolved = await this.resolve(row);
    } catch (error) {
      if (generation === this.generation) await this.failed(row, error);
      return;
    }
    if (generation !== this.generation) return;
    this.format = resolved.format;
    // Paused while the stream was resolving: load it paused.
    this.engine.play(row.uid, resolved.media, resolved.gain, positionMs, !this.playing);
    if (!this.playing) this.loading = false;
    this.prune();
    this.updateLimiter();
    this.startPositionTimer();
    void this.armNext();
  }

  /** Prepares the entry that follows on its own, and how it joins. */
  private async armNext() {
    const generation = this.generation;
    const current = this.current;
    const next = this.parse<Row | null>(this.core.upcoming());
    if (!current || !next) {
      this.engine.disarm();
      return;
    }
    let resolved: Resolved;
    try {
      resolved = await this.resolve(next);
    } catch {
      // It gets another try when it becomes current.
      if (generation === this.generation) this.engine.disarm();
      return;
    }
    if (generation !== this.generation || this.current?.uid !== current.uid) return;
    const still = this.parse<Row | null>(this.core.upcoming());
    if (still?.uid !== next.uid) return;
    const transition = this.parse<Transition>(this.core.transition(next.uid, this.engine.durationMs ?? undefined, undefined));
    const plan: Plan =
      transition.kind === 'crossfade' ? { kind: 'crossfade', overlapMs: transition.overlap_ms } : { kind: 'gapless' };
    this.engine.arm(next.uid, resolved.media, resolved.gain, plan);
    // Its artwork is there when it starts, and comes with its names.
    if (this.prepared === next.uid) return;
    this.prepared = next.uid;
    const artwork = await this.artworkOf(next).catch(() => null);
    if (artwork && generation === this.generation) this.theme.prepare(artwork);
  }

  /** The bytes of `row`'s audio, as the browser plays it (AI Lyrics decodes them). */
  async audioBytes(row: Row): Promise<ArrayBuffer> {
    const resolved = await this.resolve(row);
    const response = await fetch(resolved.media.url, { credentials: 'omit', mode: resolved.media.crossOrigin ? 'cors' : 'same-origin' });
    if (!response.ok) throw new Error(t('The song could not be read ({status}).', { status: response.status }));
    return response.arrayBuffer();
  }

  /** Lyrics AI Lyrics made for `row`'s song, shown when it has no synced lyrics of its own. */
  madeLyrics: ((row: Row) => { lyrics: Lyrics; engine: string } | null) | null = null;

  /** Each play that ended, counted or a skip (Recently Played and Most Played keep them). */
  onPlayed: ((play: FinishedPlay) => void) | null = null;

  /** Shows made lyrics now (a job finished for the song playing, or they were deleted). */
  refreshLyrics() {
    if (this.current) void this.loadLyrics(this.current);
  }

  /** A stream for `row` (prepared once; shared by concurrent callers). */
  private resolve(row: Row, quality?: Quality): Promise<Resolved> {
    const ready = this.resolved.get(row.uid);
    if (ready && quality === undefined && (ready.expiresAt === null || ready.expiresAt - Date.now() > EXPIRY_MARGIN_MS)) {
      return Promise.resolve(ready);
    }
    const busy = this.resolving.get(row.uid);
    if (busy && quality === undefined) return busy;
    if (ready) this.release(row.uid);
    const job = this.resolveNow(row, quality ?? this.levelFor(this.settings)).then(
      (resolved) => {
        this.resolving.delete(row.uid);
        this.resolved.get(row.uid)?.release();
        this.resolved.set(row.uid, resolved);
        return resolved;
      },
      (error) => {
        this.resolving.delete(row.uid);
        throw error;
      },
    );
    this.resolving.set(row.uid, job);
    return job;
  }

  private async resolveNow(row: Row, start: Quality): Promise<Resolved> {
    if (row.kind === 'file') {
      const meta = this.parse<FileMeta | null>(this.core.file_of(row.uid));
      const dropped = meta ? await this.files.open(meta.id) : undefined;
      if (!meta || !dropped) {
        switch (this.files.whyClosed(meta?.id ?? row.id)) {
          case 'pick':
            throw new Error(t('Pick the folder of this song again in Settings › Library to play it.'));
          case 'gone':
            throw new Error(t('This song is no longer in its folder.'));
          default:
            throw new Error(t('This file is no longer open. Drop it here again to play it.'));
        }
      }
      const tags = dropped.tags;
      const format = this.audioFormat(tags?.codec ?? null, tags?.sample_rate ?? null, tags?.channels ?? null, tags?.bitrate_kbps ?? null);
      return {
        media: { url: dropped.url, crossOrigin: false },
        gain: this.core.replaygain_scale(JSON.stringify(meta.replaygain)),
        replaygain: meta.replaygain,
        quality: null,
        format,
        expiresAt: null,
        release() {},
      };
    }
    const source = this.sourceItem(row);
    if (!source) throw new Error(t('The source of this song is not available.'));
    let quality = start;
    for (;;) {
      const info = await source.plugin.resolveStream(source.item, quality);
      const mime = info.codec ? this.jf.codec_mime(info.codec) : undefined;
      if (mime && !this.canPlay(mime)) {
        const lower = this.parse<Quality | null>(this.jf.next_quality(quality));
        if (lower) {
          quality = lower;
          continue;
        }
      }
      const prepared = await prepareStream(info, source.plugin.relay);
      const format = this.audioFormat(info.codec, null, null, info.bitrate_kbps);
      return {
        media: prepared.media,
        gain: this.core.replaygain_scale('null'),
        replaygain: null,
        quality,
        format,
        expiresAt: info.expires_at_ms,
        release: prepared.release,
      };
    }
  }

  /** The format with the core's quality label (jf-web's details rules), or null when unknown. */
  private audioFormat(codec: string | null, sampleRate: number | null, channels: number | null, kbps: number | null): AudioFormat | null {
    const format = JSON.parse(
      this.jf.audio_format(codec ?? undefined, sampleRate ?? undefined, undefined, channels ?? undefined, kbps ?? undefined),
    ) as AudioFormat;
    return format.codec || format.bitrate_kbps || format.sample_rate_hz ? format : null;
  }

  private canPlay(mime: string): boolean {
    this.probe ??= document.createElement('audio');
    return this.probe.canPlayType(mime) !== '';
  }

  private release(uid: number) {
    this.resolved.get(uid)?.release();
    this.resolved.delete(uid);
  }

  /** Lets go of streams nothing needs (keeps the current, the one after it and the one before). */
  private prune(keepAlso: number | null = null) {
    const upcoming = this.parse<Row | null>(this.core.upcoming());
    const keep = new Set([this.current?.uid, upcoming?.uid, this.engine.current, this.engine.armed, keepAlso]);
    for (const uid of [...this.resolved.keys()]) if (!keep.has(uid)) this.release(uid);
  }

  /** Everything prepared is stale (a new queue, or another quality). */
  private dropPrepared() {
    for (const uid of [...this.resolved.keys()]) if (uid !== this.engine.current) this.release(uid);
    this.engine.disarm();
  }

  private updateLimiter() {
    const scales: number[] = [];
    const current = this.engine.current;
    if (current !== null) scales.push(this.resolved.get(current)?.gain ?? 1);
    if (this.overlapping) {
      const armed = this.engine.armed;
      if (armed !== null) scales.push(this.resolved.get(armed)?.gain ?? 1);
    }
    this.engine.setLimiter(this.core.limiter_needed(Float32Array.from(scales), this.overlapping));
  }

  private startPositionTimer() {
    if (this.positionTimer) return;
    this.positionTimer = setInterval(() => {
      if (!this.playing) return;
      this.savePosition();
      const duration = this.engine.durationMs;
      if (duration) mediaSession.setPosition(this.engine.positionMs, duration, 1);
    }, 5000);
  }

  private stopAtEnd() {
    this.note('end of the queue');
    this.radio?.ended();
    // The core rewound to the first entry: show it, ready to play.
    this.generation += 1;
    this.engine.stop();
    this.playing = false;
    this.loading = false;
    this.dropPrepared();
    const row = this.parse<Row | null>(this.core.current());
    if (row) this.show(row, 0);
    else this.clearPlayer();
    this.anchor = stoppedAnchor(0, this.durationMs);
    mediaSession.setPlaybackState('paused');
  }

  // ---- engine events -----------------------------------------------------------------------------

  private onStarted(uid: number, durationMs: number | null) {
    this.note(`started ${uid}`);
    if (uid !== this.current?.uid) return;
    // The same play, at another streaming level.
    if (this.reopened === uid) this.reopened = null;
    else {
      this.core.started(uid, Date.now(), durationMs ?? undefined);
      this.radio?.started(uid);
    }
    this.failures = 0;
    this.loading = false;
    this.playing = true;
    if (durationMs) this.durationMs = durationMs;
    mediaSession.setPlaybackState('playing');
    if (durationMs) mediaSession.setPosition(this.engine.positionMs, durationMs, 1);
  }

  private onAdvanced(from: number, to: number) {
    this.note(`advanced ${from} -> ${to}`);
    // The finished track played to its end.
    this.finishPlay(this.durationMs ?? 0, true);
    const row = this.parse<Row | null>(this.core.next(false));
    if (!row || row.uid !== to) {
      // The queue changed under the engine: play what the queue says now.
      if (row) void this.startRow(row, 0, false);
      else this.stopAtEnd();
      return;
    }
    this.show(row, 0);
    this.format = this.resolved.get(to)?.format ?? null;
    this.prune(from);
    void this.armNext();
  }

  private onEnded(uid: number) {
    this.note(`ended ${uid}`);
    if (uid !== this.current?.uid) return;
    this.endPlay(true);
    const row = this.parse<Row | null>(this.core.next(false));
    if (row) void this.startRow(row, 0, false);
    else this.stopAtEnd();
  }

  private async onError(uid: number, unsupported: boolean, message: string) {
    this.note(`error ${uid}${unsupported ? ' (unsupported)' : ''}: ${message}`);
    const resolved = this.resolved.get(uid);
    const isCurrent = uid === this.current?.uid && uid === this.engine.current;
    if (unsupported && resolved?.quality) {
      const lower = this.parse<Quality | null>(this.jf.next_quality(resolved.quality));
      const row = isCurrent ? this.current : this.parse<Row | null>(this.core.upcoming());
      if (lower && row && row.uid === uid) {
        if (isCurrent) {
          const position = this.engine.positionMs;
          const generation = ++this.generation;
          try {
            const again = await this.resolve(row, lower);
            if (generation !== this.generation) return;
            this.engine.play(uid, again.media, again.gain, position, !this.playing);
            void this.armNext();
          } catch (error) {
            if (generation === this.generation) await this.failed(row, error);
          }
        } else {
          this.release(uid);
          this.engine.disarm();
          try {
            const again = await this.resolve(row, lower);
            const transition = this.parse<Transition>(this.core.transition(uid, this.engine.durationMs ?? undefined, undefined));
            this.engine.arm(
              uid,
              again.media,
              again.gain,
              transition.kind === 'crossfade' ? { kind: 'crossfade', overlapMs: transition.overlap_ms } : { kind: 'gapless' },
            );
          } catch {
            // Tried again when it becomes current.
          }
        }
        return;
      }
    }
    if (!isCurrent) {
      // The prepared next track failed: it is tried again when it becomes current.
      if (uid === this.engine.armed) this.engine.disarm();
      this.release(uid);
      return;
    }
    const row = this.current;
    if (!row) return;
    await this.failed(row, new Error(unsupported ? t('This browser cannot play this song’s format.') : message));
  }

  /** `row` cannot be played: say why and skip on, as the apps do (up to a few in a row). */
  private async failed(row: Row, error: unknown) {
    this.note(`failed ${row.uid}: ${error instanceof Error ? error.message : String(error)}`);
    this.radio?.failed(row.uid);
    const source = row.kind === 'source' ? this.sourceItem(row) : null;
    const reason = await explain(error, source?.plugin);
    this.problem = t('Could not play “{title}”: {reason}', { title: row.title, reason });
    this.loading = false;
    this.release(row.uid);
    this.failures += 1;
    if (this.failures >= MAX_FAILURES || this.current?.uid !== row.uid) {
      this.playing = false;
      this.engine.stop();
      return;
    }
    const next = this.parse<Row | null>(this.core.next(true));
    if (next && next.uid !== row.uid) void this.startRow(next, 0, false);
    else {
      this.playing = false;
      this.engine.stop();
    }
  }

  private async loadLyrics(row: Row) {
    this.found = { status: 'loading' };
    let lyrics: Lyrics | null = null;
    try {
      if (row.kind === 'file') {
        const meta = this.parse<FileMeta | null>(this.core.file_of(row.uid));
        lyrics = meta ? await this.files.lyrics(meta.id) : null;
      } else {
        const source = this.sourceItem(row);
        if (source?.plugin.declares('Lyrics')) lyrics = await source.plugin.lyrics(source.item);
      }
    } catch {
      lyrics = null;
    }
    if (this.current?.uid !== row.uid) return;
    const own = lyrics && lyrics.doc.lines.length > 0 ? lyrics : null;
    // Made lyrics show when the song has no synced lyrics of its own (ADR-0019).
    const made = own?.synced ? null : (this.madeLyrics?.(row) ?? null);
    if (made) this.found = { status: 'ready', lyrics: made.lyrics, made: made.engine };
    else this.found = own ? { status: 'ready', lyrics: own } : { status: 'missing' };
  }

  /** Where a song's artwork is to be had. */
  private async artworkOf(row: Row): Promise<ArtworkSource | null> {
    if (row.kind === 'file') {
      const meta = this.parse<FileMeta | null>(this.core.file_of(row.uid));
      const dropped = meta ? await this.files.open(meta.id).catch(() => undefined) : undefined;
      return dropped?.cover
        ? { kind: 'bytes', key: `file:${dropped.id}`, bytes: dropped.cover.bytes, mime: dropped.cover.mime }
        : null;
    }
    const found = this.sourceItem(row);
    const image = found ? await this.artworks.ref(found.plugin, found.item, NOW_PLAYING_ART) : null;
    return found && image ? { kind: 'remote', key: `${found.plugin.id}:${image.url}`, image, relay: found.plugin.relay } : null;
  }

  private async loadArtwork(row: Row) {
    const source = await this.artworkOf(row);
    if (this.current?.uid !== row.uid) return;
    await this.theme.setArtwork(source);
    if (this.current?.uid !== row.uid) return;
    mediaSession.setMetadata({
      title: row.title,
      artist: row.artist,
      album: row.album,
      artwork: this.theme.artwork,
    });
  }
}
