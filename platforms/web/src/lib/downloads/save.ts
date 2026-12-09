// Saving a downloaded song in Jellyfesh Web (ADR-0034 §4), once the core has planned it
// (`download_plan`): into the chosen folder, in the folders its name makes, with its .lrc and
// cover beside it; or through the browser's own downloads, which save one file per click, so the
// .lrc and cover are offered after the song. Every name comes from the core's rules (jf-web).

import type { CoverPlace, DownloadPlan } from '../core/types';
import type { Folder } from './folder.svelte';

/** The core's name rules this module uses (jf-web; the tests pass the real module). */
export interface NameRules {
  unique_download_name(stem: string, extension: string, taken: string): string;
  beside_song(songFile: string, extension: string): string;
  cover_file_name(place: string, songFile: string, head: Uint8Array): string | undefined;
  is_folder_art(name: string): boolean;
}

/** What goes beside the song: the .lrc's text (synced lyrics only), and the cover file, fetched only when needed. */
export interface Extras {
  lrc: string | null;
  cover: () => Promise<Uint8Array | null>;
}

/** What was saved in the folder: the path of each file inside it. */
export interface Saved {
  song: string;
  lrc: string | null;
  cover: string | null;
}

/** The names in a folder. */
export async function namesIn(folder: Folder): Promise<string[]> {
  const names: string[] = [];
  for await (const entry of folder.values()) names.push(entry.name);
  return names;
}

/** The folder at `path` inside `root`, made where it is missing. */
export async function folderAt(root: Folder, path: string[]): Promise<Folder> {
  let folder = root;
  for (const name of path) folder = await folder.getDirectoryHandle(name, { create: true });
  return folder;
}

/** Whether `folder` has a file called `name`. */
async function has(folder: Folder, name: string): Promise<boolean> {
  try {
    await folder.getFileHandle(name);
    return true;
  } catch {
    return false;
  }
}

/** Writes `data` as `name` in `folder`, replacing a file of that name. */
export async function writeFile(folder: Folder, name: string, data: Blob): Promise<void> {
  const file = await folder.getFileHandle(name, { create: true });
  const writable = await file.createWritable();
  try {
    await writable.write(data);
    await writable.close();
  } catch (error) {
    await writable.abort().catch(() => {});
    throw error;
  }
}

/**
 * Saves the song into `root` as `plan` says: its folders made, " (2)" for a taken name, the .lrc
 * beside it, and the cover in the album's folder (unless the folder has a cover already) or
 * named after the song. A file that is there already is never replaced, but the .lrc of a song
 * saved under a new name.
 */
export async function saveInFolder(rules: NameRules, root: Folder, plan: DownloadPlan, song: Blob, extras: Extras): Promise<Saved> {
  const folder = await folderAt(root, plan.folders);
  const names = await namesIn(folder);
  const file = rules.unique_download_name(plan.stem, plan.extension, JSON.stringify(names));
  await writeFile(folder, file, song);
  const at = (name: string) => [...plan.folders, name].join('/');
  const saved: Saved = { song: at(file), lrc: null, cover: null };
  if (plan.lrc && extras.lrc !== null) {
    const name = rules.beside_song(file, 'lrc');
    await writeFile(folder, name, new Blob([extras.lrc], { type: 'text/plain;charset=utf-8' }));
    saved.lrc = at(name);
  }
  // A second song of the album finds its cover there: nothing is fetched or written.
  const coverThere = plan.cover === 'album_folder' && names.some((name) => rules.is_folder_art(name));
  if (plan.cover && !coverThere) {
    const bytes = await extras.cover();
    const name = bytes ? rules.cover_file_name(plan.cover, file, bytes.subarray(0, 16)) : undefined;
    if (bytes && name && !(await has(folder, name))) {
      await writeFile(folder, name, new Blob([bytes as Uint8Array<ArrayBuffer>]));
      saved.cover = at(name);
    }
  }
  return saved;
}

/** A file the browser can save. */
export interface Offered {
  name: string;
  blob: Blob;
  kind: 'lrc' | 'cover';
}

/**
 * The files to offer after a song saved through the browser (named after its file `songFile`):
 * its .lrc and cover, when those settings are on and the source has them.
 */
export function offers(rules: NameRules, plan: DownloadPlan, songFile: string, lrc: string | null, cover: Uint8Array | null): Offered[] {
  const out: Offered[] = [];
  if (plan.lrc && lrc !== null) {
    out.push({ name: rules.beside_song(songFile, 'lrc'), blob: new Blob([lrc], { type: 'text/plain;charset=utf-8' }), kind: 'lrc' });
  }
  const place: CoverPlace = 'beside_song';
  const name = plan.cover && cover ? rules.cover_file_name(place, songFile, cover.subarray(0, 16)) : undefined;
  if (name && cover) out.push({ name, blob: new Blob([cover as Uint8Array<ArrayBuffer>]), kind: 'cover' });
  return out;
}
