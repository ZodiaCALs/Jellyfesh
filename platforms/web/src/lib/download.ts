// Download in Jellyfesh Web (ADR-0025 §5, ADR-0034 §4; docs/ui.md, Allowed differences): a song from a
// source that allows downloads saves its original file, as Settings › Downloads says. With a folder
// the person chose (Chrome and Edge's File System Access API), it goes there in the folders its name
// makes, with its .lrc and cover beside it; otherwise through the browser's own downloads, named by
// the template's last part, and its .lrc and cover are offered after it (one file per click). The
// file stays byte for byte unless Add Missing Tags is on: then the media worker adds the checked
// tags it lacks. Every name and rule is the core's (jf-web). There is no queue, Downloads page or
// offline library on the web, and nothing is uploaded. A server that refuses the account (the
// plugin says so, 401 or 403, or an answer that is not a file, such as Subsonic's HTTP 200 with
// error 50 in JSON) is reported as the core words it: "Your {service} server doesn't allow
// downloads for this account." Nothing that is not a file is ever saved.
// A community plugin asks nothing first: Allow Unofficial Plugins' one warning covered its
// downloads (ADR-0033). Its file must be plain audio (never a protected one) and the whole song
// (never a preview), as jf-web's rules check (ADR-0029 §3).
// While Ask Each Time is on, Download opens the Download sheet first (ADR-0041): its choices go with
// that one song (`downloadSong`'s `how`), and into the settings only when the person keeps them.

import type { App } from './app';
import type { DownloadInfo, DownloadPlan, Item, Lyrics, SongTags, WebDownloadSettings } from './core/types';
import type { Folder } from './downloads/folder.svelte';
import { offers, saveInFolder, type Offered } from './downloads/save';
import { asks, choicesFrom } from './downloads/sheet';
import { t } from './i18n/index.svelte';
import { writeTags } from './media/client';
import { CallError, type Plugin } from './plugins/host';
import { headerOf, relayFetch, type RelayConfig } from './plugins/relay';
import { fetchDirect, fetchRelayed } from './state/artwork';
import { sheets } from './state/sheets.svelte';
import { explain } from './state/sources.svelte';

/** The server refused the account a download (the core's `DownloadError::NotAllowed`). */
class NotAllowed extends Error {}

/** A community download that is not plain audio, or a preview (`Protected`, `Preview`); its words. */
class Refused extends Error {}

/** How long an audio file plays, as the browser reads its header; null when it can't say. */
function durationOf(blob: Blob): Promise<number | null> {
  return new Promise((resolve) => {
    const url = URL.createObjectURL(blob);
    const audio = new Audio();
    const done = (ms: number | null) => {
      clearTimeout(timer);
      URL.revokeObjectURL(url);
      audio.removeAttribute('src');
      resolve(ms);
    };
    const timer = setTimeout(() => done(null), 5000);
    audio.preload = 'metadata';
    audio.onloadedmetadata = () => done(Number.isFinite(audio.duration) ? audio.duration * 1000 : null);
    audio.onerror = () => done(null);
    audio.src = url;
  });
}

/** A content type that is an answer rather than a file: JSON, XML, HTML or other text. */
function isAnswer(type: string): boolean {
  return /^(text\/|application\/([\w.-]+\+)?(json|xml)\b)/i.test(type.trim());
}

/** Whether a body's first bytes are text (`{`, `[` or `<`, as JSON, XML or HTML start) rather than audio. */
async function looksLikeText(blob: Blob): Promise<boolean> {
  const head = new Uint8Array(await blob.slice(0, 64).arrayBuffer());
  const first = head.find((byte) => byte !== 0x20 && byte !== 0x09 && byte !== 0x0a && byte !== 0x0d && byte !== 0xef && byte !== 0xbb && byte !== 0xbf);
  return first === 0x7b || first === 0x5b || first === 0x3c;
}

/** A fetched body, if it is a file: refusals and answers that are not files throw. */
async function fileOf(status: number, type: string, body: () => Promise<Blob>): Promise<Blob> {
  if (status === 401 || status === 403) throw new NotAllowed();
  if (status < 200 || status > 299) throw new Error(t('The server answered {status}.', { status }));
  if (isAnswer(type)) throw new NotAllowed();
  const blob = await body();
  if (blob.size === 0 || (await looksLikeText(blob))) throw new NotAllowed();
  return blob;
}

/** Whether Download is offered for `item` of `plugin`: a playable song of an on source that allows it. */
export function canDownload(app: App, plugin: string, item: Item): boolean {
  if (item.kind !== 'Track' || !item.playable) return false;
  const source = app.sources.get(plugin);
  return source !== undefined && source.blocked === null && source.declares('Download');
}

/** The file's bytes, with the headers the plugin gave, through the relay when its service needs one. */
async function fetchFile(info: DownloadInfo, relay: RelayConfig | null): Promise<Blob> {
  const headers = info.headers.map((h) => [h.name, h.value] as [string, string]);
  if (relay) {
    const { answer, response } = await relayFetch(relay, info.url, headers);
    const type = headerOf(answer, 'content-type') ?? '';
    return fileOf(answer.status, type, async () => new Blob([await response.arrayBuffer()], { type }));
  }
  const response = await fetch(info.url, { headers, mode: 'cors', credentials: 'omit', cache: 'no-store' });
  return fileOf(response.status, response.headers.get('content-type') ?? '', () => response.blob());
}

/** Hands a file to the browser to save as `name` (Download, Export Playlist…). */
export function saveFile(blob: Blob, name: string) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.hidden = true;
  document.body.append(link);
  link.click();
  link.remove();
  // The browser has taken the file once the click is handled; the URL can go a little later.
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

/** The size the cover file is asked for, and the cover in the tags (ADR-0034 §2–3). */
const COVER_FILE_PX = 1200;
const TAG_COVER_PX = 600;

/** A picture's bytes for `item` at about `size` px, through the relay where the source needs one. */
async function picture(app: App, source: Plugin, item: Item, size: number): Promise<Uint8Array | null> {
  const ref = await app.artworks.ref(source, item, size);
  if (!ref) return null;
  const headers = ref.headers.map((h) => [h.name, h.value] as [string, string]);
  const blob = source.relay ? await fetchRelayed(source.relay, ref.url, headers) : await fetchDirect(ref.url, headers);
  return blob ? new Uint8Array(await blob.arrayBuffer()) : null;
}

/** The source's lyrics as text for tags and the .lrc ({text, synced}); null without any. */
async function lyricsOf(app: App, source: Plugin, item: Item): Promise<{ text: string; synced: boolean } | null> {
  if (!source.declares('Lyrics')) return null;
  try {
    const lyrics: Lyrics | null = await source.lyrics(item);
    return lyrics ? JSON.parse(app.jf.download_lyrics(JSON.stringify(lyrics))) : null;
  } catch {
    return null;
  }
}

/** The song's genre as the source's details name it; null without one. */
async function genreOf(source: Plugin, item: Item): Promise<string | null> {
  if (!source.declares('Details')) return null;
  try {
    const details = await source.details(item);
    const genre = details.facts.find((fact) => fact.key === 'Genre')?.value.trim();
    return genre ? genre : null;
  } catch {
    return null;
  }
}

/** Add Missing Tags (ADR-0034 §3): the checked tags the original lacks, written by the media worker. */
async function withTags(app: App, source: Plugin, item: Item, plan: DownloadPlan, file: Blob, lyrics: string | null): Promise<Blob> {
  if (!plan.tags) return file;
  const tags: SongTags = {
    ...plan.song,
    genre: plan.needs.genre ? await genreOf(source, item) : null,
    lyrics: plan.tags.lyrics ? lyrics : null,
  };
  const cover = plan.needs.tag_cover ? await picture(app, source, item, TAG_COVER_PX) : null;
  const written = await writeTags(file, plan.file, tags, cover, plan.tags, 'add_missing');
  return written ? new Blob([written as Uint8Array<ArrayBuffer>], { type: file.type }) : file;
}

/** Offers the .lrc and cover after a song saved through the browser: one file per click. */
async function offerExtras(title: string, extras: Offered[]) {
  let left = extras;
  while (left.length > 0) {
    const lrc = left.find((offer) => offer.kind === 'lrc');
    const cover = left.find((offer) => offer.kind === 'cover');
    const answer = await sheets.choose({
      title: lrc && cover ? t('Save the Lyrics and Cover?') : lrc ? t('Save the Lyrics?') : t('Save the Cover?'),
      message: t('Your browser saves one file at a time: “{title}” is in your downloads.', { title }),
      action: lrc ? t('Save .lrc File') : t('Save Cover Image'),
      other: lrc && cover ? t('Save Cover Image') : undefined,
    });
    const chosen = answer === true ? (lrc ?? cover) : answer === 'other' ? cover : undefined;
    if (!chosen) return;
    saveFile(chosen.blob, chosen.name);
    left = left.filter((offer) => offer !== chosen);
  }
}

/**
 * Download (ADR-0041): the Download sheet while Ask Each Time is on, starting from the settings;
 * otherwise the song is saved at once as the settings say.
 */
export function startDownload(app: App, plugin: string, item: Item, toast: (text: string) => void) {
  const settings = app.settings.value.downloads;
  if (asks(settings)) sheets.downloading = { plugin, item, choices: choicesFrom(settings) };
  else void downloadSong(app, plugin, item, toast);
}

/** How one song is saved: the settings it uses and its folder (null: through the browser). */
export interface DownloadHow {
  settings: WebDownloadSettings;
  folder: Folder | null;
}

/**
 * Download: saves the song's original file into the chosen folder, or through the browser. The
 * folder's permission is asked first, while the click still lets the page ask; `how` (the Download
 * sheet's) has done that already.
 */
export async function downloadSong(app: App, plugin: string, item: Item, toast: (text: string) => void, how?: DownloadHow) {
  const source = app.sources.get(plugin);
  if (!source) return;
  const folder: Folder | null = how ? how.folder : await app.downloads.ready();
  toast(t('Downloading “{title}”…', { title: item.title }));
  try {
    const info = await source.download(item);
    let blob = await fetchFile(info, source.relay);
    if (!source.official) {
      const head = new Uint8Array(await blob.slice(0, 16).arrayBuffer());
      if (!app.jf.plain_audio(head)) throw new Refused(t('{service} sent a protected file, which Jellyfesh doesn’t download.', { service: source.name }));
      if (app.jf.is_preview(item.duration_ms ?? undefined, (await durationOf(blob)) ?? undefined)) {
        throw new Refused(t('{service} only lets your account play a preview of this song.', { service: source.name }));
      }
    }
    const settings = how?.settings ?? app.settings.value.downloads;
    const plan: DownloadPlan = JSON.parse(
      app.jf.download_plan(JSON.stringify(item), source.name, info.container, JSON.stringify(settings), folder !== null),
    );
    const lyrics = plan.needs.lyrics ? await lyricsOf(app, source, item) : null;
    blob = await withTags(app, source, item, plan, blob, lyrics?.text ?? null);
    // Only synced lyrics make an .lrc.
    const lrc = lyrics?.synced ? lyrics.text : null;
    if (folder) {
      const saved = await saveInFolder(app.jf, folder, plan, blob, {
        lrc,
        cover: () => picture(app, source, item, COVER_FILE_PX),
      });
      toast(t('Saved “{title}” in {folder}.', { title: item.title, folder: `${folder.name}/${saved.song}` }));
    } else {
      saveFile(blob, plan.file);
      const cover = plan.needs.cover_file ? await picture(app, source, item, COVER_FILE_PX) : null;
      await offerExtras(item.title, offers(app.jf, plan, plan.file, lrc, cover));
    }
  } catch (error) {
    // The plugin answers `unsupported` when the server refuses the account (WIT 1.3).
    const refused = error instanceof NotAllowed || (error instanceof CallError && error.plugin === 'Unsupported');
    const reason =
      error instanceof Refused
        ? error.message
        : refused
          ? t('Your {service} server doesn’t allow downloads for this account.', { service: source.name })
          : await explain(error, source);
    toast(t('Couldn’t download “{title}”: {reason}', { title: item.title, reason }));
  }
}
