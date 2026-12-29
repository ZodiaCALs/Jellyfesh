// A Shuffle of a source's list gathers every page first, then shuffles the whole list (ADR-0044),
// as the core does: jf-web's `Gather` keeps the core's rules (at most 5,000 songs, the most a
// plugin answers per page, one page after another; an artist's albums album by album), and this
// asks the source for the pages. `gathering` shows how far it got, with Cancel, while more pages
// are to come; a list longer than the limit plays its first 5,000 songs and says so.
//
// A source that is busy or out of reach does not end the list (ADR-0053): the same page is asked
// for again after a while, with the core's waits (jf-web's `Patience`). What came is not lost, and
// with `late` it plays meanwhile: the rest follows behind the music.

import type { Jf } from './core/wasm';
import type { Item, ItemPage, PluginError } from './core/types';
import { gathering, type Run } from './state/gathering.svelte';

/** The albums of an artist looked into at most, as the core. */
const ALBUMS = 50;

/** Asks a source for one page of a list. */
export type PageOf = (cursor: string | null, limit: number) => Promise<ItemPage>;

/** Why a source cannot answer just now, as the core's `ListNotice`: "{Service} is busy.", "{Service} can't be reached." */
export type Hold = 'Busy' | 'Unreachable';

/**
 * A gathering as the page shows it. `waiting` says what the list waits for, until the next
 * `progress`; a gathering that does not show it leaves it out.
 */
export type GatherRun = Run & { waiting?(hold: Hold): void };

/**
 * What a gathering came to: the items in the list's order, whether it had more songs than the
 * limit, and why a page failed when only part of the list came. `more`: the rest is on its way
 * (`late`).
 */
export interface Gathered {
  items: Item[];
  capped: boolean;
  error: unknown;
  more: boolean;
}

/**
 * Takes the pages that come after the songs that play already: they join the queue at its end, or
 * shuffled in (`extend_arriving`). `error` is why the list ends early, once, with the last call.
 */
export type Late = (items: Item[], error: unknown) => void;

/** Why a call failed for a moment, by the core's rules; `null` for an error that asking again does not mend. */
function holdOf(jf: Jf, error: unknown): Hold | null {
  const plugin = (error as { plugin?: PluginError | null } | null)?.plugin;
  return plugin ? ((jf.hold_of(JSON.stringify(plugin)) ?? null) as Hold | null) : null;
}

/** Waits; false as soon as nobody wants what comes after it. */
async function pause(ms: number, run: Run): Promise<boolean> {
  const until = Date.now() + ms;
  while (!run.stopped()) {
    const left = until - Date.now();
    if (left <= 0) return true;
    await new Promise((resolve) => setTimeout(resolve, Math.min(left, 200)));
  }
  return false;
}

/**
 * Every page of a list (`pageOf`); an artist (albums and no songs) gives its albums' songs
 * (`albumPages`). `null` when Cancel or a newer gathering stopped it. A page that fails for good
 * ends the list: what came is the list, unless nothing did (then the error is thrown). For a
 * Shuffle (`shuffle`), a list longer than the limit says that its first songs are shuffled.
 *
 * With `late`, a source that keeps the list waiting does not keep the person waiting: what came is
 * returned (`more`), and the pages after it go to `late` as they come.
 */
export function gatherAll(
  jf: Jf,
  pageOf: PageOf,
  albumPages?: (album: Item) => PageOf,
  shuffle = true,
  late?: Late,
): Promise<Gathered | null> {
  return new Promise((resolve, reject) => {
    void readPages(jf, pageOf, albumPages, shuffle, late, resolve).catch(reject);
  });
}

async function readPages(
  jf: Jf,
  pageOf: PageOf,
  albumPages: ((album: Item) => PageOf) | undefined,
  shuffle: boolean,
  late: Late | undefined,
  resolve: (gathered: Gathered | null) => void,
) {
  const run: GatherRun = gathering.begin();
  const patience = jf.Patience.brief();
  let gather = new jf.Gather();
  /** What is left to read, the list being read first: the list itself, or an artist's albums. */
  let lists: PageOf[] = [pageOf];
  let cursor: string | null = null;
  let albums = false;
  /** The songs that came play already: how many items they are. */
  let playing: number | null = null;
  let wasBusy = false;

  const itemsSoFar = () => JSON.parse(gather.items()) as Item[];
  const progress = () => run.progress(gather.songs(), albums ? null : (gather.total() ?? null));
  /** Hands what came on, first or late. */
  const handOn = (more: boolean, error: unknown = null) => {
    const items = itemsSoFar();
    if (playing === null) resolve({ items, capped: gather.capped(), error, more });
    else late?.(items.slice(playing), error);
    playing = items.length;
  };

  try {
    while (lists.length > 0) {
      if (run.stopped()) return resolve(null);
      gather.asking(cursor ?? undefined);
      let page: ItemPage;
      try {
        page = await lists[0](cursor, jf.Gather.page_size());
      } catch (error) {
        if (run.stopped()) return resolve(null);
        const hold = holdOf(jf, error);
        const wait = hold ? patience.next(undefined, Math.random()) : undefined;
        if (hold === null || wait === undefined) {
          if (playing === null && gather.songs() === 0) throw error;
          handOn(false, error);
          return;
        }
        wasBusy ||= hold === 'Busy';
        if (late && playing === null && wait > jf.Patience.shuffle_waits() && gather.songs() > 0) {
          handOn(true);
          patience.lengthen();
        }
        run.waiting?.(hold);
        if (!(await pause(wait, run))) return resolve(null);
        continue;
      }
      if (run.stopped()) return resolve(null);
      patience.answered();
      cursor = gather.add(JSON.stringify(page)) ?? null;
      if (cursor === null) {
        // This list is in.
        lists.shift();
        gather.next_list();
        if (!albums && albumPages && gather.songs() === 0) {
          const found = itemsSoFar().filter((i) => i.kind === 'Album');
          if (found.length > 0) {
            albums = true;
            gather.free();
            gather = new jf.Gather();
            if (found.length > ALBUMS) gather.more_left();
            lists = found.slice(0, ALBUMS).map(albumPages);
          }
        }
        if (gather.full() && lists.length > 0) {
          gather.more_left();
          lists = [];
        }
        if (lists.length === 0) break;
      }
      progress();
      if (playing !== null) handOn(true);
      if (wasBusy && !(await pause(jf.Patience.ease(), run))) return resolve(null);
    }
    run.done(gather.capped() && shuffle ? jf.Gather.limit() : null);
    handOn(false);
  } finally {
    gather.free();
    patience.free();
    run.end();
  }
}
