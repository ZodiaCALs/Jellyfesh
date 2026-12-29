// The shortcut keys in Jellyfesh Web (docs/shortcut-keys.md, ADR-0052), with the page's own core: which
// key a keydown event is, the keys the look has for the page (a Mac's or not, and the ones Customize's
// settings choose), and what each command does.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { App } from '../../src/lib/app';
import { commandName, repeats, runCommand } from '../../src/lib/commands';
import type { SettingsSchema, Shortcut, ShortcutCommand, WebSettings } from '../../src/lib/core/types';
import { keysText, pressedKey } from '../../src/lib/keys';
import { lookInputs, pluginInputs } from '../../src/lib/state/look.svelte';

const file = (path: string) => fileURLToPath(new URL(path, import.meta.url));
const SCHEMA = JSON.parse(readFileSync(file('../../../../plugins/customize/settings.schema.json'), 'utf8')) as SettingsSchema;

beforeAll(() => {
  jf.initSync({ module: readFileSync(file('../../generated/wasm/jf_web_bg.wasm')) });
});

/** A keydown event of `key` at `code`, with what is held: c (Ctrl), m (⌘), a (Alt), s (Shift). */
function press(key: string, code: string, held = ''): KeyboardEvent {
  return {
    key,
    code,
    ctrlKey: held.includes('c'),
    metaKey: held.includes('m'),
    altKey: held.includes('a'),
    shiftKey: held.includes('s'),
    getModifierState: () => false,
  } as unknown as KeyboardEvent;
}

const settings = (): WebSettings => JSON.parse(new jf.Core(1, 2).settings());

/** The page's keys, with these of Customize's settings. */
function keys(chosen: Record<string, string> = {}, mac = false): Shortcut[] {
  const plugin = pluginInputs(jf, SCHEMA, chosen);
  const look = JSON.stringify({});
  return JSON.parse(jf.resolve_look(look, 'org.jellyfesh.customize', lookInputs(settings(), true, plugin, undefined, mac))).shortcuts;
}

const commandOf = (shortcuts: Shortcut[], event: KeyboardEvent, { mac = false, typing = false } = {}) =>
  jf.shortcut_for(JSON.stringify(shortcuts), pressedKey(jf, event, mac, null), typing);
const caps = (shortcuts: Shortcut[], command: ShortcutCommand) =>
  shortcuts.find((shortcut) => shortcut.command === command)!.chords.map((chord) => chord.caps.join(' '));

describe('the page’s keys', () => {
  it('are every command the web has, with the keys it had before', () => {
    const page = keys();
    expect(page).toHaveLength(30);
    expect(page.some((shortcut) => (shortcut.command as string) === 'downloads')).toBe(false);
    for (const [event, command] of [
      [press(' ', 'Space'), 'play_pause'],
      [press('ArrowRight', 'ArrowRight', 'c'), 'next'],
      [press('ArrowLeft', 'ArrowLeft', 'c'), 'previous'],
      [press('ArrowRight', 'ArrowRight', 's'), 'skip_forward'],
      [press('ArrowUp', 'ArrowUp', 'c'), 'volume_up'],
      [press('m', 'KeyM', 'c'), 'mini_player'],
      [press('s', 'KeyS', 'c'), 'shuffle'],
      [press('r', 'KeyR', 'c'), 'repeat'],
      [press('p', 'KeyP', 'c'), 'now_playing'],
      [press('l', 'KeyL', 'c'), 'lyrics'],
      [press('u', 'KeyU', 'c'), 'queue'],
      [press('t', 'KeyT'), 'translations'],
      [press('R', 'KeyR', 's'), 'refresh'],
      [press('f', 'KeyF', 'c'), 'search'],
      [press(',', 'Comma', 'c'), 'settings'],
      [press('Escape', 'Escape'), 'back'],
    ] as [KeyboardEvent, ShortcutCommand][])
      expect(commandOf(page, event), `${event.code} ${command}`).toBe(command);
    expect(commandOf(page, press('k', 'KeyK', 'c'))).toBeUndefined();
  });

  it('are a Mac’s on a Mac', () => {
    const page = keys({}, true);
    expect(caps(page, 'mini_player')[0]).toBe('⌥ ⌘ M');
    expect(commandOf(page, press('f', 'KeyF', 'm'), { mac: true })).toBe('search');
    // ⌘M is the browser's: it minimises the window.
    expect(commandOf(page, press('m', 'KeyM', 'm'), { mac: true })).toBeUndefined();
    expect(commandOf(page, press('µ', 'KeyM', 'ma'), { mac: true })).toBe('mini_player');
  });

  it('leave a character to the field one types in', () => {
    const page = keys();
    expect(commandOf(page, press('t', 'KeyT'), { typing: true })).toBeUndefined();
    expect(commandOf(page, press(' ', 'Space'), { typing: true })).toBeUndefined();
    expect(commandOf(page, press('Escape', 'Escape'), { typing: true })).toBe('back');
  });

  it('follow Customize’s settings, and only them', () => {
    const page = keys({ shortcut_like: 'Ctrl+Shift+K', shortcut_shuffle: 'none', corners: '2' });
    expect(caps(page, 'like')).toEqual(['Ctrl Shift K']);
    expect(commandOf(page, press('K', 'KeyK', 'cs'))).toBe('like');
    expect(caps(page, 'shuffle')).toEqual([]);
    expect(commandOf(page, press('s', 'KeyS', 'c'))).toBeUndefined();
    expect(pluginInputs(jf, SCHEMA, { corners: 2 })).toEqual({ font: null, shortcuts: {} });
    // Beside the font Typeface names, which is read from the same settings.
    expect(pluginInputs(jf, SCHEMA, { typeface: 'Avenir Next', shortcut_like: 'Ctrl+Shift+K' })).toEqual({
      font: 'Avenir Next',
      shortcuts: { like: 'Ctrl+Shift+K' },
    });
    expect(JSON.parse(lookInputs(settings(), true, null, undefined, true))).toMatchObject({ mac: true, shortcuts: {}, font_family: null });
  });
});

describe('a key in a sentence', () => {
  it('has its caps close together on a Mac, and joined by + elsewhere', () => {
    expect(keysText({ caps: ['⇧', '⌘', 'K'] }, 'Space', true)).toBe('⇧⌘K');
    expect(keysText({ caps: ['Ctrl', 'Shift', 'Space'] }, 'スペース', false)).toBe('Ctrl+Shift+スペース');
  });
});

describe('the commands', () => {
  /** An app that writes down what is asked of it. */
  function fake(over: { nowPlaying?: boolean; depth?: number; song?: boolean; refresh?: boolean; desktop?: boolean } = {}) {
    const done: string[] = [];
    const did = (what: string) => (...args: unknown[]) => void done.push([what, ...args].join(' '));
    const { nowPlaying = false, depth = 1, song = true, refresh = true, desktop = true } = over;
    const app = {
      player: {
        current: song ? { uid: 1 } : null,
        positionMs: 20_000,
        muted: false,
        queue: { shuffle: false },
        toggle: did('toggle'),
        stop: did('stop'),
        next: did('next'),
        previous: did('previous'),
        seek: did('seek'),
        stepVolume: did('volume'),
        setMuted: did('muted'),
        setShuffle: did('shuffle'),
        cycleRepeat: did('repeat'),
        lyrics: { status: 'missing' },
      },
      nav: {
        nowPlaying,
        stack: Array(depth).fill({}),
        openNowPlaying: did('open'),
        closeNowPlaying: did('close'),
        switchTab: did('tab'),
        back: did('back'),
        refreshPage: () => (refresh && done.push('refresh'), refresh),
      },
      miniPlayer: { supported: desktop, toggle: did('mini') },
      desktopLyrics: { supported: desktop, shown: false, show: did('show') },
      settings: { value: { desktop_lyrics: false }, update: did('update') },
    };
    const run = (command: ShortcutCommand, covered = false) => runCommand(app as unknown as App, command, { search: did('search'), covered });
    return { done, run };
  }

  it('each do what they are called', () => {
    const { done, run } = fake();
    for (const command of [
      'play_pause', 'stop', 'next', 'previous', 'skip_forward', 'skip_back', 'volume_up', 'volume_down', 'mute', 'shuffle', 'repeat',
      'now_playing', 'lyrics', 'queue', 'mini_player', 'refresh', 'search',
    ] as ShortcutCommand[])
      expect(run(command), command).toBe(true);
    expect(done).toEqual([
      'toggle', 'stop', 'next', 'previous', 'seek 25000', 'seek 15000', 'volume 1', 'volume -1', 'muted true', 'shuffle true', 'repeat',
      'open', 'open lyrics', 'open queue', 'mini', 'refresh', 'search',
    ]);
  });

  it('go to every place, from Now Playing too', () => {
    const { done, run } = fake({ nowPlaying: true });
    for (const place of ['home', 'for_you', 'albums', 'artists', 'songs', 'playlists', 'favourites', 'sources', 'settings'] as ShortcutCommand[])
      expect(run(place)).toBe(true);
    expect(done.filter((what) => what.startsWith('tab'))).toEqual([
      'tab home', 'tab foryou', 'tab albums', 'tab artists', 'tab songs', 'tab playlists', 'tab favourites', 'tab sources', 'tab settings',
    ]);
    expect(done.filter((what) => what === 'close')).toHaveLength(9);
    run('now_playing');
    expect(done.at(-1)).toBe('close');
  });

  it('go back from Now Playing first, then from the page, and leave the key where there is nothing to go back from', () => {
    const open = fake({ nowPlaying: true, depth: 2 });
    expect(open.run('back')).toBe(true);
    expect(open.done).toEqual(['close']);
    const page = fake({ depth: 2 });
    expect(page.run('back')).toBe(true);
    expect(page.done).toEqual(['back']);
    // A sheet over the page closes by itself.
    expect(page.run('back', true)).toBe(false);
    expect(fake().run('back')).toBe(false);
  });

  it('leave the key when there is nothing to do', () => {
    const idle = fake({ song: false, refresh: false, desktop: false });
    for (const command of ['stop', 'skip_forward', 'skip_back', 'like', 'translations', 'desktop_lyrics', 'refresh'] as ShortcutCommand[])
      expect(idle.run(command), command).toBe(false);
    expect(idle.done).toEqual([]);
  });

  it('go on while the key is held only for skipping and the volume', () => {
    const all = keys().map((shortcut) => shortcut.command);
    expect(all.filter(repeats)).toEqual(['skip_forward', 'skip_back', 'volume_up', 'volume_down']);
  });

  it('have the names Customize gives them', () => {
    const titles = Object.fromEntries(Object.values(SCHEMA.properties!).flatMap((spec) => (spec['x-jf-command'] ? [[spec['x-jf-command'], spec.title]] : [])));
    for (const { command } of keys()) expect(commandName(command), command).toBe(titles[command]);
  });
});
