// Settings › Downloads in Jellyfesh Web (ADR-0034): the name picker's parts, words and edits with the
// core's real rules (jf-web, built by `npm run wasm`), and saving a song into a chosen folder with its
// .lrc and cover, or offering them after a browser download, against an in-memory folder.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { DownloadPlan, DownloadTemplate, Item, TemplateEdit, WebDownloadSettings } from '../../src/lib/core/types';
import type { Folder, FolderFile } from '../../src/lib/downloads/folder.svelte';
import { chip, FIELDS, issueWords, MARKS, moves, TAGS } from '../../src/lib/downloads/names';
import { offers, saveInFolder } from '../../src/lib/downloads/save';
import {
  asks,
  choicesFrom,
  type DownloadChoices,
  folderName,
  keptFolder,
  keptSettings,
  settingsFor,
  tagsApply,
  useNextTime,
} from '../../src/lib/downloads/sheet';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

const DEFAULT = '{album_artist}/{album}/{track} {title}';
const show = (template: string): DownloadTemplate => JSON.parse(jf.download_template(template));
const edit = (template: string, change: TemplateEdit): string => jf.edit_download_template(template, JSON.stringify(change));

/** A folder kept in memory, as the File System Access API's handles behave. */
class MemoryFolder implements Folder {
  readonly kind = 'directory';
  readonly folders = new Map<string, MemoryFolder>();
  readonly files = new Map<string, Blob>();
  constructor(readonly name: string) {}

  async getDirectoryHandle(name: string, options?: { create?: boolean }): Promise<Folder> {
    let folder = this.folders.get(name);
    if (!folder) {
      if (!options?.create) throw new DOMException(`${name} is not there`, 'NotFoundError');
      folder = new MemoryFolder(name);
      this.folders.set(name, folder);
    }
    return folder;
  }

  async getFileHandle(name: string, options?: { create?: boolean }): Promise<FolderFile> {
    if (!this.files.has(name) && !options?.create) throw new DOMException(`${name} is not there`, 'NotFoundError');
    return {
      createWritable: async () => {
        const parts: Blob[] = [];
        return {
          write: async (data: Blob) => void parts.push(data),
          close: async () => void this.files.set(name, new Blob(parts)),
          abort: async () => {},
        };
      },
    };
  }

  async *values() {
    for (const name of this.folders.keys()) yield { kind: 'directory' as const, name };
    for (const name of this.files.keys()) yield { kind: 'file' as const, name };
  }

  /** The folder at `path`. */
  at(...path: string[]): MemoryFolder {
    return path.reduce<MemoryFolder>((folder, name) => folder.folders.get(name)!, this);
  }
}

function song(title: string, track: number): Item {
  return {
    id: `s${track}`,
    kind: 'Track',
    title,
    artist: 'Glass Harbour',
    album: 'Slow Tide',
    album_id: null,
    artist_id: null,
    duration_ms: 180_000,
    track_number: track,
    disc_number: null,
    year: 2025,
    child_count: null,
    isrc: null,
    artwork: null,
    explicit: false,
    playable: true,
    unplayable: null,
  } as unknown as Item;
}

function settings(change: Partial<WebDownloadSettings> = {}): WebDownloadSettings {
  return { ...(JSON.parse(new jf.Core(1, 2).settings()).downloads as WebDownloadSettings), ...change };
}

function plan(item: Item, downloads: WebDownloadSettings, folder: boolean): DownloadPlan {
  return JSON.parse(jf.download_plan(JSON.stringify(item), 'Subsonic', 'wav', JSON.stringify(downloads), folder));
}

const PNG = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52]);

describe('the name picker', () => {
  it('shows the default template as chips, with its preview', () => {
    const shown = show(DEFAULT);
    expect(shown.valid).toBe(true);
    expect(shown.preview).toBe('Album Artist/Album/01 Title.flac');
    expect(shown.parts.map((part) => chip(part).shown)).toEqual(['Album Artist', '/', 'Album', '/', 'Track Number', '␣', 'Title']);
    expect(chip({ kind: 'text', text: 'Disc' })).toEqual({ kind: 'text', shown: '“Disc”', translate: false, name: null });
    expect(chip({ kind: 'separator', separator: 'dash' }).name).toBe('Dash');
    expect(jf.download_default_template()).toBe(DEFAULT);
  });

  it('builds a template from the buttons, and moves and removes parts', () => {
    let template = '';
    expect(show(template).issues).toEqual([{ kind: 'empty' }]);
    for (const part of [
      { kind: 'field', field: 'artist' },
      MARKS[0].part,
      { kind: 'field', field: 'track' },
      MARKS[2].part,
      { kind: 'field', field: 'title' },
    ] as const) {
      template = edit(template, { kind: 'add', part });
    }
    expect(template).toBe('{artist}/{track} - {title}');
    expect(show(template).preview).toBe('Artist/01 - Title.flac');
    // A folder break at the end waits for the next part: an error until then, not saved.
    const open = edit('{artist}', { kind: 'add', part: MARKS[0].part });
    expect(show(open).valid).toBe(false);
    expect(issueWords(show(open).issues[0])).toEqual({ text: 'The name ends with a folder: add a part after the last /.', error: true });
    // Move Left, Move Right, Remove, as the chip's menu offers them.
    expect(moves(0, 5)).toEqual({ left: false, right: true });
    expect(moves(4, 5)).toEqual({ left: true, right: false });
    expect(edit(template, { kind: 'move', from: 4, to: 3 })).toBe('{artist}/{track}{title} - ');
    expect(edit(template, { kind: 'move', from: 2, to: 3 })).toBe('{artist}/ - {track}{title}');
    expect(edit(template, { kind: 'remove', index: 3 })).toBe('{artist}/{track}{title}');
  });

  it('words every issue, and only the missing title can be saved', () => {
    const cases: [string, string][] = [
      ['', 'Add at least one part.'],
      ['{nope}/{title}', 'Jellyfesh doesn’t know {field}.'],
      ['{title', 'A { has no closing }.'],
      ['/{title}', 'A folder has no name: remove the extra /.'],
      ['{artist}/', 'The name ends with a folder: add a part after the last /.'],
      ['{album}/{track}', 'Without the title, songs may get the same name.'],
    ];
    for (const [template, words] of cases) {
      const shown = show(template);
      expect(issueWords(shown.issues[0]).text, template).toBe(words);
      expect(shown.valid, template).toBe(template === '{album}/{track}');
    }
    expect(issueWords({ kind: 'unknown_field', name: 'nope' }).values).toEqual({ field: '{nope}' });
  });

  it('has every word in every language', () => {
    const src = fileURLToPath(new URL('../../src/lib/i18n/', import.meta.url));
    const words = [
      ...FIELDS.map(([, name]) => name),
      ...MARKS.map((mark) => mark.name),
      ...TAGS.map(([, name]) => name),
      ...(['empty', 'unclosed', 'empty_folder', 'ends_with_folder', 'no_title'] as const).map((kind) => issueWords({ kind }).text),
      issueWords({ kind: 'unknown_field', name: 'x' }).text,
    ];
    for (const lang of ['ja', 'zh-Hans', 'zh-Hant']) {
      const catalogue = JSON.parse(readFileSync(join(src, `${lang}.json`), 'utf8')) as Record<string, string>;
      expect(words.filter((word) => !(word in catalogue)), lang).toEqual([]);
    }
  });
});

describe('saving downloads', () => {
  it('saves into the chosen folder in the folders the name makes, with the .lrc and the album’s cover once', async () => {
    const root = new MemoryFolder('Music');
    const downloads = settings({ save_lrc_files: true, save_cover_image: true });
    let fetched = 0;
    const cover = async () => {
      fetched += 1;
      return PNG;
    };
    const first = plan(song('Lanterns', 3), downloads, true);
    expect(first.cover).toBe('album_folder');
    const saved = await saveInFolder(jf, root, first, new Blob(['RIFF one']), { lrc: '[00:01.00]A line', cover });
    expect(saved).toEqual({
      song: 'Glass Harbour/Slow Tide/03 Lanterns.wav',
      lrc: 'Glass Harbour/Slow Tide/03 Lanterns.lrc',
      cover: 'Glass Harbour/Slow Tide/cover.png',
    });
    const album = root.at('Glass Harbour', 'Slow Tide');
    expect(await album.files.get('03 Lanterns.lrc')!.text()).toBe('[00:01.00]A line');
    expect(new Uint8Array(await album.files.get('cover.png')!.arrayBuffer())).toEqual(PNG);

    // The album's second song: the cover is there, so nothing is fetched or written.
    const second = await saveInFolder(jf, root, plan(song('Rope and Mast', 4), downloads, true), new Blob(['RIFF two']), { lrc: null, cover });
    expect(second.cover).toBeNull();
    expect(second.lrc).toBeNull();
    expect(fetched).toBe(1);

    // The same song again gets " (2)", and so does its .lrc.
    const again = await saveInFolder(jf, root, first, new Blob(['RIFF again']), { lrc: '[00:01.00]A line', cover });
    expect(again.song).toBe('Glass Harbour/Slow Tide/03 Lanterns (2).wav');
    expect(again.lrc).toBe('Glass Harbour/Slow Tide/03 Lanterns (2).lrc');
    expect(await album.files.get('03 Lanterns.wav')!.text()).toBe('RIFF one');
  });

  it('keeps a folder’s own cover, and names a song’s cover after it where albums share a folder', async () => {
    const root = new MemoryFolder('Music');
    const downloads = settings({ save_cover_image: true });
    const album = (await root.getDirectoryHandle('Glass Harbour', { create: true })) as MemoryFolder;
    const own = await album.getDirectoryHandle('Slow Tide', { create: true });
    await (await (await own.getFileHandle('Folder.JPG', { create: true })).createWritable()).close();
    const kept = await saveInFolder(jf, root, plan(song('Lanterns', 3), downloads, true), new Blob(['x']), { lrc: null, cover: async () => PNG });
    expect(kept.cover).toBeNull();

    const flat = settings({ save_cover_image: true, name_template: '{artist}/{title}' });
    const beside = await saveInFolder(jf, root, plan(song('Lanterns', 3), flat, true), new Blob(['x']), { lrc: null, cover: async () => PNG });
    expect(beside).toEqual({ song: 'Glass Harbour/Lanterns.wav', lrc: null, cover: 'Glass Harbour/Lanterns.png' });
    // No cover from the source: nothing saved, the song still is.
    const none = await saveInFolder(jf, root, plan(song('Lanterns', 3), flat, true), new Blob(['x']), { lrc: null, cover: async () => null });
    expect(none).toEqual({ song: 'Glass Harbour/Lanterns (2).wav', lrc: null, cover: null });
  });

  it('offers the .lrc and the cover after a browser download, named after the song', () => {
    const downloads = settings({ save_lrc_files: true, save_cover_image: true });
    const browser = plan(song('Lanterns', 3), downloads, false);
    expect(browser.folders).toEqual([]);
    expect(browser.cover).toBe('beside_song');
    const offered = offers(jf, browser, browser.file, '[00:01.00]A line', PNG);
    expect(offered.map((offer) => [offer.kind, offer.name])).toEqual([
      ['lrc', '03 Lanterns.lrc'],
      ['cover', '03 Lanterns.png'],
    ]);
    // Unsynced lyrics make no .lrc (the caller passes null), and a picture that is not one is no cover.
    expect(offers(jf, browser, browser.file, null, new Uint8Array([1, 2, 3]))).toEqual([]);
    expect(offers(jf, plan(song('Lanterns', 3), settings(), false), '03 Lanterns.wav', 'text', PNG)).toEqual([]);
  });

  it('adds tags only with Add Missing Tags on, and says what to fetch', () => {
    expect(plan(song('Lanterns', 3), settings(), false).tags).toBeNull();
    const on = plan(song('Lanterns', 3), settings({ add_missing_tags: true }), false);
    expect(on.tags?.genre).toBe(true);
    expect(on.needs).toEqual({ lyrics: true, tag_cover: true, cover_file: false, genre: true });
    expect(on.song).toMatchObject({ title: 'Lanterns', artist: 'Glass Harbour', album_artist: 'Glass Harbour', track: 3, year: 2025 });
  });
});

// Download's sheet (ADR-0041 §4): it starts from the settings, its choices go with one song, and Use
// These Settings Next Time or Don't Ask Again keeps them.
describe('the Download sheet', () => {
  it('opens while Ask Each Time is on, which it is by default', () => {
    expect(settings().ask_each_time).toBe(true);
    expect(asks(settings())).toBe(true);
    expect(asks(settings({ ask_each_time: false }))).toBe(false);
  });

  it('starts from the settings, with their folder', () => {
    const downloads = settings({ save_lrc_files: true });
    const first = choicesFrom(downloads);
    expect(first.folder).toEqual({ kind: 'settings' });
    expect([first.add_missing_tags, first.save_lrc_files, first.save_cover_image]).toEqual([false, true, false]);
    expect(first.tags).toEqual(downloads.tags);
    expect([first.use_next_time, first.dont_ask_again]).toEqual([false, false]);
    expect(settingsFor(first, downloads)).toEqual(downloads);
    expect(keptSettings(first, downloads)).toBeNull();
    expect(keptFolder(first)).toBeUndefined();
    // The folder row: the kept folder's name, or the browser's downloads (null).
    expect(folderName(first, 'Music')).toBe('Music');
    expect(folderName(first, null)).toBeNull();
    expect(folderName({ ...first, folder: { kind: 'browser' } }, 'Music')).toBeNull();
    expect(folderName({ ...first, folder: { kind: 'chosen', folder: new MemoryFolder('Gifts') } }, 'Music')).toBe('Gifts');
  });

  it('greys the tags while Add Missing Tags is off: the web saves originals', () => {
    const first = choicesFrom(settings());
    expect(tagsApply(first)).toBe(false);
    expect(tagsApply({ ...first, add_missing_tags: true })).toBe(true);
  });

  it('applies its choices to one song only', () => {
    const downloads = settings();
    const chosen: DownloadChoices = {
      ...choicesFrom(downloads),
      add_missing_tags: true,
      tags: { ...downloads.tags, genre: false },
      save_cover_image: true,
    };
    const used = settingsFor(chosen, downloads);
    expect([used.add_missing_tags, used.tags.genre, used.tags.title, used.save_cover_image]).toEqual([true, false, true, true]);
    expect(used.name_template).toBe(DEFAULT);
    expect(keptSettings(chosen, downloads)).toBeNull();
    // The core plans the song with them: the cover beside it in the browser, the tags it lacks.
    const planned = plan(song('Lanterns', 3), used, false);
    expect(planned.cover).toBe('beside_song');
    expect(planned.tags?.genre).toBe(false);
    expect(planned.needs).toEqual({ lyrics: true, tag_cover: true, cover_file: true, genre: false });
    expect(plan(song('Lanterns', 3), downloads, false).tags).toBeNull();
  });

  it('keeps its choices with Use These Settings Next Time, and stops asking with Don’t Ask Again', () => {
    const downloads = settings();
    const gifts = new MemoryFolder('Gifts');
    const next: DownloadChoices = { ...choicesFrom(downloads), save_lrc_files: true, use_next_time: true, folder: { kind: 'chosen', folder: gifts } };
    expect(useNextTime(next)).toEqual({ ticked: true, free: true });
    expect(keptSettings(next, downloads)).toEqual({ ...downloads, save_lrc_files: true });
    expect(keptFolder(next)).toBe(gifts);
    expect(keptFolder({ ...next, folder: { kind: 'browser' } })).toBeNull();
    expect(keptFolder({ ...next, folder: { kind: 'settings' } })).toBeUndefined();

    const quiet: DownloadChoices = { ...choicesFrom(downloads), dont_ask_again: true };
    expect(useNextTime(quiet)).toEqual({ ticked: true, free: false });
    expect(keptSettings(quiet, downloads)).toEqual({ ...downloads, ask_each_time: false });
    // Unticked again, Use These Settings Next Time is as the person left it.
    expect(useNextTime({ ...quiet, dont_ask_again: false })).toEqual({ ticked: false, free: true });
  });
});
