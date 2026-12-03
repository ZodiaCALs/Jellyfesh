// CSV playlists (docs/ui.md, "CSV playlists"; ADR-0031 §1), by jf-web's rules (playlist_csv).
// Import Playlist… reads a CSV file's rows and finds each by its link or in the library, then
// searches the ready sources for the rest, a few rows at a time, while its sheet says "Finding
// Songs… {done} of {total}" with Cancel (which keeps what was found). Then the sheet says "{found}
// of {total} songs found" and lists the songs not found. The playlist is named after the file and
// is made only when something was found. Export Playlist… writes the playlist's songs as CSV,
// with the source's name and the song's link for a source's songs.

import type { App } from './app';
import type { Item, PlaylistSummary, Saved } from './core/types';
import { saveFile } from './download';
import { t } from './i18n/index.svelte';
import { linkOf, savedOf } from './items';
import { LIBRARY, trackItem } from './state/library.svelte';
import { toast } from './state/toast.svelte';

type Found = { kind: 'library'; key: string } | { kind: 'source'; plugin: string; item: Item };

interface CsvSong {
  title: string;
  artist: string | null;
  album: string | null;
  duration_ms: number | null;
  isrc: string | null;
  source: string | null;
  link: string | null;
}

interface Plan {
  songs: CsvSong[];
  found: (Found | null)[];
  search: { row: number; query: string }[];
  sources: string[];
}

interface Limits {
  rows_at_once: number;
  row_ms: number;
  search_ms: number;
  results: number;
}

/** An import as its sheet shows it: while it searches, then its result. */
export interface CsvImportView {
  name: string;
  total: number;
  done: number;
  found: number;
  finished: boolean;
  missing: { title: string; artist: string | null }[];
  /** The playlist made, or null when nothing was found. */
  playlist: number | null;
}

class CsvImports {
  view = $state.raw<CsvImportView | null>(null);
  private cancelled = false;

  /** Cancel: stops searching and keeps what was found. */
  cancel() {
    this.cancelled = true;
  }

  close() {
    this.view = null;
  }

  async run(app: App, file: File) {
    const name = file.name.replace(/\.csv$/i, '').trim() || file.name;
    const limits = JSON.parse(app.jf.csv_limits()) as Limits;
    // The ready sources that play here, in order.
    const ready = app.sources.usable('ResolveStream').filter((p) => p.info?.playback_mode !== 'Remote');
    const sources = JSON.stringify(
      ready.map((p) => ({ plugin: p.id, name: p.name, links: p.info?.links ?? {}, searches: p.declares('Search') })),
    );
    let plan: Plan;
    try {
      plan = JSON.parse(app.library.csvImport(new Uint8Array(await file.arrayBuffer()), sources)) as Plan;
    } catch (error) {
      toast(t('Couldn’t read “{name}”: {reason}', { name: file.name, reason: error instanceof Error ? error.message : String(error) }));
      return;
    }
    this.cancelled = false;
    const found = [...plan.found];
    const total = plan.songs.length;
    const queue = [...plan.search];
    let done = total - queue.length;
    const show = (finished: boolean, playlist: number | null = null) => {
      this.view = {
        name,
        total,
        done,
        found: found.filter((f) => f !== null).length,
        finished,
        missing: finished ? plan.songs.flatMap((song, i) => (found[i] ? [] : [{ title: song.title, artist: song.artist }])) : [],
        playlist,
      };
    };
    show(false);
    const started = Date.now();
    const searcher = async () => {
      for (;;) {
        if (this.cancelled || Date.now() - started > limits.search_ms) return;
        const next = queue.shift();
        if (!next) return;
        const answers: [string, Item[]][] = [];
        await Promise.all(
          plan.sources.map(async (id) => {
            const source = app.sources.get(id);
            if (!source) return;
            try {
              answers.push([id, (await source.search(next.query, limits.results, limits.row_ms, ['Track'])).items]);
            } catch {
              // That source gives nothing for this row.
            }
          }),
        );
        if (this.cancelled) return;
        found[next.row] = JSON.parse(app.jf.csv_pick(JSON.stringify(plan.songs[next.row]), sources, JSON.stringify(answers))) as Found | null;
        done += 1;
        show(false);
      }
    };
    await Promise.all(Array.from({ length: Math.max(1, limits.rows_at_once) }, searcher));
    show(false);
    const songs = savedSongs(app, found);
    let playlist: number | null = null;
    if (songs.length > 0) {
      playlist = app.collections.createPlaylist(name);
      app.collections.addToPlaylist(playlist, songs);
    }
    show(true, playlist);
  }
}

export const csvImports = new CsvImports();

/** The songs found, in the file's order, as a playlist keeps them. */
function savedSongs(app: App, found: (Found | null)[]): Saved[] {
  const keys = found.flatMap((f) => (f?.kind === 'library' ? [f.key] : []));
  const views = app.library.tracksByKey(keys);
  let at = 0;
  const songs: Saved[] = [];
  for (const f of found) {
    if (!f) continue;
    if (f.kind === 'library') {
      const view = views[at++];
      if (view) songs.push(savedOf(LIBRARY, trackItem(view)));
    } else {
      songs.push(savedOf(f.plugin, f.item));
    }
  }
  return songs;
}

/** Export Playlist… as CSV: every song, a source's with its source's name and its link. */
export function exportCsv(app: App, playlist: PlaylistSummary) {
  const songs: CsvSong[] = app.collections.entries(playlist.id).map((entry) => {
    const fromLibrary = entry.plugin === LIBRARY;
    return {
      title: entry.item.title,
      artist: entry.item.artist,
      album: entry.item.album,
      duration_ms: entry.item.duration_ms,
      isrc: entry.item.isrc,
      source: fromLibrary ? null : (app.sources.get(entry.plugin)?.name ?? null),
      link: fromLibrary ? null : (linkOf(app, entry.plugin, entry.item)?.url ?? null),
    };
  });
  const bytes = app.jf.csv_export(JSON.stringify(songs));
  saveFile(new Blob([bytes as BlobPart], { type: 'text/csv' }), app.jf.csv_file_name(playlist.name));
}
