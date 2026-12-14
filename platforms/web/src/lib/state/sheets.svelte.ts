// The sheets the library's menus open over any page (App.svelte draws them): a playlist's name
// (New Playlist…, Rename…, Save as Playlist…), the playlist to add songs to (Add to Playlist…),
// Delete Playlist…, which asks first (docs/ui.md, "Steps that ask first"), and Download's sheet
// (ADR-0041).

import type { Item, Saved } from '../core/types';
import type { DownloadChoices } from '../downloads/sheet';

/** What asks for a name, and what happens with it (it throws the core's refusal). */
export interface Naming {
  title: string;
  action: string;
  initial: string;
  /** Runs with the name typed; a refusal (an empty name) is shown and the sheet stays. */
  submit: (name: string) => void;
}

/** Add to Playlist…: these songs (or, for an album or playlist, how to get them). */
export interface Picking {
  songs: () => Promise<Saved[]>;
}

export interface Deleting {
  id: number;
  name: string;
  /** After deleting (a playlist's own page goes back). */
  then?: () => void;
}

/** A step that asks first, in a sheet: its action, Cancel, and maybe a second action. */
export interface Asking {
  title: string;
  message: string;
  action: string;
  /** A second action (its label); answered as 'other'. */
  other?: string;
  /** With the answer: true for the action, false for Cancel, 'other' for the second action. */
  answer: (yes: boolean | 'other') => void;
}

/** Download's sheet: this song of this source, and the sheet's first choices. */
export interface Downloading {
  plugin: string;
  item: Item;
  choices: DownloadChoices;
}

class Sheets {
  downloading = $state.raw<Downloading | null>(null);
  naming = $state.raw<Naming | null>(null);
  picking = $state.raw<Picking | null>(null);
  deleting = $state.raw<Deleting | null>(null);
  asking = $state.raw<Asking | null>(null);

  /** Asks `asking` in a sheet; resolves with the answer (true for its action, false for Cancel). */
  ask(asking: Omit<Asking, 'answer' | 'other'>): Promise<boolean> {
    return this.choose(asking).then((answer) => answer === true);
  }

  /** Asks with two actions: true for the main one, 'other' for the second, false for Cancel. */
  choose(asking: Omit<Asking, 'answer'>): Promise<boolean | 'other'> {
    return new Promise((resolve) => {
      this.asking = {
        ...asking,
        answer: (answer) => {
          this.asking = null;
          resolve(answer);
        },
      };
    });
  }
}

export const sheets = new Sheets();
