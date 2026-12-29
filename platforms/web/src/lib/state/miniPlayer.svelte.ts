// The mini player on the web (ADR-0026 §4, ADR-0049; docs/ui.md, "The mini player"): a small window
// above other windows with the cover, the title and the artist, previous, play and next, a progress
// line and the line being sung, in the layout and the size Settings › Appearance › Mini Player says. It is
// a Document Picture-in-Picture window, which browsers offer on desktops only (Chrome and Edge 116+,
// Firefox 151+); elsewhere (Safari, phones) its button is hidden and its key does nothing. A page has
// one such window, so opening the mini player closes Desktop Lyrics and the other way round
// (docs/ui.md, Allowed differences). It opens from a click or a key (the browser's rule) and closes from
// its own button. A size the person drags it to becomes the setting's Custom (../miniSize.ts).

import { mount, unmount } from 'svelte';
import MiniPlayerView from '../../nowplaying/MiniPlayerView.svelte';
import type { App } from '../app';
import type { MiniWindow } from '../core/types';
import { MiniSize } from '../miniSize';
import { openPip, pipSupported } from '../pip';

export class MiniPlayerWindow {
  /** The window is open. */
  shown = $state(false);
  /** The window's parts as they are drawn: the look's, or the same for the size the browser gave. */
  drawn = $state.raw<MiniWindow | null>(null);
  readonly supported = pipSupported();
  private app: App | null = null;
  private size: MiniSize | null = null;
  private win: Window | null = null;
  private view: ReturnType<typeof mount> | null = null;
  private opening = false;
  /** How large the last window was: the browser opens the next one where that was, and as large. */
  private last: { width: number; height: number } | null = null;

  attach(app: App) {
    this.app = app;
    const size = new MiniSize(app.look.value.mini_window, {
      sized: (window, width, height) => JSON.parse(app.jf.mini_window_sized(JSON.stringify(window), width, height)) as MiniWindow,
      draw: (window) => (this.drawn = window),
      save: (width, height) => app.settings.update((draft) => Object.assign(draft.mini_player, { size: 'custom', width, height })),
      now: () => performance.now(),
    });
    this.size = size;
    app.look.onChange((look) => size.follow(look.mini_window));
  }

  /** Opens the window, or closes it when it is open (call from a click or a key). */
  async toggle() {
    if (this.win) this.close();
    else await this.open();
  }

  async open() {
    const app = this.app;
    if (!app || this.win || this.opening || !this.supported) return;
    this.opening = true;
    const { width, height } = app.look.value.mini_window;
    // Another size was chosen since the last window closed: that one counts, not the browser's memory.
    const fresh = this.last !== null && (this.last.width !== width || this.last.height !== height);
    const win = await openPip(width, height, (closing) => this.closed(closing), fresh);
    this.opening = false;
    if (!win) return;
    this.win = win;
    this.shown = true;
    this.last = { width, height };
    win.addEventListener('resize', () => {
      if (win !== this.win) return;
      this.last = { width: win.innerWidth, height: win.innerHeight };
      this.size?.resized();
    });
    this.size?.opened(win);
    this.view = mount(MiniPlayerView, { target: win.document.body, props: { app, win, onclose: () => this.close() } });
  }

  close() {
    const win = this.win;
    this.gone();
    win?.close();
  }

  /** The window closed, however it closed (its button, the browser's, or Desktop Lyrics opening). */
  private closed(win: Window) {
    if (win === this.win) this.gone();
  }

  private gone() {
    if (this.view) void unmount(this.view);
    this.view = null;
    this.size?.closed();
    this.win = null;
    this.shown = false;
  }
}
