// The mini player's window and its settings at one size (src/lib/miniSize.ts), with the page's real
// settings and look and a window that only has a size.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { MiniPlayerSettings, MiniWindow, WebSettings } from '../../src/lib/core/types';
import type { Jf } from '../../src/lib/core/wasm';
import { ANSWER_MS, MiniSize, REST_MS } from '../../src/lib/miniSize';
import { Look } from '../../src/lib/state/look.svelte';
import { Settings } from '../../src/lib/state/settings.svelte';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});
beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

/** A browser's window: it takes the size it is asked for, unless it is told to refuse or has a
 *  smallest height. */
class Win {
  refuses = false;
  asked = 0;
  constructor(
    public innerWidth: number,
    public innerHeight: number,
    private readonly lowest = 0,
  ) {
    this.innerHeight = Math.max(lowest, innerHeight);
  }
  resizeBy(x: number, y: number) {
    this.asked += 1;
    if (this.refuses) throw new DOMException('no user activation', 'NotAllowedError');
    this.innerWidth += x;
    this.innerHeight = Math.max(this.lowest, this.innerHeight + y);
  }
}

function setUp(lowest = 0) {
  const settings = new Settings(new jf.Core(1, 2), jf.LookTrial);
  const quiet = { onChange: () => () => {} };
  const look = new Look(jf as unknown as Jf, { ...quiet, plugins: [] } as never, { ...quiet, active: false, sheet: false } as never, settings);
  const mini = () => settings.value.mini_player;
  let drawn: MiniWindow = look.value.mini_window;
  const size = new MiniSize(look.value.mini_window, {
    sized: (window, width, height) => JSON.parse(jf.mini_window_sized(JSON.stringify(window), width, height)),
    draw: (window) => (drawn = window),
    save: (width, height) => settings.update((draft) => Object.assign(draft.mini_player, { size: 'custom', width, height })),
    now: () => Date.now(),
  });
  look.onChange((value) => size.follow(value.mini_window));
  const change = (part: Partial<MiniPlayerSettings>) => settings.update((draft: WebSettings) => Object.assign(draft.mini_player, part));
  const open = () => {
    const win = new Win(look.value.mini_window.width, look.value.mini_window.height, lowest);
    size.opened(win);
    return win;
  };
  /** The person drags the edge there. */
  const drag = (win: Win, width: number, height: number) => {
    win.innerWidth = width;
    win.innerHeight = height;
    size.resized();
  };
  return { settings, size, mini, change, open, drag, drawn: () => drawn };
}

describe('the mini player’s size', () => {
  it('is the look’s when the window opens', () => {
    const { open, drawn } = setUp();
    open();
    expect(drawn()).toMatchObject({ layout: 'card', width: 340, height: 122, cover: 84 });
  });

  it('changes with the layout and the size chosen, window and parts at once', () => {
    const { open, change, drawn } = setUp();
    const win = open();
    change({ layout: 'bar' });
    expect([win.innerWidth, win.innerHeight]).toEqual([400, 52]);
    expect(drawn()).toMatchObject({ layout: 'bar', width: 400, height: 52 });
    change({ size: 'large' });
    expect([win.innerWidth, win.innerHeight]).toEqual([520, 64]);
    change({ layout: 'cover' });
    expect([win.innerWidth, win.innerHeight]).toEqual([320, 320]);
    expect(win.asked).toBe(3);
  });

  it('is drawn for the window as it is where the browser refuses', () => {
    const { open, change, drawn, mini } = setUp();
    const win = open();
    win.refuses = true;
    change({ layout: 'cover' });
    // A cover as large as the window is high.
    expect(drawn()).toMatchObject({ layout: 'cover', width: 122, height: 122 });
    expect(mini()).toMatchObject({ layout: 'cover', size: 'medium' });
  });

  it('is the person’s once they have dragged the edge, and Settings says Custom', () => {
    const { open, drag, drawn, mini } = setUp();
    const win = open();
    vi.advanceTimersByTime(ANSWER_MS + 1);
    drag(win, 420, 150);
    expect(drawn()).toMatchObject({ width: 420, height: 150 });
    // Not while it still moves.
    vi.advanceTimersByTime(REST_MS - 1);
    drag(win, 460, 160);
    vi.advanceTimersByTime(REST_MS - 1);
    expect(mini().size).toBe('medium');
    vi.advanceTimersByTime(1);
    expect(mini()).toMatchObject({ size: 'custom', width: 460, height: 160 });
    // The window has that size already: nothing asks for it again.
    expect(win.asked).toBe(0);
    expect(drawn()).toMatchObject({ width: 460, height: 160 });
  });

  it('is saved as one the layout can have, and the parts keep to it', () => {
    const { change, open, drag, drawn, mini } = setUp();
    change({ layout: 'cover' });
    const win = open();
    vi.advanceTimersByTime(ANSWER_MS + 1);
    drag(win, 400, 260);
    expect(drawn()).toMatchObject({ width: 260, height: 260 });
    vi.advanceTimersByTime(REST_MS);
    expect(mini()).toMatchObject({ size: 'custom', width: 260, height: 260 });
    // It stays drawn so in the window that is wider than that.
    expect(drawn()).toMatchObject({ width: 260, height: 260 });
  });

  it('is not the person’s when the browser gave another one by itself', () => {
    const { change, open, size, drawn, mini } = setUp(52);
    change({ layout: 'bar', size: 'small' });
    const win = open();
    size.resized();
    expect([win.innerWidth, win.innerHeight]).toEqual([320, 52]);
    expect(drawn()).toMatchObject({ layout: 'bar', width: 320, height: 52 });
    vi.advanceTimersByTime(REST_MS + ANSWER_MS);
    expect(mini().size).toBe('small');
  });

  it('changes nothing once the window has closed', () => {
    const { open, drag, size, change, mini } = setUp();
    const win = open();
    vi.advanceTimersByTime(ANSWER_MS + 1);
    drag(win, 420, 150);
    size.closed();
    vi.advanceTimersByTime(REST_MS);
    expect(mini().size).toBe('medium');
    change({ size: 'large' });
    expect(win.asked).toBe(0);
  });
});
