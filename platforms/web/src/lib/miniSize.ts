// The mini player's size on the web (ADR-0049; docs/ui.md, "The mini player"). The look says how large
// the window and each of its parts are (`mini_window`), but the window is the browser's, which has the
// last word on it. This keeps the two at one size:
//
// * a layout or a size chosen in Settings or in the window's menu resizes the window, which browsers
//   allow in the turn of a click or a key; where one refuses, the parts are drawn for the window as it is;
// * a person who drags the window's edge chooses that size, saved as Custom once the edge rests;
// * a size the browser gave by itself (its smallest height, one it remembers) is drawn, not saved.
//
// It knows the window only by its size, so it is unit tested without one.

import type { MiniWindow } from './core/types';

/** What this needs of a window. */
export interface SizedWindow {
  readonly innerWidth: number;
  readonly innerHeight: number;
  resizeBy(x: number, y: number): void;
}

/** How long the window's edge rests before the size is saved. */
export const REST_MS = 350;
/** How long after a request a change of size is the browser's answer to it, not the person's hand. */
export const ANSWER_MS = 1000;

export class MiniSize {
  private win: SizedWindow | null = null;
  private answerBy = Number.NEGATIVE_INFINITY;
  private resting: ReturnType<typeof setTimeout> | undefined;
  /** The settings are taking the size the window already has. */
  private saving = false;

  constructor(
    private wanted: MiniWindow,
    private readonly to: {
      /** The same window at the nearest size to this one that its layout can have (the core's). */
      sized(window: MiniWindow, width: number, height: number): MiniWindow;
      /** Draws the parts of this window. */
      draw(window: MiniWindow): void;
      /** Saves a size of the person's own. */
      save(width: number, height: number): void;
      now(): number;
    },
  ) {}

  /** The window opened; it was asked for at the wanted size. */
  opened(win: SizedWindow) {
    this.win = win;
    this.answerBy = this.to.now() + ANSWER_MS;
    this.measure();
  }

  closed() {
    clearTimeout(this.resting);
    this.win = null;
  }

  /** The look has this window now. */
  follow(next: MiniWindow) {
    const { width, height } = this.wanted;
    this.wanted = next;
    const win = this.win;
    if (!win) return;
    if (!this.saving && (next.width !== width || next.height !== height)) {
      clearTimeout(this.resting);
      this.answerBy = this.to.now() + ANSWER_MS;
      try {
        win.resizeBy(next.width - win.innerWidth, next.height - win.innerHeight);
      } catch {
        // Refused (no click or key just before): the parts fit the window as it is.
      }
    }
    this.measure();
  }

  /** The window has another size now (its `resize` event). */
  resized() {
    this.measure();
    if (this.to.now() < this.answerBy) return;
    clearTimeout(this.resting);
    this.resting = setTimeout(() => this.keep(), REST_MS);
  }

  /** The nearest window to the size it has: the wanted one, where the browser gave what was asked. */
  private fitting(): MiniWindow {
    const win = this.win;
    // A window that is not laid out yet has no size.
    if (!win || !win.innerWidth || !win.innerHeight) return this.wanted;
    const same = win.innerWidth === this.wanted.width && win.innerHeight === this.wanted.height;
    return same ? this.wanted : this.to.sized(this.wanted, win.innerWidth, win.innerHeight);
  }

  private measure() {
    this.to.draw(this.fitting());
  }

  private keep() {
    if (!this.win) return;
    const { width, height } = this.fitting();
    if (width === this.wanted.width && height === this.wanted.height) return;
    this.saving = true;
    try {
      this.to.save(width, height);
    } finally {
      this.saving = false;
    }
  }
}
