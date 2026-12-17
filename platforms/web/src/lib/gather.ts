// A Shuffle of a source's list gathers every page first, then shuffles the whole list (ADR-0044),
// as the core does: jf-web's `Gather` keeps the core's rules (at most 5,000 songs, the most a
// plugin answers per page, one page after another; an artist's albums album by album), and this
// asks the source for the pages. `gathering` shows how far it got, with Cancel, while more pages
// are to come; a list longer than the limit plays its first 5,000 songs and says so.

import type { Jf } from './core/wasm';
import type { Item, ItemPage } from './core/types';
import { gathering } from './state/gathering.svelte';

/** The albums of an artist looked into at most, as the core. */
const ALBUMS = 50;

/** Asks a source for one page of a list. */
export type PageOf = (cursor: string | null, limit: number) => Promise<ItemPage>;

/**
 * What a gathering came to: the items in the list's order, whether it had more songs than the
 * limit, and why a page failed when only part of the list came.
 */
export interface Gathered {
  items: Item[];
  capped: boolean;
  error: unknown;
}

/**
 * Every page of a list (`pageOf`); an artist (albums and no songs) gives its albums' songs
 * (`albumPages`). `null` when Cancel or a newer gathering stopped it. A page that fails ends the
 * list: what came is the list, unless nothing did (then the error is thrown). For a Shuffle
 * (`shuffle`), a list longer than the limit says that its first songs are shuffled.
 */
export async function gatherAll(
  jf: Jf,
  pageOf: PageOf,
  albumPages?: (album: Item) => PageOf,
  shuffle = true,
): Promise<Gathered | null> {
  const run = gathering.begin();
  const gather = new jf.Gather();
  try {
    let error: unknown = null;
    // One list, page by page; false when it was stopped.
    const read = async (pages: PageOf): Promise<boolean> => {
      gather.next_list();
      let cursor: string | null = null;
      for (;;) {
        if (run.stopped()) return false;
        gather.asking(cursor ?? undefined);
        let page: ItemPage;
        try {
          page = await pages(cursor, jf.Gather.page_size());
        } catch (e) {
          error = e;
          return true;
        }
        if (run.stopped()) return false;
        cursor = gather.add(JSON.stringify(page)) ?? null;
        if (cursor === null) return true;
        run.progress(gather.songs(), gather.total() ?? null);
      }
    };
    if (!(await read(pageOf))) return null;
    let items = JSON.parse(gather.items()) as Item[];
    let capped = gather.capped();
    if (error === null && albumPages && !items.some((i) => i.kind === 'Track')) {
      const albums = items.filter((i) => i.kind === 'Album');
      const songs = new jf.Gather();
      try {
        if (albums.length > ALBUMS) songs.more_left();
        for (const [n, album] of albums.slice(0, ALBUMS).entries()) {
          if (songs.full()) {
            songs.more_left();
            break;
          }
          songs.next_list();
          let cursor: string | null = null;
          for (;;) {
            if (run.stopped()) return null;
            songs.asking(cursor ?? undefined);
            let page: ItemPage;
            try {
              page = await albumPages(album)(cursor, jf.Gather.page_size());
            } catch (e) {
              error = e;
              break;
            }
            if (run.stopped()) return null;
            cursor = songs.add(JSON.stringify(page)) ?? null;
            if (cursor === null) break;
            run.progress(songs.songs(), null);
          }
          if (error !== null) break;
          if (n + 1 < Math.min(albums.length, ALBUMS)) run.progress(songs.songs(), null);
        }
        items = JSON.parse(songs.items()) as Item[];
        capped = songs.capped();
      } finally {
        songs.free();
      }
    }
    if (error !== null && !items.some((i) => i.kind === 'Track')) throw error;
    run.done(capped && shuffle ? jf.Gather.limit() : null);
    return { items, capped, error };
  } finally {
    gather.free();
    run.end();
  }
}
