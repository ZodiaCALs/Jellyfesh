// The Download sheet in Jellyfesh Web (ADR-0041 §4): before a song is saved, the sheet shows the
// folder it goes to, what to include (Add Missing Tags and the tags it adds, the .lrc and the cover
// files) and the file name's preview, starting from Settings › Downloads. Its choices go with that
// download only; Use These Settings Next Time keeps them as the settings, and Don't Ask Again keeps
// them and turns Ask Each Time off (without the sheet, later downloads use the settings, so they
// must be what was chosen). Jellyfesh Web saves originals, so there is no quality. The rules here
// are the apps' (`jf_core::DownloadChoices`), for the web's settings.

import type { DownloadTags, WebDownloadSettings } from '../core/types';
import type { Folder } from './folder.svelte';

/**
 * Where this download goes: the settings' folder (the kept one, or the browser's downloads when none
 * is kept), the browser's downloads, or a folder chosen in the sheet for it.
 */
export type FolderChoice = { kind: 'settings' } | { kind: 'browser' } | { kind: 'chosen'; folder: Folder };

/** What the sheet chose. */
export interface DownloadChoices {
  folder: FolderChoice;
  add_missing_tags: boolean;
  tags: DownloadTags;
  save_lrc_files: boolean;
  save_cover_image: boolean;
  /** Use These Settings Next Time. */
  use_next_time: boolean;
  /** Don't Ask Again. */
  dont_ask_again: boolean;
}

/** Whether Download opens the sheet first (Ask Each Time). */
export function asks(settings: WebDownloadSettings): boolean {
  return settings.ask_each_time;
}

/** The sheet's first choices: the settings as they are, the folder left to them, nothing kept. */
export function choicesFrom(settings: WebDownloadSettings): DownloadChoices {
  return {
    folder: { kind: 'settings' },
    add_missing_tags: settings.add_missing_tags,
    tags: { ...settings.tags },
    save_lrc_files: settings.save_lrc_files,
    save_cover_image: settings.save_cover_image,
    use_next_time: false,
    dont_ask_again: false,
  };
}

/** Whether the tags' checkboxes change anything: the web saves originals, so only with Add Missing Tags. */
export function tagsApply(choices: DownloadChoices): boolean {
  return choices.add_missing_tags;
}

/** Use These Settings Next Time as shown: ticked, and whether it can be unticked (Don't Ask Again holds it). */
export function useNextTime(choices: DownloadChoices): { ticked: boolean; free: boolean } {
  return { ticked: choices.use_next_time || choices.dont_ask_again, free: !choices.dont_ask_again };
}

/** Whether the choices become the settings too. */
export function kept(choices: DownloadChoices): boolean {
  return useNextTime(choices).ticked;
}

/** The settings this download uses: the settings, with the sheet's choices. */
export function settingsFor(choices: DownloadChoices, settings: WebDownloadSettings): WebDownloadSettings {
  return {
    ...settings,
    add_missing_tags: choices.add_missing_tags,
    tags: { ...choices.tags },
    save_lrc_files: choices.save_lrc_files,
    save_cover_image: choices.save_cover_image,
  };
}

/** The settings after this download when the choices are kept; null when they are for it only. */
export function keptSettings(choices: DownloadChoices, settings: WebDownloadSettings): WebDownloadSettings | null {
  if (!kept(choices)) return null;
  const after = settingsFor(choices, settings);
  if (choices.dont_ask_again) after.ask_each_time = false;
  return after;
}

/**
 * The downloads folder after this download: a folder to keep, null for the browser's downloads, or
 * undefined to leave the settings' folder as it is (the choices are not kept, or name no folder).
 */
export function keptFolder(choices: DownloadChoices): Folder | null | undefined {
  if (!kept(choices)) return undefined;
  switch (choices.folder.kind) {
    case 'settings':
      return undefined;
    case 'browser':
      return null;
    case 'chosen':
      return choices.folder.folder;
  }
}

/** The folder the row shows: its name, or null for the browser's downloads. */
export function folderName(choices: DownloadChoices, keptName: string | null): string | null {
  switch (choices.folder.kind) {
    case 'settings':
      return keptName;
    case 'browser':
      return null;
    case 'chosen':
      return choices.folder.folder.name;
  }
}
